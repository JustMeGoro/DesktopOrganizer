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

/// Raw 32-bit premultiplied BGRA bitmap ready for direct upload into a Direct2D `ID2D1Bitmap1`.
/// Zero PNG encoding, zero Base64 strings, zero intermediate image crates!
pub struct RawIconBitmap {
    pub width: u32,
    pub height: u32,
    pub bgra_premultiplied: Vec<u8>,
}

pub fn extract_icon_bgra(path: &str) -> Option<RawIconBitmap> {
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

            // Also read mask in case legacy icons have 0 alpha channel
            let mut mask_pixels = vec![0u8; (width * height * 4) as usize];
            let has_mask = !icon_info.hbmMask.0.is_null()
                && GetDIBits(
                    mem_dc,
                    icon_info.hbmMask,
                    0,
                    height,
                    Some(mask_pixels.as_mut_ptr() as *mut _),
                    &mut bmi,
                    DIB_RGB_COLORS,
                ) > 0;

            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);

            if lines > 0 {
                let has_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);
                if !has_alpha {
                    for (px, mk) in pixels.chunks_exact_mut(4).zip(mask_pixels.chunks_exact(4)) {
                        if has_mask && mk[0] != 0 {
                            px[0] = 0;
                            px[1] = 0;
                            px[2] = 0;
                            px[3] = 0;
                        } else {
                            px[3] = 255;
                        }
                    }
                } else {
                    // Direct2D requires premultiplied BGRA
                    for px in pixels.chunks_exact_mut(4) {
                        let a = px[3] as u32;
                        if a < 255 {
                            px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                            px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                            px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
                        }
                    }
                }

                Some(RawIconBitmap {
                    width,
                    height,
                    bgra_premultiplied: pixels,
                })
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
