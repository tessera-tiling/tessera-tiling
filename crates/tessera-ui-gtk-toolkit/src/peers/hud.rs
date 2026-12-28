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

/// A line of the card: the title (the layout name or the whole text of a plain notice) or the
/// detail under it. The label wraps at the width the core leaves it ([`HudWindow`] measures
/// the card against it), breaking inside a word only when one is wider than that. The title is
/// the widget a screen reader announces, as it carries the text the notice says.
pub(super) fn line(node: &ResolvedNode) -> gtk4::Label {
    let detail = node.drawn_text == Some(DrawnText::HudDetail);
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
        .accessible_role(if detail {
            gtk4::AccessibleRole::Label
        } else {
            gtk4::AccessibleRole::Alert
        })
        .build();
    // The stylesheet of the card fills the class with the title or the detail type of the
    // drawn card.
    label.add_css_class(if detail {
        "tessera-hud-detail"
    } else {
        "tessera-hud-title"
    });
    label
}

/// The area the layout thumbnail is drawn in: a picture with no meaning of its own, beside the
/// text that names the layout.
pub(super) fn thumbnail() -> gtk4::DrawingArea {
    gtk4::DrawingArea::builder()
        .valign(gtk4::Align::Center)
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build()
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
pub(crate) fn show_sign(title: &gtk4::Label, text: &str, level: Option<Level>, card: HudCard) {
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
        paint_sign(
            cr,
            &card,
            level,
            RectF {
                x: f64::from(origin.x()) + logical(held.x()) + start,
                y: f64::from(origin.y())
                    + logical(line.y())
                    + card.sign_top(logical(line.height())),
                width: side,
                height: side,
            },
            crate::preferences::style::is_dark(area),
            area.scale_factor(),
        );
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
mod tests {
    use super::*;
    use crate::preferences::display_available;
    use gtk4::cairo::{Context, Format, ImageSurface};
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};

    fn resolved_miniature(mini: &Miniature, drawn: DrawnValues) -> ResolvedNode {
        use tessera_ui::toolkit::{
            component::{NodeKind, TreeNode},
            id::{NodeId, Surface},
            layout::Rect,
        };
        let node = TreeNode::new(
            NodeId::root(Surface::Hud).child("preview"),
            NodeKind::Preview,
        )
        .with_miniature(mini.clone());
        ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: drawn.hud.thumbnail_width,
                height: drawn.hud.thumbnail_height(),
            }),
            &Localizer::with_locale("en"),
            Rc::new(drawn),
        )
    }

    /// The pixels the thumbnail of `miniature` paints, with `drawn`, on a canvas of the card's
    /// size.
    fn painted_with(miniature: &Miniature, drawn: DrawnValues) -> Vec<u8> {
        let (width, height) = thumbnail_size(&drawn);
        let mut surface = ImageSurface::create(Format::ARgb32, width, height).expect("a surface");
        let cr = Context::new(&surface).expect("a context");
        gtk4::init().expect("GTK display required");
        let area = gtk4::DrawingArea::new();
        thumbnail_painter(
            resolved_miniature(miniature, drawn),
            super::super::factory::Style::install(),
        )(&area, &cr, f64::from(width), f64::from(height), miniature);
        drop(cr);
        surface.data().expect("the pixels").to_vec()
    }

    fn painted(miniature: &Miniature) -> Vec<u8> {
        painted_with(miniature, DrawnValues::DEFAULT)
    }

    fn miniature_of(layout: LayoutId) -> Miniature {
        let card = HudNotice::layout_card(layout, None, Some(3), &Localizer::with_locale("en"));
        Hud::tree(&card)
            .nodes()
            .find_map(|node| node.miniature.clone())
            .expect("a layout card carries the miniature of its thumbnail")
    }

    #[test]
    fn artwork_hud_thumbnail_matches_neutral_painted_result() {
        gtk4::init().unwrap();
        let mini = miniature_of(LayoutId::Tall);
        let area = gtk4::DrawingArea::new();
        let dark = crate::preferences::style::is_dark(&area);
        let (w, h) = thumbnail_size(&DrawnValues::DEFAULT);
        let context = tessera_ui::preview::artwork::PictureContext {
            dark,
            high_contrast: false,
            size: (f64::from(w), f64::from(h)),
            playback: tessera_ui::preview::artwork::Playback::Still,
        };
        let expected = resolved_miniature(&mini, DrawnValues::DEFAULT)
            .picture_artwork(context)
            .unwrap()
            .paint(w as u32, h as u32)
            .unwrap();
        let actual = painted(&mini);
        let mut errors = 0;
        for (a, p) in actual
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.pixels.rgba.as_chunks::<4>().0)
        {
            let c = |v: u8| ((u16::from(v) * u16::from(p[3]) + 127) / 255) as u8;
            let want = [c(p[2]), c(p[1]), c(p[0]), p[3]];
            if a.iter().zip(want).any(|(v, w)| v.abs_diff(w) > 1) {
                errors += 1;
            }
        }
        assert!(errors < (w * h / 200) as usize, "{errors} incorrect pixels");
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_floating_layout_draws_its_windows_over_the_empty_canvas() {
        if !display_available("the_floating_layout_draws_its_windows_over_the_empty_canvas") {
            return;
        }
        gtk4::test_synced(|| {
            let floating = miniature_of(LayoutId::Floating);
            assert!(
                floating.tiled.is_empty() && !floating.floating.is_empty(),
                "the core puts the windows of a floating layout in the floating pieces"
            );
            let empty = Miniature {
                floating: Vec::new(),
                ..floating.clone()
            };
            assert_ne!(painted(&floating), painted(&empty));
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_tiled_layout_still_draws_its_windows() {
        if !display_available("a_tiled_layout_still_draws_its_windows") {
            return;
        }
        gtk4::test_synced(|| {
            let tiled = miniature_of(LayoutId::Tall);
            let empty = Miniature {
                tiled: Vec::new(),
                ..tiled.clone()
            };
            assert_ne!(painted(&tiled), painted(&empty));
        });
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_floating_window_is_outlined_with_the_dash_of_the_card() {
        if !display_available("a_floating_window_is_outlined_with_the_dash_of_the_card") {
            return;
        }
        gtk4::test_synced(|| {
            let floating = miniature_of(LayoutId::Floating);
            let as_tiled = Miniature {
                tiled: floating.floating.clone(),
                floating: Vec::new(),
                ..floating.clone()
            };
            // The approved card draws its tiles without a border; the dash is the outline.
            let mut drawn = DrawnValues::DEFAULT;
            drawn.hud.tile_border_width = 1.0;
            assert_ne!(
                painted_with(&floating, drawn),
                painted_with(&as_tiled, drawn),
                "the same windows float dashed and tile solid"
            );
        });
    }
}
