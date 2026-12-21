// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Headless window/app/environment inspection behind `tessera debug...`.
//!
//! The policy functions are pure and always run. The live test runs under
//! `common::live_or_unrun`: without the test environment it reports itself as
//! not run.

use tessera_backend::{
    AppDebugInfo, FrameExtents, REDACTED_TITLE, UNKNOWN_APP, WindowDebugInfo, WindowType,
};
use tessera_backend_x11::xfwm4::debug::{RawWindow, describe_window, parse_wm_class};
use tessera_core::geometry::Rect;
use tessera_core::inspection::group_apps;
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, ParentRelation};
use tessera_core::rules::{UnmanagedReason, WindowPlacementClass, WindowRule, WindowRuleSet};

fn raw(id: u32) -> RawWindow {
    RawWindow {
        id,
        title: "Secret Document".to_owned(),
        instance: "soffice".to_owned(),
        class: "libreoffice".to_owned(),
        frame: Rect::new(0, 0, 1000, 800).unwrap(),
        extents: Some(FrameExtents::new(5, 5, 25, 5)),
        client_size: (990, 770),
        types: vec![WindowType::Normal],
        state: tessera_backend_test_support::ordinary(),
        parent: ParentRelation::KnownNone,
        desktop: Some(0),
        fullscreen: Observed::Known(false),
        pid: None,
    }
}

fn info(id: u64, class: &str) -> WindowDebugInfo {
    WindowDebugInfo {
        id,
        title: "t".to_owned(),
        app_name: class.to_owned(),
        application_instance: String::new(),
        frame: Rect::new(0, 0, 800, 600).unwrap(),
        frame_extents: None,
        is_managed: true,
        unmanaged_reason: None,
        placement: WindowPlacementClass::Tiled,
        fullscreen: Observed::Known(false),
        pid: None,
    }
}

#[test]
fn inspect_windows_redacts_titles_when_flag_is_set() {
    let mut info = WindowDebugInfo {
        id: 0x1234,
        title: "Secret Document".to_string(),
        app_name: "libreoffice".to_string(),
        application_instance: "soffice".to_string(),
        frame: Rect::new(0, 0, 800, 600).unwrap(),
        frame_extents: None,
        is_managed: true,
        unmanaged_reason: None,
        placement: WindowPlacementClass::Tiled,
        fullscreen: Observed::Known(false),
        pid: None,
    };
    info.apply_redaction(false);
    assert_eq!(info.title, "Secret Document");
    info.apply_redaction(true);
    assert_eq!(info.title, REDACTED_TITLE);
}

#[test]
fn describe_window_keeps_unknown_frame_extents_unknown() {
    let rules = WindowRuleSet::default();
    assert_eq!(
        describe_window(&raw(1), &rules, false).frame_extents,
        Some(FrameExtents::new(5, 5, 25, 5))
    );
    let unknown = RawWindow {
        extents: None,
        ..raw(1)
    };
    assert_eq!(describe_window(&unknown, &rules, false).frame_extents, None);
}

#[test]
fn describe_window_redacts_only_on_request() {
    let rules = WindowRuleSet::default();
    assert_eq!(
        describe_window(&raw(1), &rules, false).title,
        "Secret Document"
    );
    assert_eq!(describe_window(&raw(1), &rules, true).title, REDACTED_TITLE);
}

#[test]
fn ordinary_large_window_is_managed_and_tiled() {
    let described = describe_window(&raw(7), &WindowRuleSet::default(), false);
    assert_eq!(described.id, 7);
    assert_eq!(described.app_name, "libreoffice");
    assert_eq!(described.frame, Rect::new(0, 0, 1000, 800).unwrap());
    assert!(described.is_managed);
    assert_eq!(described.placement, WindowPlacementClass::Tiled);
}

#[test]
fn docks_splash_dialogs_and_transients_are_unmanaged() {
    let rules = WindowRuleSet::default();
    for window_type in [
        WindowType::Dock,
        WindowType::Splash,
        WindowType::Dialog,
        WindowType::Utility,
        WindowType::Desktop,
    ] {
        let mut window = raw(2);
        window.types = vec![window_type];
        assert!(
            !describe_window(&window, &rules, false).is_managed,
            "{window_type:?} must be unmanaged"
        );
    }

    let mut transient = raw(3);
    transient.parent = ParentRelation::Parent(WindowId::new(1));
    let described = describe_window(&transient, &rules, false);
    assert!(!described.is_managed);
    assert_eq!(
        described.placement,
        WindowPlacementClass::Excluded,
        "transient windows are excluded"
    );
}

#[test]
fn modal_and_fixed_size_windows_are_unmanaged_and_excluded() {
    let rules = WindowRuleSet::default();
    let mut modal = raw(4);
    modal.state.modal = Observed::Known(true);
    let described = describe_window(&modal, &rules, false);
    assert!(!described.is_managed);
    assert_eq!(described.placement, WindowPlacementClass::Excluded);

    let mut fixed = raw(5);
    fixed.state.fixed_size = tessera_core::observed::Observed::Known(true);
    let described = describe_window(&fixed, &rules, false);
    assert!(!described.is_managed);
    assert_eq!(described.placement, WindowPlacementClass::Excluded);
}

