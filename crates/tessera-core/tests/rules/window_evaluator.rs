// SPDX-License-Identifier: GPL-3.0-or-later
//! The placement projection of the window evaluator: which observed knowledge authorizes a
//! tiled frame, and which reason keeps a window out of the layout.

use crate::rules::windows::window;

use tessera_core::layout::WindowId;
use tessera_core::model::{Session, WorkspaceId};
use tessera_core::observed::{Observed, ParentRelation, Unobserved, Window, WindowMembership};
use tessera_core::rules::{
    FloatReason, PlacementVerdict, UntiledReason, WindowKind, WindowPlacementClass, WindowRuleSet,
    WindowTraits, managed_verdict, placement_class_under_rules, should_float,
};

const UNREAD: Observed<bool> = Observed::Unknown(Unobserved::Unread);

/// An edit of a neutral window and the reason it must report.
type Case = (fn(&mut Window), UntiledReason);

fn with(edit: impl FnOnce(&mut Window)) -> Window {
    let mut w = window(1);
    edit(&mut w);
    w
}

#[test]
fn a_window_with_every_fact_known_false_and_no_parent_tiles() {
    assert_eq!(window(1).placement(), PlacementVerdict::Tiled);
}

#[test]
fn a_sticky_window_takes_no_slot_and_keeps_the_user_floating_state() {
    let sticky = with(|w| {
        w.observed.membership = WindowMembership::All;
        w.model.floating_by_user = Some(false);
    });
    assert_eq!(
        sticky.placement(),
        PlacementVerdict::Untiled(UntiledReason::Sticky)
    );
    let session = Session::default();
    assert_eq!(
        session.window_placement(&sticky),
        PlacementVerdict::Untiled(UntiledReason::Sticky)
    );
    assert_eq!(sticky.model.floating_by_user, Some(false));

    let pinned_back = with(|w| {
        w.observed.membership = WindowMembership::One(WorkspaceId::new(0));
        w.model.floating_by_user = sticky.model.floating_by_user;
    });
    assert_eq!(pinned_back.placement(), PlacementVerdict::Tiled);
}

#[test]
fn a_modal_window_is_a_focus_candidate_without_a_frame() {
    let modal = with(|w| w.observed.modal = Observed::Known(true));
    assert_eq!(
        modal.placement(),
        PlacementVerdict::Untiled(UntiledReason::Modal)
    );
    let verdict = managed_verdict(
        WindowKind::Standard,
        WindowTraits {
            modal: true,
            ..WindowTraits::default()
        },
    );
    assert!(!verdict.is_managed());
    assert!(verdict.window.is_focus_candidate());
}

#[test]
fn a_known_transient_gets_no_frame_with_or_without_parent_identity() {
    for parent in [
        ParentRelation::Parent(WindowId::new(9)),
        ParentRelation::TransientWithoutIdentity,
    ] {
        let transient = with(|w| w.observed.parent = parent);
        assert_eq!(
            transient.placement(),
            PlacementVerdict::Untiled(UntiledReason::Transient),
            "{parent:?}"
        );
    }
}

#[test]
fn an_unknown_fullscreen_minimized_or_off_space_does_not_authorize_a_frame() {
    let cases: [Case; 3] = [
        (
            |w| w.observed.fullscreen = UNREAD,
            UntiledReason::FullscreenUnknown,
        ),
        (
            |w| w.observed.minimized = UNREAD,
            UntiledReason::MinimizedUnknown,
        ),
        (
            |w| w.observed.off_space = UNREAD,
            UntiledReason::OffSpaceUnknown,
        ),
    ];
    for (edit, reason) in cases {
        let unknown = with(edit);
        assert_eq!(unknown.placement(), PlacementVerdict::Untiled(reason));
    }
}

#[test]
fn an_unknown_minimized_or_off_space_window_stays_visible_without_a_frame() {
    let workspace = WorkspaceId::new(0);
    for unknown in [
        with(|w| w.observed.minimized = UNREAD),
        with(|w| w.observed.off_space = UNREAD),
    ] {
        assert!(unknown.is_visible_on(workspace), "{unknown:?}");
        assert!(!unknown.placement().is_tiled(), "{unknown:?}");
        assert!(!unknown.is_tiled_on(workspace), "{unknown:?}");
    }
}

