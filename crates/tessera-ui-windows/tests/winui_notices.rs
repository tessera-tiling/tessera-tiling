// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the WinUI preferences window as a reader meets them: a change the
//! configuration cannot write puts the core's failure band (its words and its "Try again"
//! button) on the window, the button sends the same change again, and the saved change floats
//! the core's toast with its Undo. The session is the one the adapter runs, the window the real one, the
//! reader's hand UI Automation. Needs a Windows desktop session. Off Windows this file is
//! empty (UNRUN).
#![cfg(windows)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    has_named_element, invoke_named, named_element, process_window, toggle_named_switch,
    wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::HWND;

const APPEAR: Duration = Duration::from_secs(30);

#[test]
fn the_failure_band_and_the_toast_of_the_core_reach_the_winui_window() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let held = Rc::new(RefCell::new(model.clone()));
    let confirmed = Rc::clone(&held);
    // The configuration refuses the first write and takes the next one.
    let asked: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
    let sent = Rc::clone(&asked);
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            sent.borrow_mut().push(change.clone());
            if sent.borrow().len() == 1 {
                return Err(ChangeFailure::NotSaved {
                    message: "The disk is full.".to_owned(),
                    detail: String::new(),
                });
            }
            if let PreferencesChange::SetTilingEnabled(on) = change {
                confirmed.borrow_mut().tiling_enabled = on;
            }
            Ok(())
        }),
    );

    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    let switch = localizer.text("ui-header-tiling-switch");
    assert!(
        wait_until(APPEAR, || toggle_named_switch(window, &switch)
            .then_some(()))
        .is_some(),
        "the header switch toggles through UI Automation"
    );

    // The refused write: the band stands on the window, with the session's own words and the
    // core's button, and the saved toast does not float.
    let retry = localizer.text("ui-feedback-retry");
    assert!(
        wait_until(APPEAR, || has_named_element(window, &retry).then_some(())).is_some(),
        "the failure band's button is a UI Automation element named by the catalog"
    );
    assert!(
        has_named_element(window, "The disk is full."),
        "the band says the session's message"
    );
    // SAFETY: plain queries over the live UI Automation tree.
    let (text, button) = with_uia(window, |automation, root| unsafe {
        Ok((
            named_element(automation, root, "The disk is full.")?.CurrentBoundingRectangle()?,
            named_element(automation, root, &retry)?.CurrentBoundingRectangle()?,
        ))
    })
    .expect("the band text and retry expose their screen geometry");
    assert!(
        button.left > text.right,
        "retry stands to the right of the text"
    );
    assert!(
        button.top < text.bottom && button.bottom > text.top,
        "retry and text share a row"
    );
    let saved = format!("{switch}: on \u{2192} off.");
    assert!(!has_named_element(window, &saved), "nothing was saved yet");

    // The button sends the same change again; the answer takes the band away and floats the toast.
    // The page's change waits for the session, which this thread answers while it pumps: the
    // invoke runs on a thread of its own.
    let (raw, name) = (window.0 as isize, retry.clone());
    let invoked = std::thread::spawn(move || invoke_named(HWND(raw as _), &name));
    assert!(
        wait_until(APPEAR, || invoked.is_finished().then_some(())).is_some(),
        "the band's button invokes"
    );
    assert!(invoked.join().unwrap(), "the band's button invokes");
    assert!(
        wait_until(APPEAR, || has_named_element(window, &saved).then_some(())).is_some(),
        "the saved change floats the core's toast"
    );
    assert!(
        has_named_element(window, &localizer.text("ui-toast-undo")),
        "the toast offers to undo the change"
    );
    assert!(
        wait_until(APPEAR, || (!has_named_element(window, &retry))
            .then_some(()))
        .is_some(),
        "the saved change takes the band away"
    );
    let asked = asked.borrow();
    assert_eq!(asked.len(), 2, "the button sent the change again");
    assert_eq!(asked[0], asked[1], "the same change");
}

#[test]
fn the_retry_says_what_it_did_when_it_fails_again() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let held = Rc::new(RefCell::new(model.clone()));
    // The configuration never takes the write: every answer refuses with the same message.
    let asked: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
    let sent = Rc::clone(&asked);
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            sent.borrow_mut().push(change.clone());
            Err(ChangeFailure::NotSaved {
                message: "The disk is full.".to_owned(),
                detail: String::new(),
            })
        }),
    );

    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    let switch = localizer.text("ui-header-tiling-switch");
    assert!(
        wait_until(APPEAR, || toggle_named_switch(window, &switch)
            .then_some(()))
        .is_some(),
        "the header switch toggles through UI Automation"
    );

    // The refused write: the band stands on the window with the session's own words and the
    // core's button.
    let retry = localizer.text("ui-feedback-retry");
    let failed = localizer.text("ui-feedback-retry-failed");
    assert!(
        wait_until(APPEAR, || has_named_element(window, &retry).then_some(())).is_some(),
        "the failure band's button is a UI Automation element named by the catalog"
    );
    assert!(
        has_named_element(window, "The disk is full."),
        "the band says the session's message"
    );

    // The button sends the same change again; the answer that fails again is announced
    // through the voice node, which the reader meets as a text block. The band reads the
    // same and nothing was saved. The reader's focus is on the button when it presses it.
    assert!(
        with_uia(window, |automation, root| {
            // SAFETY: the focus moves to the live button under test.
            unsafe { named_element(automation, root, &retry)?.SetFocus()? };
            Ok(())
        })
        .is_some(),
        "the retry button takes the focus"
    );
    let (raw, name) = (window.0 as isize, retry.clone());
    let invoked = std::thread::spawn(move || invoke_named(HWND(raw as _), &name));
    assert!(
        wait_until(APPEAR, || invoked.is_finished().then_some(())).is_some(),
        "the band's button invokes"
    );
    assert!(invoked.join().unwrap(), "the band's button invokes");
    assert!(
        wait_until(APPEAR, || has_named_element(window, &failed).then_some(())).is_some(),
        "a retry that fails again says so"
    );
    assert!(
        has_named_element(window, "The disk is full."),
        "the band reads the same"
    );
    assert!(has_named_element(window, &retry), "the retry button stands");
    let saved = format!("{switch}: on \u{2192} off.");
    assert!(!has_named_element(window, &saved), "nothing was saved");
    let asked = asked.borrow();
    assert_eq!(asked.len(), 2, "the button sent the change again");
    assert_eq!(asked[0], asked[1], "the same change");
    // The focus stays on the standing button, never stranded on a hidden one.
    // SAFETY: plain query over the live UI Automation tree.
    let focused = with_uia(window, |automation, _| unsafe {
        Ok(String::from_utf16_lossy(
            &automation.GetFocusedElement()?.CurrentName()?,
        ))
    });
    assert_eq!(
        focused.as_deref(),
        Some(retry.as_str()),
        "the focus stays on the retry button"
    );
}
