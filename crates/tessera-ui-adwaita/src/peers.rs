// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita realizer of the neutral node tree: [`AdwFactory`] makes one native peer per
//! node, as the GTK factory does, with libadwaita initialized for the display.
//!
//! The kinds libadwaita has a row for are the rows of libadwaita: a switch is an
//! `AdwSwitchRow`, a choice an `AdwComboRow`, a number an `AdwSpinRow` whose box has the slider
//! of the node before it, an entry an
//! `AdwEntryRow` and a button an `AdwActionRow` carrying its button. The row shows the title,
//! the options and the value of its node, and reports what the user does with it as
//! `UiEvent::Control`; a value the tree writes reports nothing. A toast is an `AdwToast` of the
//! window's `AdwToastOverlay`: the tree gives its text, its level and its button. The kinds
//! libadwaita has no component for keep the peer GTK makes for them, which the stylesheet
//! libadwaita loads restyles. The values libadwaita gives the semantic names are in
//! [`tessera_ui_tables::adwaita`].
//!
//! A `ListRow` of a list of rows holds the control the libadwaita row is: the row takes the
//! place of the `ListRow` in the list ([`GtkFactory::replace_row`]) and is titled by its text,
//! its `Note` the subtitle. Where the `ListRow` sits in no list of rows, the libadwaita row has
//! no place to live and the plain GTK row of the tree stands there.
//!
//! shortcut: only a switch takes the place of its `ListRow`; a choice, a number, an entry and a
//! button stay in the line of theirs, which keeps the drop-down under the text of the row at
//! 400 px. libadwaita warns that a row belongs in a `GtkListBox`; upgrade when the GTK realizer
//! can put a row of a look in a list box of its own.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rows::is_popup_id;
use tessera_ui::toolkit::component::{Level, Live, Look, NodeKind, NodeState, NumberState, Symbol};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::{ResolvedNode, ScreenReaderAnnouncer, ToolkitFactory};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Axis, ChildHint, ContainerHint, TranslationTable, Weight, child_hints, container_hints,
};
use tessera_ui::toolkit::names::{AREA_SEGMENT_STYLE, Color, Measure, Spacing};
use tessera_ui::toolkit::peers::{Peer, ToastPeer};
use tessera_ui_gtk_toolkit::peers::{
    GtkBoard, GtkCard, GtkControl, GtkDiagram, GtkDialog, GtkFactory, GtkHudWindow, GtkList,
    GtkRecorder, GtkSearch, GtkWindow, PeerRecord, SniTrayBackend, SystemNotificationBackend,
};
use tessera_ui_gtk_toolkit::platform::GtkScreenReaderAnnouncer;

use crate::error::NativeError;
use crate::platform::loader::{AddFunction, Adw};
use crate::preferences::group_frame;
use crate::preferences::widgets::dialogs::AdwDialogHandle;
use crate::preferences::widgets::new_toast;

mod content;
mod control;
mod layout;
mod row;
mod style;
mod toast;
mod window;
pub use control::*;
use layout::*;
use style::*;
pub use toast::*;

/// The name the content of a question carries inside its alert.
const QUESTION_NAME: &str = "question";

/// The class of a rule row: the chrome's stylesheet gives it the rule row height.
const RULE_ROW_CLASS: &str = "tessera-rule-row";

/// The tree node the core resolved `node` from, for the hints it gives the node.
fn declared(node: &ResolvedNode) -> tessera_ui::toolkit::component::TreeNode {
    tessera_ui::toolkit::component::TreeNode::new(node.id.clone(), node.kind)
        .with_look(node.look)
        .with_layout(node.layout)
}

/// How the core arranges the children of `node`.
fn container(node: &ResolvedNode) -> ContainerHint {
    container_hints(&declared(node), node.compact, &node.drawn)
}

/// How the core places `node` among its siblings, through the Libadwaita table.
fn child(node: &ResolvedNode) -> ChildHint {
    child_hints(
        &declared(node),
        node.compact,
        &tessera_ui_tables::adwaita::Libadwaita,
        &node.drawn,
    )
}

