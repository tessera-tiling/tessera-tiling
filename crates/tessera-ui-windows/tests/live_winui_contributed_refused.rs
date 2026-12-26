// SPDX-License-Identifier: GPL-3.0-or-later
//! Live conformance: a refused text on a contributed page returns real keyboard focus to the
//! page's text field, keeps the text and announces the refusal through a polite live region
//! (Live::Polite).
//! Needs a Windows desktop session; run with `--ignored` on `vm-win`.
#![cfg(windows)]

mod common;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use common::uia::{has_named_element, invoke_button, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, ChangeFailure, PreferencesHost};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::test_support::extension::{
    FAKE_SECTION, FAKE_SECTIONS, FAKE_SUBMIT, FakeSection,
};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_EditControlTypeId,
    UIA_LiveSettingPropertyId, UIA_ValuePatternId,
};
use windows::core::Interface;

const REASON: &str = "The text was refused.";
const TYPED: &str = "bogus";

/// Types `text` into the edit field named `name`, through the UIA value pattern.
fn replace_saved_selection(window: HWND, name: &str, text: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: with_uia initializes COM for this single-threaded UIA walk.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()? != UIA_EditControlTypeId {
                    continue;
                }
                let Ok(current) = element.CurrentName() else {
                    continue;
                };
                if String::from_utf16_lossy(&current) != name {
                    continue;
                }
                let value = element
                    .GetCurrentPattern(UIA_ValuePatternId)?
                    .cast::<IUIAutomationValuePattern>()?;
                if String::from_utf16_lossy(&value.CurrentValue()?)
                    != tessera_ui_test_support::test_support::extension::CARDS[0]
                {
                    return Ok(false);
                }
                value.SetValue(&windows::core::BSTR::from(text))?;
                return Ok(true);
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

/// The text of the element with real keyboard focus when it is the edit field named `name`.
fn focused_field_text(window: HWND, name: &str) -> Option<String> {
    with_uia(window, |automation, _| {
        // SAFETY: with_uia initializes COM for this read-only query.
        unsafe {
            let focused = automation.GetFocusedElement()?;
            if focused.CurrentControlType()? != UIA_EditControlTypeId
                || String::from_utf16_lossy(&focused.CurrentName()?) != name
            {
                return Ok(None);
            }
            let value = focused
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
                .CurrentValue()?;
            Ok(Some(String::from_utf16_lossy(&value)))
        }
    })
    .flatten()
}

/// True when the element with real keyboard focus is the edit field named `name`.
fn focus_is_field(window: HWND, name: &str) -> bool {
    with_uia(window, |automation, _| {
        // SAFETY: with_uia initializes COM for this read-only query.
        unsafe {
            let focused = automation.GetFocusedElement()?;
            if focused.CurrentControlType()? != UIA_EditControlTypeId {
                return Ok(false);
            }
            let Ok(current) = focused.CurrentName() else {
                return Ok(false);
            };
            Ok(String::from_utf16_lossy(&current) == name)
        }
    })
    .unwrap_or(false)
}

/// True when a polite live region announces a message containing `needle`.
fn polite_announces(window: HWND, needle: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: with_uia initializes COM for this read-only property walk.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let value = element.GetCurrentPropertyValue(UIA_LiveSettingPropertyId)?;
                let Ok(live) = i32::try_from(&value) else {
                    continue;
                };
                if live != 1 {
                    continue; // Off=0, Polite=1, Assertive=2.
                }
                let Ok(current) = element.CurrentName() else {
                    continue;
                };
                if String::from_utf16_lossy(&current).contains(needle) {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

#[test]
#[ignore = "live UIA: run with --ignored on a Windows desktop session"]
fn a_refused_contributed_text_returns_focus_to_its_field_and_announces_politely() {
    let _live = crate::common::uia::live_window();
    tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake section registers once");
    let localizer = Localizer::with_locale("en");
    let adapter = Win32RuntimeAdapter::new();
    adapter.set_sections(vec![Arc::new(FakeSection)]);
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    tessera_ui_test_support::test_support::extension::offer_fake_page(&mut model);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|change| match change {
            PreferencesChange::Contributed {
                own_answer: true, ..
            } => Err(ChangeFailure::Rejected(REASON.to_owned())),
            _ => Ok(()),
        }),
    );
    adapter.activate_action(&preferences_page_action(FAKE_SECTION));

    let timeout = Duration::from_secs(10);
    let window = wait_until(timeout, process_window).expect("the window appears");
    wait_until(timeout, || {
        has_named_element(window, FAKE_SUBMIT).then_some(())
    })
    .expect("the text field is on the page");

    use tessera_ui_test_support::test_support::extension::{CONNECT, DONE};
    assert!(invoke_button(window, CONNECT));
    wait_until(timeout, || has_named_element(window, DONE).then_some(())).expect("sheet visible");
    assert!(invoke_button(window, DONE));
    wait_until(timeout, || {
        if has_named_element(window, DONE) {
            return None;
        }
        with_uia(window, |automation, _| {
            // SAFETY: with_uia initializes COM for this read-only query.
            unsafe {
                Ok(
                    String::from_utf16_lossy(&automation.GetFocusedElement()?.CurrentName()?)
                        == CONNECT,
                )
            }
        })
        .unwrap_or(false)
        .then_some(())
    })
    .expect("sheet closed and opener focused");
    assert!(
        replace_saved_selection(window, FAKE_SUBMIT, TYPED),
        "saved selection appears before typing"
    );
    assert!(
        invoke_button(window, FAKE_SUBMIT),
        "the Apply button invokes"
    );

    // A refused text returns real focus to its field, with the text kept for a correction.
    wait_until(timeout, || {
        focus_is_field(window, FAKE_SUBMIT).then_some(())
    })
    .expect("focus returns to the text field after a refusal");
    assert_eq!(
        focused_field_text(window, FAKE_SUBMIT).as_deref(),
        Some(TYPED),
        "the refused text stays in its field"
    );
    // The refusal is announced politely with its reason.
    wait_until(timeout, || polite_announces(window, REASON).then_some(()))
        .expect("the refusal is announced politely with its reason");
}

fn tab(window: HWND, reverse: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_SHIFT, VK_TAB,
    };
    // SAFETY: the call takes no arguments and only reads the foreground window.
    let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    // Only send to the test window, on the dedicated desktop.
    assert_eq!(front, window);
    let event = |key, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let chord = [
        event(VK_SHIFT, Default::default()),
        event(VK_TAB, Default::default()),
        event(VK_TAB, KEYEVENTF_KEYUP),
        event(VK_SHIFT, KEYEVENTF_KEYUP),
    ];
    let events = if reverse { &chord[..] } else { &chord[1..3] };
    // SAFETY: the slice contains initialized keyboard events.
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, events.len());
}

