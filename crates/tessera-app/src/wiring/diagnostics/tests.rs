// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{ObservationFailure, ObservationStage};
use tessera_i18n::Localizer;

use super::Diagnostics;
use crate::wiring::WorkspaceWarning;
use crate::wiring::session_helpers::settle_tracing;

fn failure(stage: ObservationStage, detail: &str) -> ObservationFailure {
    ObservationFailure {
        stage,
        detail: detail.to_owned(),
    }
}

#[test]
fn a_failure_is_recorded_once() {
    settle_tracing();
    let mut diagnostics = Diagnostics::default();
    let localizer = Localizer::with_locale("en");
    diagnostics.record_observation_failure(
        ObservationStage::WorkArea,
        "output 1".into(),
        &localizer,
    );
    diagnostics.record_observation_failure(
        ObservationStage::WorkArea,
        "output 1".into(),
        &localizer,
    );
    diagnostics.record_observation_failure(
        ObservationStage::WorkArea,
        "output 2".into(),
        &localizer,
    );

    assert_eq!(
        diagnostics.observation_failures(),
        [
            failure(ObservationStage::WorkArea, "output 1"),
            failure(ObservationStage::WorkArea, "output 2"),
        ]
    );
}

#[test]
fn a_tick_replaces_the_failures_and_tells_whether_its_inventory_failed() {
    settle_tracing();
    let mut diagnostics = Diagnostics::default();
    diagnostics.record_observation_failure(
        ObservationStage::WorkArea,
        "stale".into(),
        &Localizer::with_locale("en"),
    );
    diagnostics.replace_observation_failures(
        vec![
            failure(ObservationStage::WindowMetadata, "window 3"),
            failure(ObservationStage::Snapshot, "lost"),
        ],
        &Localizer::with_locale("en"),
    );

    assert_eq!(diagnostics.observation_failures().len(), 2);
    assert_eq!(
        diagnostics.inventory_failure(),
        Some(&failure(ObservationStage::Snapshot, "lost"))
    );

    diagnostics.replace_observation_failures(Vec::new(), &Localizer::with_locale("en"));
    assert_eq!(diagnostics.inventory_failure(), None);
}

#[test]
fn layout_warnings_name_the_missing_workspace_until_cleared() {
    let mut diagnostics = Diagnostics::default();
    diagnostics.warn_workspace_out_of_range(5);
    diagnostics.warn_workspace_out_of_range(7);

    assert_eq!(
        diagnostics.workspace_layout_warnings(),
        [
            WorkspaceWarning::LayoutIndexOutOfRange { index: 5 },
            WorkspaceWarning::LayoutIndexOutOfRange { index: 7 },
        ]
    );

    diagnostics.clear_workspace_layout_warnings();
    assert!(diagnostics.workspace_layout_warnings().is_empty());
}

#[test]
fn vanished_windows_drop_their_pending_geometry_operations() {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;

    let mut diagnostics = Diagnostics::default();
    let win1 = WindowId::new(1);
    let win2 = WindowId::new(2);
    let r = Rect::new(0, 0, 100, 100).unwrap();
    diagnostics.record_geometry_dispatched(win1, r);
    diagnostics.record_geometry_dispatched(win2, r);
    assert_eq!(diagnostics.pending_geometry_operations_count(), 2);

    diagnostics.retain_geometry_pending(|window| window != win1);
    assert_eq!(diagnostics.pending_geometry_operations_count(), 1);

    diagnostics.retain_geometry_pending(|window| window != win2);
    assert_eq!(diagnostics.pending_geometry_operations_count(), 0);
}

#[test]
fn a_new_frame_supersedes_the_pending_one_of_its_window() {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;

    let mut diagnostics = Diagnostics::default();
    let win1 = WindowId::new(1);
    let win2 = WindowId::new(2);
    for width in [100, 200, 300] {
        diagnostics.record_geometry_dispatched(win1, Rect::new(0, 0, width, 100).unwrap());
    }
    assert_eq!(diagnostics.pending_geometry_operations_count(), 1);

    diagnostics.record_geometry_dispatched(win2, Rect::new(0, 0, 100, 100).unwrap());
    assert_eq!(diagnostics.pending_geometry_operations_count(), 2);
}

