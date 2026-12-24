// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the WinUI preferences window as a reader meets them: a change the
//! configuration cannot write puts the core's failure band (its words and its "Try again"
//! button) on the window, the button sends the same change again, and the saved change floats
//! the core's toast with its Undo. The session is the one the adapter runs, the window the real one, the
//! reader's hand UI Automation. Needs a Windows desktop session. Off Windows this file is
//! empty (UNRUN).
#![cfg(windows)]

mod common;

use std::cell::{Cell, RefCell};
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

#[test]
fn painted_notice_icons_light() {
    painted_notice_icons(tessera_ui::color_scheme::SchemeChoice::Light);
}
#[test]
fn painted_notice_icons_dark() {
    painted_notice_icons(tessera_ui::color_scheme::SchemeChoice::Dark);
}

fn painted_notice_icons(choice: tessera_ui::color_scheme::SchemeChoice) {
    use common::uia::{largest_live_named, pump_for, px};
    use tessera_ui::toolkit::{
        component::{Level, Look, NodeKind, Symbol, TextRef, Tree, TreeNode},
        id::{NodeId, Surface},
    };
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    let _serial = common::uia::live_window();
    let _scheme = platform::notice_test_scheme(choice);
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let cases = [
        ("layout-suggestion", Level::Info),
        ("information", Level::Info),
        ("warning", Level::Warning),
        ("save-failed", Level::Failure),
    ];
    let trees = cases.map(|(key, level)| {
        let id = NodeId::root(Surface::Preferences).keyed("banner", key);
        let text = id.child("text");
        let group = TreeNode::new(text.clone(), NodeKind::Group).with_child(
            TreeNode::new(text.child("line"), NodeKind::Note).with_text(TextRef::verbatim(key)),
        );
        Tree::new(
            TreeNode::new(id, NodeKind::Banner)
                .with_level(level)
                .with_symbol(Symbol::Level(level))
                .with_look(Look::StatusBanner)
                .with_accessible_name(TextRef::verbatim(key))
                .with_child(group),
        )
        .expect("valid banner")
    });
    let _owner = platform::open_trees(&model, trees.into()).expect("notice window");
    let window = wait_until(APPEAR, process_window).expect("window");
    common::uia::bring_to_foreground(window);
    for (key, _) in cases {
        let rect = wait_until(APPEAR, || {
            with_uia(window, |automation, root| {
                // SAFETY: the element belongs to this live window.
                unsafe { largest_live_named(automation, root, key)?.CurrentBoundingRectangle() }
            })
        })
        .expect("banner bounds");
        pump_for(Duration::from_millis(300));
        let left = rect.left + px(window, 9);
        let right = rect.left + px(window, 36);
        let middle = (rect.top + rect.bottom) / 2;
        let half = px(window, 10);
        assert!(right < rect.right && middle - half > rect.top && middle + half < rect.bottom);
        // SAFETY: read the desktop DC only while held and release it before asserting.
        let peak = unsafe {
            let dc = GetDC(None);
            let pixel = |x, y| {
                let rgb = GetPixel(dc, x, y).0;
                (rgb != u32::MAX)
                    .then(|| [rgb & 255, (rgb >> 8) & 255, (rgb >> 16) & 255].map(f64::from))
            };
            let mut peak = 1.0_f64;
            for y in middle - half..middle + half {
                if let Some(ground) = pixel(right, y) {
                    for x in left..right {
                        if let Some(ink) = pixel(x, y) {
                            peak = peak.max(tessera_ui::wcag::contrast_ratio(ink, ground));
                        }
                    }
                }
            }
            ReleaseDC(None, dc);
            peak
        };
        assert!(peak >= 3.0, "{key} {choice:?}: {peak}");
    }
}

#[test]
fn native_failure_announcements() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let held = Rc::new(RefCell::new(model.clone()));
    let shown = Rc::clone(&held);

    let asked: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
    let sent = Rc::clone(&asked);
    let writable = Rc::new(Cell::new(false));
    let takes = Rc::clone(&writable);
    adapter.configure_preferences(
        model,
        Rc::new(move || shown.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            sent.borrow_mut().push(change.clone());
            if takes.get() {
                return Ok(());
            }
            Err(ChangeFailure::NotSaved {
                message: if sent.borrow().len() <= 2 {
                    "Disk full"
                } else {
                    "Volume read only"
                }
                .to_owned(),
                detail: String::new(),
            })
        }),
    );

    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    let switch = localizer.text("ui-header-tiling-switch");
    let mut events = tessera_ui_test_support::conformance::NoticeEvents::listen();
    for reason in ["Disk full", "Disk full", "Volume read only"] {
        assert!(
            wait_until(APPEAR, || toggle_named_switch(window, &switch)
                .then_some(()))
            .is_some(),
            "the header switch toggles through UI Automation"
        );

        assert!(wait_until(APPEAR, || has_named_element(window, reason).then_some(())).is_some());
        common::uia::pump_for(Duration::from_millis(800));
        events.check(Some(reason));
        adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
        // SAFETY: request repaint of the live preferences window.
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(window), None, false);
        }
        common::uia::pump_for(Duration::from_millis(600));
        events.check(None);
    }

    // The band's button sends the change again. The reader hears each answer once, the same
    // words after a second press included.
    let retry = localizer.text("ui-feedback-retry");
    for (saves, answer) in [
        (false, "ui-feedback-retry-failed"),
        (false, "ui-feedback-retry-failed"),
        (true, "ui-feedback-retry-saved"),
    ] {
        writable.set(saves);
        let (raw, name) = (window.0 as isize, retry.clone());
        let invoked = std::thread::spawn(move || invoke_named(HWND(raw as _), &name));
        assert!(wait_until(APPEAR, || invoked.is_finished().then_some(())).is_some());
        assert!(invoked.join().unwrap(), "the band's button invokes");
        common::uia::pump_for(Duration::from_millis(800));
        events.check(Some(&localizer.text(answer)));
        adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
        common::uia::pump_for(Duration::from_millis(600));
        events.check(None);
    }
    // A stopped session and a broken file have a band each. The second does not tell the
    // first again.
    held.borrow_mut().stopped = true;
    adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
    common::uia::pump_for(Duration::from_millis(800));
    events.check(Some(&localizer.text("error-window-stopped")));
    held.borrow_mut().configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
        title: "Broken file".to_owned(),
        code: None,
        reason: "Line 3".to_owned(),
    });
    adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
    common::uia::pump_for(Duration::from_millis(800));
    events.check(Some("Broken file"));
}

#[test]
fn native_toast_announcements() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.tiling_enabled = true;
    let held = Rc::new(RefCell::new(model.clone()));
    let confirmed = Rc::clone(&held);
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            if let PreferencesChange::SetTilingEnabled(on) = change {
                confirmed.borrow_mut().tiling_enabled = on;
            }
            Ok(())
        }),
    );
    adapter.activate_action(PREFERENCES_ACTION);
    let window = wait_until(APPEAR, process_window).unwrap();
    let switch = localizer.text("ui-header-tiling-switch");
    let mut events = tessera_ui_test_support::conformance::NoticeEvents::listen();
    assert!(
        wait_until(APPEAR, || toggle_named_switch(window, &switch)
            .then_some(()))
        .is_some()
    );
    let saved = format!("{switch}: on → off.");
    assert!(wait_until(APPEAR, || has_named_element(window, &saved).then_some(())).is_some());
    common::uia::pump_for(Duration::from_millis(800));
    events.check(Some(&saved));
    adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
    common::uia::pump_for(Duration::from_millis(600));
    events.check(None);
}
