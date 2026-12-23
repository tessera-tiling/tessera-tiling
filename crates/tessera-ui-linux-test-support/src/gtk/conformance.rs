// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Shared peer conformance and probe helpers for GTK widget tests.

use std::collections::HashMap;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Rect, Size, Viewport, WindowSpec};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::{GtkFactory, PeerRecord};
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, Realized, realized_from_inventory,
};

use super::{
    accessible_has_state, accessible_property_text, accessible_relation_targets,
    accessible_state_is, find_widget, settle_layout,
};

/// What the native widget of a node draws, as its computed CSS and its own properties say.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub padding: [i16; 4],
    pub border: [i16; 4],
    pub margin: [i16; 4],
    pub color: String,
    pub content: Option<(i32, i32)>,
    pub spacing: Option<i32>,
}

/// The realization of a tree in a presented window, read back through its widgets.
pub struct Shown {
    pub realizer: Realizer<GtkFactory>,
    pub records: HashMap<NodeId, PeerRecord>,
    pub windows: Vec<gtk4::Window>,
    pub values: DrawnValues,
    pub viewport: Viewport,
}

pub fn application() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.ProbeTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

impl Shown {
    pub fn new(app: &gtk4::Application, tree: &Tree, values: &DrawnValues) -> Self {
        let spec = WindowSpec::PREFERENCES;
        let viewport = Viewport {
            size: Size {
                width: spec.width(),
                height: spec.height(),
            },
            compact: false,
        };
        Self::at(app, tree, values, viewport, ColorScheme::Light)
    }

    /// The realization of `tree` in a window whose content is `viewport`'s size, in `scheme`.
    pub fn at(
        app: &gtk4::Application,
        tree: &Tree,
        values: &DrawnValues,
        viewport: Viewport,
        scheme: ColorScheme,
    ) -> Self {
        super::light_theme();
        #[allow(deprecated)]
        gtk4::Settings::default()
            .expect("GTK settings")
            .set_gtk_application_prefer_dark_theme(scheme == ColorScheme::Dark);
        let mut realizer = Realizer::new(
            GtkFactory::new(
                app,
                std::rc::Rc::new(Localizer::with_locale("en")),
                std::rc::Rc::new(|_| {}),
            )
            .with_table(GnomeHig),
        );
        realizer.set_compact(viewport.compact);
        realizer
            .realize(
                tree,
                values,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("a reference tree realizes with container placement");
        realizer.factory().set_compact(viewport.compact);
        let window = realizer
            .factory()
            .native(&tree.root().id)
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
            .or_else(|| {
                realizer
                    .factory()
                    .control_of(&tree.root().id)
                    .and_then(|control| control.downcast::<gtk4::Window>().ok())
            })
            .expect("the root of the tree has a window");
        window.present();
        if tree.root().kind == NodeKind::Window {
            // GTK 4.24 counts the margin of the window in the default size of a window it has not
            // realized yet and takes the default of a realized one as the content's: the size
            // is set again once the margin is known, so the content is the spec's.
            settle_layout();
            window.set_default_size(viewport.size.width as i32, viewport.size.height as i32);
        }
        let dialogs: Vec<gtk4::Window> = tree
            .nodes()
            .filter(|node| node.id != tree.root().id)
            .filter_map(|node| realizer.factory().native(&node.id))
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .collect();
        for dialog in &dialogs {
            dialog.present();
        }
        settle_layout();
        if tree.root().kind == NodeKind::Window {
            // A window may keep part of the size it is given for a frame of its own; the
            // resolver lays out the content, so the window grows by what the content lacks.
            let (width, height) = window.default_size();
            window.set_default_size(
                width + (width - window.width()),
                height + (height - window.height()),
            );
            settle_layout();
        }
        let records = realizer
            .factory()
            .inventory()
            .iter()
            .map(|record| (record.id.clone(), record.clone()))
            .collect();
        Self {
            realizer,
            records,
            windows: std::iter::once(window).chain(dialogs).collect(),
            values: *values,
            viewport,
        }
    }

    pub fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.realizer.factory().native(id)
    }

