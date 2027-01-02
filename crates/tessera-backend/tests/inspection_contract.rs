// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspection facet contract: absence is an explicit error, presence is served
//! through the neutral model.

use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSlug, EnvironmentDebugInfo, InspectionFacet, OperationSet, Probe, SessionDriver,
    Snapshot, UnavailableReason, WindowDebugInfo,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::fakes::{FacetDriver, PRIMARY, required_operations};
use tessera_core::rules::WindowRuleSet;

struct Driver {
    inspection: bool,
    required: FacetDriver,
}

impl SessionDriver for Driver {
    fn session_operations(&self) -> OperationSet {
        self.required.session_operations()
    }
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&self.required)
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::malformed("snapshot", "not needed here"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        self.inspection.then_some(self as &dyn InspectionFacet)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

impl InspectionFacet for Driver {
    fn windows(
        &self,
        request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        let mut window = WindowDebugInfo {
            id: 7,
            title: "secret".to_owned(),
            app_name: "Term".to_owned(),
            application_instance: "term".to_owned(),
            frame: tessera_core::geometry::Rect::new(0, 0, 10, 10).unwrap(),
            frame_extents: None,
            is_managed: true,
            unmanaged_reason: None,
            fullscreen: tessera_core::observed::Observed::Unknown(
                tessera_core::observed::Unobserved::Unread,
            ),
            placement: tessera_core::rules::WindowPlacementClass::Tiled,
            pid: None,
        };
        window.apply_redaction(request.titles.is_redacted());
        Ok(vec![window])
    }

    fn apps(
        &self,
        _scope: InspectionScope,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        Ok(Vec::new())
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Ok(EnvironmentDebugInfo {
            window_manager: Some("fake".to_owned()),
            current_desktop: Some(0),
            desktop_count: 1,
            desktop_names: vec!["one".to_owned()],
            details: Vec::new(),
            active_window: None,
            monitors: Vec::new(),
        })
    }
}

pub(crate) struct Factory {
    inspection: bool,
}

impl BackendFactory for Factory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        let required = OperationSet::tiling_required();
        Probe::available(if self.inspection {
            required.with(BackendOperation::WindowInspect)
        } else {
            required
        })
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver {
            inspection: self.inspection,
            required: required_operations(),
        }))
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        if self.inspection {
            // `select_inspection` declares the inspection facet alone, so
            // the read-only session exposes nothing else.
            Ok(Box::new(Driver {
                inspection: true,
                required: required_operations().with_operations(OperationSet::serving(&[])),
            }))
        } else {
            Err(tessera_backend::unsupported_operation(
                BackendOperation::WindowInspect,
                tessera_backend::UnsupportedReason::NotImplemented,
            ))
        }
    }
}

pub(crate) static FACTORY_WITH: Factory = Factory { inspection: true };
pub(crate) static FACTORY_WITHOUT: Factory = Factory { inspection: false };

fn session(inspection: bool) -> tessera_backend::BackendSession {
    let registry = BackendRegistry::new().register(if inspection {
        &FACTORY_WITH as &dyn BackendFactory
    } else {
        &FACTORY_WITHOUT as &dyn BackendFactory
    });
    registry.select(None).expect("selectable")
}

#[test]
fn a_driver_without_the_inspection_facet_is_explicitly_unsupported() {
    let session = session(false);
    assert!(
        !session
            .capabilities()
            .is_available(BackendOperation::WindowInspect)
    );
    let error = session.inspection().err().expect("inspection is absent");
    assert_eq!(error.operation(), Some(BackendOperation::WindowInspect));
    assert!(matches!(error, BackendError::UnsupportedOperation { .. }));
}

#[test]
fn a_driver_with_the_inspection_facet_serves_the_neutral_model() {
    let session = session(true);
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::WindowInspect)
    );
    let facet = session.inspection().expect("inspection is present");
    let windows = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Redacted,
            },
            &WindowRuleSet::default(),
        )
        .expect("windows");
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].title, tessera_core::text::REDACTED_TITLE);
    assert_eq!(facet.environment().unwrap().desktop_count, 1);
}

