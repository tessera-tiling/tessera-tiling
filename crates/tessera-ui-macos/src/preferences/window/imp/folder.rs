// SPDX-License-Identifier: GPL-3.0-or-later
//! The owner-bound directory chooser: one existing local directory, cancellation or failure.

use std::path::PathBuf;

use super::*;
use tessera_ui::preferences::window_controller::{FolderChoice, FolderChoiceId};

pub(super) type FolderSheet = (FolderChoiceId, Retained<objc2_app_kit::NSOpenPanel>);

fn retire_folder<T>(
    controller: &RefCell<WindowController>,
    sheet: &RefCell<Option<(FolderChoiceId, T)>>,
    end: impl FnOnce(T),
) {
    // A reply may already be queued. Release both borrows before calling AppKit.
    controller.borrow_mut().folder_owner_closed();
    if let Some((_, panel)) = sheet.take() {
        end(panel);
    }
}

impl App {
    pub(super) fn end_folder_sheet(&self) {
        retire_folder(&self.controller, &self.folder_sheet, |panel| {
            if let Some(owner) = panel.sheetParent() {
                owner.endSheet_returnCode(&panel, objc2_app_kit::NSModalResponseCancel);
            }
        });
    }

    /// Opens the directory chooser as a sheet of the preferences window and reports
    /// [`WindowInput::FolderChosen`]; with no window, or off macOS, it fails closed.
    pub(super) fn choose_folder(&self, id: FolderChoiceId, initial: Option<PathBuf>) {
        #[cfg(not(target_os = "macos"))]
        {
            let _ = initial;
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
        }
        #[cfg(target_os = "macos")]
        self.choose_folder_macos(id, initial);
    }

    #[cfg(target_os = "macos")]
    fn choose_folder_macos(&self, id: FolderChoiceId, initial: Option<PathBuf>) {
        use block2::RcBlock;

        let Some(mtm) = objc2::MainThreadMarker::new() else {
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
            return;
        };
        let Some(owner) = self.with_prefs(|prefs| Message::retain(prefs.window.native())) else {
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
            return;
        };
        let panel = folder_panel(mtm, initial.as_deref());
        let me = self.me.clone();
        self.folder_sheet
            .replace(Some((id, Retained::clone(&panel))));
        let block = RcBlock::new(move |response| {
            let Some(app) = me.upgrade() else { return };
            let Some((_, held)) = app
                .folder_sheet
                .borrow_mut()
                .take_if(|(pending, _)| *pending == id)
            else {
                return;
            };
            app.post(WindowInput::FolderChosen(
                id,
                choice_for_response(response, &held),
            ));
        });
        panel.beginSheetModalForWindow_completionHandler(&owner, &block);
    }
}

/// The unshown sheet panel: the real configuration and initial directory.
#[cfg(target_os = "macos")]
fn folder_panel(
    mtm: MainThreadMarker,
    initial: Option<&std::path::Path>,
) -> Retained<objc2_app_kit::NSOpenPanel> {
    let panel = objc2_app_kit::NSOpenPanel::openPanel(mtm);
    configure_panel(&panel, initial);
    panel
}

/// The directory-only configuration the sheet shows: one existing local directory.
#[cfg(target_os = "macos")]
fn configure_panel(panel: &objc2_app_kit::NSOpenPanel, initial: Option<&std::path::Path>) {
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(false);
    if let Some(url) = initial.and_then(directory_url) {
        panel.setDirectoryURL(Some(&url));
    }
}

/// The completion answer: what the user picked, the cancellation, or a failure.
#[cfg(target_os = "macos")]
fn choice_for_response(
    response: objc2_app_kit::NSModalResponse,
    panel: &objc2_app_kit::NSOpenPanel,
) -> FolderChoice {
    use objc2_app_kit::{NSModalResponseCancel, NSModalResponseOK};
    if response == NSModalResponseOK {
        chosen_directory(panel)
    } else if response == NSModalResponseCancel {
        FolderChoice::Cancelled
    } else {
        FolderChoice::Failed
    }
}

/// The unshown sheet panel, for tests: the real configuration and initial directory.
#[cfg(target_os = "macos")]
pub fn folder_panel_for_test(
    mtm: MainThreadMarker,
    initial: Option<PathBuf>,
) -> Retained<objc2_app_kit::NSOpenPanel> {
    folder_panel(mtm, initial.as_deref())
}

/// The real completion mapping, for tests: no sheet runs.
#[cfg(target_os = "macos")]
pub fn folder_choice_for_test(
    response: objc2_app_kit::NSModalResponse,
    panel: &objc2_app_kit::NSOpenPanel,
) -> FolderChoice {
    choice_for_response(response, panel)
}

/// The real URL parsing, for tests.
#[cfg(target_os = "macos")]
pub fn folder_path_for_test(url: &objc2_foundation::NSURL) -> Option<PathBuf> {
    url_to_path(url)
}

/// `path` as a file URL, without going through a lossy string.
#[cfg(target_os = "macos")]
fn directory_url(path: &std::path::Path) -> Option<Retained<objc2_foundation::NSURL>> {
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

#[cfg(test)]
mod tests;
