// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page: the refresh keeps the focus and is announced, the session survives it, and the identity card leaves no empty line under it.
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

    use crate::common::settle;

    use crate::new_pages::*;
    use objc2::rc::Retained;

    use objc2_app_kit::{NSButton, NSTextField, NSTextView, NSView, NSWindow};
    use std::rc::Rc;

    use tessera_ui::AppLifecycle;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{DiagnosticsState, PreferencesChange};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui_tables::macos::AppKitTable;

    /// Refresh on the About page draws the page again;
    /// its outcome is announced and the focus stays on the new Refresh button.
    fn the_about_refresh_keeps_the_focus_and_is_announced(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::About);
        settle(&window);
        let localizer = adapter.localizer();
        let title = localizer.text("ui-debug-refresh");
        let refresh = || {
            find(
                &window.contentView().expect("the window has content"),
                &|view: &NSView| {
                    view.downcast_ref::<NSButton>()
                        .is_some_and(|button| button.title().to_string() == title)
                },
            )
            .unwrap_or_else(|| panic!("the About page has no \"{title}\" button"))
        };
        let button = refresh();
        assert!(
            window.makeFirstResponder(Some(&button)),
            "\"{title}\" takes the focus"
        );
        crate::common::take_posted();
        click(&button);
        settle(&window);
        let outcomes = [
            localizer.text("ui-debug-refreshed"),
            localizer.text("ui-debug-snapshot-missing"),
        ];
        let posted = crate::common::take_posted();
        assert_eq!(
            posted.iter().filter(|text| outcomes.contains(text)).count(),
            1,
            "the refresh outcome is announced once: {posted:?}"
        );
        let again = refresh();
        assert!(
            std::ptr::eq(&*again, &*button),
            "the realizer keeps the button of a node that did not change"
        );
        let focus = window.firstResponder();
        assert!(
            focus.as_deref().is_some_and(|focus| std::ptr::eq(
                Retained::as_ptr(&again).cast::<()>(),
                (focus as *const objc2_app_kit::NSResponder).cast::<()>()
            )),
            "the focus stays on the \"{title}\" button"
        );
        window.close();
    }

    /// About keeps the "Session"
    /// group, says nothing of the language precedence, and the license is the summary with a
    /// button for the full text (which is not in the app).
    fn the_about_page_keeps_the_session_and_opens_the_license_on_the_site(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::About);
        settle(&window);
        crate::common::unfold(&window);
        let content = window.contentView().expect("the window has content");
        let localizer = adapter.localizer();
        let named = |text: String| {
            move |view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == text)
            }
        };
        assert!(
            crate::common::find_view(&content, &named(localizer.text("ui-section-debug-summary")))
                .is_some(),
            "the Session group is on the page"
        );
        assert!(
            crate::common::find_view(
                &content,
                &named(localizer.text("ui-debug-language-precedence"))
            )
            .is_none(),
            "the language note is gone"
        );
        let summary = localizer.text("ui-about-license-summary");
        assert!(
            crate::common::find_view(&content, &named(summary)).is_some(),
            "the license summary is in its fold"
        );
        let view_license = localizer.text("ui-button-about-view-license");
        assert!(
            crate::common::find_view(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == view_license)
            })
            .is_some(),
            "the license fold has the \"{view_license}\" button"
        );
        window.close();
    }

    fn the_report_is_a_selectable_read_only_text_view(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::About);
        settle(&window);
        crate::common::unfold(&window);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let report = crate::common::find_view(&content, &|view| {
            view.downcast_ref::<NSTextView>().is_some()
        })
        .expect("the report has a text view");
        let report = report.downcast_ref::<NSTextView>().expect("a text view");
        assert!(!report.isEditable());
        assert!(report.isSelectable());
        assert!(report.drawsBackground());
        assert!(!report.string().is_empty());
        for width in [430.0, 1000.0] {
            window.setContentSize(objc2_foundation::NSSize::new(width, 700.0));
            settle(&window);
            // SAFETY: these layout objects belong to the live report view.
            let (manager, container) = unsafe {
                (
                    report.layoutManager().expect("layout manager"),
                    report.textContainer().expect("text container"),
                )
            };
            manager.ensureLayoutForTextContainer(&container);
            let used = manager.usedRectForTextContainer(&container).size.height;
            assert!(used > 0.0, "report text has no height at {width}");
            assert!(
                report.frame().size.height + 1.0 >= used + 2.0 * report.textContainerInset().height,
                "report clips its text at {width}: frame {:?}, used {used}",
                report.frame()
            );
        }
        window.close();
    }

    /// The identity card is flush, so the next group starts at banner gap.
    fn the_about_identity_card_has_no_empty_line_under_it(adapter: &Session) {
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        let window = present(adapter, SectionId::About);
        settle(&window);
        crate::common::unfold(&window);
        let content = window.contentView().expect("the window has content");
        let title = localizer.text("ui-button-about-copy");
        let copy = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .unwrap_or_else(|| panic!("the About page has no \"{title}\" button"));
        let card = card_of(&copy).expect("the Copy button is in the identity card");
        let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        let bottom = in_window(&card).origin.y;
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let page = unsafe { card.superview() }.expect("the card is in the page");
        // The nearest visible view with a height under the card: the next group.
        let gap = page
            .subviews()
            .iter()
            .filter(|view| !view.isHidden() && view.frame().size.height > 0.0)
            .map(|view| {
                let rect = in_window(&view);
                bottom - (rect.origin.y + rect.size.height)
            })
            .filter(|gap| *gap >= -0.5)
            .fold(f64::MAX, f64::min);
        let expected = f64::from(AppKitTable.spacing(Spacing::Banner));
        assert!(
            (gap - expected).abs() <= 0.5,
            "the strip stands {gap} pt under the identity card, not {expected}"
        );
        window.close();
    }

    /// The body of the Diagnostics state: the report the state words, in full.
    fn the_diagnostics_body_is_the_report_of_the_state(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::About);
        settle(&window);
        crate::common::unfold(&window);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let body = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextView>().is_some()
        })
        .expect("the report has a text view");
        let body = body.downcast_ref::<NSTextView>().expect("a text view");
        let expected =
            DiagnosticsState::new(model(&adapter.state), Rc::new(adapter.localizer())).report();
        assert_eq!(
            body.string().to_string(),
            expected,
            "the Diagnostics body is the report of the state"
        );
        window.close();
    }

    /// "Restore layouts…" asks first: the cancel answers nothing, the confirm is the one change
    /// the session gets and the page says it is done.
    fn the_restore_layouts_button_asks_before_it_restores(adapter: &Session) {
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        let window = present(adapter, SectionId::About);
        settle(&window);
        crate::common::unfold(&window);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let title = localizer.text("ui-button-reset-layouts");
        let restore = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .unwrap_or_else(|| panic!("the About page has no \"{title}\" button"));

        let ask = || {
            click(&restore);
            settle(&window);
            crate::common::spin_for(1.0);
            let sheet = window
                .attachedSheet()
                .expect("the question is a sheet of the window");
            crate::common::make_invisible(&sheet);
            sheet
        };
        let answer = |sheet: &objc2::rc::Retained<NSWindow>, label: &str| {
            let content = sheet.contentView().expect("the question has content");
            let button = crate::common::titled(&content, label)
                .unwrap_or_else(|| panic!("the question has no \"{label}\" button"));
            click(&button);
            settle(&window);
            crate::common::spin_for(1.0);
        };

        let sheet = ask();
        answer(&sheet, &localizer.text("ui-reset-layouts-cancel"));
        assert!(
            window.attachedSheet().is_none(),
            "the cancel answers the question"
        );
        assert_eq!(
            adapter.state.changes.get(),
            0,
            "the cancel restores nothing"
        );

        let sheet = ask();
        answer(&sheet, &localizer.text("ui-reset-layouts-confirm"));
        assert!(
            window.attachedSheet().is_none(),
            "the confirm answers the question"
        );
        assert_eq!(
            adapter.state.reported.borrow().as_slice(),
            [PreferencesChange::ResetLayouts],
            "the confirm is the one change the session gets"
        );
        let done = localizer.text("ui-reset-layouts-done");
        let posted = crate::common::take_posted();
        assert_eq!(
            posted.iter().filter(|text| **text == done).count(),
            1,
            "the restore is said once: {posted:?}"
        );
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the restore failed: {failures:?}");
        window.close();
    }

    pub fn main() {
        let cases: [Case; 6] = [
            (
                "the_report_is_a_selectable_read_only_text_view",
                the_report_is_a_selectable_read_only_text_view,
            ),
            (
                "the_about_refresh_keeps_the_focus_and_is_announced",
                the_about_refresh_keeps_the_focus_and_is_announced,
            ),
            (
                "the_about_page_keeps_the_session_and_opens_the_license_on_the_site",
                the_about_page_keeps_the_session_and_opens_the_license_on_the_site,
            ),
            (
                "the_about_identity_card_has_no_empty_line_under_it",
                the_about_identity_card_has_no_empty_line_under_it,
            ),
            (
                "the_diagnostics_body_is_the_report_of_the_state",
                the_diagnostics_body_is_the_report_of_the_state,
            ),
            (
                "the_restore_layouts_button_asks_before_it_restores",
                the_restore_layouts_button_asks_before_it_restores,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
