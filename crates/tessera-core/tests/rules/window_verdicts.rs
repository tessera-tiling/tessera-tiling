// SPDX-License-Identifier: GPL-3.0-or-later
//! The verdicts every adapter shares: what the tiler does with a window of a given kind.

use tessera_core::layout::WindowId;
use tessera_core::rules::{
    AppWindowVerdict, UnmanagedReason, WindowKind, WindowTraits, effective_window_kind,
    is_app_window, managed_verdict, transient_parent,
};

/// The traits of a window, as an adapter reads them.
fn traits(modal: bool, fixed_size: bool, off_screen: bool) -> WindowTraits {
    WindowTraits {
        modal,
        fixed_size,
        off_screen,
    }
}

#[test]
fn every_kind_and_trait_pair_has_one_verdict() {
    use UnmanagedReason::{FixedSize, Modal, NonTileableType, Transient};
    use WindowKind::{Dialog, Palette, Standard, SystemSurface};

    // (kind, traits, managed, unmanaged reason, floating)
    let table: [(
        WindowKind,
        WindowTraits,
        bool,
        Option<UnmanagedReason>,
        bool,
    ); 12] = [
        (Standard, traits(false, false, false), true, None, false),
        (
            Standard,
            traits(true, false, false),
            false,
            Some(Modal),
            true,
        ),
        (
            Standard,
            traits(false, true, false),
            false,
            Some(FixedSize),
            true,
        ),
        (
            Standard,
            traits(true, true, false),
            false,
            Some(Modal),
            true,
        ),
        (
            Dialog,
            traits(false, false, false),
            false,
            Some(Transient),
            true,
        ),
        (
            Palette,
            traits(false, false, false),
            false,
            Some(Transient),
            true,
        ),
        (
            SystemSurface,
            traits(false, false, false),
            false,
            Some(NonTileableType),
            true,
        ),
        (
            Dialog,
            traits(false, true, false),
            false,
            Some(Transient),
            true,
        ),
        (Dialog, traits(true, false, false), false, Some(Modal), true),
        (
            SystemSurface,
            traits(true, true, false),
            false,
            Some(NonTileableType),
            true,
        ),
        // Off-screen floats a window; a dialog is judged as a standard window, so it stays managed.
        (Standard, traits(false, false, true), true, None, true),
        (Dialog, traits(false, false, true), true, None, true),
    ];
    for (kind, traits, managed, reason, floating) in table {
        let verdict = managed_verdict(kind, traits);
        assert_eq!(verdict.is_managed(), managed, "{kind:?} {traits:?}");
        assert_eq!(verdict.unmanaged_reason(), reason, "{kind:?} {traits:?}");
        assert_eq!(verdict.floating, floating, "{kind:?} {traits:?}");
    }
}

#[test]
fn a_window_is_managed_exactly_when_it_has_no_reason() {
    use WindowKind::{Dialog, Palette, Standard, SystemSurface};

    for kind in [Standard, Dialog, Palette, SystemSurface] {
        for traits in [
            traits(false, false, false),
            traits(true, false, false),
            traits(false, true, false),
            traits(false, false, true),
        ] {
            let verdict = managed_verdict(kind, traits);
            assert_eq!(
                verdict.is_managed(),
                verdict.unmanaged_reason().is_none(),
                "{kind:?} {traits:?}"
            );
        }
    }
}

#[test]
fn off_screen_dialog_is_judged_as_standard() {
    use WindowKind::{Dialog, Palette, Standard, SystemSurface};

    // (kind, off_screen, effective kind)
    let table = [
        (Dialog, true, Standard),
        (Dialog, false, Dialog),
        (Standard, true, Standard),
        (Standard, false, Standard),
        (Palette, true, Palette),
        (Palette, false, Palette),
        (SystemSurface, true, SystemSurface),
        (SystemSurface, false, SystemSurface),
    ];
    for (kind, off_screen, expected) in table {
        assert_eq!(
            effective_window_kind(kind, off_screen),
            expected,
            "{kind:?} off_screen={off_screen}"
        );
    }
}

#[test]
fn a_window_that_does_not_tile_belongs_to_the_first_other_standard_window_of_its_owner() {
    use WindowKind::{Dialog, Palette, Standard};

    let id = WindowId::new;
    // (id, owner, kind)
    let all = [
        (id(1), Some(7), Dialog),
        (id(2), Some(8), Standard),
        (id(3), Some(7), Palette),
        (id(4), Some(7), Standard),
        (id(5), Some(7), Standard),
    ];
    assert_eq!(
        transient_parent(id(1), Some(7), all),
        id(4),
        "the first standard window of the same owner, not the one of another owner"
    );
    assert_eq!(
        transient_parent(id(4), Some(7), all),
        id(5),
        "never the window itself while another standard one exists"
    );
}

#[test]
fn a_window_without_a_standard_sibling_is_its_own_parent() {
    use WindowKind::{Dialog, Standard};

    let id = WindowId::new;
    let all = [(id(1), Some(7), Dialog), (id(2), Some(8), Standard)];
    assert_eq!(transient_parent(id(1), Some(7), all), id(1));
    assert_eq!(transient_parent(id(1), Some(7), []), id(1));
}

#[test]
fn a_window_whose_owner_is_unknown_has_no_parent() {
    use WindowKind::{Dialog, Standard};

    let id = WindowId::new;
    let all = [
        (id(1), None, Dialog),
        (id(2), Some(7), Standard),
        (id(3), None, Standard),
    ];
    assert_eq!(transient_parent(id(1), None::<i32>, all), id(1));
}

#[test]
fn what_a_read_of_the_window_kind_says_decides_whether_the_window_is_followed() {
    use AppWindowVerdict::{AppWindow, NotAppWindow, Unreadable};

    // (what the read answered, verdict)
    let table: [(Result<Option<WindowKind>, &str>, AppWindowVerdict); 5] = [
        (Ok(Some(WindowKind::Standard)), AppWindow),
        (Ok(Some(WindowKind::Dialog)), AppWindow),
        (Ok(Some(WindowKind::Palette)), AppWindow),
        (Ok(None), NotAppWindow),
        (Err("busy app"), Unreadable),
    ];
    for (read, expected) in table {
        assert_eq!(is_app_window(read), expected, "{read:?}");
    }
}

#[test]
fn transient_child_has_its_own_unmanaged_reason() {
    let reason =
        managed_verdict(WindowKind::Dialog, traits(false, false, false)).unmanaged_reason();
    assert_eq!(reason, Some(UnmanagedReason::Transient));
}