    pub fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        let factory = self.realizer.factory();
        factory.control_of(id).or_else(|| factory.native(id))
    }

    pub fn drawn(&self, id: &NodeId) -> Drawn {
        let widget = self.native(id).expect("a read node has its widget");
        #[allow(deprecated)]
        let (padding, border, margin, color) = {
            let style = widget.style_context();
            let sides = |b: gtk4::Border| [b.left(), b.right(), b.top(), b.bottom()];
            (
                sides(style.padding()),
                sides(style.border()),
                sides(style.margin()),
                style.color().to_string(),
            )
        };
        let content = self
            .control(id)
            .and_then(|control| control.downcast::<gtk4::DrawingArea>().ok())
            .map(|area| (area.content_width(), area.content_height()));
        let spacing = widget.downcast_ref::<gtk4::Box>().map(gtk4::Box::spacing);
        Drawn {
            padding,
            border,
            margin,
            color,
            content,
            spacing,
        }
    }
}

#[allow(deprecated)]
pub fn margins(widget: &gtk4::Widget) -> (i32, i32) {
    let css = widget.style_context().margin();
    (
        widget.margin_start() + widget.margin_end() + i32::from(css.left() + css.right()),
        widget.margin_top() + widget.margin_bottom() + i32::from(css.top() + css.bottom()),
    )
}

pub fn rect_of(widget: &gtk4::Widget) -> Rect {
    if widget.is::<gtk4::Window>() {
        return Rect {
            x: 0,
            y: 0,
            width: widget.width().max(0) as u32,
            height: widget.height().max(0) as u32,
        };
    }
    let root = widget.root().map(|root| root.upcast::<gtk4::Widget>());
    let bounds = root
        .as_ref()
        .and_then(|root| widget.compute_bounds(root))
        .map_or((0.0, 0.0, 0.0, 0.0), |b| {
            (b.x(), b.y(), b.width(), b.height())
        });
    let at = |value: f32| value.round().max(0.0) as u32;
    Rect {
        x: at(bounds.0),
        y: at(bounds.1),
        width: at(bounds.2),
        height: at(bounds.3),
    }
}

