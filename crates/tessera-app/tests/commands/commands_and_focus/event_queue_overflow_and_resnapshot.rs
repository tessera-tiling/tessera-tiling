// SPDX-License-Identifier: GPL-3.0-or-later
//! Event queue overflow invalidation, resnapshot recovery, and localized diagnostics.
//!
//! Contract:
//! 1. When the backend event stream reports `EventsLost` / queue overflow (via
//!    `EventQueue::push` coalescing or `SessionInvalidated { reason: SessionInvalidation::EventLoss }`),
//!    the session invalidates stale cached state, refuses to dispatch stale frames or focus,
//!    ignores stale geometry reconciliation clamps from the invalid epoch, and performs a full
//!    inventory resnapshot before applying layout upon `SnapshotReady`.
//! 2. Resnapshot with changed inventory converges to the fresh snapshot state, retiling
//!    new or moved windows while leaving closed/stale windows unplaced.
//! 3. Overflow HUD warning announcements and observation failures surfaced during tick/recovery
//!    are rendered in non-empty, distinct, localized prose in both `en` and `pt-BR` that never
//!    reverts to raw catalog keys or untranslated placeholders.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use std::sync::Arc;

use tessera_app::wiring::{App, preferences_model};
use tessera_backend::{
    BackendEvent, GeometryOutcome, GeometryStatus, ObservationStage, SessionInvalidation, WindowId,
    WindowMetadata,
};
use tessera_core::SessionEpoch;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{OVERFLOW_POLICY_OPTIONS, overflow_policy_option_id};
use tessera_ui::{HudMessage, hud_text};

const RECOVERY_CONFIG: &str = "layouts:\n  - tall\n  - wide\n";
const OVERFLOW_HUD_CONFIG: &str =
    "layouts:\n  - tall\n  - wide\noverflow-policy: shrink-neighbors\noverflow-hud-warning: true\n";
fn summary(session: &App) -> tessera_ui::preferences::DiagnosticSummary {
    preferences_model(session)
        .debug
        .diagnostic_summary
        .expect("diagnostic summary is reported")
}

#[test]
fn event_loss_invalidation_suspends_stale_mutations_until_resnapshot() {
    let mut fx = fixture_off_plan("focus_follows_mouse: true\nlayouts:\n  - tall\n  - wide\n");
    let initial_divergences = fx.session.divergences();

    {
        let mut events = fx.shared.events.lock().unwrap();
        events.push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::EventLoss,
        });
        // Stale geometry clamp from the previous epoch arriving in the invalidation batch
        events.push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(1),
            rect(0, 0, 500, 800),
            rect(0, 0, 480, 800),
            GeometryStatus::Clamped,
        )));
        // Hover event for window 2
        events.push(BackendEvent::PointerEntered(WindowId::new(2)));
    }

    fx.session.handle(Input::Tick).result.unwrap();
    let tick_log = fx.shared.take();

    // Invalidation prevents dispatching geometry or focus.
    assert!(
        !tick_log.iter().any(|entry| entry.starts_with("geometry:")),
        "geometry was dispatched while invalidated: {tick_log:?}"
    );
    assert!(
        !tick_log.iter().any(|entry| entry.starts_with("focus:")),
        "focus was dispatched while invalidated: {tick_log:?}"
    );

    // Stale geometry clamp must NOT trigger overflow handling retiles while invalidated.
    assert_eq!(
        fx.session.overflow_retiles(),
        0,
        "stale geometry clamp during invalidation must not trigger overflow retiles"
    );

    // Divergences must not advance/diverge on an invalidated tick.
    assert_eq!(
        fx.session.divergences(),
        initial_divergences,
        "divergences changed during invalidation"
    );

    // A subsequent tick without SnapshotReady remains suspended.
    fx.session.handle(Input::Tick).result.unwrap();
    let second_tick_log = fx.shared.take();
    assert!(
        !second_tick_log
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "geometry was dispatched on subsequent invalid tick: {second_tick_log:?}"
    );

    // Releasing invalidation with SnapshotReady restores normal dispatch.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SnapshotReady {
            epoch: SessionEpoch::initial(),
            sequence: 1,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    let resumed_log = fx.shared.take();
    assert!(
        resumed_log
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "session did not resume tiling after SnapshotReady: {resumed_log:?}"
    );
}

