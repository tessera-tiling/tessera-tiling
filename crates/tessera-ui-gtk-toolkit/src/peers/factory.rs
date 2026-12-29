// SPDX-License-Identifier: GPL-3.0-or-later
//! The factory of GTK: the native widget of each kind of node, and the peer around it.
//!
//! The controls are the native controls of GTK 4 (a switch, a drop-down, a spin button, a check
//! button, an entry); the constructors of the plain look are reused through [`choice_dropdown`] and
//! [`common`](crate::preferences::widgets::common). A kind GTK has no component for keeps the
//! honest answer of its peer (the tray and the notifier of `tessera-ui-platform-freedesktop`).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gtk4::glib::WeakRef;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::WINDOW_ICON_NAME;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas::{board_layout_of_scaled, dragged_window, drop_edit};
use tessera_ui::preferences::pages::dialogs::DialogHeight;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{
    GroupFrame as DeclaredFrame, HeadingLevel, Level, Look, Miniature, NodeKind, Symbol, TagTone,
    Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::{DrawnValues, TagValues};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface as TreeSurface};
use tessera_ui::toolkit::layout::{
    Align, Anchor, Axis, ChildHint, Compact, ContainerHint, LayoutSpec, SharedExtent, Size,
    TranslationTable, Weight, WindowSpec, child_form, container_form, dialog_size_within,
    shared_peers, sidebar_width,
};
use tessera_ui::toolkit::names::{
    APPLICATION_ICON_PIXEL, AREA_SEGMENT_STYLE, Color, ColorSpec, Measure, Spacing, Text,
};
use tessera_ui::toolkit::peers::Peer;

/// How the core arranges the children of `node` in the wide form.
fn container(node: &ResolvedNode) -> ContainerHint {
    container_form(&node.layout, node.look, false, &node.drawn)
}

/// How the core places `node` among its siblings in the wide form.
const fn child(node: &ResolvedNode) -> ChildHint {
    child_form(&node.layout, false)
}

mod board;
mod build;
mod glyph;
mod layout;
mod style;
mod view;
pub(crate) use board::cancel_row_drag;
pub(super) use board::*;
pub(super) use build::*;
use glyph::*;
pub use layout::*;
pub(in crate::peers) use style::*;
pub(crate) use style::{nav_badge_class, nav_badge_classes};

mod adopt;
mod control;

/// A preview and the miniature it draws.
pub(crate) type Shown = (WeakRef<gtk4::DrawingArea>, Rc<RefCell<Option<Miniature>>>);

/// What a board reads from the tree.
struct BoardRead {
    node: TreeNode,
}

/// A board and what it reads from the tree ([`GtkFactory::show_miniatures`] fills it).
type Boarded = (WeakRef<gtk4::FlowBox>, Rc<RefCell<Option<BoardRead>>>);

/// A grid and what the core measures its columns by ([`GtkFactory::show_miniatures`] measures
/// its cards).
struct Gridded {
    wrap: WeakRef<gtk4::FlowBox>,
    /// The least width of one column; its host lays the grid out by it.
    track: Rc<Cell<u32>>,
    least: Measure,
    columns: u32,
    drawn: Rc<DrawnValues>,
    compact: bool,
}

/// Paints the miniature of a preview in the area of its widget, `width` by `height`.
type Painter = Box<dyn Fn(&gtk4::DrawingArea, &gtk4::cairo::Context, f64, f64, &Miniature)>;

use super::{
    COMPACT_CLASS, Core, FoldParts, GtkBoard, GtkCard, GtkControl, GtkDiagram, GtkDialog,
    GtkHudWindow, GtkList, GtkRecorder, GtkSearch, GtkToast, GtkWindow, Host, LookTable, ROW_CLASS,
    Registry, Shell, Slots, SniTrayBackend, Surface, SystemNotificationBackend, TextSink,
    ValueGuard, hud, px, row_gap, set_verdict_role_class, text_scale_percent, text_scaled,
};
use crate::hud::HudWindow;
use crate::preferences::pictures::picture::{Picture, WeakPicture};
use crate::preferences::widgets::{choice_dropdown, common, name_control};
use crate::preferences::work_area;

