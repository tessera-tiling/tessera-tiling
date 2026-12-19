// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::WorkspaceId;
use tessera_core::conciliation::{Divergence, DivergenceKind};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_settings::Settings;
use tessera_ui::preferences::{DiagnosticRow, DiagnosticSummary, DivergenceRow};
use tessera_ui::{ArrangementChoice, PreferencesModel, ScopeChoice};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("valid rect")
}

/// One row per divergence kind; two of the windows publish no class.
fn rows() -> Vec<DivergenceRow> {
    let row = |window: u64, kind: DivergenceKind, app: Option<&str>| DivergenceRow {
        divergence: Divergence {
            window: WindowId::new(window),
            kind,
            attempts: 2,
            exhausted: true,
        },
        app: app.map(str::to_owned),
    };
    vec![
        row(
            4,
            DivergenceKind::FrameMismatch {
                requested: rect(0, 0, 500, 800),
                observed: rect(20, 20, 600, 600),
            },
            Some("firefox"),
        ),
        row(7, DivergenceKind::StillMapped, None),
        row(
            9,
            DivergenceKind::WrongWorkspace {
                expected: WorkspaceId::new(2),
                observed: WorkspaceId::new(0),
            },
            Some("xterm"),
        ),
        row(11, DivergenceKind::Missing, None),
    ]
}

fn summary() -> DiagnosticSummary {
    DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into()],
        window_count: 4,
        managed_window_count: 4,
        tiling_enabled: true,
        divergences: rows(),
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT,
            args: vec![("detail", "inventory lost".into())],
        }],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_debug_tab_names_the_window_of_each_divergence() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = crate::support::application("app.tesseratiling.test.debug_divergences");

        for (style, look) in crate::support::looks() {
            let mut model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            model.active_tab = tessera_ui::SectionId::About;
            model.debug.diagnostic_summary = Some(summary());
            let window = tessera_ui_gtk_toolkit::present_preferences(
                &app,
                look.as_ref(),
                &model,
                Rc::new(|_| {}),
            );
            let mut labels = Vec::new();
            crate::support::texts_under(window.upcast_ref(), &mut labels);

            for (id, app) in [
                ("0x00000004", Some("firefox")),
                ("0x00000007", None),
                ("0x00000009", Some("xterm")),
                ("0x0000000b", None),
            ] {
                let row = labels.iter().find(|text| text.contains(id));
                let row = row
                    .unwrap_or_else(|| panic!("{style}: no row names window {id} in {labels:?}"));
                if let Some(app) = app {
                    assert!(row.contains(app), "{style}: {row}");
                }
                assert!(!row.contains("debug-"), "{style}: unresolved id in {row}");
            }
            assert!(
                labels.iter().any(|text| text.contains("inventory lost")),
                "{style}: the observation failure is not listed in {labels:?}"
            );
            assert!(
                !labels
                    .iter()
                    .any(|text| text.contains("ui-debug-observation-stage")),
                "{style}: unresolved observation id in {labels:?}"
            );
            window.destroy();
        }
    })
}
