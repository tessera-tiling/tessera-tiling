// SPDX-License-Identifier: GPL-3.0-or-later
//! The reported row of the Preferences sidebar (`ui-tab-session`, "Areas and windows")
//! and the widest page name keep one line, and their rows the height the core declares, in
//! every shipped locale, selected and not: the selection draws the name in a heavier face,
//! and a line that wraps makes the row taller than `Measure::NavRowHeight`, breaking the
//! pitch of the list. Each row is measured before and after its selection, so both states
//! are held to the same line.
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
        NSApplication, NSApplicationActivationPolicy, NSAttributedStringNSStringDrawing, NSFont,
        NSFontAttributeName, NSTableCellView, NSTableView, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSInteger, NSString};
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

    /// `name` on one line at the height the row declares: no wrap (its frame holds the whole
    /// text and is one line tall) and the row keeps `Measure::NavRowHeight`.
    fn assert_one_line(
        table: &NSTableView,
        row: NSInteger,
        name: &NSTextField,
        natural: f64,
        locale: &str,
        state: &str,
        mtm: MainThreadMarker,
    ) {
        let frame = name.frame();
        let line = one_line(name, mtm);
        let text = name.stringValue().to_string();
        assert!(
            frame.size.width >= natural - 0.5,
            "{locale} {state}: {text:?} is cut: its label is {} pt wide, the text needs {natural}",
            frame.size.width
        );
        assert!(
            frame.size.height < line.height * 1.5,
            "{locale} {state}: {text:?} wraps: its label is {} pt tall, a line is {}",
            frame.size.height,
            line.height
        );
        let declared = f64::from(AppKitTable.metric(Measure::NavRowHeight));
        let tall = table.rectOfRow(row).size.height;
        assert!(
            (tall - declared).abs() <= 0.5,
            "{locale} {state}: {text:?}: its row is {tall} pt tall, the core declares {declared}"
        );
    }

    /// The longest page name of the sidebar: the row whose text takes the most room on one
    /// line, and the section that row opens.
    fn longest(table: &NSTableView, language: &Language) -> (NSInteger, SectionId) {
        let localizer = language.localizer();
        let mut longest = (NSInteger::MIN, 0.0, SectionId::all()[0]);
        for row in 0..table.numberOfRows() {
            let Some((name, natural)) = page_row(table, row) else {
                continue; // a group header has no icon
            };
            let text = name.stringValue().to_string();
            let Some(section) = SectionId::all()
                .iter()
                .copied()
                .find(|section| section.title(&localizer) == text)
            else {
                continue; // the permissions row opens no section
            };
            if natural > longest.1 {
                longest = (row, natural, section);
            }
        }
        assert!(longest.0 >= 0, "no section row is on screen");
        (longest.0, longest.2)
    }

    /// The row of `section`: its name is the section's localized title.
    fn row_of(table: &NSTableView, language: &Language, section: SectionId) -> NSInteger {
        let title = section.title(&language.localizer());
        (0..table.numberOfRows())
            .find(|&row| {
                page_row(table, row)
                    .is_some_and(|(name, _)| name.stringValue().to_string() == title)
            })
            .unwrap_or(NSInteger::MIN)
    }

    /// The reported row (`ui-tab-session`) and the widest name of the list — the same row
    /// when the session's name is the widest — each one line at the height the row declares,
    /// selected and not: the window opens on the first section, so every goal row is
    /// measured unselected first, then selected by its own action.
    fn selected_line(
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
        let session = row_of(&table, language, SectionId::Session);
        assert!(session >= 0, "{locale}: the sidebar has no session row");
        let (widest, section) = longest(&table, language);
        let mut goals = vec![(session, SectionId::Session)];
        if widest != session {
            goals.push((widest, section));
        }
        for state in ["unselected", "selected"] {
            for (row, section) in &goals {
                if state == "selected" {
                    adapter.activate_action(&preferences_page_action(*section));
                    for _ in 0..4 {
                        spin();
                    }
                    content.layoutSubtreeIfNeeded();
                    assert_eq!(
                        table.selectedRow(),
                        *row,
                        "{locale}: the section {section:?} did not select its row"
                    );
                }
                let (name, natural) = page_row(&table, *row).expect("a goal row is a page row");
                let cell = table
                    .viewAtColumn_row_makeIfNecessary(0, *row, true)
                    .and_then(|view| view.downcast::<NSTableCellView>().ok())
                    .expect("a goal row is a table cell view");
                let label = table.convertRect_fromView(name.frame(), Some(&cell));
                // The face the row wears: the selection draws the name in a heavier one.
                let shown = name.attributedStringValue();
                // SAFETY: an AppKit constant naming the font of the first character.
                let worn = unsafe {
                    shown.attribute_atIndex_effectiveRange(
                        NSFontAttributeName,
                        0,
                        std::ptr::null_mut(),
                    )
                }
                .and_then(|value| value.downcast::<NSFont>().ok());
                let worn = worn.map(|font| (font.fontName().to_string(), font.pointSize()));
                println!(
                    "{locale} {state}: {:?} natural {natural:.1}, label x {:.1} width {:.1} height {:.1}, cell {:.1}, row {}, sidebar {}, worn {:?}",
                    name.stringValue().to_string(),
                    label.origin.x,
                    label.size.width,
                    label.size.height,
                    cell.bounds().size.width,
                    table.rectOfRow(*row).size.height,
                    table.frame().size.width,
                    worn,
                );
                assert_one_line(&table, *row, &name, natural, locale, state, mtm);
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
            selected_line(&adapter, &language, locale, mtm);
            println!("test sidebar_selected_line[{locale}] ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
