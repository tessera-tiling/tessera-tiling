// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the folder chooser of Windows over a window of the test, and over Preferences.
//! Needs a Windows desktop that nobody uses; elsewhere it is UNRUN.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::common::{
    self,
    uia::{
        has_named_element, invoke_button, live_window, process_window, pump_for, tree_dump,
        wait_until, with_uia,
    },
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::window_controller::FolderChoice;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_platform_windows::folder::choose_folder;
use tessera_ui_test_support::test_support::extension::{
    FAKE_CHOOSE, FAKE_SECTION, offer_fake_page, register_fake_extension,
};
use tessera_ui_test_support::windows_live::answer_dialog;
use tessera_ui_test_support::{assert_eq, needs_disposable_desktop};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationValuePattern,
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_InvokePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Controls::{EM_REPLACESEL, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GW_OWNER, GetWindow, IsWindow, SendMessageW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, w};

const TIMEOUT: Duration = Duration::from_secs(10);
/// UI Automation names a control of a dialog by its number: `IDOK`, `IDCANCEL` and `edt1`.
const SELECT: &str = "1";
const CANCEL: &str = "2";
const FOLDER: &str = "1152";

/// A folder of one test, removed with everything in it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(case: &str) -> Self {
        needs_disposable_desktop(case);
        let name = format!("tessera-folder-chooser-{case}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("a folder of the test");
        Self(path)
    }

    fn folder(&self, name: impl AsRef<Path>) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(&path).expect("a folder of the test");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{} stays: {error}", self.0.display());
        }
    }
}

/// Runs `act` on the control of `dialog` with this type and automation id, once it is there.
fn on_control(
    dialog: HWND,
    kind: UIA_CONTROLTYPE_ID,
    id: &str,
    act: impl Fn(&IUIAutomationElement) -> windows::core::Result<()>,
) {
    let done = wait_until(TIMEOUT, || {
        with_uia(dialog, |automation, root| {
            // SAFETY: plain calls on live elements, in the apartment of `with_uia`.
            unsafe {
                let of_kind = automation
                    .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))?;
                let controls = root.FindAll(TreeScope_Descendants, &of_kind)?;
                for index in 0..controls.Length()? {
                    let control = controls.GetElement(index)?;
                    if control.CurrentAutomationId()?.display().to_string() == id {
                        return act(&control).map(Some);
                    }
                }
                Ok(None)
            }
        })
        .flatten()
    });
    if done.is_none() {
        panic!("no such control in the dialog: {}", tree_dump(dialog));
    }
}

fn press(dialog: HWND, button: &str) {
    on_control(dialog, UIA_ButtonControlTypeId, button, |control| {
        // SAFETY: the pattern acts on the live button.
        unsafe {
            let invoke =
                control.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?;
            // The dialog can close before the call answers. `answer_dialog` reports a press
            // that left it open.
            let _ = invoke.Invoke();
        }
        Ok(())
    });
}

/// Types `name` into the field of the folder, as a user does. The dialog can ignore a text that the
/// value pattern sets, although the field shows it.
fn name_folder(dialog: HWND, name: &str) {
    on_control(dialog, UIA_EditControlTypeId, FOLDER, |control| {
        // SAFETY: the field is live and of this process, and `text` lives through the calls.
        unsafe {
            let field =
                control.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
            let window = control.CurrentNativeWindowHandle()?;
            let text = HSTRING::from(name);
            SendMessageW(window, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            SendMessageW(
                window,
                EM_REPLACESEL,
                Some(WPARAM(1)),
                Some(LPARAM(text.as_ptr() as isize)),
            );
            // The dialog writes the name of the start folder when it has read it.
            pump_for(Duration::from_millis(500));
            if field.CurrentValue()?.display().to_string() == name {
                Ok(())
            } else {
                Err(windows::core::Error::empty())
            }
        }
    });
}

/// A window handle as a number, which another thread can take.
fn number(window: HWND) -> usize {
    window.0 as usize
}

/// `dialog` belongs to `window`, and `window` takes no input.
fn assert_modal_over(dialog: HWND, window: usize) {
    // SAFETY: plain queries about a live dialog and its owner.
    unsafe {
        let owner = GetWindow(dialog, GW_OWNER).expect("the dialog has an owner");
        assert_eq!(number(owner), window, "the owner of the dialog");
        assert!(!IsWindowEnabled(owner).as_bool(), "the owner takes input");
    }
}

/// Opens the chooser at `initial` over a window of the test and lets `answer` close it.
fn choose(initial: Option<PathBuf>, answer: impl FnOnce(HWND) + Send) -> FolderChoice {
    let _live = live_window();
    // SAFETY: the class is one of the system and the texts are static; this thread owns the window.
    let window = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Folder chooser test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            400,
            300,
            None,
            None,
            None,
            None,
        )
    }
    .expect("a window of the test");
    let owner = number(window);
    let (choice, ()) = answer_dialog(
        || choose_folder(Some(window), initial),
        move |dialog| {
            assert_modal_over(dialog, owner);
            answer(dialog);
        },
    );
    // SAFETY: a plain query about the live window.
    let enabled = unsafe { IsWindowEnabled(window) }.as_bool();
    assert!(enabled, "the owner takes input again");
    choice
}

