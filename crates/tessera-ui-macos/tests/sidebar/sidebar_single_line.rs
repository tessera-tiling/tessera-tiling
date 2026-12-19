// SPDX-License-Identifier: GPL-3.0-or-later
//! Every row of the Preferences sidebar is one line holding its full text, in every shipped
//! locale, at the default window size: no wrap and no ellipsis (the label's frame is at least
//! as wide as the text set on one line, and as tall as one line), and the page rows are
//! aligned: the icon starts at the same x in every row, the name sits 10 pt after its icon,
//! and the name and the icon are both centred on the row (not pinned to its top).
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The window is made transparent and click-through before the run loop can
//! draw it, and closed after each locale. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::Language;
    use crate::common::spin;

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBox, NSTableCellView, NSTableView,
        NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::NSString;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;

    fn table(view: &NSView) -> Option<Retained<NSTableView>> {
        if let Some(table) = view.downcast_ref::<NSTableView>() {
            return Some(table.retain());
        }
        view.subviews().iter().find_map(|child| table(&child))
    }

    /// The preferences window, transparent and click-through before the run loop can draw it.
    fn open(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
        let app = NSApplication::sharedApplication(mtm);
        adapter.activate_action(&preferences_page_action(SectionId::all()[0]));
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        for _ in 0..6 {
            spin();
        }
        window
    }

    fn rows_are_one_line(
        adapter: &AppKitRuntimeAdapter,
        language: &Language,
        locale: &str,
        mtm: MainThreadMarker,
    ) {
        language.switch_to(adapter, locale);
        let window = open(adapter, mtm);
        let content = window.contentView().expect("the window has content");
        let table = table(&content).expect("the window has a sidebar table");
        content.layoutSubtreeIfNeeded();
        let rows = table.numberOfRows();
        assert!(rows > 0, "{locale}: the sidebar has no rows");
        let mut icon_x = None;
        for row in 0..rows {
            let cell = table
                .viewAtColumn_row_makeIfNecessary(0, row, true)
                .and_then(|view| view.downcast::<NSTableCellView>().ok())
                .expect("a sidebar row is a table cell view");
            // SAFETY: plain property getters of a cell view on the main thread.
            let (name, icon) = unsafe { (cell.textField(), cell.imageView()) };
            if name.is_none() && crate::common::first_of::<NSBox>(&cell).is_some() {
                continue; // the line before the last group has no name
            }
            let name = name.expect("a row has its name label");
            let text = name.stringValue().to_string();
            // The same text and size on one line, as the row sets it: its natural size.
            // Measure with row's actual font; AppKit may size it differently from system default.
            let line = NSTextField::labelWithString(&NSString::from_str(&text), mtm);
            line.setFont(name.font().as_deref());
            let one_line = line.fittingSize();
            let frame = name.frame();
            assert!(
                frame.size.height < one_line.height * 1.5,
                "{locale}: {text:?} wraps: its label is {} pt tall, a line is {}",
                frame.size.height,
                one_line.height
            );
            if let Some(icon) = icon {
                assert!(
                    frame.size.width >= one_line.width - 0.5,
                    "{locale}: {text:?} is cut: its label is {} pt wide, the text needs {}",
                    frame.size.width,
                    one_line.width
                );
                cell.layoutSubtreeIfNeeded();
                // The row stands the least height the core declares (the item and the gap
                // under it), so the rows of sidebar keep their pitch.
                let tall = table.rectOfRow(row).size.height;
                let declared = f64::from(AppKitTable.metric(Measure::NavRowHeight));
                assert!(
                    (tall - declared).abs() <= 0.5,
                    "{locale}: {text:?}: its row is {tall} pt tall, the core declares {declared}"
                );
                let (icon, frame, cell_box) = (
                    icon.frame(),
                    // The constraints place the alignment rect: the label's frame is padded.
                    name.alignmentRectForFrame(name.frame()),
                    cell.bounds(),
                );
                let row_mid = cell_box.origin.y + cell_box.size.height / 2.0;
                let x = *icon_x.get_or_insert(icon.origin.x);
                assert!(
                    (icon.origin.x - x).abs() < 0.5,
                    "{locale}: {text:?}: icon starts at x={}, other rows at {x}",
                    icon.origin.x
                );
                let gap = frame.origin.x - (icon.origin.x + icon.size.width);
                assert!(
                    (gap - 10.0).abs() <= 1.0,
                    "{locale}: {text:?}: name is {gap} pt from its icon, not 10"
                );
                for (what, mid) in [
                    ("icon", icon.origin.y + icon.size.height / 2.0),
                    ("name", frame.origin.y + frame.size.height / 2.0),
                ] {
                    assert!(
                        // 1.5 pt covers pixel rounding; a top-pinned name is off by 5+.
                        (mid - row_mid).abs() <= 1.5,
                        "{locale}: {text:?}: {what} is centred at y={mid}, the row at {row_mid}"
                    );
                }
            }
        }
        window.close();
        for _ in 0..4 {
            spin();
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let language = Language::new("en");
        adapter.configure_preferences(
            language.model(),
            Rc::new({
                let language = language.clone();
                move || language.model()
            }),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        for locale in tessera_i18n::shipped_locales() {
            rows_are_one_line(&adapter, &language, locale, mtm);
            println!("test sidebar_rows_are_one_line[{locale}] ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