mod containers;
mod content;
mod controls;
mod number;
mod surfaces;
use tessera_ui_tables::gtk::chrome::{
    FOOTER_REASON_MIN_HEIGHT, ICON_BUTTON_SIDE, NO_BORDER, NO_MARGIN, NO_MIN_SIZE, NO_PADDING,
    SQUARE_RADIUS, WEIGHT_MEDIUM, frame_row_padding,
};
use tessera_ui_tables::gtk::{
    CARD_CLASS, CARD_TITLE_CLASS, CHIP_CLASS, FAILURE_CLASS, GnomeHig, SECONDARY_CLASS,
    TOAST_CLASS, UNMEASURED_HEIGHT,
};

/// The peer a factory made for a node: which node, of which kind, and the GTK type of its
/// native control (`None` where GTK has no component).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerRecord {
    pub id: NodeId,
    pub kind: NodeKind,
    pub native: Option<&'static str>,
}

/// A widget its owner built, which the tree places in the stead of a native one.
struct Adoption {
    widget: gtk4::Widget,
    /// Whether the peer puts it in the flow of its parent; `false` when it already sits there.
    placed: bool,
}

/// The GTK factory of the node tree.
pub struct GtkFactory {
    app: gtk4::Application,
    localizer: Rc<Localizer>,
    registry: Registry,
    style: Rc<Style>,
    /// Hidden group leaders for radio sets, keyed by group node: every radio joins its group's
    /// leader so GTK4 always draws circular radio indicators even across separate option rows.
    radios: HashMap<NodeId, gtk4::CheckButton>,
    made: Vec<PeerRecord>,
    /// The widgets owners built for nodes ([`Self::adopt`]), until the peer of the node takes one.
    adopted: HashMap<NodeId, Adoption>,
    /// The boxes owners built for the end of a header ([`Self::adopt_header_end`]).
    ends: HashMap<NodeId, gtk4::Box>,
    /// The widget of every peer made, by node.
    widgets: HashMap<NodeId, gtk4::Widget>,
    /// The native control of every peer made, by node: the widget inside the row that holds it.
    controls: HashMap<NodeId, gtk4::Widget>,
    /// The surfaces whose default button the core names, by that button, until it is built.
    defaults: HashMap<NodeId, WeakRef<gtk4::Widget>>,
    /// The title of every titled row, by node: it names the control of the row.
    titles: HashMap<NodeId, WeakRef<gtk4::Label>>,
    /// The controls described by notes whose widgets are not all built yet, with the notes'
    /// ids: the tree declares the relation once, in whatever order it lists control and note.
    described: Vec<(gtk4::Widget, Vec<NodeId>)>,
    /// Notes a look speaks through its own row: the row says their text itself (its accessible
    /// description), so no control waits for their widgets and no relation names them.
    carried: HashSet<NodeId>,
    /// Where every control peer reports what the user did.
    sink: EventSink,
    /// Shared with every peer: set while a peer writes a value the tree holds.
    quiet: Rc<Cell<bool>>,
    /// The value each control node last showed or reported, by node: GLib may deliver the
    /// signal of a value the tree wrote after `quiet` is reset, and it must not echo back.
    guards: RefCell<HashMap<NodeId, ValueGuard>>,
    /// The window of the HUD node, once made: the facade shows and hides it through it.
    hud: Option<Rc<HudWindow>>,
    /// The kind and the parent of every peer made, by node: what the caption and the shape of a
    /// child depend on.
    placed: HashMap<NodeId, (NodeKind, Option<NodeId>)>,
    /// The monitor map of every topology group made, by node: its monitor chips are drawn at
    /// the size the core gives each monitor ([`MonitorRect::node_size`]).
    topologies: HashMap<NodeId, tessera_ui::toolkit::component::MonitorTopology>,
    /// What each preview draws, by node, with its widget: the tree carries the picture, the
    /// resolved node does not ([`Self::show_miniatures`]).
    miniatures: RefCell<HashMap<NodeId, Shown>>,
    /// The boards made, by node: the core's rule for how many cards a line holds reads their
    /// node, which the resolved node does not carry ([`Self::show_miniatures`]).
    boards: RefCell<HashMap<NodeId, Boarded>>,
    /// The grids by node, whose columns follow the core's measure of their cards.
    grids: RefCell<HashMap<NodeId, Gridded>>,
    /// The last tree realized while a grid had no window yet, measured once mounted.
    pending_grids: RefCell<Option<Tree>>,
    /// The groups of widgets that share an extent, as the last tree declared them
    /// ([`Self::share_extents`]): each with its mode, and whether the compact form stacks its
    /// widgets, which then share nothing.
    shared: RefCell<Vec<(gtk4::SizeGroup, gtk4::SizeGroupMode, bool)>>,
    /// The "Move to..." pop-ups of the window rows, as the last tree declared them: a window
    /// dropped on an area card is the choice of that area in its pop-up.
    moves: Rc<RefCell<Vec<TreeNode>>>,
    /// Whether the window is in its compact form ([`Self::set_compact`]).
    compact: Cell<bool>,
    /// The pictures made, to move them to the form of the window.
    pictures: RefCell<Vec<WeakPicture>>,
    /// The title-and-control lines made, to stack them in the compact form.
    lines: RefCell<Vec<WeakRef<gtk4::Box>>>,
    /// The sliders made, to give them the width the form of the window asks for.
    knobs: RefCell<Vec<WeakRef<gtk4::Scale>>>,
    /// The frame of every titled group of rows ([`Self::with_group_frame`]).
    group_frame: fn(Option<HeadingLevel>) -> GroupFrame,
    /// The table of the look that draws the window ([`Self::with_table`]).
    table: LookTable,
    design: tessera_ui::Design,
}