impl PeerInventory for Shown {
    type Role = Option<&'static str>;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<Self::Role>> {
        let native = self.native(id)?;
        Some(PeerFacts {
            role: self.records.get(id)?.native,
            accessible_name: String::new(),
            rect: rect_of(&native),
            state: NodeState::None,
            selected: None,
            enabled: native.is_sensitive(),
        })
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn drawn(&self) -> &DrawnValues {
        &self.values
    }

    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        let Some(widget) = self.native(&node.id) else {
            return self
                .records
                .keys()
                .find(|parent| node.id.is_child_of(parent))
                .and_then(|parent| self.native(parent))
                .and_then(|parent| title_run(node, &parent, width))
                .unwrap_or(Size {
                    width: 0,
                    height: 0,
                });
        };
        let (across, down) = margins(&widget);
        let natural = |orientation, for_size: i32| widget.measure(orientation, for_size).1.max(0);
        let avail = i32::try_from(width).unwrap_or(i32::MAX);
        let wide = (natural(gtk4::Orientation::Horizontal, -1) - across).clamp(0, avail);
        // The rect is the border box; GTK measures for a width that holds the margins too.
        let for_width = if avail > 0 && avail < i32::MAX {
            avail.saturating_add(across)
        } else {
            wide + across
        };
        let high = natural(gtk4::Orientation::Vertical, for_width) - down;
        Size {
            width: wide as u32,
            height: high.max(0) as u32,
        }
    }

    fn tolerance(&self) -> u32 {
        2
    }

    fn last_line(&self, node: &TreeNode, width: u32) -> Option<Size> {
        wrapped_last_line(self.native(&node.id)?, width)
    }

    fn nests(&self, outer: &NodeId, inner: &NodeId) -> bool {
        self.native(outer)
            .zip(self.native(inner))
            .is_some_and(|(outer, inner)| inner.is_ancestor(&outer))
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

pub fn within(
    widget: &gtk4::Widget,
    found: impl Fn(&gtk4::Widget) -> bool,
) -> Option<gtk4::Widget> {
    find_widget(widget, &found)
}

/// The widget Enter presses on the surface `widget` is, read from the window: its own default,
/// or for a sheet (a layer) the default of the window that holds it while the layer shows.
pub fn default_of(widget: &gtk4::Widget, kind: NodeKind) -> Option<gtk4::Widget> {
    if let Some(window) = widget.downcast_ref::<gtk4::Window>() {
        return window.default_widget();
    }
    if kind != NodeKind::Sheet {
        return None;
    }
    let window = widget.root().and_downcast::<gtk4::Window>()?;
    let (shown, before) = (widget.get_visible(), window.default_widget());
    // Shown afresh, as the sheet opens: the layer takes the window's default when it shows.
    widget.set_visible(false);
    widget.set_visible(true);
    let default = window.default_widget();
    widget.set_visible(shown);
    // Showing the sheet took the window's own default; give it back for the window's own read.
    window.set_default_widget(before.as_ref());
    default
}

fn text_prop(w: &gtk4::Widget) -> Option<String> {
    ["title", "label", "text"].iter().find_map(|name| {
        (w.find_property(name)
            .is_some_and(|spec| spec.value_type() == String::static_type()))
        .then(|| w.property::<Option<String>>(name))
        .flatten()
        .filter(|text| !text.is_empty())
    })
}

fn labelled_text(widget: &gtk4::Widget) -> Option<String> {
    // The title of a row stands beside its control, and a tree can be realized without a window.
    let mut top = widget.clone();
    while let Some(parent) = top.parent() {
        top = parent;
    }
    accessible_relation_targets(widget, gtk4::AccessibleRelation::LabelledBy)
        .unwrap_or_default()
        .iter()
        .find_map(|address| {
            within(&top, |w| w.as_ptr() as usize == *address).and_then(|w| text_prop(&w))
        })
}

/// Whether `w` shows editable text: itself editable, or inside an editable whose placeholder a
/// label of its own draws.
fn in_editable(w: &gtk4::Widget) -> bool {
    w.is::<gtk4::Editable>()
        || std::iter::successors(w.parent(), |parent| parent.parent())
            .any(|ancestor| ancestor.is::<gtk4::Editable>())
}

fn descendant_text(widget: &gtk4::Widget, skip_editables: bool) -> Option<String> {
    // The widget itself is its own text, not a descendant's: skip it, or every window would
    // read its own title here.
    let own = widget.as_ptr() as usize;
    within(widget, |w| {
        w.as_ptr() as usize != own && text_prop(w).is_some() && (!skip_editables || !in_editable(w))
    })
    .and_then(|w| text_prop(&w))
}

pub fn name_of(widget: &gtk4::Widget) -> String {
    if let Some(label) = accessible_property_text(widget, gtk4::AccessibleProperty::Label) {
        return label;
    }
    labelled_text(widget)
        .or_else(|| descendant_text(widget, false))
        .unwrap_or_default()
}

/// What the widget shows for a node of `kind`: its own title, label or text, else the name a
/// reader hears, else the text of a label it holds. A HUD window is titled with the window
/// title while its node text is the content title, so the content comes first there; everywhere
/// else the own name wins over held text (a sidebar shows its own name, not the placeholder of
/// the search field it holds).
pub fn text_of(widget: &gtk4::Widget, kind: NodeKind) -> String {
    if kind != NodeKind::Hud {
        if let Some(own) = text_prop(widget) {
            return own;
        }
        // An empty field shows its placeholder; its name is only heard.
        if widget.find_property("placeholder-text").is_some()
            && let Some(shown) = widget.property::<Option<String>>("placeholder-text")
        {
            return shown;
        }
        if let Some(name) = accessible_property_text(widget, gtk4::AccessibleProperty::Label) {
            return name;
        }
        if let Some(labelled) = labelled_text(widget) {
            return labelled;
        }
    }
    descendant_text(widget, true)
        .or_else(|| descendant_text(widget, false))
        .or_else(|| text_prop(widget))
        .or_else(|| accessible_property_text(widget, gtk4::AccessibleProperty::Label))
        .or_else(|| labelled_text(widget))
        .unwrap_or_default()
}

/// The option a choice widget shows chosen, as an index into the node's `options`. A choice
/// with none chosen leads its list with the entry that names the control: that entry is no
/// option, so it reads as none. Reads a drop-down, or a combo row by its properties.
pub fn chosen_of(widget: &gtk4::Widget, options: usize) -> Option<usize> {
    let (model, selected) = if let Some(dropdown) = widget.downcast_ref::<gtk4::DropDown>() {
        (dropdown.model(), dropdown.selected())
    } else if widget.find_property("selected").is_some() && widget.find_property("model").is_some()
    {
        (
            widget.property::<Option<gio::ListModel>>("model"),
            widget.property::<u32>("selected"),
        )
    } else {
        return None;
    };
    let lead = usize::try_from(model?.n_items())
        .ok()?
        .checked_sub(options)?;
    if selected == gtk4::INVALID_LIST_POSITION {
        return None;
    }
    let at = usize::try_from(selected).ok()?;
    (at >= lead).then(|| at - lead)
}

/// Shows `text` on a live HUD and reads back what its card draws: the HUD keeps no content
/// until it is shown, so the realized card is empty. The window is destroyed afterwards.
pub fn hud_text(app: &gtk4::Application, localizer: &Localizer, text: &str) -> String {
    use tessera_ui::hud::HudSurface;
    let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
        app,
        DrawnValues::DEFAULT,
        std::time::Duration::from_secs(60),
        localizer,
    );
    hud.place_within(tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area"));
    super::show_text(&hud, text);
    let shown = text_of(hud.window().upcast_ref::<gtk4::Widget>(), NodeKind::Hud);
    hud.destroy();
    shown
}
pub fn state_of(widget: &gtk4::Widget, node: &TreeNode) -> NodeState {
    match node.state {
        NodeState::None => NodeState::None,
        NodeState::Checked(_) if accessible_has_state(widget, gtk4::AccessibleState::Pressed) => {
            NodeState::Checked(accessible_state_is(
                widget,
                gtk4::AccessibleState::Pressed,
                true,
            ))
        }
        NodeState::Checked(_) => within(widget, |w| {
            w.find_property("active")
                .is_some_and(|spec| spec.value_type() == bool::static_type())
        })
        .map_or(NodeState::None, |w| {
            NodeState::Checked(w.property("active"))
        }),
        NodeState::Text(_) => within(widget, |w| w.is::<gtk4::Editable>())
            .and_then(|w| w.downcast::<gtk4::Editable>().ok())
            .map_or(NodeState::None, |editable| {
                NodeState::Text(editable.text().to_string())
            }),
        NodeState::Number(_) => within(widget, |w| w.find_property("adjustment").is_some()).map_or(
            NodeState::None,
            |w| {
                let adjustment = w.property::<gtk4::Adjustment>("adjustment");
                NodeState::Number(NumberState {
                    value: adjustment.value().round() as u32,
                    low: adjustment.lower() as u32,
                    high: adjustment.upper() as u32,
                    step: adjustment.step_increment() as u32,
                    draft: None,
                })
            },
        ),
    }
}

pub fn selected_of(widget: &gtk4::Widget, node: &TreeNode) -> Option<usize> {
    if node.kind != NodeKind::Choice {
        return None;
    }
    let combo = within(widget, |w| {
        w.find_property("selected")
            .is_some_and(|spec| spec.value_type() == u32::static_type())
    })?;
    let at = combo.property::<u32>("selected") as usize;
    let title = node
        .text
        .as_ref()
        .map(|text| text.resolve(&Localizer::with_locale("en")));
    let leads = combo
        .property::<Option<gtk4::StringList>>("model")
        .and_then(|model| model.string(0))
        .is_some_and(|first| Some(first.as_str()) == title.as_deref());
    if leads { at.checked_sub(1) } else { Some(at) }
}

pub struct Named<'a> {
    pub shown: &'a Shown,
    pub tree: &'a Tree,
}

