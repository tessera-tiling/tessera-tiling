// SPDX-License-Identifier: GPL-3.0-or-later
//! Grids, boards, cards and rows: how the factory lays out the groups the core declares in columns, the area board, and the rows with their drag, drop and press handlers.

use crate::peers::factory::*;

/// Keeps on a grid line the cards the core's column rule
/// ([`tessera_ui::toolkit::layout::grid_columns`]) fits in the width of the grid, each column at
/// least `track` px, the core's measure of the cards
/// ([`tessera_ui::toolkit::layout::grid_track`]): a narrow dialog reflows to fewer columns
/// instead of scrolling sideways. Until the cards are measured (`track` is 0) the column is the
/// named `least`.
pub(in crate::peers) fn lay_out_grid(wrap: &gtk4::FlowBox, least: Measure, track: u32, max: u32) {
    // Before the grid is allocated, the room of its scrolled page stands for its width.
    let room = match wrap.width() {
        0 => scroll_room(wrap.upcast_ref()),
        width => width,
    };
    // Before the viewport is allocated there is no room to read: keep the core's columns, so
    // the first frame does not stack the cards in one column and reflow.
    let Ok(room) = u32::try_from(room) else {
        return;
    };
    if room == 0 {
        return;
    }
    let minimum = if track == 0 {
        GnomeHig.metric(least)
    } else {
        track
    };
    let mut cards = 0;
    let mut child = wrap.first_child();
    while let Some(next) = child {
        cards += 1;
        child = next.next_sibling();
    }
    wrap.set_max_children_per_line(tessera_ui::toolkit::layout::grid_columns(
        room,
        wrap.column_spacing(),
        minimum,
        max,
        cards,
    ));
}

/// The columns of a grid group: its cards share each line, as many as fit and at most
/// `columns`, with the heading over them when the group has a title. Also gives the flow box
/// and the cell of the least column width its host lays it out by.
pub(super) fn grid_group(
    least: Measure,
    columns: u32,
    heading_level: Option<Option<HeadingLevel>>,
) -> (Built, gtk4::FlowBox, Rc<Cell<u32>>) {
    let wrap = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .orientation(gtk4::Orientation::Horizontal)
        .focusable(false)
        .homogeneous(true)
        .min_children_per_line(1)
        .max_children_per_line(columns)
        .css_classes([BOARD_CLASS])
        .build();
    let Some(level) = heading_level else {
        let built = Built::new(&wrap, TextSink::Name(wrap.clone().upcast()))
            .hosting(Slots::Wrap(wrap.clone()), None);
        return reflowing(built, wrap, least, columns);
    };
    let heading = level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    let root = gtk4::Box::new(
        gtk4::Orientation::Vertical,
        px(GnomeHig.spacing(Spacing::Tight)),
    );
    root.append(&heading);
    root.append(&wrap);
    wrap.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
        heading.upcast_ref()
    ])]);
    let built = Built::new(&root, TextSink::Label(heading))
        .controlled_by(&wrap)
        .hosting(Slots::Wrap(wrap.clone()), None);
    reflowing(built, wrap, least, columns)
}

