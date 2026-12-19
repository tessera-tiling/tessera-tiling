// SPDX-License-Identifier: GPL-3.0-or-later
//! The shell of the Preferences window: the strip of a failed save is part of the page,
//! under its description, and scrolls with it; while no save failed it takes no more room
//! than the page-head gap.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's preferences action, made transparent and
//! click-through before the run loop can draw it, and closed at the end. Needs a macOS session
//! with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_shell_parity_support.rs");
    // The page peer class name is test API; keep this dependency in one predicate.
    fn is_page_view(view: &NSView) -> bool {
        view.class().name().to_str() == Ok("TesseraPrefsPageView")
    }

    /// A save that fails shows its strip on the page: under the description, above the first
    /// group, inside the document that scrolls; before the failure the strip is hidden and the
    /// description is the page-head gap away from the first group.
    fn a_failed_save_strip_is_under_the_description_and_scrolls_with_the_page(
        adapter: &AppKitRuntimeAdapter,
        refuse: &std::cell::Cell<bool>,
    ) {
        refuse.set(false);
        let localizer = Localizer::with_locale("en");
        let window = open(adapter, SectionId::Application);
        let content = window.contentView().expect("the window has content");
        // The core's band has no title: its first line is the session's own message.
        let title = localizer.text("ui-feedback-not-saved-detail-hint");
        let strip_title = || {
            find(&content, &|view| {
                text_of(view).as_deref() == Some(title.as_str())
                    && !view.isHiddenOrHasHiddenAncestor()
            })
        };
        assert!(
            strip_title().is_none(),
            "no strip before a save fails: it takes only the gap"
        );

        let document = find(&content, &|view| {
            is_page_view(view) && !view.isHiddenOrHasHiddenAncestor()
        })
        .expect("the window shows a page");
        // The page head holds the title, then the description line: the description is the view
        // that says the section's description.
        let said = localizer.text(section_header_description_id(SectionId::Application));
        let description = find(&document, &|view| {
            text_of(view).as_deref() == Some(said.as_str())
        })
        .expect("the page says its description");
        // The page whose body holds the description is the nearest page view above it.
        let mut page = description.retain();
        while !is_page_view(&page) {
            // SAFETY: a plain getter of a view of the window, on the main thread.
            page = unsafe { page.superview() }.expect("the description is in a page");
        }
        assert_eq!(
            text_of(&description),
            Some(localizer.text(section_header_description_id(SectionId::Application))),
            "the description is the first line of the page"
        );
        let head = row_of(&page, &description);
        let before = gap(&page, &description, &next_row(&head));
        assert!(
            (before - head_gap()).abs() < 0.5,
            "the description is {before} pt from the first group, the page-head gap is {}",
            head_gap()
        );

        // The switch of the page is not the organization switch of the title bar.
        let switch = find(&content, &|view| view.downcast_ref::<NSSwitch>().is_some())
            .expect("the Application page has a switch");
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        refuse.set(true);
        switch.setState(1 - switch.state());
        let action = switch.action().expect("the switch has an action");
        // SAFETY: the action and target are the ones the page wired to its switch.
        assert!(unsafe { switch.sendAction_to(Some(action), switch.target().as_deref()) });
        settle(&window);

        let strip = strip_title().expect("the failed save shows its strip");
        assert!(
            strip.isDescendantOf(&page),
            "the strip is part of the page that scrolls, not pinned above it"
        );
        assert!(
            strip.isDescendantOf(&head),
            "the strip is the page's own, in the page head under the description"
        );
        // The band is the part of the head that holds the button that tries again.
        let retry = localizer.text("ui-feedback-retry");
        let button = find(&head, &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == retry)
        })
        .expect("the strip has the button that tries again");
        let strip_view = head
            .subviews()
            .iter()
            .find(|part| button.isDescendantOf(part))
            .expect("the strip is a part of the head");
        assert!(
            strip.isDescendantOf(&strip_view),
            "the text of the strip is in the band with its button"
        );
        // The strip is a full-width band with no margin: it stands a page-head gap under the
        // description (`.page-head { margin-bottom: 18px }`) and the first group a banner gap
        // under it (`.banner { margin-bottom: 16px }`).
        let above = head_gap();
        let below = f64::from(AppKitTable.spacing(Spacing::Banner));
        let from_description = gap(&page, &description, &strip_view);
        assert!(
            (from_description - above).abs() < 1.5,
            "the strip is {from_description} pt under the description, the page-head gap is {above}"
        );
        let after = gap(&page, &strip_view, &next_row(&head));
        assert!(
            (after - below).abs() < 1.5,
            "the first group is {after} pt under the strip, the banner gap is {below}"
        );
        window.close();
        spin();
    }

    /// The search box of the sidebar is `SearchHeight` tall and starts below the title bar and
    /// a tight gap (the sidebar's header sits there, the brand may stand above the box).
    fn the_search_box_takes_its_height_from_the_table_and_sits_under_the_title_bar(
        adapter: &AppKitRuntimeAdapter,
    ) {
        let window = open(adapter, SectionId::Application);
        let content = window.contentView().expect("the window has content");
        let surface = sidebar_search(&content);
        let table = AppKitTable;

        assert_eq!(
            surface.frame().size.height,
            f64::from(table.metric(Measure::SearchHeight))
        );
        let rect = content.convertRect_fromView(surface.bounds(), Some(&surface));
        let top = if content.isFlipped() {
            rect.origin.y
        } else {
            content.bounds().size.height - (rect.origin.y + rect.size.height)
        };
        let least = f64::from(table.metric(Measure::TitlebarHeight))
            + f64::from(table.spacing(Spacing::Tight));
        assert!(
            top >= least - 0.5,
            "the search box is {top} pt under the top edge, the title bar and a gap are {least}"
        );
        window.close();
        spin();
    }

    /// The shell of the window stands where the table places it: the search box of the
    /// sidebar takes its height from the table and stands a panel inset under the title bar,
    /// and the page starts the page top under the title bar.
    fn the_shell_stands_where_the_table_places_it(adapter: &AppKitRuntimeAdapter) {
        let window = open(adapter, SectionId::Application);
        let content = window.contentView().expect("the window has content");
        let table = AppKitTable;

        // The search box of the sidebar: its height comes from the table, and it sits under
        // the title bar, a panel inset down.
        let surface = sidebar_search(&content);
        assert_eq!(
            surface.frame().size.height,
            f64::from(table.metric(Measure::SearchHeight))
        );
        let rect = content.convertRect_fromView(surface.bounds(), Some(&surface));
        let top = if content.isFlipped() {
            rect.origin.y
        } else {
            content.bounds().size.height - (rect.origin.y + rect.size.height)
        };
        let wanted = f64::from(table.metric(Measure::TitlebarHeight))
            + f64::from(table.spacing(Spacing::PanelInset));
        assert!(
            (top - wanted).abs() < 0.5,
            "the search box is {top} pt under the top edge, the table places it at {wanted}"
        );

        // The page: its head starts a page padding under the top of the document.
        let document = find(&content, &|view| {
            is_page_view(view) && !view.isHiddenOrHasHiddenAncestor()
        })
        .expect("the window shows a page");
        let page = document
            .subviews()
            .iter()
            .next()
            .expect("the document holds the page")
            .clone();
        let rect = content.convertRect_fromView(page.bounds(), Some(&page));
        let top = if content.isFlipped() {
            rect.origin.y
        } else {
            content.bounds().size.height - (rect.origin.y + rect.size.height)
        };
        let wanted = f64::from(table.metric(Measure::TitlebarHeight)) + AppKitTable.page_top();
        assert!(
            (top - wanted).abs() < 0.5,
            "the page starts {top} pt under the top edge, the table places it at {wanted}"
        );
        window.close();
        spin();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let refuse = Rc::new(std::cell::Cell::new(false));
        let permission = Rc::new(std::cell::Cell::new(false));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new({
                let (refuse, permission) = (Rc::clone(&refuse), Rc::clone(&permission));
                move |_: PreferencesChange| {
                    if !refuse.get() {
                        Ok(())
                    } else if permission.get() {
                        Err(ChangeFailure::NeedsPermission("test".to_owned()))
                    } else {
                        let hint =
                            Localizer::with_locale("en").text("ui-feedback-not-saved-detail-hint");
                        Err(ChangeFailure::NotSaved {
                            message: hint,
                            detail: "test".to_owned(),
                        })
                    }
                }
            }),
        );
        let results = [
            crate::common::run_case(
                mtm,
                "a_failed_save_strip_is_under_the_description_and_scrolls_with_the_page",
                || {
                    objc2::rc::autoreleasepool(|_| {
                        a_failed_save_strip_is_under_the_description_and_scrolls_with_the_page(
                            &adapter, &refuse,
                        );
                    });
                },
            ),
            crate::common::run_case(
                mtm,
                "the_search_box_takes_its_height_from_the_table_and_sits_under_the_title_bar",
                || {
                    objc2::rc::autoreleasepool(|_| {
                        the_search_box_takes_its_height_from_the_table_and_sits_under_the_title_bar(
                            &adapter,
                        );
                    });
                },
            ),
            crate::common::run_case(mtm, "the_shell_stands_where_the_table_places_it", || {
                objc2::rc::autoreleasepool(|_| {
                    the_shell_stands_where_the_table_places_it(&adapter)
                });
            }),
        ];
        crate::common::finish(&results);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
