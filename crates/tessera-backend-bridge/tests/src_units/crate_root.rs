// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_backend::WindowState;
use tessera_backend_bridge::*;
use tessera_backend_test_support::assert_eq;
use tessera_core::geometry::{RationalScale, Rect};
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, ParentRelation, Unobserved};

#[test]
fn a_rect_survives_the_wire_form_unchanged() {
    let rect = Rect::new(-10, 20, 640, 480).expect("a rectangle with area");
    assert_eq!(WireRect::from_rect(rect), WireRect::new(-10, 20, 640, 480));
    assert_eq!(WireRect::new(-10, 20, 640, 480).to_rect(), Some(rect));
}

#[test]
fn a_wire_rect_without_area_has_no_neutral_form() {
    assert_eq!(WireRect::new(0, 0, 0, 5).to_rect(), None);
    assert_eq!(WireRect::new(0, 0, 5, 0).to_rect(), None);
}

#[test]
fn the_wire_rect_is_exactly_four_numbers() {
    let wire = WireRect::new(-1, 2, 3, 4);
    let json = serde_json::to_string(&wire).expect("serializes");
    assert_eq!(json, r#"{"x":-1,"y":2,"width":3,"height":4}"#);
    assert_eq!(
        serde_json::from_str::<WireRect>(&json).expect("parses"),
        wire
    );
    let extra = r#"{"x":0,"y":0,"width":1,"height":1,"z":0}"#;
    assert!(serde_json::from_str::<WireRect>(extra).is_err());
    let negative = r#"{"x":0,"y":0,"width":-1,"height":1}"#;
    assert!(serde_json::from_str::<WireRect>(negative).is_err());
}

#[test]
fn a_raw_wire_scale_becomes_the_exact_rational_scale() {
    for factor in [1.0, 1.25, 4.0 / 3.0, 1.5, 1.75, 2.0, 1.001] {
        let wire: WireScale = serde_json::from_str(&factor.to_string()).expect("parses");
        assert_eq!(wire.to_scale(), RationalScale::from_factor(factor));
        assert!(wire.to_scale().is_some());
    }
    assert_eq!(
        WireScale(1.25).to_scale(),
        Some(RationalScale::new(5, 4).unwrap())
    );
    assert_eq!(
        WireScale(4.0 / 3.0).to_scale(),
        Some(RationalScale::new(4, 3).unwrap())
    );
}

#[test]
fn an_invalid_or_off_grid_wire_scale_is_unavailable_never_one() {
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY, 1.234_567] {
        assert_eq!(WireScale(factor).to_scale(), None, "{factor}");
    }
    assert!(serde_json::from_str::<WireScale>("\"5/4\"").is_err());
}

#[test]
fn window_state_action_wire_format() {
    for (action, wire) in [
        (WindowStateAction::Maximize, "\"maximize\""),
        (WindowStateAction::Unmaximize, "\"unmaximize\""),
        (WindowStateAction::Minimize, "\"minimize\""),
        (WindowStateAction::PinSticky, "\"pin_sticky\""),
        (WindowStateAction::UnpinSticky, "\"unpin_sticky\""),
        (WindowStateAction::EnterFullscreen, "\"enter_fullscreen\""),
        (WindowStateAction::ExitFullscreen, "\"exit_fullscreen\""),
    ] {
        assert_eq!(serde_json::to_string(&action).unwrap(), wire);
        assert_eq!(
            serde_json::from_str::<WindowStateAction>(wire).unwrap(),
            action
        );
    }
}