/// Lays the grid `wrap` of `built` out again whenever its cards or its room change.
fn reflowing(
    built: Built,
    wrap: gtk4::FlowBox,
    least: Measure,
    columns: u32,
) -> (Built, gtk4::FlowBox, Rc<Cell<u32>>) {
    let track = Rc::clone(&built.host.as_ref().expect("a grid hosts its cards").track);
    // The line reflows with the room it is given: the first read when the grid is mapped,
    // then every change of its allocation.
    {
        // The cards arrive after the grid is mapped: lay the line out again for their minima.
        let wrap = wrap.downgrade();
        let track = Rc::clone(&track);
        wrap.upgrade()
            .expect("the grid is built")
            .observe_children()
            .connect_items_changed(move |_, _, _, _| {
                if let Some(wrap) = wrap.upgrade() {
                    lay_out_grid(&wrap, least, track.get(), columns);
                }
            });
    }
    // A viewport notification can precede allocation of its child, or
    // never fire when only the grid changes width. Read the grid after layout.
    let handler = Rc::new(RefCell::new(None));
    let mapped = Rc::clone(&track);
    let active = Rc::clone(&handler);
    wrap.connect_map(move |wrap| {
        lay_out_grid(wrap, least, mapped.get(), columns);
        if let Some(clock) = wrap.frame_clock() {
            let wrap = wrap.downgrade();
            let track = Rc::clone(&mapped);
            let previous = Cell::new(0);
            let id = clock.connect_layout(move |_| {
                if let Some(wrap) = wrap.upgrade()
                    && previous.replace(wrap.width()) != wrap.width()
                {
                    lay_out_grid(&wrap, least, track.get(), columns);
                }
            });
            active.replace(Some((clock, id)));
        }
    });
    wrap.connect_unmap(move |_| {
        if let Some((clock, id)) = handler.take() {
            clock.disconnect(id);
        }
    });
    (built, wrap, track)
}

/// A titled group a card holds: the heading over its lines, with no frame of its own.
pub(super) fn titled_card_group(heading_level: Option<HeadingLevel>) -> Built {
    let heading = heading_level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    heading.set_halign(gtk4::Align::Start);
    heading.set_xalign(0.0);
    let content = flow(gtk4::Orientation::Vertical);
    let root = gtk4::Box::new(
        gtk4::Orientation::Vertical,
        px(GnomeHig.spacing(Spacing::Tight)),
    );
    root.append(&heading);
    root.append(&content);
    content.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
        heading.upcast_ref()
    ])]);
    Built::new(&root, TextSink::Label(heading)).hosting(Slots::Flow(content), None)
}

/// The heading of a part of a form: small, bold and dim, as `.editor h4`.
pub(super) fn form_heading(built: &Built) {
    if let TextSink::Label(heading) = &built.text {
        heading.add_css_class("caption-heading");
        heading.add_css_class("dim-label");
    }
}

/// A wrapping group with a title: the heading over the flow it names.
pub(super) fn titled_wrapping_group(heading_level: Option<HeadingLevel>) -> Built {
    let heading = heading_level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    let wrap = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .focusable(false)
        // A flow wider than its children would spread them over the line.
        .halign(gtk4::Align::Start)
        .build();
    super::super::inline_flow::InlineFlow::apply(&wrap);
    heading.set_halign(gtk4::Align::Start);
    heading.set_xalign(0.0);
    let root = gtk4::Box::new(
        gtk4::Orientation::Vertical,
        px(GnomeHig.spacing(Spacing::Tight)),
    );
    root.append(&heading);
    root.append(&wrap);
    wrap.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
        heading.upcast_ref()
    ])]);
    Built::new(&root, TextSink::Label(heading))
        .controlled_by(&wrap)
        .hosting(Slots::Wrap(wrap), None)
}

/// The width of the scrollable page that holds `wrap`: the room the board has. The board's own
/// allocation grows with what its cards ask for, so it is never the room.
pub(super) fn scroll_room(wrap: &gtk4::Widget) -> i32 {
    scrolled_page(wrap).map_or_else(|| wrap.width(), |scrolled| scrolled.width())
}

/// The scrollable page that holds `wrap`.
pub(super) fn scrolled_page(wrap: &gtk4::Widget) -> Option<gtk4::ScrolledWindow> {
    let mut above = wrap.parent();
    while let Some(parent) = above {
        if let Ok(scrolled) = parent.clone().downcast::<gtk4::ScrolledWindow>() {
            return Some(scrolled);
        }
        above = parent.parent();
    }
    None
}

