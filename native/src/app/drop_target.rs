use std::sync::mpsc::Sender;
use windows::{
    core::implement,
    Win32::{
        Foundation::{HWND, LPARAM, POINTL, WPARAM},
        System::{
            Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{
                IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::{
            Shell::{DragQueryFileW, HDROP},
            WindowsAndMessaging::{PostMessageW, WM_APP},
        },
    },
};

pub const WM_APP_FILES_DROPPED: u32 = WM_APP + 12;
const CF_HDROP: u16 = 15;

#[derive(Debug, Clone)]
pub struct FileDropPayload {
    pub screen_x: i32,
    pub screen_y: i32,
    pub paths: Vec<String>,
}

/// Native COM IDropTarget allowing Explorer drag-and-drop directly onto Icon Containers & Folder Portals.
#[implement(IDropTarget)]
pub struct CanvasDropTarget {
    hwnd: HWND,
    tx: Sender<FileDropPayload>,
}

impl CanvasDropTarget {
    pub fn new(hwnd: HWND, tx: Sender<FileDropPayload>) -> Self {
        Self { hwnd, tx }
    }
}

impl IDropTarget_Impl for CanvasDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let has_files = pdataobj.map(has_hdrop).unwrap_or(false);
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if has_files {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT_COPY;
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = pdataobj.map(extract_hdrop_paths).unwrap_or_default();
        if !paths.is_empty() {
            let _ = self.tx.send(FileDropPayload {
                screen_x: pt.x,
                screen_y: pt.y,
                paths,
            });
            unsafe {
                let _ = PostMessageW(self.hwnd, WM_APP_FILES_DROPPED, WPARAM(0), LPARAM(0));
                if !pdweffect.is_null() {
                    *pdweffect = DROPEFFECT_COPY;
                }
            }
        } else if !pdweffect.is_null() {
            unsafe {
                *pdweffect = DROPEFFECT_NONE;
            }
        }
        Ok(())
    }
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn has_hdrop(obj: &IDataObject) -> bool {
    let fmt = hdrop_format();
    unsafe { obj.QueryGetData(&fmt).is_ok() }
}

fn extract_hdrop_paths(obj: &IDataObject) -> Vec<String> {
    let fmt = hdrop_format();
    let Ok(medium) = (unsafe { obj.GetData(&fmt) }) else {
        return Vec::new();
    };

    let mut paths = Vec::new();
    unsafe {
        let hdrop = HDROP(medium.u.hGlobal.0);
        if !hdrop.0.is_null() {
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if copied > 0 {
                        paths.push(String::from_utf16_lossy(&buf[..copied as usize]));
                    }
                }
            }
        }
        windows::Win32::System::Ole::ReleaseStgMedium(&medium as *const _ as *mut _);
    }
    paths
}
