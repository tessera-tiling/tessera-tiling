// SPDX-License-Identifier: GPL-3.0-or-later
//! Output geometry and window association contracts.

use crate::fake_script::{Script, answer, page, rect, serve_on_bus, window};
use crate::{admitting_adapter, connector};
use std::sync::{Arc, Mutex};
use tessera_backend::registry::BackendError;
use tessera_backend::registry::BackendFactory;
use tessera_backend_bridge::{WireRect, WireScale};
use tessera_backend_kwin::protocol::{KWinOutputDto, KWinResponse, KWinSnapshotPage};
use tessera_core::geometry::RationalScale;
use tessera_core::layout::WindowId;

/// See `tests/support/script_behavior.rs` for the shared script output contract.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_output_geometry_facet_and_window_associations() {
    use tessera_core::geometry::RationalScale;

    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let mut w1 = window(10);
    w1.output = Some(1);
    let mut w2 = window(20);
    w2.output = Some(2);

    let answer_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![
                KWinOutputDto {
                    identity: None,
                    id: 1,
                    name: "DP-1".to_owned(),
                    geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                    work_area: Some(WireRect::new(0, 32, 1920, 1048)),
                    scale: Some(WireScale(1.25)),
                    primary: false,
                },
                KWinOutputDto {
                    identity: None,
                    id: 2,
                    name: "HDMI-1".to_owned(),
                    geometry: Some(WireRect::new(1920, 0, 1280, 720)),
                    work_area: Some(WireRect::new(1920, 0, 1280, 720)),
                    scale: Some(WireScale(1.5)),
                    primary: true,
                },
            ],
            workspaces_count: 2,
            workspace_keys: Vec::new(),
            focused_window: Some(10),
            ..page(epoch, 0, 1, vec![w1.clone(), w2.clone()])
        })
    });

    let snapshot = driver.snapshot().expect("snapshot");
    answer_thread.join().expect("script thread ends");

    assert_eq!(snapshot.outputs.len(), 2);
    assert!(!snapshot.outputs[0].primary);
    assert!(snapshot.outputs[1].primary);

    assert_eq!(snapshot.windows[0].output, Some(connector("DP-1")));
    assert_eq!(snapshot.windows[1].output, Some(connector("HDMI-1")));

    let geom = driver.output_geometry().expect("output_geometry facet");
    assert_eq!(
        geom.work_area(connector("DP-1")).unwrap(),
        rect(0, 32, 1920, 1048)
    );
    assert_eq!(
        geom.work_area(connector("HDMI-1")).unwrap(),
        rect(1920, 0, 1280, 720)
    );
    assert!(
        geom.work_area(tessera_backend::facets::OutputId::new(99))
            .is_err()
    );

    assert_eq!(
        geom.scale(connector("DP-1")).unwrap(),
        RationalScale::new(5, 4).unwrap()
    );
    assert_eq!(
        geom.scale(connector("HDMI-1")).unwrap(),
        RationalScale::new(3, 2).unwrap()
    );

    assert_eq!(
        geom.work_area_source(),
        tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations
    );
}

/// Windows with invalid frames are skipped and snapshots without valid outputs error.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_snapshot_never_invents_geometry() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    // 1. Invalid window frame is omitted
    let mut w_bad = window(30);
    w_bad.frame = None; // no usable frame: the window is skipped, not invented
    let w_good = window(31);

    let answer_first = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![KWinOutputDto {
                identity: None,
                id: 1,
                name: "DP-1".to_owned(),
                geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                work_area: Some(WireRect::new(0, 0, 1920, 1080)),
                scale: Some(WireScale(1.0)),
                primary: true,
            }],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(31),
            ..page(epoch, 0, 1, vec![w_bad.clone(), w_good.clone()])
        })
    });

    let snapshot = driver.snapshot().expect("snapshot succeeds");
    answer_first.join().expect("script thread ends");
    assert_eq!(snapshot.windows.len(), 1, "invalid window was skipped");
    assert_eq!(snapshot.windows[0].window, WindowId::new(31));

    // 2. Snapshot with no valid outputs fails with a typed error
    let answer_second = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![KWinOutputDto {
                identity: None,
                id: 1,
                name: "bad-output".to_owned(),
                geometry: None, // no usable geometry: the output is not invented
                work_area: None,
                scale: Some(WireScale(1.0)),
                primary: true,
            }],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(32),
            ..page(epoch, 0, 1, vec![window(32)])
        })
    });

    let err = driver
        .snapshot()
        .expect_err("snapshot must fail when no output has a frame");
    answer_second.join().expect("script thread ends");
    assert!(
        matches!(&err, BackendError::Malformed { property, .. } if property == "snapshot"),
        "expected Malformed snapshot, got {err:?}"
    );
}