#[test]
fn resnapshot_after_event_loss_performs_full_inventory_read_before_applying_layout_and_converges() {
    let (mut fx, calls) = counting_fixture(RECOVERY_CONFIG);
    fx.shared.take();
    // Clear initial calls from fixture setup.
    *calls.lock().unwrap() = DriverCalls::default();

    // 1. Invalidate via event loss overflow.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::EventLoss,
        });

    fx.session.handle(Input::Tick).result.unwrap();
    let invalidated_log = fx.shared.take();
    assert!(
        !invalidated_log
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "must not tile while invalidated: {invalidated_log:?}"
    );

    // 2. While invalidated, backend inventory undergoes major changes:
    // Window 2 vanished; Window 4 appeared on SCREEN_A off-plan; Window 1 moved.
    let mut updated_inventory = snapshot();
    updated_inventory.windows = vec![
        window(1, SCREEN_A, off_plan_frame()),
        window(4, SCREEN_A, off_plan_frame()),
        window(3, SCREEN_B, off_plan_frame()),
    ];
    *fx.shared.inventory.lock().unwrap() = Some(updated_inventory);

    let reads_before_snapshot_ready = calls.lock().unwrap().inventory_reads();

    // 3. Emit SnapshotReady. The session must perform a fresh inventory read and converge.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SnapshotReady {
            epoch: SessionEpoch::initial(),
            sequence: 1,
        });

    fx.session.handle(Input::Tick).result.unwrap();
    let recovery_log = fx.shared.take();
    let reads_after_snapshot_ready = calls.lock().unwrap().inventory_reads();

    assert!(
        reads_after_snapshot_ready > reads_before_snapshot_ready,
        "resnapshot must perform an inventory read upon SnapshotReady (before: {reads_before_snapshot_ready}, after: {reads_after_snapshot_ready})"
    );

    // Converged state must reflect updated inventory.
    assert!(
        fx.session.state().window(WindowId::new(1)).is_some(),
        "window 1 must be present in converged state"
    );
    assert!(
        fx.session.state().window(WindowId::new(4)).is_some(),
        "window 4 must be present in converged state"
    );
    assert!(
        fx.session.state().window(WindowId::new(2)).is_none(),
        "stale window 2 must be purged in converged state"
    );

    // Tiling geometry must target windows 1 and 4, never window 2.
    assert!(
        recovery_log
            .iter()
            .any(|entry| entry.starts_with("geometry:1:")),
        "window 1 was not retiled: {recovery_log:?}"
    );
    assert!(
        recovery_log
            .iter()
            .any(|entry| entry.starts_with("geometry:4:")),
        "new window 4 was not tiled: {recovery_log:?}"
    );
    assert!(
        !recovery_log
            .iter()
            .any(|entry| entry.starts_with("geometry:2:")),
        "vanished window 2 was tiled unexpectedly: {recovery_log:?}"
    );
}