/// The libadwaita factory of the node tree.
pub struct AdwFactory {
    gtk: GtkFactory,
    /// The library the rows are made of, kept loaded for as long as the peers it styled live.
    adw: Adw,
    /// The toast of every toast node alive, by node: the button its child node makes joins it.
    notices: HashMap<NodeId, Shared>,
    /// What a `ListRow` and its `Note` tell the libadwaita row of its control, by `ListRow`.
    links: HashMap<NodeId, Weak<Link>>,
    /// The alert of every question node alive, by node: the window GTK made for the question
    /// gave it its page, and the alert shows the page as the dialog of the look.
    alerts: HashMap<NodeId, Rc<AdwDialogHandle>>,
    /// The nodes whose children are the rows of a list: every list, and every group the core
    /// frames (the libadwaita group draws its rows in a `GtkListBox`).
    rows_of: HashSet<NodeId>,
    /// Segmented groups own one native toggle group, keyed by their node id.
    segments: HashSet<NodeId>,
    /// First button in each segmented group; weak so the peer remains the owner.
    segment_leaders: HashMap<NodeId, glib::WeakRef<gtk4::ToggleButton>>,
    /// Whether the window is in its compact form: the number and combo rows made later start in
    /// it.
    compact: Rc<Cell<bool>>,
    /// The number rows made, with what the core declares for each, to move them to the form of
    /// the window.
    numbers: RefCell<Vec<(glib::WeakRef<gtk4::Widget>, NumberFit)>>,
    /// The combo rows made, to stack their value under their title in the compact form.
    combos: RefCell<Vec<glib::WeakRef<gtk4::Widget>>>,
    /// Where the alert of a question reports its Escape, as the controls report the user's input.
    sink: EventSink,
    /// Display CSS provider for the Adwaita palette and widget sizing, removed on drop.
    _style: Style,
}

impl AdwFactory {
    /// A factory of the application `app`, speaking with `localizer`, over `adw` once
    /// libadwaita is initialized for the display; its control peers report the user's input
    /// through `sink`.
    ///
    /// # Errors
    ///
    /// GTK is not initialized on this thread, or the library lacks `adw_init`.
    pub fn new(
        adw: Adw,
        app: &gtk4::Application,
        localizer: Rc<Localizer>,
        sink: EventSink,
    ) -> Result<Self, NativeError> {
        adw.init()?;
        Ok(Self {
            gtk: GtkFactory::new(app, localizer, Rc::clone(&sink))
                .with_design(tessera_ui::Design::Gnome)
                .with_group_frame(group_frame)
                .with_table(tessera_ui_tables::adwaita::Libadwaita),
            adw,
            notices: HashMap::new(),
            links: HashMap::new(),
            alerts: HashMap::new(),
            rows_of: HashSet::new(),
            segments: HashSet::new(),
            segment_leaders: HashMap::new(),
            compact: Rc::new(Cell::new(false)),
            numbers: RefCell::default(),
            combos: RefCell::default(),
            sink,
            _style: Style::install(),
        })
    }

    /// Every peer this factory made, in the order it made them. Only announced toasts
    /// use an `AdwToast`, which GTK has no record of.
    pub fn inventory(&self) -> Vec<PeerRecord> {
        self.gtk
            .inventory()
            .iter()
            .map(|peer| match peer.kind {
                NodeKind::Toast if self.notices.contains_key(&peer.id) => PeerRecord {
                    native: Some("AdwToast"),
                    ..peer.clone()
                },
                _ => peer.clone(),
            })
            .collect()
    }

    /// The native widget of the node `id`, once its peer is made.
    pub fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.gtk.native(id)
    }

    /// The native control of the node `id`: the widget inside the row that holds it.
    pub fn control_of(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.gtk.control_of(id)
    }

    /// The title of the live toast of the toast node `id`, read from libadwaita's own toast
    /// object once the overlay shows it.
    pub fn toast_title(&self, id: &NodeId) -> Option<String> {
        let notice = self.notices.get(id)?;
        let toast = notice.borrow().toast.clone()?;
        toast
            .property::<Option<String>>("title")
            .filter(|title| !title.is_empty())
    }

    /// A widget of the registered libadwaita type `name`.
    ///
    /// # Panics
    ///
    /// `name` names no registered widget type: [`Self::new`] initializes libadwaita, which
    /// registers them all.
    fn widget(name: &str) -> gtk4::Widget {
        let type_ =
            glib::Type::from_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        let widget: gtk4::Widget = glib::Object::with_type(type_)
            .downcast()
            .unwrap_or_else(|_| panic!("{name} is not a widget"));
        // A combo row filters its model from the callbacks of its search without checking that
        // it has one: created without a model, the first search signal fails GTK's filter
        // assertion, so a widget with a model starts with an empty one.
        if widget.find_property("model").is_some() {
            widget.set_property("model", gtk4::StringList::new(&[]));
        }
        tessera_ui_gtk_toolkit::preferences::widgets::common::hold_input_method_while_realized(
            &widget,
        );
        widget
    }

    /// The libadwaita row of `node`, of the registered type `name`, named by the id of its
    /// control (`row:<id>`, the anchor the search jump and the accessibility tree find it by).
    fn row(node: &ResolvedNode, name: &str) -> gtk4::Widget {
        let row = Self::widget(name);
        if row.find_property("use-markup").is_some() {
            row.set_property("use-markup", false);
        }
        // A title wraps instead of ending in an ellipsis beside the value of the row.
        if row.find_property("title-lines").is_some() {
            row.set_property("title-lines", 0i32);
        }
        // The radio of an option is no row: its group carries the anchor.
        if !(node.kind == NodeKind::Radio
            && node
                .parent
                .as_ref()
                .is_some_and(|parent| parent.key("option").is_some()))
            && let Some(id) = node.id.key("row")
        {
            row.set_widget_name(id);
        }
        row
    }
}