// The page has its own ScrollViewer. Identify it by the requested section's
// level-one heading so the navigation list's scroll area cannot qualify.
fn page_controls(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    title: &str,
) -> windows::core::Result<Option<windows::Win32::UI::Accessibility::IUIAutomationElementArray>> {
    use windows::Win32::UI::Accessibility::{HeadingLevel1, UIA_HeadingLevelPropertyId};

    // SAFETY: called inside with_uia on the apartment that owns the live elements.
    unsafe {
        let condition = automation.CreateTrueCondition()?;
        let items = root.FindAll(TreeScope_Descendants, &condition)?;
        let walker = automation.RawViewWalker()?;
        for index in 0..items.Length()? {
            let mut item = items.GetElement(index)?;
            let level = item.GetCurrentPropertyValue(UIA_HeadingLevelPropertyId)?;
            if i32::try_from(&level).ok() != Some(HeadingLevel1.0)
                || item.CurrentName()?.display().to_string() != title
            {
                continue;
            }
            loop {
                item = walker.GetParentElement(&item)?;
                if automation.CompareElements(root, &item)?.as_bool() {
                    panic!("{title}: heading outside the page scroll viewer");
                }
                if item.CurrentClassName()?.display().to_string() == "ScrollViewer" {
                    return item.FindAll(TreeScope_Descendants, &condition).map(Some);
                }
            }
        }
    }
    Ok(None)
}

