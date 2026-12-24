// SPDX-License-Identifier: GPL-3.0-or-later
//! The widgets the factory builds beside the containers: chips, buttons, text lines, banners, owned and question windows, alignment, sheets, toasts and sizes.

use super::*;

pub(super) fn chip() -> Built {
    let chip = gtk4::ToggleButton::new();
    chip.add_css_class(CHIP_CLASS);
    Built::new(&chip, TextSink::Toggle(chip.clone()))
}

/// The longest button label that never breaks: half of the narrow window at most.
const ONE_LINE_CHARS: usize = 24;

pub(super) fn button(link: bool, disclosure: bool) -> Built {
    let button = gtk4::Button::new();
    if link {
        if disclosure {
            button.add_css_class("tessera-disclosure-button");
        } else {
            button.add_css_class("link");
        }
        // The caption, then the arrow that says the button leads elsewhere.
        let content = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
        content.append(&gtk4::Label::new(None));
        // Drawn: the XFCE icon themes ship `pan-end-symbolic` as a filled triangle, not a chevron.
        content.append(&stroked_glyph(&[&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]]));
        button.set_child(Some(&content));
    } else {
        // The label GTK makes inside a button never wraps, so a long text sets the button's
        // minimum width. Let a long one break at a word, or inside one when a word is too long.
        // A short one keeps its line, and its row takes the room from the text beside it
        // (`.btn { white-space: nowrap }`, `.ctl { flex: none }`).
        button.connect_notify_local(Some("label"), |button, _| {
            if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                label.set_wrap(label.text().chars().count() > ONE_LINE_CHARS);
                label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                // A row taller than one line asks for the width that fits its height: the label
                // answers with its one line, so only a lack of room wraps it (`white-space: nowrap`).
                label.set_natural_wrap_mode(gtk4::NaturalWrapMode::None);
            }
        });
    }
    Built::new(&button, TextSink::Button(button.clone()))
}

/// A text the core caps at one line stays on it and ends in an ellipsis.
pub(super) fn limit_lines(label: &gtk4::Label, node: &ResolvedNode) {
    if child(node).lines.is_some_and(|lines| lines.get() == 1) {
        label.set_wrap(false);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    }
}

pub(super) fn secondary_line() -> gtk4::Label {
    let label = common::note("");
    label.add_css_class(SECONDARY_CLASS);
    label
}

pub(super) fn feedback_line() -> Built {
    let label = gtk4::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk4::AccessibleRole::Status)
        .build();
    Built::new(&label, TextSink::Label(label.clone()))
}

/// A band that says what happened: its own text on top, and under it the lines and the action
/// the tree gives it, in the order it lists them.
pub(super) fn banner_strip(node: &ResolvedNode) -> Built {
    let root = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
    root.add_css_class("tessera-banner");
    if let Some(glyph) = banner_glyph(node.symbol) {
        glyph.set_valign(if container(node).axis == Axis::Horizontal {
            gtk4::Align::Center
        } else {
            gtk4::Align::Start
        });
        glyph.add_css_class("tessera-notice-icon");
        root.append(&glyph);
    }
    let label = line();
    label.set_visible(node.text.as_deref().is_some_and(|t| !t.is_empty()));
    let (body, content) = titled(gtk4::Orientation::Vertical, &label);
    // The caption under the title stands the help gap under it (the help gap of the theme).
    body.set_spacing(px(GnomeHig.spacing(Spacing::Help)));
    body.set_hexpand(true);
    content.add_css_class(super::super::BANNER_BODY_CLASS);
    root.append(&body);
    Built::new(&root, TextSink::Label(label)).hosting(Slots::Flow(content), None)
}

/// The factory calls update on creation too. Keep the label, image and body in place.
pub(in crate::peers) fn update_banner(root: &gtk4::Widget, node: &ResolvedNode) {
    let role = if node.level == Level::Failure {
        gtk4::AccessibleRole::Alert
    } else {
        gtk4::AccessibleRole::Status
    };
    if root.accessible_role() != role {
        root.set_accessible_role(role);
    }
    if let Some(name) = node.accessible_name.as_deref() {
        root.update_property(&[gtk4::accessible::Property::Label(name)]);
    } else {
        root.reset_property(gtk4::AccessibleProperty::Label);
    }
    for (class, active) in [
        ("tessera-status-line", node.look == Look::StatusLine),
        ("tessera-banner-info", node.level == Level::Info),
        ("tessera-banner-success", node.level == Level::Success),
        ("tessera-banner-warning", node.level == Level::Warning),
        (FAILURE_CLASS, node.level == Level::Failure),
    ] {
        if active {
            root.add_css_class(class);
        } else {
            root.remove_css_class(class);
        }
    }
    if let Some(name) = banner_icon_name(node.symbol)
        && let Some(image) = root.first_child().and_downcast::<gtk4::Image>()
        && image.icon_name().as_deref() != Some(name)
    {
        image.set_icon_name(Some(name));
    }
}

