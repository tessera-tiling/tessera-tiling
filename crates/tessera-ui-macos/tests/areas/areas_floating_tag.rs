// SPDX-License-Identifier: GPL-3.0-or-later
//! The tag that marks a floating window in the window list of the Areas page is a pill one
//! line of its text tall plus the block padding and border the core declares, with that line
//! in its middle, though the row around it is taller.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::placed;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField, NSView};
    use objc2_foundation::NSString;
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesModel, WorkspaceLayoutRow};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::Text;
    use tessera_ui::{ActionBus, PreferencesHost, SESSION_CHANGED_ACTION};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The rows of `view`'s own drawing that hold ink, the first and the one past the last, in
    /// points from its top.
    fn ink_rows(view: &NSView) -> (f64, f64) {
        let bounds = view.bounds();
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let inked: Vec<isize> = (0..bitmap.pixelsHigh())
            .filter(|&y| {
                (0..bitmap.pixelsWide()).any(|x| {
                    bitmap
                        .colorAtX_y(x, y)
                        .is_some_and(|pixel| pixel.alphaComponent() > 0.3)
                })
            })
            .collect();
        let scale = bitmap.pixelsHigh() as f64 / bounds.size.height;
        let (Some(&first), Some(&last)) = (inked.first(), inked.last()) else {
            panic!("the view draws its text");
        };
        (first as f64 / scale, (last + 1) as f64 / scale)
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.workspace_layout_rows = vec![WorkspaceLayoutRow {
            workspace: 0,
            name: "Area 1".to_owned(),
            layout: LayoutId::Tall,
        }];
        let mut floating = placed("Notes", 1, 0);
        floating.placement.as_mut().expect("a placed window").state =
            tessera_ui::preferences::PlacementState::Floating;
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new(move || model.clone());
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new(move || OpenWindows::Listed(vec![floating.clone()])),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        adapter.activate_action(SESSION_CHANGED_ACTION);
        let page = window.contentView().expect("the window has content");
        page.layoutSubtreeIfNeeded();

        let label = crate::common::find_text(&page, "Floating").expect("the floating tag");
        // SAFETY: the label is a live view on the main thread.
        let pill = unsafe { label.superview() }.expect("the label sits in its pill");
        let values = DrawnValues::DEFAULT.areas.tag;
        let size = tessera_ui_tables::macos::font_size(Text::Body) * f64::from(values.text_percent)
            / 100.0;
        let line = size * f64::from(Text::Body.line_height_permille()) / 1000.0;
        let height = pill.frame().size.height;
        let wanted = line + 2.0 * f64::from(values.padding_block + values.border_width);
        assert!(
            (height - wanted).abs() <= 1.0,
            "the pill is {height} pt tall, one line and its padding is {wanted} pt"
        );

        // The same text at its natural height: where its ink sits in its own line.
        let natural = NSTextField::labelWithString(&NSString::from_str("Floating"), mtm);
        natural.setFont(label.font().as_deref());
        natural.setFrameSize(natural.fittingSize());
        let (above, below) = ink_rows(&natural);
        let under = natural.frame().size.height - below;
        let (top, bottom) = ink_rows(&label);
        let frame = pill.convertRect_fromView(label.bounds(), Some(&label));
        let from_top = if pill.isFlipped() {
            frame.origin.y
        } else {
            height - frame.origin.y - frame.size.height
        };
        let (line_top, line_bottom) = (from_top + top - above, from_top + bottom + under);
        let centre = f64::midpoint(line_top, line_bottom);
        assert!(
            (centre - height / 2.0).abs() <= 1.0,
            "the text line {line_top}..{line_bottom} is centred in the pill of {height} pt"
        );
        println!("test areas_floating_tag ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
