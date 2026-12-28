// SPDX-License-Identifier: GPL-3.0-or-later
//! What the shell of the window asks the session: the page the window opens on, which panels
//! are inline, the recovery actions and the diagnostics of the session.

#![allow(unsafe_code)]

use cxx_qt_lib::QString;
use tessera_ui::preferences::page_composition;

use super::bridge::app;
use crate::preferences::pictures::DiagnosticsState;
use crate::preferences::shell;
use tessera_ui::preferences::PreferencesWindowPolicy;

mod row_fitting;

/// The page the window opens on, the panels of its pages and the actions of the session.
#[derive(Default)]
pub struct ShellActionsRust {}

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// What the shell of the window asks the session: the page it opens on, which panels
        /// are inline, the recovery actions.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type ShellActions = super::ShellActionsRust;

        /// Resolve the visible page in the room left by the window chrome.
        #[qinvokable]
        #[cxx_name = "panelFrames"]
        fn panel_frames(
            self: &ShellActions,
            units: &QString,
            measures: &QString,
            width: u32,
            height: u32,
            compact: bool,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "layoutPassAllowed"]
        fn layout_pass_allowed(self: &ShellActions, entries: u32, distinct_seen: u32) -> bool;
        #[qinvokable]
        #[cxx_name = "scaledTitleLine"]
        fn scaled_title_line(self: &ShellActions, height: f64, scale: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "collapsibleTitleWidth"]
        fn collapsible_title_width(self: &ShellActions, intrinsic: f64, room: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "formGridColumns"]
        fn form_grid_columns(
            self: &ShellActions,
            flowing: bool,
            card: bool,
            side_help: bool,
            wide: bool,
            compact_inline: bool,
        ) -> u32;
        #[qinvokable]
        #[cxx_name = "formRowFloor"]
        fn form_row_floor(self: &ShellActions, described: bool, single: f64, two_lines: f64)
        -> f64;
        #[qinvokable]
        #[cxx_name = "formMeasuresWhole"]
        fn form_measures_whole(
            self: &ShellActions,
            modifier: bool,
            formed: bool,
            listed: bool,
            trailing_switch: bool,
            kind: &QString,
            info: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "formRowAcross"]
        fn form_row_across(
            self: &ShellActions,
            horizontal: bool,
            compact: bool,
            stacks: bool,
            trailing_switch: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "formTrackSpan"]
        fn form_track_span(self: &ShellActions, note: bool, columns: u32) -> u32;
        #[qinvokable]
        #[cxx_name = "formTrackFill"]
        fn form_track_fill(self: &ShellActions, note: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "formTrackWidth"]
        fn form_track_width(self: &ShellActions, note: bool) -> i32;
        #[qinvokable]
        #[cxx_name = "formTrailingSwitch"]
        fn form_trailing_switch(
            self: &ShellActions,
            formed: bool,
            count: u32,
            starts_with_switch: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "statusBandInk"]
        fn status_band_ink(self: &ShellActions, symbol: &QString, on: bool) -> QString;

        /// Returns the diagnostic report formatted for sharing.
        #[qinvokable]
        #[cxx_name = "diagnosticReport"]
        fn diagnostic_report(self: &ShellActions) -> QString;
        /// Whether the session organizes windows now (the header's switch).
        #[qinvokable]
        #[cxx_name = "tilingEnabled"]
        fn tiling_enabled(self: &ShellActions) -> bool;
        /// The keys that start the search, as a `Shortcut` reads them.
        #[qinvokable]
        #[cxx_name = "searchSequence"]
        fn search_sequence(self: &ShellActions) -> QString;
        /// Whether the search key is live, asked at the press; `recording`: a recorder holds
        /// the keyboard.
        #[qinvokable]
        #[cxx_name = "searchListens"]
        fn search_listens(self: &ShellActions, recording: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "tilingReason"]
        fn tiling_reason(self: &ShellActions) -> QString;
        /// The line beside the header's switch, in the shell's wording.
        #[qinvokable]
        #[cxx_name = "tilingStateText"]
        fn tiling_state_text(self: &ShellActions) -> QString;
        /// Whether the header's switch packs at the end of the line, as the core's header node
        /// declares.
        #[qinvokable]
        #[cxx_name = "headerTrail"]
        fn header_trail(self: &ShellActions) -> bool;
        /// The level the shell tree declares for the title of the page.
        #[qinvokable]
        #[cxx_name = "pageHeadingLevel"]
        fn page_heading_level(self: &ShellActions) -> i32;
        /// The position of the section the window opens on.
        #[qinvokable]
        #[cxx_name = "initialSection"]
        fn initial_section(self: &ShellActions) -> i32;
        /// The catalog id of the title of the rich panel `slug`, empty when there is none.
        #[qinvokable]
        #[cxx_name = "panelTitle"]
        fn panel_title(self: &ShellActions, slug: &QString) -> QString;
        /// Whether the panel `slug` is part of its section's page (no button opens it).
        #[qinvokable]
        #[cxx_name = "inlinePanel"]
        fn inline_panel(self: &ShellActions, slug: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "pageCards"]
        fn page_cards(self: &ShellActions, has_diagram: bool, in_card: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "panelKeepsRowModel"]
        fn panel_keeps_row_model(self: &ShellActions, role: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "panelOffersOpen"]
        fn panel_offers_open(self: &ShellActions, open: bool, inside: bool, titled: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "panelBackRole"]
        fn panel_back_role(self: &ShellActions) -> QString;
        #[qinvokable]
        #[cxx_name = "panelShowsRestart"]
        fn panel_shows_restart(self: &ShellActions, rich_panel_open: bool, pending: bool) -> bool;
        /// The reader flipped the header's organization switch to `on`: the controller sends the
        /// change the core declares for it.
        #[qinvokable]
        #[cxx_name = "setTiling"]
        fn set_tiling(self: &ShellActions, on: bool);
        #[qinvokable]
        #[cxx_name = "activateNotice"]
        fn activate_notice(self: &ShellActions, index: u32);
        #[qinvokable]
        #[cxx_name = "guideDeactivated"]
        fn guide_deactivated(self: &ShellActions, visible: bool, active: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "guidePageTravel"]
        fn guide_page_travel(self: &ShellActions, height: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "pageToastChange"]
        fn page_toast_change(
            self: &ShellActions,
            had: bool,
            shown_id: &QString,
            shown_text: &QString,
            has: bool,
            next_id: &QString,
            next_text: &QString,
        ) -> i32;
        /// A search result opened on a page that reveals nothing (`Areas`): the core empties the query.
        #[qinvokable]
        #[cxx_name = "openResult"]
        fn open_result(self: &ShellActions, section: i32, anchor: &QString);
        /// The window went off the screen: the controller closes it too.
        #[qinvokable]
        #[cxx_name = "windowClosed"]
        fn window_closed(self: &ShellActions);
        #[qinvokable]
        #[cxx_name = "undoSequence"]
        fn undo_sequence(self: &ShellActions) -> QString;
        #[qinvokable]
        #[cxx_name = "undoAllowed"]
        fn undo_allowed(self: &ShellActions, editing: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "numberStep"]
        fn number_step(self: &ShellActions) -> i32;
        #[qinvokable]
        #[cxx_name = "numberSnaps"]
        fn number_snaps(self: &ShellActions) -> bool;
        #[qinvokable]
        #[cxx_name = "commitsSlider"]
        fn commits_slider(self: &ShellActions, pressed: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "showNumberSlider"]
        fn show_number_slider(self: &ShellActions, in_fold: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "confirmedNumberText"]
        fn confirmed_number_text(self: &ShellActions, text: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "mainCountWidth"]
        fn main_count_width(self: &ShellActions, detail_width: f64) -> f64;
        /// Whether the window is in compact form for the given width and threshold.
        #[qinvokable]
        #[cxx_name = "isCompact"]
        fn is_compact(self: &ShellActions, width: i32, compact_width: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "showOrganizationStatus"]
        fn show_organization_status(self: &ShellActions, compact: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "panelDark"]
        fn panel_dark(self: &ShellActions, host_dark: bool, lightness: f64) -> bool;
        /// How many card columns the Areas board lays out at the window width, as the core counts.
        #[qinvokable]
        #[cxx_name = "boardColumns"]
        fn board_columns(self: &ShellActions, width: i32, cards: i32) -> i32;
        /// How many columns a grid holds in a width, as the core counts.
        #[qinvokable]
        #[cxx_name = "gridColumns"]
        fn grid_columns(
            self: &ShellActions,
            width: i32,
            gap: i32,
            minimum: i32,
            max_columns: u32,
            cards: i32,
        ) -> i32;
        /// The space under the last row of the page shown, as the core computes it.
        #[qinvokable]
        #[cxx_name = "pageFoot"]
        fn page_foot(self: &ShellActions) -> i32;
        /// Where each part of the Layouts split stands, as a JSON object the core declares
        /// (`columns`, `maxWidth` or null, and `title`, `gallery`, `hint`, `detail`, each
        /// `{row, column}`), stacked (the compact form) or side by side.
        #[qinvokable]
        #[cxx_name = "splitCells"]
        fn split_cells(self: &ShellActions, stacked: bool) -> QString;
        /// How many columns a line of the "Where to use" table has, as the core counts.
        #[qinvokable]
        #[cxx_name = "whereLineColumns"]
        fn where_line_columns(self: &ShellActions, stacked: bool, choices: i32) -> i32;
        #[qinvokable]
        #[cxx_name = "windowRowGap"]
        fn window_row_gap(self: &ShellActions, row_padding: f64, related: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "assignmentTableWidth"]
        fn assignment_table_width(self: &ShellActions, cell: f64, padding: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "failureBandVisible"]
        fn failure_band_visible(self: &ShellActions, panel_open: bool, present: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "pageHeaderSeparator"]
        fn page_header_separator(
            self: &ShellActions,
            panel_open: bool,
            position: f64,
            origin: f64,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "retryMissingFooter"]
        fn retry_missing_footer(self: &ShellActions, missing: bool, passes: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "checkboxRadius"]
        fn checkbox_radius(self: &ShellActions, control_radius: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "checkboxMarkSize"]
        fn checkbox_mark_size(self: &ShellActions, indicator: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "ruleTileSize"]
        fn rule_tile_size(self: &ShellActions, icon: f64, tight_spacing: f64) -> f64;
        #[qinvokable]
        #[cxx_name = "bannerLineHeading"]
        fn banner_line_heading(self: &ShellActions, failure: bool, index: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "bannerLineMuted"]
        fn banner_line_muted(self: &ShellActions, failure: bool, index: i32) -> bool;
    }
}