#[test]
fn the_registry_opens_a_read_only_inspection_session() {
    let registry = BackendRegistry::new().register(&FACTORY_WITH as &dyn BackendFactory);
    let session = registry
        .select_inspection()
        .expect("the adapter can inspect");
    let facet = session.inspection().expect("inspection is present");
    assert_eq!(
        facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &WindowRuleSet::default()
            )
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_registry_without_an_inspector_reports_the_reason() {
    let registry = BackendRegistry::new().register(&FACTORY_WITHOUT as &dyn BackendFactory);
    let error = registry
        .select_inspection()
        .expect_err("the adapter cannot inspect");
    assert!(
        matches!(error, BackendError::NoAvailableBackend { .. }),
        "{error:?}"
    );
    let BackendError::NoAvailableBackend { reasons } = &error else {
        unreachable!("matched above");
    };
    assert!(
        reasons
            .iter()
            .any(|(_, reason)| matches!(reason, UnavailableReason::InspectionSessionFailed { .. })),
        "{reasons:?}"
    );
}

/// The read-only session `select_inspection` opens declares inspection, plus the session
/// contract it serves: the inventory, the window geometry it reads and the window changes it
/// announces.
#[test]
fn the_read_only_inspection_session_declares_what_it_serves() {
    let read_only = FACTORY_WITH.open_inspection().expect("inspection opens");
    assert_eq!(
        tessera_backend_test_support::contract::declaration_mismatches(
            OperationSet::from_slice(&[
                BackendOperation::WindowEnumerate,
                BackendOperation::WindowGeometryRead,
                BackendOperation::WindowObserve,
                BackendOperation::WindowInspect
            ]),
            read_only.as_ref()
        ),
        Vec::<String>::new()
    );
}

/// A fullscreen window (a virtual machine's or a proxy's full-screen client) is named
/// fullscreen in the inspection, never floating, even when a floating rule matches it.
#[test]
fn a_fullscreen_window_is_never_reported_as_floating() {
    use tessera_backend::{RawInspectedWindow, evaluate_inspected_window};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, WorkspaceId};
    use tessera_core::observed::{Observed, Window as ObservedWindow};
    use tessera_core::rules::{WindowKind, WindowPlacementClass, WindowRule, WindowTraits};

    let frame = Rect::new(0, 0, 1920, 1080).unwrap();
    let mut snapshot = ObservedWindow::new(WindowId::new(7), OutputId::new(1), WorkspaceId::new(0));
    snapshot.observed.frame = Some(frame);
    snapshot.observed.client = Some(frame);
    snapshot.observed.identity.class = "com.example.Vm".into();
    snapshot.observed.fullscreen = Observed::Known(true);
    let raw = RawInspectedWindow {
        id: 7,
        title: "Guest".to_owned(),
        application_class: "com.example.Vm".to_owned(),
        application_instance: "vm".to_owned(),
        frame,
        frame_extents: None,
        pid: Some(42),
        snapshot,
        kind: Some(WindowKind::Standard),
        traits: WindowTraits::default(),
    };
    let request = InspectionRequest {
        scope: InspectionScope::ManagedOnly,
        titles: TitleVisibility::Visible,
    };
    let floating_rule = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("com.example.Vm", vec!["Guest"])],
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    };

    for rules in [WindowRuleSet::default(), floating_rule] {
        let info = evaluate_inspected_window(raw.clone(), request, &rules)
            .expect("managed window included");
        assert_eq!(info.placement, WindowPlacementClass::Fullscreen);
    }
}