/// A window the system keeps over its owner; the owner is the surface that holds the node.
/// It hides when the window it is transient for hides, whoever sets that window (the factory
/// here, or the page that presents it): a modal left open over a hidden window could not be
/// reached.
pub(super) fn owned(
    builder: gtk4::builders::WindowBuilder,
    parent: Option<&Surface>,
) -> gtk4::Window {
    type Hook = Rc<
        RefCell<
            Option<(
                gtk4::glib::WeakRef<gtk4::Window>,
                gtk4::glib::SignalHandlerId,
            )>,
        >,
    >;
    fn unhook(hook: &Hook) {
        if let Some((owner, id)) = hook.take()
            && let Some(owner) = owner.upgrade()
        {
            owner.disconnect(id);
        }
    }
    let window = builder
        .hide_on_close(true)
        .destroy_with_parent(true)
        .build();
    let hook = Hook::default();
    window.connect_transient_for_notify({
        let hook = Rc::clone(&hook);
        move |window| {
            unhook(&hook);
            if let Some(owner) = window.transient_for() {
                let id = owner.connect_hide({
                    let window = window.downgrade();
                    move |_| {
                        // The owner's hide has already unmapped this window, where `close()` does
                        // nothing. Emit the close-request so a question cancels through its state
                        // (a signal emit runs the handlers only), then hide: a window with no
                        // handler must not come back when the owner shows again.
                        if let Some(window) = window.upgrade() {
                            window.emit_by_name::<bool>("close-request", &[]);
                            window.set_visible(false);
                        }
                    }
                });
                *hook.borrow_mut() = Some((owner.downgrade(), id));
            }
        }
    });
    window.connect_destroy(move |_| unhook(&hook));
    crate::preferences::style::dim_owner_while_modal(&window);
    if let Some(Surface::Window(owner)) = parent {
        window.set_transient_for(Some(owner));
    }
    window
}

pub(super) fn owned_window(
    builder: gtk4::builders::WindowBuilder,
    parent: Option<&Surface>,
) -> Built {
    let window = owned(builder, parent);
    let content = flow(gtk4::Orientation::Vertical);
    window.set_child(Some(&content));
    Built::new(&window, TextSink::Title(window.clone()))
        .hosting(Slots::Flow(content), Some(Surface::Window(window)))
        .free()
}

/// A question: an alert whose body is over the line of its buttons, which the node places at
/// one end of it (`LayoutSpec::buttons`).
pub(super) fn question_window(parent: Option<&Surface>, buttons_at: Option<Align>) -> Built {
    let window = owned(
        gtk4::Window::builder().accessible_role(gtk4::AccessibleRole::AlertDialog),
        parent,
    );
    let content = flow(gtk4::Orientation::Vertical);
    let buttons = flow(gtk4::Orientation::Horizontal);
    if let Some(end) = buttons_at {
        buttons.set_halign(native_align(end));
    }
    let page = flow(gtk4::Orientation::Vertical);
    page.append(&content);
    page.append(&buttons);
    window.set_child(Some(&page));
    Built::new(&window, TextSink::Title(window.clone()))
        .hosting(
            Slots::Alert {
                flow: content,
                buttons,
            },
            Some(Surface::Window(window)),
        )
        .free()
}

/// The width of a slider: what it asks for before it fills its row, or the one of a narrow
/// column in the compact form.
pub(super) fn slider_width(table: &impl TranslationTable, compact: bool) -> i32 {
    px(table.metric(if compact {
        Measure::SliderNarrowWidth
    } else {
        Measure::SliderPreferredWidth
    }))
}

/// The native alignment of a declared one.
pub(super) fn native_align(align: Align) -> gtk4::Align {
    match align {
        Align::Start => gtk4::Align::Start,
        Align::Center => gtk4::Align::Center,
        Align::End => gtk4::Align::End,
        Align::Stretch => gtk4::Align::Fill,
    }
}

/// Where the controls of a row sit across its line: as the core's rows declare it.
pub(super) fn row_align() -> gtk4::Align {
    native_align(LayoutSpec::of(NodeKind::ListRow).align)
}