/// Reads the core's [`board_layout_of`] for the page `wrap` sits on and keeps exactly that many
/// cards on a line, each at least as wide as the rule says.
pub(super) fn lay_out_board(wrap: &gtk4::FlowBox, read: &RefCell<Option<BoardRead>>) {
    let (columns, floor) = {
        let read = read.borrow();
        if let Some(read) = read.as_ref() {
            let width = u32::try_from(scroll_room(wrap.upcast_ref()).max(0)).unwrap_or(u32::MAX);
            let page = WindowSpec::PREFERENCES.viewport(Size {
                width,
                height: UNMEASURED_HEIGHT,
            });
            let board = board_layout_of_scaled(&read.node, page, text_scale_percent());
            (
                u32::try_from(board.columns).unwrap_or(u32::MAX),
                u32::try_from(board.least_columns).unwrap_or(u32::MAX),
            )
        } else {
            let width = u32::try_from(scroll_room(wrap.upcast_ref()).max(0)).unwrap_or(u32::MAX);
            let cols = tessera_ui::toolkit::event::reorder::unmeasured_board_columns(width);
            (cols, cols)
        }
    };
    wrap.set_min_children_per_line(floor);
    wrap.set_max_children_per_line(columns);
}

/// The board of cards: the cards share each line as the core's [`board_layout_of`] says — how many
/// of them a line holds and how narrow a card may be.
pub(super) fn board(read: &Rc<RefCell<Option<BoardRead>>>) -> (Built, gtk4::FlowBox) {
    let wrap = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(tessera_ui::toolkit::event::reorder::INITIAL_BOARD_COLUMNS)
        .max_children_per_line(tessera_ui::toolkit::event::reorder::INITIAL_BOARD_COLUMNS)
        .column_spacing(GnomeHig.spacing(Spacing::Related))
        .row_spacing(GnomeHig.spacing(Spacing::Related))
        .build();
    wrap.add_css_class(BOARD_CLASS);
    // The core decides how many cards a line holds.
    // The rule follows the width of the window: the first read when the board is mapped, then
    // every change of the surface's width (`chrome` reads the same signal).
    wrap.connect_map({
        let read = Rc::clone(read);
        move |wrap| {
            lay_out_board(wrap, &read);
            // The page has no width when the board is mapped: the rule is read again when the
            // page learns the one it has.
            if let Some(scrolled) = scrolled_page(wrap.upcast_ref()) {
                let (wrap, read) = (wrap.downgrade(), Rc::clone(&read));
                scrolled.hadjustment().connect_page_size_notify(move |_| {
                    if let Some(wrap) = wrap.upgrade() {
                        lay_out_board(&wrap, &read);
                    }
                });
            }
            let Some(surface) = wrap
                .root()
                .and_then(|root| root.downcast::<gtk4::Window>().ok())
                .and_then(|window| window.surface())
            else {
                return;
            };
            let (wrap, read) = (wrap.downgrade(), Rc::clone(&read));
            surface.connect_width_notify(move |surface| {
                // The surface learns the new width before GTK lays the children out again, so the
                // window is allocated here and the rule then reads the room the resize gives the
                // page. A window with no height yet has nothing to allocate: the call would hand
                // its content a negative one.
                if let Some(window) = wrap
                    .upgrade()
                    .and_then(|wrap| wrap.root())
                    .and_then(|root| root.downcast::<gtk4::Window>().ok())
                    .filter(|window| window.height() > 0)
                {
                    window.allocate(surface.width(), window.height(), -1, None);
                }
                if let Some(wrap) = wrap.upgrade() {
                    lay_out_board(&wrap, &read);
                }
            });
        }
    });
    let root = flow(gtk4::Orientation::Vertical);
    root.add_css_class(BOARD_CLASS);
    root.set_accessible_role(gtk4::AccessibleRole::Group);
    root.append(&wrap);
    // The board is named, not its list of cards: the name is the root's, which is the group
    // a reader enters.
    let built = Built::new(&root, TextSink::Name(root.clone().upcast()))
        .hosting(Slots::Wrap(wrap.clone()), None);
    (built, wrap)
}