/// Opens the chooser at `start` and chooses the folder `name` in it, by its name alone.
fn assert_chosen(start: PathBuf, name: &'static str) {
    let expected = start.join(name).canonicalize().expect("the folder exists");
    let directory = std::env::current_dir().expect("a working directory");
    let choice = choose(Some(start), move |dialog| {
        name_folder(dialog, name);
        press(dialog, SELECT);
    });
    let FolderChoice::Selected(path) = choice else {
        panic!("{choice:?} in place of {}", expected.display());
    };
    assert_eq!(path.canonicalize().expect("the chosen folder"), expected);
    assert_eq!(
        std::env::current_dir().expect("a working directory"),
        directory,
        "the chooser leaves the working directory"
    );
}

/// Opens the chooser at `initial` and cancels it. `answer_dialog` fails on a second dialog.
fn assert_cancelled(initial: PathBuf) {
    let choice = choose(Some(initial), |dialog| press(dialog, CANCEL));
    assert!(matches!(choice, FolderChoice::Cancelled), "{choice:?}");
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn a_folder_in_the_start_folder_is_chosen() {
    let scratch = Scratch::new("choose");
    scratch.folder("Chosen");
    assert_chosen(scratch.0.clone(), "Chosen");
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn names_that_are_not_latin_are_kept() {
    let scratch = Scratch::new("names");
    let start = scratch.folder("Έγγραφα");
    scratch.folder("Έγγραφα/文書 папка");
    assert_chosen(start, "文書 папка");
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn a_cancelled_chooser_opens_no_second_one() {
    let scratch = Scratch::new("cancel");
    assert_cancelled(scratch.0.clone());
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn a_removed_start_folder_does_not_stop_the_chooser() {
    let scratch = Scratch::new("removed");
    let removed = scratch.folder("removed");
    std::fs::remove_dir(&removed).expect("the folder goes away");
    assert_cancelled(removed);
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn a_start_folder_over_260_characters_does_not_stop_the_chooser() {
    let scratch = Scratch::new("long");
    let part = "a".repeat(100);
    let long = scratch.folder([&part, &part, &part].iter().collect::<PathBuf>());
    assert!(long.as_os_str().len() > 260);
    assert_cancelled(long);
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn preferences_owns_its_chooser_and_a_cancel_changes_nothing() {
    needs_disposable_desktop("preferences_owns_its_chooser_and_a_cancel_changes_nothing");
    let _live = live_window();
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(register_fake_extension());
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    offer_fake_page(&mut model);
    let snapshot = model.clone();
    let sent: common::Sent = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&sent);
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            sink.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(FAKE_SECTION));
    let window = wait_until(TIMEOUT, process_window).expect("the window appears");
    wait_until(TIMEOUT, || {
        has_named_element(window, FAKE_CHOOSE).then_some(())
    })
    .expect("the button is on the page");

    let owner = number(window);
    let closed = AtomicBool::new(false);
    answer_dialog(
        || {
            // The press can answer before the dialog opens or after it closes.
            invoke_button(window, FAKE_CHOOSE);
            let _ = wait_until(3 * TIMEOUT, || closed.load(Ordering::SeqCst).then_some(()));
            // Time for a second dialog, which would be a failure.
            pump_for(Duration::from_secs(1));
        },
        |dialog| {
            assert_modal_over(dialog, owner);
            press(dialog, CANCEL);
            // SAFETY: a plain query; a closed window is no window.
            let gone = || (!unsafe { IsWindow(Some(dialog)) }.as_bool()).then_some(());
            wait_until(TIMEOUT, gone).expect("the dialog closes");
            closed.store(true, Ordering::SeqCst);
        },
    );
    // SAFETY: a plain query about the live window.
    let enabled = unsafe { IsWindowEnabled(window) }.as_bool();
    assert!(enabled, "Preferences takes input again");
    assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());
}
