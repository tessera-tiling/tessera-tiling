// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::WindowId;
use tessera_core::observed::ParentRelation;
use tessera_core::rules::{
    ManagedVerdict, UnmanagedReason, WindowKind, WindowTraits, WindowType, WindowVerdict,
    declared_parent, is_desktop_part, managed_verdict, window_kind_for_types,
};

#[test]
fn managed_verdict_table_covers_kind_and_trait_precedence() {
    let cases: &[(WindowKind, WindowTraits, WindowVerdict, bool)] = &[
        // Standard window: managed unless modal, fixed_size, or off_screen
        (
            WindowKind::Standard,
            WindowTraits {
                modal: false,
                fixed_size: false,
                off_screen: false,
            },
            WindowVerdict::Managed,
            false,
        ),
        (
            WindowKind::Standard,
            WindowTraits {
                modal: false,
                fixed_size: false,
                off_screen: true,
            },
            WindowVerdict::Managed,
            true,
        ),
        (
            WindowKind::Standard,
            WindowTraits {
                modal: true,
                fixed_size: true,
                off_screen: false,
            },
            WindowVerdict::Unmanaged(UnmanagedReason::Modal),
            true,
        ),
        (
            WindowKind::Standard,
            WindowTraits {
                modal: false,
                fixed_size: true,
                off_screen: false,
            },
            WindowVerdict::Unmanaged(UnmanagedReason::FixedSize),
            true,
        ),
        // SystemSurface: always NonTileableType, even if modal or fixed_size
        (
            WindowKind::SystemSurface,
            WindowTraits {
                modal: true,
                fixed_size: true,
                off_screen: false,
            },
            WindowVerdict::Unmanaged(UnmanagedReason::NonTileableType),
            true,
        ),
        // Dialog / Palette: Transient when on screen, Standard when off_screen
        (
            WindowKind::Dialog,
            WindowTraits {
                modal: false,
                fixed_size: true,
                off_screen: false,
            },
            WindowVerdict::Unmanaged(UnmanagedReason::Transient),
            true,
        ),
        (
            WindowKind::Dialog,
            WindowTraits {
                modal: false,
                fixed_size: false,
                off_screen: true,
            },
            WindowVerdict::Managed,
            true,
        ),
        (
            WindowKind::Palette,
            WindowTraits {
                modal: false,
                fixed_size: false,
                off_screen: false,
            },
            WindowVerdict::Unmanaged(UnmanagedReason::Transient),
            true,
        ),
    ];

    for &(kind, traits, expected_window, expected_floating) in cases {
        let actual: ManagedVerdict = managed_verdict(kind, traits);
        assert_eq!(
            actual,
            ManagedVerdict {
                window: expected_window,
                floating: expected_floating,
            },
            "kind={kind:?}, traits={traits:?}"
        );
    }
}

#[test]
fn decoration_verdict_uses_first_recognized_window_type() {
    use tessera_core::rules::{WindowType::*, never_decorated};
    assert!(!never_decorated([]));
    assert!(!never_decorated([Unknown]));
    assert!(never_decorated([Tooltip, Dock, Normal]));
    assert!(!never_decorated([Unknown, Dialog, Splash]));
    for kind in [Desktop, Dock, Splash] {
        assert!(never_decorated([kind]), "{kind:?}");
    }
    for kind in [Normal, Dialog, Utility] {
        assert!(!never_decorated([kind]), "{kind:?}");
    }
    assert!(!never_decorated([Normal, Dock]));
    assert!(never_decorated([Splash, Normal]));
}

#[test]
fn app_window_verdict_distinguishes_failed_and_unrecognized_reads() {
    use tessera_core::rules::{AppWindowVerdict, is_app_window};
    assert_eq!(
        is_app_window(Ok::<_, ()>(Some(WindowKind::Standard))),
        AppWindowVerdict::AppWindow
    );
    assert_eq!(
        is_app_window(Ok::<_, ()>(None)),
        AppWindowVerdict::NotAppWindow
    );
    assert_eq!(
        is_app_window(Err::<Option<WindowKind>, _>(())),
        AppWindowVerdict::Unreadable
    );
}