/// A card the user presses: a focusable box, named by its text, whose content is its children.
/// the card is one drawn node, so its children sit in the card itself,
/// never in a native list.
/// `pressed`: the role of a card the user presses; `None` for a card that only holds.
pub(super) fn card(pressed: Option<gtk4::AccessibleRole>) -> Built {
    let root = gtk4::glib::Object::builder::<super::super::card_box::CardBox>()
        .property("focusable", pressed.is_some())
        .property(
            "accessible-role",
            pressed.unwrap_or(gtk4::AccessibleRole::Group),
        )
        .property("valign", gtk4::Align::Fill)
        .build()
        .upcast::<gtk4::Box>();
    root.add_css_class(CARD_CLASS);
    let content = flow(gtk4::Orientation::Vertical);
    content.set_hexpand(true);
    root.append(&content);
    Built::new(&root, TextSink::Name(root.clone().upcast())).hosting(Slots::Flow(content), None)
}

/// A row: the title and its controls on one line, and under the line what the row says about
/// its control (the refusal of a value).
pub(super) fn list_row() -> Built {
    let title = line();
    title.set_visible(false);
    title.set_hexpand(true);
    let under = flow(gtk4::Orientation::Vertical);
    under.set_spacing(px(GnomeHig.spacing(Spacing::RowDescription)));
    let texts = flow(gtk4::Orientation::Vertical);
    texts.set_hexpand(true);
    // The note stands the core's row-description gap under the title.
    texts.set_spacing(px(GnomeHig.spacing(Spacing::RowDescription)));
    texts.append(&title);
    texts.append(&under);
    texts.set_valign(gtk4::Align::Center);
    // The host sets the gap after the texts from the node on each layout pass (`Host::lay_out`).
    let line_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    let content = flow(gtk4::Orientation::Vertical);
    // The control sits at the end of the row; the title takes the room left.
    content.set_hexpand(false);
    content.set_halign(gtk4::Align::End);
    content.set_valign(gtk4::Align::Center);
    line_box.append(&texts);
    line_box.append(&content);
    line_box.set_vexpand(true);
    let below = flow(gtk4::Orientation::Vertical);
    let root = flow(gtk4::Orientation::Vertical);
    root.append(&line_box);
    root.append(&below);
    Built::new(
        &root,
        TextSink::Titled(title.clone(), root.clone().upcast()),
    )
    .hosting(
        Slots::Row {
            line: line_box,
            flow: content,
            below,
            under,
        },
        None,
    )
}

/// A row whose children are the whole line (`.win-row`): the check box, the icon, the names and
/// the controls run across it from its start. The row holds no title
/// of its own, so no column waits for one; an outer box holds the line so the list's arrangement
/// keeps the row aligned at the start and leaves the line's drawn padding intact.
pub(super) fn window_row() -> Built {
    let root = flow(gtk4::Orientation::Horizontal);
    let line = flow(gtk4::Orientation::Horizontal);
    line.set_hexpand(true);
    root.append(&line);
    Built::new(&root, TextSink::Kept).hosting(Slots::Flow(line), None)
}

/// A row of the layout cycle: a focusable, clickable `GtkListBoxRow` holding the row content so
/// `focus_return` lands on the row itself instead of an unfocusable inner box.
pub(super) fn cycle_row() -> Built {
    let inner = window_row();
    let row = gtk4::ListBoxRow::builder()
        .activatable(false)
        .selectable(false)
        .focusable(true)
        // `.cycle-row` is as tall as its picture: the list's spare height is not the row's.
        .vexpand(false)
        .child(&inner.root)
        .css_classes([ROW_CLASS, "tessera-cycle-row"])
        .build();
    let mut built = Built::new(&row, TextSink::Name(row.clone().upcast()));
    built.host = inner.host;
    built
}

