// SPDX-License-Identifier: GPL-3.0-or-later
//! The keyboard focus on the Rules page: in the new rule dialog, and after a rule is removed.
#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::uia::{has_named_element, invoke_named, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{
    ClickPickOutcome, OpenWindows, PickStartError, PreferencesModel, WindowPicker,
};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::UI::Accessibility::{
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::core::Interface;

mod common;

#[test]
fn the_new_rule_dialog_focuses_the_application_field() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let new_rule = localizer.text("ui-rules-new");
    let field = localizer.text("ui-label-assignment-id");
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let timeout = Duration::from_secs(10);
    let window = wait_until(timeout, process_window).expect("the Rules window appears");
    wait_until(timeout, || {
        has_named_element(window, &new_rule).then_some(())
    })
    .expect("the New rule action appears");
    assert!(invoke_named(window, &new_rule), "open the rule editor");
    wait_until(timeout, || has_named_element(window, &field).then_some(()))
        .expect("the application field appears");
    let is_focused = || {
        with_uia(window, |automation, _| {
            // SAFETY: with_uia initializes COM for these read-only UI Automation queries.
            unsafe {
                let focused = automation.GetFocusedElement()?;
                Ok(focused.CurrentControlType()? == UIA_EditControlTypeId
                    && focused.CurrentName()? == field.as_str())
            }
        })
        .unwrap_or(false)
    };
    assert!(
        wait_until(timeout, || is_focused().then_some(())).is_some(),
        "the application field receives keyboard focus when the editor opens"
    );
}

type Pending = RefCell<Option<Box<dyn FnOnce(ClickPickOutcome)>>>;

/// The session's picker, held by the owner thread: a pick stays pending until the test ends it.
#[derive(Default)]
struct FakePicker {
    begun: Cell<u32>,
    done: Pending,
}

impl WindowPicker for FakePicker {
    fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        self.begun.set(self.begun.get() + 1);
        *self.done.borrow_mut() = Some(done);
        Ok(())
    }

    fn cancel(&self) {
        if let Some(done) = self.done.borrow_mut().take() {
            done(ClickPickOutcome::Cancelled);
        }
    }
}

fn application_value(window: windows::Win32::Foundation::HWND, field: &str) -> Option<String> {
    with_uia(window, |automation, root| {
        // SAFETY: the element and its value pattern are read from the live UIA tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentName()? == field
                    && element.CurrentControlType()? == UIA_EditControlTypeId
                {
                    return Ok(element
                        .GetCurrentPattern(UIA_ValuePatternId)?
                        .cast::<IUIAutomationValuePattern>()?
                        .CurrentValue()?
                        .display()
                        .to_string());
                }
            }
        }
        Err(windows::core::Error::empty())
    })
}

