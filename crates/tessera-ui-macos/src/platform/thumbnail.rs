// SPDX-License-Identifier: GPL-3.0-or-later
//! The notice thumbnail: the layout tile drawn in the HUD beside its text.
//!
//! The AppKit drawing primitives (`drawn`, `path`, `write`, the menu thumbnail) live in
//! `tessera-ui-platform-macos`. The card colours come from this provider's one table from the
//! core's names to AppKit's (`peers::spec_color`), so the thumbnail that uses them is drawn here.

#![cfg(target_os = "macos")]

pub use tessera_ui_platform_macos::thumbnail::*;

use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSImage};
use tessera_ui::preview::tiles::HudThumbnailPlan;
use tessera_ui::toolkit::names::ColorSpec;

/// A card colour as an sRGB `NSColor`, its alpha the card's own percent.
pub(crate) fn color(spec: ColorSpec) -> Retained<NSColor> {
    crate::peers::spec_color(spec)
}

/// The notice's thumbnail as `plan` draws it: a rounded tile behind the windows, each
/// filled and outlined as the plan says; a floating window is outlined with a dash.
pub fn notice(plan: &HudThumbnailPlan) -> Retained<NSImage> {
    let plan = plan.clone();
    drawn(plan.size, false, move |_| {
        color(plan.backdrop_fill).setFill();
        path(plan.backdrop).fill();
        for tile in &plan.tiles {
            let outline = path(tile.shape);
            color(tile.fill).setFill();
            outline.fill();
            color(tile.stroke).setStroke();
            outline.setLineWidth(tile.stroke_width);
            if let Some((dash, gap)) = tile.dash {
                let pattern = [dash, gap];
                // SAFETY: `pattern` holds the two lengths the count names and outlives
                // the call, which copies them.
                unsafe { outline.setLineDash_count_phase(pattern.as_ptr().cast_mut(), 2, 0.0) };
            }
            // A width of 0 is no outline; AppKit would draw a hairline for it.
            if tile.stroke_width > 0.0 {
                outline.stroke();
            }
        }
        if let Some(badge) = &plan.badge {
            let (pill, font) = badge_rect(badge);
            color(badge.fill).setFill();
            path(pill).fill();
            let r = pill.rect;
            write(
                &badge.label,
                &font,
                &color(badge.ink),
                (r.x + r.width / 2.0, r.y + r.height / 2.0),
            );
        }
    })
}