/// Lets the row of a window be dragged by what the core names it with.
pub(super) fn attach_drag(root: &gtk4::Widget, dragged: String) {
    let source = gtk4::DragSource::builder()
        .actions(gtk4::gdk::DragAction::MOVE)
        .build();
    source.connect_prepare(move |_, _, _| {
        Some(gtk4::gdk::ContentProvider::for_value(&dragged.to_value()))
    });
    root.add_controller(source);
}

/// Lets the area card `card` take a dropped window: the drop is sent as the edit the core
/// makes of it, or ignored when the core makes none.
pub(super) fn attach_drop(
    root: &gtk4::Widget,
    card: NodeId,
    moves: Rc<RefCell<Vec<TreeNode>>>,
    sink: EventSink,
) {
    let target = gtk4::DropTarget::new(String::static_type(), gtk4::gdk::DragAction::MOVE);
    target.connect_drop(move |_, value, _, _| {
        let Some((node, input)) = value
            .get::<String>()
            .ok()
            .and_then(|text| drop_edit(&text, &card, moves.borrow().iter()))
        else {
            return false;
        };
        sink(UiEvent::Control { node, input });
        true
    });
    root.add_controller(target);
}

/// The class of a cycle row whose top edge shows where a dragged row lands.
pub(super) const DROP_ABOVE: &str = "tessera-drop-above";
/// The class of a cycle row whose bottom edge shows where a dragged row lands.
pub(super) const DROP_BELOW: &str = "tessera-drop-below";

type DraggedRow = NodeId;

/// Marks the edge of `row` where `dragged` lands when dropped on it: the top edge of a row
/// before the dragged one, the bottom edge of a row after it, none on the dragged row itself.
pub(super) fn mark_drop(row: &gtk4::Widget, dragged: &gtk4::Widget) {
    row.remove_css_class(DROP_ABOVE);
    row.remove_css_class(DROP_BELOW);
    use tessera_ui::toolkit::event::reorder::{DropEdge, sibling_drop_edge};
    match sibling_drop_edge(row == dragged, || {
        std::iter::successors(row.next_sibling(), gtk4::Widget::next_sibling)
            .any(|next| next == *dragged)
    }) {
        Some(DropEdge::Top) => row.add_css_class(DROP_ABOVE),
        Some(DropEdge::Bottom) => row.add_css_class(DROP_BELOW),
        None => {}
    }
}

thread_local! {
    /// The cycle row drag in progress: an Escape during it ends the drag, not the window, and
    /// a row takes a drop only while it is set.
    static DRAGGING: RefCell<WeakRef<gtk4::DragSource>> = RefCell::default();
    /// The widget of the dragged cycle row, known before a drop target loads the carried value.
    static DRAGGED: RefCell<WeakRef<gtk4::Widget>> = RefCell::default();
}

/// Ends the cycle row drag in progress as cancelled. `false` when no row is dragged.
pub(crate) fn cancel_row_drag() -> bool {
    let Some(source) = DRAGGING.take().upgrade() else {
        return false;
    };
    source.drag_cancel();
    true
}

