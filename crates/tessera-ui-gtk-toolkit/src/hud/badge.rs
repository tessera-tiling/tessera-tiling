// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge of Tessera over the top edge of a card or of the shortcuts panel: its image, its
//! shadow and the place the core gives it.

use super::style::css_rgba;
use super::*;
use tessera_i18n::TextDirection;
use tessera_ui::hud::{BADGE, BADGE_ICON_NAME};

/// `card` as a display draws it: one that does not blend has no see-through room for the badge.
#[must_use]
pub fn look_on(card: HudCard, composited: bool) -> HudCard {
    if composited {
        card
    } else {
        card.without_clear_window(tessera_ui::Platform::Linux)
    }
}

/// The image of the badge: a picture alone, which takes no press.
pub(crate) fn badge() -> gtk4::Image {
    // The image comes from the resources of this library, not from an installed Tessera.
    crate::platform::ensure_icon_resources();
    gtk4::Image::builder()
        .icon_name(BADGE_ICON_NAME)
        .pixel_size(px(BADGE.image))
        .can_target(false)
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .css_classes(["tessera-card-badge"])
        .build()
}

/// The shadow of the badge, as a CSS declaration.
pub(crate) fn badge_shadow() -> String {
    format!(
        "-gtk-icon-shadow: 0 {}px {}px {};",
        BADGE.shadow_offset_y,
        BADGE.shadow_blur,
        css_rgba(BADGE.shadow)
    )
}

/// Gives the layer over the child of `over`, which is the card, the place the core names for the
/// badge of `look`.
pub(crate) fn place_badge(over: &gtk4::Overlay, look: impl Fn() -> HudCard + 'static) {
    over.connect_get_child_position(move |over, _| {
        let card = over.child()?.compute_bounds(over)?;
        let card = Rect::new(
            card.x().round() as i32,
            card.y().round() as i32,
            card.width().round() as u32,
            card.height().round() as u32,
        )?;
        let direction = match over.direction() {
            gtk4::TextDirection::Rtl => TextDirection::Rtl,
            _ => TextDirection::Ltr,
        };
        let place = look().badge(card, direction)?;
        Some(gtk4::gdk::Rectangle::new(
            place.x(),
            place.y(),
            px(place.width()),
            px(place.height()),
        ))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::display_available;

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_badge_follows_the_direction_and_the_window_the_display_gives() {
        if !display_available("the_badge_follows_the_direction_and_the_window_the_display_gives") {
            return;
        }
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let room = px(hud_shadow_margin(HUD_CARD));
            let card = gtk4::Box::builder()
                .margin_top(room)
                .margin_bottom(room)
                .margin_start(room)
                .margin_end(room)
                .build();
            let (width, height) = (300, 100);
            for (direction, core) in [
                (gtk4::TextDirection::Ltr, TextDirection::Ltr),
                (gtk4::TextDirection::Rtl, TextDirection::Rtl),
            ] {
                for composited in [true, false] {
                    let look = look_on(HUD_CARD, composited);
                    let over = gtk4::Overlay::builder().child(&card).build();
                    let mark = badge();
                    over.add_overlay(&mark);
                    place_badge(&over, move || look);
                    over.set_direction(direction);
                    over.measure(gtk4::Orientation::Horizontal, -1);
                    over.allocate(width + 2 * room, height + 2 * room, -1, None);
                    let at = mark.compute_bounds(&over).expect("one window");
                    let frame = Rect::new(room, room, width as u32, height as u32);
                    let place = look.badge(frame.expect("a card"), core).expect("a place");
                    assert_eq!(
                        [at.x(), at.y(), at.width(), at.height()],
                        [
                            place.x() as f32,
                            place.y() as f32,
                            place.width() as f32,
                            place.height() as f32
                        ],
                        "{core:?}, composited {composited}"
                    );
                    assert!(!mark.can_target(), "the badge takes no press");
                    over.set_child(None::<&gtk4::Widget>);
                }
            }
        });
    }
    /// Without the application, which registers the icons too, and whatever the system has.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_badge_brings_its_own_image() {
        if !display_available("the_badge_brings_its_own_image") {
            return;
        }
        gtk4::init().expect("GTK display is available");
        let badge = badge();
        let theme = gtk4::IconTheme::for_display(&WidgetExt::display(&badge));
        let name = badge.icon_name().expect("the badge is a named icon");
        assert!(theme.has_icon(&name), "no image for {name}");
    }
}
