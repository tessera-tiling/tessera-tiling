// SPDX-License-Identifier: GPL-3.0-or-later
//! How the factory lays out what the core declares: windows, headers, the sidebar, pages, groups, grids, boards, cards and rows.

use super::*;

/// Names the control of a row with the id of its control, the anchor the search jump and the
/// accessibility tree find it by. The id travels in the node (`row:<id>`); a header switch
/// carries it the same way.
pub(super) fn name_anchor(node: &ResolvedNode, built: &Built) {
    // The radio of an option is no row: its group carries the anchor (`GtkFactory::radio`).
    if node.kind == NodeKind::Radio
        && node
            .parent
            .as_ref()
            .is_some_and(|option| option.key("option").is_some())
    {
        return;
    }
    if !matches!(
        node.kind,
        NodeKind::Switch
            | NodeKind::Choice
            | NodeKind::Number
            | NodeKind::Color
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Button
            | NodeKind::Link
            | NodeKind::FieldButton
            | NodeKind::Radio
    ) || !matches!(
        built.text,
        TextSink::Row(..)
            | TextSink::Tooltip(_)
            | TextSink::Related(_)
            | TextSink::Button(_)
            | TextSink::Check(_)
            | TextSink::Entry(_)
    ) {
        return;
    }
    if let Some(id) = node.id.key("row") {
        built.control.set_widget_name(id);
    }
}

/// The peer after its first update: the text, the structure and the size of the node.
pub(super) fn finished<P: Peer>(mut peer: P, node: &ResolvedNode) -> P {
    peer.update(node);
    peer
}

pub(super) fn flow(orientation: gtk4::Orientation) -> gtk4::Box {
    gtk4::Box::new(orientation, 0)
}

/// The title of a row over its control in the compact form, beside it otherwise: a title and a
/// control side by side ask for both widths, which a narrow window does not have.
pub(super) fn stack_line(line: &gtk4::Box, compact: bool) {
    line.set_orientation(if compact {
        gtk4::Orientation::Vertical
    } else {
        gtk4::Orientation::Horizontal
    });
}

/// A line of text, wrapped at the width it is given.
pub(super) fn line() -> gtk4::Label {
    gtk4::Label::builder().xalign(0.0).wrap(true).build()
}

/// A title above (or before) the container that holds the children of a node.
pub(super) fn titled(
    orientation: gtk4::Orientation,
    title: &gtk4::Label,
) -> (gtk4::Box, gtk4::Box) {
    let root = gtk4::Box::new(orientation, px(GnomeHig.spacing(Spacing::Tight)));
    let content = flow(gtk4::Orientation::Vertical);
    content.set_hexpand(true);
    root.append(title);
    root.append(&content);
    (root, content)
}

/// A control in a column of values: the width of the value column is the least it takes.
pub(super) fn value_column(control: &impl IsA<gtk4::Widget>) {
    control.set_width_request(px(GnomeHig.metric(Measure::ValueWidth)));
}

pub(super) fn window_of(app: &gtk4::Application) -> (Built, gtk4::Window) {
    let spec = WindowSpec::PREFERENCES;
    let window = gtk4::ApplicationWindow::new(app);
    window.set_icon_name(Some(WINDOW_ICON_NAME));
    window.set_default_size(px(spec.width()), px(spec.height()));
    window.set_height_request(px(spec.min_height()));
    let middle = flow(gtk4::Orientation::Horizontal);
    middle.set_vexpand(true);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&middle));
    window.set_child(Some(&overlay));
    let window: gtk4::Window = window.upcast();
    let shell = Shell {
        window: window.clone(),
        overlay,
        middle,
    };
    let built = Built::new(&window, TextSink::Title(window.clone()))
        .hosting(Slots::Shell(shell), Some(Surface::Window(window.clone())));
    (built, window)
}

/// The title bar: the brand in the middle, what the header holds (the organization switch and
/// its state) packed at the end. The chrome names the window icon and the desktop draws it, so
/// the bar keeps the desktop's button layout without the `icon` button that would paint it twice.
pub(super) fn header_bar() -> Built {
    let bar = gtk4::HeaderBar::new();
    if let Some(layout) = gtk4::Settings::default()
        .and_then(|settings| settings.gtk_decoration_layout())
        .map(|layout| without_icon_button(&layout))
    {
        bar.set_decoration_layout(Some(&layout));
    }
    let title = gtk4::Label::new(None);
    // A long page title ends in an ellipsis instead of widening a compact window.
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    bar.set_title_widget(Some(&title));
    let end = flow(gtk4::Orientation::Horizontal);
    bar.pack_end(&end);
    Built::new(&bar, TextSink::Label(title)).hosting(Slots::Flow(end), None)
}