#[test]
fn overflow_policy_and_observation_diagnostics_during_recovery_are_localized_in_en_and_pt_br() {
    // Verify that diagnostic strings and overflow announcements are properly localized
    // in both English (en) and Portuguese (pt-BR), with distinct non-key prose.
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);

        // 2. Observation stage failure diagnostics
        for &stage in ObservationStage::ALL {
            let msg_id = tessera_app::wiring::observation_stage_message_id(stage);
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("detail", "mock failure detail");
            let rendered = localizer.text_with(msg_id, &args);
            assert_ne!(
                rendered,
                msg_id.as_str(),
                "catalog key returned for {msg_id} in {locale}"
            );
            if stage != ObservationStage::WindowList {
                assert!(
                    rendered.contains("mock failure detail"),
                    "detail not interpolated for {msg_id} in {locale}: {rendered}"
                );
            }
        }

        // 3. Overflow HUD announcement and policy labels
        for policy in OVERFLOW_POLICY_OPTIONS {
            let policy_msg_id = overflow_policy_option_id(policy);
            let policy_label = localizer.text(policy_msg_id);
            let hud_rendered = hud_text(
                HudMessage::OverflowApplied {
                    policy,
                    window: "TestWindow",
                },
                &localizer,
            );
            assert!(
                hud_rendered.contains("TestWindow") && hud_rendered.contains(&policy_label),
                "window name or policy label not found in hud-overflow-applied for {locale}: {hud_rendered}"
            );
        }
    }

    let pt = Localizer::with_locale("pt-BR");
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("detail", "queue overflow lost 50 events");
    let stage_message_id =
        tessera_app::wiring::observation_stage_message_id(ObservationStage::EventDrain);
    assert!(
        pt.text_with(stage_message_id, &args)
            .contains("queue overflow lost 50 events")
    );

    let policy = OverflowPolicy::ShrinkNeighbors;
    let hud_pt = hud_text(
        HudMessage::OverflowApplied {
            policy,
            window: "Firefox",
        },
        &pt,
    );
    let policy_label = pt.text(overflow_policy_option_id(policy));
    assert!(hud_pt.contains("Firefox") && hud_pt.contains(&policy_label));
}

fn create_localized_fixture(locale: &'static str) -> Fixture {
    // One static factory per locale: each test builds each locale once.
    static EN: std::sync::OnceLock<Factory> = std::sync::OnceLock::new();
    static PT: std::sync::OnceLock<Factory> = std::sync::OnceLock::new();
    let slot = if locale == "en" { &EN } else { &PT };
    let factory = slot.get_or_init(|| Factory(Arc::new(Shared::default())));
    let shared = Arc::clone(&factory.0);
    load_fixture_in(
        tempfile::tempdir().unwrap(),
        OVERFLOW_HUD_CONFIG,
        None,
        shared,
        factory,
        locale,
    )
}

