// SPDX-License-Identifier: GPL-3.0-or-later
//! The redesigned pages at the window's minimum width in the longest locales: no label or button is cut, no view scrolls sideways, and every control has a name VoiceOver reads.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end. Needs a macOS session with
//! a window server. Each case builds its own session; a name on the command line runs only the
//! cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::common::cut_text::text_is_cut;
    use crate::common::{find_view as find, settle, walk};

    use crate::new_pages::*;
    use objc2::rc::Retained;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSButton, NSClipView, NSPopUpButton, NSScrollView,
        NSSegmentedControl, NSSlider, NSSwitch, NSTableCellView, NSTableView, NSTextField, NSView,
        NSWindow,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;

    /// The pages this change redesigned, in the order of the sidebar.
    const NEW_PAGES: [SectionId; 5] = [
        SectionId::Session,
        SectionId::Rules,
        SectionId::Layouts,
        SectionId::Shortcuts,
        SectionId::About,
    ];

    /// The longest shipped locales for the controls of these pages.
    const LONGEST_LOCALES: [&str; 3] = ["de", "fr", "ru"];

    /// What was found wrong, one line each.
    #[derive(Default)]
    struct Findings(Vec<String>);

    impl Findings {
        fn add(&mut self, scope: &str, view: &NSView, what: &str) {
            self.0.push(format!("{scope}: {} {what}", describe(view)));
        }
    }

    /// The class of a view and what it shows, for a message.
    fn describe(view: &NSView) -> String {
        let class = view.class().name().to_string_lossy().into_owned();
        let shown = if let Some(button) = view.downcast_ref::<NSButton>() {
            button.title().to_string()
        } else if let Some(text) = view.downcast_ref::<NSTextField>() {
            text.stringValue().to_string()
        } else {
            String::new()
        };
        let label = view
            .accessibilityLabel()
            .map(|label| label.to_string())
            .unwrap_or_default();
        format!("{class} \"{shown}\" [label \"{label}\"]")
    }

    /// Every row on screen of every table under `view` is at least as tall as the text of its
    /// label at the width the label has: a page name of the sidebar must not wrap in de and ru. A row
    /// scrolled out of sight has no laid-out cell, so it is not measured.
    fn rows_fit_their_text(view: &NSView, scope: &str, cuts: &mut Findings) {
        if view.isHidden() {
            return;
        }
        if let Some(table) = view.downcast_ref::<NSTableView>() {
            let shown = table.rowsInRect(table.visibleRect());
            for row in shown.location..shown.location + shown.length {
                let row = row.cast_signed();
                let Some(cell) = table
                    .viewAtColumn_row_makeIfNecessary(0, row, false)
                    .and_then(|view| view.downcast::<NSTableCellView>().ok())
                else {
                    continue;
                };
                // SAFETY: a plain getter of the cell, on the main thread.
                let Some(label) = (unsafe { cell.textField() }) else {
                    continue;
                };
                let Some(text) = label.cell() else {
                    continue;
                };
                let wrapped = text.cellSizeForBounds(NSRect::new(
                    NSPoint::ZERO,
                    NSSize::new(label.frame().size.width, 100_000.0),
                ));
                if table.rectOfRow(row).size.height + 0.5 < wrapped.height {
                    cuts.add(
                        scope,
                        &label,
                        &format!(
                            "is {} pt tall in a row of {} pt",
                            wrapped.height,
                            table.rectOfRow(row).size.height
                        ),
                    );
                }
            }
        }
        for child in view.subviews() {
            rows_fit_their_text(&child, scope, cuts);
        }
    }

    /// Whether `view` has a name a screen reader reads: its accessibility label or title, the
    /// label view that names it, or (a button) its own title.
    fn is_named(view: &NSView) -> bool {
        if !text_of(view.accessibilityLabel()).trim().is_empty()
            || !text_of(view.accessibilityTitle()).trim().is_empty()
            || view.accessibilityTitleUIElement().is_some()
        {
            return true;
        }
        match view.downcast_ref::<NSButton>() {
            Some(button) if view.downcast_ref::<NSPopUpButton>().is_none() => {
                !button.title().to_string().trim().is_empty()
            }
            _ => false,
        }
    }

    /// The clip view of the scroll view `view` sits in, whose width it may not exceed.
    fn nearest_clip(view: &NSView) -> Option<Retained<NSView>> {
        // SAFETY: a plain view-hierarchy getter, on the main thread.
        let mut ancestor = unsafe { view.superview() };
        while let Some(current) = ancestor {
            if current.downcast_ref::<NSClipView>().is_some()
                // SAFETY: a plain view-hierarchy getter, on the main thread.
                && unsafe { current.superview() }
                    .is_some_and(|parent| parent.downcast_ref::<NSScrollView>().is_some())
            {
                return Some(current);
            }
            // SAFETY: a plain view-hierarchy getter, on the main thread.
            ancestor = unsafe { current.superview() };
        }
        None
    }

    /// Visits the visible views under `view`, recording what is cut, what scrolls sideways and
    /// what has no name.
    fn inspect_geometry(
        content: &NSView,
        scope: &str,
        cuts: &mut Findings,
        sideways: &mut Findings,
    ) {
        walk(content, &mut |view| {
            if view.isHiddenOrHasHiddenAncestor() {
                return;
            }
            if let Some(clip) = nearest_clip(view) {
                let at = view.convertRect_toView(view.bounds(), Some(&clip));
                if at.size.width > 0.0
                    && at.origin.x + at.size.width > clip.bounds().size.width + 0.5
                {
                    sideways.add(scope, view, "reaches past the right edge of its page");
                }
            }
            if let Some(scroll) = view.downcast_ref::<NSScrollView>() {
                // A scroller that autohides shows only when the content is wider than the clip,
                // which the check below catches; a scroller that stays shows always.
                if scroll.hasHorizontalScroller() && !scroll.autohidesScrollers() {
                    sideways.add(scope, view, "has a horizontal scroller");
                }
                if let Some(document) = scroll.documentView()
                    && document.frame().size.width > scroll.contentView().bounds().size.width + 0.5
                {
                    sideways.add(
                        scope,
                        &document,
                        "is wider than the clip view that scrolls it",
                    );
                }
            }
            if let Some(text) = view.downcast_ref::<NSTextField>() {
                // A label that is cut on purpose (an ellipsis) says its whole text in its tooltip.
                let said_whole = text_of(text.toolTip()) == text.stringValue().to_string();
                if !text.isEditable()
                    && !text.stringValue().is_empty()
                    && (text_is_cut(text) || clipped_by_ancestors(text))
                    && !said_whole
                {
                    cuts.add(scope, view, "is cut");
                }
            } else if let Some(button) = view.downcast_ref::<NSButton>() {
                // A button that names itself by its title; the disclosure triangle, an icon, has none.
                // As for a label: a title cut on purpose (an ellipsis) says its whole text in its
                // tooltip.
                let said_whole = text_of(button.toolTip()) == button.title().to_string();
                if !button.title().is_empty() && text_is_cut(button) && !said_whole {
                    cuts.add(scope, view, "is cut");
                }
            }
        });
    }

    fn inspect_names(window: &NSWindow, scope: &str) -> Findings {
        let mut unnamed = Findings::default();
        let content = window.contentView().expect("the window has content");
        walk(&content, &mut |view| {
            if view.isHiddenOrHasHiddenAncestor() {
                return;
            }
            let needs_name = view.isAccessibilityElement()
                && (view.downcast_ref::<NSButton>().is_some()
                    || view.downcast_ref::<NSSegmentedControl>().is_some()
                    || view.downcast_ref::<NSSlider>().is_some()
                    || view.downcast_ref::<NSSwitch>().is_some()
                    || view.downcast_ref::<NSTableView>().is_some()
                    || view
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|text| text.isEditable()));
            if needs_name && !is_named(view) {
                unnamed.add(scope, view, "has no name");
            }
        });
        unnamed
    }

    fn inspect_fit(window: &NSWindow, scope: &str) -> Findings {
        let (mut cuts, mut sideways) = (Findings::default(), Findings::default());
        let minimum = window.contentMinSize().width;
        let content = window.contentView().expect("the window has content");
        let width = content.frame().size.width;
        if minimum > 0.0 && (width - minimum).abs() > 0.5 {
            sideways.add(
                scope,
                &content,
                &format!("is {width} pt wide: the pages need more than the {minimum} pt minimum"),
            );
        }
        inspect_geometry(&content, scope, &mut cuts, &mut sideways);
        rows_fit_their_text(&content, scope, &mut cuts);

        cuts.0.extend(sideways.0);
        cuts
    }

    /// Visits each state once and records the findings of the requested inspection.
    fn page_states(
        window: &NSWindow,
        localizer: &Localizer,
        section: SectionId,
        scope: &str,
        inspect: fn(&NSWindow, &str) -> Findings,
    ) -> Vec<Findings> {
        let content = window.contentView().expect("the window has content");
        settle(window);
        let mut seen = vec![inspect(window, &format!("{scope}, {section:?}"))];
        match section {
            SectionId::Rules => {
                let new_rule = localizer.text("ui-rules-new");
                let button = find(&content, &|view| {
                    view.downcast_ref::<NSButton>()
                        .is_some_and(|button| button.title().to_string() == new_rule)
                })
                .unwrap_or_else(|| panic!("{scope}: Rules offers no \"{new_rule}\""));
                click(&button);
                settle(window);
                // The sheet goes on the key window; an inactive application has none, and the
                // editor then shows as a window of its own.
                let app = NSApplication::sharedApplication(
                    MainThreadMarker::new().expect("the test owns the main thread"),
                );
                let editor = app
                    .windows()
                    .into_iter()
                    .find(|other| other.isVisible() && **other != *window)
                    .unwrap_or_else(|| {
                        panic!("{scope}: \"{new_rule}\" opens no rule editor window")
                    });
                editor.setAlphaValue(0.0);
                editor.setIgnoresMouseEvents(true);
                settle(&editor);
                // Says how the editor showed, so a width finding tells a sheet from a window.
                let shown = if editor.sheetParent().is_some() {
                    "sheet"
                } else {
                    "window"
                };
                seen.push(inspect(
                    &editor,
                    &format!("{scope}, the rule editor ({shown})"),
                ));
                editor.orderOut(None);
            }
            SectionId::Shortcuts => {
                // The filter is a segmented control; "All" is the segment that keeps every
                // command.
                let all = localizer.text("ui-shortcuts-filter-all");
                let segment = |control: &NSSegmentedControl| {
                    (0..control.segmentCount()).find(|&at| {
                        control
                            .labelForSegment(at)
                            .is_some_and(|label| label.to_string() == all)
                    })
                };
                let filter = find(&content, &|view| {
                    view.downcast_ref::<NSSegmentedControl>()
                        .is_some_and(|control| segment(control).is_some())
                })
                .and_then(|view| view.downcast::<NSSegmentedControl>().ok())
                .unwrap_or_else(|| panic!("{scope}: Shortcuts offers no \"{all}\" segment"));
                filter.setSelectedSegment(segment(&filter).expect("the filter has All"));
                // SAFETY: the control's own action and target, sent on the main thread, as a click.
                unsafe { filter.sendAction_to(filter.action(), filter.target().as_deref()) };
                settle(window);
                seen.push(inspect(window, &format!("{scope}, Shortcuts under All")));
            }
            SectionId::About => {
                // The disclosure triangles: every folded group of the page.
                let mut folds = Vec::new();
                find_all(
                    &content,
                    &|view| {
                        view.downcast_ref::<NSButton>()
                            .is_some_and(|button| button.title().is_empty() && button.state() == 0)
                            && view.accessibilityLabel().is_some()
                    },
                    &mut folds,
                );
                assert!(!folds.is_empty(), "{scope}: About has folded groups");
                for fold in &folds {
                    click(fold);
                }
                settle(window);
                seen.push(inspect(
                    window,
                    &format!("{scope}, About with its groups open"),
                ));
            }
            _ => {}
        }
        seen
    }

    fn the_new_pages_fit_at_the_minimum_width_in_the_longest_locale(adapter: &Session) {
        let mut problems = Findings::default();
        for locale in LONGEST_LOCALES {
            adapter.switch_to(locale);
            for section in NEW_PAGES {
                let window = present(adapter, section);
                let minimum = window.contentMinSize().width;
                for findings in page_states(
                    &window,
                    &adapter.localizer(),
                    section,
                    &format!("{locale} at {minimum} pt"),
                    inspect_fit,
                ) {
                    problems.0.extend(findings.0);
                }
                window.close();
            }
        }
        assert!(
            problems.0.is_empty(),
            "the new pages do not fit:\n{}",
            problems.0.join("\n")
        );
    }

    fn every_new_control_has_a_name(adapter: &Session) {
        let mut problems = Findings::default();
        for locale in ["en", "pt-BR"] {
            adapter.switch_to(locale);
            for section in NEW_PAGES {
                let window = present(adapter, section);
                for findings in page_states(
                    &window,
                    &adapter.localizer(),
                    section,
                    locale,
                    inspect_names,
                ) {
                    problems.0.extend(findings.0);
                }
                window.close();
            }
        }
        assert!(
            problems.0.is_empty(),
            "controls without a name:\n{}",
            problems.0.join("\n")
        );
    }

    /// The sidebar is sized for its widest group header (`sidebar_width_for`): in the longest
    /// locales every header is one line, shown whole, and no row is cut. A header never wraps
    /// any more, so the width has to cover it; this is what holds the sidebar to that.
    fn sidebar_headers_stay_on_one_line(adapter: &Session) {
        let mut cuts = Findings::default();
        let mut headers = 0;
        for locale in LONGEST_LOCALES {
            adapter.switch_to(locale);
            let window = present(adapter, SectionId::Session);
            settle(&window);
            let title = adapter.localizer().text("ui-preferences-title");
            let content = window.contentView().expect("the window has content");
            let sidebar = find(&content, &|view| {
                view.downcast_ref::<NSTableView>().is_some()
                    && text_of(view.accessibilityLabel()) == title
            })
            .expect("the window has its sidebar");
            let table = sidebar.downcast_ref::<NSTableView>().expect("a table");
            let shown = table.rowsInRect(table.visibleRect());
            for row in shown.location..shown.location + shown.length {
                let Some(label) = table
                    .viewAtColumn_row_makeIfNecessary(0, row.cast_signed(), false)
                    .and_then(|view| view.downcast::<NSTableCellView>().ok())
                    // A group header is the cell without a symbol.
                    // SAFETY: plain getters of the cell, on the main thread.
                    .and_then(|cell| unsafe {
                        cell.imageView().is_none().then(|| cell.textField())
                    })
                    .flatten()
                else {
                    continue;
                };
                let Some(text) = label.cell() else { continue };
                headers += 1;
                let unbounded = NSSize::new(100_000.0, 100_000.0);
                let line = text.cellSizeForBounds(NSRect::new(NSPoint::ZERO, unbounded));
                if label.frame().size.width + 0.5 < line.width {
                    cuts.add(
                        locale,
                        &label,
                        &format!(
                            "is {} pt wide for a title of {} pt",
                            label.frame().size.width,
                            line.width
                        ),
                    );
                }
            }
            rows_fit_their_text(&sidebar, &format!("{locale}, default sidebar"), &mut cuts);
            window.close();
        }
        assert!(headers > 0, "the sidebar shows no group header to measure");
        assert!(
            cuts.0.is_empty(),
            "the sidebar cuts its headers or rows:\n{}",
            cuts.0.join("\n")
        );
    }

    pub fn main() {
        let cases: [Case; 3] = [
            (
                "the_new_pages_fit_at_the_minimum_width_in_the_longest_locale",
                the_new_pages_fit_at_the_minimum_width_in_the_longest_locale,
            ),
            ("every_new_control_has_a_name", every_new_control_has_a_name),
            (
                "sidebar_headers_stay_on_one_line",
                sidebar_headers_stay_on_one_line,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
