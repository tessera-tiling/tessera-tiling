// SPDX-License-Identifier: GPL-3.0-or-later
//! The Sync folder chooser, unshown: the real panel constructor configures a directory-only
//! chooser, the real response mapping answers cancel and failure without a user, and the real
//! URL parsing round-trips a directory and rejects a remote URL. The accept-with-selection leg
//! and the modal sheet itself need a user, so they stay out: nothing here shows a modal.
//!
//! `harness = false`: `NSOpenPanel` only exists on the process main thread. It opens no window
//! and needs no Accessibility grant: creating a panel never draws it.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::path::PathBuf;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSBackingStoreType, NSModalResponseAbort, NSModalResponseCancel, NSModalResponseOK,
        NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};
    use tessera_ui::preferences::window_controller::FolderChoice;
    use tessera_ui_macos::peers::focus_in_for_test;
    use tessera_ui_macos::{folder_choice_for_test, folder_panel_for_test, folder_path_for_test};

    /// A scratch directory that exists for the panel to point at, removed at the end.
    fn scratch_dir() -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tessera-sync-folder-panel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    /// The chooser is directory-only: no files, one directory, no creation.
    fn the_panel_is_directory_only(mtm: MainThreadMarker) {
        let panel = folder_panel_for_test(mtm, None);
        assert!(!panel.canChooseFiles(), "the panel must not take files");
        assert!(
            panel.canChooseDirectories(),
            "the panel must take directories"
        );
        assert!(
            !panel.allowsMultipleSelection(),
            "the panel must take one directory"
        );
        assert!(
            !panel.canCreateDirectories(),
            "the panel must not create directories"
        );
        println!("test panel_is_directory_only ... ok");
    }

    /// The initial directory the Sync page passes reaches the panel unchanged.
    fn the_initial_directory_reaches_the_panel(mtm: MainThreadMarker) {
        let dir = scratch_dir();
        let panel = folder_panel_for_test(mtm, Some(dir.clone()));
        let back = panel
            .directoryURL()
            .and_then(|url| folder_path_for_test(&url))
            .expect("the panel keeps the initial directory");
        assert_eq!(
            std::fs::canonicalize(&back).expect("a real directory"),
            std::fs::canonicalize(&dir).expect("a real directory"),
            "the panel URL round-trips the initial directory"
        );
        std::fs::remove_dir_all(&dir).ok();
        println!("test initial_directory_reaches_the_panel ... ok");
    }

    /// Cancel answers cancellation, anything unexpected answers failure, and OK with no
    /// selection (the sheet closed with nothing picked) answers failure, never a guess.
    fn the_responses_answer_without_a_user(mtm: MainThreadMarker) {
        let panel = folder_panel_for_test(mtm, None);
        assert!(
            matches!(
                folder_choice_for_test(NSModalResponseCancel, &panel),
                FolderChoice::Cancelled
            ),
            "cancel stays cancellation"
        );
        assert!(
            matches!(
                folder_choice_for_test(NSModalResponseAbort, &panel),
                FolderChoice::Failed
            ),
            "an unexpected response stays a failure"
        );
        assert!(
            matches!(
                folder_choice_for_test(NSModalResponseOK, &panel),
                FolderChoice::Failed
            ),
            "OK with nothing picked must not invent a directory"
        );
        println!("test responses_answer_without_a_user ... ok");
    }

    /// A file URL parses back to its directory; a remote URL parses to nothing.
    fn the_urls_parse_losslessly() {
        let dir = scratch_dir();
        let url = NSURL::fileURLWithPath(&NSString::from_str(&dir.to_string_lossy()));
        assert!(url.isFileURL(), "the fixture is a file URL");
        let back = folder_path_for_test(&url).expect("a file URL parses");
        assert_eq!(
            std::fs::canonicalize(&back).expect("a real directory"),
            std::fs::canonicalize(&dir).expect("a real directory"),
            "a file URL keeps its directory"
        );
        let remote = NSURL::URLWithString(&NSString::from_str("https://tesseratiling.app/buy"))
            .expect("a remote URL");
        assert!(!remote.isFileURL(), "the fixture is not a file URL");
        assert!(
            folder_path_for_test(&remote).is_none(),
            "a remote URL is no local directory"
        );
        std::fs::remove_dir_all(&dir).ok();
        println!("test urls_parse_losslessly ... ok");
    }

    /// The focus the sheet steals comes back to the field the state names: the primitive the
    /// refresh-after-answer path runs, on a window that is never ordered front.
    fn the_focus_comes_back_to_the_field(mtm: MainThreadMarker) {
        // SAFETY: a plain titled window on the main thread, released by `close`; it is never
        // ordered front, so nothing draws.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                <NSWindow as objc2::MainThreadOnly>::alloc(mtm),
                NSRect::new(NSPoint::ZERO, NSSize::new(400.0, 120.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is closed by the test, which keeps its own reference.
        unsafe { window.setReleasedWhenClosed(false) };
        let field = NSTextField::initWithFrame(
            <NSTextField as objc2::MainThreadOnly>::alloc(mtm),
            NSRect::new(NSPoint::ZERO, NSSize::new(300.0, 22.0)),
        );
        field.setEditable(true);
        window
            .contentView()
            .expect("a content view")
            .addSubview(&field);
        // The sheet held the focus: the content view answers now.
        assert!(
            window.makeFirstResponder(Some(window.contentView().expect("a content view").as_ref())),
            "the content view takes the focus first"
        );
        assert!(focus_in_for_test(&field), "the field takes the focus back");
        // The field being edited owns the field editor, which only the edited field has.
        let focused = field.currentEditor().is_some()
            && window
                .firstResponder()
                .and_then(|responder| responder.downcast::<NSView>().ok())
                .is_some_and(|focus| focus.isDescendantOf(&field));
        assert!(focused, "the focus is back on the field");
        window.close();
        println!("test focus_comes_back_to_the_field ... ok");
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        the_panel_is_directory_only(mtm);
        the_initial_directory_reaches_the_panel(mtm);
        the_responses_answer_without_a_user(mtm);
        the_urls_parse_losslessly();
        the_focus_comes_back_to_the_field(mtm);
    }
}

#[cfg(target_os = "macos")]
pub use native::run;