impl tessera_ui_gtk_toolkit::preferences::LookFactory for AdwFactory {
    fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        Self::native(self, id)
    }

    fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.gtk.control_of(id).or_else(|| Self::native(self, id))
    }

    fn set_compact(&self, compact: bool) {
        self.gtk.set_compact(compact);
        self.compact.set(compact);
        self.numbers.borrow_mut().retain(|(row, fit)| {
            row.upgrade().is_some_and(|row| {
                fit_number(&row, *fit, compact);
                true
            })
        });
        self.combos.borrow_mut().retain(|row| {
            row.upgrade().is_some_and(|row| {
                stack_combo_row(&row, compact);
                true
            })
        });
    }
    fn show_miniatures(&self, tree: &tessera_ui::toolkit::component::Tree) {
        self.gtk.show_miniatures(tree);
    }

    fn mounted(&mut self) {
        tessera_ui_gtk_toolkit::preferences::LookFactory::mounted(&mut self.gtk);
    }
    fn dialog(
        &self,
        id: &NodeId,
    ) -> Option<Rc<dyn tessera_ui_gtk_toolkit::preferences::NativeDialog<gtk4::Widget>>> {
        self.alerts.get(id).map(|alert| Rc::clone(alert) as Rc<_>)
    }
}

/// Makes each kind of node with the peer GTK has for it; a control peer has no row of its own.
macro_rules! inherit {
    ($($kind:ident -> $peer:ident),* $(,)?) => {$( inherit!(@one $kind $peer); )*};
    (@one $kind:ident Control) => {
        fn $kind(&mut self, node: &ResolvedNode) -> AdwControl {
            self.gtk.$kind(node).into()
        }
    };
    (@one $kind:ident $peer:ident) => {
        fn $kind(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.gtk.$kind(node)
        }
    };
}

impl ToolkitFactory for AdwFactory {
    type Control = AdwControl;
    type Window = GtkWindow;
    type List = GtkList;
    type Card = GtkCard;
    type Board = GtkBoard;
    type Dialog = GtkDialog;
    type Toast = AdwToastPeer;
    type ShortcutRecorder = GtkRecorder;
    type Search = GtkSearch;
    type Diagram = GtkDiagram;
    type Hud = GtkHudWindow;
    type Tray = SniTrayBackend;
    type Notifier = SystemNotificationBackend;

    fn realized(&self, tree: &tessera_ui::toolkit::component::Tree) {
        self.gtk.realized(tree);
    }

    inherit! {
        header -> Control,
        footer -> Control,
        sidebar -> Control,
        nav_item -> Control,
        search -> Search,
        page -> Control,
        // `list` and `group` are made below: the factory notes which of them hold rows.
        fold -> Control,
        // `radio` is made below: an option radio is a libadwaita action row.
        link -> Control,
        field_button -> Control,
        dialog -> Dialog,
        sheet -> Dialog,
        secondary_surface -> Dialog,
        hud -> Hud,
        tray_menu -> Tray,
        menu_item -> Control,
        notification -> Notifier,
        shortcut_recorder -> ShortcutRecorder,
        area_board -> Board,
        search_popup -> Search,
        text_field -> Control,
        separator -> Control,
    }

    fn question(&mut self, node: &ResolvedNode) -> GtkDialog {
        Self::realize_question(self, node)
    }

    fn diagram(&mut self, node: &ResolvedNode) -> GtkDiagram {
        Self::realize_diagram(self, node)
    }

    fn banner(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_banner(self, node)
    }

    fn window(&mut self, node: &ResolvedNode) -> GtkWindow {
        Self::realize_window(self, node)
    }

    fn list(&mut self, node: &ResolvedNode) -> GtkList {
        Self::realize_list(self, node)
    }

    fn table(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_table(self, node)
    }

    fn group(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_group(self, node)
    }

    fn card(&mut self, node: &ResolvedNode) -> GtkCard {
        Self::realize_card(self, node)
    }

    fn toast(&mut self, node: &ResolvedNode) -> AdwToastPeer {
        Self::realize_toast(self, node)
    }

    fn list_row(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_list_row(self, node)
    }
    fn chip(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_chip(self, node)
    }

    fn preview(&mut self, node: &ResolvedNode) -> GtkDiagram {
        Self::realize_preview(self, node)
    }

    fn info(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_info(self, node)
    }

    fn feedback(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_feedback(self, node)
    }

    fn note(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_note(self, node)
    }

    fn radio(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_radio(self, node)
    }

    fn switch(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_switch(self, node)
    }

    fn choice(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_choice(self, node)
    }

    fn color(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_color(self, node)
    }

    fn number(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_number(self, node)
    }

    fn entry(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_entry(self, node)
    }

    fn button(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_button(self, node)
    }

    fn menu_button(&mut self, node: &ResolvedNode) -> AdwControl {
        Self::realize_menu_button(self, node)
    }
}

#[cfg(test)]
mod tests;
