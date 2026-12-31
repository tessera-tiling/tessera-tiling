// SPDX-License-Identifier: GPL-3.0-or-later
//! The nodes of the HUD tree, realized with the peers of the Preferences window: the window
//! that holds the card, its lines and the thumbnail of the layout.
//!
//! The tree declares the order, the axis and the text of the card. The sizes, the colours and
//! the type are the drawn card of the realization ([`DrawnValues::hud`]), which the stylesheet of
//! [`crate::hud`] renders; this file only maps each node to the native widget that shows it.

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_ui::hud::{BADGE, HudCard, HudPlacement, HudSurface};
use tessera_ui::toolkit::component::{Level, Miniature, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::{Align, child_form};
use tessera_ui::toolkit::names::DrawnText;
use tessera_ui::toolkit::paint::RectF;
use tessera_ui::toolkit::peers::Peer;

use super::{Host, px};
use crate::hud::HudWindow;
use crate::hud::paint::paint_sign;

/// The peer of the HUD node: the window of the HUD. Its children are the peers of the thumbnail
/// and of the lines, placed in its card by the container of the node.
pub struct GtkHudWindow {
    hud: Rc<HudWindow>,
    host: Rc<Host>,
}

impl GtkHudWindow {
    pub(super) fn new(hud: Rc<HudWindow>, host: Rc<Host>) -> Self {
        Self { hud, host }
    }
}

/// The peer announces nothing: [`HudWindow`] speaks every card it shows, also one with the text of
/// the last card.
impl Peer for GtkHudWindow {
    fn update(&mut self, node: &ResolvedNode) {
        let card = node.drawn.hud;
        self.hud.restyle(card);
        if matches!(node.position, Position::Container(_)) {
            self.host.apply_hint(node);
        }
        // The gap between the thumbnail and the lines is the card's: the container leaves it to
        // the drawn values, so it is set after the container laid the card out.
        self.hud.card().set_spacing(px(card.spacing));
    }

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        self.hud.destroy();
    }
}

/// What the realizer already put in the card is shown: the peer of the node is the window.
impl HudSurface for GtkHudWindow {
    fn show(&self, tree: &Tree) {
        self.hud.show(tree);
    }

    fn destroy(&self) {
        self.hud.destroy();
    }

    fn set_timeout(&self, timeout: Duration) {
        self.hud.set_timeout(timeout);
    }

    fn after_map(&self, place: Box<dyn FnOnce()>) {
        self.hud.after_map(place);
    }

    fn placement(&self) -> HudPlacement {
        self.hud.placement()
    }

    fn place_within(&self, area: tessera_core::geometry::Rect) {
        self.hud.place_within(area);
    }
}

/// The HUD card has no compact form: no breakpoint of a window reaches it.
const HUD_COMPACT: bool = false;

/// The `xalign` of a label whose text the core aligns to `align`. A GTK label mirrors `xalign`
/// in a right-to-left locale, as the core's reading-direction relative `Start` and `End` ask,
/// so nothing is mirrored here; `Stretch` is read as `Start`.
fn text_xalign(align: Align) -> f32 {
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => 0.5,
        Align::End => 1.0,
    }
}

/// A line of the card: the title (the layout name or the whole text of a plain notice), the
/// detail under it, or a text of the swap comparison. The label wraps at the width the core
/// leaves it ([`HudWindow`] measures the card against it), breaking inside a word only when one
/// is wider than that. The title alone is the widget a screen reader announces, as it carries the
/// text the notice says.
pub(super) fn line(node: &ResolvedNode) -> gtk4::Label {
    // The stylesheet of the card fills each class with the type of the drawn card.
    let (role, class) = match node.drawn_text {
        Some(DrawnText::HudDetail) => (gtk4::AccessibleRole::Label, "tessera-hud-detail"),
        Some(DrawnText::HudName) => (gtk4::AccessibleRole::Label, "tessera-hud-name"),
        Some(DrawnText::HudTitle) | None => (gtk4::AccessibleRole::Alert, "tessera-hud-title"),
    };
    let role = if node.decorative {
        gtk4::AccessibleRole::Presentation
    } else {
        role
    };
    let align = child_form(&node.layout, HUD_COMPACT).text_align;
    let label = gtk4::Label::builder()
        .xalign(text_xalign(align))
        .halign(match align {
            Align::Start => gtk4::Align::Start,
            Align::Center => gtk4::Align::Center,
            Align::End => gtk4::Align::End,
            Align::Stretch => gtk4::Align::Fill,
        })
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .accessible_role(role)
        .build();
    label.add_css_class(class);
    label
}

/// The area the layout thumbnail is drawn in: a picture with no meaning of its own, beside the
/// text that names the layout.
/// A picture the core names is an image to a screen reader; an unnamed one only decorates.
pub(super) fn thumbnail(name: Option<&str>) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .valign(gtk4::Align::Center)
        .accessible_role(if name.is_some() {
            gtk4::AccessibleRole::Img
        } else {
            gtk4::AccessibleRole::Presentation
        })
        .build();
    if let Some(name) = name {
        crate::preferences::widgets::name_control(&area, name);
    }
    area
}

/// The size of the thumbnail: the drawn card's.
pub(super) fn thumbnail_size(drawn: &DrawnValues) -> (i32, i32) {
    (
        i32::try_from(drawn.hud.thumbnail_width).unwrap_or(i32::MAX),
        i32::try_from(drawn.hud.thumbnail_height()).unwrap_or(i32::MAX),
    )
}