#[test]
fn should_float_reacts_to_known_true_facts_only() {
    let rules = WindowRuleSet::default();
    for unknown in [
        with(|w| w.observed.minimized = UNREAD),
        with(|w| w.observed.fullscreen = UNREAD),
        with(|w| w.observed.maximized = UNREAD),
        with(|w| w.observed.modal = UNREAD),
    ] {
        assert_eq!(
            should_float(&unknown, &rules),
            FloatReason::NotFloating,
            "{unknown:?}"
        );
    }
}

#[test]
fn an_unknown_maximized_modal_or_parent_is_neutral() {
    let unsupported = Observed::Unknown(Unobserved::Unsupported);
    for unknown in [
        with(|w| w.observed.maximized = unsupported),
        with(|w| w.observed.modal = UNREAD),
        with(|w| w.observed.parent = ParentRelation::Unknown),
    ] {
        assert_eq!(unknown.placement(), PlacementVerdict::Tiled, "{unknown:?}");
    }
}

#[test]
fn known_true_facts_keep_their_own_reasons() {
    let cases: [Case; 4] = [
        (
            |w| w.observed.fullscreen = Observed::Known(true),
            UntiledReason::Fullscreen,
        ),
        (
            |w| w.observed.minimized = Observed::Known(true),
            UntiledReason::Minimized,
        ),
        (
            |w| w.observed.off_space = Observed::Known(true),
            UntiledReason::OffSpace,
        ),
        (
            |w| w.observed.maximized = Observed::Known(true),
            UntiledReason::Maximized,
        ),
    ];
    for (edit, reason) in cases {
        assert_eq!(with(edit).placement(), PlacementVerdict::Untiled(reason));
    }
}

#[test]
fn an_absent_fact_differs_from_an_unknown_one() {
    let absent = with(|w| w.observed.minimized = Observed::Known(false));
    let unknown = with(|w| w.observed.minimized = UNREAD);
    assert_ne!(absent.observed, unknown.observed);
    assert_eq!(absent.placement(), PlacementVerdict::Tiled);
    assert_ne!(unknown.placement(), PlacementVerdict::Tiled);

    let no_parent = with(|w| w.observed.parent = ParentRelation::KnownNone);
    let unknown_parent = with(|w| w.observed.parent = ParentRelation::Unknown);
    assert_ne!(no_parent.observed, unknown_parent.observed);
    assert!(!unknown_parent.is_transient());
}

#[test]
fn placement_class_names_each_reason_once() {
    use UntiledReason::*;
    use WindowPlacementClass as Class;
    let cases = [
        (OwnProcess, Class::Excluded),
        (Sticky, Class::Excluded),
        (Floating, Class::Floating),
        (Minimized, Class::Minimized),
        (MinimizedUnknown, Class::Undetermined),
        (OffSpace, Class::OtherSpace),
        (OffSpaceUnknown, Class::Undetermined),
        (Fullscreen, Class::Fullscreen),
        (FullscreenUnknown, Class::Undetermined),
        (Maximized, Class::Maximized),
        (Transient, Class::Excluded),
        (Modal, Class::Excluded),
        (FixedSize, Class::Excluded),
    ];
    for (reason, class) in cases {
        assert_eq!(
            PlacementVerdict::Untiled(reason).class(),
            class,
            "{reason:?}"
        );
    }
    assert_eq!(PlacementVerdict::Tiled.class(), Class::Tiled);
}

#[test]
fn a_fullscreen_window_is_classed_fullscreen_not_floating() {
    let fullscreen = with(|w| w.observed.fullscreen = Observed::Known(true));
    assert_eq!(
        fullscreen.placement_class(),
        WindowPlacementClass::Fullscreen
    );
    let floated = with(|w| {
        w.observed.fullscreen = Observed::Known(true);
        w.model.floating_by_user = Some(true);
    });
    assert_eq!(floated.placement_class(), WindowPlacementClass::Fullscreen);
}

#[test]
fn placement_class_of_a_floating_window_outranks_only_the_window_roles() {
    let floating = with(|w| {
        w.model.floating_by_user = Some(true);
        w.observed.modal = Observed::Known(true);
    });
    assert_eq!(floating.placement_class(), WindowPlacementClass::Floating);
    let minimized = with(|w| {
        w.model.floating_by_user = Some(true);
        w.observed.minimized = Observed::Known(true);
    });
    assert_eq!(minimized.placement_class(), WindowPlacementClass::Minimized);
    let elsewhere = with(|w| {
        w.model.floating_by_user = Some(true);
        w.observed.off_space = Observed::Known(true);
    });
    assert_eq!(
        elsewhere.placement_class(),
        WindowPlacementClass::OtherSpace
    );
    let sticky_fullscreen = with(|w| {
        w.observed.membership = WindowMembership::All;
        w.observed.fullscreen = Observed::Known(true);
    });
    assert_eq!(
        sticky_fullscreen.placement_class(),
        WindowPlacementClass::Fullscreen
    );
}

