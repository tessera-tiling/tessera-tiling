// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Workspace enumeration/observation, read-only inspection and the pointer read of the GNOME
//! adapter against a scripted Shell: the capabilities are Available only if the extension
//! announces them, the answers are what the Shell said at the moment of the read, and a reply that
//! contradicts itself is an error and never an available workspace or a made-up point.

use crate::workspace_shell;

use tessera_backend::BackendOperation;
use tessera_backend::registry::{
    BackendError, BackendEvent, BackendFactory, SessionDriver, UnavailableReason,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_bridge::{WireParent, WireParentId, WireWindowType};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Point;
use tessera_core::rules::{UnmanagedReason, WindowRuleSet};
use workspace_shell::{PushedEvent, ScriptedShell, every_operation, window};

fn adapter(shell: ScriptedShell) -> (GnomeWaylandAdapter, workspace_shell::Handle) {
    let handle = shell.handle();
    (GnomeWaylandAdapter::with_client(shell.client), handle)
}

fn open(adapter: &GnomeWaylandAdapter) -> Box<dyn SessionDriver> {
    adapter.open(&adapter.probe()).expect("connected")
}

fn announcing_all_but(omitted: &[BackendOperation]) -> Vec<String> {
    every_operation()
        .into_iter()
        .filter(|name| !omitted.iter().any(|op| op.as_str() == name))
        .collect()
}

#[test]
fn enumerate_observe_and_inspect_are_available_when_the_extension_announces_them() {
    let (adapter, _model) = adapter(ScriptedShell::start(every_operation()));
    let operations = adapter.probe().operations();
    for op in [
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
        BackendOperation::WindowInspect,
    ] {
        assert!(operations.contains(op), "{op} is not available");
    }
    let driver = open(&adapter);
    assert!(driver.workspace_enumeration().is_some());
    assert!(driver.inspection().is_some());
}

#[test]
fn an_unannounced_workspace_read_is_not_offered() {
    for omitted in [
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
    ] {
        let (adapter, _model) = adapter(ScriptedShell::start(announcing_all_but(&[omitted])));
        let driver = open(&adapter);
        assert!(
            driver.workspace_enumeration().is_none(),
            "{omitted} omitted, yet the workspaces are offered"
        );
        assert!(!adapter.probe().operations().contains(omitted));
    }
}

#[test]
fn an_unannounced_inspection_is_not_offered() {
    let (adapter, _model) = adapter(ScriptedShell::start(announcing_all_but(&[
        BackendOperation::WindowInspect,
    ])));
    let driver = open(&adapter);
    assert!(driver.inspection().is_none());
    assert!(
        !adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowInspect)
    );
}

#[test]
fn the_workspaces_and_the_active_one_are_read_and_read_again() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    let facet = driver.workspace_enumeration().expect("offered");
    assert_eq!(
        facet.workspaces().unwrap(),
        vec![WorkspaceId::new(0), WorkspaceId::new(1)]
    );
    assert_eq!(facet.active().unwrap(), WorkspaceId::new(0));

    // GNOME workspaces are dynamic: one appears, the user moves to it.
    {
        let mut model = model.lock().unwrap();
        model.workspaces.push(None);
        model.active = 2;
    }
    assert_eq!(facet.workspaces().unwrap().len(), 3);
    assert_eq!(facet.active().unwrap(), WorkspaceId::new(2));
}

#[test]
fn an_active_workspace_the_shell_does_not_list_is_an_error_not_a_workspace() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    model.lock().unwrap().answer_with_wrong_active = true;
    let facet = driver.workspace_enumeration().expect("offered");
    assert!(matches!(
        facet.active(),
        Err(BackendError::Malformed { .. })
    ));
}

#[test]
fn the_added_or_removed_workspace_event_reaches_the_app_as_a_workspace_change() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    model
        .lock()
        .unwrap()
        .push
        .push(PushedEvent::WorkspacesChanged {
            active_workspace: 1,
        });
    // The event is delivered ahead of the next answer, as the Shell does.
    driver
        .workspace_enumeration()
        .expect("offered")
        .workspaces()
        .unwrap();
    assert!(
        driver
            .events()
            .unwrap()
            .contains(&BackendEvent::WorkspaceChanged(WorkspaceId::new(1)))
    );
}