#[test]
fn inventory_rules_classify_metadata_order_and_limits() {
    use std::collections::HashSet;
    use tessera_backend::{
        BackendSlug, MAX_DESKTOPS, OutputId, OutputInfo, RawInspectedWindow, WindowId,
        evaluate_inspected_window, every_foreign_app_unlisted, resolve_window_workspace,
        select_client_list, skip_malformed_window, sort_outputs_by_id, validated_desktop_count,
        window_is_resizable, window_membership_or_active,
    };
    use tessera_core::PhysicalSize;
    use tessera_core::geometry::Rect;
    use tessera_core::model::{OutputId as CoreOutputId, WorkspaceId};
    use tessera_core::observed::{ParentRelation, Window as ObservedWindow, WindowMembership};
    use tessera_core::rules::{UnmanagedReason, WindowKind, WindowTraits};

    let frame = Rect::new(0, 0, 800, 600).unwrap();
    let make_raw = |id: u64, class: &str, instance: &str, kind: Option<WindowKind>, parent| {
        let mut snapshot =
            ObservedWindow::new(WindowId::new(id), CoreOutputId::new(1), WorkspaceId::new(0));
        snapshot.observed.frame = Some(frame);
        snapshot.observed.client = Some(frame);
        snapshot.observed.identity.class = class.into();
        snapshot.observed.parent = parent;
        RawInspectedWindow {
            id,
            title: format!("Win {id}"),
            application_class: class.to_owned(),
            application_instance: instance.to_owned(),
            frame,
            frame_extents: None,
            pid: Some(42),
            snapshot,
            kind,
            traits: WindowTraits::default(),
        }
    };

    let request = InspectionRequest {
        scope: InspectionScope::All,
        titles: TitleVisibility::Visible,
    };
    let rules = WindowRuleSet::default();
    let slug = BackendSlug::new("test-backend");

    // Mix transient, absent class, unknown role, malformed window read, and standard window.
    let inputs = vec![
        Ok(Some(make_raw(
            10,
            "org.App",
            "app",
            Some(WindowKind::Standard),
            ParentRelation::KnownNone,
        ))),
        Err(BackendError::malformed("WM_STATE", "short read")),
        Ok(Some(make_raw(
            20,
            "",
            "fallback-instance",
            Some(WindowKind::Standard),
            ParentRelation::TransientWithoutIdentity,
        ))),
        Ok(Some(make_raw(30, "", "", None, ParentRelation::KnownNone))),
    ];

    let retained: Vec<_> = inputs
        .into_iter()
        .enumerate()
        .filter_map(|(idx, res)| {
            skip_malformed_window(slug, WindowId::new((idx + 1) as u64 * 10), res)
                .expect("malformed is skipped without failing")
        })
        .filter_map(|raw| evaluate_inspected_window(raw, request, &rules))
        .collect();
    assert_eq!(
        retained.iter().map(|w| w.id).collect::<Vec<_>>(),
        vec![10, 20, 30]
    );
    assert!(retained[0].is_managed);
    assert_eq!(retained[0].app_name, "org.App");
    assert_eq!(
        retained[1].unmanaged_reason,
        Some(UnmanagedReason::Transient)
    );
    assert_eq!(retained[1].app_name, "fallback-instance");
    assert_eq!(
        retained[2].unmanaged_reason,
        Some(UnmanagedReason::NonTileableType)
    );
    assert_eq!(retained[2].app_name, "");

    let non_malformed = skip_malformed_window::<RawInspectedWindow>(
        slug,
        WindowId::new(99),
        Err(BackendError::PermissionRequired {
            operation: BackendOperation::WindowObserve,
        }),
    );
    assert!(matches!(
        non_malformed,
        Err(BackendError::PermissionRequired { .. })
    ));

    // K37: Output enumeration sorts monitors by OutputId.
    let mut outputs = vec![
        OutputInfo {
            output: OutputId::from_stable_key("HDMI-2"),
            name: "HDMI-2".to_owned(),
            connector: Some("HDMI-2".to_owned()),
            identity: None,
            frame: Some(frame),
            physical_size: PhysicalSize::Reported {
                width_mm: 500,
                height_mm: 300,
            },
            primary: false,
            connected: true,
        },
        OutputInfo {
            output: OutputId::from_stable_key("DP-1"),
            name: "DP-1".to_owned(),
            connector: Some("DP-1".to_owned()),
            identity: None,
            frame: Some(frame),
            physical_size: PhysicalSize::Reported {
                width_mm: 500,
                height_mm: 300,
            },
            primary: true,
            connected: true,
        },
    ];
    let mut expected_ids = vec![outputs[0].output, outputs[1].output];
    expected_ids.sort();
    sort_outputs_by_id(&mut outputs);
    assert_eq!(
        outputs.iter().map(|o| o.output).collect::<Vec<_>>(),
        expected_ids
    );

    // K68: every foreign app unlisted warning.
    assert!(!every_foreign_app_unlisted(
        &HashSet::new(),
        &HashSet::new()
    ));
    assert!(every_foreign_app_unlisted(
        &HashSet::from([3, 4]),
        &HashSet::from([3, 4])
    ));
    assert!(!every_foreign_app_unlisted(
        &HashSet::from([3, 4]),
        &HashSet::from([3])
    ));

    // K69: resizable via size_settable or zoom_enabled.
    assert!(!window_is_resizable(false, false));
    assert!(window_is_resizable(true, false));
    assert!(window_is_resizable(false, true));

    // K97: stacking order preference over client list fallback.
    assert_eq!(
        select_client_list(Some(vec![WindowId::new(2), WindowId::new(1)]), || {
            panic!("fallback unused when stacking is non-empty")
        })
        .unwrap(),
        vec![WindowId::new(2), WindowId::new(1)]
    );
    assert_eq!(
        select_client_list(Some(Vec::new()), || Ok(vec![WindowId::new(3)])).unwrap(),
        vec![WindowId::new(3)]
    );
    assert_eq!(
        select_client_list(None, || Ok(vec![WindowId::new(4)])).unwrap(),
        vec![WindowId::new(4)]
    );

    // K99: missing desktop resolves to known membership of active workspace.
    assert_eq!(resolve_window_workspace(None, 3), 3);
    assert_eq!(resolve_window_workspace(Some(1), 3), 1);
    assert_eq!(
        window_membership_or_active(None, false, 3),
        WindowMembership::One(WorkspaceId::new(3))
    );
    assert_eq!(
        window_membership_or_active(Some(1), true, 3),
        WindowMembership::All
    );

    // K103: missing desktop count defaults to 1 and > 4096 is rejected.
    assert_eq!(validated_desktop_count(None, "COUNT").unwrap(), 1);
    assert_eq!(
        validated_desktop_count(Some(MAX_DESKTOPS), "COUNT").unwrap(),
        MAX_DESKTOPS
    );
    assert!(matches!(
        validated_desktop_count(Some(MAX_DESKTOPS + 1), "COUNT"),
        Err(BackendError::Malformed { .. })
    ));
}

