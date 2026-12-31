// SPDX-License-Identifier: GPL-3.0-or-later
//! The owner-bound directory chooser of the iced host: one existing local directory,
//! cancellation or failure. The main thread owns the dialogs; the host only forwards.

use std::path::PathBuf;
use std::rc::Rc;

use tessera_ui::preferences::window_controller::{FolderChoice, FolderChoiceId, WindowInput};

/// Opens the native directory chooser for `id` and hands [`WindowInput::FolderChosen`] to `post`.
/// The completion may arrive after this returns; the controller drops a stale one itself.
pub(crate) fn choose(id: FolderChoiceId, initial: Option<PathBuf>, post: &Rc<dyn Fn(WindowInput)>) {
    #[cfg(target_os = "macos")]
    {
        choose_macos(id, initial, post);
    }
    #[cfg(windows)]
    {
        let choice = choose_windows(initial);
        post(WindowInput::FolderChosen(id, choice));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        // The Linux portal chooser is owned by the Linux peer; fail closed here so no
        // invented path is ever reported.
        let _ = initial;
        post(WindowInput::FolderChosen(id, FolderChoice::Failed));
    }
}

/// The AppKit sheet over the iced pane window; posts the outcome when it closes.
#[cfg(target_os = "macos")]
fn choose_macos(id: FolderChoiceId, initial: Option<PathBuf>, post: &Rc<dyn Fn(WindowInput)>) {
    use block2::RcBlock;
    use objc2_app_kit::{NSModalResponseCancel, NSModalResponseOK, NSOpenPanel};

    let post = {
        let post = Rc::clone(post);
        move |choice| post(WindowInput::FolderChosen(id, choice))
    };
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        post(FolderChoice::Failed);
        return;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    // The pane windows share one title; the preferences pane is their owner.
    let owner = app
        .windows()
        .iter()
        .find(|window| window.title().to_string() == tessera_ui::application::ICED_PANE_TITLE);
    let Some(owner) = owner else {
        post(FolderChoice::Failed);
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
        post(choice);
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

/// The shared Windows chooser over the preferences window.
#[cfg(windows)]
fn choose_windows(initial: Option<PathBuf>) -> FolderChoice {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    // shortcut: title search instead of a native handle from winit, as the HUD dress does.
    let title: Vec<u16> = "Tessera\0".encode_utf16().collect();
    // SAFETY: `title` is valid NUL-terminated UTF-16 and no other pointer is passed.
    let owner = unsafe { FindWindowW(None, windows::core::PCWSTR(title.as_ptr())) }.ok();
    tessera_ui_platform_windows::folder::choose_folder(owner, initial)
}