/// The size of the badge of a card: the core's, whatever the card.
pub(super) fn mark_size(_: &DrawnValues) -> (i32, i32) {
    (px(BADGE.image), px(BADGE.image))
}

/// The title with an area over it for the sign of its level, which [`show_sign`] draws.
pub(super) fn with_room_for_a_sign(title: &gtk4::Label) -> gtk4::Overlay {
    let root = gtk4::Overlay::builder()
        .child(title)
        .halign(title.halign())
        .build();
    root.add_overlay(
        &gtk4::DrawingArea::builder()
            .can_target(false)
            .visible(false)
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build(),
    );
    root
}

/// Shows `text` in the title of a card and, before its first word, the sign of `level` when it has
/// one. A GTK label cannot indent its first line alone, so a word joiner, which nothing shows and
/// no reader speaks, holds the room of the sign there; the next lines start at the edge.
pub(crate) fn show_sign(
    title: &gtk4::Label,
    text: &str,
    level: Option<Level>,
    card: HudCard,
    node: ResolvedNode,
    design: tessera_ui::Design,
) {
    const HOLDER: &str = "\u{2060}";
    let Some(area) = title.next_sibling().and_downcast::<gtk4::DrawingArea>() else {
        return;
    };
    area.set_visible(level.is_some());
    let Some(level) = level else {
        title.set_attributes(None);
        title.set_text(text);
        return;
    };
    area.set_widget_name(if level == Level::Failure {
        "tessera-hud-failure"
    } else {
        "tessera-hud-warning"
    });
    // The area covers the title; its content is the side of the sign it draws.
    area.set_content_width(px(card.sign));
    title.set_text(&format!("{HOLDER}{text}"));
    let room = px(card.sign + card.sign_gap) * gtk4::pango::SCALE;
    let room = gtk4::pango::Rectangle::new(0, 0, room, 0);
    let mut held = gtk4::pango::AttrShape::new(&room, &room);
    held.set_start_index(0);
    held.set_end_index(HOLDER.len() as u32);
    let attributes = gtk4::pango::AttrList::new();
    attributes.insert(held);
    title.set_attributes(Some(&attributes));
    let label = title.downgrade();
    area.set_draw_func(move |area, cr, _, _| {
        let Some(title) = label.upgrade() else {
            return;
        };
        let layout = title.layout();
        let (left, top) = title.layout_offsets();
        let Some(origin) =
            title.compute_point(area, &gtk4::graphene::Point::new(left as f32, top as f32))
        else {
            return;
        };
        let logical = |units: i32| f64::from(units) / f64::from(gtk4::pango::SCALE);
        let (_, line) = layout.iter().line_extents();
        let held = layout.index_to_pos(0);
        let side = f64::from(area.content_width());
        // In a right-to-left text the room runs to the left of its position.
        let start = if held.width() < 0 { -side } else { 0.0 };
        use tessera_ui::EnvironmentAppearance;
        use tessera_ui::preview::artwork::SymbolPictureContext;
        use tessera_ui::toolkit::names::ColorScheme;
        let scheme = if crate::preferences::style::is_dark(area) {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        let context = SymbolPictureContext::of(
            &node,
            &crate::preferences::style::GtkThemePalette,
            scheme,
            crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
            design,
            area.direction() == gtk4::TextDirection::Rtl,
            f64::from(area.scale_factor()),
            &tessera_ui_tables::gtk::GnomeHig,
        );
        if let Some(picture) = node.symbol_picture(context) {
            paint_sign(
                cr,
                &picture,
                RectF {
                    x: f64::from(origin.x()) + logical(held.x()) + start,
                    y: f64::from(origin.y())
                        + logical(line.y())
                        + card.sign_top(logical(line.height())),
                    width: side,
                    height: side,
                },
            );
        }
    });
}

/// Paints the thumbnail of a card from the miniature its node carries: the tiled windows, then
/// the floating ones, which are all of them in a floating layout and are outlined dashed.
pub(super) fn thumbnail_painter(
    initial: ResolvedNode,
    style: Rc<super::factory::Style>,
) -> impl Fn(&gtk4::DrawingArea, &gtk4::cairo::Context, f64, f64, &Miniature) + 'static {
    let cache = std::cell::RefCell::new(
        None::<(
            Miniature,
            bool,
            (u32, u32),
            DrawnValues,
            tessera_ui::preview::artwork::PaintedFrame,
        )>,
    );
    move |area, cr, width, height, miniature| {
        let dark = crate::preferences::style::is_dark(area);
        let drawn = style.drawn(*initial.drawn);
        let scale = area.scale_factor().max(1) as u32;
        let size = (
            (width.round() as u32).saturating_mul(scale),
            (height.round() as u32).saturating_mul(scale),
        );
        let mut current = cache.borrow_mut();
        if current
            .as_ref()
            .is_none_or(|(mini, scheme, previous, values, _)| {
                mini != miniature || *scheme != dark || *previous != size || *values != drawn
            })
        {
            let mut node = initial.clone();
            node.miniature = Some(miniature.clone());
            node.drawn = Rc::new(drawn);
            let context = tessera_ui::preview::artwork::PictureContext {
                dark,
                high_contrast: false,
                size: (width, height),
                playback: tessera_ui::preview::artwork::Playback::Still,
            };
            *current = node
                .picture_artwork(context)
                .and_then(|frame| frame.paint(size.0, size.1))
                .map(|frame| (miniature.clone(), dark, size, drawn, frame));
        }
        if let Some((_, _, _, _, frame)) = current.as_ref() {
            crate::preferences::pictures::draw_artwork(cr, frame, width, height);
        }
    }
}

#[cfg(test)]
mod tests;
