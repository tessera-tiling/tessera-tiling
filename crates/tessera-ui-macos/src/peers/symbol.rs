// SPDX-License-Identifier: GPL-3.0-or-later
//! AppKit presentation of the neutral symbol raster.

use objc2::Message;
use objc2::rc::Retained;
use objc2::rc::Weak;
use objc2_app_kit::{NSAppearance, NSImage, NSUserInterfaceLayoutDirection, NSView, NSWorkspace};
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_tables::macos::AppKitTable;

pub(crate) fn image(node: &ResolvedNode, view: &NSView) -> Option<Retained<NSImage>> {
    let rtl = view.userInterfaceLayoutDirection() == NSUserInterfaceLayoutDirection::RightToLeft;
    let context = SymbolPictureContext::of(
        node,
        &crate::preferences::style::AppKitThemePalette,
        ColorScheme::Light,
        false,
        tessera_ui::Design::MacOs,
        rtl,
        1.0,
        &AppKitTable,
    );
    node.symbol_picture(context)?;
    let size = context.artwork.size;
    let node = node.clone();
    let view = Weak::from_retained(&view.retain());
    Some(crate::thumbnail::drawn(size, false, move |rect| {
        let appearance = NSAppearance::currentDrawingAppearance();
        let scheme = if crate::thumbnail::is_dark(&appearance) {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        let scale = view
            .load()
            .and_then(|view| view.window())
            .map_or(1.0, |window| window.backingScaleFactor());
        let context = SymbolPictureContext::of(
            &node,
            &crate::preferences::style::AppKitThemePalette,
            scheme,
            high,
            tessera_ui::Design::MacOs,
            rtl,
            scale,
            &AppKitTable,
        );
        let Some(mut pixels) = node
            .symbol_picture(context)
            .and_then(|picture| picture.raster())
        else {
            return;
        };
        for [r, g, b, a] in pixels.rgba.as_chunks_mut::<4>().0 {
            for channel in [r, g, b] {
                *channel = ((u16::from(*channel) * u16::from(*a) + 127) / 255) as u8;
            }
        }
        if let Some(image) = crate::preferences::pictures::bitmap_image(pixels, size) {
            image.drawInRect(rect);
        }
    }))
}
