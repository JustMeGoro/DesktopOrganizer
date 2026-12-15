use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{codecs::png::PngEncoder, ColorType, ImageEncoder};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC,
            BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        },
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        UI::{
            Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON},
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO},
        },
    },
};

static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn get_icon_data_url(path: &str) -> Option<String> {
    if let Ok(guard) = cache().lock() {
        if let Some(cached) = guard.get(path) {
            return cached.clone();
        }
    }

    let extracted = extract_icon_png_data_url(path);

    if let Ok(mut guard) = cache().lock() {
        if guard.len() >= 256 {
            guard.clear();
        }
        guard.insert(path.to_string(), extracted.clone());
    }

    extracted
}

#[cfg(windows)]
fn extract_icon_png_data_url(path: &str) -> Option<String> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut shfi = SHFILEINFOW::default();

    unsafe {
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || shfi.hIcon.0.is_null() {
            return None;
        }

        let hicon = shfi.hIcon;
        let mut icon_info = ICONINFO::default();
        if GetIconInfo(hicon, &mut icon_info).is_err() {
            let _ = DestroyIcon(hicon);
            return None;
        }

        let mut bmp = BITMAP::default();
        let got_obj = GetObjectW(
            icon_info.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        );

        let result = if got_obj != 0 && bmp.bmWidth > 0 && bmp.bmHeight > 0 {
            let width = bmp.bmWidth as u32;
            let height = bmp.bmHeight as u32;

            let screen_dc = GetDC(HWND::default());
            let mem_dc = CreateCompatibleDC(screen_dc);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut pixels = vec![0u8; (width * height * 4) as usize];
            let lines = GetDIBits(
                mem_dc,
                icon_info.hbmColor,
                0,
                height,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);

            if lines > 0 {
                // Convert BGRA -> RGBA
                let mut has_alpha = false;
                for chunk in pixels.chunks_exact_mut(4) {
                    chunk.swap(0, 2);
                    if chunk[3] != 0 {
                        has_alpha = true;
                    }
                }
                if !has_alpha {
                    for chunk in pixels.chunks_exact_mut(4) {
                        chunk[3] = 255;
                    }
                }

                let mut png_bytes = Vec::new();
                let encoder = PngEncoder::new(&mut png_bytes);
                if encoder
                    .write_image(&pixels, width, height, ColorType::Rgba8.into())
                    .is_ok()
                {
                    Some(format!("data:image/png;base64,{}", STANDARD.encode(&png_bytes)))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        if !icon_info.hbmColor.0.is_null() {
            let _ = DeleteObject(icon_info.hbmColor);
        }
        if !icon_info.hbmMask.0.is_null() {
            let _ = DeleteObject(icon_info.hbmMask);
        }
        let _ = DestroyIcon(hicon);

        result
    }
}

#[cfg(not(windows))]
fn extract_icon_png_data_url(_path: &str) -> Option<String> {
    None
}