#[test]
fn observed_frames_match_only_within_two_pixels_on_every_dimension() {
    use tessera_backend::inspection::matching_observed_frames;
    use tessera_core::geometry::Rect;
    let base = Rect::new(20, 20, 100, 100).unwrap();
    for (frame, expected) in [
        (Rect::new(22, 18, 102, 98).unwrap(), true),
        (Rect::new(23, 20, 100, 100).unwrap(), false),
        (Rect::new(20, 23, 100, 100).unwrap(), false),
        (Rect::new(20, 20, 103, 100).unwrap(), false),
        (Rect::new(20, 20, 100, 103).unwrap(), false),
    ] {
        assert_eq!(matching_observed_frames(base, frame), expected);
    }
}

#[test]
fn a_pick_requires_exactly_one_candidate() {
    use tessera_backend::inspection::unique_picked_window;
    use tessera_core::{geometry::Rect, layout::WindowId};
    let first = WindowId::new(1);
    let second = WindowId::new(2);
    let frame = Rect::new(0, 0, 100, 100).unwrap();
    let candidate = |id| (id, "title", "class", Some(frame));
    assert_eq!(unique_picked_window("title", "class", frame, []), None);
    assert_eq!(
        unique_picked_window("title", "class", frame, [candidate(first)]),
        Some(first)
    );
    assert_eq!(
        unique_picked_window(
            "title",
            "class",
            frame,
            [candidate(first), candidate(second)]
        ),
        None
    );
    assert_eq!(
        unique_picked_window("wrong", "class", frame, [candidate(first)]),
        None
    );
    assert_eq!(
        unique_picked_window("title", "wrong", frame, [candidate(first)]),
        None
    );
    assert_eq!(
        unique_picked_window(
            "title",
            "class",
            Rect::new(1, 0, 100, 100).unwrap(),
            [candidate(first)]
        ),
        None
    );
}

#[test]
fn a_pick_target_must_be_a_recognized_non_panel_window() {
    use tessera_backend::inspection::eligible_pick_target;
    use tessera_core::rules::WindowKind;
    for kind in [WindowKind::Standard, WindowKind::Dialog] {
        assert!(eligible_pick_target(true, false, Some(kind)));
        assert!(!eligible_pick_target(false, false, Some(kind)));
        assert!(!eligible_pick_target(true, true, Some(kind)));
    }
    assert!(!eligible_pick_target(true, false, None));
}

#[test]
fn a_pick_reuses_an_open_selector_and_ignores_repeated_starts() {
    use tessera_backend::inspection::begin_pick_selector;
    assert_eq!(begin_pick_selector(false, false), Some(true));
    assert_eq!(begin_pick_selector(false, true), Some(false));
    assert_eq!(begin_pick_selector(true, false), None);
    assert_eq!(begin_pick_selector(true, true), None);
}

#[test]
fn desktop_selection_prefers_a_known_foreground_over_inventory_order() {
    use tessera_backend::inspection::observed_desktop;
    let windows = [(1, Some(12)), (2, None), (3, Some(7))];
    assert_eq!(observed_desktop(Some(3), windows), Some(7));
    assert_eq!(observed_desktop(Some(2), windows), Some(12));
    assert_eq!(observed_desktop(Some(4), windows), Some(12));
    assert_eq!(observed_desktop(None, [(2, None::<u8>)]), None);
}

#[test]
fn pick_crosshair_uses_black_ink_and_white_background() {
    assert_eq!(
        tessera_backend::inspection::PICK_CROSSHAIR_COLORS,
        [[0; 3], [u16::MAX; 3]]
    );
}
