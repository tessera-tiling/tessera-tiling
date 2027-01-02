// SPDX-License-Identifier: GPL-3.0-or-later
//! `AppKitPeer`: one native peer per node, and the lifecycle the realizer drives.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSColor, NSLayoutConstraint, NSStackView, NSView,
};
use objc2_foundation::{NSArray, NSString};
use tessera_ui::toolkit::component::{Live, NodeKind};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Region, TranslationTable};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::profile::Profile;

use super::apply::radio_buttons;
use super::native::{Native, Scene, Slot, number_object};
use crate::preferences::widgets;
use crate::profile::AppKitProfile;
use tessera_ui_tables::macos::AppKitTable;

/// The peer of one node: the native object, and the place it holds among its siblings.
pub struct AppKitPeer {
    pub(super) id: NodeId,
    /// The margin between the frame of the node and the room its container gives it, as the
    /// core declares it.
    pub(super) margin: u32,
    /// Whether the node stands flush: no margin, a heading gap under the title of its group.
    pub(super) flush: bool,
    /// Whether the core centres the node across its vertical container when it is narrower
    /// than the room it gets.
    pub(super) centered: bool,
    /// Whether the core stands the node before the title of its row, at the start of the line.
    pub(super) before_title: bool,
    /// The widest the core lets the node grow, when it declares a cap.
    pub(super) max_width: Option<Measure>,
    /// Whether the node rests at the width it is drawn at, and takes none of the room its
    /// container stretches its children into (a number box with no fill).
    pub(super) rests: bool,
    /// Whether the node takes the whole line across its parent (`Span::Full`).
    pub(super) spans: bool,
    /// Whether the core keeps the node with the child before it, on the same line.
    pub(super) keeps_with_previous: bool,
    pub(super) kind: NodeKind,
    pub(super) parent: Option<NodeId>,
    /// The band of the parent the node belongs to: where a split window puts it.
    pub(super) region: Region,
    pub(super) scene: Rc<RefCell<Scene>>,
    pub(super) native: Native,
    pub(super) table: AppKitTable,
    /// The space the node names before itself, which replaces the gap of its stack there.
    pub(super) lead: Cell<Option<Spacing>>,
    /// The role of the node's own text: the line the core measures the node with
    /// (`layout::title_band`).
    pub(super) text_role: Cell<Option<Text>>,
    /// The constraint that gives the node the band of its own role, while it has one.
    pub(super) band: RefCell<Option<Retained<NSLayoutConstraint>>>,
    /// Whether the core draws a line above the node when it is not the first of its parent.
    pub(super) divider: Cell<bool>,
    /// The space between that line and the node (`LayoutSpec::divider_pad`).
    pub(super) divider_pad: Cell<Option<Spacing>>,
    /// Whether the node's own box holds the room of the line above it (`DrawnValues::look_top`),
    /// so the space before the node holds none of it.
    pub(super) rule_inside: Cell<bool>,
    /// The line above the node, while it has one.
    pub(super) rule: RefCell<Option<Retained<NSBox>>>,
    /// The node that groups this radio with the radios beside it, as the node declares it.
    pub(super) radio_group: Option<NodeId>,
    /// What the tooltip of the disabled control says, to take it away once the control is
    /// enabled again.
    pub(super) reason: RefCell<Option<String>>,
    /// Whether the peer gave its control an accessibility help, to take it away once the node has
    /// no description.
    pub(super) described: Cell<bool>,
    pub(super) _owner: Option<Box<dyn Any>>,
}

impl Peer for AppKitPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.apply(node);
    }

    fn move_to(&mut self, index: usize) {
        self.detach();
        self.place(index);
    }

    fn announce(&mut self, text: &str, live: Live) {
        if let Some(view) = self.native.outer() {
            use tessera_ui::ScreenReaderAnnouncer;
            crate::announce::AppKitAnnouncer(view).announce(text, live);
        }
    }

    fn remove(&mut self) {
        self.detach();
        if self.kind == NodeKind::Radio {
            self.join_radio_group();
        }
        let mut scene = self.scene.borrow_mut();
        scene.made.retain(|record| record.id != self.id);
        scene.slots.remove(&self.id);
        scene.views.remove(&self.id);
        scene.parents.remove(&self.id);
        scene.margins.remove(&self.id);
        scene.note_insets.remove(&self.id);
        scene.floating.remove(&self.id);
        scene.escapes.remove(&self.id);
        scene.enters.remove(&self.id);
        scene.footer_spacers.remove(&self.id);
        scene.dialog_buttons.remove(&self.id);
        scene.heads.remove(&self.id);
        scene.described.remove(&self.id);
        scene.chip_columns.remove(&self.id);
        scene.chip_notes.remove(&self.id);
        scene.chip_notes.retain(|_, chip| chip != &self.id);
    }
}

