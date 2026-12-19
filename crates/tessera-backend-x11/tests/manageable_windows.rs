// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Manageable-window rules and the desktop of sticky windows.

use tessera_backend::{WindowState, WindowType};
use tessera_backend_x11::xfwm4::ewmh::{
    self, ALL_DESKTOPS, IgnoreReason, Manageability, classify_manageable,
};
use tessera_core::observed::Observed::Known;
use tessera_core::observed::ParentRelation;
use tessera_core::rules::{UnmanagedReason, WindowRuleSet};

use crate::common;
use common::cardinals;

fn hints(min: (u32, u32), max: (u32, u32)) -> Vec<u8> {
    let mut words = [0_u32; 18];
    words[0] = (1 << 4) | (1 << 5);
    words[5..9].copy_from_slice(&[min.0, min.1, max.0, max.1]);
    cardinals(&words)
}

#[test]
fn untyped_and_normal_windows_are_manageable() {
    let state = tessera_backend_test_support::ordinary();
    assert_eq!(classify_manageable(&[], &state), Manageability::Manageable);
    assert_eq!(
        classify_manageable(&[WindowType::Normal], &state),
        Manageability::Manageable
    );
    assert_eq!(
        classify_manageable(&[WindowType::Unknown], &state),
        Manageability::Manageable
    );
}

#[test]
fn dialogs_utilities_splash_and_docks_are_ignored() {
    let state = tessera_backend_test_support::ordinary();
    for window_type in [
        WindowType::Dialog,
        WindowType::Utility,
        WindowType::Splash,
        WindowType::Toolbar,
        WindowType::Dock,
        WindowType::Desktop,
        WindowType::Notification,
        WindowType::Tooltip,
        WindowType::Menu,
        WindowType::PopupMenu,
        WindowType::DropdownMenu,
    ] {
        assert_eq!(
            classify_manageable(&[window_type], &state),
            Manageability::Ignored(IgnoreReason::WindowType(window_type)),
            "{window_type:?}"
        );
    }
}

#[test]
fn first_recognised_type_wins_over_later_fallbacks() {
    let state = tessera_backend_test_support::ordinary();
    assert_eq!(
        classify_manageable(&[WindowType::Dialog, WindowType::Normal], &state),
        Manageability::Ignored(IgnoreReason::WindowType(WindowType::Dialog))
    );
    assert_eq!(
        classify_manageable(&[WindowType::Unknown, WindowType::Normal], &state),
        Manageability::Manageable
    );
    assert_eq!(
        WindowType::effective(&[WindowType::Unknown]),
        WindowType::Normal
    );
    assert_eq!(WindowType::effective(&[]), WindowType::Normal);
}

#[test]
fn pinned_min_equals_max_is_ignored() {
    let fixed = ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (320, 240))).unwrap();
    assert!(fixed);
    let state = WindowState {
        fixed_size: tessera_core::observed::Observed::Known(fixed),
        ..tessera_backend_test_support::ordinary()
    };
    assert_eq!(
        classify_manageable(&[WindowType::Normal], &state),
        Manageability::Ignored(IgnoreReason::FixedSize)
    );
}

#[test]
fn resizable_windows_stay_manageable() {
    // Same width but different height: resizable on one axis.
    assert!(!ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (320, 480))).unwrap());
    // Different width, same height.
    assert!(!ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (640, 240))).unwrap());
    // A zero max does not indicate room to grow under Xfwm4's min<max test.
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (0, 0))).unwrap());
    // Min/max flags absent: sizes are garbage and must be ignored.
    let mut words = [0_u32; 18];
    words[5..9].copy_from_slice(&[320, 240, 320, 240]);
    assert!(!ewmh::parse_normal_hints_fixed_size(&cardinals(&words)).unwrap());
    assert_eq!(
        classify_manageable(&[], &tessera_backend_test_support::ordinary()),
        Manageability::Manageable
    );
}

#[test]
fn fixed_size_follows_xfwm4_resizeable_axis_rule() {
    // Xfwm4 4.20.0 considers a client resizable if either axis can grow.
    assert!(!ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (320, 480))).unwrap());
    assert!(!ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (640, 240))).unwrap());
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (320, 240))).unwrap());
    // Zero-valued size hints do not themselves imply that an axis is resizable.
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((0, 0), (0, 0))).unwrap());
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((320, 0), (320, 0))).unwrap());

    let mut words = [0_u32; 18];
    words[5..9].copy_from_slice(&[320, 240, 320, 240]);
    assert!(!ewmh::parse_normal_hints_fixed_size(&cardinals(&words)).unwrap());
}

