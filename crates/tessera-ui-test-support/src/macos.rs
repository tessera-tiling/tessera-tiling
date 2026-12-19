// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers that inspect native AppKit output in macOS tests.

pub mod thumbnail {
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage};
    use objc2_foundation::{NSPoint, NSRect};

    /// The RGBA pixels of `image` drawn at 1x, rows from the top, premultiplied by alpha.
    pub fn pixels(image: &NSImage) -> Vec<[u8; 4]> {
        let size = image.size();
        let (width, height) = (size.width as isize, size.height as isize);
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
                0,
                0,
            )
        }
        .expect("an RGBA bitmap");
        let context =
            NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).expect("a context");
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let row = bitmap.bytesPerRow() as usize;
        let data = bitmap.bitmapData();
        // SAFETY: `bitmapData` points at `bytesPerRow * pixelsHigh` bytes owned by `bitmap`,
        // alive for this borrow.
        let bytes = unsafe { std::slice::from_raw_parts(data, row * height as usize) };
        bytes
            .chunks(row)
            .flat_map(|line| line[..width as usize * 4].chunks(4))
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect()
    }

    /// How many pixels `image` paints (alpha above zero) at 1x.
    pub fn painted(image: &NSImage) -> usize {
        pixels(image).iter().filter(|pixel| pixel[3] > 0).count()
    }
}

/// What a harness reads of a live `NSStatusItem`: its menu, its button and the mark on it.
pub mod status_item {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSAccessibility, NSMenu, NSStatusItem};
    use objc2_foundation::NSRect;

    /// What the status button shows.
    #[derive(Debug)]
    pub struct ButtonMark {
        /// Size of the image in points.
        pub points: (f64, f64),
        /// Pixel size of each representation.
        pub pixels: Vec<(isize, isize)>,
        pub template: bool,
        pub description: Option<String>,
        /// The button's own VoiceOver label.
        pub label: Option<String>,
    }

    fn main_thread() -> MainThreadMarker {
        MainThreadMarker::new().expect("a status item is read on the main thread")
    }

    /// The attached menu.
    pub fn attached_menu(item: &NSStatusItem) -> Option<Retained<NSMenu>> {
        item.menu(main_thread())
    }

    /// The status button's frame in screen coordinates (AppKit, origin bottom left).
    pub fn button_screen_frame(item: &NSStatusItem) -> Option<NSRect> {
        let button = item.button(main_thread())?;
        let window = button.window()?;
        Some(window.convertRectToScreen(button.convertRect_toView(button.bounds(), None)))
    }

    /// Whether the menu bar shows the item (`NSStatusItem.isVisible`).
    pub fn item_visible(item: &NSStatusItem) -> bool {
        item.isVisible()
    }

    /// The mark on the status button: its size in points, the pixel size of each
    /// representation, whether it is a template, its accessibility description and the
    /// button's own VoiceOver label.
    pub fn button_mark(item: &NSStatusItem) -> Option<ButtonMark> {
        let button = item.button(main_thread())?;
        let image = button.image()?;
        let size = image.size();
        Some(ButtonMark {
            points: (size.width, size.height),
            pixels: image
                .representations()
                .iter()
                .map(|rep| (rep.pixelsWide(), rep.pixelsHigh()))
                .collect(),
            template: image.isTemplate(),
            description: image
                .accessibilityDescription()
                .map(|text| text.to_string()),
            label: button.accessibilityLabel().map(|text| text.to_string()),
        })
    }

    /// The status button's tooltip.
    pub fn button_tooltip(item: &NSStatusItem) -> Option<String> {
        Some(item.button(main_thread())?.toolTip()?.to_string())
    }

    /// Clicks the status button (opens the menu); false when there is none.
    pub fn click_button(item: &NSStatusItem) -> bool {
        item.button(main_thread()).is_some_and(|button| {
            // SAFETY: `performClick:` takes an optional sender; none is needed.
            unsafe { button.performClick(None) };
            true
        })
    }
}
