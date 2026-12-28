// SPDX-License-Identifier: GPL-3.0-or-later
//! Cards, groups and folds.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSBox, NSImageView, NSLayoutConstraint, NSView};

use objc2_core_foundation::{CGRect, CGSize};
use tessera_ui::toolkit::component::{GroupFrame, Look, MonitorTopology, NodeKind};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{FoldHeader, TranslationTable};
use tessera_ui::toolkit::names::Color;

use super::board::wraps;
use super::chip::scheme_color;
use super::factory::AppKitFactory;
use super::native::{Built, Native, Slot};
use super::peer::AppKitPeer;
use super::target::ControlTarget;
use crate::peers::helpers::{child, container};
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};

/// The topology picture kept by its group peer.
pub(super) struct TopologyView {
    image: Retained<NSImageView>,
    aspect: RefCell<Retained<NSLayoutConstraint>>,
}

impl TopologyView {
    pub(super) fn update(
        &self,
        topology: &MonitorTopology,
        aspect: f64,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) {
        self.image
            .setImage(Some(&crate::preferences::pictures::topology_image(
                topology.clone(),
                aspect,
                drawn,
            )));

        self.aspect.borrow().setActive(false);
        let constraint = self
            .image
            .heightAnchor()
            .constraintEqualToAnchor_multiplier(&self.image.widthAnchor(), aspect);
        constraint.setActive(true);
        self.aspect.replace(constraint);
    }
}

/// Pins `content` in `card` from the top: a card the board stretches to the height of its line
/// keeps what it holds at the height each part needs, one under the other as the core stands
/// them, and the room the line gives it stays under them. The card is never shorter than its
/// content and the padding, which is what it needs when the board asks for its size.
fn top_packed(card: &NSView, content: &NSView, horizontal: f64, vertical: f64) {
    card.addSubview(content);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    widgets::activate(&[
        content
            .topAnchor()
            .constraintEqualToAnchor_constant(&card.topAnchor(), vertical),
        card.heightAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(&content.heightAnchor(), 2.0 * vertical),
        content
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&card.leadingAnchor(), horizontal),
        content
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&card.trailingAnchor(), -horizontal),
    ]);
}

impl AppKitFactory {
    fn topology_group(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let topology = node
            .monitor_topology
            .as_ref()
            .expect("topology group has monitor data");
        let aspect = node
            .preview
            .as_ref()
            .map_or_else(|| topology.aspect(), |frame| frame.aspect);
        let image = objc2_app_kit::NSImageView::new(self.mtm);
        image.setImageScaling(objc2_app_kit::NSImageScaling::ScaleProportionallyUpOrDown);
        image.setAccessibilityElement(false);

        let wrapper = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        let children = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        wrapper.addArrangedSubview(&image);
        wrapper.addArrangedSubview(&children);
        widgets::activate(&[image
            .widthAnchor()
            .constraintEqualToAnchor(&wrapper.widthAnchor())]);
        let ratio = image
            .heightAnchor()
            .constraintEqualToAnchor_multiplier(&image.widthAnchor(), aspect);
        ratio.setActive(true);
        let owner = TopologyView {
            image,
            aspect: RefCell::new(ratio),
        };
        owner.update(topology, aspect, *node.drawn);

        self.peer(
            node,
            NodeKind::Group,
            Built {
                native: Native::View(Retained::into_super(wrapper)),
                slot: Some(Slot::Stack(children)),
                owner: Some(Box::new(owner)),
            },
        )
    }

    /// A framed group is led by its heading; a bare one only holds its children (the title that
    /// names it is its accessibility label), except a flow, whose heading stands over its board.
    /// The tree declares which (`ResolvedNode::frame`); the peer never works it out again.
    pub(super) fn realize_group(&mut self, node: &ResolvedNode) -> AppKitPeer {
        if let Some(surface) = self.surface_of(node) {
            return self.surfaced(node, surface);
        }
        if node.monitor_topology.is_some() {
            return self.topology_group(node);
        }
        // A fold is `NodeKind::Fold`, built by `fold`; a plain group is a stack.
        let titled = (node.text.is_some()
            && (node.frame == GroupFrame::Framed || container(node).trail))
            || wraps(node)
            || node.look == Look::Headed
            // The title of a form group is bare of a frame, and still stands over its parts.
            || (node.look == Look::FormHeading && node.text.is_some());
        if titled {
            self.titled(node, NodeKind::Group)
        } else {
            self.container(node, NodeKind::Group)
        }
    }