#[test]
fn inverted_size_bounds_are_normalized_before_fixed_size_classification() {
    // Xfwm4 clamps each min/max field to at least one before checking whether
    // either axis can grow; reversed bounds therefore normalize to fixed-size.
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((640, 480), (320, 240))).unwrap());
}

#[test]
fn truncated_size_hints_are_an_error() {
    assert!(ewmh::parse_normal_hints_fixed_size(&hints((320, 240), (320, 240))[..8 * 4]).is_err());
}

#[test]
fn modal_windows_are_reported_as_such() {
    let state = WindowState {
        modal: Known(true),
        ..tessera_backend_test_support::ordinary()
    };
    assert_eq!(
        classify_manageable(&[WindowType::Normal], &state),
        Manageability::Ignored(IgnoreReason::Modal)
    );
}

/// Every window type the EWMH decoder can produce, plus "no type at all".
const ALL_TYPES: [Option<WindowType>; 13] = [
    None,
    Some(WindowType::Normal),
    Some(WindowType::Unknown),
    Some(WindowType::Dialog),
    Some(WindowType::Utility),
    Some(WindowType::Splash),
    Some(WindowType::Toolbar),
    Some(WindowType::Dock),
    Some(WindowType::Desktop),
    Some(WindowType::Notification),
    Some(WindowType::Tooltip),
    Some(WindowType::Menu),
    Some(WindowType::PopupMenu),
];

/// `managed` means "participates in tiling" (`unmanaged_reason == None`). A
/// modal window is NOT managed, yet the session must still observe it: X11
/// gives a modal the input grab, so the pointer-focus guard has to see it. That
/// is a separate concept (`is_focus_candidate`), never folded into "managed".
#[test]
fn managed_and_focus_candidate_are_separate_concepts() {
    use tessera_backend_x11::xfwm4::debug::{RawWindow, describe_window};

    let rules = WindowRuleSet::default();
    for modal in [false, true] {
        for fixed_size in [false, true] {
            for iconic in [false, true] {
                for fullscreen in [false, true] {
                    let state = WindowState {
                        modal: Known(modal),
                        fixed_size: tessera_core::observed::Observed::Known(fixed_size),
                        iconic: Known(iconic),
                        fullscreen: Known(fullscreen),
                        ..tessera_backend_test_support::ordinary()
                    };
                    for window_type in ALL_TYPES {
                        let types: Vec<WindowType> = window_type.into_iter().collect();
                        let class = classify_manageable(&types, &state);
                        let label = format!(
                            "{window_type:?} modal={modal} fixed={fixed_size} iconic={iconic} fullscreen={fullscreen}"
                        );
                        // Minimized / fullscreen windows stay in the inventory: neither flag
                        // changes the verdict.
                        let neutral = WindowState {
                            iconic: Known(false),
                            fullscreen: Known(false),
                            ..state
                        };
                        assert_eq!(class, classify_manageable(&types, &neutral), "{label}");

                        // Debug and session share one verdict for "managed".
                        let raw = RawWindow {
                            id: 1,
                            title: String::new(),
                            instance: "app".to_owned(),
                            class: "App".to_owned(),
                            frame: tessera_core::geometry::Rect::new(0, 0, 1000, 800).unwrap(),
                            extents: None,
                            client_size: (1000, 800),
                            types: types.clone(),
                            state,
                            parent: ParentRelation::KnownNone,
                            desktop: Some(0),
                            pid: None,
                        };
                        assert_eq!(
                            describe_window(&raw, &rules, false).is_managed,
                            class == Manageability::Manageable,
                            "debug is_managed vs session verdict: {label}"
                        );

                        // Focus candidates = managed windows + modal windows the
                        // pointer-focus guard must see; nothing else.
                        assert_eq!(
                            class.is_focus_candidate(),
                            class == Manageability::Manageable
                                || matches!(class, Manageability::Ignored(IgnoreReason::Modal)),
                            "focus candidate: {label}"
                        );
                        if class == Manageability::Manageable {
                            assert!(class.is_focus_candidate(), "{label}");
                        }
                    }
                }
            }
        }
    }

    // The decided case: a modal normal window is unmanaged but a focus candidate.
    let modal = WindowState {
        modal: Known(true),
        ..tessera_backend_test_support::ordinary()
    };
    let class = classify_manageable(&[WindowType::Normal], &modal);
    assert_ne!(class, Manageability::Manageable);
    assert!(class.is_focus_candidate());
    // Dialogs and fixed-size windows are neither.
    let dialog = classify_manageable(
        &[WindowType::Dialog],
        &tessera_backend_test_support::ordinary(),
    );
    assert!(dialog != Manageability::Manageable && !dialog.is_focus_candidate());
    let fixed = WindowState {
        fixed_size: tessera_core::observed::Observed::Known(true),
        ..tessera_backend_test_support::ordinary()
    };
    let class = classify_manageable(&[WindowType::Normal], &fixed);
    assert!(class != Manageability::Manageable && !class.is_focus_candidate());
}

