// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt objects the QML window talks to (cxx-qt): two list models over the window the
//! core's controller runs ([`QtApp`](crate::preferences::app::QtApp): the sections of the
//! sidebar, the rows of the open page) and `Bus`, the singleton that carries the catalog text
//! and the "reload" and "show again" signals.
//!
//! The objects are thin: every decision (what a row is, what an edit asks, what a refusal
//! says) is the core's, reached through the controller. QML only places delegates and
//! forwards what the reader does.

// The `cxx_qt::bridge` macro expands to `unsafe extern` blocks and `unsafe` functions of its
// own; the hand-written code of this file has none.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QStringList, QVariant,
};

use crate::preferences::window::Services;
use tessera_i18n::Localizer;
use tessera_ui::preferences::window_controller::WindowInput;

pub(crate) use shell_controller::ShellActionsRust;
pub(crate) use style_controller::StyleCatalogRust;
pub(crate) use text_controller::TextCatalogRust;

mod panel_layout;
mod roles;
mod rows;
mod sections;
mod shell_controller;
mod style_controller;
mod text_controller;
mod window;

use roles::*;
pub use window::*;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);
        /// The base of both list models.
        #[qobject]
        type QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;

        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    extern "RustQt" {
        /// The sections of the sidebar, or the answers of a search.
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count)]
        #[qproperty(bool, search_hint_visible, cxx_name = "searchHintVisible")]
        #[qproperty(bool, search_has_query, cxx_name = "searchHasQuery")]
        type SectionsModel = super::SectionsModelRust;

        /// The rows of the page the window shows.
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, count)]
        #[qproperty(QString, drawn)]
        #[qproperty(QString, bands)]
        #[qproperty(bool, restart_pending, cxx_name = "restartPending")]
        #[qproperty(QString, header_title, cxx_name = "headerTitle")]
        #[qproperty(QString, description)]
        type RowsModel = super::RowsModelRust;

        /// The window-wide signals and the counter that makes the texts read again.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(i32, revision)]
        #[qproperty(QString, free_accent, cxx_name = "freeAccent")]
        type Bus = super::BusRust;

        /// The catalog text and the key sequences of the recorder.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type TextCatalog = super::TextCatalogRust;

        /// What the shell of the window asks the session: the page it opens on, which panels
        /// are inline, the recovery actions.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type ShellActions = super::ShellActionsRust;

        /// The looks the core dresses the HUD and the toast with.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type StyleCatalog = super::StyleCatalogRust;
    }

    impl cxx_qt::Threading for Bus {}

    unsafe extern "RustQt" {
        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(
            self: Pin<&mut RowsModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QVector_i32,
        );

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(
            self: Pin<&mut SectionsModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QVector_i32,
        );

        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn begin_reset_model(self: Pin<&mut SectionsModel>);
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn end_reset_model(self: Pin<&mut SectionsModel>);

        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn rows_begin_reset_model(self: Pin<&mut RowsModel>);
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn rows_end_reset_model(self: Pin<&mut RowsModel>);

        #[inherit]
        fn index(self: &RowsModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        fn index(self: &SectionsModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &SectionsModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        fn data(self: &RowsModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &SectionsModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &RowsModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &SectionsModel, parent: &QModelIndex) -> i32;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &RowsModel, parent: &QModelIndex) -> i32;
        /// Lists the sections, grouped.
        #[qinvokable]
        fn load(self: Pin<&mut SectionsModel>);
        /// Re-reads the badges and the compact labels after a render, without resetting the
        /// model: a Pro change lands while search and selection stay where they are.
        #[qinvokable]
        #[cxx_name = "refreshNav"]
        fn refresh_nav(self: Pin<&mut SectionsModel>);
        /// The name of the search field, from the shell tree.
        #[qinvokable]
        #[cxx_name = "searchLabel"]
        fn search_label(self: &SectionsModel) -> QString;
        /// The placeholder of the search field, from the shell tree.
        #[qinvokable]
        #[cxx_name = "searchPlaceholder"]
        fn search_placeholder(self: &SectionsModel) -> QString;
        /// A button was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut RowsModel>, row: i32);
        /// The controller drew the page again or the notices changed: the rows, the head of the
        /// page and the notices are read again.
        #[qinvokable]
        fn refresh(self: Pin<&mut RowsModel>);
        /// Escape on a page of rows, the neutral event: the page drops the latest draft it
        /// holds. `false`: it holds none and the window closes.
        #[qinvokable]
        fn escape(self: Pin<&mut RowsModel>) -> bool;
        /// Escape in the search field, the neutral event: `true` when the core
        /// cleared the query (the field then shows `searchText`), `false` when the Escape goes on
        /// and the window closes.
        #[qinvokable]
        fn escape(self: Pin<&mut SectionsModel>) -> bool;
        /// A switch was flipped.
        #[qinvokable]
        fn toggle(self: Pin<&mut RowsModel>, row: i32, on: bool);
        /// Lists what matches `query`.
        #[qinvokable]
        fn search(self: Pin<&mut SectionsModel>, query: &QString);
        /// The query the core holds after its last answer to Escape.
        #[qinvokable]
        #[cxx_name = "searchText"]
        fn search_text(self: &SectionsModel) -> QString;
        /// The row Return opens when the arrows marked row `marked` (-1: none); -1 without rows.
        #[qinvokable]
        #[cxx_name = "answerToOpen"]
        fn answer_to_open(self: &SectionsModel, marked: i32) -> i32;
        /// Shows the rows of section `section`.
        #[qinvokable]
        #[cxx_name = "showSection"]
        fn show_section(self: Pin<&mut RowsModel>, section: i32);
        /// A field finished editing.
        #[qinvokable]
        fn text(self: Pin<&mut RowsModel>, row: i32, text: &QString);
        /// A combo box shows option `index`.
        #[qinvokable]
        fn select(self: Pin<&mut RowsModel>, row: i32, index: i32);
        /// The button `button` of the failure band `band`.
        #[qinvokable]
        #[cxx_name = "pressBand"]
        fn press_band(self: Pin<&mut RowsModel>, band: i32, button: i32);
        /// The relaunch the notice of a changed look offers.
        #[qinvokable]
        fn relaunch(self: Pin<&mut RowsModel>);
        /// The row that holds the control `anchor` names, `-1` for none.
        #[qinvokable]
        #[cxx_name = "rowOfAnchor"]
        fn row_of_anchor(self: &RowsModel, anchor: &QString) -> i32;
        /// Hands the engine's `Bus` to the runtime.
        #[qinvokable]
        fn attach(self: Pin<&mut Bus>);
        /// The Undo control of the page notice `toast` gained or lost the focus or the pointer.
        #[qinvokable]
        #[cxx_name = "pageToastHeld"]
        fn page_toast_held(self: &Bus, toast: i64, held: bool);
        #[qinvokable]
        fn history(self: &Bus, action: &QString, id: &QString, held: bool) -> QString;
        /// The catalog text of `id` in the window's language.
        #[qinvokable]
        fn tr(self: &TextCatalog, id: &QString) -> QString;
        /// The key sequence (`Ctrl+Alt+K`) of a GTK accelerator, for the recorder to show;
        /// empty for a disabled shortcut.
        #[qinvokable]
        fn sequence(self: &TextCatalog, accelerator: &QString) -> QString;
        /// The localized keycaps of a GTK accelerator, one title per key.
        #[qinvokable]
        #[cxx_name = "keycapTitles"]
        fn keycap_titles(self: &TextCatalog, accelerator: &QString) -> QStringList;
        /// The catalog text of `id`, which names the page as its `page` argument.
        #[qinvokable]
        #[cxx_name = "trForPage"]
        fn tr_for_page(self: &TextCatalog, id: &QString, page: &QString) -> QString;
        /// A form row's label with the punctuation its language closes it with (`ui-form-label`).
        #[qinvokable]
        #[cxx_name = "trFormLabel"]
        fn tr_form_label(self: &TextCatalog, label: &QString) -> QString;
        /// How many answers a search found, as the catalog words it (`3 results`).
        #[qinvokable]
        #[cxx_name = "searchCountText"]
        fn search_count_text(self: &TextCatalog, count: i32) -> QString;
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
        /// A search result opened on a page that reveals nothing (`Areas`): the core empties the query.
        #[qinvokable]
        #[cxx_name = "openResult"]
        fn open_result(self: &ShellActions, section: i32, anchor: &QString);
        /// The window went off the screen: the controller closes it too.
        #[qinvokable]
        #[cxx_name = "windowClosed"]
        fn window_closed(self: &ShellActions);
        /// Whether the window is in compact form for the given width and threshold.
        #[qinvokable]
        #[cxx_name = "isCompact"]
        fn is_compact(self: &ShellActions, width: i32, compact_width: i32) -> bool;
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
        #[cxx_name = "styleValues"]
        fn style_values(self: &StyleCatalog, units: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "bodyPoints"]
        fn body_points(self: &StyleCatalog) -> f64;
        #[qinvokable]
        #[cxx_name = "reducedMotionForLongDuration"]
        fn reduced_motion_for_long_duration(self: &StyleCatalog, milliseconds: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "accentMark"]
        fn accent_mark(
            self: &StyleCatalog,
            accent: &QString,
            dark: bool,
            ground: &QString,
        ) -> QString;
        #[qinvokable]
        #[cxx_name = "onAccent"]
        fn on_accent(self: &StyleCatalog, ground: &QString) -> QString;
        /// The ink of the key hint in the search field, as `#rrggbb`.
        #[qinvokable]
        #[cxx_name = "keyHintInk"]
        fn key_hint_ink(self: &StyleCatalog, dark: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "tagInk"]
        fn tag_ink(
            self: &StyleCatalog,
            accent: &QString,
            dark: bool,
            window: &QString,
            card: &QString,
            sidebar: &QString,
        ) -> QString;
        /// The least share of the text colour `ink` that an outline on `ground` keeps (both as
        /// `#rrggbb`), where the frames of the desktop have the share `frame` and the desktop
        /// asks for more contrast or not. The outline paints on every ground it is read on too
        /// (`grounds`, each `#rrggbb`): the card, the inset and the selection tint, so the
        /// share keeps the ratio on each.
        #[qinvokable]
        #[cxx_name = "outlineFloor"]
        fn outline_floor(
            self: &StyleCatalog,
            ink: &QString,
            ground: &QString,
            grounds: &QStringList,
            frame: f64,
            asked: bool,
        ) -> f64;
        /// The least share of the text colour `ink` that secondary text keeps on the window
        /// ground `window` and on the ground `tinted` with the accent (all as `#rrggbb`).
        #[qinvokable]
        #[cxx_name = "secondaryTextFloor"]
        fn secondary_text_floor(
            self: &StyleCatalog,
            ink: &QString,
            window: &QString,
            tinted: &QString,
            asked: bool,
        ) -> f64;

        /// The share of the text colour `ink` to mix into the state colour `state` so that text
        /// in it reads on the ground `ground` (all as `#rrggbb`).
        #[qinvokable]
        #[cxx_name = "stateTextShare"]
        fn state_text_share(
            self: &StyleCatalog,
            state: &QString,
            ink: &QString,
            ground: &QString,
        ) -> f64;
        /// The corner of the fill of a row in a box with corners of `box_radius`, `to_end` away
        /// from the upper or the lower end of the box.
        #[qinvokable]
        #[cxx_name = "rowCorner"]
        fn row_corner(self: &StyleCatalog, box_radius: f64, to_end: f64) -> f64;
        /// The corner of the focus ring of that row, which is `height` high.
        #[qinvokable]
        #[cxx_name = "rowRingCorner"]
        fn row_ring_corner(self: &StyleCatalog, height: f64, box_radius: f64, to_end: f64) -> f64;
        /// The width of the focus ring, wider when the desktop asks for more contrast.
        #[qinvokable]
        #[cxx_name = "ringWidth"]
        fn ring_width(self: &StyleCatalog, increased_contrast: bool) -> f64;
        /// What the toast draws as a JSON object `Toast.qml` reads: the fill and the ink of
        /// each scheme, the measures and the time it stays, all from the core
        /// (`preferences/toast.rs`).
        #[qinvokable]
        #[cxx_name = "toastStyle"]
        fn toast_style(self: &StyleCatalog, error: bool, action: bool) -> QString;
    }

    unsafe extern "RustQt" {
        /// The window state was replaced: models reload.
        #[qsignal]
        fn refresh(self: Pin<&mut Bus>);
        /// The window's language changed (before the `refresh` of a shown window).
        #[qsignal]
        #[cxx_name = "languageChanged"]
        fn language_changed(self: Pin<&mut Bus>);
        /// The window was asked for again.
        #[qsignal]
        fn present(self: Pin<&mut Bus>);
        /// A control asked for the page at this position of the sidebar.
        #[qsignal]
        #[cxx_name = "openSection"]
        fn open_section(self: Pin<&mut Bus>, position: i32);
        /// The controller moved the keyboard focus to the row at this position of the sidebar.
        #[qsignal]
        #[cxx_name = "focusSection"]
        fn focus_section(self: Pin<&mut Bus>, position: i32);
        /// A notice floats over the window: its text and whether it reports a failure.
        #[qsignal]
        fn toast(self: Pin<&mut Bus>, message: &QString, error: bool);
        /// The window speaks a new alert without showing another toast.
        #[qsignal]
        fn alert(self: Pin<&mut Bus>, words: &QString);
        /// The core's controller drew the page again: the panels read it.
        #[qsignal]
        fn rendered(self: Pin<&mut Bus>);
        /// The controller took the window's own toast away.
        #[qsignal]
        #[cxx_name = "toastHidden"]
        fn toast_hidden(self: Pin<&mut Bus>);
        /// The core emptied the search query (an opened result).
        #[qsignal]
        #[cxx_name = "clearSearch"]
        fn clear_search(self: Pin<&mut Bus>);
        /// The controller closed the window (Escape that nothing took).
        #[qsignal]
        #[cxx_name = "closeWindow"]
        fn close_window(self: Pin<&mut Bus>);
    }
}