    /// The surface a group draws behind what it holds, as its look declares: the card of the
    /// test of the rules, the brand-soft box of its verdict, the field box of the windows a rule
    /// reaches. `None` for a group with no surface of its own.
    fn surface_of(&self, node: &ResolvedNode) -> Option<Retained<NSView>> {
        let drawn = &*node.drawn;
        let fill = match node.look {
            Look::Tester => return Some(widgets::card(self.mtm, drawn)),
            Look::SelectionBar => {
                let bar = widgets::card(self.mtm, drawn);
                let areas = &drawn.areas;
                // `.bulk`: outlined in the accent and lifted off the page by a black shadow.
                if let Some(card) = bar.downcast_ref::<NSBox>() {
                    card.setBorderWidth(f64::from(areas.bar_outline_width));
                    card.setBorderColor(&super::accent_color());
                }
                bar.setWantsLayer(true);
                if let Some(layer) = bar.layer() {
                    let shade = areas.bar_shadow_color;
                    let shade = crate::thumbnail::srgb([shade.0, shade.1, shade.2], 1.0);
                    layer.setShadowColor(Some(&shade.CGColor()));
                    layer.setShadowOpacity(f32::from(areas.bar_shadow_alpha_percent) / 100.0);
                    // AppKit's layer has y up; the drawn offset is down.
                    layer.setShadowOffset(CGSize::new(0.0, -f64::from(areas.bar_shadow_offset_y)));
                    // A CSS blur spreads twice as far as a layer's shadow radius.
                    layer.setShadowRadius(f64::from(areas.bar_shadow_blur) / 2.0);
                }
                return Some(bar);
            }
            Look::Verdict => {
                // The fill of the verdict's level, read from the scheme the view is drawn in.
                let (drawn, level) = (*drawn, node.level);
                super::helpers::dynamic_spec_color(move |dark| {
                    let scheme = if dark { &drawn.dark } else { &drawn.light };
                    let mut fill = scheme.verdict_fill(level);
                    fill.alpha = drawn.rules.verdict_fill_alpha_percent;
                    fill
                })
            }
            Look::Reach => scheme_color(drawn, |scheme| scheme.inset_fill),
            Look::Plain
            | Look::IconTile
            | Look::Checkbox
            | Look::CaptionedCheckbox
            | Look::Tag(_)
            | Look::NavBadge(_)
            | Look::Keycap
            | Look::Here
            | Look::MonitorScope
            | Look::MonitorScopeHead
            | Look::AreaCard
            | Look::WindowRow
            | Look::ListFilter
            | Look::SearchField
            | Look::EmptyList
            | Look::RowList
            | Look::AddRow
            | Look::RuleRow
            | Look::Effect
            | Look::Code
            | Look::Command
            | Look::Segmented
            | Look::Levels
            | Look::Carded
            | Look::FormRow
            | Look::ShortcutRow
            | Look::ReadRow
            | Look::Pad
            | Look::Identity
            | Look::Help
            | Look::BannerDetail
            | Look::BannerTitle
            | Look::StatusBanner
            | Look::StatusLine
            | Look::Boxed
            | Look::CycleRow
            | Look::MatrixRow
            | Look::MatrixHead
            | Look::CatalogCard
            | Look::Catalog
            | Look::ReachItem
            | Look::FormHeading
            | Look::Borderless
            | Look::Muted
            | Look::KnobLine
            | Look::Detail
            | Look::Knobs
            | Look::Actions
            | Look::Knob
            | Look::Headed
            | Look::Report
            | Look::CardEdge
            | Look::TesterTitle
            | Look::VerdictLines
            | Look::VerdictLine => return None,
        };
        let surface = NSBox::initWithFrame(NSBox::alloc(self.mtm), CGRect::ZERO);
        // Both boxes round their corners as a control does (`--r-ctl`).
        let radius = f64::from(drawn.control_radius);
        widgets::style_surface(&surface, Some(&fill), None, Some(radius));
        Some(Retained::into_super(surface))
    }

    /// A group drawn on `surface`: the stack that holds its children fills the surface, and
    /// the tree's padding of the group insets them from its edges.
    fn surfaced(&mut self, node: &ResolvedNode, surface: Retained<NSView>) -> AppKitPeer {
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        widgets::pad_content(&surface, &stack, 0.0, 0.0);
        let built = Built::view(surface).with_slot(Slot::Stack(stack));
        self.peer(node, NodeKind::Group, built)
    }

