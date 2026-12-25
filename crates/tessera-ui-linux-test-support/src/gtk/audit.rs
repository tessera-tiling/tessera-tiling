// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessibility rules for a preferences page, read from the
//! GTK widget tree and the accessible properties and relations GTK stores for it.
//!
//! The accessible values are read through `super::accessible`.

use std::collections::{BTreeMap, BTreeSet};

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Compact, LayoutSpec};

use super::{
    accessible_level, accessible_property_text, accessible_relation_targets, find_stack,
    settle_for, walk,
};

/// The smallest button the audit accepts, in logical pixels (WCAG 2.2, 2.5.8).
const MIN_TARGET: i32 = 24;

/// What the audit enforces per page.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Rule {
    /// An interactive control has no accessible name.
    UnnamedControl,
    /// A heading label lacks the heading role or its level.
    HeadingSemantics,
    /// Two controls on one page share the same name and description.
    DuplicateControl,
    /// A labelled-by or described-by target is missing or outside the page.
    RelationTarget,
    /// A control has both a `Label` property and a `LabelledBy` relation.
    DoubleNaming,
    /// A focusable control is not reached by walking the window with Tab.
    TabReachability,
    /// A button is smaller than 24 x 24 px.
    TargetSize,
}

/// One broken rule on one widget.
#[derive(Clone, Debug)]
pub struct Violation {
    pub rule: Rule,
    pub subject: String,
}

/// Whether `widget` is an interactive control the audit names, sizes and walks to.
fn is_control(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Button>()
        || widget.is::<gtk4::MenuButton>()
        || widget.is::<gtk4::Switch>()
        || widget.is::<gtk4::Entry>()
        || widget.is::<gtk4::SearchEntry>()
        || widget.is::<gtk4::SpinButton>()
        || widget.is::<gtk4::DropDown>()
        || widget.is::<gtk4::CheckButton>()
        || widget.is::<gtk4::Scale>()
        || widget.is::<gtk4::TextView>()
        || super::is_titled_row(widget)
}

/// The widgets of a page the rules look at: controls that are not the inner part of another
/// control (the toggle inside a drop-down, the text inside an entry) and not in a popover.
fn controls_in(page: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(page, &mut |widget| {
        if !is_control(widget) {
            return;
        }
        let mut parent = widget.parent();
        while let Some(ancestor) = parent {
            if &ancestor == page {
                break;
            }
            if is_control(&ancestor) || ancestor.is::<gtk4::Popover>() {
                return;
            }
            parent = ancestor.parent();
        }
        found.push(widget.clone());
    });
    found
}

/// Every widget of the window by address, to resolve relation targets.
pub(super) fn widgets_by_address(window: &gtk4::Window) -> BTreeMap<usize, gtk4::Widget> {
    let mut all = BTreeMap::new();
    walk(window.upcast_ref(), &mut |widget| {
        all.insert(widget.as_ptr() as usize, widget.clone());
    });
    all
}

/// The text a widget gives a label that points at it: a `Label` text, else its own name.
pub(super) fn text_of_target(target: &gtk4::Widget) -> String {
    if let Some(label) = target.downcast_ref::<gtk4::Label>() {
        return label.text().to_string();
    }
    accessible_property_text(target, gtk4::AccessibleProperty::Label).unwrap_or_default()
}

/// The name a button, check button or similar control takes from its content.
fn content_name(widget: &gtk4::Widget) -> String {
    if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
        if let Some(label) = button.label().filter(|label| !label.is_empty()) {
            return label.to_string();
        }
    } else if let Some(check) = widget.downcast_ref::<gtk4::CheckButton>() {
        if let Some(label) = check.label().filter(|label| !label.is_empty()) {
            return label.to_string();
        }
    } else if !widget.is::<gtk4::MenuButton>() {
        return String::new();
    }
    let mut text = String::new();
    walk(widget, &mut |inner| {
        if text.is_empty()
            && let Some(label) = inner.downcast_ref::<gtk4::Label>()
        {
            text = label.text().to_string();
        }
    });
    text
}

