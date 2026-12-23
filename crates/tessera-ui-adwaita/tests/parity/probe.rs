// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Probe for libadwaita: the native tree follows the core. The preferences reference tree is
//! realized twice with the real `AdwFactory`, once as it is (`DrawnValues::DEFAULT`) and once
//! restructured (`restructured`: order, axis, alignment, span and region changed) with
//! `tessera_ui_test_support::test_support::DRAWN_PROBE`. A node whose native place and native computed style are the same in
//! both has a position or a value the library keeps for itself.
//!
//! The native values are read back from the widgets: the place is the bounds of the widget in its
//! window (`compute_bounds`), the style is the computed CSS node of the widget with every
//! property the stylesheet set (`GtkStyleContext`, as the toolkit's CSS provider resolved it).
//!
//! The widgets need a display and the library: the `x11` live session runs `cargo test -p
//! tessera-ui-adwaita --test probe`.

#[path = "probe/shortcuts.rs"]
mod shortcuts;

use crate::support;

use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::pages::state::Snapshot;
use tessera_ui::preferences::{AboutState, OpenWindows, RulesState};
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, Size, Viewport};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_adwaita::AdwProfile;
use tessera_ui_adwaita::peers::AdwFactory;
use tessera_ui_gtk_toolkit::preferences::LookFactory;
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_probe_follows,
    assert_tolerance_ratchet, peer_violations, realized_from_inventory, unchanged_by_probe,
};
use tessera_ui_test_support::test_support::{probe_scope, restructured};

const DISPLAY_PROFILES: &[&str] = &["x11-bare", "x11", "gnome-wayland", "all"];

/// The room the tree is realized in: the content of the Preferences window, whose size the
/// shell holds at its spec whatever default size it is asked for.
const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 1000,
        height: 700,
    },
    compact: false,
};

/// What a node draws: the resolved CSS properties of its widget and any drawing-area size.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    style: String,
    content: Option<(i32, i32)>,
}

/// The native tree of one realization, read back from the widgets.
struct AdwInventory<'a> {
    factory: &'a AdwFactory,
    tree: &'a Tree,
    values: DrawnValues,
    records: HashMap<NodeId, Option<&'static str>>,
    viewport: Viewport,
}

impl<'a> AdwInventory<'a> {
    fn new(factory: &'a AdwFactory, tree: &'a Tree, values: DrawnValues) -> Self {
        let records = factory
            .inventory()
            .into_iter()
            .map(|record| (record.id, record.native))
            .collect();
        Self {
            factory,
            tree,
            values,
            records,
            viewport: VIEWPORT,
        }
    }

    fn drawn(&self, id: &NodeId) -> Drawn {
        let Some(widget) = self.factory.native(id) else {
            return Drawn {
                style: String::new(),
                content: None,
            };
        };
        #[allow(deprecated)]
        let style = {
            let context = widget.style_context();
            let sides = |b: gtk4::Border| [b.left(), b.right(), b.top(), b.bottom()];
            format!(
                "{:?}",
                (
                    sides(context.padding()),
                    sides(context.border()),
                    sides(context.margin()),
                    context.color().to_string()
                )
            )
        };
        let content = widget
            .downcast_ref::<gtk4::DrawingArea>()
            .map(|area| (area.content_width(), area.content_height()));
        Drawn { style, content }
    }
}

/// The first widget under `widget` (itself included) that satisfies `found`.
fn within(widget: &gtk4::Widget, found: impl Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    support::find_widget(widget, &found)
}

