// Native Win32 OLE Drag-and-Drop:
// 1. Incoming file drops (`IDropTarget` via `RegisterDragDrop` / `WM_DROPFILES`)
// 2. Outgoing Shelf file drag (`DoDragDrop` with `IDataObject` + `IDropSource` supporting Copy & Move!)

use crate::store::to_wide_str;
use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{implement, HRESULT};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, E_NOTIMPL, E_UNEXPECTED,
    HANDLE, HGLOBAL, HWND, POINT, S_OK,
};
use windows::Win32::System::Com::{
    IDataObject, IDataObject_Impl, IEnumFORMATETC, DVASPECT_CONTENT, FORMATETC, STGMEDIUM,
    STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, DROPFILES, HDROP};

const CF_HDROP_ID: u16 = 15;

/// Extracts dropped file paths from a `WM_DROPFILES` `HDROP` handle and frees it.
pub unsafe fn extract_hdrop_files(hdrop: HDROP, finish: bool) -> Vec<String> {
    let mut out = Vec::new();
    let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
    for i in 0..count {
        let len = DragQueryFileW(hdrop, i, None) as usize;
        if len > 0 {
            let mut buf = vec![0u16; len + 1];
            let got = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
            if got > 0 {
                out.push(String::from_utf16_lossy(&buf[..got]));
            }
        }
    }
    if finish {
        DragFinish(hdrop);
    }
    out
}

#[implement(IDropSource)]
struct ShelfDropSource;

impl IDropSource_Impl for ShelfDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        escape_pressed: BOOL,
        key_state: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if escape_pressed.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (key_state.0 & MK_LBUTTON.0) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _dw_effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[implement(IDataObject)]
struct ShelfDataObject {
    files: Vec<String>,
    prefer_move: bool,
    pref_fmt: u16,
}

impl ShelfDataObject {
    fn build_hdrop_global(files: &[String]) -> Option<HGLOBAL> {
        let mut wide_list: Vec<u16> = Vec::new();
        for f in files {
            wide_list.extend(f.encode_utf16());
            wide_list.push(0);
        }
        wide_list.push(0); // Double-null terminated

        let header_bytes = size_of::<DROPFILES>();
        let total_bytes = header_bytes + wide_list.len() * 2;
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes).ok()?;
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                return None;
            }
            let df = &mut *(ptr as *mut DROPFILES);
            df.pFiles = header_bytes as u32;
            df.pt = POINT { x: 0, y: 0 };
            df.fNC = BOOL(0);
            df.fWide = BOOL(1);
            std::ptr::copy_nonoverlapping(
                wide_list.as_ptr() as *const u8,
                ptr.add(header_bytes),
                wide_list.len() * 2,
            );
            let _ = GlobalUnlock(hmem);
            Some(hmem)
        }
    }

    fn build_effect_global(prefer_move: bool) -> Option<HGLOBAL> {
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4).ok()?;
            let ptr = GlobalLock(hmem) as *mut u32;
            if ptr.is_null() {
                return None;
            }
            *ptr = if prefer_move {
                DROPEFFECT_MOVE.0
            } else {
                DROPEFFECT_COPY.0
            };
            let _ = GlobalUnlock(hmem);
            Some(hmem)
        }
    }
}

impl IDataObject_Impl for ShelfDataObject_Impl {
    fn GetData(&self, fmt: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        if fmt.is_null() {
            return Err(E_UNEXPECTED.into());
        }
        unsafe {
            let f = &*fmt;
            if (f.tymed & TYMED_HGLOBAL.0 as u32) == 0 {
                return Err(E_UNEXPECTED.into());
            }
            if f.cfFormat == CF_HDROP_ID {
                let hmem =
                    ShelfDataObject::build_hdrop_global(&self.files).ok_or(E_UNEXPECTED)?;
                return Ok(STGMEDIUM {
                    tymed: TYMED_HGLOBAL.0 as u32,
                    u: STGMEDIUM_0 { hGlobal: hmem },
                    pUnkForRelease: std::mem::ManuallyDrop::new(None),
                });
            }
            if self.pref_fmt != 0 && f.cfFormat == self.pref_fmt {
                let hmem =
                    ShelfDataObject::build_effect_global(self.prefer_move).ok_or(E_UNEXPECTED)?;
                return Ok(STGMEDIUM {
                    tymed: TYMED_HGLOBAL.0 as u32,
                    u: STGMEDIUM_0 { hGlobal: hmem },
                    pUnkForRelease: std::mem::ManuallyDrop::new(None),
                });
            }
        }
        Err(E_UNEXPECTED.into())
    }