#[test]
fn observation_wire_format() {
    let obs = Observation::Focus {
        window_id: Some(10),
    };
    let json = serde_json::to_string(&obs).unwrap();
    assert_eq!(json, r#"{"kind":"focus","window_id":10}"#);
    assert_eq!(serde_json::from_str::<Observation>(&json).unwrap(), obs);
    let no_focus = r#"{"kind":"focus","window_id":null}"#;
    assert_eq!(
        serde_json::from_str::<Observation>(no_focus).unwrap(),
        Observation::Focus { window_id: None }
    );

    let obs = Observation::Sticky {
        on_all_workspaces: true,
    };
    let json = serde_json::to_string(&obs).unwrap();
    assert_eq!(json, r#"{"kind":"sticky","on_all_workspaces":true}"#);
    assert_eq!(serde_json::from_str::<Observation>(&json).unwrap(), obs);
}

#[test]
fn remaining_observation_and_result_variants_keep_exact_wire_bytes() {
    for (observation, expected) in [
        (
            Observation::Workspace { workspace_id: 2 },
            r#"{"kind":"workspace","workspace_id":2}"#,
        ),
        (
            Observation::WindowWorkspaces {
                workspace_ids: vec![0, 2],
            },
            r#"{"kind":"window_workspaces","workspace_ids":[0,2]}"#,
        ),
        (
            Observation::WindowState {
                maximized: true,
                minimized: false,
            },
            r#"{"kind":"window_state","maximized":true,"minimized":false}"#,
        ),
        (
            Observation::Fullscreen { fullscreen: true },
            r#"{"kind":"fullscreen","fullscreen":true}"#,
        ),
        (
            Observation::Decoration {
                hidden: true,
                ours: false,
            },
            r#"{"kind":"decoration","hidden":true,"ours":false}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&observation).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<Observation>(expected).unwrap(),
            observation
        );
    }

    for (result, expected) in [
        (
            WireOperationResult::Denied {
                operation_id: 1,
                reason: "permission".into(),
            },
            r#"{"status":"denied","detail":{"operation_id":1,"reason":"permission"}}"#,
        ),
        (
            WireOperationResult::Unsupported {
                operation_id: 2,
                reason: "unsupported".into(),
            },
            r#"{"status":"unsupported","detail":{"operation_id":2,"reason":"unsupported"}}"#,
        ),
        (
            WireOperationResult::Error {
                operation_id: 3,
                message: "failed".into(),
            },
            r#"{"status":"error","detail":{"operation_id":3,"message":"failed"}}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&result).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<WireOperationResult>(expected).unwrap(),
            result
        );
    }
}

#[test]
fn wire_operation_result_keeps_its_byte_shape() {
    let json = r#"{"status":"applied","detail":{"operation_id":7,"observed_frame":{"x":1,"y":2,"width":3,"height":4},"unchanged":false}}"#;
    let wire: WireOperationResult = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_string(&wire).unwrap(), json);
    let state = r#"{"status":"applied","detail":{"operation_id":8,"observed_frame":null,"observed_state":{"kind":"sticky","on_all_workspaces":true},"unchanged":true}}"#;
    let wire: WireOperationResult = serde_json::from_str(state).unwrap();
    assert_eq!(serde_json::to_string(&wire).unwrap(), state);
}

#[test]
fn a_bare_or_ambiguous_applied_reply_decodes_to_applied_without_a_frame() {
    let bare = r#"{"status":"applied","detail":{"operation_id":41}}"#;
    let both = r#"{"status":"applied","detail":{"operation_id":41,"observed_frame":{"x":1,"y":2,"width":3,"height":4},"observed_state":{"kind":"sticky","on_all_workspaces":true}}}"#;
    for json in [bare, both] {
        assert_eq!(
            serde_json::from_str::<OperationReply>(json).unwrap(),
            OperationReply::Applied {
                operation_id: 41,
                observed_frame: None,
                signal_monotonic_us: None
            }
        );
    }
    let framed = r#"{"status":"applied","detail":{"operation_id":7,"observed_frame":{"x":1,"y":2,"width":3,"height":4},"unchanged":false}}"#;
    let reply: OperationReply = serde_json::from_str(framed).unwrap();
    assert_eq!(reply.operation_id(), 7);
    assert_eq!(serde_json::to_string(&reply).unwrap(), framed);
}

#[test]
fn the_signal_offset_is_optional_on_the_wire() {
    let old = r#"{"status":"applied","detail":{"operation_id":7,"observed_frame":{"x":1,"y":2,"width":3,"height":4},"unchanged":false}}"#;
    let dated = r#"{"status":"applied","detail":{"operation_id":7,"observed_frame":{"x":1,"y":2,"width":3,"height":4},"signal_monotonic_us":250,"unchanged":false}}"#;
    let signal = |json| match serde_json::from_str::<OperationReply>(json).unwrap() {
        OperationReply::Applied {
            signal_monotonic_us,
            ..
        } => signal_monotonic_us,
        other => panic!("expected Applied, got {other:?}"),
    };
    assert_eq!(signal(old), None);
    assert_eq!(signal(dated), Some(250));
    let reply: OperationReply = serde_json::from_str(dated).unwrap();
    assert_eq!(serde_json::to_string(&reply).unwrap(), dated);
}

#[test]
fn window_state_dto_keeps_its_byte_shape() {
    let json = r#"{"iconic":true,"fullscreen":false,"modal":null,"sticky":true,"fixed_size":false,"maximized":true}"#;
    let dto: WindowStateDto = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_string(&dto).unwrap(), json);
}

