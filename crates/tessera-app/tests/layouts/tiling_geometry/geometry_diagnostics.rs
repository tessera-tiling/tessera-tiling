// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed, localized geometry diagnostics and the give-up announcement.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::collections::BTreeSet;

use tessera_app::wiring::{observation_stage_message_id, preferences_model};
use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, ObservationStage, WindowId};
use tessera_core::WorkspaceId as CoreWorkspaceId;
use tessera_core::commands::Command;
use tessera_core::conciliation::{Divergence, DivergenceKind, SettleStatus};
use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::{
    DebugRuntimeFacts, DiagnosticRow, DivergenceRow, diagnostic_text, divergence_message,
    divergence_text,
};
use tessera_ui::{HudMessage, debug_summary, hud_text};

#[test]
fn every_observation_stage_renders_in_every_locale_and_only_detail_stages_carry_detail() {
    let mut ids = BTreeSet::new();
    for &stage in ObservationStage::ALL {
        let id = observation_stage_message_id(stage);
        assert!(
            id.as_str().starts_with("ui-debug-observation-stage-"),
            "{id}"
        );
        assert!(ids.insert(id), "{id} names two stages");
        for locale in shipped_locales() {
            let text = diagnostic_text(
                &DiagnosticRow {
                    message_id: id,
                    args: vec![("detail", "mock connection lost".into())],
                },
                &Localizer::with_locale(locale),
            );
            if stage == ObservationStage::WindowList {
                // The backend sends no detail for this stage; the catalog text is self-contained.
                assert!(!text.trim().is_empty(), "{locale}: empty");
                assert!(
                    !text.contains('{') && !text.contains("$detail"),
                    "{locale}: {text}"
                );
            } else {
                assert!(text.contains("mock connection lost"), "{locale}: {text}");
            }
            assert!(!text.contains("debug-"), "{locale}: {text}");
        }
    }
}
/// Divergence sample for each kind.
fn sample_divergences() -> [DivergenceKind; 4] {
    [
        DivergenceKind::FrameMismatch {
            requested: rect(0, 0, 500, 800),
            observed: rect(20, 20, 600, 600),
        },
        DivergenceKind::StillMapped,
        DivergenceKind::WrongWorkspace {
            expected: CoreWorkspaceId::new(0),
            observed: CoreWorkspaceId::new(1),
        },
        DivergenceKind::Missing,
    ]
}

/// Stops compiling when a divergence kind is added without being handled.
fn listed_divergence(kind: DivergenceKind) -> bool {
    match kind {
        DivergenceKind::FrameMismatch { .. }
        | DivergenceKind::StillMapped
        | DivergenceKind::WrongWorkspace { .. }
        | DivergenceKind::Missing => true,
    }
}

#[test]
fn every_divergence_kind_renders_its_row_in_every_locale() {
    let mut ids = BTreeSet::new();
    for kind in sample_divergences() {
        assert!(listed_divergence(kind));
        let id = divergence_message(&kind).as_str();
        assert!(id.starts_with("ui-debug-divergence-"), "{id}");
        assert!(ids.insert(id), "{id} names two kinds");
        let row = DivergenceRow {
            divergence: Divergence {
                window: WindowId::new(4),
                kind,
                attempts: 2,
                exhausted: true,
            },
            app: Some("Firefox".into()),
        };
        for locale in shipped_locales() {
            let text = divergence_text(&row, &Localizer::with_locale(locale));
            assert!(text.contains("Firefox"), "{locale}: {text}");
            assert!(text.contains("0x00000004"), "{locale}: {text}");
            assert!(!text.contains("debug-"), "{locale}: {text}");
            assert!(!text.contains("Rect {"), "{locale}: {text}");
            assert!(!text.contains('{'), "{locale}: {text}");

            let mut unnamed = row.clone();
            unnamed.app = None;
            let unnamed_text = divergence_text(&unnamed, &Localizer::with_locale(locale));
            assert!(
                !unnamed_text.contains("Firefox"),
                "{locale}: {unnamed_text}"
            );
            assert!(
                unnamed_text.contains("0x00000004"),
                "{locale}: {unnamed_text}"
            );
            assert!(!unnamed_text.contains("debug-"), "{locale}: {unnamed_text}");
            assert!(!unnamed_text.contains("Rect {"), "{locale}: {unnamed_text}");
            assert!(!unnamed_text.contains('{'), "{locale}: {unnamed_text}");
        }
    }
}