impl AppKitPeer {
    pub(super) fn slot(&self) -> Option<Slot> {
        self.scene.borrow().slots.get(&self.id).cloned()
    }

    /// The role of the node's own text: the line the core measures the node with, the body
    /// line where the node names none (`layout::title_band`).
    pub(super) fn line_role(&self) -> Text {
        self.text_role.get().unwrap_or(Text::Body)
    }

    pub(super) fn parent_slot(&self) -> Option<Slot> {
        let scene = self.scene.borrow();
        scene.slots.get(self.parent.as_ref()?).cloned()
    }

    /// A view whose class reports no accessibility role of its own (a stack, a plain board, a
    /// sidebar row) takes the role the profile names for its kind; a control keeps its native
    /// one.
    pub(super) fn name_role(&self, kind: NodeKind) {
        let view: &NSView = match &self.native {
            Native::View(view) => view,
            Native::Row { cell, .. } => cell,
            Native::Number { knob, field, .. } => number_object(knob.as_ref(), field),
            Native::Captioned { switch, .. } => switch,
            Native::Titled {
                text: true, label, ..
            } => label,
            Native::Titled { outer, .. } => outer,
            _ => return,
        };
        if view
            .accessibilityRole()
            .is_none_or(|role| role.to_string() == "AXUnknown")
        {
            let role = AppKitProfile::role(kind).ax_role.as_ax_str();
            view.setAccessibilityRole(Some(&NSString::from_str(role)));
        }
    }

    /// Names the native control of a row with the identifier the node declares, for the search
    /// jump and the accessibility tree; the box beside a knob takes the one of its own, and a
    /// box with no knob takes the node's.
    pub(super) fn name(&self, node: &ResolvedNode) {
        let Some(id) = &node.automation_id else {
            return;
        };
        let set = |view: &NSView, name: &str| {
            view.setAccessibilityIdentifier(Some(&NSString::from_str(name)));
        };
        match &self.native {
            Native::View(view) => set(view, id),
            Native::Captioned { switch, .. } => set(switch, id),
            Native::Number {
                knob: Some(knob),
                field,
                ..
            } => {
                set(&knob.slider, id);
                if let Some(value) = &node.value_automation_id {
                    set(field, value);
                }
            }
            Native::Number { field, .. } => set(field, id),
            _ => {}
        }
    }

    /// Shows why a control is off as its tooltip: the core's `disabled_reason`, not a text of
    /// the library. Once the control is on again the tooltip it had goes back.
    pub(super) fn show_reason(&self, node: &ResolvedNode) {
        let views: Vec<&NSView> = match &self.native {
            Native::View(view) => vec![view],
            Native::Captioned { switch, .. } => vec![switch],
            Native::Number { .. } => self
                .native
                .number_controls()
                .into_iter()
                .map(|control| -> &NSView { control })
                .collect(),
            _ => return,
        };
        let reason = node.disabled_reason.as_deref().filter(|_| !node.enabled);
        let shown = self.reason.replace(reason.map(str::to_owned));
        for view in views {
            match (reason, &shown) {
                (Some(reason), _) => view.setToolTip(Some(&NSString::from_str(reason))),
                // `set_text` already put the tooltip of a button back; any other is cleared.
                (None, Some(shown))
                    if view.toolTip().is_some_and(|tip| tip.to_string() == *shown) =>
                {
                    view.setToolTip(None);
                }
                _ => {}
            }
        }
    }

