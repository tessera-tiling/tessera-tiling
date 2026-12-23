// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspection facet contract: absence is an explicit error, presence is served
//! through the neutral model.

use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSlug, EnvironmentDebugInfo, InspectionFacet, OperationSet, Probe, SessionDriver,
    Snapshot, UnavailableReason, WindowDebugInfo,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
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
        app_name: "com.example.Vm".to_owned(),
        application_instance: "vm".to_owned(),
        frame,
        frame_extents: None,
        pid: Some(42),
        snapshot,
        kind: WindowKind::Standard,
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
