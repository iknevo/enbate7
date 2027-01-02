//! Showing files in the system's file manager, and moving them to its Trash.

use std::path::Path;

#[cfg(any(target_os = "macos", target_os = "windows"))]
use color_eyre::eyre::{Result, eyre};

#[cfg(target_os = "linux")]
mod linux_trash;
#[cfg(target_os = "linux")]
pub(crate) use linux_trash::move_to_trash;

/// Shows `path` selected in Finder, Explorer, or the session's file manager.
/// Linux opens its parent folder when `FileManager1` is unavailable.
pub(crate) fn reveal(path: &Path) {
    if let Err(error) = rune::reveal_path(path) {
        tracing::error!(%error, "could not reveal the file");
    }
}

/// Opens the folder `path` itself, rather than selecting it in its parent.
#[cfg(target_os = "macos")]
pub(crate) fn open_folder(path: &Path) {
    if let Err(error) = rune::open_path(path) {
        tracing::error!(%error, "could not open the folder");
    }
}

/// Moves `path` to the Trash, where it can be restored.
#[cfg(target_os = "macos")]
pub(crate) fn move_to_trash(path: &Path) -> Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| {
            eyre!(
                "could not move {} to the Trash: {}",
                path.display(),
                error.localizedDescription()
            )
        })
}

/// Moves `path` to the Recycle Bin, where it can be restored.
#[cfg(target_os = "windows")]
pub(crate) fn move_to_trash(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    let absolute = std::path::absolute(path)?;
    // A list of paths, each ended by a NUL, and the list by a second one.
    let mut from = absolute.as_os_str().encode_wide().collect::<Vec<u16>>();
    from.extend([0, 0]);
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    // SAFETY: `from` is double-NUL-terminated and outlives the call.
    let status = unsafe { SHFileOperationW(&mut operation) };
    if status != 0 || operation.fAnyOperationsAborted != 0 {
        return Err(eyre!(
            "could not move {} to the Recycle Bin (error {status:#x})",
            path.display()
        ));
    }
    Ok(())
}