    /// Realizes the `lead` of the node: the space before it replaces the gap of the stack, which
    /// AppKit keeps on the view before it. The first child has no space before it.
    // shortcut: a sibling inserted before a node with a lead leaves that lead on the old
    // predecessor; the realizer appends in order, upgrade if inserts in the middle appear.
    pub(super) fn space_before(&self) {
        let (Some(view), Some(slot)) = (self.native.outer(), self.parent_slot()) else {
            return;
        };
        // A child at the foot of a scrolled list stands under the rows, in a stack of its own.
        if let Slot::Scrolled { rows, sticky } = &slot
            && self.scene.borrow().sticky.contains(&self.id)
        {
            self.rule_over_foot(rows, sticky, view);
            return;
        }
        let Some(stack) = slot.stack(self.region) else {
            return;
        };
        let first = usize::from(matches!(slot, Slot::Titled(_)));
        let views = stack.arrangedSubviews();
        let Some(at) = views.iter().position(|sibling| &*sibling == view) else {
            return;
        };
        // The first child of a titled group stands in the band under the title, which keeps no
        // gap of its own: the lead of the child and its margin grow the space there, and a flush
        // child keeps the heading gap (`layout::space_before`).
        let under_title = first == 1 && at == first;
        // The first child of a fold stands under its header: its line is drawn there, in the
        // room the top of the body keeps for it (`layout::space_before`, `.fold>.row`).
        let headed = matches!(slot, Slot::Headed(_));
        self.set_rule(stack, view, self.divider.get() && (at > first || headed));
        // The first child of a fold stands under its header: the room the line above it
        // takes is kept by the body of the fold (`layout::space_before`, `.fold>.row`).
        if headed && at == 0 {
            self.under_header(stack);
        }
        if at < first
            || (at == first
                && !(under_title && (self.margin > 0 || self.flush || self.lead.get().is_some())))
        {
            return;
        }
        let space = if under_title {
            if self.flush {
                f64::from(self.table.spacing(Spacing::Heading))
            } else {
                self.lead
                    .get()
                    .map_or(0.0, |lead| f64::from(self.table.spacing(lead)))
            }
        } else {
            // The room the core resolves before the node: its own lead, else the gap of the
            // stack, and the room the line above it takes (`layout::space_before`).
            let gap = self
                .lead
                .get()
                .map_or(stack.spacing(), |name| f64::from(self.table.spacing(name)));
            gap + self.divider_room()
        };
        // A card or a failure strip keeps its margin outside its frame and inside its parent,
        // on every side (`layout::space_before`; `solve` places it at `rect.inset(margin)`): the
        // space between two siblings grows by the margin of each. `fit` holds the margin at the
        // end and the sides of the stack.
        let before = views.objectAtIndex(at - 1);
        let scene = self.scene.borrow();
        let previous = scene
            .views
            .iter()
            .find(|(_, view)| **view == before)
            .and_then(|(id, _)| scene.margins.get(id).copied())
            .unwrap_or(0);
        drop(scene);
        // A source list stands the gap of its rows apart, and its table splits that gap around
        // each row: half of it already stands above the first row.
        let space = match &self.native {
            Native::SourceList { table, .. } => space - table.intercellSpacing().height / 2.0,
            _ => space,
        };
        // The line above the node is drawn inside the node's own box, but the room it takes is the one the core counts
        // before the node (`layout::divider_space`).
        let space = space + f64::from(self.margin + previous);
        stack.setCustomSpacing_afterView(space, &before);
    }

    /// The room the line above the node takes: the hairline and the space under it, as the
    /// core resolves it (`layout::divider_space`). None for a node with no line above it.
    fn divider_room(&self) -> f64 {
        if !self.divider.get() || self.rule_inside.get() {
            return 0.0;
        }
        let hairline = f64::from(self.table.metric(Measure::Hairline));
        hairline
            + self
                .divider_pad
                .get()
                .map_or(0.0, |pad| f64::from(self.table.spacing(pad)))
    }

    /// The room the top of the body of a fold keeps under its header for the line above its
    /// first child, this node: the line and the space under it, or none when the node keeps the
    /// line inside its own box. The fold keeps it (`Scene::heads`) for when it lays its body out
    /// again.
    fn under_header(&self, body: &NSStackView) {
        let room = self.divider_room();
        let Some(fold) = &self.parent else {
            return;
        };
        let before = self
            .scene
            .borrow_mut()
            .heads
            .insert(fold.clone(), room)
            .unwrap_or(0.0);
        let mut insets = body.edgeInsets();
        insets.top += room - before;
        body.setEdgeInsets(insets);
    }

    /// The line above the first child at the foot of a scrolled list: the rows scroll above it,
    /// so it is not the first child of the list while there is a row. The line fills the space
    /// the list keeps after its scroll view, across the list.
    fn rule_over_foot(&self, rows: &NSStackView, foot: &NSStackView, view: &NSView) {
        // SAFETY: `superview` only reads the view's parent, on the main thread.
        let Some(list) = unsafe { foot.superview() }.and_then(|v| v.downcast::<NSStackView>().ok())
        else {
            return;
        };
        let lead = foot
            .arrangedSubviews()
            .firstObject()
            .is_some_and(|first| &*first == view);
        let shown = lead && self.divider.get() && rows.arrangedSubviews().count() > 0;
        self.set_rule(&list, view, shown);
        if !lead {
            return;
        }
        let views = list.arrangedSubviews();
        let Some(scroll) = views
            .iter()
            .position(|sibling| *sibling == **foot)
            .and_then(|at| at.checked_sub(1))
            .map(|at| views.objectAtIndex(at))
        else {
            return;
        };
        // The line the foot carries at its top keeps the room the core counts before it
        // (`layout::divider_space`).
        list.setCustomSpacing_afterView(list.spacing() + self.divider_room(), &scroll);
    }