/// The events a test subscriber saw: `LEVEL message=... field=...`, one entry per event.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for Captured {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                self.0.push_str(&format!(" {}={value:?}", field.name()));
            }
        }
        let mut text = Text(event.metadata().level().to_string());
        event.record(&mut text);
        self.0.lock().unwrap().push(text.0);
    }
}

/// A window without a usable frame is skipped at `debug`, the level the X11 inventory uses for a
/// malformed window: a snapshot per tick must not flood the warn log.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_window_with_invalid_frame_is_logged_at_debug() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");
    let mut bad = window(30);
    bad.frame = None;
    let answered = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![KWinOutputDto {
                identity: None,
                id: 1,
                name: "DP-1".to_owned(),
                geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                work_area: Some(WireRect::new(0, 0, 1920, 1080)),
                scale: Some(WireScale(1.0)),
                primary: true,
            }],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(31),
            ..page(epoch, 0, 1, vec![bad.clone(), window(31)])
        })
    });
    let captured = Captured::default();
    let guard = tracing::subscriber::set_default(captured.clone());
    driver.snapshot().expect("snapshot succeeds");
    drop(guard);
    answered.join().expect("script thread ends");
    let skipped: Vec<String> = captured
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.contains("invalid frame"))
        .cloned()
        .collect();
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(skipped[0].starts_with("DEBUG"), "{skipped:?}");
}

/// OutputGeometry decodes exact rational fractional scales from the KWin snapshot.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_output_geometry_fractional_scale_contract() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let w1 = window(10);
    let answer_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![
                KWinOutputDto {
                    identity: None,
                    id: 1,
                    name: "DP-1".to_owned(),
                    geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                    work_area: Some(WireRect::new(0, 32, 1920, 1048)),
                    scale: Some(WireScale(1.25)),
                    primary: true,
                },
                KWinOutputDto {
                    identity: None,
                    id: 2,
                    name: "DP-2".to_owned(),
                    geometry: Some(WireRect::new(1920, 0, 2560, 1440)),
                    work_area: Some(WireRect::new(1920, 0, 2560, 1440)),
                    scale: Some(WireScale(1.5)),
                    primary: false,
                },
                KWinOutputDto {
                    identity: None,
                    id: 3,
                    name: "HDMI-1".to_owned(),
                    geometry: Some(WireRect::new(4480, 0, 1920, 1080)),
                    work_area: Some(WireRect::new(4480, 0, 1920, 1080)),
                    scale: Some(WireScale(2.0)),
                    primary: false,
                },
                KWinOutputDto {
                    identity: None,
                    id: 4,
                    name: "eDP-1".to_owned(),
                    geometry: Some(WireRect::new(0, 1080, 1920, 1080)),
                    work_area: Some(WireRect::new(0, 1080, 1920, 1080)),
                    scale: Some(WireScale(1.0)),
                    primary: false,
                },
            ],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(10),
            ..page(epoch, 0, 1, vec![w1.clone()])
        })
    });

    let snapshot = driver.snapshot().expect("snapshot succeeds");
    answer_thread.join().expect("script thread ends");
    assert_eq!(snapshot.outputs.len(), 4);

    let geom = driver.output_geometry().expect("output_geometry facet");

    // Output 1: 1.25 -> 5/4
    assert_eq!(
        geom.scale(connector("DP-1")).unwrap(),
        RationalScale::new(5, 4).unwrap()
    );

    // Output 2: 1.5 -> 3/2
    assert_eq!(
        geom.scale(connector("DP-2")).unwrap(),
        RationalScale::new(3, 2).unwrap()
    );

    // Output 3: 2.0 -> 2/1
    assert_eq!(
        geom.scale(connector("HDMI-1")).unwrap(),
        RationalScale::new(2, 1).unwrap()
    );

    // Output 4: 1.0 -> 1/1
    assert_eq!(geom.scale(connector("eDP-1")).unwrap(), RationalScale::ONE);

    // Non-existent output produces typed unknown output error
    assert!(
        geom.scale(tessera_backend::facets::OutputId::new(999))
            .is_err()
    );
}