impl<'a> Named<'a> {
    pub fn new(shown: &'a Shown, tree: &'a Tree) -> Self {
        Self { shown, tree }
    }
}

impl PeerInventory for Named<'_> {
    type Role = Option<&'static str>;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<Self::Role>> {
        let widget = self.shown.native(id)?;
        let node = self.tree.get(id)?;
        Some(PeerFacts {
            accessible_name: name_of(&widget),
            state: state_of(&widget, node),
            selected: selected_of(&widget, node),
            ..self.shown.peer(id)?
        })
    }

    fn viewport(&self) -> Viewport {
        self.shown.viewport()
    }

    fn drawn(&self) -> &DrawnValues {
        PeerInventory::drawn(self.shown)
    }

    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        self.shown.measure(node, width)
    }

    fn tolerance(&self) -> u32 {
        self.shown.tolerance()
    }

    fn last_line(&self, node: &TreeNode, width: u32) -> Option<Size> {
        self.shown.last_line(node, width)
    }

    fn nests(&self, outer: &NodeId, inner: &NodeId) -> bool {
        self.shown.nests(outer, inner)
    }

    fn localizer(&self) -> Localizer {
        self.shown.localizer()
    }
}

pub fn read(app: &gtk4::Application, tree: &Tree, values: &DrawnValues) -> Vec<Realized<Drawn>> {
    let shown = Shown::new(app, tree, values);
    let read = realized_from_inventory(tree, &shown, |id| shown.drawn(id));
    shown.windows.iter().for_each(gtk4::Window::destroy);
    read
}