#[test]
fn placement_verdict_treats_an_unsupported_fact_as_neutral() {
    let cases: [fn(&mut Window); 4] = [
        |w| w.observed.minimized = Observed::Unknown(Unobserved::Unsupported),
        |w| w.observed.off_space = Observed::Unknown(Unobserved::Unsupported),
        |w| w.observed.fullscreen = Observed::Unknown(Unobserved::Unsupported),
        |w| w.observed.maximized = Observed::Unknown(Unobserved::Unsupported),
    ];
    for edit in cases {
        let window = with(edit);
        assert_eq!(window.placement(), PlacementVerdict::Tiled, "{window:?}");
        assert_eq!(window.placement_class(), WindowPlacementClass::Tiled);
    }
}

#[test]
fn placement_class_of_an_unread_fact_is_undetermined() {
    let cases: [fn(&mut Window); 3] = [
        |w| w.observed.minimized = UNREAD,
        |w| w.observed.off_space = UNREAD,
        |w| w.observed.fullscreen = UNREAD,
    ];
    for edit in cases {
        assert_eq!(
            with(edit).placement_class(),
            WindowPlacementClass::Undetermined
        );
    }
}

#[test]
fn the_session_placement_class_observes_a_pending_minimize_intent() {
    use tessera_core::observed::{Intent, ObsSeq};
    let mut session = Session::default();
    let minimizing = with(|w| {
        w.intent.minimized = Some(Intent {
            value: true,
            issued_after: ObsSeq::new(1),
        });
    });
    let id = minimizing.id();
    assert_eq!(minimizing.placement_class(), WindowPlacementClass::Tiled);
    session.windows.insert(id, minimizing);
    assert_eq!(
        session.placement_class(id),
        Some(WindowPlacementClass::Minimized)
    );
    assert_eq!(session.placement_class(WindowId::new(99)), None);
}

#[test]
fn tiling_membership_follows_the_class_while_visibility_follows_the_facts() {
    let workspace = WorkspaceId::new(0);
    let session = Session::default();
    let unsupported = with(|w| w.observed.minimized = Observed::Unknown(Unobserved::Unsupported));
    assert!(unsupported.is_tiled_on(workspace));
    assert!(session.is_window_tiled(&unsupported));

    let unread = with(|w| w.observed.off_space = UNREAD);
    assert!(unread.is_visible_on(workspace));
    assert!(session.is_window_visible(&unread));
    assert!(!unread.is_tiled_on(workspace));
    assert!(!session.is_window_tiled(&unread));

    let elsewhere = with(|w| w.observed.membership = WindowMembership::One(WorkspaceId::new(3)));
    assert_eq!(elsewhere.placement_class(), WindowPlacementClass::Tiled);
    assert!(!elsewhere.is_tiled_on(workspace));
    assert!(!session.is_window_tiled(&elsewhere));
}

#[test]
fn a_window_rule_floats_only_a_window_the_class_would_tile() {
    let rules = WindowRuleSet {
        float_small_windows: true,
        small_window_size: 400,
        ..WindowRuleSet::default()
    };
    let small = |edit: fn(&mut Window)| {
        with(|w| {
            w.observed.client = tessera_core::geometry::Rect::new(0, 0, 100, 100);
            edit(w);
        })
    };
    type ClassCase = (fn(&mut Window), WindowPlacementClass);
    let cases: [ClassCase; 3] = [
        (|_| {}, WindowPlacementClass::Floating),
        (
            |w| w.observed.fullscreen = Observed::Known(true),
            WindowPlacementClass::Fullscreen,
        ),
        (
            |w| w.observed.parent = ParentRelation::Parent(WindowId::new(9)),
            WindowPlacementClass::Excluded,
        ),
    ];
    for (edit, class) in cases {
        assert_eq!(
            placement_class_under_rules(&small(edit), &rules, None),
            class
        );
    }
    assert_eq!(
        placement_class_under_rules(&window(1), &WindowRuleSet::default(), None),
        WindowPlacementClass::Tiled
    );
}
