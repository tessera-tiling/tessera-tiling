// SPDX-License-Identifier: GPL-3.0-or-later
//! The core's reset-layouts question, as a reader meets it on Windows: a WinUI 3 `ContentDialog`
//! in the live preferences window's UI Automation tree (not a `TeachingTip` or a drawn panel),
//! with the core's title and buttons; Escape closes it and the action returns
//! without a change. The dialog shows as a popup named by its title, with the template parts
//! only a `ContentDialog` has (`ContentScrollViewer`, `PrimaryButton`, `CloseButton`).
//! The add-to-cycle sheet shows the same way: its own `Sheet` peer hosted in an in-window
//! `ContentDialog`, never a separate Win32 window.
//! Needs a Windows desktop session. Off Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;

use std::rc::Rc;
use std::thread;
use std::time::Duration;

use common::uia::{
    bring_to_foreground, has_named_element, invoke_named, process_window, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost, RESET_LAYOUTS_ACTION};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_ButtonControlTypeId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, IsWindowEnabled, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const APPEAR: Duration = Duration::from_secs(30);

/// `class|automation id|name` of every element when `title` is present.
/// The outer `None` means the UI Automation query did not complete.
fn dialog_snapshot(title: &str) -> Option<Option<Vec<String>>> {
    let window = process_window()?;
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let everything = automation.CreateTrueCondition()?;
            let elements = root.FindAll(TreeScope_Descendants, &everything)?;
            let mut seen = Vec::new();
            let mut shown = false;
            for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                let name = String::from_utf16_lossy(&element.CurrentName()?);
                seen.push(format!(
                    "{}|{}|{}",
                    String::from_utf16_lossy(&element.CurrentClassName()?),
                    String::from_utf16_lossy(&element.CurrentAutomationId()?),
                    name
                ));
                shown |= name == title;
            }
            Ok(shown.then_some(seen))
        }
    })
}

/// The part of its template that only a `ContentDialog` has.
const TEMPLATE_PART: &str = "ScrollViewer|ContentScrollViewer|";