impl GtkFactory {
    /// A factory of the application `app`, speaking with `localizer`, whose control peers
    /// report the user's input through `sink`. The toolkit is already initialised. An
    /// application that is not registered yet is registered first: GTK takes a window only
    /// after the `startup` of its application.
    pub fn new(app: &gtk4::Application, localizer: Rc<Localizer>, sink: EventSink) -> Self {
        if !app.is_registered() {
            let _ = app.register(None::<&gtk4::gio::Cancellable>);
        }
        Self {
            app: app.clone(),
            localizer,
            registry: Registry::default(),
            style: Style::install(),
            radios: HashMap::new(),
            made: Vec::new(),
            adopted: HashMap::new(),
            topologies: HashMap::new(),
            ends: HashMap::new(),
            widgets: HashMap::new(),
            controls: HashMap::new(),
            defaults: HashMap::new(),
            titles: HashMap::new(),
            described: Vec::new(),
            carried: HashSet::new(),
            sink,
            quiet: Rc::new(Cell::new(false)),
            guards: RefCell::new(HashMap::new()),
            placed: HashMap::new(),
            miniatures: RefCell::new(HashMap::new()),
            boards: RefCell::new(HashMap::new()),
            grids: RefCell::new(HashMap::new()),
            pending_grids: RefCell::new(None),
            shared: RefCell::new(Vec::new()),
            moves: Rc::default(),
            compact: Cell::new(false),
            pictures: RefCell::new(Vec::new()),
            lines: RefCell::new(Vec::new()),
            knobs: RefCell::new(Vec::new()),
            group_frame,
            table: LookTable::default(),
            design: tessera_ui::Design::Gnome,
            hud: None,
        }
    }

    /// Uses the design of the look that supplied the factory.
    #[must_use]
    pub fn with_design(mut self, design: tessera_ui::Design) -> Self {
        self.design = design;
        self
    }

    pub(crate) fn design(&self) -> tessera_ui::Design {
        self.design
    }

    /// Every peer this factory made, in the order it made them.
    pub fn inventory(&self) -> &[PeerRecord] {
        &self.made
    }

    /// Draws every titled group of rows with `frame`: a look gives the frame of its own groups
    /// (a libadwaita preferences group).
    #[must_use]
    pub fn with_group_frame(mut self, frame: fn(Option<HeadingLevel>) -> GroupFrame) -> Self {
        self.group_frame = frame;
        self
    }

    /// Turns the names of the tree into the values of `table`: the look that draws the window
    /// gives its own (libadwaita sizes the sidebar by its own width). The plain table of the
    /// GNOME HIG is the default.
    #[must_use]
    pub fn with_table(mut self, table: impl TranslationTable + 'static) -> Self {
        self.table = LookTable::of(table);
        self
    }

    /// The native widget of the node `id`, once its peer is made: what its parent holds, or
    /// the row in the holder a look's row sits in ([`Self::adopted_control_in_list`]).
    pub fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.widgets.get(id).cloned()
    }

    /// The control the node `id` realizes: the widget inside the row that holds it, when the
    /// row holds one. An anchor names this control, not the row that holds it.
    pub fn control_of(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.controls.get(id).cloned()
    }

    /// The window of the HUD node, once the tree of the HUD is realized.
    pub(crate) fn hud_window(&self) -> Option<Rc<HudWindow>> {
        self.hud.clone()
    }
}

