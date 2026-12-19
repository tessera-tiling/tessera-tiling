// SPDX-License-Identifier: GPL-3.0-or-later
//! The owner-bound Win32 folder dialog: one existing local directory, cancellation or
//! failure. Only Sync's exposure reaches here; anywhere else fails closed.

use std::path::PathBuf;

use tessera_ui::preferences::window_controller::FolderChoice;
use windows::Win32::Foundation::HWND;

/// Opens the modal folder dialog over `owner` and answers what it chose.
pub(crate) fn choose_folder(owner: Option<HWND>, initial: Option<PathBuf>) -> FolderChoice {
    #[cfg(not(windows))]
    {
        let _ = (owner, initial);
        FolderChoice::Failed
    }
    #[cfg(windows)]
    {
        choose_folder_windows(owner, initial)
    }
}

/// The modal Win32 folder dialog: directory-only, a single local path, no lossy conversion.
#[cfg(windows)]
fn choose_folder_windows(owner: Option<HWND>, initial: Option<PathBuf>) -> FolderChoice {
    use windows::Win32::Foundation::{ERROR_CANCELLED, S_OK};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
        IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH,
    };
    use windows::core::HSTRING;
    // SAFETY: balanced below when this call initialized COM; the dialog needs an apartment.
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) } == S_OK;
    let choice = choose_folder_inner(owner, initial);
    if initialized {
        // SAFETY: balances the successful `CoInitializeEx` above, on this thread.
        unsafe { CoUninitialize() };
    }
    return choice;

    fn choose_folder_inner(owner: Option<HWND>, initial: Option<PathBuf>) -> FolderChoice {
        // SAFETY: `FileOpenDialog` is a documented coclass; used on this thread only.
        let dialog: IFileOpenDialog =
            match unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL) } {
                Ok(dialog) => dialog,
                Err(_) => return FolderChoice::Failed,
            };
        // SAFETY: `dialog` is a live dialog on this thread; the flags are plain integers.
        if unsafe {
            dialog.SetOptions(
                FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
            )
        }
        .is_err()
        {
            return FolderChoice::Failed;
        }
        if let Some(initial) = initial {
            let file = HSTRING::from(initial.to_string_lossy().as_ref());
            // SAFETY: `file` outlives the item, which copies the path.
            match unsafe {
                windows::Win32::UI::Shell::SHCreateItemFromParsingName::<_, _, IShellItem>(
                    &file, None,
                )
            } {
                Ok(item) => {
                    // SAFETY: `item` is the live item parsed above, used on this thread.
                    let _ = unsafe { dialog.SetFolder(&item) };
                }
                Err(_) => return FolderChoice::Failed,
            }
        }
        // SAFETY: `owner` is this process's live top-level window, or none.
        match unsafe { dialog.Show(owner) } {
            Ok(()) => {}
            // HRESULT_FROM_WIN32(ERROR_CANCELLED): the reader closed the dialog.
            Err(error)
                if error.code()
                    == windows::core::HRESULT::from_components(1, 7, ERROR_CANCELLED.0) =>
            {
                return FolderChoice::Cancelled;
            }
            Err(_) => return FolderChoice::Failed,
        }
        // SAFETY: `GetResult` hands a live item after `Show` succeeded on this thread.
        let item = match unsafe { dialog.GetResult() } {
            Ok(item) => item,
            Err(_) => return FolderChoice::Failed,
        };
        // SAFETY: `item` is live on this thread; `GetDisplayName` hands a string freed below.
        let name = match unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) } {
            Ok(name) => name,
            Err(_) => return FolderChoice::Failed,
        };
        use std::os::windows::ffi::OsStringExt;
        // SAFETY: `as_wide` borrows the live string; the bytes are copied into the path.
        let path = PathBuf::from(std::ffi::OsString::from_wide(unsafe { name.as_wide() }));
        // SAFETY: `name` came from `GetDisplayName`, freed exactly once here.
        unsafe { CoTaskMemFree(Some(name.0 as _)) };
        if path.is_dir() {
            FolderChoice::Selected(path)
        } else {
            FolderChoice::Failed
        }
    }
}