/// The accessible name of `widget` as a reader composes it: the `Label` property, else the
/// labels it is labelled by, else the title of a libadwaita row, else its content.
fn accessible_name(widget: &gtk4::Widget, by_address: &BTreeMap<usize, gtk4::Widget>) -> String {
    if let Some(label) = accessible_property_text(widget, gtk4::AccessibleProperty::Label)
        .filter(|label| !label.is_empty())
    {
        return label;
    }
    if let Some(targets) = accessible_relation_targets(widget, gtk4::AccessibleRelation::LabelledBy)
    {
        let joined = targets
            .iter()
            .filter_map(|address| by_address.get(address))
            .map(text_of_target)
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.trim().is_empty() {
            return joined;
        }
    }
    if super::is_titled_row(widget) {
        return widget.property::<String>("title");
    }
    content_name(widget)
}

/// The accessible description: the `Description` property, else the described-by targets.
fn accessible_description(
    widget: &gtk4::Widget,
    by_address: &BTreeMap<usize, gtk4::Widget>,
) -> String {
    if let Some(text) = accessible_property_text(widget, gtk4::AccessibleProperty::Description)
        .filter(|text| !text.is_empty())
    {
        return text;
    }
    accessible_relation_targets(widget, gtk4::AccessibleRelation::DescribedBy)
        .unwrap_or_default()
        .iter()
        .filter_map(|address| by_address.get(address))
        .map(text_of_target)
        .collect::<Vec<_>>()
        .join(" ")
}

/// How a violation names its widget.
fn subject(widget: &gtk4::Widget, name: &str) -> String {
    let anchor = widget.widget_name();
    let anchor = if anchor == widget.type_().name() {
        String::new()
    } else {
        format!(" #{anchor}")
    };
    format!("{}{anchor} {name:?}", widget.type_().name())
}

/// Walks the window with Tab, or Shift+Tab, as the keyboard does, and returns the focus stops
/// in order.
pub fn tab_stops(window: &gtk4::Window, direction: gtk4::DirectionType) -> Vec<gtk4::Widget> {
    gtk4::prelude::GtkWindowExt::set_focus(window, None::<&gtk4::Widget>);
    let mut stops: Vec<gtk4::Widget> = Vec::new();
    for _ in 0..2000 {
        if !window.child_focus(direction) {
            break;
        }
        let Some(focus) = gtk4::prelude::GtkWindowExt::focus(window) else {
            break;
        };
        if stops.contains(&focus) {
            break;
        }
        stops.push(focus);
    }
    gtk4::prelude::GtkWindowExt::set_focus(window, None::<&gtk4::Widget>);
    stops
}

/// What each Tab stop shows: the first label in it.
pub fn stop_labels(window: &gtk4::Window, direction: gtk4::DirectionType) -> Vec<String> {
    tab_stops(window, direction)
        .iter()
        .map(|stop| {
            let mut label = None;
            walk(stop, &mut |inner| {
                if label.is_none()
                    && let Some(text) = inner.downcast_ref::<gtk4::Label>()
                    && text.is_visible()
                {
                    label = Some(text.text().to_string());
                }
            });
            label.unwrap_or_else(|| stop.type_().name().to_owned())
        })
        .collect()
}

