// SPDX-License-Identifier: GPL-3.0-or-later
//! The thumbnail of a layout, drawn in the status menu beside the layout's name and in the
//! notice beside its text. `tessera_ui::preview::tiles` plans both (`menu_thumbnail_plan` and
//! `hud_thumbnail_plan`): the size, the backdrop, every tile and the badge. Only `imp` touches
//! AppKit, and it draws the plan with `NSBezierPath` through the public `NSImage` drawing
//! handler, which is also how the Layouts page draws its thumbnails (`drawn`).

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "macos")]
pub use imp::{
    AppKitTrayBitmapEncoder, badge_rect, drawn, is_dark, menu, ns_rect, path, show_in_menu, srgb,
    srgb_unit, weighted_font, write,
};

#[cfg(target_os = "macos")]
mod imp {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{msg_send, sel};
    use objc2_app_kit::{
        NSAppearance, NSBezierPath, NSColor, NSFont, NSFontAttributeName,
        NSForegroundColorAttributeName, NSImage, NSMenuItem, NSStringDrawing,
    };
    use objc2_foundation::{NSDictionary, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
    use tessera_ui::preview::tiles::{HudBadgePlan, MenuThumbnailPlan};
    use tessera_ui::preview::{PreviewRect, RoundRect};

    /// `NSMenuItemImageVisibilityVisible` (`NSMenuItem.h`, macOS 27).
    const IMAGE_VISIBLE: isize = 1;

    /// An sRGB `NSColor` from unit channels: the one place that builds one.
    pub fn srgb_unit(red: f64, green: f64, blue: f64, alpha: f64) -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, alpha)
    }

    /// An sRGB `NSColor` from byte channels.
    pub fn srgb(rgb: [u8; 3], alpha: f64) -> Retained<NSColor> {
        let [red, green, blue] = unit(rgb);
        srgb_unit(red, green, blue, alpha)
    }

    /// The system font at `size` in the weight of CSS `weight` (500 = medium, 600 = semibold).
    pub fn weighted_font(size: f64, weight: u32) -> Retained<NSFont> {
        NSFont::systemFontOfSize_weight(size, tessera_ui_tables::macos::font_weight_scale(weight))
    }

    fn unit(rgb: [u8; 3]) -> [f64; 3] {
        rgb.map(|byte| f64::from(byte) / 255.0)
    }

    /// A rectangle of a plan as the AppKit type: the one place that builds one.
    pub fn ns_rect(rect: PreviewRect) -> NSRect {
        NSRect::new(
            NSPoint::new(rect.x, rect.y),
            NSSize::new(rect.width, rect.height),
        )
    }

    /// Whether `appearance` is a dark one, classified via [`tessera_ui::toolkit::appearance::classify_color_scheme`].
    pub fn is_dark(appearance: &NSAppearance) -> bool {
        let name = appearance.name().to_string();
        tessera_ui::toolkit::appearance::classify_color_scheme(Some(&name), None).is_dark()
    }

    /// An image of `size` points, origin top-left, that `paint` draws into the rectangle it
    /// is given each time AppKit needs it: no view, no window, and a dynamic colour follows
    /// the appearance it is drawn in. `template` lets a menu tint it.
    pub fn drawn(
        size: (f64, f64),
        template: bool,
        paint: impl Fn(NSRect) + 'static,
    ) -> Retained<NSImage> {
        let block = RcBlock::new(move |rect: NSRect| {
            paint(rect);
            Bool::YES
        });
        let image = NSImage::imageWithSize_flipped_drawingHandler(
            NSSize::new(size.0, size.1),
            true,
            &block,
        );
        image.setTemplate(template);
        image
    }

    /// A rounded rectangle of a plan as a path, in the pixels of the image.
    pub fn path(shape: RoundRect) -> Retained<NSBezierPath> {
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            ns_rect(shape.rect),
            shape.radius,
            shape.radius,
        )
    }

    /// The menu thumbnail as `plan` draws `.menu .lv`: a faint backing, the main windows filled
    /// with the plan's accent, the others outlined in it, and `+N` over the fill when windows
    /// hide behind the visible ones. Not a template: the accent is the theme's, fixed to the
    /// light surface the plan declares.
    pub fn menu(plan: &MenuThumbnailPlan) -> Retained<NSImage> {
        let plan = plan.clone();
        drawn(plan.size, false, move |_| {
            let backdrop = plan.backdrop_color;
            srgb([backdrop.0, backdrop.1, backdrop.2], plan.backdrop_opacity).setFill();
            path(plan.backdrop).fill();
            let accent = srgb([plan.accent.0, plan.accent.1, plan.accent.2], 1.0);
            accent.setFill();
            accent.setStroke();
            for tile in &plan.tiles {
                let outline = path(tile.shape);
                if tile.main {
                    outline.fill();
                } else {
                    outline.setLineWidth(plan.stroke_width);
                    outline.stroke();
                }
            }
            if let Some(badge) = &plan.badge {
                let font = weighted_font(badge.text_size, badge.weight.css().into());
                write(
                    &badge.label,
                    &font,
                    &srgb([plan.ink.0, plan.ink.1, plan.ink.2], 1.0),
                    badge.center,
                );
            }
        })
    }

    /// Writes `label` in `font` and `ink`, centred on `center` (top-left origin).
    pub fn write(label: &str, font: &NSFont, ink: &NSColor, center: (f64, f64)) {
        let label = NSString::from_str(label);
        // The keys are AppKit constants, and each value is the object type AppKit documents
        // for its key (`NSFont`, `NSColor`).
        // SAFETY: the keys are `&'static NSString` constants of the framework.
        let attributes = unsafe {
            NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSFontAttributeName, NSForegroundColorAttributeName],
                &[
                    AsRef::<AnyObject>::as_ref(font),
                    AsRef::<AnyObject>::as_ref(ink),
                ],
            )
        };
        // SAFETY: `attributes` holds the types AppKit documents for its keys, as
        // `NSStringDrawing` requires.
        unsafe {
            let text = label.sizeWithAttributes(Some(&attributes));
            label.drawAtPoint_withAttributes(
                NSPoint::new(center.0 - text.width / 2.0, center.1 - text.height / 2.0),
                Some(&attributes),
            );
        }
    }

    /// The text width of `label` in `font`.
    fn text_width(label: &str, font: &NSFont) -> f64 {
        let label = NSString::from_str(label);
        // SAFETY: the key is an AppKit constant and the value the `NSFont` it documents.
        unsafe {
            let attributes = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSFontAttributeName],
                &[AsRef::<AnyObject>::as_ref(font)],
            );
            label.sizeWithAttributes(Some(&attributes)).width
        }
    }

    /// The `+N` pill of the notice thumbnail and the font of its text: as wide as the text
    /// and its padding, its lower right corner where `badge` puts it.
    pub fn badge_rect(badge: &HudBadgePlan) -> (RoundRect, Retained<NSFont>) {
        let font = weighted_font(badge.text_size, badge.weight.css().into());
        let width = text_width(&badge.label, &font).ceil() + 2.0 * badge.padding;
        let rect = tessera_ui::preview::PreviewRect {
            x: badge.corner.0 - width,
            y: badge.corner.1 - badge.height,
            width,
            height: badge.height,
        };
        (
            RoundRect {
                rect,
                radius: badge.radius,
            },
            font,
        )
    }

    /// Gives `item` its `image` and keeps it on screen: from macOS 27 AppKit hides a menu
    /// item's image unless the item prefers it visible (`preferredImageVisibility`).
    pub fn show_in_menu(item: &NSMenuItem, image: Option<&NSImage>) {
        item.setImage(image);
        // objc2-app-kit 0.3 predates the property; older systems lack the selector.
        if item.respondsToSelector(sel!(setPreferredImageVisibility:)) {
            // SAFETY: the selector exists (checked above) and takes an `NSInteger`.
            unsafe {
                let _: () = msg_send![item, setPreferredImageVisibility: IMAGE_VISIBLE];
            }
        }
    }

    /// Encodes a neutral [`tessera_ui::RgbaIcon`] (including buffers rasterized by
    /// [`tessera_ui::thumbnail::RgbaCanvasPainter`]) into an AppKit [`NSImage`].
    #[derive(Clone, Copy, Debug, Default)]
    pub struct AppKitTrayBitmapEncoder;

    impl tessera_ui::thumbnail::TrayBitmapEncoder for AppKitTrayBitmapEncoder {
        type Encoded = Retained<NSImage>;

        fn encode(&self, icon: &tessera_ui::RgbaIcon) -> Option<Self::Encoded> {
            use objc2::AnyThread;
            use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace};

            let width = isize::try_from(icon.width).ok()?;
            let height = isize::try_from(icon.height).ok()?;
            if width <= 0 || height <= 0 {
                return None;
            }
            let expected_len = (icon.width as usize)
                .checked_mul(icon.height as usize)?
                .checked_mul(4)?;
            if icon.pixels.len() != expected_len {
                return None;
            }
            // SAFETY: null planes ask AppKit to allocate an 8-bit RGBA buffer of the given size;
            // `NSDeviceRGBColorSpace` is an AppKit constant, never mutated.
            let bitmap = unsafe {
                NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                    NSBitmapImageRep::alloc(),
                    std::ptr::null_mut(),
                    width,
                    height,
                    8,
                    4,
                    true,
                    false,
                    NSDeviceRGBColorSpace,
                    width * 4,
                    32,
                )
            }?;
            let dst = bitmap.bitmapData();
            if dst.is_null() {
                return None;
            }
            // SAFETY: `bitmapData` is `width * height * 4` bytes allocated by AppKit above,
            // and `icon.pixels` has `expected_len` bytes.
            // AppKit `NSBitmapImageRep` expects premultiplied alpha when `AlphaNonpremultiplied` is not set.
            let dst_slice = unsafe { std::slice::from_raw_parts_mut(dst, expected_len) };
            for (src_px, dst_px) in icon
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst_slice.as_chunks_mut::<4>().0.iter_mut())
            {
                let a = u16::from(src_px[3]);
                dst_px[0] = ((u16::from(src_px[0]) * a + 127) / 255) as u8;
                dst_px[1] = ((u16::from(src_px[1]) * a + 127) / 255) as u8;
                dst_px[2] = ((u16::from(src_px[2]) * a + 127) / 255) as u8;
                dst_px[3] = src_px[3];
            }
            let image = NSImage::initWithSize(
                NSImage::alloc(),
                NSSize::new(f64::from(icon.width), f64::from(icon.height)),
            );
            image.addRepresentation(&bitmap);
            Some(image)
        }
    }

    #[cfg(test)]
    mod tests {
        use tessera_ui::thumbnail::{RgbaCanvasPainter, TrayBitmapEncoder};
        use tessera_ui::toolkit::paint::{RectF, Rgba, VectorPainter};

        #[test]
        fn appearance_srgb_converts_bytes_to_unit_channels() {
            assert_eq!(super::unit([255, 0, 51]), [1.0, 0.0, 0.2]);
        }

        #[test]
        fn tray_bitmap_encoder_encodes_rgba_canvas_painter_output() {
            let mut painter = RgbaCanvasPainter::new(16, 16);
            painter.fill_rounded_rect(
                RectF {
                    x: 2.0,
                    y: 2.0,
                    width: 12.0,
                    height: 12.0,
                },
                2.0,
                Rgba {
                    red: 100,
                    green: 150,
                    blue: 200,
                    alpha: 1.0,
                },
            );
            let icon = painter.into_icon();
            let image = super::AppKitTrayBitmapEncoder
                .encode(&icon)
                .expect("valid 16x16 RGBA icon");
            assert_eq!(image.size(), super::NSSize::new(16.0, 16.0));
        }
    }
}