/// Window 4, class `Firefox`, appears on output A at `frame`, off every layout
/// frame. The fake leaves its requests pending and never moves it. Window
/// 2 already sits at the stack tile it shares with window 4, so window 4's is
/// the only order given up.
fn firefox_appears(fx: &mut Fixture, frame: Rect) {
    if fx.shared.clock.lock().unwrap().is_none() {
        fx.manual_clock();
    }
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(4), std::time::Duration::from_millis(100));
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "Mozilla Firefox".into(),
            instance: "Navigator".into(),
            class: "Firefox".into(),
            app_names: Vec::new(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: vec![],
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        },
    );
    let mut inventory = snapshot();
    inventory.windows[1].frame = rect(500, 0, 500, 400);
    inventory.windows[1].client = rect(500, 0, 500, 400);
    inventory.windows.push(window(4, SCREEN_A, frame));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
}

/// How many of the HUD messages waiting now announce that Firefox was not
/// placed.
fn not_placed(fx: &mut Fixture) -> usize {
    not_placed_as(fx, "Firefox")
}

/// How many of the HUD messages waiting now announce that `app` was not
/// placed.
fn not_placed_as(fx: &mut Fixture, app: &str) -> usize {
    let text = hud_text(HudMessage::WindowNotPlaced { app }, fx.session.localizer());
    fx.take_feedback()
        .iter()
        .filter(|message| **message == text)
        .count()
}

/// Ticks until window 4's current order is given up, checking that every
/// tick before that, while the order is still being corrected, announces
/// nothing.
fn exhaust_window_four(fx: &mut Fixture) {
    for tick in 0..5 {
        fx.tick();
        let exhausted = fx
            .session
            .divergences()
            .iter()
            .any(|divergence| divergence.window == WindowId::new(4) && divergence.exhausted);
        if exhausted {
            assert!(tick > 0, "the order was given up without a retry");
            return;
        }
        assert_eq!(not_placed(fx), 0, "tick {tick} is not a give-up");
        fx.shared
            .clock
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .advance(std::time::Duration::from_secs(1));
    }
    panic!("window 4's order was never given up");
}

/// The class of a window is set by any X client. It reaches the HUD cut and
/// without control, line-separator or bidi characters.
#[test]
fn a_hostile_class_reaches_the_give_up_hud_cleaned_and_cut() {
    let mut fx = fixture(CONFIG);
    firefox_appears(&mut fx, rect(20, 20, 600, 600));
    let hostile = format!("Bank\u{202e}\u{2028}\u{1b}[2J{}", "A".repeat(64 * 1024));
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .get_mut(&WindowId::new(4))
        .unwrap()
        .class = hostile;

    exhaust_window_four(&mut fx);
    let expected = format!("Bank[2J{}…", "A".repeat(64 - "Bank[2J".len()));
    assert_eq!(not_placed_as(&mut fx, &expected), 1);
}