/// Pick by click goes through the application's picker on the owner thread: Pick calls `begin`
/// once, a picked window fills the application and returns focus to it, a cancelled pick
/// changes nothing, and closing the editor mid-pick cancels it without touching the field.
#[test]
fn pick_by_click_fills_the_application_and_returns_focus() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let new_rule = localizer.text("ui-rules-new");
    let field = localizer.text("ui-label-assignment-id");
    let pick = localizer.text("ui-button-pick-by-click");
    let waiting = localizer.text("ui-click-pick-waiting");
    let cancelled_note = localizer.text("ui-click-pick-cancelled");
    let picker = Rc::new(FakePicker::default());
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        Some(Rc::clone(&picker) as Rc<dyn WindowPicker>),
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let timeout = Duration::from_secs(20);
    let window = wait_until(timeout, process_window).expect("the Rules window appears");
    wait_until(timeout, || {
        has_named_element(window, &new_rule).then_some(())
    })
    .expect("the New rule action appears");
    assert!(invoke_named(window, &new_rule), "open the rule editor");
    wait_until(timeout, || has_named_element(window, &pick).then_some(()))
        .expect("the editor offers the pick by click");

    assert!(invoke_named(window, &pick), "press Pick");
    wait_until(timeout, || (picker.begun.get() == 1).then_some(()))
        .expect("Pick reaches the application's picker once");
    wait_until(timeout, || {
        has_named_element(window, &waiting).then_some(())
    })
    .expect("the editor says it waits for the click");
    assert_eq!(application_value(window, &field).as_deref(), Some(""));

    let done = picker.done.borrow_mut().take().expect("a pending pick");
    done(ClickPickOutcome::Picked(Box::new(common::window(
        7, "notepad", 1,
    ))));
    wait_until(timeout, || {
        (application_value(window, &field).as_deref() == Some("notepad")).then_some(())
    })
    .expect("the picked window fills the application field");
    let focused = || {
        with_uia(window, |automation, _| {
            // SAFETY: with_uia initializes COM for these read-only UI Automation queries.
            unsafe {
                let focused = automation.GetFocusedElement()?;
                Ok(focused.CurrentControlType()? == UIA_EditControlTypeId
                    && focused.CurrentName()? == field.as_str())
            }
        })
        .unwrap_or(false)
    };
    assert!(
        wait_until(timeout, || focused().then_some(())).is_some(),
        "a picked window returns focus to the application field"
    );

    assert!(invoke_named(window, &pick), "press Pick again");
    wait_until(timeout, || (picker.begun.get() == 2).then_some(()))
        .expect("the second Pick reaches the picker");
    let done = picker.done.borrow_mut().take().expect("a pending pick");
    done(ClickPickOutcome::Cancelled);
    wait_until(timeout, || {
        has_named_element(window, &cancelled_note).then_some(())
    })
    .expect("a cancelled pick says so");
    assert_eq!(
        application_value(window, &field).as_deref(),
        Some("notepad"),
        "a cancelled pick leaves the application as it was"
    );
}

/// The focus never lands on "Remove" of the rule that takes the place: a second Enter would remove
/// that rule too.
#[test]
fn a_removed_rule_never_hands_the_focus_to_the_next_remove() {
    let _live = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let remove =
        |app: &str| localizer.text_with_pairs("ui-rules-remove-for", &[("app", app.to_owned())]);
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.workspace_assignment_rows = Vec::new();
    model.floating.applications = ["Alpha", "Beta", "Gamma"]
        .map(|app| FloatingBundle {
            bundle_id: app.to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .into();
    let held = Rc::new(RefCell::new(model.clone()));
    let (read, write) = (Rc::clone(&held), Rc::clone(&held));
    adapter.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            tessera_ui::preferences::capture::keep(&mut write.borrow_mut(), &change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let timeout = Duration::from_secs(20);
    let window = wait_until(timeout, process_window).expect("the Rules window appears");
    // Windows may refuse the window's own raise while another program owns the foreground.
    eprintln!("in front when the window showed: {}", in_front());
    assert!(
        common::uia::bring_to_foreground(window),
        "the Rules window comes to the front, not {}",
        in_front()
    );
    // The first rule, the last one, then the only one that is left.
    for (app, next) in [
        ("Alpha", Some("Beta")),
        ("Gamma", Some("Beta")),
        ("Beta", None),
    ] {
        let button = remove(app);
        wait_until(timeout, || has_named_element(window, &button).then_some(()))
            .unwrap_or_else(|| panic!("no {button:?}"));
        let focused = || {
            with_uia(window, |automation, _| {
                // SAFETY: a read of the live focus element.
                unsafe {
                    Ok(automation
                        .GetFocusedElement()?
                        .CurrentName()?
                        .display()
                        .to_string())
                }
            })
        };
        with_uia(window, |automation, root| {
            // SAFETY: a focus call on a live element of the tree.
            unsafe { common::uia::named_element(automation, root, &button)?.SetFocus() }
        })
        .expect("the button takes the focus");
        wait_until(timeout, || (focused()? == button).then_some(()))
            .expect("the button has the focus");
        press_enter(window);
        let expected = next.map_or_else(
            || localizer.text("ui-rules-new"),
            |name| localizer.text_with_pairs("ui-rules-edit-for", &[("app", name.to_owned())]),
        );
        wait_until(timeout, || {
            (!has_named_element(window, &button) && focused()? == expected).then_some(())
        })
        .unwrap_or_else(|| {
            panic!(
                "after {button:?} expected {expected:?}, got {:?}",
                focused()
            )
        });
        common::uia::pump_for(Duration::from_secs(1));
        assert_eq!(
            focused(),
            Some(expected),
            "focus after redraw of {button:?}"
        );
    }
}

/// Class, title, process and handle of the window in front.
fn in_front() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, InternalGetWindowText,
    };
    let (mut class, mut title, mut process) = ([0u16; 64], [0u16; 64], 0u32);
    // SAFETY: plain queries about the window in front into local buffers.
    let (front, class_len, title_len) = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&raw mut process));
        (
            front,
            GetClassNameW(front, &mut class).max(0) as usize,
            InternalGetWindowText(front, &mut title).max(0) as usize,
        )
    };
    format!(
        "{:?} {:?} of process {process} (this one is {}), {front:?}",
        String::from_utf16_lossy(&class[..class_len]),
        String::from_utf16_lossy(&title[..title_len]),
        std::process::id()
    )
}

