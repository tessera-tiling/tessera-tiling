// SPDX-License-Identifier: GPL-3.0-or-later
//! The owner-bound directory chooser of the iced host: one existing local directory,
//! cancellation or failure. The main thread owns the dialogs; the host only forwards.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use tessera_ui::preferences::window_controller::{FolderChoice, FolderChoiceId, WindowInput};

/// Opens the native directory chooser for `id` and reports [`WindowInput::FolderChosen`].
/// The completion may arrive after this returns; the controller drops a stale one itself.
pub(crate) fn choose(
    id: FolderChoiceId,
    initial: Option<PathBuf>,
    inbox: &Rc<RefCell<VecDeque<WindowInput>>>,
) {
    #[cfg(target_os = "macos")]
    {
        choose_macos(id, initial, inbox);
    }
    #[cfg(windows)]
    {
        let choice = choose_windows(initial);
        inbox
            .borrow_mut()
            .push_back(WindowInput::FolderChosen(id, choice));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        // The Linux portal chooser is owned by the Linux peer; fail closed here so no
        // invented path is ever reported.
        let _ = initial;
        inbox
            .borrow_mut()
            .push_back(WindowInput::FolderChosen(id, FolderChoice::Failed));
    }
}

/// The AppKit sheet over the iced pane window; posts the outcome when it closes.
#[cfg(target_os = "macos")]
fn choose_macos(
    id: FolderChoiceId,
    initial: Option<PathBuf>,
    inbox: &Rc<RefCell<VecDeque<WindowInput>>>,
) {
    use block2::RcBlock;
    use objc2_app_kit::{NSModalResponseCancel, NSModalResponseOK, NSOpenPanel};

    let post = move |inbox: &Rc<RefCell<VecDeque<WindowInput>>>, choice: FolderChoice| {
        inbox
            .borrow_mut()
            .push_back(WindowInput::FolderChosen(id, choice));
    };
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        post(inbox, FolderChoice::Failed);
        return;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    // The pane windows share one title; the preferences pane is their owner.
    let owner = app
        .windows()
        .iter()
        .find(|window| window.title().to_string() == tessera_ui::application::ICED_PANE_TITLE);
    let Some(owner) = owner else {
        post(inbox, FolderChoice::Failed);
        return;
    };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(false);
    if let Some(url) = initial.as_deref().and_then(directory_url) {
        panel.setDirectoryURL(Some(&url));
    }
    let inbox = Rc::clone(inbox);
    // `held` keeps the sheet alive until its completion runs.
    let held = objc2::rc::Retained::clone(&panel);
    let block = RcBlock::new(move |response| {
        let choice = if response == NSModalResponseOK {
            chosen_directory(&held)
        } else if response == NSModalResponseCancel {
            FolderChoice::Cancelled
        } else {
            FolderChoice::Failed
        };
        post(&inbox, choice);
    });
    panel.beginSheetModalForWindow_completionHandler(&owner, &block);
}

/// `path` as a file URL, without going through a lossy string.
#[cfg(target_os = "macos")]
fn directory_url(path: &std::path::Path) -> Option<objc2::rc::Retained<objc2_foundation::NSURL>> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let raw = std::ptr::NonNull::new(bytes.as_ptr() as *mut std::ffi::c_char)?;
    // SAFETY: `bytes` outlives the call, which copies the path into the URL.
    Some(unsafe {
        objc2_foundation::NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(
            raw, true, None,
        )
    })
}

/// The one directory the panel chose: an existing local directory, never altered to fit.
#[cfg(target_os = "macos")]
fn chosen_directory(panel: &objc2_app_kit::NSOpenPanel) -> FolderChoice {
    let urls = panel.URLs();
    let Some(url) = urls.firstObject() else {
        return FolderChoice::Failed;
    };
    url_to_path(&url)
        .filter(|path| path.is_dir())
        .map(FolderChoice::Selected)
        .unwrap_or(FolderChoice::Failed)
}

/// The lossless local path of a file URL; `None` for anything else.
#[cfg(target_os = "macos")]
fn url_to_path(url: &objc2_foundation::NSURL) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    if !url.isFileURL() {
        return None;
    }
    // SAFETY: the pointer stays valid while `url` lives; the bytes are copied below.
    let bytes =
        unsafe { std::ffi::CStr::from_ptr(url.fileSystemRepresentation().as_ptr()) }.to_bytes();
    if bytes.is_empty() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

/// The modal Win32 folder dialog over the preferences window: one existing local directory,
/// cancellation or failure. Only Sync's exposure reaches here; anywhere else fails closed.
#[cfg(windows)]
fn choose_windows(initial: Option<PathBuf>) -> FolderChoice {
    use windows::Win32::Foundation::S_OK;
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
    let choice = choose_windows_inner(initial);
    if initialized {
        // SAFETY: balances the successful `CoInitializeEx` above, on this thread.
        unsafe { CoUninitialize() };
    }
    return choice;

    fn choose_windows_inner(initial: Option<PathBuf>) -> FolderChoice {
        use windows::Win32::Foundation::ERROR_CANCELLED;
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

        // shortcut: title search instead of a native handle from winit, as the HUD dress does.
        let title: Vec<u16> = "Tessera\0".encode_utf16().collect();
        // SAFETY: `title` is valid NUL-terminated UTF-16 and no other pointer is passed.
        let owner = unsafe { FindWindowW(None, windows::core::PCWSTR(title.as_ptr())) }.ok();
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
        // SAFETY: `dialog` is live on this thread and `Show` succeeded.
        let item = match unsafe { dialog.GetResult() } {
            Ok(item) => item,
            Err(_) => return FolderChoice::Failed,
        };
        // SAFETY: `item` is live on this thread; the returned COM string is freed below.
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