    /// The line above the node (`LayoutSpec::divider`): a hairline the node carries at its
    /// own top, as `.row` carries its `border-top` inside its box, so the
    /// line takes no room of its own between the rows. Made once for the row, dropped when
    /// the node keeps no line.
    fn set_rule(&self, stack: &NSStackView, view: &NSView, shown: bool) {
        let mut rule = self.rule.borrow_mut();
        let stale = |line: &Retained<NSBox>| {
            // SAFETY: `superview` only reads the view's parent, on the main thread.
            !shown || unsafe { line.superview() }.is_none_or(|parent| *parent != *view)
        };
        if rule.as_ref().is_some_and(stale)
            && let Some(line) = rule.take()
        {
            line.removeFromSuperview();
        }
        if shown && rule.is_none() {
            let line = NSBox::new(MainThreadMarker::from(stack));
            // A custom box: the system separator draws a dark and a light line, one.
            line.setBoxType(NSBoxType::Custom);
            line.setBorderWidth(0.0);
            line.setFillColor(&NSColor::separatorColor());
            line.setTranslatesAutoresizingMaskIntoConstraints(false);
            view.addSubview(&line);
            let hairline = f64::from(self.table.metric(Measure::Hairline));
            // A line with a space under it (`LayoutSpec::divider_pad`) stands at the top of the
            // room kept before the node, so that the space is between the line and the node.
            let above = self.divider_pad.get().map_or(0.0, |_| self.divider_room());
            widgets::activate(&[
                line.leadingAnchor()
                    .constraintEqualToAnchor(&view.leadingAnchor()),
                line.trailingAnchor()
                    .constraintEqualToAnchor(&view.trailingAnchor()),
                line.topAnchor()
                    .constraintEqualToAnchor_constant(&view.topAnchor(), -above),
                line.heightAnchor().constraintEqualToConstant(hairline),
            ]);
            *rule = Some(line);
        }
    }

    /// The radios of one question are one radio group the system reads: the node above the
    /// radio, or above the option that holds the radio and its help line, which its own text
    /// names (`Native::name`). In the second case the radios sit in stacks of their own, so
    /// the group lists their cells itself.
    pub(super) fn join_radio_group(&self) {
        let scene = self.scene.borrow();
        let Some(group_id) = &self.radio_group else {
            return;
        };
        // An option holds the radio and its help line: the radios then sit in stacks of their own.
        let wrapped = self.parent.as_ref() != Some(group_id);
        let Some(group) = scene.views.get(group_id) else {
            return;
        };
        group.setAccessibilityElement(true);
        group.setAccessibilityRole(Some(&NSString::from_str("AXRadioGroup")));
        if !wrapped {
            return;
        }
        let mut radios = Vec::new();
        radio_buttons(group, &mut radios);
        let cells: Vec<Retained<_>> = radios.iter().filter_map(|radio| radio.cell()).collect();
        let listed: Vec<&AnyObject> = cells.iter().map(|cell| -> &AnyObject { cell }).collect();
        // SAFETY: the cells are the cells of the radios the group holds, and the group is the
        // parent of each; both are plain accessibility setters on the main thread.
        unsafe {
            group.setAccessibilityChildren(Some(&NSArray::from_slice(&listed)));
            for radio in &radios {
                radio.setAccessibilityParent(Some(group));
            }
        }
    }

    fn detach(&self) {
        if let Some(line) = self.rule.take() {
            line.removeFromSuperview();
        }
        match &self.native {
            Native::View(view) => {
                if let Some(column) = self.scene.borrow().chip_columns.get(&self.id) {
                    column.removeFromSuperview();
                } else {
                    view.removeFromSuperview();
                }
            }
            Native::Titled {
                card: Some(card), ..
            } => card.removeFromSuperview(),
            Native::Number { outer, .. }
            | Native::Captioned { outer, .. }
            | Native::Titled { outer, .. } => {
                outer.removeFromSuperview();
            }
            Native::SourceList { scroll, .. } => scroll.removeFromSuperview(),
            Native::Row {
                cell,
                source,
                table,
            } => {
                source.take(cell);
                table.reloadData();
            }
            Native::Window { window, .. } => window.close(),
            Native::Item(item) => {
                // SAFETY: reading the menu an item is in is always valid.
                if let Some(menu) = unsafe { item.menu() } {
                    menu.removeItem(item);
                }
            }
        }
    }
}