#[test]
#[ignore = "requires the logged-on Windows test desktop"]
fn tab_walk() {
    let _live = crate::common::uia::live_window();
    use tessera_ui::preferences::pages::shell::nav_item_id;
    use windows::Win32::UI::Accessibility::IUIAutomationElement;
    let adapter = Win32RuntimeAdapter::new();
    adapter
        .set_sections(tessera_ui_test_support::test_support::extension::register_fake_extension());
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model.clone(),
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    for &section in tessera_ui::SectionId::all() {
        if !section.offered(&model) {
            continue;
        }
        adapter.activate_action(&preferences_page_action(section));
        let window =
            wait_until(Duration::from_secs(10), process_window).expect("preferences window");
        assert!(common::uia::bring_to_foreground(window));
        let id = nav_item_id(section).to_string();
        with_uia(window, |automation, root| {
            // SAFETY: live elements stay in this COM apartment while the UI thread pumps.
            unsafe {
                let timeout = Duration::from_secs(10);
                let (row, controls) = wait_until(timeout, || {
                    let condition = automation.CreateTrueCondition().ok()?;
                    let items = root.FindAll(TreeScope_Descendants, &condition).ok()?;
                    for index in 0..items.Length().ok()? {
                        let row = items.GetElement(index).ok()?;
                        if row.CurrentAutomationId().ok()?.display().to_string() == id {
                            let title = row.CurrentName().ok()?.display().to_string();
                            let controls = page_controls(automation, root, &title).ok()??;
                            return Some((row, controls));
                        }
                    }
                    None
                })
                .unwrap_or_else(|| {
                    panic!("{section:?}: missing navigation row or open page heading")
                });
                row.SetFocus()?;
                wait_until(timeout, || {
                    let current = automation.GetFocusedElement().ok()?;
                    automation
                        .CompareElements(&row, &current)
                        .ok()?
                        .as_bool()
                        .then_some(())
                })
                .unwrap_or_else(|| panic!("{section:?}: navigation row did not receive focus"));
                for reverse in [false, true] {
                    let mut visit = tessera_ui_test_support::test_support::PageVisit::default();
                    let mut seen: Vec<IUIAutomationElement> = Vec::new();
                    loop {
                        let before = automation.GetFocusedElement()?;
                        if seen.is_empty() {
                            assert!(
                                automation.CompareElements(&row, &before)?.as_bool(),
                                "{section:?} reverse={reverse} must start on the navigation row"
                            );
                        }
                        tab(window, reverse);
                        let focus = wait_until(timeout, || {
                            let current = automation.GetFocusedElement().ok()?;
                            let same = automation.CompareElements(&before, &current).ok()?;
                            (!same.as_bool()).then_some(current)
                        })
                        .expect("Tab must move keyboard focus");
                        assert_eq!(focus.CurrentProcessId()?, root.CurrentProcessId()?);
                        if automation.CompareElements(&row, &focus)?.as_bool() {
                            assert!(
                                visit.entered(),
                                "{section:?} reverse={reverse} skipped page"
                            );
                            eprintln!("{section:?} reverse={reverse} presses={}", seen.len() + 1);
                            break;
                        }
                        for previous in &seen {
                            assert!(
                                !automation.CompareElements(previous, &focus)?.as_bool(),
                                "{section:?} reverse={reverse} repeated {:?}",
                                focus.CurrentName()?
                            );
                        }
                        if !visit.entered() {
                            for index in 0..controls.Length()? {
                                if automation
                                    .CompareElements(&controls.GetElement(index)?, &focus)?
                                    .as_bool()
                                {
                                    visit.observe(true);
                                    break;
                                }
                            }
                        }
                        seen.push(focus);
                    }
                }
                Ok(())
            }
        })
        .expect("walk the live window");
    }
}