#[test]
fn an_exhausted_order_is_announced_once_on_the_hud() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let stuck = rect(20, 20, 600, 600);
    firefox_appears(&mut fx, stuck);

    exhaust_window_four(&mut fx);
    assert_eq!(not_placed(&mut fx), 1, "the give-up is announced");
    assert!(
        preferences_model(&fx.session)
            .debug
            .diagnostic_summary
            .unwrap()
            .divergences
            .iter()
            .any(|d| d.divergence.window == WindowId::new(4) && d.divergence.exhausted)
    );
    // The conciliator reports the exhausted divergence on every tick; the
    // HUD does not repeat it. The order rests a 2 s cooldown before it is
    // requested again.
    for tick in 0..10 {
        clock.advance(std::time::Duration::from_millis(100));
        fx.tick();
        assert_eq!(not_placed(&mut fx), 0, "tick {tick}");
        assert!(
            preferences_model(&fx.session)
                .debug
                .diagnostic_summary
                .unwrap()
                .divergences
                .iter()
                .any(|d| d.divergence.window == WindowId::new(4) && d.divergence.exhausted),
            "diagnostic report continues reporting exhausted divergence on tick {tick}"
        );
    }

    // A wider main pane moves the stack: another frame order for the
    // window, whose give-up is announced again, once.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.6),
    ))
    .map(drop)
    .unwrap();
    assert_eq!(not_placed(&mut fx), 0);
    exhaust_window_four(&mut fx);
    assert_eq!(
        not_placed(&mut fx),
        1,
        "the new order's give-up is announced"
    );
    fx.tick();
    assert_eq!(not_placed(&mut fx), 0);

    // Tiling off drops the frame order; tiling on issues the same frame
    // again, with a fresh budget: its give-up is announced again, once.
    fx.handle(tessera_app::wiring::Input::Command(Command::DisableTiling))
        .map(drop)
        .unwrap();
    fx.tick();
    assert_eq!(not_placed(&mut fx), 0, "tiling off announces nothing");
    fx.handle(tessera_app::wiring::Input::Command(Command::EnableTiling))
        .map(drop)
        .unwrap();
    assert_eq!(not_placed(&mut fx), 0);
    exhaust_window_four(&mut fx);
    assert_eq!(
        not_placed(&mut fx),
        1,
        "the reissued order's give-up is announced"
    );
    fx.tick();
    assert_eq!(not_placed(&mut fx), 0);

    // The same frame order, held steady for longer than the settle timeout
    // and then disturbed again, gets a fresh budget. Used up a second time,
    // it is announced again, once, though it was never dropped or reissued.
    let tile = fx
        .session
        .divergences()
        .iter()
        .find_map(|divergence| match divergence.kind {
            DivergenceKind::FrameMismatch { requested, .. }
                if divergence.window == WindowId::new(4) =>
            {
                Some(requested)
            }
            _ => None,
        })
        .expect("window 4's frame order is given up");
    // The window manager answers that it cannot give the window that frame,
    // so the window sitting at `stuck` is explained and the order is steady.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(4),
            tile,
            stuck,
            GeometryStatus::Rejected,
        )));
    fx.tick();
    assert_eq!(
        not_placed(&mut fx),
        0,
        "an explained order is not a give-up"
    );
    clock.advance(std::time::Duration::from_secs(1));
    fx.tick();
    assert!(
        fx.session
            .divergences()
            .iter()
            .all(|divergence| divergence.window != WindowId::new(4)),
        "{:?}",
        fx.session.divergences()
    );
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .unwrap();
    assert!(
        summary
            .divergences
            .iter()
            .all(|row| row.divergence.window != WindowId::new(4)),
        "{:?}",
        summary.divergences
    );
    assert!(
        summary
            .geometry_outcomes
            .iter()
            .any(|outcome| outcome.window == WindowId::new(4)
                && outcome.status == SettleStatus::Rejected),
        "{:?}",
        summary.geometry_outcomes
    );
    // The client moves the window again: a new divergence, with a new budget.
    let mut displaced = snapshot();
    displaced
        .windows
        .push(window(4, SCREEN_A, rect(30, 30, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(displaced);
    exhaust_window_four(&mut fx);
    assert_eq!(
        not_placed(&mut fx),
        1,
        "the refilled order's second give-up is announced"
    );
    for tick in 0..3 {
        clock.advance(std::time::Duration::from_secs(1));
        fx.tick();
        assert_eq!(
            not_placed(&mut fx),
            0,
            "tick {tick} after the second give-up"
        );
    }

    // A window the observation lost while it still has an order is a
    // `Missing` divergence: it names no order, so it is never announced.
    let mut lost = snapshot();
    lost.windows.retain(|info| info.window != WindowId::new(4));
    *fx.shared.inventory.lock().unwrap() = Some(lost);
    fx.handle(Input::Shutdown).unwrap();
    assert!(
        fx.session.divergences().iter().any(|divergence| {
            divergence.window == WindowId::new(4) && divergence.kind == DivergenceKind::Missing
        }),
        "{:?}",
        fx.session.divergences()
    );
    assert_eq!(not_placed(&mut fx), 0, "a missing window is not announced");

    // A window that goes away takes its announcement along: the same id
    // coming back is a new window.
    *fx.shared.inventory.lock().unwrap() = Some(snapshot());
    fx.tick();
    assert!(fx.session.state().window(WindowId::new(4)).is_none());
    firefox_appears(&mut fx, stuck);
    exhaust_window_four(&mut fx);
    assert_eq!(not_placed(&mut fx), 1, "the returning window is announced");
}

/// The frame requests the fake window manager logged for `window`, in the
/// X geometry notation (`WxH+X+Y`).
fn requested_x_geometries(log: &[String], window: u64) -> Vec<String> {
    requested_frames(log)
        .into_iter()
        .filter(|&(id, ..)| id == window)
        .map(|(_, x, y, width, height)| format!("{width}x{height}+{x}+{y}"))
        .collect()
}

#[test]
fn a_clamped_frame_is_announced_in_x_geometry_notation() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Language("pt-BR".into())).unwrap();
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WindowId::new(2), GeometryStatus::Clamped);
    fx.take_feedback();
    fx.shared.take();

    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.6),
    ))
    .map(drop)
    .unwrap();

    // A provisional clamp has one notice and does not change the arrangement.
    let log = fx.shared.take();
    let requested = requested_x_geometries(&log, 2);
    assert_eq!(requested.len(), 1, "{requested:?}");
    let frame = requested_frames(&log)
        .into_iter()
        .find_map(|(window, x, y, width, height)| (window == 2).then(|| rect(x, y, width, height)))
        .expect("a request for window 2");
    let effective = answered_frame(GeometryStatus::Clamped, frame, None);
    let effective = format!(
        "{}x{}+{}+{}",
        effective.width(),
        effective.height(),
        effective.x(),
        effective.y()
    );
    let expected = hud_text(
        HudMessage::GeometryAdjusted {
            requested: &requested[0],
            effective: &effective,
        },
        fx.session.localizer(),
    );
    let feedback = fx.take_feedback();
    assert!(feedback.contains(&expected), "{expected:?} in {feedback:?}");
    for message in &feedback {
        assert!(!message.contains("Rect {"), "{message}");
    }
}

