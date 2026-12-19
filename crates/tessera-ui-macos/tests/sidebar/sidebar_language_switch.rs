// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar of the Preferences window follows a language the reader picks inside it: the
//! rows carry the new words and the column takes the width the new names need, so every row
//! stays one line. The column ends where a window built in that language puts it: for some
//! languages the longest name is wider than in the language the window spoke before, and a
//! column that keeps the old width wraps the new rows into two lines.
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The window is made transparent and click-through before the run loop can
//! draw it, and closed at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{grant, mac_model, settle, spin, unfold};

    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy,
        NSAttributedStringNSStringDrawing, NSBox, NSPopUpButton, NSSplitViewController,
        NSTableCellView, NSTableView, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSInteger, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;

    /// The preferences window on the Application page, transparent and click-through before
    /// the run loop can draw it, with the groups of the page unfolded: the language row
    /// stands inside one.
    fn open(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
        let window = crate::common::present(adapter, mtm, SectionId::Application);
        for _ in 0..6 {
            spin();
        }
        unfold(&window);
        window
    }

    /// The sidebar table finder uses the shared native-view walker.
    fn table(view: &NSView) -> Option<Retained<NSTableView>> {
        crate::common::first_of::<NSTableView>(view)
    }

    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find(view, matches)
    }

    /// The sidebar table of `window`, laid out.
    fn sidebar_table(window: &NSWindow) -> Retained<NSTableView> {
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        table(&content).expect("the window has a sidebar table")
    }

    /// The width the sidebar column holds: the split item whose view holds `table`, as the
    /// window set it.
    fn column_width(window: &NSWindow, table: &NSTableView, mtm: MainThreadMarker) -> f64 {
        let split = window
            .contentViewController()
            .and_then(|controller| controller.downcast::<NSSplitViewController>().ok())
            .expect("the window is a split view");
        split
            .splitViewItems()
            .iter()
            .find(|item| table.isDescendantOf(&item.viewController(mtm).view()))
            .expect("the sidebar is a split item")
            .minimumThickness()
    }

    /// A page row of the table (a row with its icon): its name label, and the width its text
    /// takes on one line.
    fn page_row(table: &NSTableView, row: NSInteger) -> Option<(Retained<NSTextField>, f64)> {
        let cell = table
            .viewAtColumn_row_makeIfNecessary(0, row, true)
            .and_then(|view| view.downcast::<NSTableCellView>().ok())?;
        // SAFETY: plain property getters of a cell view on the main thread.
        let (name, icon) = unsafe { (cell.textField(), cell.imageView()) };
        let name = name?;
        icon?;
        let natural = name.attributedStringValue().size().width;
        Some((name, natural))
    }

    /// What one line of `name`'s own font takes: the label the row sets it in.
    fn one_line(name: &NSTextField, mtm: MainThreadMarker) -> objc2_foundation::NSSize {
        let text = name.stringValue().to_string();
        let line = NSTextField::labelWithString(&NSString::from_str(&text), mtm);
        line.setFont(name.font().as_deref());
        line.fittingSize()
    }

    /// Every row of `table` is one line: the label of each row holds one line of its own
    /// font, a page row's name is not cut, and its row keeps the height the core declares.
    /// `language` names the language in the failures. The longest row is asserted by name
    /// and printed with the column: that is the row a stale column wraps first.
    fn assert_rows_one_line(
        table: &NSTableView,
        language: &str,
        width: f64,
        mtm: MainThreadMarker,
    ) {
        let rows = table.numberOfRows();
        assert!(rows > 0, "{language}: the sidebar has no rows");
        let mut longest: Option<(NSInteger, f64)> = None;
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
            let line = one_line(&name, mtm);
            let lines = (name.frame().size.height / line.height).round();
            assert_eq!(lines, 1.0, "{language}: {text:?} wraps into {lines} lines");
            if icon.is_none() {
                continue; // a group header has no icon
            }
            let natural = name.attributedStringValue().size().width;
            assert!(
                name.frame().size.width >= natural - 0.5,
                "{language}: {text:?} is cut: its label is {} pt wide, the text needs {natural}",
                name.frame().size.width
            );
            let tall = table.rectOfRow(row).size.height;
            let declared = f64::from(AppKitTable.metric(Measure::NavRowHeight));
            assert!(
                (tall - declared).abs() <= 0.5,
                "{language}: {text:?}: its row is {tall} pt tall, the core declares {declared}"
            );
            if longest.is_none_or(|(_, at)| natural > at) {
                longest = Some((row, natural));
            }
        }
        let (row, natural) = longest.expect("{language}: the sidebar has no page row");
        let (name, _) = page_row(table, row).expect("the longest row is a page row");
        let text = name.stringValue().to_string();
        let line = one_line(&name, mtm);
        assert_eq!(
            (name.frame().size.height / line.height).round(),
            1.0,
            "{language}: the longest row {text:?} wraps"
        );
        println!(
            "{language}: column {width} pt, longest {text:?} takes {natural:.1} pt on one line"
        );
    }

    /// The reader picks `locale` in the language row of the Application page: the pop-up
    /// sends its choice the way the window offers it.
    fn pick_language(window: &NSWindow, locale: &str) {
        let content = window.contentView().expect("the window has content");
        let label = Localizer::with_locale("en").text("ui-label-language");
        let popup = find(&content, &|view| {
            view.downcast_ref::<NSPopUpButton>().is_some_and(|popup| {
                popup
                    .accessibilityLabel()
                    .is_some_and(|found| found.to_string() == label)
            })
        })
        .expect("the page has the language row")
        .downcast::<NSPopUpButton>()
        .expect("the language row is a pop-up");
        let want = tessera_i18n::language_name(locale);
        let at = (0..popup.numberOfItems())
            .find(|&item| popup.itemTitleAtIndex(item).to_string() == want)
            .unwrap_or_else(|| panic!("the pop-up lists {want}"));
        popup.selectItemAtIndex(at);
        let action = popup.action().expect("the language pop-up has an action");
        // SAFETY: the target and action are attached by the page.
        let sent = unsafe { popup.sendAction_to(Some(action), popup.target().as_deref()) };
        assert!(sent, "the language pop-up sent its choice");
    }

    /// The window opens in English, the reader picks Russian in its language row, and the
    /// sidebar follows: the rows carry the Russian words, every row is one line in both
    /// languages, the column grows past the width English needed (the longest Russian name
    /// is wider), and a window built in Russian takes the same column.
    fn language_switch(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) {
        let ru = Localizer::with_locale("ru");

        let window = open(adapter, mtm);
        let table = sidebar_table(&window);
        let en_width = column_width(&window, &table, mtm);
        assert_rows_one_line(&table, "en", en_width, mtm);

        pick_language(&window, "ru");
        for _ in 0..6 {
            spin();
        }
        settle(&window);
        let speaks_ru = SectionId::Session.title(&ru);
        assert!(
            (0..table.numberOfRows()).any(|row| {
                page_row(&table, row)
                    .is_some_and(|(name, _)| name.stringValue().to_string() == speaks_ru)
            }),
            "ru: the sidebar still lists its rows in en"
        );
        let ru_width = column_width(&window, &table, mtm);
        assert!(
            ru_width > en_width,
            "ru: the column holds {ru_width} pt, en needed {en_width}: the ru names need more"
        );
        assert_rows_one_line(&table, "ru", ru_width, mtm);

        // A window built in Russian takes the same column: the change measured it again.
        window.close();
        for _ in 0..4 {
            spin();
        }
        let rebuilt = open(adapter, mtm);
        let table = sidebar_table(&rebuilt);
        settle(&rebuilt);
        let built_width = column_width(&rebuilt, &table, mtm);
        assert!(
            (built_width - ru_width).abs() < 0.5,
            "ru: the changed window holds {ru_width} pt, a window built in ru takes {built_width}"
        );
        assert_rows_one_line(&table, "ru, rebuilt", built_width, mtm);
        rebuilt.close();
        for _ in 0..4 {
            spin();
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        grant(&adapter);
        // The snapshot reads the language the last choice saved, as the application's does.
        let locale = Rc::new(Cell::new("en"));
        let snapshot = {
            let locale = Rc::clone(&locale);
            Rc::new(move || mac_model(&Localizer::with_locale(locale.get())))
        };
        let chosen = {
            let locale = Rc::clone(&locale);
            Rc::new(move |change: PreferencesChange| {
                if let PreferencesChange::SetLanguage(tag) = change {
                    let saved = tag.unwrap_or(tessera_i18n::FALLBACK_LOCALE);
                    locale.set(Localizer::with_locale(saved).locale());
                }
                Ok(())
            })
        };
        adapter.configure_preferences(
            mac_model(&Localizer::with_locale("en")),
            snapshot,
            Rc::new(|| OpenWindows::Unsupported),
            None,
            chosen,
        );
        language_switch(&adapter, mtm);
        println!("test sidebar_language_switch ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