/// Puts an overlay that floats inside its owner's window where its node says: the library
/// decides no side, no centring and no distance.
pub(super) fn anchored(
    widget: &impl IsA<gtk4::Widget>,
    anchor: Option<Anchor>,
    drawn: &DrawnValues,
) {
    match anchor {
        Some(Anchor::Center) => {
            widget.set_halign(gtk4::Align::Center);
            widget.set_valign(gtk4::Align::Center);
        }
        Some(Anchor::TopCenter) => {
            widget.set_halign(gtk4::Align::Center);
            widget.set_valign(gtk4::Align::Start);
        }
        Some(Anchor::BottomCenter(gap)) => {
            widget.set_halign(gtk4::Align::Center);
            widget.set_valign(gtk4::Align::End);
            // A box packs a child that does not expand at its start: only an expanding one is
            // given the room that `End` aligns it in.
            widget.set_vexpand(true);
            widget.set_margin_bottom(px(gap.distance(drawn)));
        }
        None => {}
    }
}

/// Makes `button` the default of `surface`: of the window itself, or for a layer inside a window
/// (a sheet) of the window that holds it while the layer shows.
pub(super) fn make_default(surface: &gtk4::Widget, button: &gtk4::Widget) {
    if let Some(window) = surface.downcast_ref::<gtk4::Window>() {
        window.set_default_widget(Some(button));
        // A window holds no reference on its default and lets go of it only when the button
        // leaves it; a look may move the button elsewhere, so let go of it when it goes.
        let window = window.downgrade();
        button.connect_destroy(move |button| {
            if let Some(window) = window.upgrade()
                && window.default_widget().as_ref() == Some(button)
            {
                window.set_default_widget(gtk4::Widget::NONE);
            }
        });
        return;
    }
    let weak = button.downgrade();
    let follow = move |layer: &gtk4::Widget| {
        let (Some(window), Some(button)) =
            (layer.root().and_downcast::<gtk4::Window>(), weak.upgrade())
        else {
            return;
        };
        // Its own flag: the sheet is open even while the page holding it is hidden.
        if layer.get_visible() {
            window.set_default_widget(Some(&button));
        } else if window.default_widget().as_ref() == Some(&button) {
            window.set_default_widget(gtk4::Widget::NONE);
        }
    };
    follow(surface);
    surface.connect_visible_notify(follow);
}

