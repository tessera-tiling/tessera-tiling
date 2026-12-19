// SPDX-License-Identifier: GPL-3.0-or-later
//! The purpose the permission page tree declares wraps at 62 characters inside the page, its
//! buttons sit below it without overlap, and the whole text stays visible (no clipped or
//! truncated line).
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session,
//! not Accessibility access.
#[cfg(target_os = "macos")]
mod native {
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSAttributedStringNSStringDrawing, NSButton,
        NSTextField, NSView,
    };
    use objc2_core_foundation::CGRect;
    use objc2_foundation::NSString;
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui_macos::preferences::permission::view::permission_page;

    fn measure_ch() -> f64 {
        use tessera_ui::toolkit::layout::TranslationTable;
        f64::from(
            tessera_ui_tables::macos::AppKitTable
                .metric(tessera_ui::toolkit::names::Measure::IntroChars),
        )
    }

    fn find<T: objc2::Message>(
        view: &NSView,
        pick: &dyn Fn(&NSView) -> Option<Retained<T>>,
        out: &mut Vec<Retained<T>>,
    ) {
        for sub in view.subviews().iter() {
            out.extend(pick(&sub));
            find(&sub, pick, out);
        }
    }

    /// The frame of `view` in `page` coordinates.
    fn in_page(page: &NSView, view: &NSView) -> CGRect {
        // SAFETY: `superview` only reads the view tree, on the main thread.
        let parent = unsafe { view.superview() };
        page.convertRect_fromView(view.frame(), parent.as_deref())
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let localizer = Localizer::with_locale("en");
        let (page, _panel) = permission_page(mtm, &localizer, DrawnValues::DEFAULT, || {}, || {});
        page.layoutSubtreeIfNeeded();
        let size = page.fittingSize();
        page.setFrameSize(size);
        page.layoutSubtreeIfNeeded();

        let purpose = localizer.text("ui-permission-accessibility-purpose");
        let mut fields = Vec::new();
        find(
            &page,
            &|v| v.downcast_ref::<NSTextField>().map(|f| f.retain()),
            &mut fields,
        );
        let text = NSString::from_str(&purpose);
        let description = fields
            .iter()
            .find(|f| f.stringValue().isEqualToString(&text))
            .expect("the purpose label is on the page");
        let frame = in_page(&page, description);

        // At most 62 characters: the label is no wider than 62 advances of "0" in its own font.
        let zero = NSTextField::labelWithString(&NSString::from_str("0"), mtm);
        zero.setFont(description.font().as_deref());
        let ch = zero.attributedStringValue().size().width;
        assert!(
            frame.size.width <= measure_ch() * ch + 0.5,
            "purpose {} wide, limit {}",
            frame.size.width,
            measure_ch() * ch
        );

        // It wrapped (it is longer than one line), and the frame holds every wrapped line.
        let probe = NSTextField::wrappingLabelWithString(&text, mtm);
        probe.setFont(description.font().as_deref());
        let one_line = probe.fittingSize().height;
        probe.setPreferredMaxLayoutWidth(frame.size.width);
        let wrapped = probe.fittingSize().height;
        assert!(wrapped > one_line * 1.5, "text did not wrap");
        assert!(
            frame.size.height + 0.5 >= wrapped,
            "purpose clipped: {} high, needs {wrapped}",
            frame.size.height
        );
        let bounds = page.bounds();
        assert!(
            frame.origin.x >= bounds.origin.x - 0.5
                && frame.origin.x + frame.size.width <= bounds.origin.x + bounds.size.width + 0.5
                && frame.origin.y >= bounds.origin.y - 0.5
                && frame.origin.y + frame.size.height <= bounds.origin.y + bounds.size.height + 0.5,
            "purpose {frame:?} outside page {bounds:?}"
        );

        // The buttons do not overlap the text.
        let mut buttons = Vec::new();
        find(
            &page,
            &|v| v.downcast_ref::<NSButton>().map(|b| b.retain()),
            &mut buttons,
        );
        assert!(buttons.len() >= 2, "expected the two action buttons");
        for button in &buttons {
            let b = in_page(&page, button);
            let apart = b.origin.x + b.size.width <= frame.origin.x
                || frame.origin.x + frame.size.width <= b.origin.x
                || b.origin.y + b.size.height <= frame.origin.y
                || frame.origin.y + frame.size.height <= b.origin.y;
            assert!(apart, "button {b:?} overlaps the purpose {frame:?}");
        }
        println!("test permission_description_fits ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