#[test]
fn live_session_surfaces_distinct_localized_diagnostics_and_hud_announcements_in_en_and_pt_br() {
    let mut fx_en = create_localized_fixture("en");
    let mut fx_pt = create_localized_fixture("pt-BR");

    // Configure window metadata in fake driver: window 1 title
    fx_en.shared.metadata.lock().unwrap().insert(
        WindowId::new(1),
        WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "Editor".to_string(),
            class: "Editor".to_string(),
            app_names: Vec::new(),
            instance: "editor".to_string(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: Vec::new(),
            accepts_input: Some(true),
            minimum_size: None,
            maximum_size: None,
        },
    );
    fx_pt.shared.metadata.lock().unwrap().insert(
        WindowId::new(1),
        WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "Editor".to_string(),
            class: "Editor".to_string(),
            app_names: Vec::new(),
            instance: "editor".to_string(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: Vec::new(),
            accepts_input: Some(true),
            minimum_size: None,
            maximum_size: None,
        },
    );

    // 1. Invalidate session via EventLoss and restore with SnapshotReady.
    for fx in [&mut fx_en, &mut fx_pt] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::SessionInvalidated {
                epoch: SessionEpoch::initial(),
                reason: SessionInvalidation::EventLoss,
            });
        fx.session.handle(Input::Tick).result.unwrap();

        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::SnapshotReady {
                epoch: SessionEpoch::initial(),
                sequence: 1,
            });
        fx.session.handle(Input::Tick).result.unwrap();
    }

    // 2. Trigger geometry clamp which triggers overflow policy and HUD feedback.
    for fx in [&mut fx_en, &mut fx_pt] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
                WindowId::new(1),
                rect(0, 0, 628, 800),
                rect(0, 0, 638, 800),
                GeometryStatus::Clamped,
            )));
        let handled = fx.session.handle(Input::Tick);
        handled.result.unwrap();
        fx.feedback
            .extend(handled.feedback.into_iter().map(|notice| notice.text));
    }

    // Extract feedback
    let feedback_en = fx_en.take_feedback();
    let feedback_pt = fx_pt.take_feedback();

    assert!(
        !feedback_en.is_empty(),
        "English session produced no HUD feedback upon overflow"
    );
    assert!(
        !feedback_pt.is_empty(),
        "Portuguese session produced no HUD feedback upon overflow"
    );

    let hud_text_en = feedback_en.join(" ");
    let hud_text_pt = feedback_pt.join(" ");

    assert!(
        hud_text_en.contains("Window limit reached"),
        "English HUD feedback missing expected phrase: {hud_text_en}"
    );
    assert!(
        hud_text_pt.contains("Limite de janelas atingido"),
        "Portuguese HUD feedback missing expected phrase: {hud_text_pt}"
    );
    assert!(
        hud_text_en.contains("Editor"),
        "English HUD feedback missing window title: {hud_text_en}"
    );
    assert!(
        hud_text_pt.contains("Editor"),
        "Portuguese HUD feedback missing window title: {hud_text_pt}"
    );

    // Literal per-locale text for a non-default policy: a vocabulary that hard-codes
    // the policy, or mislabels it, cannot satisfy both sides of this comparison.
    for (feedback, expected) in [
        (
            &feedback_en,
            "Window limit reached: Shrink the neighbors applied to Editor",
        ),
        (
            &feedback_pt,
            "Limite de janelas atingido: Reduzir as vizinhas aplicado a Editor",
        ),
    ] {
        let cleaned: Vec<String> = feedback.iter().map(|text| text.to_string()).collect();
        assert!(
            cleaned.iter().any(|text| text == expected),
            "no announcement equals {expected:?}: {cleaned:?}"
        );
    }

    // 3. Inject an observation failure (fail_snapshot) during tick and verify debug summary
    *fx_en.shared.faults.fail_snapshot.lock().unwrap() = true;
    *fx_pt.shared.faults.fail_snapshot.lock().unwrap() = true;

    fx_en.session.handle(Input::Tick).result.unwrap();
    fx_pt.session.handle(Input::Tick).result.unwrap();

    let summary_en = summary(&fx_en.session);
    let summary_pt = summary(&fx_pt.session);

    assert_eq!(summary_en.observation_failures.len(), 1);
    assert_eq!(summary_pt.observation_failures.len(), 1);

    let stage_msg_id = summary_en.observation_failures[0].message_id;
    assert_eq!(
        stage_msg_id,
        tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT
    );

    let localizer_en = Localizer::with_locale("en");
    let localizer_pt = Localizer::with_locale("pt-BR");

    let rendered_diag_en = localizer_en.text_with(stage_msg_id, &{
        let mut args = tessera_i18n::FluentArgs::new();
        for (k, v) in &summary_en.observation_failures[0].args {
            args.set(*k, v.clone());
        }
        args
    });
    let rendered_diag_pt = localizer_pt.text_with(stage_msg_id, &{
        let mut args = tessera_i18n::FluentArgs::new();
        for (k, v) in &summary_pt.observation_failures[0].args {
            args.set(*k, v.clone());
        }
        args
    });

    assert!(
        rendered_diag_en.contains("Reading the window list failed"),
        "unexpected English diagnostic: {rendered_diag_en}"
    );
    assert!(
        rendered_diag_pt.contains("Falha ao ler a lista de janelas"),
        "unexpected Portuguese diagnostic: {rendered_diag_pt}"
    );
}