/// The name an assistive technology reads from `widget`: its accessible label, else the text of
/// the widget its `labelled-by` relation names, else the text it shows itself.
fn name_of(widget: &gtk4::Widget) -> String {
    if let Some(label) = support::accessible_property_text(widget, gtk4::AccessibleProperty::Label)
    {
        return label;
    }
    let text = |w: &gtk4::Widget| {
        ["title", "label", "text"].iter().find_map(|name| {
            (w.find_property(name)
                .is_some_and(|spec| spec.value_type() == String::static_type()))
            .then(|| w.property::<Option<String>>(name))
            .flatten()
            .filter(|text| !text.is_empty())
        })
    };
    let labelled_by =
        support::accessible_relation_targets(widget, gtk4::AccessibleRelation::LabelledBy)
            .unwrap_or_default();
    labelled_by
        .iter()
        .find_map(|address| {
            within(widget, |w| w.as_ptr() as usize == *address).and_then(|w| text(&w))
        })
        .or_else(|| within(widget, |w| text(w).is_some()).and_then(|w| text(&w)))
        .unwrap_or_default()
}

fn state_of(widget: &gtk4::Widget, node: &TreeNode) -> NodeState {
    match node.state {
        NodeState::None => NodeState::None,
        // A card says it is pressed through its own accessible state; a control inside it (the
        // card's own toggle) must not answer for it.
        NodeState::Checked(_) => [true, false]
            .into_iter()
            .find(|on| support::accessible_state_is(widget, gtk4::AccessibleState::Pressed, *on))
            .map(NodeState::Checked)
            .or_else(|| {
                within(widget, |w| {
                    w.find_property("active")
                        .is_some_and(|spec| spec.value_type() == bool::static_type())
                })
                .map(|w| NodeState::Checked(w.property("active")))
            })
            .unwrap_or(NodeState::None),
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

/// The option a choice shows as chosen.
fn selected_of(widget: &gtk4::Widget, node: &TreeNode) -> Option<usize> {
    if node.kind != NodeKind::Choice {
        return None;
    }
    let combo = within(widget, |w| {
        w.find_property("selected")
            .is_some_and(|spec| spec.value_type() == u32::static_type())
    })?;
    let at = combo.property::<u32>("selected") as usize;
    // A combo row always shows an entry: a choice with none chosen leads with the entry that
    // names the control (its title), which is the entry shown, not an option.
    let model = combo.property::<Option<gtk4::StringList>>("model")?;
    // A plain drop-down has no title: the peer marks the one that leads with the entry naming it.
    let leads = if combo.find_property("title").is_some() {
        let title = combo
            .property::<Option<String>>("title")
            .unwrap_or_default();
        model.string(0).is_some_and(|first| first == title)
    } else {
        combo.has_css_class("tessera-choice-unset")
    };
    if leads { at.checked_sub(1) } else { Some(at) }
}

/// The margin of `widget` across and down: its own and the one the stylesheet gives it.
#[allow(deprecated)]
fn margins(widget: &gtk4::Widget) -> (i32, i32) {
    let css = widget.style_context().margin();
    (
        widget.margin_start() + widget.margin_end() + i32::from(css.left() + css.right()),
        widget.margin_top() + widget.margin_bottom() + i32::from(css.top() + css.bottom()),
    )
}

fn rect_of(widget: &gtk4::Widget, surface: Surface) -> Rect {
    // A window is its content: its frame is not part of the place of the tree.
    if widget.is::<gtk4::Window>() {
        return Rect {
            x: 0,
            y: 0,
            width: widget.width().max(0) as u32,
            height: widget.height().max(0) as u32,
        };
    }
    let bounds = widget
        .root()
        .and_then(|root| {
            let origin = if surface == Surface::Secondary {
                root.downcast_ref::<gtk4::Window>()
                    .and_then(|window| window.child())
                    .unwrap_or_else(|| root.clone().upcast())
            } else {
                root.clone().upcast()
            };
            widget.compute_bounds(&origin)
        })
        .map_or((0.0, 0.0, 0.0, 0.0), |b| {
            (b.x(), b.y(), b.width(), b.height())
        });
    let px = |value: f32| value.round().max(0.0) as u32;
    Rect {
        x: px(bounds.0),
        y: px(bounds.1),
        width: px(bounds.2),
        height: px(bounds.3),
    }
}

/// The first widget at or below `widget` with the CSS class `class`.
fn classed(widget: &gtk4::Widget, class: &str) -> Option<gtk4::Widget> {
    if widget.has_css_class(class) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = classed(&current, class) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// What of `widget` the control `node` is: a libadwaita row that stands for a control is the
/// row of its list, and the control the reader sees is what its header shows after the title
/// (the suffixes), or the whole row where the title sits in the field (an entry row).
fn shown(node: &TreeNode, widget: gtk4::Widget) -> gtk4::Widget {
    if node.kind == NodeKind::ListRow || widget.css_name() != "row" {
        return widget;
    }
    let Some(header) = classed(&widget, "header") else {
        return widget;
    };
    if classed(&header, "title").is_none_or(|title| title.parent().as_ref() != Some(&header)) {
        return widget;
    }
    classed(&header, "suffixes")
        .filter(|suffixes| suffixes.is_visible() && suffixes.first_child().is_some())
        .unwrap_or(widget)
}

impl PeerInventory for AdwInventory<'_> {
    type Role = Option<&'static str>;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<Option<&'static str>>> {
        let widget = self.factory.native(id)?;
        let node = self.tree.get(id)?;
        let role = if self.factory.dialog(id).is_some() {
            Some("AdwAlertDialog")
        } else {
            *self.records.get(id)?
        };
        Some(PeerFacts {
            role,
            accessible_name: if node.kind == NodeKind::Toast {
                self.factory.toast_title(id).unwrap_or_default()
            } else {
                name_of(&widget)
            },
            rect: rect_of(&shown(node, widget.clone()), id.surface()),
            state: state_of(&widget, node),
            selected: selected_of(&widget, node),
            enabled: widget.is_sensitive(),
        })
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn drawn(&self) -> &DrawnValues {
        &self.values
    }

    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        let Some(widget) = self
            .factory
            .native(&node.id)
            .map(|widget| shown(node, widget))
        else {
            return self
                .records
                .keys()
                .find(|parent| node.id.is_child_of(parent))
                .and_then(|parent| self.factory.native(parent))
                .and_then(|parent| {
                    tessera_ui_linux_test_support::gtk::conformance::title_run(node, &parent, width)
                })
                .unwrap_or(Size {
                    width: 0,
                    height: 0,
                });
        };
        // The size the widget draws: GTK measures the margin box, the frame is the border box.
        let (across, down) = margins(&widget);
        let natural = |orientation, for_size: i32| widget.measure(orientation, for_size).1.max(0);
        let room = i32::try_from(width).ok();
        let wide = (natural(gtk4::Orientation::Horizontal, -1) - across)
            .clamp(0, room.unwrap_or(i32::MAX));
        // Text that wraps is as tall as it is in the room it has: its natural width is the
        // width it asks for, not the width it is given.
        let high = natural(
            gtk4::Orientation::Vertical,
            room.unwrap_or(wide).saturating_add(across),
        ) - down;
        Size {
            width: wide as u32,
            height: high.max(0) as u32,
        }
    }

    fn tolerance(&self) -> u32 {
        2
    }

    fn last_line(&self, node: &TreeNode, width: u32) -> Option<Size> {
        tessera_ui_linux_test_support::gtk::conformance::wrapped_last_line(
            self.factory.native(&node.id)?,
            width,
        )
    }

    fn nests(&self, outer: &NodeId, inner: &NodeId) -> bool {
        self.factory
            .native(outer)
            .zip(self.factory.native(inner))
            .is_some_and(|(outer, inner)| inner.is_ancestor(&outer))
    }

    fn localizer(&self) -> Localizer {
        crate::support::en_localizer()
    }
}

fn application() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.AdwProbeTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

/// Realizes `tree` with the real factory in a window of the viewport's size.
fn realized(
    adw: tessera_ui_adwaita::platform::loader::Adw,
    app: &gtk4::Application,
    tree: &Tree,
    values: &DrawnValues,
) -> Realizer<AdwFactory> {
    realized_at(adw, app, tree, values, VIEWPORT)
}

/// Realizes `tree` with the real factory in a window of `viewport`'s size.
fn realized_at(
    adw: tessera_ui_adwaita::platform::loader::Adw,
    app: &gtk4::Application,
    tree: &Tree,
    values: &DrawnValues,
    viewport: Viewport,
) -> Realizer<AdwFactory> {
    let factory = AdwFactory::new(
        adw,
        app,
        Rc::new(crate::support::en_localizer()),
        Rc::new(|_| {}),
    )
    .expect("libadwaita initializes");
    let mut realizer = Realizer::new(factory);
    realizer.set_compact(viewport.compact);
    realizer
        .realize(
            tree,
            values,
            &crate::support::en_localizer(),
            Placement::Containers,
        )
        .expect("a reference tree realizes with container placement");
    realizer.factory().set_compact(viewport.compact);
    if let Some(window) = realizer
        .factory()
        .native(&tree.root().id)
        .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
    {
        let (width, height) = (viewport.size.width as i32, viewport.size.height as i32);
        window.set_default_size(width, height);
        window.present();
        support::settle_layout();
        // The viewport is the window's content. On a display without a compositor GTK
        // draws the client-side window's solid frame inside its default size, so the
        // window grows by that frame to give its content the viewport.
        if let Some(surface) = window
            .surface()
            .filter(|_| !WidgetExt::display(&window).is_composited())
        {
            let frame = (
                surface.width() - window.width(),
                surface.height() - window.height(),
            );
            if frame != (0, 0) {
                window.set_default_size(width + frame.0, height + frame.1);
            }
        }
    }
    support::settle_layout();
    realizer
}

fn close(realizer: &Realizer<AdwFactory>, tree: &Tree) {
    if let Some(window) = realizer
        .factory()
        .native(&tree.root().id)
        .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
    {
        window.destroy();
    }
}

/// Runs `body` with the loaded libadwaita and the application, or announces `test` as UNRUN.
fn with_look(
    test: &'static str,
    body: fn(&tessera_ui_adwaita::platform::loader::Adw, &gtk4::Application),
) {
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        if !support::test_env::require_profile(test, DISPLAY_PROFILES) {
            return;
        }
        let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
            support::test_env::unrun(test, "libadwaita", "libadwaita look is unavailable");
            return;
        };
        body(&look.adw(), &application());
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_native_tree_follows_the_structure_and_the_drawn_values_of_the_core() {
    with_look("probe_follows", |adw, app| {
        let tree = reference_trees().swap_remove(0);
        let other = restructured(&tree);

        let first = realized(adw.clone(), app, &tree, &DrawnValues::DEFAULT);
        let inventory = AdwInventory::new(first.factory(), &tree, DrawnValues::DEFAULT);
        let before = realized_from_inventory(&tree, &inventory, |id| inventory.drawn(id));
        close(&first, &tree);
        drop(first);

        let second = realized(
            adw.clone(),
            app,
            &other,
            &tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        let inventory = AdwInventory::new(
            second.factory(),
            &other,
            tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        let after = realized_from_inventory(&other, &inventory, |id| inventory.drawn(id));
        close(&second, &other);

        let (before, after) = probe_scope(&tree, &before, &after);
        assert_probe_follows(&before, &after, &native_exempt());
    });
}

/// The nodes the library places itself, each a listed E3 exception of `tessera-ui-adwaita`: the
/// sidebar pane of the split view and the close button of a presented sheet.
fn native_exempt() -> Vec<(
    NodeId,
    tessera_ui::toolkit::native_exceptions::ExceptionClass,
)> {
    use tessera_ui::toolkit::native_exceptions::{EXCEPTIONS, ExceptionClass};
    for symbol in ["split", "sheet"] {
        assert!(
            EXCEPTIONS.iter().any(|e| e.class == ExceptionClass::E3
                && e.provider == "tessera-ui-adwaita"
                && e.symbol == symbol),
            "{symbol} is not a listed exception"
        );
    }
    vec![
        (window_id().child("sidebar"), ExceptionClass::E3),
        (
            window_id().keyed("sheet", "bases").child("close"),
            ExceptionClass::E3,
        ),
    ]
}

fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content_id() -> NodeId {
    window_id().child("content")
}

fn page_tree(section: SectionId, model: &PreferencesModel) -> TreeNode {
    let localizer = || Rc::new(crate::support::en_localizer());
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    let tree = match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
            SettingsState::<AdwProfile>::new(content_id(), section, localizer(), draft())
                .expect("a settings page builds")
                .tree()
                .clone()
        }
        SectionId::Session => {
            let model = model.clone();
            let snapshot =
                Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))) as AreasSnapshot;
            AreasPageState::new(content_id(), snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                localizer(),
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
            );
            RulesPageState::new(window_id(), rules, snapshot())
                .tree()
                .clone()
        }
        SectionId::Shortcuts => ShortcutsPageState::new(content_id(), localizer(), snapshot())
            .tree()
            .clone(),
        SectionId::Layouts => {
            LayoutsPageState::<AdwProfile>::new(content_id(), localizer(), draft())
                .expect("the layouts page builds")
                .tree()
                .clone()
        }
        SectionId::About => {
            let state = AboutState::new(model.clone(), localizer());
            Tree::new(about::page(&content_id(), &state, model)).expect("the about page builds")
        }
        SectionId::Contributed(_) => unreachable!("the probe builds only the core pages"),
    };
    tree.root().clone()
}

