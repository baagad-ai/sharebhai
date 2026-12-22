use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    OleInitialize, RegisterDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows::core::{Result, implement};

pub trait Landing {
    fn entered(&self, paths: &[PathBuf]);
    fn left(&self);
    fn over(&self, at: (i32, i32));
    fn dropped(&self, paths: Vec<PathBuf>, at: (i32, i32));
}

#[implement(IDropTarget)]
struct Target {
    landing: Box<dyn Landing>,
}

pub fn dropped_paths(data: &IDataObject) -> Result<Vec<PathBuf>> {
    let fmt = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    // SAFETY: the medium's HGLOBAL is an HDROP for CF_HDROP; DragFinish releases it.
    unsafe {
        let medium = data.GetData(&fmt)?;
        let hdrop = HDROP(medium.u.hGlobal.0 as _);
        let n = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
        let mut out = Vec::new();
        for i in 0..n {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, i, Some(&mut buf));
            out.push(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
        }
        DragFinish(hdrop);
        Ok(out)
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let paths = pdataobj
            .as_ref()
            .map(dropped_paths)
            .and_then(std::result::Result::ok)
            .unwrap_or_default();
        // SAFETY: OLE passes a valid effect pointer.
        unsafe {
            *pdweffect = if paths.is_empty() {
                DROPEFFECT_NONE
            } else {
                DROPEFFECT_COPY
            };
        }
        if !paths.is_empty() {
            self.landing.entered(&paths);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        // SAFETY: OLE passes a valid effect pointer.
        unsafe { *pdweffect = DROPEFFECT_COPY };
        self.landing.over((pt.x, pt.y));
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.landing.left();
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let paths = pdataobj
            .as_ref()
            .map(dropped_paths)
            .and_then(std::result::Result::ok)
            .unwrap_or_default();
        // SAFETY: OLE passes a valid effect pointer.
        unsafe {
            *pdweffect = if paths.is_empty() {
                DROPEFFECT_NONE
            } else {
                DROPEFFECT_COPY
            };
        }
        self.landing.dropped(paths, (pt.x, pt.y));
        Ok(())
    }
}

pub fn init_ole() -> Result<()> {
    // SAFETY: OleInitialize on the thread that owns the window; S_FALSE means it was already initialised.
    unsafe { OleInitialize(None) }
}

pub fn register(hwnd: HWND, landing: Box<dyn Landing>) -> Result<()> {
    let target: IDropTarget = Target { landing }.into();
    // SAFETY: hwnd is a window of this thread and OLE is initialised on it.
    unsafe { RegisterDragDrop(hwnd, &target) }
}