/// One row of the sidebar.
struct Entry {
    group: String,
    title: String,
    /// The compact chooser label and the row's accessible name.
    choice: String,
    subtitle: String,
    icon: String,
    section: i32,
    anchor: String,
    panel: String,
    description: String,
    /// The count a row carries at its end ("1" conflict); empty for none.
    badge: String,
    /// The pill the badge is drawn in (`peers::json::nav_badge_json`); empty for none.
    badge_look: String,
}

pub struct SectionsModelRust {
    search: tessera_ui::preferences::navigation::NavigationSearch,
    count: i32,
    search_hint_visible: bool,
    search_has_query: bool,
    entries: Vec<Entry>,
}

impl Default for SectionsModelRust {
    fn default() -> Self {
        let search = tessera_ui::preferences::navigation::NavigationSearch::default();
        let search_hint_visible = search.hint_visible();
        let search_has_query = !search.is_blank();
        Self {
            search,
            count: 0,
            search_hint_visible,
            search_has_query,
            entries: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct RowsModelRust {
    count: i32,
    drawn: QString,
    /// The failure bands of the window, as JSON.
    bands: QString,
    restart_pending: bool,
    header_title: QString,
    description: QString,
    /// The rows of the page the controller shows, as its tree declares them.
    rows: Vec<crate::preferences::widgets::PageRow>,
    /// The tree those rows were read from.
    tree: Option<tessera_ui::toolkit::component::Tree>,
}

#[derive(Default)]
pub struct BusRust {
    revision: i32,
    free_accent: QString,
}

fn variant(text: &str) -> QVariant {
    QVariant::from(&QString::from(text))
}

pub use cxx_qt::CxxQtType;