impl qobject::ShellActions {
    pub fn window_row_gap(&self, row_padding: f64, related: f64) -> f64 {
        tessera_ui::toolkit::layout::window_row_gap(row_padding, related)
    }
    pub fn assignment_table_width(&self, cell: f64, padding: f64) -> f64 {
        tessera_ui::toolkit::layout::assignment_table_width(cell, padding)
    }
    pub fn failure_band_visible(&self, panel_open: bool, present: bool) -> bool {
        page_composition::failure_band_visible(panel_open, present)
    }

    pub fn page_header_separator(&self, panel_open: bool, position: f64, origin: f64) -> bool {
        page_composition::page_header_separator(panel_open, position, origin)
    }
    pub fn retry_missing_footer(&self, missing: bool, passes: i32) -> bool {
        page_composition::retry_missing_footer(missing, passes)
    }
    pub fn checkbox_radius(&self, control_radius: f64) -> f64 {
        tessera_ui::toolkit::layout::checkbox_geometry(control_radius, 0.0).0
    }
    pub fn checkbox_mark_size(&self, indicator: f64) -> f64 {
        tessera_ui::toolkit::layout::checkbox_geometry(0.0, indicator).1
    }
    pub fn rule_tile_size(&self, icon: f64, tight_spacing: f64) -> f64 {
        tessera_ui::toolkit::layout::rule_tile_size(icon, tight_spacing)
    }
    pub fn banner_line_heading(&self, failure: bool, index: i32) -> bool {
        page_composition::banner_line_style(failure, index).0
    }
    pub fn banner_line_muted(&self, failure: bool, index: i32) -> bool {
        page_composition::banner_line_style(failure, index).1
    }