/// A `gtk-decoration-layout` without its `icon` buttons (`icon,menu:close` becomes `menu:close`).
pub(super) fn without_icon_button(layout: &str) -> String {
    let side = |side: &str| {
        side.split(',')
            .filter(|button| *button != "icon")
            .collect::<Vec<_>>()
            .join(",")
    };
    layout.split(':').map(side).collect::<Vec<_>>().join(":")
}

/// The sidebar: a tinted column that holds the search above the list of the sections, each of
/// which scrolls by its own.
pub(super) fn sidebar(min_width: u32, max_width: u32) -> Built {
    let column = flow(gtk4::Orientation::Vertical);
    // The column grows with its section names from the declared floor up to the core's
    // `sidebar_width` cap (`SidebarMaxPercent`).
    let fixed = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(if min_width == max_width {
            gtk4::PolicyType::External
        } else {
            gtk4::PolicyType::Never
        })
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .min_content_width(px(min_width))
        .max_content_width(px(max_width))
        .vexpand(true)
        .child(&column)
        .build();
    let root = flow(gtk4::Orientation::Vertical);
    root.add_css_class(SIDEBAR_CLASS);
    root.append(&fixed);
    Built::new(&root, TextSink::Name(root.clone().upcast())).hosting(Slots::Flow(column), None)
}

pub(super) fn search_entry() -> Built {
    let entry = gtk4::SearchEntry::new();
    crate::preferences::widgets::common::hold_input_method_while_realized(&entry);
    entry.set_property("width-chars", 0i32);
    entry.set_property(
        "max-width-chars",
        GnomeHig.metric(Measure::SearchEntryChars) as i32,
    );
    Built::new(&entry, TextSink::Search(entry.clone())).hosting(Slots::Anchor(entry.upcast()), None)
}

pub(super) fn results_popover() -> Built {
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .build();
    let popover = gtk4::Popover::builder()
        .autohide(false)
        .child(&list)
        .build();
    Built::new(&popover, TextSink::Name(popover.clone().upcast())).hosting(Slots::Rows(list), None)
}

/// The scroller of a page: its content takes its natural height and the page scrolls past the
/// window. The viewport's default hands the content only its minimum height, which shrinks a
/// scrolling list nested in the page (its minimum is a sliver) to that sliver.
pub(crate) fn page_scroller(content: &impl IsA<gtk4::Widget>) -> gtk4::ScrolledWindow {
    let scrolled = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(false)
        .child(content)
        .build();
    if let Some(viewport) = scrolled.child().and_downcast::<gtk4::Viewport>() {
        viewport.set_vscroll_policy(gtk4::ScrollablePolicy::Natural);
    }
    scrolled
}

/// A page whose column (its padding included) is at most `widest` px wide, in the middle of the
/// scroller when `centered`: inside the scroller, as `AdwClamp` holds a preferences page.
pub(super) fn page(widest: Option<u32>, centered: bool) -> Built {
    let content = flow(gtk4::Orientation::Vertical);
    let scrolled = match widest {
        Some(widest) => {
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            column.append(&content);
            let layout: crate::preferences::pictures::picture::ColumnLayout =
                gtk4::glib::Object::new();
            layout.set_widest(px(widest));
            layout.set_start(!centered);
            column.set_layout_manager(Some(layout));
            page_scroller(&column)
        }
        None => page_scroller(&content),
    };
    Built::new(&scrolled, TextSink::Name(scrolled.clone().upcast()))
        .hosting(Slots::Flow(content), None)
}

/// The frame of a titled group of rows: what the parent holds, the heading over it (its text is
/// the title of the group) and the list its rows go into. A look draws its own through
/// [`GtkFactory::with_group_frame`].
pub struct GroupFrame {
    pub root: gtk4::Widget,
    pub heading: gtk4::Label,
    pub rows: gtk4::ListBox,
}