impl ToolkitFactory for GtkFactory {
    type Control = GtkControl;
    type Window = GtkWindow;
    type List = GtkList;
    type Card = GtkCard;
    type Board = GtkBoard;
    type Dialog = GtkDialog;
    type Toast = GtkToast;
    type ShortcutRecorder = GtkRecorder;
    type Search = GtkSearch;
    type Diagram = GtkDiagram;
    type Hud = GtkHudWindow;
    type Tray = SniTrayBackend;
    type Notifier = SystemNotificationBackend;

    fn window(&mut self, node: &ResolvedNode) -> GtkWindow {
        Self::realize_window(self, node)
    }
    fn realized(&self, tree: &tessera_ui::toolkit::component::Tree) {
        self.show_grids(tree);
        self.share_extents(tree);
    }

    fn header(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_header(self, node)
    }

    fn footer(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_footer(self, node)
    }

    fn sidebar(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_sidebar(self, node)
    }

    fn nav_item(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_nav_item(self, node)
    }

    fn search(&mut self, node: &ResolvedNode) -> GtkSearch {
        Self::realize_search(self, node)
    }

    fn page(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_page(self, node)
    }

    fn group(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_group(self, node)
    }

    fn fold(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_fold(self, node)
    }

    fn card(&mut self, node: &ResolvedNode) -> GtkCard {
        Self::realize_card(self, node)
    }

    fn list(&mut self, node: &ResolvedNode) -> GtkList {
        Self::realize_list(self, node)
    }

    fn list_row(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_list_row(self, node)
    }

    fn chip(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_chip(self, node)
    }

    fn diagram(&mut self, node: &ResolvedNode) -> GtkDiagram {
        Self::realize_diagram(self, node)
    }

    fn preview(&mut self, node: &ResolvedNode) -> GtkDiagram {
        Self::realize_preview(self, node)
    }

    fn switch(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_switch(self, node)
    }

    fn choice(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_choice(self, node)
    }

    fn radio(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_radio(self, node)
    }

    fn entry(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_entry(self, node)
    }

    fn color(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_color(self, node)
    }

    fn number(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_number(self, node)
    }

    fn button(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_button(self, node)
    }

    fn menu_button(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_menu_button(self, node)
    }

    fn link(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_link(self, node)
    }

    fn note(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_note(self, node)
    }

    fn field_button(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_field_button(self, node)
    }

    fn feedback(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_feedback(self, node)
    }

    fn info(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_info(self, node)
    }

    fn banner(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_banner(self, node)
    }

    fn table(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_table(self, node)
    }

    fn dialog(&mut self, node: &ResolvedNode) -> GtkDialog {
        Self::realize_dialog(self, node)
    }

    fn question(&mut self, node: &ResolvedNode) -> GtkDialog {
        Self::realize_question(self, node)
    }

    fn sheet(&mut self, node: &ResolvedNode) -> GtkDialog {
        Self::realize_sheet(self, node)
    }

    fn toast(&mut self, node: &ResolvedNode) -> GtkToast {
        Self::realize_toast(self, node)
    }

    fn secondary_surface(&mut self, node: &ResolvedNode) -> GtkDialog {
        Self::realize_secondary_surface(self, node)
    }

    fn hud(&mut self, node: &ResolvedNode) -> GtkHudWindow {
        Self::realize_hud(self, node)
    }

    fn tray_menu(&mut self, node: &ResolvedNode) -> SniTrayBackend {
        Self::realize_tray_menu(self, node)
    }

    fn menu_item(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_menu_item(self, node)
    }

    fn notification(&mut self, node: &ResolvedNode) -> SystemNotificationBackend {
        Self::realize_notification(self, node)
    }

    fn shortcut_recorder(&mut self, node: &ResolvedNode) -> GtkRecorder {
        Self::realize_shortcut_recorder(self, node)
    }

    fn area_board(&mut self, node: &ResolvedNode) -> GtkBoard {
        Self::realize_area_board(self, node)
    }

    fn search_popup(&mut self, node: &ResolvedNode) -> GtkSearch {
        Self::realize_search_popup(self, node)
    }

    fn text_field(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_text_field(self, node)
    }

    fn separator(&mut self, node: &ResolvedNode) -> GtkControl {
        Self::realize_separator(self, node)
    }
}

#[cfg(test)]
mod tests;