/// Lets the cycle row `node` be dragged onto another row of its list and take one: the row under
/// the pointer marks where the dragged row lands ([`mark_drop`]), a drop on another row is sent
/// as `UiEvent::Drop`, and leaving, dropping or cancelling (Escape, no target) clears the mark.
pub(super) fn attach_reorder(root: &gtk4::Widget, node: NodeId, sink: EventSink) {
    let source = gtk4::DragSource::builder()
        .actions(gtk4::gdk::DragAction::MOVE)
        .build();
    let carried = gtk4::glib::BoxedAnyObject::new::<DraggedRow>(node.clone());
    let widget = root.downgrade();
    source.connect_prepare(move |source, _, _| {
        DRAGGING.set(source.downgrade());
        DRAGGED.set(widget.clone());
        Some(gtk4::gdk::ContentProvider::for_value(&carried.to_value()))
    });
    source.connect_drag_begin({
        let root = root.downgrade();
        move |source, _| {
            let icon = gtk4::WidgetPaintable::new(root.upgrade().as_ref());
            source.set_icon(Some(&icon), 0, 0);
        }
    });
    source.connect_drag_end({
        let root = root.downgrade();
        move |_, _, _| {
            DRAGGING.take();
            DRAGGED.take();
            let first = root.upgrade().and_then(|row| row.parent()?.first_child());
            for row in std::iter::successors(first, gtk4::Widget::next_sibling) {
                row.remove_css_class(DROP_ABOVE);
                row.remove_css_class(DROP_BELOW);
            }
        }
    });
    root.add_controller(source);

    let target = gtk4::DropTarget::new(
        gtk4::glib::BoxedAnyObject::static_type(),
        gtk4::gdk::DragAction::MOVE,
    );
    target.set_preload(true);
    let row = root.downgrade();
    target.connect_motion({
        let row = row.clone();
        move |_, _, _| {
            if let (Some(row), Some(dragged)) =
                (row.upgrade(), DRAGGED.with_borrow(WeakRef::upgrade))
            {
                mark_drop(&row, &dragged);
            }
            gtk4::gdk::DragAction::MOVE
        }
    });
    target.connect_leave({
        let row = row.clone();
        move |_| {
            if let Some(row) = row.upgrade() {
                row.remove_css_class(DROP_ABOVE);
                row.remove_css_class(DROP_BELOW);
            }
        }
    });
    target.connect_drop(move |_, value, _, _| {
        if let Some(row) = row.upgrade() {
            row.remove_css_class(DROP_ABOVE);
            row.remove_css_class(DROP_BELOW);
        }
        let Ok(carried) = value.get::<gtk4::glib::BoxedAnyObject>() else {
            return false;
        };
        let dragged = carried.borrow::<DraggedRow>().clone();
        // A cancelled drag still drops on X11: `drag_cancel` ends only the source side.
        if !tessera_ui::toolkit::event::reorder::accepts_layout_drop(
            dragged == node,
            DRAGGING.with_borrow(|source| source.upgrade().is_some()),
        ) {
            return false;
        }
        sink(UiEvent::Drop {
            node: dragged,
            onto: node.clone(),
        });
        true
    });
    root.add_controller(target);
}

pub(super) fn attach_press(root: &gtk4::Widget, send: Rc<dyn Fn(Edit)>) {
    let click = gtk4::GestureClick::new();
    click.connect_released({
        let send = Rc::clone(&send);
        move |_, _, _, _| send(Edit::Press)
    });
    root.add_controller(click);
    // Enter and space act on the node when it holds the focus itself, not a control inside.
    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed({
        let root = root.downgrade();
        move |_, key, _, _| {
            let focused = root.upgrade().is_some_and(|root| root.is_focus());
            use tessera_ui::preferences::chord::NamedKey;
            use tessera_ui::toolkit::event::reorder::activates_focused_row;
            let key = match key {
                gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter => Some(NamedKey::Return),
                gtk4::gdk::Key::space => Some(NamedKey::Space),
                _ => None,
            };
            if key.is_some_and(|key| activates_focused_row(focused, key)) {
                send(Edit::Press);
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        }
    });
    root.add_controller(keys);
}

pub(super) fn rows(selection: gtk4::SelectionMode) -> Built {
    // A list nobody selects from has no focus of its own: its rows and their controls are the
    // stops, and an empty one would keep the focus Tab hands it.
    let list = gtk4::ListBox::builder()
        .selection_mode(selection)
        .focusable(selection != gtk4::SelectionMode::None)
        .build();
    Built::new(&list, TextSink::Name(list.clone().upcast()))
        .hosting(Slots::Rows(list.clone()), None)
}