#[test]
fn a_null_window_state_fact_decodes_unread_and_a_bool_decodes_known() {
    let json = r#"{"iconic":null,"fullscreen":true,"modal":false,"sticky":null,"fixed_size":null,"maximized":null}"#;
    let state = WindowState::from(serde_json::from_str::<WindowStateDto>(json).unwrap());
    let unread = Observed::Unknown(Unobserved::Unread);
    assert_eq!(
        state,
        WindowState {
            iconic: unread,
            fullscreen: Observed::Known(true),
            // A known fullscreen window is never maximized, whatever the peer sent.
            maximized: Observed::Known(false),
            modal: Observed::Known(false),
            sticky: unread,
            off_space: unread,
            fixed_size: unread,
        }
    );
}

#[test]
fn an_absent_window_state_fact_is_a_decode_error_not_a_default() {
    for absent in [
        "iconic",
        "fullscreen",
        "fixed_size",
        "modal",
        "sticky",
        "maximized",
    ] {
        let mut object = serde_json::json!({
            "iconic": false, "fullscreen": false, "modal": false, "sticky": false,
            "fixed_size": false, "maximized": false,
        });
        object.as_object_mut().unwrap().remove(absent);
        assert!(
            serde_json::from_value::<WindowStateDto>(object).is_err(),
            "{absent} absent must not decode"
        );
    }
}

/// A test-local snapshot window: the adapters' window DTOs carry `parent` the same way.
#[derive(Debug, serde::Deserialize)]
struct WindowWithParent {
    id: u64,
    parent: WireParent,
}

fn parent_of(json: &str) -> Result<ParentRelation, serde_json::Error> {
    serde_json::from_str::<WireParent>(json).map(ParentRelation::from)
}

#[test]
fn every_wire_parent_form_decodes_to_its_relation() {
    assert_eq!(parent_of(r#""none""#).unwrap(), ParentRelation::KnownNone);
    assert_eq!(
        parent_of(r#"{"id":7}"#).unwrap(),
        ParentRelation::Parent(WindowId::new(7))
    );
    assert_eq!(
        parent_of(r#""transient_without_identity""#).unwrap(),
        ParentRelation::TransientWithoutIdentity
    );
    assert_eq!(parent_of(r#""unknown""#).unwrap(), ParentRelation::Unknown);
}

#[test]
fn a_wire_parent_keeps_its_byte_shape() {
    for json in [
        r#""none""#,
        r#"{"id":7}"#,
        r#""transient_without_identity""#,
        r#""unknown""#,
    ] {
        let parent: WireParent = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&parent).unwrap(), json);
    }
}

#[test]
fn a_parent_id_that_is_not_a_positive_integer_is_a_decode_error() {
    for json in [
        r#"{"id":0}"#,
        r#"{"id":-3}"#,
        r#"{"id":1.5}"#,
        r#"{"id":"7"}"#,
        r#"{"id":null}"#,
        "null",
        r#""parent""#,
    ] {
        assert!(parent_of(json).is_err(), "{json} must not decode");
    }
}

#[test]
fn an_absent_parent_is_a_decode_error_not_known_none() {
    assert!(serde_json::from_str::<WindowWithParent>(r#"{"id":3}"#).is_err());
    assert!(serde_json::from_str::<WindowWithParent>(r#"{"id":3,"parent":null}"#).is_err());
}

#[test]
fn a_child_listed_before_its_parent_keeps_the_parent_identity() {
    let page = r#"[{"id":5,"parent":{"id":9}},{"id":9,"parent":"none"}]"#;
    let windows: Vec<WindowWithParent> = serde_json::from_str(page).unwrap();
    let relations: Vec<(u64, ParentRelation)> = windows
        .into_iter()
        .map(|window| (window.id, window.parent.into()))
        .collect();
    assert_eq!(
        relations,
        vec![
            (5, ParentRelation::Parent(WindowId::new(9))),
            (9, ParentRelation::KnownNone),
        ]
    );
}

#[test]
fn a_child_whose_parent_is_missing_from_the_page_keeps_the_parent_identity() {
    let page = r#"[{"id":5,"parent":{"id":9}}]"#;
    let windows: Vec<WindowWithParent> = serde_json::from_str(page).unwrap();
    assert_eq!(
        ParentRelation::from(windows[0].parent),
        ParentRelation::Parent(WindowId::new(9))
    );
}