/// The debug inspection reports the evaluator's reason next to `is_managed`,
/// and the two never disagree: managed ⇔ no reason.
#[test]
fn debug_reports_the_unmanaged_reason() {
    let rules = WindowRuleSet::default();

    let managed = describe_window(&raw(10), &rules, false);
    assert!(managed.is_managed);
    assert_eq!(managed.unmanaged_reason, None);

    let mut dock = raw(11);
    dock.types = vec![WindowType::Dock];
    assert_eq!(
        describe_window(&dock, &rules, false).unmanaged_reason,
        Some(UnmanagedReason::NonTileableType)
    );

    let mut modal = raw(12);
    modal.state.modal = Observed::Known(true);
    assert_eq!(
        describe_window(&modal, &rules, false).unmanaged_reason,
        Some(UnmanagedReason::Modal)
    );

    let mut transient = raw(13);
    transient.parent = ParentRelation::Parent(WindowId::new(1));
    assert_eq!(
        describe_window(&transient, &rules, false).unmanaged_reason,
        Some(UnmanagedReason::Transient),
        "transient window has transient reason"
    );

    let mut fixed = raw(14);
    fixed.state.fixed_size = tessera_core::observed::Observed::Known(true);
    assert_eq!(
        describe_window(&fixed, &rules, false).unmanaged_reason,
        Some(UnmanagedReason::FixedSize)
    );

    let mut panel = raw(15);
    panel.class = tessera_backend_x11::xfwm4::ewmh::XFCE_PANEL_CLASS.to_owned();
    let described = describe_window(&panel, &rules, false);
    assert!(!described.is_managed);
    assert_eq!(
        described.unmanaged_reason,
        Some(UnmanagedReason::NonTileableType),
        "a managed=false window always carries a reason"
    );
}

#[test]
fn small_windows_and_configured_rules_float() {
    let mut small = raw(6);
    small.client_size = (200, 100);
    assert_eq!(
        describe_window(&small, &WindowRuleSet::default(), false).placement,
        WindowPlacementClass::Floating
    );

    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("libreoffice")],
        ..WindowRuleSet::default()
    };
    let described = describe_window(&raw(8), &rules, false);
    assert!(described.is_managed);
    assert_eq!(described.placement, WindowPlacementClass::Floating);
}

#[test]
fn the_instance_is_reported_beside_the_class_even_when_the_class_is_missing() {
    let described = describe_window(&raw(9), &WindowRuleSet::default(), false);
    assert_eq!(described.app_name, "libreoffice");
    assert_eq!(described.application_instance, "soffice");

    // `app_name` falls back to the instance when the class is empty, and the
    // instance field keeps its own value instead of echoing the fallback.
    let mut classless = raw(9);
    classless.class.clear();
    let described = describe_window(&classless, &WindowRuleSet::default(), false);
    assert_eq!(described.app_name, "soffice");
    assert_eq!(described.application_instance, "soffice");

    // No instance at all: the field is empty, never the class.
    let mut instanceless = raw(9);
    instanceless.instance.clear();
    let described = describe_window(&instanceless, &WindowRuleSet::default(), false);
    assert_eq!(described.app_name, "libreoffice");
    assert_eq!(described.application_instance, "");
}

#[test]
fn missing_class_falls_back_to_instance() {
    let mut window = raw(9);
    window.class.clear();
    assert_eq!(
        describe_window(&window, &WindowRuleSet::default(), false).app_name,
        "soffice"
    );
}

#[test]
fn wm_class_is_split_into_instance_and_class() {
    const STRING: u32 = 31;
    assert_eq!(
        parse_wm_class(STRING, b"Navigator\0firefox\0"),
        ("Navigator".to_owned(), "firefox".to_owned())
    );
    assert_eq!(
        parse_wm_class(STRING, b"solo\0"),
        ("solo".to_owned(), String::new())
    );
    assert_eq!(parse_wm_class(STRING, b""), (String::new(), String::new()));
    // ICCCM `STRING` is ISO-8859-1; any other type is read as UTF-8.
    assert_eq!(
        parse_wm_class(STRING, b"caf\xe9\0Caf\xe9\0"),
        ("café".to_owned(), "Café".to_owned())
    );
    assert_eq!(
        parse_wm_class(18, "café\0Café\0".as_bytes()),
        ("café".to_owned(), "Café".to_owned())
    );
}

#[test]
fn apps_group_windows_by_class_in_name_order() {
    let windows = [
        info(3, "Firefox"),
        info(1, "Alacritty"),
        info(2, "Firefox"),
        info(4, ""),
    ];
    let apps = group_apps(
        windows
            .iter()
            .map(|w| (w.id, w.app_name.as_str(), w.app_name.as_str())),
    );
    assert_eq!(
        apps,
        vec![
            AppDebugInfo {
                id: String::new(),
                name: UNKNOWN_APP.to_owned(),
                window_count: 1,
                windows: vec![4],
            },
            AppDebugInfo {
                id: "alacritty".to_owned(),
                name: "Alacritty".to_owned(),
                window_count: 1,
                windows: vec![1],
            },
            AppDebugInfo {
                id: "firefox".to_owned(),
                name: "Firefox".to_owned(),
                window_count: 2,
                windows: vec![3, 2],
            },
        ]
    );
    assert!(group_apps([]).is_empty());
}

#[test]
fn the_inspection_reports_the_pid_the_client_published() {
    let mut published = raw(7);
    published.pid = Some(4242);
    assert_eq!(
        describe_window(&published, &WindowRuleSet::default(), false).pid,
        Some(4242)
    );
    assert_eq!(
        describe_window(&raw(8), &WindowRuleSet::default(), false).pid,
        None
    );
}

#[test]
fn fullscreen_window_reports_its_fullscreen_fact_for_the_badge() {
    let mut window = raw(9);
    window.state.fullscreen = Observed::Known(true);
    let described = describe_window(&window, &WindowRuleSet::default(), false);
    assert_eq!(described.fullscreen, Observed::Known(true));
    assert_eq!(
        describe_window(&raw(10), &WindowRuleSet::default(), false).fullscreen,
        Observed::Known(false)
    );
}
