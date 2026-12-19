// SPDX-License-Identifier: GPL-3.0-or-later
//! The selected Preferences sidebar row keeps its label inside the selection pill and the
//! visible column (every shipped locale), also after the sidebar width changes and in a short
//! window, and the sidebar shows no scroller while its rows fit.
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
        NSApplication, NSApplicationActivationPolicy, NSAttributedStringNSStringDrawing,
        NSSplitView, NSTableCellView, NSTableView, NSView, NSWindow,
    };
    use objc2_foundation::NSSize;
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

    fn split(view: &NSView) -> Option<Retained<NSSplitView>> {
        if let Some(split) = view.downcast_ref::<NSSplitView>() {
            return Some(split.retain());
        }
        view.subviews().iter().find_map(|child| split(&child))
    }

    /// Every row's label is untruncated, the column spans the clip view, and the selected
    /// row's pill spans the clip width.
    fn measure(table: &NSTableView, locale: &str, state: &str) {
        let scroll = table.enclosingScrollView().expect("the table scrolls");
        let clip = scroll.contentView().bounds().size.width;
        let column = table.tableColumns().objectAtIndex(0);
        // AppKit insets both sides by the declared source-list row metric.
        let inset = table.frame().size.width - column.width();
        let expected_inset = 2.0 * f64::from(AppKitTable.metric(Measure::SidebarRowInset));
        assert!(
            (table.frame().size.width - clip).abs() <= 1.0 && (inset - expected_inset).abs() <= 1.0,
            "{locale} {state}: column {} wide, table {}, clip {clip}",
            column.width(),
            table.frame().size.width
        );
        let row = table.selectedRow();
        let pill = table.rectOfRow(row);
        assert!(
            (pill.size.width - clip).abs() <= 1.0,
            "{locale} {state}: selected row {} wide, clip {clip}",
            pill.size.width
        );
        for index in 0..table.numberOfRows() {
            let Some(cell) = table
                .viewAtColumn_row_makeIfNecessary(0, index, true)
                .and_then(|view| view.downcast::<NSTableCellView>().ok())
            else {
                continue; // a group row has no name label
            };
            // SAFETY: plain property getter of a cell view on the main thread.
            let Some(name) = (unsafe { cell.textField() }) else {
                continue;
            };
            let need = name.attributedStringValue().size().width;
            assert!(
                need <= name.frame().size.width + 0.5,
                "{locale} {state}: row {index} label needs {need}, has {}",
                name.frame().size.width
            );
        }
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

    /// The selected row's label lies inside its row (the selection pill) and the visible
    /// column, and the sidebar shows no scroller while its rows fit.
    fn selection_fits(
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
        let row = table.selectedRow();
        assert!(row >= 0, "{locale}: no row is selected");
        let cell = table
            .viewAtColumn_row_makeIfNecessary(0, row, true)
            .and_then(|view| view.downcast::<NSTableCellView>().ok())
            .expect("the selected row is a table cell view");
        // SAFETY: plain property getter of a cell view on the main thread.
        let name = unsafe { cell.textField() }.expect("the row has its name label");
        let pill = table.rectOfRow(row);
        let visible = table.visibleRect();
        let label = table.convertRect_fromView(name.frame(), Some(&cell));
        let right = label.origin.x + label.size.width;
        assert!(
            right <= pill.origin.x + pill.size.width + 0.5,
            "{locale}: label ends at {right}, the selection at {}",
            pill.origin.x + pill.size.width
        );
        assert!(
            right <= visible.origin.x + visible.size.width + 0.5,
            "{locale}: label ends at {right}, the visible column at {}",
            visible.origin.x + visible.size.width
        );
        let scroll = table.enclosingScrollView().expect("the table scrolls");
        let fits = table.frame().size.height <= scroll.contentSize().height + 0.5;
        assert!(fits, "{locale}: the rows do not fit the sidebar");
        let shown = scroll.hasVerticalScroller() && !scroll.autohidesScrollers();
        assert!(
            !shown,
            "{locale}: the sidebar shows a scroller though its rows fit"
        );
        measure(&table, locale, "initial");
        if let Some(split) = split(&content) {
            for width in [320.0, 220.0] {
                split.setPosition_ofDividerAtIndex(width, 0);
                content.layoutSubtreeIfNeeded();
                for _ in 0..4 {
                    spin();
                }
                measure(&table, locale, &format!("sidebar {width}"));
            }
        }
        // Short window: the rows exceed the height and the scroller must not narrow them.
        let mut frame = window.frame();
        frame.size = NSSize::new(frame.size.width, 240.0);
        window.setFrame_display(frame, false);
        content.layoutSubtreeIfNeeded();
        for _ in 0..4 {
            spin();
        }
        assert!(
            table.frame().size.height > scroll.contentSize().height,
            "{locale}: rows still fit the short window"
        );
        measure(&table, locale, "short");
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
            selection_fits(&adapter, &language, locale, mtm);
            println!("test sidebar_selection_fits[{locale}] ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
