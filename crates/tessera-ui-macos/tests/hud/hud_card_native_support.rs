// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::spin;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearanceCustomization, NSAppearanceNameVibrantDark, NSApplication,
    NSApplicationActivationPolicy, NSBackingStoreType, NSBox, NSBoxType, NSColor,
    NSFloatingWindowLevel, NSFont, NSImageView, NSScreen, NSTextField, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindow, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use tessera_core::geometry::Rect as Area;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::HudSurface;
use tessera_ui::hud::{Hud, HudMessage, HudNotice, fit_card};
use tessera_ui::preferences::HUD_TIMEOUT;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui_macos::{AppKitHudSurface, set_reduce_motion_for_test};

/// `float[2]` out-parameter: the runtime declares it as an array, which C passes as a pointer.
#[repr(transparent)]
struct Out(*mut f32);
// SAFETY: transparent over a pointer, which is what a C `float[2]` argument is.
unsafe impl objc2::encode::Encode for Out {
    const ENCODING: objc2::encode::Encoding =
        objc2::encode::Encoding::Array(2, &objc2::encode::Encoding::Float);
}

const DRAWN: DrawnValues = DrawnValues::DEFAULT;

/// Above the menu bar (24) and any other app's floating window.
const WALLPAPER_LEVEL: isize = 100;

fn surface() -> AppKitHudSurface {
    surface_in(Localizer::with_locale("en"))
}

fn surface_in(localizer: Localizer) -> AppKitHudSurface {
    AppKitHudSurface::new(HUD_TIMEOUT, std::sync::Arc::new(localizer), DRAWN)
}

/// Shows `notice` and returns the panel and its card, the panel's content view.
fn shown(
    app: &NSApplication,
    hud: &AppKitHudSurface,
    notice: &HudNotice,
) -> (Retained<NSWindow>, Retained<NSView>) {
    let mtm = MainThreadMarker::new().expect("the test owns the main thread");
    shown_in(app, hud, notice, main_work(mtm).0)
}
/// Shows `notice` placed within `area` and returns the panel and its card: the area the
/// capture log quotes as provenance is this same value, never a second lookup.
fn shown_in(
    app: &NSApplication,
    hud: &AppKitHudSurface,
    notice: &HudNotice,
    area: Area,
) -> (Retained<NSWindow>, Retained<NSView>) {
    hud.place_within(area);
    hud.show(&Hud::tree(notice));
    let panel = crate::common::shown_cards(app.mtm())
        .into_iter()
        .next()
        .expect("the HUD panel is on screen");
    for window in std::iter::once(panel.clone()).chain(badge(&panel)) {
        window.setAlphaValue(0.0);
    }
    spin();
    let card = panel.contentView().expect("the panel has content");
    (panel, card)
}

/// The panel of the badge over `card`.
fn badge(card: &NSWindow) -> Option<Retained<NSWindow>> {
    card.childWindows()?.firstObject()
}

/// The HUD material, the first of the card's three views: the content sits beside it, not in it.
fn material(card: &NSView) -> Retained<NSVisualEffectView> {
    card.subviews()
        .iter()
        .next()
        .expect("the material")
        .downcast::<NSVisualEffectView>()
        .expect("the material is a visual effect view")
}

/// The visible `T`s anywhere under `card`: the factory nests the parts in stacks.
fn visible<T: objc2::DowncastTarget>(card: &NSView) -> Vec<Retained<T>> {
    let mut found = Vec::new();
    for view in card.subviews() {
        if view.isHidden() {
            continue;
        }
        found.extend(visible::<T>(&view));
        if let Ok(view) = view.downcast::<T>() {
            found.push(view);
        }
    }
    found
}

/// The animations the card's layer holds right after a show.
fn animations(card: &NSView) -> usize {
    card.layer()
        .and_then(|layer| layer.animationKeys())
        .map_or(0, |keys| keys.len())
}

/// The main screen's visible frame in screen-root coordinates (origin at the top-left of
/// the primary screen, y down) and the primary screen's height, which flips AppKit's
/// bottom-left space into that one.
fn main_work(mtm: MainThreadMarker) -> (Area, f64) {
    let primary = NSScreen::screens(mtm).iter().next().expect("a screen");
    let primary_height = primary.frame().size.height;
    let v = NSScreen::mainScreen(mtm)
        .expect("a main screen")
        .visibleFrame();
    let work = Area::new(
        v.origin.x.round() as i32,
        (primary_height - v.origin.y - v.size.height).round() as i32,
        v.size.width.round() as u32,
        v.size.height.round() as u32,
    )
    .expect("a screen has an area");
    (work, primary_height)
}

/// A window over the whole main display for the card's blur to show through: the
/// prototype's dark desktop carrying colour blocks and text that cross the card, the way the
/// Preferences window and the desktop do behind it. `card` is the panel's frame in screen
/// coordinates.
fn wallpaper(mtm: MainThreadMarker, card: NSRect) -> Retained<NSWindow> {
    let screen = NSScreen::mainScreen(mtm).expect("a screen").frame();
    // SAFETY: a fresh allocation on the main thread, with a valid frame, style and backing.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            screen,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // The prototype's desktop: dark navy (sampled from its captures), not the window grey.
    window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
        0.07, 0.09, 0.16, 1.0,
    )));
    window.setIgnoresMouseEvents(true);
    window.setLevel(WALLPAPER_LEVEL);
    let content = window.contentView().expect("a content view");
    let at = |x: f64, y: f64, width: f64, height: f64| {
        NSRect::new(
            NSPoint::new(
                card.origin.x - screen.origin.x + x,
                card.origin.y - screen.origin.y + y,
            ),
            NSSize::new(width, height),
        )
    };
    let (width, height) = (card.size.width, card.size.height);
    for (rect, colour) in [
        (
            at(-90.0, -40.0, 190.0, height + 80.0),
            NSColor::systemOrangeColor(),
        ),
        (
            at(width - 150.0, height / 2.0, 260.0, 120.0),
            NSColor::systemIndigoColor(),
        ),
    ] {
        let block = NSBox::initWithFrame(NSBox::alloc(mtm), rect);
        block.setBoxType(NSBoxType::Custom);
        block.setBorderWidth(0.0);
        block.setFillColor(&colour);
        content.addSubview(&block);
    }
    for (line, y) in [("Aa Bb Cc Dd", -10.0), ("0123456789", height - 10.0)] {
        let label = NSTextField::labelWithString(&NSString::from_str(line), mtm);
        label.setFont(Some(&NSFont::boldSystemFontOfSize(30.0)));
        label.setFrame(at(-40.0, y, width + 80.0, 40.0));
        content.addSubview(&label);
    }
    window.orderFrontRegardless();
    window
}