    pub fn layout_pass_allowed(&self, entries: u32, distinct_seen: u32) -> bool {
        tessera_ui::toolkit::layout::layout_pass_allowed(entries, distinct_seen)
    }

    pub fn scaled_title_line(&self, height: f64, scale: f64) -> f64 {
        tessera_ui::preview::scaled_title_line(height, scale)
    }

    pub fn status_band_ink(&self, symbol: &QString, on: bool) -> QString {
        use tessera_ui::toolkit::{component::Level, emphasis::status_band_ink};
        let level = match String::from(symbol).as_str() {
            "level(info)" => Some(Level::Info),
            "level(warning)" => Some(Level::Warning),
            "level(failure)" => Some(Level::Failure),
            "level(success)" => Some(Level::Success),
            _ => None,
        };
        QString::from(status_band_ink(level, on).key())
    }

    pub fn undo_sequence(&self) -> QString {
        QString::from(tessera_ui::toolkit::event::routing::UNDO_SHORTCUT)
    }

    pub fn undo_allowed(&self, editing: bool) -> bool {
        tessera_ui::toolkit::event::routing::routes_undo(true, editing, false, false)
    }

    pub fn number_step(&self) -> i32 {
        tessera_ui::toolkit::input::numeric::SLIDER_STEP
    }