/// Contract test: an output reporting an unparsable/invalid scale produces a typed error.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_output_geometry_invalid_scale_rejects_with_malformed() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let w1 = window(20);
    let answer_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![KWinOutputDto {
                identity: None,
                id: 1,
                name: "DP-1".to_owned(),
                geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                work_area: Some(WireRect::new(0, 0, 1920, 1080)),
                scale: Some(WireScale(0.0)),
                primary: true,
            }],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(20),
            ..page(epoch, 0, 1, vec![w1.clone()])
        })
    });

    let _snapshot = driver.snapshot().expect("snapshot succeeds");
    answer_thread.join().expect("script thread ends");

    let geom = driver.output_geometry().expect("output_geometry facet");
    let err = geom.scale(connector("DP-1")).unwrap_err();
    assert!(matches!(err, BackendError::Malformed { .. }));
}

/// Contract test: an output without a rotation is unknown, never an invented `Normal`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_output_geometry_absent_rotation_is_not_invented() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let w1 = window(31);
    let answer_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: vec![KWinOutputDto {
                identity: None,
                id: 1,
                name: "DP-1".to_owned(),
                geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                work_area: Some(WireRect::new(0, 0, 1920, 1080)),
                scale: Some(WireScale(1.0)),
                primary: true,
            }],
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(31),
            ..page(epoch, 0, 1, vec![w1.clone()])
        })
    });

    let _snapshot = driver.snapshot().expect("snapshot succeeds");
    answer_thread.join().expect("script thread ends");

    let geom = driver.output_geometry().expect("output_geometry facet");
    let result = geom.rotation(connector("DP-1"));
    assert!(
        matches!(
            result,
            Err(BackendError::UnsupportedOperation {
                operation: tessera_backend::BackendOperation::OutputGeometryRead,
                reason: tessera_backend::UnsupportedReason::NotImplemented,
            })
        ),
        "{result:?}"
    );
}

/// The snapshot after the script listed `outputs` as (wire id, connector) in that order, with one
/// window on the output the script numbered 1. `None` when no private bus is available.
fn snapshot_with_outputs(
    outputs: [(u64, &'static str); 2],
) -> Option<tessera_backend::facets::Snapshot> {
    let adapter = admitting_adapter();
    let _bus = serve_on_bus(|builder| adapter.serve(builder))?;
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");
    let mut on_first = window(10);
    on_first.output = Some(1);
    let answer_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(KWinSnapshotPage {
            outputs: outputs
                .iter()
                .map(|(id, name)| KWinOutputDto {
                    identity: None,
                    id: *id,
                    name: (*name).to_owned(),
                    geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                    work_area: Some(WireRect::new(0, 0, 1920, 1080)),
                    scale: Some(WireScale(1.0)),
                    primary: *id == 1,
                })
                .collect(),
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(10),
            ..page(epoch, 0, 1, vec![on_first.clone()])
        })
    });
    let snapshot = driver.snapshot().expect("snapshot succeeds");
    answer_thread.join().expect("script thread ends");
    Some(snapshot)
}

/// The script numbers outputs by position, so a monitor leaving renumbers the others: the
/// `OutputId` follows the connector, and a window follows the connector its wire id names.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_output_ids_follow_the_connector_not_the_script_index() {
    let (Some(before), Some(after)) = (
        snapshot_with_outputs([(1, "DP-1"), (2, "HDMI-1")]),
        snapshot_with_outputs([(1, "HDMI-1"), (2, "DP-1")]),
    ) else {
        return;
    };
    assert_eq!(before.windows[0].output, Some(connector("DP-1")));
    assert_eq!(after.windows[0].output, Some(connector("HDMI-1")));
}