/// A button, a card whose one row holds a wrapping line of text and a button, and a button.
pub fn text_flow_in_a_row() -> Tree {
    let root = NodeId::root(Surface::Preferences);
    let card = root.child("card");
    let row = card.child("row");
    let line = row.child("line");
    let button = |id: NodeId, text: &str| {
        TreeNode::new(id, NodeKind::Button).with_text(TextRef::verbatim(text))
    };
    let flow = TreeNode::new(line.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            wrap: true,
            compact: Compact::Stack,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(["Alt", "+"].map(|text| {
            TreeNode::new(line.child(text), NodeKind::Info).with_text(TextRef::verbatim(text))
        }));
    let row = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(flow)
        .with_child(button(row.child("link"), "link"));
    Tree::of(TreeNode::new(root.clone(), NodeKind::Group).with_children([
        button(root.child("before"), "before"),
        TreeNode::new(card, NodeKind::Card).with_child(row),
        button(root.child("after"), "after"),
    ]))
}

/// Puts the focus on each catalog card Tab stops on, presses Return and Space there, and
/// answers how many cards were stops.
pub fn press_card_stops(window: &gtk4::Window) -> usize {
    use gtk4::glib::translate::IntoGlib;
    let cards: Vec<_> = tab_stops(window, gtk4::DirectionType::TabForward)
        .into_iter()
        .filter(|stop| stop.has_css_class("tessera-catalog-card"))
        .collect();
    for card in &cards {
        gtk4::prelude::GtkWindowExt::set_focus(window, Some(card));
        let controllers = card.observe_controllers();
        for keys in (0..controllers.n_items())
            .filter_map(|at| controllers.item(at))
            .filter_map(|item| item.downcast::<gtk4::EventControllerKey>().ok())
        {
            for key in [gtk4::gdk::Key::Return, gtk4::gdk::Key::space] {
                keys.emit_by_name::<bool>(
                    "key-pressed",
                    &[&key.into_glib(), &0u32, &gtk4::gdk::ModifierType::empty()],
                );
            }
        }
    }
    cards.len()
}

/// The grid of cards of the sheet that adds a layout.
pub fn add_layout_catalog() -> (Tree, usize) {
    let outside = &tessera_core::layout::LayoutId::ALL[..5];
    let sheet = tessera_ui::preferences::pages::dialogs::add_to_cycle(
        &NodeId::root(Surface::Preferences),
        outside,
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    fn has_card(node: &TreeNode) -> bool {
        node.look == tessera_ui::toolkit::component::Look::CatalogCard
            || node.children.iter().any(has_card)
    }
    let catalog = sheet
        .children
        .into_iter()
        .find(has_card)
        .expect("the catalog of the sheet");
    (Tree::of(catalog), outside.len())
}

/// Whether `widget`, or something inside it, can take the focus.
fn takes_focus(widget: &gtk4::Widget) -> bool {
    let mut focusable = false;
    walk(widget, &mut |inner| focusable |= inner.is_focusable());
    focusable
}

/// The name a reader hears for `widget`, with its labels looked up in `window`.
pub fn reader_name(window: &gtk4::Window, widget: &gtk4::Widget) -> String {
    accessible_name(widget, &widgets_by_address(window))
}

/// Each control under `root` (`root` included) with the name a reader hears for it.
pub fn control_names(window: &gtk4::Window, root: &gtk4::Widget) -> Vec<(gtk4::Widget, String)> {
    let by_address = widgets_by_address(window);
    controls_in(root)
        .into_iter()
        .map(|control| {
            let name = accessible_name(&control, &by_address);
            (control, name)
        })
        .collect()
}

/// Every rule over `page`, the visible content of `window`.
pub fn audit_page(window: &gtk4::Window, page: &gtk4::Widget) -> Vec<Violation> {
    let by_address = widgets_by_address(window);
    let controls = controls_in(page);
    let mut found = Vec::new();
    let mut push = |rule, subject: String| found.push(Violation { rule, subject });

    // Names: every control, shown or not (a hidden one shows later).
    let named: Vec<(gtk4::Widget, String, String)> = controls
        .iter()
        .map(|control| {
            (
                control.clone(),
                accessible_name(control, &by_address),
                accessible_description(control, &by_address),
            )
        })
        .collect();
    for (control, name, _) in &named {
        if name.trim().is_empty() {
            push(Rule::UnnamedControl, subject(control, name));
        }
    }

    // Headings. A heading without text is not announced, so it needs no role.
    walk(page, &mut |widget| {
        let Some(label) = widget.downcast_ref::<gtk4::Label>() else {
            return;
        };
        let heading = label.has_css_class("heading")
            || (1..=4).any(|level| label.has_css_class(&format!("title-{level}")));
        if heading
            && !label.text().is_empty()
            && (widget.accessible_role() != gtk4::AccessibleRole::Heading
                || accessible_level(widget).is_none_or(|level| level < 1))
        {
            push(
                Rule::HeadingSemantics,
                subject(widget, label.text().as_str()),
            );
        }
    });

    // Duplicates among the controls a reader can reach: the mapped ones.
    let mut groups = BTreeMap::<(String, String), Vec<&gtk4::Widget>>::new();
    for (control, name, description) in &named {
        if control.is_mapped() && !name.trim().is_empty() {
            groups
                .entry((name.clone(), description.clone()))
                .or_default()
                .push(control);
        }
    }
    for ((name, description), members) in &groups {
        if members.len() > 1 {
            push(
                Rule::DuplicateControl,
                format!(
                    "{} controls named {name:?} (description {description:?}): {}",
                    members.len(),
                    members
                        .iter()
                        .map(|member| member.type_().name())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
    }

    // Relations and double naming, on every widget of the page.
    let mut page_widgets = BTreeSet::new();
    walk(page, &mut |widget| {
        page_widgets.insert(widget.as_ptr() as usize);
    });
    walk(page, &mut |widget| {
        let labelled_by = accessible_relation_targets(widget, gtk4::AccessibleRelation::LabelledBy);
        let described_by =
            accessible_relation_targets(widget, gtk4::AccessibleRelation::DescribedBy);
        for (kind, targets) in [
            ("labelled-by", &labelled_by),
            ("described-by", &described_by),
        ] {
            for address in targets.iter().flat_map(|targets| targets.iter()) {
                if !by_address.contains_key(address) {
                    push(
                        Rule::RelationTarget,
                        format!(
                            "{} {kind} a widget that is not in the window",
                            subject(widget, "")
                        ),
                    );
                } else if !page_widgets.contains(address) {
                    push(
                        Rule::RelationTarget,
                        format!(
                            "{} {kind} {} outside its page",
                            subject(widget, ""),
                            subject(&by_address[address], &text_of_target(&by_address[address])),
                        ),
                    );
                }
            }
        }
        let has_label = accessible_property_text(widget, gtk4::AccessibleProperty::Label)
            .is_some_and(|label| !label.is_empty());
        if has_label && labelled_by.is_some_and(|targets| !targets.is_empty()) {
            push(
                Rule::DoubleNaming,
                subject(widget, &accessible_name(widget, &by_address)),
            );
        }
    });

    // Target size of shown buttons.
    for (control, name, _) in &named {
        // The widget box is the real hit area; `width()` is the content box, without CSS padding and border.
        let (hit_width, hit_height) = control.compute_bounds(control).map_or((0, 0), |b| {
            (b.width().round() as i32, b.height().round() as i32)
        });
        if control.is::<gtk4::Button>()
            && control.is_mapped()
            && (hit_width < MIN_TARGET || hit_height < MIN_TARGET)
        {
            push(
                Rule::TargetSize,
                format!("{} is {hit_width}x{hit_height} px", subject(control, name)),
            );
        }
    }

    // Tab reachability of the controls that can be focused. A radio group is
    // one Tab stop: its other members are reached with the arrow keys.
    let stops = tab_stops(window, gtk4::DirectionType::TabForward);
    let is_stop = |control: &gtk4::Widget| {
        stops
            .iter()
            .any(|stop| stop == control || stop.is_ancestor(control) || control.is_ancestor(stop))
    };
    for (control, name, _) in &named {
        let radio_mate_is_stop = control.is::<gtk4::CheckButton>()
            && control
                .ancestor(gtk4::ListBox::static_type())
                // A bare group of the core's tree holds its radios in a box of their own.
                .or_else(|| control.parent())
                .is_some_and(|list| {
                    named.iter().any(|(other, _, _)| {
                        other != control
                            && other.is::<gtk4::CheckButton>()
                            && other.is_ancestor(&list)
                            && is_stop(other)
                    })
                });
        if control.is_mapped()
            && control.is_sensitive()
            && takes_focus(control)
            && !is_stop(control)
            && !radio_mate_is_stop
        {
            push(Rule::TabReachability, subject(control, name));
        }
    }

    found
}

/// Shows `section` in the window stack and audits its page.
pub fn audit_section(window: &gtk4::Window, section: SectionId) -> Vec<Violation> {
    let stack = find_stack(window.upcast_ref()).expect("the window has its section stack");
    // A running transition keeps the page that is leaving mapped and focusable.
    stack.set_transition_type(gtk4::StackTransitionType::None);
    stack.set_visible_child_name(section.id());
    settle_for(5, std::time::Duration::from_millis(20));
    let page = stack
        .child_by_name(section.id())
        .unwrap_or_else(|| panic!("missing page for {section:?}"));
    audit_page(window, &page)
}

/// Fails when any page of `look` broke a rule, listing every violation.
pub fn assert_no_violations(look: &str, found: &BTreeMap<SectionId, Vec<Violation>>) {
    let broken: Vec<String> = found
        .iter()
        .flat_map(|(section, violations)| {
            violations.iter().map(move |violation| {
                format!("{section:?} {:?}: {}", violation.rule, violation.subject)
            })
        })
        .collect();
    assert!(
        broken.is_empty(),
        "[{look}] accessibility audit.\nviolations:\n  {}",
        broken.join("\n  ")
    );
}
