use windows::{
    core::{w, PCWSTR},
    Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, URL_COMPONENTS,
        WINHTTP_ACCESS_TYPE, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_INTERNET_SCHEME, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    },
};

/// Ultra-lean synchronous HTTPS/HTTP GET using native Windows WinHTTP.
/// Zero Tokio runtime, zero Rustls root certs in RAM, respects Windows system proxy & TLS!
pub fn http_get_string(url: &str) -> Result<String, String> {
    http_get_with_access(url, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY)
        .or_else(|_| http_get_with_access(url, WINHTTP_ACCESS_TYPE_NO_PROXY))
}

fn http_get_with_access(url: &str, access_type: WINHTTP_ACCESS_TYPE) -> Result<String, String> {
    let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();

    let mut host_buf = [0u16; 256];
    let mut path_buf = [0u16; 2048];
    let mut extra_buf = [0u16; 2048];

    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: windows::core::PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(&wide_url[..wide_url.len() - 1], 0, &mut parts)
            .map_err(|e| format!("Neplatná URL: {}", e))?;

        let host_len = parts.dwHostNameLength as usize;
        let path_len = parts.dwUrlPathLength as usize;
        let extra_len = parts.dwExtraInfoLength as usize;

        let mut host_w = Vec::with_capacity(host_len + 1);
        host_w.extend_from_slice(&host_buf[..host_len]);
        host_w.push(0);

        let mut full_path_w = Vec::with_capacity(path_len + extra_len + 2);
        if path_len == 0 {
            full_path_w.push('/' as u16);
        } else {
            full_path_w.extend_from_slice(&path_buf[..path_len]);
        }
        if extra_len > 0 {
            full_path_w.extend_from_slice(&extra_buf[..extra_len]);
        }
        full_path_w.push(0);

        let is_https = parts.nScheme == WINHTTP_INTERNET_SCHEME(2); // INTERNET_SCHEME_HTTPS
        let port = if parts.nPort != 0 {
            parts.nPort
        } else if is_https {
            443
        } else {
            80
        };

        let h_session = WinHttpOpen(
            w!("DesktopOrganizer/2.0"),
            access_type,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen selhalo".to_string());
        }

        let _ = WinHttpSetTimeouts(h_session, 6000, 6000, 8000, 10000);

        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect selhalo".to_string());
        }

        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
        let h_request = WinHttpOpenRequest(
            h_connect,
            w!("GET"),
            PCWSTR(full_path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest selhalo".to_string());
        }

        let send_res = WinHttpSendRequest(h_request, None, None, 0, 0, 0);
        if send_res.is_err() {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("Chyba odeslání HTTP požadavku".to_string());
        }

        if WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("Chyba příjmu HTTP odpovědi".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut _),
            &mut status_size,
            std::ptr::null_mut(),
        );

        let mut body = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(chunk.len()) as u32;
            let mut read: u32 = 0;
            if WinHttpReadData(h_request, chunk.as_mut_ptr() as *mut _, to_read, &mut read).is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > 4 * 1024 * 1024 {
                break; // 4 MB safety cap
            }
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if !(200..300).contains(&status_code) {
            return Err(format!("HTTP stav {}", status_code));
        }

        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}