#[test]
fn declared_types_reduce_to_the_kind_the_verdict_judges() {
    use WindowKind::{Dialog, Standard, SystemSurface};
    use WindowType::{Dialog as DialogType, Dock, Normal, Unknown, Utility};

    // (declared types, transient, shell component, kind)
    let table: &[(&[WindowType], bool, bool, WindowKind)] = &[
        (&[], false, false, Standard),
        (&[Unknown], false, false, Standard),
        (&[Normal], true, false, Dialog),
        // the first recognised type wins over later ones
        (&[Unknown, Dock, Normal], false, false, SystemSurface),
        (&[Normal, Dock], false, false, Standard),
        (&[DialogType], false, false, SystemSurface),
        (&[Utility], true, false, SystemSurface),
        (&[Normal], false, true, SystemSurface),
        (&[Normal], true, true, SystemSurface),
    ];
    for (types, transient, shell, kind) in table {
        assert_eq!(
            window_kind_for_types(types, *transient, *shell),
            *kind,
            "{types:?} transient={transient} shell={shell}"
        );
    }
}

#[test]
fn own_process_pick_candidate_is_rejected() {
    use tessera_core::rules::{PickCandidate, pick_candidate_eligible};
    const OWN: u32 = 10;
    let candidate = |process_id, enabled| PickCandidate {
        process_id,
        enabled,
    };
    // Tessera's own window is never a pick target; a distinct process is.
    assert!(!pick_candidate_eligible(OWN, candidate(OWN, true), None));
    assert!(pick_candidate_eligible(OWN, candidate(99, true), None));
    // A window of ours above the hit swallows the click, enabled or not.
    assert!(!pick_candidate_eligible(
        OWN,
        candidate(99, true),
        Some(candidate(OWN, false))
    ));
    assert!(!pick_candidate_eligible(
        OWN,
        candidate(99, true),
        Some(candidate(OWN, true))
    ));
    // A disabled foreign window above the hit is not ours to judge.
    assert!(pick_candidate_eligible(
        OWN,
        candidate(99, true),
        Some(candidate(98, false))
    ));
}

#[test]
fn a_desktop_part_is_known_by_its_first_known_type_or_by_the_class_of_the_panel() {
    use WindowType::*;
    for part in [
        Dock,
        Desktop,
        Splash,
        Toolbar,
        Notification,
        Menu,
        PopupMenu,
        DropdownMenu,
        Tooltip,
    ] {
        assert!(is_desktop_part(&[part], "App"), "{part:?}");
        assert!(is_desktop_part(&[Unknown, part], "App"), "{part:?}");
    }
    for window in [Normal, Dialog, Utility, Unknown] {
        assert!(!is_desktop_part(&[window], "App"), "{window:?}");
    }
    assert!(!is_desktop_part(&[], "App"));
    assert!(is_desktop_part(&[Normal], "Xfce4-panel"));
}

#[test]
fn a_dialog_or_a_palette_without_a_parent_is_transient_and_a_known_parent_stays() {
    let orphan = |types: &[WindowType]| declared_parent(types, ParentRelation::KnownNone);
    assert_eq!(
        orphan(&[WindowType::Dialog]),
        ParentRelation::TransientWithoutIdentity
    );
    assert_eq!(
        orphan(&[WindowType::Utility]),
        ParentRelation::TransientWithoutIdentity
    );
    assert_eq!(orphan(&[WindowType::Normal]), ParentRelation::KnownNone);
    assert_eq!(orphan(&[]), ParentRelation::KnownNone);
    let parent = ParentRelation::Parent(WindowId::new(7));
    assert_eq!(declared_parent(&[WindowType::Dialog], parent), parent);
}