#[test]
fn the_warned_failures_never_outgrow_their_bound() {
    settle_tracing();
    let mut diagnostics = Diagnostics::default();
    for window in 0..300 {
        diagnostics.record_observation_failure(
            ObservationStage::WindowMetadata,
            format!("window {window}"),
            &Localizer::with_locale("en"),
        );
    }
    assert!(diagnostics.warned_failures.len() <= super::MAX_WARNED_FAILURES);
}

#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The warning speaks the language of the localizer handed in, whatever
/// the environment says.
#[test]
fn the_warning_uses_the_localizer_it_is_given() {
    settle_tracing();
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let pt_br = Localizer::with_locale("pt-BR");
    let en = Localizer::with_locale("en");
    let message = pt_br.text(super::LOG_DIAGNOSTICS_OBSERVATION_FAILED);
    assert_ne!(message, en.text(super::LOG_DIAGNOSTICS_OBSERVATION_FAILED));

    tracing::subscriber::with_default(subscriber, || {
        Diagnostics::default().record_observation_failure(
            ObservationStage::WorkArea,
            "output 1".into(),
            &pt_br,
        );
    });

    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(logged.contains(&message), "{logged}");
}

/// A window the backend gave up reading is reported on every tick but warned about in the
/// log once; a second window warns for itself.
#[test]
fn a_window_that_stays_unreadable_is_warned_about_once() {
    settle_tracing();
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let localizer = Localizer::with_locale("en");
    let message = localizer.text(super::LOG_DIAGNOSTICS_OBSERVATION_FAILED);
    let mut diagnostics = Diagnostics::default();

    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..3 {
            diagnostics.replace_observation_failures(
                vec![failure(ObservationStage::WindowRead, "window 7")],
                &localizer,
            );
        }
        assert_eq!(diagnostics.observation_failures().len(), 1);
        diagnostics.replace_observation_failures(
            vec![
                failure(ObservationStage::WindowRead, "window 7"),
                failure(ObservationStage::WindowRead, "window 8"),
            ],
            &localizer,
        );
    });

    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert_eq!(logged.matches(&message).count(), 2, "{logged}");
    assert!(logged.contains("window 7") && logged.contains("window 8"));
}

/// `process_name` is filled from the executable on every backend, so such a rule is
/// reachable wherever the session reports an owning process.
#[test]
fn a_process_name_selector_is_never_reported() {
    use crate::wiring::session_helpers::MACOS_SLUG;
    use tessera_core::model::RuleSelector;
    use tessera_core::rules::WindowRule;

    let process_name = vec![WindowRule::with_selector(RuleSelector::new(
        tessera_core::model::IdentityField::ProcessName,
        "notepad.exe",
    ))];

    let mut diagnostics = Diagnostics::default();
    assert!(
        diagnostics
            .warn_unsupported_selectors(
                &[process_name],
                MACOS_SLUG,
                tessera_core::IdentityField::BundleId
            )
            .is_empty()
    );
}
/// rules are built by hand, and the control shows the silence is the
/// `any` field's, not the function's.
#[test]
fn an_any_selector_is_never_reported() {
    use crate::wiring::session_helpers::MACOS_SLUG;
    use tessera_core::model::RuleSelector;
    use tessera_core::rules::WindowRule;

    let any = vec![WindowRule::with_selector(RuleSelector::new(
        tessera_core::model::IdentityField::Any,
        "Terminal",
    ))];
    let wm_class = vec![WindowRule::with_selector(RuleSelector::new(
        tessera_core::model::IdentityField::WmClass,
        "Terminal",
    ))];

    let mut diagnostics = Diagnostics::default();
    assert!(
        diagnostics
            .warn_unsupported_selectors(&[any], MACOS_SLUG, tessera_core::IdentityField::BundleId,)
            .is_empty()
    );
    let reported = diagnostics.warn_unsupported_selectors(
        &[wm_class],
        MACOS_SLUG,
        tessera_core::IdentityField::BundleId,
    );
    assert_eq!(reported.len(), 1, "{reported:?}");
}