fn graft(node: &mut TreeNode, at: &NodeId, child: TreeNode) {
    if node.id == *at {
        node.children.push(child);
        return;
    }
    let inner = node
        .children
        .iter_mut()
        .find(|inner| at.is_under(&inner.id))
        .expect("the shell holds the content node");
    graft(inner, at, child);
}

fn window_with_page(section: SectionId) -> Tree {
    let model = UiModel::for_locale("en").preferences;
    let page = page_tree(section, &model);
    let shell = shell(|_| true, section, Some(true));
    let mut root = shell.root().clone();
    graft(&mut root, &content_id(), page);
    Tree::new(root).expect("the page ids are not the shell's")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_probe_changes_every_preferences_page() {
    with_look("probe_follows_pages", |adw, app| {
        let mut kept = Vec::new();
        for section in SectionId::all().iter().copied() {
            let tree = window_with_page(section);
            let other = restructured(&tree);

            let first = realized(adw.clone(), app, &tree, &DrawnValues::DEFAULT);
            let inventory = AdwInventory::new(first.factory(), &tree, DrawnValues::DEFAULT);
            let before = realized_from_inventory(&tree, &inventory, |id| inventory.drawn(id));
            close(&first, &tree);
            drop(first);

            let second = realized(
                adw.clone(),
                app,
                &other,
                &tessera_ui_test_support::test_support::DRAWN_PROBE,
            );
            let inventory = AdwInventory::new(
                second.factory(),
                &other,
                tessera_ui_test_support::test_support::DRAWN_PROBE,
            );
            let after = realized_from_inventory(&other, &inventory, |id| inventory.drawn(id));
            close(&second, &other);

            let (before, after) = probe_scope(&tree, &before, &after);
            kept.extend(
                unchanged_by_probe(&before, &after, &native_exempt())
                    .into_iter()
                    .map(|r| {
                        let then = before
                            .iter()
                            .find(|b| b.id == r.id)
                            .map(|b| (b.rect, b.drawn.clone()));
                        format!(
                            "{section:?} {}: now {:?}, {:?}; before {then:?}",
                            r.id, r.rect, r.drawn
                        )
                    }),
            );
        }
        assert!(
            kept.is_empty(),
            "the probe changed neither place nor drawn values of:\n{}",
            kept.join("\n")
        );
    });
}

/// The conformance half of the probe: the unrestructured tree realized with the default values
/// shows, place by place and value by value, what the neutral tree declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_native_tree_conforms_to_the_reference_tree() {
    with_look("probe_conforms", |adw, app| {
        let tree = reference_trees().swap_remove(0);
        let realizer = realized(adw.clone(), app, &tree, &DrawnValues::DEFAULT);
        let inventory = AdwInventory::new(realizer.factory(), &tree, DrawnValues::DEFAULT);

        assert_tolerance_ratchet("tessera-ui-adwaita", &inventory);
        let mut violations = peer_violations::<AdwProfile>(&tree, &Libadwaita, &inventory);
        // a toast is an `AdwToast` of the window's overlay (the factory records it as that
        // native object): an object GTK has no widget for, so it has no rect and no accessible
        // name of its own to read. Only those two facts of that node are skipped.
        for toast in realizer
            .factory()
            .inventory()
            .iter()
            .filter(|peer| peer.native == Some("AdwToast"))
        {
            let own = format!("{:?}: ", toast.id);
            violations.retain(|line| {
                !(line.starts_with(&own)
                    && (line.contains("accessible name is") || line.contains("placed at")))
            });
        }
        assert!(
            violations.is_empty(),
            "native peers do not conform:\n{}",
            violations.join("\n")
        );
        close(&realizer, &tree);

        // The same tree with every keyed id rekeyed and every text replaced: a name the
        // library repeats from what it knew, instead of reading the tree, differs.
        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        let realizer = realized(adw.clone(), app, &poisoned, &DrawnValues::DEFAULT);
        let inventory = AdwInventory::new(realizer.factory(), &poisoned, DrawnValues::DEFAULT);
        assert_names_follow_tree("tessera-ui-adwaita", &poisoned, &inventory);
        close(&realizer, &poisoned);
    });
}