/// With an independent layout per output, a refused frame names the layout of
/// the window's output, not the shared one the other outputs keep.
#[test]
fn a_rejected_frame_names_the_layout_of_its_independent_output() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\n");
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WindowId::new(2), GeometryStatus::Rejected);
    fx.take_feedback();

    // Window 1 is active, so its output (A) takes `wide` and re-tiles window 2.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();

    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    let rejected = |layout| {
        hud_text(
            HudMessage::GeometryRejected { layout },
            fx.session.localizer(),
        )
    };
    let (wide, tall) = (rejected(LayoutId::Wide), rejected(LayoutId::Tall));
    let feedback = fx.take_feedback();
    assert!(feedback.contains(&wide), "{wide:?} in {feedback:?}");
    assert!(!feedback.contains(&tall), "{tall:?} in {feedback:?}");
}
#[test]
fn unconverged_geometries_are_reported_in_preferences_diagnostics_and_debug_report() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let stuck = rect(20, 20, 600, 600);
    firefox_appears(&mut fx, stuck);

    exhaust_window_four(&mut fx);

    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("diagnostic summary is present");
    let divergence_row = summary
        .divergences
        .iter()
        .find(|row| row.divergence.window == WindowId::new(4))
        .expect("window 4 divergence is reported");
    assert_eq!(divergence_row.app.as_deref(), Some("Firefox"));
    assert!(divergence_row.divergence.exhausted);
    assert_eq!(divergence_row.divergence.attempts, 2);
    assert!(matches!(
        divergence_row.divergence.kind,
        DivergenceKind::FrameMismatch { .. }
    ));

    for locale in shipped_locales() {
        let text = divergence_text(divergence_row, &Localizer::with_locale(locale));
        assert!(text.contains("Firefox"), "{locale}: {text}");
        assert!(text.contains("0x00000004"), "{locale}: {text}");
        assert!(!text.contains("Rect {"), "{locale}: {text}");
        assert!(!text.contains('{'), "{locale}: {text}");
    }

    let report = debug_summary(
        &preferences_model(&fx.session),
        fx.session.localizer(),
        &DebugRuntimeFacts::default(),
    );
    assert!(
        report.contains("frame-mismatch:window=0x00000004:app=Firefox:"),
        "{report}"
    );
    assert!(report.contains(":attempts=2:exhausted=true"), "{report}");

    // When the window frame order converges and is accepted, divergence is retired.
    let tile = match divergence_row.divergence.kind {
        DivergenceKind::FrameMismatch { requested, .. } => requested,
        _ => unreachable!(),
    };
    if let Some(inventory) = fx.shared.inventory.lock().unwrap().as_mut()
        && let Some(w) = inventory
            .windows
            .iter_mut()
            .find(|w| w.window == WindowId::new(4))
    {
        w.frame = tile;
        w.client = tile;
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(4),
            tile,
            tile,
            GeometryStatus::Applied,
        )));
    fx.tick();
    clock.advance(std::time::Duration::from_secs(1));
    fx.tick();

    let after_summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("diagnostic summary is present");
    assert!(
        after_summary
            .divergences
            .iter()
            .all(|row| row.divergence.window != WindowId::new(4)),
        "{:?}",
        after_summary.divergences
    );
}
