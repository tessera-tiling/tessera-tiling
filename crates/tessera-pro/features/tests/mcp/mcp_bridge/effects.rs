// SPDX-License-Identifier: Elastic-2.0
use super::*;

/// `get_capabilities` answers one boolean per `BackendOperation`, from the same
/// check the pre-check uses, next to `missing_tiling_operations`: hiding one
/// facet flips that operation and no other.
#[test]
fn capabilities_list_every_backend_operation_and_follow_the_facets() {
    use tessera_backend::BackendOperation;

    fn report(fx: &mut Fixture) -> serde_json::Map<String, serde_json::Value> {
        let mut ops = PendingOps::default();
        match submit(
            fx,
            &mut ops,
            Request::Read(tessera_control::ReadRequest::ReadCapabilities),
            Instant::now(),
        )
        .try_recv()
        .unwrap()
        {
            Response::Json(report) => report.as_object().unwrap().clone(),
            other => panic!("capabilities answer as JSON, got {other:?}"),
        }
    }

    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let before = report(&mut fx);
    *fx.shared.faults.hide_workspace_activation.lock().unwrap() = true;
    let after = report(&mut fx);

    assert!(before["missing_tiling_operations"].is_array());
    assert!(before["custom_layouts"].is_array());
    // One key per operation, plus `missing_tiling_operations` and `custom_layouts`.
    assert_eq!(before.len(), BackendOperation::ALL.len() + 2);
    for operation in BackendOperation::ALL {
        let key = operation.as_str();
        if operation == BackendOperation::WorkspaceActivate {
            assert_eq!((&before[key], &after[key]), (&true.into(), &false.into()));
        } else {
            assert_eq!(before[key], after[key], "{operation}");
        }
    }
}

/// Every operation `offers` answers from a facet follows that facet, not the
/// probe report (which still lists it): hiding the facet flips that operation
/// and no other. Red if one of these arms is moved to the report arm.
#[test]
fn facet_backed_operations_are_answered_by_the_facet_not_the_report() {
    use tessera_backend::BackendOperation as Op;

    let hide = |operation: Op, fx: &Fixture| match operation {
        Op::WindowSticky => *fx.shared.faults.hide_sticky.lock().unwrap() = true,
        Op::WorkspaceActivate => *fx.shared.faults.hide_workspace_activation.lock().unwrap() = true,
        Op::WindowMinimize => *fx.shared.faults.hide_minimize.lock().unwrap() = true,
        Op::WindowFocusRequest => *fx.shared.faults.hide_focus_request.lock().unwrap() = true,
        Op::WindowMove => {
            *fx.shared.faults.hide_geometry_request.lock().unwrap() = true;
            *fx.shared.faults.hide_geometry_submit.lock().unwrap() = true;
        }
        other => panic!("{other} is not facet-backed"),
    };
    for flipped in [
        Op::WindowSticky,
        Op::WorkspaceActivate,
        Op::WindowMinimize,
        Op::WindowFocusRequest,
        Op::WindowMove,
    ] {
        let mut fx = fixture_with(CONFIG, Some(snapshot()));
        let mut ops = PendingOps::default();
        let mut read = |fx: &mut Fixture| match submit(
            fx,
            &mut ops,
            Request::Read(tessera_control::ReadRequest::ReadCapabilities),
            Instant::now(),
        )
        .try_recv()
        .unwrap()
        {
            Response::Json(report) => report.as_object().unwrap().clone(),
            other => panic!("capabilities answer as JSON, got {other:?}"),
        };
        let before = read(&mut fx);
        hide(flipped, &fx);
        let after = read(&mut fx);
        for operation in Op::ALL {
            let key = operation.as_str();
            if flipped == operation {
                assert_eq!(
                    (&before[key], &after[key]),
                    (&true.into(), &false.into()),
                    "{operation}"
                );
            } else {
                assert_eq!(before[key], after[key], "{operation}");
            }
        }
    }
}

/// `read_reconciliation` lists the windows whose request is out and the
/// order that waits, with the time left to its deadline.
#[test]
fn reconciliation_resource_lists_pending_orders_with_deadline() {
    // Window 2 is over the limit: its iconify order is out, not yet done.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(0, 0, 1000, 800);
    inventory.windows[0].client = inventory.windows[0].frame;
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\nwindow-max-count: 1\n",
        Some(inventory),
    );
    fx.tick();
    let mut ops = PendingOps::default();
    let report = match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadReconciliation),
        Instant::now(),
    )
    .try_recv()
    .unwrap()
    {
        Response::Json(report) => report,
        other => panic!("reconciliation answers as JSON, got {other:?}"),
    };

    assert_eq!(report["pending"], serde_json::json!([2]));
    let order = report["orders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|order| order["window"] == 2 && order["order"] == "iconify")
        .expect("window 2 holds its iconify order");
    assert_eq!(order["wait"], "running");
    assert!(
        order["due_in_ms"].as_u64().is_some_and(|ms| ms <= 500),
        "{order}"
    );
    assert_eq!(order["attempts"], 1);
    assert!(report["divergences"].is_array() && report["explained"].is_array());
}