    fn GetDataHere(&self, _fmt: *const FORMATETC, _med: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, fmt: *const FORMATETC) -> HRESULT {
        if fmt.is_null() {
            return E_UNEXPECTED;
        }
        unsafe {
            let f = &*fmt;
            if (f.tymed & TYMED_HGLOBAL.0 as u32) != 0
                && (f.cfFormat == CF_HDROP_ID
                    || (self.pref_fmt != 0 && f.cfFormat == self.pref_fmt))
            {
                S_OK
            } else {
                E_UNEXPECTED
            }
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        _in: *const FORMATETC,
        _out: *mut FORMATETC,
    ) -> HRESULT {
        E_NOTIMPL
    }

    fn SetData(
        &self,
        _fmt: *const FORMATETC,
        _med: *const STGMEDIUM,
        _release: BOOL,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn EnumFormatEtc(&self, _dir: u32) -> windows::core::Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }

    fn DAdvise(
        &self,
        _fmt: *const FORMATETC,
        _advf: u32,
        _sink: Option<&windows::Win32::System::Com::IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(E_NOTIMPL.into())
    }

    fn DUnadvise(&self, _conn: u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<windows::Win32::System::Com::IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

/// Starts a blocking Win32 OLE drag-out operation (`DoDragDrop`) for `files`.
/// Returns `true` if the files were dropped onto a target (`Copy` or `Move` succeeded).
pub fn start_shelf_drag_out(files: &[String], move_mode: bool) -> bool {
    if files.is_empty() {
        return false;
    }
    unsafe {
        let fmt_name = to_wide_str("Preferred DropEffect");
        let pref_fmt =
            RegisterClipboardFormatW(windows::core::PCWSTR(fmt_name.as_ptr())) as u16;
        let _ = (DVASPECT_CONTENT, HANDLE::default(), std::ptr::null::<c_void>());

        let data_obj: IDataObject = ShelfDataObject {
            files: files.to_vec(),
            prefer_move: move_mode,
            pref_fmt,
        }
        .into();
        let drop_src: IDropSource = ShelfDropSource.into();
        let allowed = if move_mode {
            DROPEFFECT_MOVE | DROPEFFECT_COPY
        } else {
            DROPEFFECT_COPY
        };
        let mut effect = DROPEFFECT_NONE;
        let hr = DoDragDrop(&data_obj, &drop_src, allowed, &mut effect);
        hr == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE
    }
}

/// Opens a native Win32/Shell folder picker or multi-file image picker.
pub fn pick_folder_dialog(hwnd: HWND, initial_dir: &str) -> Option<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().unwrap_or_default();
        let _ = dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let _ = dlg.SetTitle(windows::core::w!("Wallpaper folder"));
        if !initial_dir.is_empty() {
            let w = to_wide_str(initial_dir);
            if let Ok(folder_item) =
                SHCreateItemFromParsingName::<_, _, IShellItem>(windows::core::PCWSTR(w.as_ptr()), None)
            {
                let _ = dlg.SetFolder(&folder_item);
            }
        }
        if dlg.Show(hwnd).is_err() {
            return None;
        }
        let item = dlg.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const c_void));
        s
    }
}

pub fn pick_images_dialog(hwnd: HWND) -> Vec<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
        FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
    };
    let mut out = Vec::new();
    unsafe {
        let Ok(dlg) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
        else {
            return out;
        };
        let opts = dlg.GetOptions().unwrap_or_default();
        let _ = dlg.SetOptions(opts | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);
        let _ = dlg.SetTitle(windows::core::w!("Add photos"));
        let specs = [
            COMDLG_FILTERSPEC {
                pszName: windows::core::w!("Images"),
                pszSpec: windows::core::w!("*.png;*.jpg;*.jpeg;*.gif;*.bmp;*.webp;*.tif;*.tiff"),
            },
            COMDLG_FILTERSPEC {
                pszName: windows::core::w!("All files"),
                pszSpec: windows::core::w!("*.*"),
            },
        ];
        let _ = dlg.SetFileTypes(&specs);
        if dlg.Show(hwnd).is_err() {
            return out;
        }
        if let Ok(arr) = dlg.GetResults() {
            let count = arr.GetCount().unwrap_or(0);
            for i in 0..count {
                if let Ok(it) = arr.GetItemAt(i) {
                    if let Ok(pwstr) = it.GetDisplayName(SIGDN_FILESYSPATH) {
                        if let Ok(s) = pwstr.to_string() {
                            out.push(s);
                        }
                        CoTaskMemFree(Some(pwstr.0 as *const c_void));
                    }
                }
            }
        }
    }
    out
}
