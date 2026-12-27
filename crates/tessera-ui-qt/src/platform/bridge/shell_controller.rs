// SPDX-License-Identifier: GPL-3.0-or-later
//! What the shell of the window asks the session: the page the window opens on, which panels
//! are inline, the recovery actions and the diagnostics of the session.

use cxx_qt_lib::QString;
use tessera_ui::preferences::page_composition;

use super::{app, qobject};
use crate::preferences::pictures::DiagnosticsState;
use crate::preferences::shell;

/// The page the window opens on, the panels of its pages and the actions of the session.
#[derive(Default)]
pub struct ShellActionsRust {}

impl qobject::ShellActions {
    pub fn activate_notice(&self, index: u32) {
        crate::hud::activate_notice(index);
    }
    /// Returns the diagnostic report formatted for sharing.
    pub fn diagnostic_report(&self) -> QString {
        let report = app()
            .map_or_default(|app| DiagnosticsState::new(app.model(), app.localizer()).report());
        QString::from(report.as_str())
    }

    /// Why the header's switch cannot be used now; empty when it can.
    pub fn tiling_reason(&self) -> QString {
        QString::from(
            &app()
                .and_then(|app| {
                    let model = app.model();
                    model
                        .pause_reason()
                        .or_else(|| model.debug.integration_reason())
                        .map(|reason| reason.text(&app.localizer()))
                })
                .unwrap_or_default(),
        )
    }

    /// Whether the session organizes windows now (the header's switch).
    pub fn tiling_enabled(&self) -> bool {
        app().is_some_and(|app| app.model().tiling_enabled)
    }

    pub fn search_sequence(&self) -> QString {
        let keys = tessera_ui::preferences::navigation::search_accelerator(tessera_ui::Design::Kde);
        QString::from(crate::peers::recorder::sequence_of(keys).as_str())
    }

    pub fn search_listens(&self, recording: bool) -> bool {
        app().is_some_and(|app| {
            tessera_ui::preferences::navigation::search_listens(recording, app.asks())
        })
    }

    /// The line beside the header's switch, in the shell's wording.
    pub fn tiling_state_text(&self) -> QString {
        QString::from(
            &app().map_or_default(|app| shell::tiling_state_text(&app.model(), &app.localizer())),
        )
    }

    /// Whether the header's switch packs at the end of the line, as the core's header node
    /// declares.
    pub fn header_trail(&self) -> bool {
        app().is_some_and(|app| shell::header_trail(&app.model()))
    }

    /// The level the shell tree declares for the title of the page.
    pub fn page_heading_level(&self) -> i32 {
        app().map_or(1, |app| shell::page_heading_level(&app.model()))
    }

    /// The position of the section the window opens on: the page the controller shows once it
    /// opened, else the page the model names.
    pub fn initial_section(&self) -> i32 {
        app().map_or_default(|app| {
            let model = app.model();
            let controller = app.controller();
            let position = controller
                .is_open()
                .then(|| {
                    let shown = controller.shown();
                    shell::sections(&model)
                        .iter()
                        .position(|section| *section == shown)
                })
                .flatten()
                .unwrap_or_else(|| shell::initial(&model));
            i32::try_from(position).unwrap_or(0)
        })
    }

    /// The catalog id of the title of the rich panel `slug`, empty when there is none.
    pub fn panel_title(&self, slug: &QString) -> QString {
        let slug = String::from(slug);
        let title = crate::preferences::navigation::Panel::ALL
            .into_iter()
            .find(|panel| panel.role() == slug)
            .map_or("", |panel| panel.title_id());
        QString::from(title)
    }

    /// Whether the panel `slug` is part of its section's page (no button opens it).
    pub fn inline_panel(&self, slug: &QString) -> bool {
        crate::preferences::navigation::is_inline_panel(&String::from(slug))
    }

    pub fn page_cards(&self, has_diagram: bool, in_card: bool) -> bool {
        page_composition::page_cards(has_diagram, in_card)
    }

    pub fn panel_keeps_row_model(&self, role: &QString) -> bool {
        page_composition::panel_keeps_row_model(&String::from(role))
    }

    pub fn panel_offers_open(&self, has_panel: bool, inline: bool, titled: bool) -> bool {
        page_composition::panel_offers_open(has_panel, inline, titled)
    }

    pub fn panel_back_role(&self) -> QString {
        QString::from(page_composition::panel_back_role())
    }

    pub fn panel_shows_restart(&self, rich_panel_open: bool, pending: bool) -> bool {
        page_composition::panel_shows_restart(rich_panel_open, pending)
    }

    /// The header's organization switch was flipped to `on`: the controller turns the input of
    /// the switch node into the session change.
    pub fn set_tiling(&self, on: bool) {
        use tessera_ui::preferences::edit::Edit;
        use tessera_ui::preferences::pages::shell::shell;
        use tessera_ui::preferences::window_controller::WindowInput;
        use tessera_ui::toolkit::component::NodeKind;
        let tree = shell(|_| true, tessera_ui::SectionId::all()[0], Some(on));
        let Some(node) = tree.nodes().find(|node| node.kind == NodeKind::Switch) else {
            return;
        };
        if let Some(app) = super::app() {
            app.post(WindowInput::Edit(node.id.clone(), Edit::Toggle(on)));
        }
    }

    /// A search result opened on a page that reveals nothing (`Areas`): the core empties the
    /// query and focuses the control its anchor names.
    pub fn open_result(&self, section: i32, anchor: &QString) {
        let Some(app) = super::app() else { return };
        let sections = app.sections();
        let Some(shown) = sections.get(usize::try_from(section).unwrap_or(usize::MAX)) else {
            return;
        };
        app.post(
            tessera_ui::preferences::window_controller::WindowInput::SearchHit {
                section: *shown,
                anchor: anchor.to_string(),
            },
        );
    }

    /// The window went off the screen.
    pub fn window_closed(&self) {
        if let Some(app) = super::app() {
            app.post(tessera_ui::preferences::window_controller::WindowInput::Closed);
        }
    }

    /// Whether the window is in compact form for the given width and threshold: the library
    /// reports both values and the core answers the form.
    pub fn is_compact(&self, width: i32, compact_width: i32) -> bool {
        tessera_ui::toolkit::layout::is_compact_at(
            u32::try_from(width).unwrap_or(0),
            u32::try_from(compact_width).unwrap_or(0),
        )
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