/// The elements once the dialog named `title` is whole: its popup comes into the tree before the
/// parts of its template.
fn whole_dialog(title: &str) -> Option<Vec<String>> {
    let mut last = None;
    wait_until(APPEAR, || {
        last = dialog_snapshot(title).flatten().or(last.take());
        let whole = last.as_ref()?.iter().any(|part| part == TEMPLATE_PART);
        whole.then_some(())
    });
    last
}
fn visible_content_in_popup(
    window: windows::Win32::Foundation::HWND,
    title: &str,
    names: &[String],
) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: UI Automation reads the live popup and its descendants.
        unsafe {
            let condition = automation.CreateTrueCondition()?;
            let all = root.FindAll(TreeScope_Descendants, &condition)?;
            for index in 0..all.Length()? {
                let popup = all.GetElement(index)?;
                if popup.CurrentClassName()? != "Popup" || popup.CurrentName()? != title {
                    continue;
                }
                let content = popup.FindAll(TreeScope_Descendants, &condition)?;
                for child in 0..content.Length()? {
                    let item = content.GetElement(child)?;
                    if !item.CurrentIsOffscreen()?.as_bool()
                        && names.iter().any(|name| {
                            item.CurrentName()
                                .is_ok_and(|current| current == name.as_str())
                        })
                    {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

/// Whether the keyboard focus is on one of the `ContentDialog`'s own buttons.
fn dialog_has_focus(window: windows::Win32::Foundation::HWND) -> bool {
    with_uia(window, |automation, _| {
        // SAFETY: UI Automation reads the live focus element.
        let id = unsafe { automation.GetFocusedElement()?.CurrentAutomationId()? };
        Ok(["PrimaryButton", "SecondaryButton", "CloseButton"]
            .contains(&String::from_utf16_lossy(&id).as_str()))
    })
    .unwrap_or(false)
}

/// Whether the keyboard focus is inside the sheet: an element under the popup named `title`.
fn sheet_has_focus(window: windows::Win32::Foundation::HWND, title: &str) -> bool {
    with_uia(window, |automation, _| {
        // SAFETY: UI Automation reads the live focus element and walks up its ancestors.
        unsafe {
            let walker = automation.RawViewWalker()?;
            let mut element = automation.GetFocusedElement()?;
            for _ in 0..64 {
                if String::from_utf16_lossy(&element.CurrentName()?) == title {
                    return Ok(true);
                }
                match walker.GetParentElement(&element) {
                    Ok(parent) => element = parent,
                    Err(_) => break,
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

#[test]
fn the_reset_layouts_question_is_a_content_dialog() {
    let _live = crate::common::uia::live_window();
    let localizer = Rc::new(Localizer::with_locale("en"));
    let title = localizer.text("ui-reset-layouts-confirm-title");
    let confirm = localizer.text("ui-reset-layouts-confirm");
    let cancel = localizer.text("ui-reset-layouts-cancel");

    // The action blocks until the question is answered, so the reader's side runs on a thread.
    let reader = {
        let (title, cancel) = (title.clone(), cancel.clone());
        thread::spawn(move || {
            let seen = whole_dialog(&title);
            eprintln!("reader: dialog seen = {}", seen.is_some());
            // The question is modal through the ContentDialog alone: the window under it stays
            // enabled, or no click or Escape reaches the dialog.
            // SAFETY: a plain query of a window handle of this process.
            let enabled =
                process_window().map(|window| unsafe { IsWindowEnabled(window) }.as_bool());
            // Escape reaches the dialog only as keyboard input: the window must be in front, as a
            // user's click puts it (Windows' foreground lock may refuse the window's own raise
            // to a process that does not own the foreground), and the dialog must hold the
            // focus, which it takes only once it has opened, after it shows in the tree.
            let dismissed = seen.is_some()
                && process_window().is_some_and(|window| {
                    // SAFETY: `GetForegroundWindow` only reads the foreground window handle.
                    let in_front = unsafe { GetForegroundWindow() } == window;
                    eprintln!("reader: window in front when the dialog showed = {in_front}");
                    bring_to_foreground(window)
                        && wait_until(APPEAR, || dialog_has_focus(window).then_some(())).is_some()
                        && press_escape()
                })
                && wait_until(Duration::from_secs(3), || {
                    matches!(dialog_snapshot(&title), Some(None)).then_some(())
                })
                .is_some();
            if !dismissed {
                // Release the blocked action even when the Escape assertion fails.
                if let Some(window) = process_window() {
                    invoke_named(window, &cancel);
                }
            }
            (seen, enabled, dismissed)
        })
    };

    let adapter = Win32RuntimeAdapter::new();
    let model = PreferencesModel::new(&localizer);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    eprintln!("main: asking");
    adapter.activate_action(RESET_LAYOUTS_ACTION);
    eprintln!("main: answered");

    let (seen, enabled, closed) = reader.join().expect("the reader thread ends");
    assert_eq!(
        enabled,
        Some(true),
        "the window stays enabled under the question"
    );
    let seen = seen.expect("the question appears in the preferences window");
    for part in [
        format!("Popup||{title}"),
        TEMPLATE_PART.to_owned(),
        format!("Button|PrimaryButton|{confirm}"),
        format!("Button|CloseButton|{cancel}"),
    ] {
        assert!(
            seen.contains(&part),
            "the question is a ContentDialog: no `{part}` in {seen:?}"
        );
    }
    assert!(closed, "Escape dismisses the ContentDialog");
}

#[test]
fn the_add_to_cycle_sheet_is_an_in_window_content_dialog() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let title = localizer.text("ui-layouts-add-title");
    let add = localizer.text("ui-layouts-add-layout");

    let layout_names: Vec<_> = tessera_ui::preferences::LAYOUT_ENTRIES
        .iter()
        .map(|entry| localizer.text(tessera_ui::preferences::layout_message(entry.id).as_str()))
        .collect();
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(tessera_ui_windows::platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));

    let window = wait_until(APPEAR, process_window).expect("the Layouts window appears");
    wait_until(APPEAR, || has_named_element(window, &add).then_some(()))
        .expect("the add row is on the Layouts page");
    assert!(invoke_named(window, &add), "the add row opens the sheet");

    let seen = whole_dialog(&title).expect("the sheet appears in the preferences window");
    // The sheet's own `Sheet` peer, hosted in an in-window `ContentDialog`: the popup named by
    // the sheet's title, and the template part only a `ContentDialog` has — never a Win32
    // window of its own.
    for part in [format!("Popup||{title}"), TEMPLATE_PART.to_owned()] {
        assert!(
            seen.contains(&part),
            "the sheet is a ContentDialog: no `{part}` in {seen:?}"
        );
    }
    let title_text = format!("|{title}");
    let headings: Vec<_> = seen
        .iter()
        .filter(|part| part.starts_with("TextBlock|") && part.ends_with(&title_text))
        .collect();
    assert_eq!(
        headings.len(),
        1,
        "the sheet shows its title once: {seen:?}"
    );
    let close = format!("|{}", localizer.text("ui-button-close"));
    assert!(
        seen.iter()
            .any(|part| part.starts_with("Button|") && part.ends_with(&close)),
        "the sheet has its Close button: {seen:?}"
    );
    // SAFETY: a plain query of a window handle of this process.
    let enabled = unsafe { IsWindowEnabled(window) };
    assert!(
        enabled.as_bool(),
        "the window stays enabled under the in-window sheet"
    );

    // Escape reaches the sheet only as keyboard input: the window must be in front (Windows'
    // foreground lock may refuse a bare raise while another window holds the foreground) and
    // the focus inside the sheet, which it takes only once the dialog has opened.
    assert!(
        bring_to_foreground(window)
            && wait_until(APPEAR, || sheet_has_focus(window, &title).then_some(())).is_some(),
        "the sheet holds the keyboard focus in the window in front"
    );
    assert!(press_escape(), "the Escape key is sent");
    wait_until(Duration::from_secs(3), || {
        matches!(dialog_snapshot(&title), Some(None)).then_some(())
    })
    .expect("Escape dismisses the sheet");

    let focus_restored = wait_until(APPEAR, || {
        with_uia(window, |automation, _| {
            // SAFETY: UI Automation reads the live focus element of the open window.
            unsafe {
                let focused = automation.GetFocusedElement()?;
                Ok(focused.CurrentControlType()? == UIA_ButtonControlTypeId
                    && focused.CurrentName()? == add.as_str())
            }
        })
        .filter(|ok| *ok)
    });
    assert!(
        focus_restored.is_some(),
        "closing the sheet restores keyboard focus to the add row"
    );

    assert!(invoke_named(window, &add), "the add row answers again");
    let reopened = whole_dialog(&title).expect("the sheet opens again");
    assert!(
        reopened
            .iter()
            .any(|part| part.starts_with("Button|") && part.ends_with(&close)),
        "the reopened sheet contains its close button: {reopened:?}"
    );
    assert!(
        wait_until(APPEAR, || visible_content_in_popup(
            window,
            &title,
            &layout_names
        )
        .then_some(()))
        .is_some(),
        "the reopened sheet shows a layout choice inside its popup"
    );
    assert!(
        bring_to_foreground(window)
            && wait_until(APPEAR, || sheet_has_focus(window, &title).then_some(())).is_some(),
        "the reopened sheet holds focus"
    );
    assert!(press_escape(), "Escape reaches the reopened sheet");
    wait_until(Duration::from_secs(3), || {
        matches!(dialog_snapshot(&title), Some(None)).then_some(())
    })
    .expect("Escape dismisses the reopened sheet");
}
#[test]
fn the_rule_editor_reopens_after_cancel_and_escape_closes_it() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let new_rule = localizer.text("ui-rules-new");
    let field = localizer.text("ui-label-assignment-id");
    let title = localizer.text("ui-rules-dialog-new");
    let popup = format!("Popup||{title}");
    let cancel = localizer.text("ui-rule-editor-cancel");
    let adapter = Win32RuntimeAdapter::new();
    let model = PreferencesModel::new(&localizer);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let window = wait_until(APPEAR, process_window).expect("the Rules window appears");
    wait_until(APPEAR, || {
        has_named_element(window, &new_rule).then_some(())
    })
    .expect("New rule appears");
    assert!(invoke_named(window, &new_rule), "open the editor");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .flatten()
            .filter(|parts| parts.contains(&popup))
    })
    .expect("the editor popup appears");
    wait_until(APPEAR, || has_named_element(window, &cancel).then_some(()))
        .expect("the Cancel button appears");
    assert!(invoke_named(window, &cancel), "cancel the editor");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .map(|snapshot| !snapshot.is_some_and(|parts| parts.contains(&popup)))
            .filter(|closed| *closed)
    })
    .expect("the editor closes");
    assert!(invoke_named(window, &new_rule), "reopen the editor");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .flatten()
            .filter(|parts| parts.contains(&popup))
    })
    .expect("the editor reopens");
    wait_until(APPEAR, || {
        visible_content_in_popup(window, &title, std::slice::from_ref(&field)).then_some(())
    })
    .expect("the reopened editor has its visible application field");
    assert!(bring_to_foreground(window), "the window is in front");
    assert!(press_escape(), "Escape reaches the reopened editor");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .map(|snapshot| !snapshot.is_some_and(|parts| parts.contains(&popup)))
            .filter(|closed| *closed)
    })
    .expect("Escape closes the reopened editor");
    common::uia::pump_for(Duration::from_secs(1));
    assert!(invoke_named(window, &new_rule), "open the editor for Save");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .flatten()
            .filter(|parts| parts.contains(&popup))
    })
    .unwrap_or_else(|| {
        panic!(
            "the editor opens for Save; UIA: {:?}",
            dialog_snapshot(&title)
        )
    });
    wait_until(APPEAR, || {
        with_uia(window, |automation, root| {
            use windows::Win32::UI::Accessibility::{
                IUIAutomationValuePattern, UIA_EditControlTypeId, UIA_ValuePatternId,
            };
            use windows::core::Interface;
            // SAFETY: UI Automation queries and edits the live editor field.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_EditControlTypeId
                        && element.CurrentName()? == field.as_str()
                    {
                        return element
                            .GetCurrentPattern(UIA_ValuePatternId)?
                            .cast::<IUIAutomationValuePattern>()?
                            .SetValue(&windows::core::BSTR::from("firefox"));
                    }
                }
                Err(windows::core::Error::empty())
            }
        })
    })
    .expect("the application field accepts text");
    let save = localizer.text("ui-rule-editor-save");
    wait_until(APPEAR, || invoke_named(window, &save).then_some(()))
        .expect("Save accepts the rule");
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .map(|snapshot| !snapshot.is_some_and(|parts| parts.contains(&popup)))
            .filter(|closed| *closed)
    })
    .expect("Save closes the editor");
    assert!(
        invoke_named(window, &new_rule),
        "reopen the editor after Save"
    );
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .flatten()
            .filter(|parts| parts.contains(&popup))
    })
    .expect("the editor opens after Save");
    wait_until(APPEAR, || {
        visible_content_in_popup(window, &title, std::slice::from_ref(&field)).then_some(())
    })
    .expect("the visible form returns after Save");
    assert!(
        bring_to_foreground(window) && press_escape(),
        "Escape reaches the editor after Save"
    );
    wait_until(APPEAR, || {
        dialog_snapshot(&title)
            .map(|snapshot| !snapshot.is_some_and(|parts| parts.contains(&popup)))
            .filter(|closed| *closed)
    })
    .expect("Escape closes the editor after Save");
}

fn press_escape() -> bool {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_ESCAPE,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let events = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    // SAFETY: `events` contains two initialized keyboard inputs with the declared ABI size.
    (unsafe { SendInput(&events, size_of::<INPUT>() as i32) }) == 2
}
