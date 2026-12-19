// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-monitor layout matrix of the Layouts page keeps every pop-up as wide as its longest
//! layout name, with three monitors, at fixed window widths: a matrix whose cells do not fit
//! side by side takes the compact form alone (no head, every cell led by the name of its
//! monitor); one that fits keeps a single head line that names each monitor once.
//!
//! `harness = false`: the page is a view that only exists on the process main thread; it
//! needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSPopUpButton,
        NSStackView, NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize};
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{ArrangementChoice, WorkspaceLayoutRow};
    use tessera_ui::toolkit::layout::TranslationTable;

    fn popups(
        view: &NSView,
        heads: &[String],
        out: &mut Vec<Retained<NSPopUpButton>>,
        monitors: &mut Vec<Retained<NSTextField>>,
    ) {
        if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
            out.push(popup.retain());
        }
        // The bare name of a monitor shows once in the head of the wide table, or before each
        // cell of the compact one. Other text of the page (the tag of the card shown) may name a
        // monitor inside a sentence.
        if let Some(title) = view.downcast_ref::<NSTextField>()
            && !title.isHiddenOrHasHiddenAncestor()
            && heads.contains(&title.stringValue().to_string())
        {
            monitors.push(title.retain());
        }
        for child in view.subviews().iter() {
            popups(&child, heads, out, monitors);
        }
    }

    /// The width of the page column in a page container `width` points wide: the container,
    /// never past the cap of the column.
    fn column(width: f64) -> f64 {
        width
            .min(f64::from(tessera_ui_tables::macos::AppKitTable.metric(
                tessera_ui::toolkit::names::Measure::PageColumnMaxWidth,
            )))
    }

    /// The window of `width` points the page is laid out in, as the preferences window does.
    fn laid_out(mtm: MainThreadMarker, page: &NSView, width: f64) -> Retained<NSWindow> {
        // SAFETY: a plain titled window on the main thread, closed by the test.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(
                    NSPoint::new(-10_000.0, -10_000.0),
                    NSSize::new(width, 900.0),
                ),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the test keeps its own reference and closes the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.setContentView(Some(page));
        // The preferences window keeps its width, whatever the page holds: the page is held at
        // its column, so a table that does not fit folds instead of growing the window.
        page.widthAnchor()
            .constraintEqualToConstant(column(width))
            .setActive(true);
        page.layoutSubtreeIfNeeded();
        window
    }

    /// Three monitors named as macOS names them, of unequal lengths.
    const MONITORS: [&str; 3] = ["Built-in Retina Display", "DELL P2319H", "DELL S2721DGF"];

    /// `POPUP_MAX_WIDTH` of the preference controls, crate-private: the widest a pop-up grows.
    const POPUP_CAP: f64 = 360.0;
    /// Page chrome taken off the window width beside the sidebar. Assumed, not measured.
    const PAGE_CHROME: f64 = 116.0;

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        // Window widths in points, fixed so the result never depends on the host screen. In
        // pt-BR the pop-ups list every layout: at 960 pt the cells do not fit side by side, so
        // the table alone takes the compact form and each of its 9 cells names its monitor.
        // In fr the pop-ups list one short layout: the cells fit side by side at 1040 pt and at
        // the width the window opens with, under one head line that names each monitor once;
        // at 960 pt and 880 pt they do not, and the table folds.
        for (locale, sidebar, width, wide) in [
            ("pt-BR", 216.0, 960.0, false),
            ("fr", 260.0, 960.0, false),
            ("fr", 260.0, 880.0, false),
            ("fr", 260.0, 1040.0, true),
            (
                "fr",
                260.0,
                f64::from(tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width()),
                true,
            ),
        ] {
            let localizer = Rc::new(tessera_i18n::Localizer::with_locale(locale));
            let mut model = crate::common::mac_model(&localizer);
            if locale == "fr" {
                model.layouts.active_cycle = vec![tessera_core::layout::LayoutId::Column];
            }
            model.per_workspace_layouts = true;
            model.arrangement = ArrangementChoice::IndependentPerOutput;
            model.outputs = MONITORS.iter().map(|name| (*name).to_owned()).collect();
            model.workspace_layout_rows = (1..=3)
                .map(|workspace| WorkspaceLayoutRow {
                    workspace,
                    name: String::new(),
                    layout: tessera_core::layout::LayoutId::Column,
                })
                .collect();
            let mut fitted = tessera_ui_macos::page_for_test(
                model,
                SectionId::Layouts,
                width
                    <= f64::from(
                        tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width(),
                    ),
                mtm,
            );
            let page = fitted.view.clone();
            // The page container excludes the localized sidebar and the surrounding page chrome.
            let page_width = width - sidebar - PAGE_CHROME;
            let window = laid_out(mtm, &page, page_width);
            let settle = || {
                for _ in 0..4 {
                    page.layoutSubtreeIfNeeded();
                    NSRunLoop::currentRunLoop()
                        .runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
                }
            };
            settle();
            // The page now has its width: the window fits it, as it does on each change of width.
            fitted.fit();
            settle();
            let held = page.frame().size.width;
            assert!(
                (held - column(page_width)).abs() < 0.5,
                "the {locale} page at {width} pt is {held} pt wide, not {} pt",
                column(page_width)
            );
            let mut found = Vec::new();
            let mut monitors = Vec::new();
            let heads: Vec<String> = MONITORS.iter().map(|name| (*name).to_owned()).collect();
            popups(&page, &heads, &mut found, &mut monitors);
            let names: Vec<String> = monitors
                .iter()
                .map(|title| title.stringValue().to_string())
                .collect();
            if wide {
                assert_eq!(
                    monitors.len(),
                    3,
                    "the head of the {locale} matrix at {width} pt names each monitor once: {names:?}"
                );
            } else {
                assert_eq!(
                    monitors.len(),
                    9,
                    "each cell of the compact {locale} matrix at {width} pt names its monitor, under no head: {names:?}"
                );
                for name in &monitors {
                    let leads = name.convertRect_toView(name.bounds(), None);
                    assert!(
                        found.iter().any(|popup| {
                            let cell = popup.convertRect_toView(popup.bounds(), None);
                            let middle = |rect: NSRect| rect.origin.y + rect.size.height / 2.0;
                            (middle(cell) - middle(leads)).abs() < 2.0
                                && cell.origin.x >= leads.origin.x + leads.size.width
                        }),
                        "the name {} leads a pop-up on its line",
                        name.stringValue()
                    );
                }
            }
            // The table has a cell for each area and monitor the model holds; every one of
            // them is a pop-up that shows the layout of its cell.
            assert!(
                found.len() >= 3,
                "the table has a pop-up for each monitor: {}",
                found.len()
            );
            for popup in &found {
                let (frame, wanted) =
                    (popup.frame().size.width, popup.intrinsicContentSize().width);
                // The cells are held at their longest layout name, up to the pop-up cap.
                assert!(
                    frame + 0.5 >= wanted.min(POPUP_CAP),
                    "a pop-up of the {locale} matrix is cut: {frame} < {wanted} in a {page_width} pt page"
                );
            }
            // The compact table has no head: the column checks hold for the wide one.
            if !wide {
                window.close();
                continue;
            }
            // The head and every row share one column geometry: the title column starts at
            // the row's inline inset, each head column stands over the cells of its monitor, and
            // the head is as tall as its text and its own block padding.
            // SAFETY: the views are on the main thread and in the window's tree.
            let head_row = unsafe { monitors[0].superview() }.expect("the head of the table");
            // SAFETY: as above.
            let table = unsafe { head_row.superview() }.expect("the table");
            let lines: Vec<Retained<NSStackView>> = table
                .downcast_ref::<NSStackView>()
                .expect("the table stacks its lines")
                .arrangedSubviews()
                .iter()
                .filter_map(|line| line.downcast_ref::<NSStackView>().map(|line| line.retain()))
                .collect();
            let (head, rows) = lines.split_first().expect("a head over the rows");
            let edges = |view: &NSView| {
                let frame = view.alignmentRectForFrame(view.frame());
                (frame.origin.x, frame.size.width)
            };
            let inset = head.edgeInsets();
            let parts = head.arrangedSubviews();
            let tallest = parts
                .iter()
                .skip(1)
                .map(|part| part.frame().size.height)
                .fold(0.0, f64::max);
            assert!(
                head.frame().size.height <= tallest + inset.top + inset.bottom + 0.5,
                "the head of the {locale} matrix at {width} pt is {} tall over a {tallest} pt line",
                head.frame().size.height
            );
            for row in rows {
                let cells = row.arrangedSubviews();
                let (title, _) = edges(&cells.objectAtIndex(0));
                assert!(
                    (title - row.edgeInsets().left).abs() <= 1.0,
                    "a row title of the {locale} matrix at {width} pt starts at {title}"
                );
                for (column, cell) in parts.iter().zip(cells.iter()).skip(1) {
                    let (column, cell) = (edges(&column), edges(&cell));
                    assert!(
                        (column.0 - cell.0).abs() <= 1.0 && (column.1 - cell.1).abs() <= 1.0,
                        "a head column of the {locale} matrix at {width} pt at {column:?} is not over its cells at {cell:?}"
                    );
                }
            }
            for monitor in &monitors {
                let head = monitor.convertRect_toView(monitor.bounds(), None).origin.x;
                assert!(
                    found.iter().any(|popup| {
                        let cell = popup.convertRect_toView(popup.bounds(), None).origin.x;
                        (0.0..=90.0).contains(&(cell - head))
                    }),
                    "monitor header {} does not align with a layout cell at {head}",
                    monitor.stringValue()
                );
            }
            window.close();
        }
        println!("test layouts_matrix_popups ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