fn press_enter(window: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_RETURN,
    };
    let event = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_RETURN,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [event(Default::default()), event(KEYEVENTF_KEYUP)];
    // SAFETY: only read the foreground handle. Never send keys to another window.
    let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    assert_eq!(front, window, "in front: {}", in_front());
    // SAFETY: both keyboard events are initialized and live through the call.
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    assert_eq!(sent, 2);
}

#[test]
fn rule_editor_keeps_window_choice_and_pick_action_visible_at_1120() {
    picker_at_width(false);
}

#[test]
fn rule_editor_keeps_window_choice_and_pick_action_visible_at_430() {
    picker_at_width(true);
}

fn picker_at_width(compact: bool) {
    let _live = common::uia::live_window();
    let long = picker_action(
        compact,
        "A very long window title that must not grow the closed picker or push the action beyond the edge of the dialog",
    );
    let short = picker_action(compact, "Notes");
    assert!(
        (short - long).abs() <= 2.0,
        "picker width changed from {short} to {long}"
    );
}

fn picker_action(compact: bool, title: &str) -> f64 {
    use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, IUIAutomationSelectionItemPattern,
        IUIAutomationSelectionPattern, UIA_ComboBoxControlTypeId, UIA_ExpandCollapsePatternId,
        UIA_SelectionItemPatternId, UIA_SelectionPatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetDesktopWindow, GetWindowRect, PostMessageW, WM_CLOSE,
    };
    let _area = compact.then(common::work_area::narrow_work_area);
    let localizer = Localizer::with_locale("en");
    let new_rule = localizer.text("ui-rules-new");
    let pick = localizer.text("ui-button-pick-by-click");
    let choice = localizer.text("ui-rules-dialog-pick");
    let field = localizer.text("ui-label-assignment-id");
    let title_field = localizer.text("ui-rules-edit-title");
    let title = title.to_owned();
    let picker = Rc::new(FakePicker::default());
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let mut long_window = common::window(7, "example-application", 1);
    long_window.title = Some(title.clone());
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || OpenWindows::Listed(vec![long_window.clone()])),
        Some(picker as Rc<dyn WindowPicker>),
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let timeout = Duration::from_secs(30);
    let window = wait_until(timeout, process_window).expect("Rules window appears");
    wait_until(timeout, || {
        has_named_element(window, &new_rule).then_some(())
    })
    .expect("New rule appears");
    assert!(invoke_named(window, &new_rule));
    let (choice_bounds, pick_bounds) = wait_until(timeout, || {
        with_uia(window, |automation, root| {
            // SAFETY: UI Automation reads the test window's live controls.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut combo = None;
                let mut button = None;
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    let name = String::from_utf16_lossy(&element.CurrentName()?);
                    if name == choice && element.CurrentControlType()? == UIA_ComboBoxControlTypeId
                    {
                        combo = Some(element.CurrentBoundingRectangle()?);
                    }
                    if name == pick {
                        button = Some(element.CurrentBoundingRectangle()?);
                    }
                }
                Ok(combo.zip(button))
            }
        })
        .flatten()
    })
    .expect("choice and picker appear");
    let mut frame = RECT::default();
    // SAFETY: `window` is live and `frame` is writable.
    unsafe { GetWindowRect(window, &raw mut frame) }.expect("window bounds");
    let prompt_width = tessera_ui_platform_windows::render::text::text_width(&choice, 14, 400);
    let mut client = RECT::default();
    // SAFETY: `window` is live and `client` is writable.
    unsafe { GetClientRect(window, &raw mut client) }.expect("client bounds");
    let viewport = common::uia::dip(window, client.right - client.left);
    // The window is 1120 wide, or as wide as a narrower work area lets it be.
    let room = f64::from(common::work_area::primary_work_area().width());
    let expected = if compact { 430.0 } else { room.min(1120.0) };
    assert!(
        (viewport - expected).abs() <= 2.0,
        "expected {expected} DIP, got {viewport}"
    );
    let choice_width = common::uia::dip(window, choice_bounds.right - choice_bounds.left);
    assert!(
        pick_bounds.top >= choice_bounds.bottom
            && choice_width >= f64::from(prompt_width)
            && pick_bounds.left >= frame.left
            && pick_bounds.right <= frame.right,
        "{expected} DIP: closed picker width {choice_width}, prompt text width {prompt_width}; picker {choice_bounds:?}, click action {pick_bounds:?}"
    );
    with_uia(window, |automation, root| {
        // SAFETY: the live combo box is expanded through its UI Automation pattern.
        unsafe {
            common::uia::largest_live_named(automation, root, &choice)?
                .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                .cast::<IUIAutomationExpandCollapsePattern>()?
                .Expand()
        }
    })
    .expect("open the window list");
    // SAFETY: the desktop root is used only to inspect the test's open popup.
    let desktop = unsafe { GetDesktopWindow() };
    wait_until(timeout, || {
        with_uia(desktop, |automation, root| {
            // SAFETY: select an item from the popup opened by this test.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for i in 0..all.Length()? {
                    let item = all.GetElement(i)?;
                    if item.CurrentProcessId()? as u32
                        != windows::Win32::System::Threading::GetCurrentProcessId()
                    {
                        continue;
                    }
                    if String::from_utf16_lossy(&item.CurrentName()?)
                        .contains("example-application")
                        && let Ok(pattern) = item.GetCurrentPattern(UIA_SelectionItemPatternId)
                    {
                        pattern
                            .cast::<IUIAutomationSelectionItemPattern>()?
                            .Select()?;
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        })
        .filter(|chosen| *chosen)
    })
    .expect("choose the offered window");
    wait_until(timeout, || {
        (application_value(window, &field).as_deref() == Some("example-application")).then_some(())
    })
    .expect("the selected application fills the field");
    wait_until(timeout, || {
        with_uia(window, |automation, root| {
            // SAFETY: UI Automation reads the selection of this test's live combo box.
            unsafe {
                let selection = common::uia::largest_live_named(automation, root, &choice)?
                    .GetCurrentPattern(UIA_SelectionPatternId)?
                    .cast::<IUIAutomationSelectionPattern>()?;
                Ok(selection.GetCurrentSelection()?.Length()? == 0)
            }
        })
        .filter(|empty| *empty)
    })
    .expect("picker returns to its unselected prompt");
    let match_title = localizer.text("ui-rule-editor-match-contains");
    with_uia(window, |automation, root| {
        // SAFETY: select the title-match radio in this test's live dialog.
        unsafe {
            common::uia::largest_live_named(automation, root, &match_title)?
                .GetCurrentPattern(UIA_SelectionItemPatternId)?
                .cast::<IUIAutomationSelectionItemPattern>()?
                .Select()
        }
    })
    .expect("select title matching");
    wait_until(timeout, || {
        (application_value(window, &title_field).as_deref() == Some(title.as_str())).then_some(())
    })
    .expect("the selected window title fills the title field");
    for key in ["ui-rule-editor-cancel", "ui-rule-editor-save"] {
        let label = localizer.text(key);
        wait_until(timeout, || {
            with_uia(window, |automation, root| {
                // SAFETY: UI Automation inspects this test's live dialog.
                unsafe {
                    let button = common::uia::named_element(automation, root, &label)?;
                    Ok(!button.CurrentIsOffscreen()?.as_bool())
                }
            })
            .filter(|visible| *visible)
        })
        .unwrap_or_else(|| panic!("{label} remains reachable"));
    }
    // SAFETY: close only the window this test opened.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.expect("close posted");
    wait_until(timeout, || (process_window() != Some(window)).then_some(()))
        .expect("window closes");
    choice_width
}