/// The last line Pango breaks `widget`, a wrapping label, to in `width`, as the wrapping layout
/// reads it to run an inline phrase on; `None` for any other widget. Every GTK-based
/// inventory (GTK and Adwaita) answers [`PeerInventory::last_line`] with it.
/// The size of the title run `node` of a titled row or group, `width` wide. The title has no
/// peer of its own: it is the first label `parent`, the peer of the row, draws. A list row
/// draws it between its block pads, which the core takes off the run again.
pub fn title_run(node: &TreeNode, parent: &gtk4::Widget, width: u32) -> Option<Size> {
    if node.id.name() != Some("title") {
        return None;
    }
    let label = super::descendants(parent)
        .into_iter()
        .find_map(|widget| widget.downcast::<gtk4::Label>().ok())?;
    let for_width = i32::try_from(width).unwrap_or(i32::MAX);
    let natural = |orientation, for_size| label.measure(orientation, for_size).1.max(0);
    Some(Size {
        width: natural(gtk4::Orientation::Horizontal, -1).min(for_width) as u32,
        height: natural(gtk4::Orientation::Vertical, for_width) as u32
            + if node.kind == NodeKind::ListRow {
                2 * DrawnValues::list_row().padding.block
            } else {
                0
            },
    })
}

pub fn wrapped_last_line(widget: gtk4::Widget, width: u32) -> Option<Size> {
    let label = widget
        .downcast::<gtk4::Label>()
        .ok()
        .filter(gtk4::Label::wraps)
        .filter(|label| label.direction() != gtk4::TextDirection::Rtl)?;
    let layout = label.layout().copy();
    layout.set_width(i32::try_from(width).ok()? * gtk4::pango::SCALE);
    let (_, line) = layout
        .line_readonly(layout.line_count() - 1)?
        .pixel_extents();
    Some(Size {
        width: u32::try_from(line.width()).ok()?,
        height: u32::try_from(line.height()).ok()?,
    })
}