/// Every swept page, realized in a window of the swept size and scheme, keeps the layout
/// invariants and the reading order the tree declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_swept_page_keeps_the_layout_invariants() {
    use tessera_ui::toolkit::names::ColorScheme;
    use tessera_ui_test_support::conformance::{
        dump_swept_page, layout_violations, order_violations, sweep,
    };
    with_look("probe_invariants", |adw, app| {
        let manager = adw.style_manager().expect("the style manager");
        let mut violations = Vec::new();
        for page in sweep::<AdwProfile>(tessera_ui::Platform::Linux) {
            let nick = match page.scheme {
                ColorScheme::Light => "force-light",
                ColorScheme::Dark => "force-dark",
            };
            let value_type = manager
                .find_property("color-scheme")
                .expect("AdwStyleManager:color-scheme")
                .value_type();
            let value = glib::EnumClass::with_type(value_type)
                .and_then(|class| class.to_value_by_nick(nick))
                .expect("an AdwColorScheme nick");
            manager.set_property_from_value("color-scheme", &value);
            let realizer = realized_at(
                adw.clone(),
                app,
                &page.tree,
                &DrawnValues::DEFAULT,
                page.viewport,
            );
            let inventory = AdwInventory {
                viewport: page.viewport,
                ..AdwInventory::new(realizer.factory(), &page.tree, DrawnValues::DEFAULT)
            };
            let place = format!(
                "{:?} at {} ({:?})",
                page.section, page.viewport.size.width, page.scheme
            );
            violations.extend(
                layout_violations::<AdwProfile>(&page.tree, &Libadwaita, &inventory)
                    .into_iter()
                    .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
                    .chain(tessera_ui_test_support::conformance::drawn_violations(
                        &page.tree,
                        &Libadwaita,
                        &inventory,
                    ))
                    .chain(order_violations(&page.tree, &inventory))
                    .map(|violation| format!("{place}: {violation}")),
            );
            dump_swept_page("gnome", &page, &page.tree, &inventory);
            close(&realizer, &page.tree);
        }
        assert!(
            violations.is_empty(),
            "the realized pages break the layout invariants:\n{}",
            violations.join("\n")
        );
    });
}