/// The backend maps transient state to the core verdict the debug inspection reports.
#[test]
fn transient_windows_use_core_unmanaged_reason() {
    let plain = tessera_backend_test_support::ordinary();
    let normal = [WindowType::Normal];
    assert_eq!(
        ewmh::unmanaged_reason_for(&normal, &plain, false, false),
        None
    );
    assert_eq!(
        ewmh::unmanaged_reason_for(&normal, &plain, true, false),
        Some(UnmanagedReason::Transient)
    );
}

/// Shell surfaces use the same core verdict as their non-tileable window type.
#[test]
fn shell_components_use_core_non_tileable_reason() {
    let plain = tessera_backend_test_support::ordinary();
    let normal = [WindowType::Normal];
    assert_eq!(
        ewmh::unmanaged_reason_for(&normal, &plain, false, true),
        Some(UnmanagedReason::NonTileableType)
    );
    assert_eq!(
        ewmh::unmanaged_reason_for(&[WindowType::Dock], &plain, true, false),
        Some(UnmanagedReason::NonTileableType)
    );
}

/// Every mixture of window type, transient, modal, fixed-size and shell facts
/// gets exactly the verdict the core evaluator gives the equivalent kind and
/// traits; the adapter adds no eligibility rule of its own.
#[test]
fn every_fact_mixture_matches_the_core_verdict() {
    use tessera_core::rules::{WindowKind, WindowTraits, managed_verdict};

    for window_type in ALL_TYPES {
        let types: Vec<WindowType> = window_type.into_iter().collect();
        let tileable = matches!(
            window_type,
            None | Some(WindowType::Normal | WindowType::Unknown)
        );
        for transient in [false, true] {
            for shell in [false, true] {
                for modal in [false, true] {
                    for fixed_size in [false, true] {
                        let state = WindowState {
                            modal: Known(modal),
                            fixed_size: tessera_core::observed::Observed::Known(fixed_size),
                            ..tessera_backend_test_support::ordinary()
                        };
                        let kind = if !tileable || shell {
                            WindowKind::SystemSurface
                        } else if transient {
                            WindowKind::Dialog
                        } else {
                            WindowKind::Standard
                        };
                        let expected = managed_verdict(
                            kind,
                            WindowTraits {
                                modal,
                                fixed_size,
                                off_screen: false,
                            },
                        )
                        .unmanaged_reason();
                        assert_eq!(
                            ewmh::unmanaged_reason_for(&types, &state, transient, shell),
                            expected,
                            "{window_type:?} transient={transient} shell={shell} modal={modal} fixed={fixed_size}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn window_type_names_decode_with_or_without_prefix() {
    assert_eq!(
        ewmh::window_type_from_name("_NET_WM_WINDOW_TYPE_SPLASH"),
        WindowType::Splash
    );
    assert_eq!(ewmh::window_type_from_name("UTILITY"), WindowType::Utility);
    assert_eq!(ewmh::window_type_from_name("bogus"), WindowType::Unknown);
}

#[test]
fn all_desktops_marker_is_sticky() {
    assert_eq!(ALL_DESKTOPS, 0xFFFF_FFFF);
    assert!(ewmh::is_all_desktops(Some(0xFFFF_FFFF)));
    assert!(!ewmh::is_all_desktops(Some(0)));
    assert!(!ewmh::is_all_desktops(None));
    assert_eq!(ewmh::resolve_window_desktop(Some(ALL_DESKTOPS), 3), 3);
    assert_eq!(ewmh::resolve_window_desktop(Some(1), 3), 1);
    assert_eq!(ewmh::resolve_window_desktop(None, 3), 3);
}