    pub fn number_snaps(&self) -> bool {
        tessera_ui::toolkit::input::numeric::SLIDER_SNAPS
    }

    pub fn commits_slider(&self, pressed: bool) -> bool {
        tessera_ui::toolkit::input::numeric::commits_slider(pressed)
    }

    pub fn show_number_slider(&self, in_fold: bool) -> bool {
        tessera_ui::toolkit::input::numeric::number_slider_visible(in_fold)
    }

    pub fn confirmed_number_text(&self, text: &QString) -> bool {
        tessera_ui::toolkit::input::numeric::confirmed_number_text(&String::from(text))
    }

    pub fn main_count_width(&self, detail_width: f64) -> f64 {
        tessera_ui::toolkit::input::numeric::main_count_width(detail_width)
    }

    pub fn guide_deactivated(&self, visible: bool, active: bool) -> bool {
        tessera_ui::panel::PanelEvent::deactivated(visible, active).is_some()
    }

    pub fn guide_page_travel(&self, height: f64) -> f64 {
        tessera_ui::panel::GuideScroll::Page.distance(height, 0.)
    }

    pub fn page_toast_change(
        &self,
        had: bool,
        shown_id: &QString,
        shown_text: &QString,
        has: bool,
        next_id: &QString,
        next_text: &QString,
    ) -> i32 {
        use tessera_ui::toolkit::peers::ToastChange;
        match ToastChange::between(
            had.then_some((shown_id, shown_text)),
            has.then_some((next_id, next_text)),
        ) {
            ToastChange::Keep => 0,
            ToastChange::Show => 1,
            ToastChange::Dismiss => 2,
        }
    }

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
                    PreferencesWindowPolicy::tiling_reason(
                        model.pause_reason(),
                        model.debug.integration_reason(),
                    )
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
        if let Some(app) = app() {
            app.post(WindowInput::Edit(node.id.clone(), Edit::Toggle(on)));
        }
    }

    /// A search result opened on a page that reveals nothing (`Areas`): the core empties the
    /// query and focuses the control its anchor names.
    pub fn open_result(&self, section: i32, anchor: &QString) {
        let Some(app) = app() else { return };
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
        if let Some(app) = app() {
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