#[test]
fn a_gone_extension_is_the_absent_integration_not_an_empty_workspace_list() {
    let (adapter, _model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    adapter.client().lock().unwrap().disconnect();
    assert!(driver.workspace_enumeration().is_none());
    assert!(driver.inspection().is_none());
}

#[test]
fn inspection_describes_every_window_the_shell_lists() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    {
        let mut model = model.lock().unwrap();
        model.workspaces = vec![Some("Work".into()), None];
        model.active = 1;
        model.focused = Some(2);
        model.windows = vec![
            window(1, "Firefox", WireWindowType::Normal),
            window(2, "Firefox", WireWindowType::Normal),
            window(3, "Pavucontrol", WireWindowType::Dialog),
            {
                let mut modal = window(4, "Settings", WireWindowType::Normal);
                modal.state.modal = Some(true);
                modal
            },
            {
                let mut child = window(5, "Editor", WireWindowType::Normal);
                child.parent =
                    WireParent::Id(WireParentId::try_from(1_u64).expect("a positive id"));
                child
            },
            window(6, "Volume", WireWindowType::Utility),
            window(7, "Odd", WireWindowType::Other),
            {
                let mut classless = window(8, "", WireWindowType::Normal);
                classless.wm_instance = Some("fallback-instance".into());
                classless
            },
        ];
    }
    let facet = driver.inspection().expect("offered");
    let rules = WindowRuleSet::default();

    let all = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .unwrap();
    assert_eq!(
        all.iter().map(|w| w.id).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert_eq!(all[0].title, "title 1");
    assert_eq!(all[0].app_name, "Firefox");
    assert_eq!(all[0].application_instance, "firefox");
    assert_eq!(all[0].pid, Some(4001));
    assert!(all[0].is_managed && all[0].unmanaged_reason.is_none());
    assert_eq!(all[2].unmanaged_reason, Some(UnmanagedReason::Transient));
    assert_eq!(all[3].unmanaged_reason, Some(UnmanagedReason::Modal));
    assert_eq!(all[4].unmanaged_reason, Some(UnmanagedReason::Transient));
    assert_eq!(
        all[5].unmanaged_reason,
        Some(UnmanagedReason::NonTileableType)
    );
    assert_eq!(
        all[6].unmanaged_reason,
        Some(UnmanagedReason::NonTileableType)
    );
    assert_eq!(all[7].app_name, "fallback-instance");
    assert!(all[7].is_managed);
    let managed = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .unwrap();
    assert_eq!(managed.iter().map(|w| w.id).collect::<Vec<_>>(), [1, 2, 8]);
    assert!(!managed.iter().any(|w| w.id == 7));

    let redacted = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Redacted,
            },
            &rules,
        )
        .unwrap();
    assert!(redacted.iter().all(|w| w.title == "<redacted>"));

    let apps = facet.apps(InspectionScope::ManagedOnly, &rules).unwrap();
    assert_eq!(apps.len(), 2);
    let firefox = apps.iter().find(|app| app.name == "Firefox").unwrap();
    assert_eq!(firefox.windows, [1, 2]);
    assert!(!apps.iter().any(|app| app.name == "Pavucontrol"));

    let environment = facet.environment().unwrap();
    assert_eq!(
        environment.window_manager.as_deref(),
        Some("GNOME Shell (Mutter 51.1)")
    );
    assert_eq!(environment.current_desktop, Some(1));
    assert_eq!(environment.desktop_count, 2);
    assert_eq!(environment.desktop_names, ["Work", ""]);
    assert_eq!(environment.active_window, Some(2));
    assert_eq!(environment.monitors.len(), 1);
    assert_eq!(environment.monitors[0].name, "Virtual-1");
    assert!(environment.monitors[0].primary);
}

