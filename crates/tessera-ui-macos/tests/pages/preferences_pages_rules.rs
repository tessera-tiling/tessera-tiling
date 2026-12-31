// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page: a long app id stays inside its card, each rule row is at least a row tall
//! and shows its app name whole, and the new-rule button stands at the end of the description
//! line.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end. Needs a macOS session with
//! a window server. Each case builds its own session; a name on the command line runs only the
//! cases it matches.
//! `TesseraPrefsPageView` is part of the page-test surface for locating the page document.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::common::cut_text::text_is_cut;
    use crate::common::{find_view as find, settle};

    use crate::new_pages::*;

    use objc2_app_kit::{NSAccessibility, NSButton, NSTextField, NSView};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};

    use tessera_ui::ActionBus;
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;

    /// The rule of [`long_app`] on the Rules page at the fixed
    /// window width. The rule sentence of its row stays inside the page without widening the window; a
    /// cut sentence would have to be whole in the tooltip or the accessibility help.
    fn a_long_app_id_stays_inside_its_page_at_the_minimum_width(adapter: &Session) {
        let app = long_app();
        assert_eq!(app.chars().count(), 104, "the app id has 104 characters");
        // The window opens at its declared width whatever the main screen of the host is: a
        // narrower screen (a portrait monitor) would cap it.
        adapter.set_work_area_width_for_test(Some(
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
        ));
        let mut problems = Vec::new();
        for locale in ["en", "de"] {
            adapter.switch_to(locale);
            let window = present(adapter, SectionId::Rules);
            settle(&window);
            let minimum = window.contentMinSize().width;
            let content = window.contentView().expect("the window has content");
            let width = content.frame().size.width;
            let text = find(&content, &|view| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|text| text.stringValue().to_string().contains(&app))
            })
            .unwrap_or_else(|| panic!("{locale}: no rule row names {app}"));
            let field = text.downcast_ref::<NSTextField>().expect("a text field");
            // SAFETY: plain getters of views of the window, on the main thread.
            let parent = |view: &NSView| unsafe { view.superview() };
            let mut card = parent(&text);
            while let Some(up) = card.as_deref()
                && up.class().name().to_str() != Ok("TesseraPrefsPageView")
            {
                card = parent(up);
            }
            let card = card.unwrap_or_else(|| panic!("{locale}: the rule text is in no page"));
            let at = text.convertRect_toView(text.bounds(), Some(&card));
            let inside = card.bounds().size.width;
            println!(
                "measured {locale}: window content {width} pt (minimum {minimum} pt), page \
                 {inside} pt, rule text {} x {} pt from x {} in the page",
                at.size.width, at.size.height, at.origin.x
            );
            let fixed = f64::from(tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width());
            if (minimum - fixed).abs() > 0.5 || (width - minimum).abs() > 0.5 {
                problems.push(format!(
                    "{locale}: the window is {width} pt (minimum {minimum} pt), not {fixed} pt"
                ));
            }
            if at.origin.x < -0.5 || at.origin.x + at.size.width > inside + 0.5 {
                problems.push(format!("{locale}: the rule text reaches outside its page"));
            }
            if text_is_cut(field) || clipped_by_ancestors(field) {
                let whole = field.stringValue().to_string();
                if text_of(field.toolTip()) != whole && text_of(field.accessibilityHelp()) != whole
                {
                    problems.push(format!(
                        "{locale}: the rule text is cut and its whole text is in no tooltip"
                    ));
                }
            }
            window.close();
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// The rows of the Rules page (the exceptions and the area rules of [`model`]) are each at
    /// least as tall as a `.rule-row` (`min-height`), and a row whose text takes one line is
    /// exactly that tall: nothing in it adds space around its controls. Each row shows its app
    /// name whole: a short name on one line, the name of [`long_app`] on as many lines as it
    /// takes inside its row, as `.when strong` has no ellipsis. The row is the
    /// list row the name stands in, the first view above it that carries the name of the rule.
    fn the_rule_rows_are_tall_enough_and_show_their_app_name_whole(adapter: &Session) {
        let long = long_app();
        let least = f64::from(DrawnValues::for_design(Design::MacOs).rules.row_min_height);
        let mut problems = Vec::new();
        for locale in ["en", "de"] {
            adapter.switch_to(locale);
            let window = present(adapter, SectionId::Rules);
            settle(&window);
            let content = window.contentView().expect("the window has content");
            let mut apps = Vec::new();
            find_all(
                &content,
                &|view| {
                    view.downcast_ref::<NSTextField>().is_some_and(|text| {
                        let name = text.stringValue().to_string().to_lowercase();
                        !text.isEditable()
                            && (name == long
                                || ["firefox", "slack", "mail", "editor"].contains(&name.as_str()))
                    })
                },
                &mut apps,
            );
            if apps.len() != 5 {
                problems.push(format!(
                    "{locale}: {} rule rows name their app, 5 expected",
                    apps.len()
                ));
            }
            for app in &apps {
                let field = app.downcast_ref::<NSTextField>().expect("a text field");
                let whole = field.stringValue().to_string();
                let frame = field.frame();
                let lowered = whole.to_lowercase();
                // SAFETY: plain getters of views of the window, on the main thread.
                let parent = |view: &NSView| unsafe { view.superview() };
                let mut row = parent(app);
                while let Some(up) = row.as_deref()
                    && !text_of(up.accessibilityLabel())
                        .to_lowercase()
                        .contains(&lowered)
                {
                    row = parent(up);
                }
                let Some(row) = row else {
                    problems.push(format!("{locale}: \"{whole}\" stands in no rule row"));
                    continue;
                };
                let at = app.convertRect_toView(app.bounds(), Some(&row));
                let (height, width) = (row.frame().size.height, row.bounds().size.width);
                let cell = field.cell().expect("a text field has a cell");
                let line = cell.cellSizeForBounds(NSRect::new(
                    NSPoint::ZERO,
                    NSSize::new(100_000.0, 100_000.0),
                ));
                let wrapped = cell.cellSizeForBounds(NSRect::new(
                    NSPoint::ZERO,
                    NSSize::new(frame.size.width, 100_000.0),
                ));
                println!(
                    "measured {locale}: app \"{whole}\" {} x {} pt (line {} x {}), row {width} x \
                     {height} pt",
                    frame.size.width, frame.size.height, line.width, line.height
                );
                if height + 0.5 < least {
                    problems.push(format!(
                        "{locale}: the row of \"{whole}\" is {height} pt tall, under {least} pt"
                    ));
                }
                if at.origin.x < -0.5 || at.origin.x + at.size.width > width + 0.5 {
                    problems.push(format!("{locale}: \"{whole}\" reaches outside its row"));
                }
                if lowered == long {
                    if frame.size.width < 60.0 {
                        problems.push(format!(
                            "{locale}: the long app name is squeezed to {} pt",
                            frame.size.width
                        ));
                    }
                    if wrapped.height > frame.size.height + 0.5 {
                        problems.push(format!("{locale}: the long app name is cut"));
                    }
                } else {
                    if frame.size.height > line.height + 0.5 {
                        problems.push(format!("{locale}: \"{whole}\" is on more than one line"));
                    }
                    if frame.size.width + 0.5 < line.width {
                        problems.push(format!("{locale}: \"{whole}\" is cut"));
                    }
                    if height > least + 0.5 {
                        problems.push(format!(
                            "{locale}: the one-line row of \"{whole}\" is {height} pt tall, not \
                             {least} pt"
                        ));
                    }
                }
            }
            window.close();
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// In the wide form "New rule" stands at the trailing end of the page head, on the line of
    /// the page description (`.page-head`: `justify-content: space-between`), in the document of
    /// the page, and only with the Rules page.
    fn the_new_rule_button_stands_at_the_end_of_the_description_line(adapter: &Session) {
        new_rule_button_at_the_end_of_the_description_line(adapter, None);
    }

    /// The same at an 883 pt page, whatever page width an earlier case left: the column of the
    /// page is narrower than the room by an odd number of points there.
    fn the_new_rule_button_ends_on_the_page_margin_at_an_883_pt_page(adapter: &Session) {
        new_rule_button_at_the_end_of_the_description_line(adapter, Some(883.0));
    }

    /// The case at the page width the window opens with, or at `page` points.
    fn new_rule_button_at_the_end_of_the_description_line(adapter: &Session, page: Option<f64>) {
        adapter.switch_to("en");
        let new_rule = adapter.localizer().text("ui-rules-new");
        let is_new = |view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == new_rule)
        };
        // The document of the page that holds the button.
        let document_of = |button: &NSView| {
            // SAFETY: plain getters of views of the window, on the main thread.
            let mut up = unsafe { button.superview() };
            while let Some(view) = up.as_deref()
                && view.class().name().to_str() != Ok("TesseraPrefsPageView")
            {
                // SAFETY: as above.
                up = unsafe { view.superview() };
            }
            up.expect("the button is in the document of the page")
        };
        let mut window = present(adapter, SectionId::Rules);
        settle(&window);
        let mut capped = None;
        if let Some(page) = page {
            // The window keeps the width it opens at: it opens again in a work area wider by
            // what the page lacks.
            let content = window.contentView().expect("the window has content");
            let button = find(&content, &is_new).expect("the Rules page offers a New rule button");
            let width =
                content.frame().size.width + page - document_of(&button).bounds().size.width;
            window.close();
            adapter.set_work_area_width_for_test(Some(width as u32));
            window = present(adapter, SectionId::Rules);
            settle(&window);
            let room = window
                .contentView()
                .expect("the window has content")
                .frame()
                .size
                .width;
            let maximum = window.contentMaxSize().width;
            if width > maximum && room == maximum {
                capped = Some(maximum);
            }
        }
        let content = window.contentView().expect("the window has content");
        let button = find(&content, &is_new).expect("the Rules page offers a New rule button");
        let document = document_of(&button);
        let actual = document.bounds().size.width;
        if let Some(page) = page.filter(|_| capped.is_none()) {
            assert!(
                (document.bounds().size.width - page).abs() < 0.5,
                "the page is {} pt, not {page} pt",
                document.bounds().size.width
            );
        }
        let at = |view: &NSView| document.convertRect_fromView(view.bounds(), Some(view));
        let wording = adapter.localizer().text(
            tessera_ui::preferences::sections::section_header_description_id(SectionId::Rules),
        );
        let description = find(&document, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|text| text.stringValue().to_string() == wording)
        })
        .expect("the page has a description");
        let (button_rect, text_rect) = (at(&button), at(&description));
        println!(
            "measured: button x {} y {} w {} h {}, description x {} y {} w {} h {}, page {} pt",
            button_rect.origin.x,
            button_rect.origin.y,
            button_rect.size.width,
            button_rect.size.height,
            text_rect.origin.x,
            text_rect.origin.y,
            text_rect.size.width,
            text_rect.size.height,
            document.bounds().size.width
        );
        let overlap = button_rect.origin.y < text_rect.origin.y + text_rect.size.height - 0.5
            && text_rect.origin.y < button_rect.origin.y + button_rect.size.height - 0.5;
        assert!(overlap, "the button is not on the line of the description");
        assert!(
            button_rect.origin.x + 0.5 >= text_rect.origin.x + text_rect.size.width,
            "the button is not after the description"
        );
        // The page keeps the same margin at both ends: the button ends where the margin starts.
        // The margin is the start of the line of the head; a label's frame stands out of its
        // line by the inset of its text.
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let line = unsafe { description.superview() }.expect("the description is in its line");
        let margin = at(&line).origin.x;
        let trailing =
            document.bounds().size.width - (button_rect.origin.x + button_rect.size.width);
        assert!(
            (trailing - margin).abs() <= 0.5,
            "the button is not at the trailing end: {trailing} pt from the end, the page \
             margin is {margin} pt"
        );
        // Another page has no such button.
        adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        settle(&window);
        assert!(
            find(&content, &is_new).is_none(),
            "the New rule button shows on the Layouts page"
        );
        window.close();
        adapter.set_work_area_width_for_test(None);
        if let (Some(page), Some(maximum)) = (page, capped)
            && (actual - page).abs() >= 0.5
        {
            tessera_backend_test_support::live_session::unrun(
                "preferences_pages_rules",
                "the requested page width",
                &format!("need {page} pt, have {actual} pt at the {maximum} pt window cap"),
            );
        }
    }

    pub fn main() {
        let cases: [Case; 4] = [
            (
                "a_long_app_id_stays_inside_its_page_at_the_minimum_width",
                a_long_app_id_stays_inside_its_page_at_the_minimum_width,
            ),
            (
                "the_rule_rows_are_tall_enough_and_show_their_app_name_whole",
                the_rule_rows_are_tall_enough_and_show_their_app_name_whole,
            ),
            (
                "the_new_rule_button_stands_at_the_end_of_the_description_line",
                the_new_rule_button_stands_at_the_end_of_the_description_line,
            ),
            (
                "the_new_rule_button_ends_on_the_page_margin_at_an_883_pt_page",
                the_new_rule_button_ends_on_the_page_margin_at_an_883_pt_page,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