/// The plain frame of a group: the heading over a framed list.
pub(super) fn group_frame(heading_level: Option<HeadingLevel>) -> GroupFrame {
    let heading = heading_level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    let rows = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .focusable(false)
        .build();
    let frame = gtk4::Frame::new(None);
    frame.add_css_class("tessera-group-frame");
    frame.set_child(Some(&rows));
    let root = gtk4::Box::new(
        gtk4::Orientation::Vertical,
        px(GnomeHig.spacing(Spacing::Tight)),
    );
    root.append(&heading);
    root.append(&frame);
    GroupFrame {
        root: root.upcast(),
        heading,
        rows,
    }
}

/// A fold: a flat header (the title, its note at the right, and a chevron) over the body it hides while
/// the fold is closed.
pub(super) fn fold_of(heading_level: Option<HeadingLevel>) -> Built {
    // The title of the fold is the heading of the section it opens: a reader navigates by it.
    let title = heading_level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    title.set_hexpand(true);
    let summary = gtk4::Label::builder().xalign(1.0).wrap(true).build();
    summary.add_css_class("dim-label");
    let texts = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
    texts.set_hexpand(true);
    texts.append(&title);
    texts.append(&summary);
    let arrow = gtk4::Image::from_icon_name("pan-down-symbolic");
    let line = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
    line.set_valign(gtk4::Align::Center);
    line.append(&texts);
    line.append(&arrow);
    let toggle = gtk4::ToggleButton::builder().child(&line).build();
    toggle.add_css_class("flat");
    toggle.add_css_class("tessera-fold");
    toggle.set_vexpand(true);
    let body = flow(gtk4::Orientation::Vertical);
    body.add_css_class(common::FOLD_BODY_CLASS);
    body.set_visible(false);
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    root.add_css_class("tessera-fold-card");
    root.append(&toggle);
    root.append(&body);
    let parts = FoldParts {
        title,
        summary,
        toggle: toggle.clone(),
        body: body.clone(),
        arrow,
    };
    Built::new(&root, TextSink::Fold(parts))
        .controlled_by(&toggle)
        .hosting(Slots::Flow(body), None)
}

/// A group with no frame of its own: a box of its children; its text only names it.
pub(super) fn bare_group() -> Built {
    let content = flow(gtk4::Orientation::Vertical);
    Built::new(&content, TextSink::Name(content.clone().upcast()))
        .hosting(Slots::Flow(content.clone()), None)
}

/// A bare group that declares a heading and a name shows that name as the heading: the card of an
/// area, whose name sits before its "you are here" mark (`.nm` of `area_card`), keeps the name of
/// the group it names for assistive tech.
///
/// The name stands outside the flow the host fills, so the children of the group keep their order;
/// it asks its own width, and the mark of the card the user is on takes the rest of the line (at its
/// end) or the next line when the name does not leave its least width.
pub(super) fn bare_group_with_name(
    heading: Option<HeadingLevel>,
    text: Option<&str>,
    along: bool,
) -> Built {
    let Some((level, text)) = heading.zip(text.filter(|text| !text.is_empty())) else {
        return bare_group();
    };
    let root = flow(gtk4::Orientation::Horizontal);
    let content = flow(gtk4::Orientation::Vertical);
    let label = common::heading(text, level);
    // The name asks its own width and the mark, which grows to the line's end, asks its least:
    // when both do not fit one line, the mark drops to the next instead of squeezing the name.
    // The lines are an inner row, as for a wrapping rule row: the box the generic path gives
    // an orientation and a gap keeps its own box layout.
    let head = if along {
        let head = flow(gtk4::Orientation::Horizontal);
        super::super::inline_flow::InlineFlow::apply_row(&head);
        head.add_css_class(super::super::inline_flow::FLOWING);
        head.set_hexpand(true);
        root.append(&head);
        head
    } else {
        root.clone()
    };
    content.set_hexpand(true);
    head.append(&label);
    head.append(&content);
    name_control(&root, text);
    Built::new(&root, TextSink::Label(label)).hosting(Slots::Flow(content.clone()), None)
}

/// A bare group that runs along a line: its children wrap onto the next line as the page narrows.
pub(super) fn wrapping_group() -> Built {
    let wrap = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .focusable(false)
        // A flow wider than its children would spread them over the line.
        .halign(gtk4::Align::Start)
        .build();
    super::super::inline_flow::InlineFlow::apply(&wrap);
    Built::new(&wrap, TextSink::Name(wrap.clone().upcast())).hosting(Slots::Wrap(wrap), None)
}