    // a card is one drawn node, with the structure and the `card` of the
    // `DrawnValues` of `tessera-ui`, so it looks the same in every library.
    pub(super) fn realize_card(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        // The card reports a press on itself: the tree says what a press on it means.
        let card = widgets::pressable_card(
            self.mtm,
            widgets::CardPress {
                events: Rc::clone(&self.events),
                id: node.id.clone(),
            },
            &node.drawn,
        );
        // A card of the catalog is a field-coloured tile with no outline (`.catalog button`).
        if node.look == Look::CatalogCard
            && let Some(tile) = card.downcast_ref::<NSBox>()
        {
            tile.setFillColor(&super::helpers::system_color(Color::Field));
            tile.setBorderWidth(0.0);
        }
        // An `NSBox` sizes nothing from an Auto Layout content view: the stack is pinned to the
        // card, so the card is as tall as its rows and as wide as the column that holds it.
        // A card that names no padding holds its rows edge to edge (`Solver::pad`).
        let padding = match node.drawn.look_box(node.look) {
            Some(look) => (look.padding_inline, look.padding_block),
            None => container(node).pad_name.map_or((0, 0), |_| {
                (
                    node.drawn.card.padding_inline,
                    node.drawn.card.padding_block,
                )
            }),
        };
        if node.look == Look::AreaCard {
            top_packed(&card, &stack, f64::from(padding.0), f64::from(padding.1));
        } else {
            widgets::pad_content(&card, &stack, f64::from(padding.0), f64::from(padding.1));
        }
        // A status card leads with the glyph of its level, centred in the room its stack keeps
        // at its start.
        if node.look == Look::StatusBanner
            && let Some(symbol) = node.symbol
        {
            let glyph = self.level_glyph(node, symbol);
            glyph.setTranslatesAutoresizingMaskIntoConstraints(false);
            stack.addSubview(&glyph);
            widgets::activate(&[
                glyph
                    .leadingAnchor()
                    .constraintEqualToAnchor(&stack.leadingAnchor()),
                glyph
                    .centerYAnchor()
                    .constraintEqualToAnchor(&stack.centerYAnchor()),
            ]);
        }
        // A card is never shorter than the least height its look or its node names, as the
        // resolver lays it out (`Solver::content_size`).
        let least = match node
            .drawn
            .look_box(node.look)
            .and_then(|look| look.min_height)
        {
            Some(least) => least,
            None => node
                .layout
                .min_height
                .map_or(0, |name| self.table.metric(name)),
        };
        if least > 0 {
            card.heightAnchor()
                .constraintGreaterThanOrEqualToConstant(f64::from(least))
                .setActive(true);
        }
        let built = Built::view(card).with_slot(Slot::Stack(stack));
        self.peer(node, NodeKind::Card, built)
    }

    /// The card around the rows of a list: it cuts them at its round corners.
    pub(super) fn list_card(&self, node: &ResolvedNode) -> Retained<NSView> {
        let card = widgets::card(self.mtm, &node.drawn);
        card.setWantsLayer(true);
        if let Some(layer) = card.layer() {
            layer.setCornerRadius(f64::from(node.drawn.card.radius));
            layer.setMasksToBounds(true);
        }
        card
    }

    /// A list the core draws as one card (`Look::RowList`): the rows hold the card edge to edge
    /// and pad themselves.
    pub(super) fn realize_row_list(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let surface = self.list_card(node);
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        widgets::pad_content(&surface, &stack, 0.0, 0.0);
        let built = Built::view(surface).with_slot(Slot::Stack(stack));
        self.peer(node, NodeKind::List, built)
    }

    /// A node of kind `kind` that stands in a card of its own (`Look::Carded`): the card holds
    /// the stack of its children as a card of the tree does.
    pub(super) fn carded(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        let card = widgets::card(self.mtm, &node.drawn);
        // The room inside is the inset the node declares for its stack.
        widgets::pad_content(&card, &stack, 0.0, 0.0);
        self.peer(node, kind, Built::view(card).with_slot(Slot::Stack(stack)))
    }

    pub(super) fn realize_fold(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let body = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        let row = crate::preferences::widgets::fold::fold_row(
            self.mtm,
            &body,
            &child(node).header.unwrap_or(FoldHeader::STANDARD),
        );
        // The arrow reports a press on the fold: the core flips the state and builds the tree
        // again, which `apply` draws.
        let target = ControlTarget::wire(row.arrow(), node, NodeKind::Button, &self.events, None);
        // A fold the tree declares carded stands in a card that holds the header and the body.
        let outer = if node.look == Look::Carded {
            // A press on the card is a press on the fold, as the press on its arrow is.
            let card = widgets::pressable_card(
                self.mtm,
                widgets::CardPress {
                    events: Rc::clone(&self.events),
                    id: node.id.clone(),
                },
                &node.drawn,
            );
            // The core declares no padding for a fold: the header row has its own.
            widgets::pad_content(&card, &row.view, 0.0, 0.0);
            card
        } else {
            row.view.clone()
        };
        let built = Built {
            native: Native::View(outer),
            slot: Some(Slot::Headed(body)),
            owner: Some(Box::new((row, target))),
        };
        self.peer(node, NodeKind::Fold, built)
    }
}