pub(super) fn sheet_layer(
    size: Size,
    heading_level: Option<HeadingLevel>,
    anchor: Option<Anchor>,
    drawn: &DrawnValues,
) -> Built {
    let title = heading_level
        .map(|level| common::heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    let (root, content) = titled(gtk4::Orientation::Vertical, &title);
    root.add_css_class(CARD_CLASS);
    root.set_width_request(px(size.width));
    root.set_height_request(px(size.height));
    anchored(&root, anchor, drawn);
    root.set_visible(false);
    Built::new(&root, TextSink::Label(title)).hosting(
        Slots::Flow(content),
        Some(Surface::Layer(root.clone().upcast())),
    )
}

pub(super) fn toast_line(anchor: Option<Anchor>, drawn: &DrawnValues) -> Built {
    let label = line();
    let content = flow(gtk4::Orientation::Horizontal);
    let toast = gtk4::Box::builder()
        .accessible_role(gtk4::AccessibleRole::Status)
        .build();
    anchored(&toast, anchor, drawn);
    toast.add_css_class(TOAST_CLASS);
    toast.append(&label);
    toast.append(&content);
    Built::new(&toast, TextSink::Label(label)).hosting(Slots::Flow(content), None)
}

pub(super) fn diagram_size(drawn: &DrawnValues) -> (i32, i32) {
    (
        i32::from(drawn.diagram.width),
        i32::from(drawn.diagram.height),
    )
}

/// `tessera-window.svg` draws its artwork on 14 of its 16 grid units (1 unit of padding a side).
pub(super) const WINDOW_ICON_ARTWORK_PERMILLE: i32 = 875;

/// The pixel size at which the window icon's artwork fills the share of the `box_side` that the
/// core declares (`Measure::BRAND_MARK_ARTWORK_PERMILLE`); the image sits centred in the box.
pub(crate) fn icon_pixels_for_artwork(box_side: i32) -> i32 {
    let wanted = box_side * Measure::BRAND_MARK_ARTWORK_PERMILLE as i32;
    (wanted + WINDOW_ICON_ARTWORK_PERMILLE / 2) / WINDOW_ICON_ARTWORK_PERMILLE
}

/// The real icon of Tessera (`tessera-window` in the icon theme) for a square of `box_side`.
pub(in crate::peers) fn brand_icon(box_side: i32) -> gtk4::Image {
    gtk4::Image::builder()
        .icon_name(tessera_ui::WINDOW_ICON_NAME)
        .pixel_size(icon_pixels_for_artwork(box_side))
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build()
}

/// The role of the picture of `node`. A decorative one is `Presentation`, which GTK never shows
/// to assistive technology; the `Hidden` state is no substitute, since GTK clears it on each map.
pub(super) fn picture_role(node: &ResolvedNode) -> gtk4::AccessibleRole {
    if node.decorative {
        gtk4::AccessibleRole::Presentation
    } else {
        gtk4::AccessibleRole::Img
    }
}

pub(super) fn brand_mark_size(_drawn: &DrawnValues) -> (i32, i32) {
    let side = px(GnomeHig.metric(Measure::BrandMarkSize));
    (side, side)
}

pub(super) fn preview_size(drawn: &DrawnValues) -> (i32, i32) {
    (
        px(drawn.preview.area.width()),
        px(drawn.preview.area.height()),
    )
}

/// The side of the square that holds the icon of an application (`.app-ic`).
pub(super) fn application_icon_size(_drawn: &DrawnValues) -> (i32, i32) {
    let side = px(GnomeHig.metric(Measure::AppTileSize));
    (side, side)
}

/// The icon of the application `app` (`org.mozilla.firefox`): the glyph the look's table names
/// for its kind when the theme has it (every application is a glyph in an
/// accent tile), else the theme's own icon under its id or its last name (`firefox`), else the
/// generic executable mark. The tile it sits in is the style's (`.tessera-area-icon`); the
/// application's name is the text of the row, never the icon's.
pub(super) fn application_icon(app: &str, glyph: &str) -> gtk4::Image {
    let image = gtk4::Image::builder()
        .pixel_size(APPLICATION_ICON_PIXEL)
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    image.add_css_class("tessera-area-icon");
    let theme = gtk4::IconTheme::for_display(&image.display());
    let id = app.trim_end_matches(".desktop");
    let last = id.rsplit('.').next().unwrap_or(id).to_lowercase();
    let icon = [glyph, id, last.as_str()]
        .into_iter()
        .find(|name| !name.is_empty() && theme.has_icon(name));
    image.set_icon_name(Some(icon.unwrap_or(super::super::GENERIC_LAUNCHER_ICON)));
    image
}

/// A native widget before it has a peer.
pub(super) struct Built {
    /// What the parent holds.
    pub(super) root: gtk4::Widget,
    /// The native control that realizes the kind.
    pub(super) control: gtk4::Widget,
    pub(super) text: TextSink,
    pub(super) host: Option<Rc<Host>>,
    /// Whether the widget takes a place in the flow of its parent.
    pub(super) placed: bool,
    /// The count of entries a drop-down holds before its options ([`Core::placeholder`]).
    pub(super) placeholder: Option<Rc<Cell<usize>>>,
    /// What [`GtkFactory::native`] answers, where it is not `root`.
    pub(super) native: Option<gtk4::Widget>,
}

impl Built {
    pub(super) fn new(widget: &impl IsA<gtk4::Widget>, text: TextSink) -> Self {
        let widget = widget.as_ref().clone();
        Self {
            root: widget.clone(),
            control: widget,
            text,
            host: None,
            placed: true,
            placeholder: None,
            native: None,
        }
    }

    /// A title beside its control, on one line. The title is the control's one accessible
    /// name: it is the control's mnemonic target, so a reader hears it from the relation and
    /// never from a `Label` property of the control itself (WCAG 4.1.2).
    pub(super) fn row(control: &impl IsA<gtk4::Widget>) -> Self {
        let label = gtk4::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .build();
        let line = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
        control.set_valign(row_align());
        line.append(&label);
        line.append(control);
        let control = control.as_ref().clone();
        label.set_mnemonic_widget(Some(&control));
        let mut built = Self::new(&line, TextSink::Row(label, control.clone()));
        built.control = control;
        built
    }

    pub(super) fn hosting(mut self, slots: Slots, surface: Option<Surface>) -> Self {
        let host = Host::new(slots, surface);
        host.own_flow.set(
            host.slots
                .flow()
                .is_some_and(|flow| flow.upcast_ref::<gtk4::Widget>() == &self.root),
        );
        self.host = Some(host);
        self
    }

    /// The widget keeps no place in the flow of its parent (a window of its own).
    pub(super) fn free(mut self) -> Self {
        self.placed = false;
        self
    }

    pub(super) fn controlled_by(mut self, control: &impl IsA<gtk4::Widget>) -> Self {
        self.control = control.as_ref().clone();
        self
    }
}
