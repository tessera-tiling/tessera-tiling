// SPDX-License-Identifier: GPL-3.0-or-later
//! The owner-bound folder chooser: one existing local directory, cancellation or failure.

use std::path::PathBuf;

use tessera_ui::preferences::window_controller::FolderChoice;
use windows::Win32::Foundation::HWND;
use windows_pickers::FolderPicker;

/// Opens the modal folder chooser over `owner`, at `initial` when it is a directory.
pub fn choose_folder(owner: Option<HWND>, initial: Option<PathBuf>) -> FolderChoice {
    // The dialog needs a single-threaded apartment; a thread that has another one still tries.
    let _apartment = windows::core::init_sta().ok();
    let mut picker = FolderPicker::new();
    if let Some(initial) = initial.filter(|path| path.is_dir()) {
        picker = picker.folder(initial);
    }
    match picker.show_for_hwnd(owner.map_or(std::ptr::null_mut(), |owner| owner.0)) {
        Ok(Some(path)) if path.is_dir() => FolderChoice::Selected(path),
        Ok(None) => FolderChoice::Cancelled,
        _ => FolderChoice::Failed,
    }
}
