// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry decisions for the preferences shell.
use cxx_qt_lib::QString;
use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui::toolkit::layout::WindowSpec;

use super::{app, qobject::ShellActions, shell};

impl ShellActions {
    /// Whether the window is in compact form for the given width and threshold.
    pub fn is_compact(&self, width: i32, compact_width: i32) -> bool {
        tessera_ui::toolkit::layout::is_compact_at(
            u32::try_from(width).unwrap_or(0),
            u32::try_from(compact_width).unwrap_or(0),
        )
    }

    /// Whether the core lets the window maximize.
    pub fn window_maximizable(&self) -> bool {
        WindowSpec::PREFERENCES.maximizable()
    }

    /// The name of the application's icon in the icon theme.
    pub fn application_icon(&self) -> QString {
        QString::from(tessera_ui::APPLICATION_ID)
    }

    pub fn show_organization_status(&self, compact: bool) -> bool {
        PreferencesWindowPolicy::show_organization_status(compact, false)
    }

    pub fn panel_dark(&self, host_dark: bool, lightness: f64) -> bool {
        tessera_ui::toolkit::appearance::panel_dark(host_dark, lightness)
    }

    /// The space under the last row of the page shown; the core computes it from its tree.
    pub fn page_foot(&self) -> i32 {
        app()
            .and_then(|app| {
                let controller = app.controller();
                let foot = tessera_ui::toolkit::layout::page_foot(controller.page()?.tree().root());
                i32::try_from(foot).ok()
            })
            .unwrap_or_default()
    }

    /// How many card columns the Areas board lays out at `width`: the core counts them.
    pub fn board_columns(&self, width: i32, cards: i32) -> i32 {
        shell::board_columns_at(width, cards)
    }

    /// How many columns a grid of `cards` cards holds in `width`, tracks of at least `minimum`
    /// apart by `gap`, at most `max_columns`: the library reports the measures it draws and
    /// the core counts the columns.
    pub fn grid_columns(
        &self,
        width: i32,
        gap: i32,
        minimum: i32,
        max_columns: u32,
        cards: i32,
    ) -> i32 {
        shell::grid_columns_at(width, gap, minimum, max_columns, cards)
    }

    /// The cells of the Layouts split as the core declares them, as the JSON `LayoutGalleryPanel.qml`
    /// reads.
    pub fn split_cells(&self, stacked: bool) -> QString {
        QString::from(shell::split_cells_json(stacked).as_str())
    }

    /// How many columns a line of "Where to use" has: the core counts them.
    pub fn where_line_columns(&self, stacked: bool, choices: i32) -> i32 {
        let columns = tessera_ui::toolkit::layout::where_line_columns(
            stacked,
            usize::try_from(choices).unwrap_or(0),
        );
        i32::try_from(columns).unwrap_or(i32::MAX)
    }
}