/// A page patched through each core state change, in one window, shows what the page realized
/// from nothing shows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_patched_through_each_transition_shows_what_a_fresh_one_shows() {
    use tessera_ui_test_support::conformance::{assert_patched_equals_fresh, transitions};
    with_look("probe_patched", |adw, app| {
        // shortcut: each realization and its tree are leaked so the inventory can borrow them
        // while its window stays open; fine for one test process.
        let mut shown: Vec<(&'static Realizer<AdwFactory>, &'static Tree)> = Vec::new();
        assert_patched_equals_fresh(&transitions::<AdwProfile>(), |pages| {
            // The page realized last stays open: the check compares it with this one.
            let kept = shown.pop();
            for (realizer, tree) in shown.drain(..) {
                close(realizer, tree);
            }
            shown.extend(kept);
            let (first, rest) = pages.split_first().expect("at least one page");
            let mut realizer = realized_at(
                adw.clone(),
                app,
                &first.tree,
                &DrawnValues::DEFAULT,
                first.viewport,
            );
            for page in rest {
                realizer.set_compact(page.viewport.compact);
                realizer
                    .realize(
                        &page.tree,
                        &DrawnValues::DEFAULT,
                        &crate::support::en_localizer(),
                        Placement::Containers,
                    )
                    .expect("a swept page patches with container placement");
                realizer.factory().set_compact(page.viewport.compact);
                if let Some(window) = realizer
                    .factory()
                    .native(&page.tree.root().id)
                    .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
                {
                    // The window keeps the frame it grew by around its content.
                    let frame = window
                        .surface()
                        .filter(|_| !WidgetExt::display(&window).is_composited())
                        .map_or((0, 0), |surface| {
                            (
                                surface.width() - window.width(),
                                surface.height() - window.height(),
                            )
                        });
                    window.set_default_size(
                        page.viewport.size.width as i32 + frame.0,
                        page.viewport.size.height as i32 + frame.1,
                    );
                }
                support::settle_layout();
            }
            let last = pages.last().expect("at least one page");
            let realizer: &'static Realizer<AdwFactory> = Box::leak(Box::new(realizer));
            let tree: &'static Tree = Box::leak(Box::new(last.tree.clone()));
            shown.push((realizer, tree));
            let mut inventory = AdwInventory {
                viewport: last.viewport,
                ..AdwInventory::new(realizer.factory(), tree, DrawnValues::DEFAULT)
            };
            // The factory keeps every peer it made; a removed one left the window.
            inventory.records.retain(|id, _| {
                realizer
                    .factory()
                    .native(id)
                    .is_some_and(|widget| widget.root().is_some())
            });
            inventory
        });
        for (realizer, tree) in shown {
            close(realizer, tree);
        }
    });
}

/// The HUD, tray and notification surfaces size and name themselves (or have no GTK widget); only
/// the secondary surface is placed in the viewport like the Preferences window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_secondary_surface_conforms_to_the_reference_tree() {
    with_look("probe_system_placed_conforms", |adw, app| {
        for tree in reference_trees()
            .into_iter()
            .filter(|tree| tree.root().id.surface() == Surface::Secondary)
        {
            let realizer = realized(adw.clone(), app, &tree, &DrawnValues::DEFAULT);
            let inventory = AdwInventory::new(realizer.factory(), &tree, DrawnValues::DEFAULT);
            assert_tolerance_ratchet("tessera-ui-adwaita", &inventory);
            let violations = peer_violations::<AdwProfile>(&tree, &Libadwaita, &inventory);
            assert!(
                violations.is_empty(),
                "native peers do not conform for {:?}:\n{}",
                tree.root().id.surface(),
                violations.join("\n")
            );
            close(&realizer, &tree);
        }
    });
}