#[test]
fn output_enumeration_is_sorted_by_output_id() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    {
        let mut model = model.lock().unwrap();
        let mut first = model.outputs[0].clone();
        first.connector = "HDMI-1".to_owned();
        let mut second = model.outputs[0].clone();
        second.connector = "DP-1".to_owned();
        model.outputs = vec![first, second];
    }
    let actual: Vec<_> = driver
        .output_enumeration()
        .expect("output enumeration")
        .outputs()
        .expect("outputs")
        .into_iter()
        .map(|output| output.output)
        .collect();
    let mut expected = [
        tessera_backend::OutputId::from_stable_key("HDMI-1"),
        tessera_backend::OutputId::from_stable_key("DP-1"),
    ];
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn the_inspection_reads_the_shell_again_every_time() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    let facet = driver.inspection().expect("offered");
    let rules = WindowRuleSet::default();
    assert!(
        facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .unwrap()
            .is_empty()
    );
    model
        .lock()
        .unwrap()
        .windows
        .push(window(9, "Term", WireWindowType::Normal));
    assert_eq!(
        facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible
                },
                &rules
            )
            .unwrap()
            .len(),
        1
    );
    // Inspection reports the Shell's current workspaces.
    model.lock().unwrap().workspaces.push(None);
    assert_eq!(facet.environment().unwrap().desktop_count, 3);
}

#[test]
fn an_answer_of_another_epoch_is_never_taken_for_the_current_workspaces_or_windows() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    model.lock().unwrap().reply_epoch = Some(99);
    assert!(
        driver
            .workspace_enumeration()
            .expect("offered")
            .workspaces()
            .is_err()
    );
    assert!(driver.inspection().expect("offered").environment().is_err());
}

#[test]
fn a_refused_read_is_the_refusal_not_a_malformed_answer() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    model.lock().unwrap().refuse_reads = Some("controller-busy".into());
    let workspaces = driver
        .workspace_enumeration()
        .expect("offered")
        .workspaces();
    let inspection = driver.inspection().expect("offered").environment();
    for error in [workspaces.unwrap_err(), inspection.unwrap_err()] {
        assert!(
            matches!(
                &error,
                BackendError::UnavailableBackend {
                    reason: UnavailableReason::PeerRefused { kind: tessera_backend::IntegrationKind::ShellExtension, detail },
                    ..
                } if detail == "controller-busy"
            ),
            "{error:?}"
        );
    }
}

#[test]
fn the_pointer_is_offered_only_when_the_extension_announces_it() {
    let (adapter, _model) = adapter(ScriptedShell::start(every_operation()));
    assert!(
        adapter
            .probe()
            .operations()
            .contains(BackendOperation::PointerRead)
    );
    assert!(open(&adapter).pointer_position().is_some());

    let (adapter, _model) = adapter_without_pointer();
    assert!(
        !adapter
            .probe()
            .operations()
            .contains(BackendOperation::PointerRead)
    );
    assert!(open(&adapter).pointer_position().is_none());
}

fn adapter_without_pointer() -> (GnomeWaylandAdapter, workspace_shell::Handle) {
    adapter(ScriptedShell::start(announcing_all_but(&[
        BackendOperation::PointerRead,
    ])))
}

#[test]
fn the_pointer_is_what_the_shell_says_now_in_global_coordinates() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    let facet = driver.pointer_position().expect("offered");
    assert_eq!(facet.pointer().unwrap(), Point::new(1500, 300));

    // A monitor left of the origin gives negative coordinates, and the pointer is read again.
    model.lock().unwrap().pointer = (-300, -20);
    assert_eq!(facet.pointer().unwrap(), Point::new(-300, -20));
}

#[test]
fn a_pointer_answer_of_another_epoch_or_a_refusal_is_never_a_point() {
    let (adapter, model) = adapter(ScriptedShell::start(every_operation()));
    let driver = open(&adapter);
    let facet = driver.pointer_position().expect("offered");
    model.lock().unwrap().reply_epoch = Some(99);
    assert!(facet.pointer().is_err());

    {
        let mut model = model.lock().unwrap();
        model.reply_epoch = None;
        model.refuse_reads = Some("Pointer unavailable".into());
    }
    let error = facet.pointer().unwrap_err();
    assert!(
        matches!(
            &error,
            BackendError::UnavailableBackend {
                reason: UnavailableReason::PeerRefused { detail, .. },
                ..
            } if detail == "Pointer unavailable"
        ),
        "{error:?}"
    );
}
