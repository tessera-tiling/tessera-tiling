// SPDX-License-Identifier: GPL-3.0-or-later
//! The glyph of an application's kind: a rule row and a window row of the areas page draw the
//! Breeze icon the one QML table maps from the kind the core names, not one icon for all.

use crate::support::fixtures::{OpenWindow, Probe, art_keys};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferencesModel, WindowPlacement, WorkspaceLayoutRow,
};

use super::common::Session;

const AREAS_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/AreasPanel.qml";

fn placed(app: &str, window: u64) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: None,
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
        }),
        workspace: Some(0),
    }
}

crate::support::qt_tests! {
    fn a_rule_row_draws_the_glyph_of_its_applications_kind() {
        let page = Session::with(&["org.mozilla.firefox"])
            .assigned(&[("org.gnome.Terminal", 1)])
            .open();
        for (object, kind) in [
            ("rules-exceptions-icon-0", "application(browser)"),
            ("rules-areas-icon-0", "application(terminal)"),
        ] {
            let key = page.painted_symbol(object);
            assert!(art_keys(&page.data(), "symbol", kind).contains(&key), "{object} draws {kind}");
        }
    }

    fn a_window_row_draws_the_glyph_of_its_applications_kind() {
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        model.workspace_layout_rows = vec![WorkspaceLayoutRow {
            workspace: 0,
            name: "Workspace 1".to_owned(),
            layout: tessera_core::layout::LayoutId::Tall,
        }];
        let window = OpenWindow::builder()
            .locale("en")
            .model(model)
            .windows(OpenWindows::Listed(vec![
                placed("Firefox", 1),
                placed("Calc", 2),
                placed("Ghost", 3),
            ]))
            .open_at(AREAS_URL);
        for (id, kind) in [
            (1, "application(browser)"),
            (2, "application(calculator)"),
            (3, "application(window)"),
        ] {
            let key = window.painted_symbol(&format!("areas-window-icon-{id}"));
            let data = serde_json::from_str(&window.text("areas-controller", "data"))
                .expect("the page data");
            assert!(art_keys(&data, "symbol", kind).contains(&key), "window {id} draws {kind}");
        }
    }
}
