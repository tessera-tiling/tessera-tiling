// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window over a large, realistic session (twelve open
//! windows with long titles and long application names on three monitors, fourteen rules with
//! long identifiers) in every shipped locale. The window is 1120 pt wide and the user cannot
//! change that (its minimum and maximum widths are equal); its height opens at 780 pt and
//! shrinks to 560 pt. No page and no locale widens it, choosing a page (after more windows
//! opened) leaves the frame as it was, and a language change keeps the width and the height
//! the user chose: the content wraps, truncates or scrolls inside the page.
//!
//! On a failure the message names the views whose width the window cannot go under (their
//! intrinsic width, horizontal compression resistance and ancestors) and the horizontal
//! constraints above `NSLayoutPriorityWindowSizeStayPut` that hold the content view.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's preferences action, made transparent and
//! click-through before the run loop can draw it, and closed at the end. Needs a macOS session
//! with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_window_frame_support_1.rs");
    include!("preferences_window_frame_support_2.rs");

    /// In every locale the window declares a fixed width and a free height (minimum 560 pt),
    /// opens at 1120 x 780 pt with the sidebar beside the page, and no page widens it, also
    /// at the smallest height. Returns what broke the contract.
    fn every_page_keeps_the_fixed_width(session: &Session, app: &NSApplication) -> Vec<String> {
        let width = fixed_width();
        let spec = WindowSpec::PREFERENCES;
        let (height, min_height) = (f64::from(spec.height()), f64::from(spec.min_height()));
        let screen = crate::common::visible_screen_height(
            MainThreadMarker::new().expect("runner must own the main thread"),
        );
        let available = screen.map_or(height, |screen| height.min(screen));
        let min_height = min_height.min(available);
        let mut wide = Vec::new();
        for locale in tessera_i18n::shipped_locales() {
            pooled(|| {
                session.switch_to(locale);
                show(session, SectionId::Session);
                let window = visible_window(app);
                let (min, max) = (window.contentMinSize(), window.contentMaxSize());
                if min != NSSize::new(width, min_height) || max.width != width || max.height < 1e6 {
                    wide.push(format!(
                        "{locale}: declared minimum {min:?}, maximum {max:?}"
                    ));
                }
                let opened = content_size(&window);
                if opened != NSSize::new(width, available) {
                    wide.push(format!(
                        "{locale}: opened at {opened:?}, expected {width} x {available} on this screen"
                    ));
                }
                if width >= f64::from(spec.width()) && sidebar_collapsed(&window) {
                    wide.push(format!("{locale}: the sidebar is collapsed at {width} pt"));
                }
                for section in SectionId::all().iter().copied() {
                    pooled(|| show(session, section));
                    for asked in [available, min_height] {
                        pooled(|| {
                            window.setContentSize(NSSize::new(width, asked));
                            settle(&window);
                            let now = content_size(&window);
                            if now != NSSize::new(width, asked) {
                                wide.push(format!(
                                    "{locale} {section:?}: content {now:?}, asked {width} x {asked}"
                                ));
                                if now.width != width {
                                    wide.push(why_wide(&window));
                                }
                            }
                            if section == SectionId::Layouts
                                && width > f64::from(spec.compact_width())
                                && let Err(why) = layouts_side_by_side(session, &window)
                            {
                                wide.push(format!(
                                    "{locale}: the Layouts cards are not side by side inside the window at {width} pt: {why}"
                                ));
                            }
                        });
                    }
                }
                window.close();
                spin();
            });
        }
        wide
    }

    /// A language change rebuilds the open window at the same width with the height the
    /// user chose. Returns what it changed.
    fn a_language_change_carries_only_the_height(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        let chosen = NSSize::new(fixed_width(), 640.0);
        session.switch_to("pt-BR");
        show(session, SectionId::Session);
        let window = visible_window(app);
        window.setContentSize(chosen);
        settle(&window);
        session.switch_to("de");
        let rebuilt = visible_window(app);
        settle(&rebuilt);
        let now = content_size(&rebuilt);
        rebuilt.close();
        spin();
        if now == chosen {
            Vec::new()
        } else {
            vec![format!("rebuilt at {now:?}, was {chosen:?}")]
        }
    }

    /// Choosing a page never moves or resizes the window, also after more windows with long
    /// titles opened in the session while it was up. Returns the choices that moved it.
    fn choosing_a_page_keeps_the_frame(session: &Session, app: &NSApplication) -> Vec<String> {
        let mut moved = Vec::new();
        for locale in ["pt-BR", "de"] {
            pooled(|| {
                session.switch_to(locale);
                session.more_windows.set(false);
                show(session, SectionId::Session);
                let window = visible_window(app);
                window.setContentSize(NSSize::new(fixed_width(), 600.0));
                settle(&window);
                let first: NSRect = window.frame();
                session.more_windows.set(true);
                for section in SectionId::all().iter().chain(SectionId::all()).copied() {
                    pooled(|| {
                        show(session, section);
                        settle(&window);
                        let now = window.frame();
                        if now != first {
                            moved.push(format!(
                                "{locale} {section:?}: frame {now:?}, was {first:?}:\n    {}",
                                why_wide(&window)
                            ));
                        }
                    });
                }
                window.close();
                spin();
            });
        }
        moved
    }

    /// A click on a sidebar row (the table's selection, as the preview and the user make it)
    /// leaves the window frame as the user had it and the sidebar beside the page.
    fn clicking_a_sidebar_row_keeps_the_frame(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        session.switch_to("en");
        show(session, SectionId::Session);
        let window = visible_window(app);
        settle(&window);
        let first: NSRect = window.frame();
        let table = find_class(&window.contentView().expect("content"), "NSTableView")
            .expect("the sidebar has a list")
            .downcast::<objc2_app_kit::NSTableView>()
            .expect("a table view");
        let mut moved = Vec::new();
        for row in 0..table.numberOfRows() {
            pooled(|| {
                table.selectRowIndexes_byExtendingSelection(
                    &objc2_foundation::NSIndexSet::indexSetWithIndex(
                        usize::try_from(row).expect("row"),
                    ),
                    false,
                );
                settle(&window);
                let now = window.frame();
                if now != first || sidebar_collapsed(&window) {
                    moved.push(format!(
                        "row {row}: frame {now:?}, was {first:?}, collapsed {}:\n    {}",
                        sidebar_collapsed(&window),
                        why_wide(&window)
                    ));
                }
            });
        }
        window.close();
        spin();
        moved
    }

    /// A window opened at its default size keeps that frame (height and top) through layout
    /// passes and displays on every page, the tallest content included, in every locale.
    fn a_layout_pass_keeps_the_opened_frame(session: &Session, app: &NSApplication) -> Vec<String> {
        let mut grown = Vec::new();
        for locale in ["en", "de"] {
            pooled(|| {
                session.switch_to(locale);
                session.more_windows.set(true);
                show(session, SectionId::Session);
                let window = visible_window(app);
                let opened: NSRect = window.frame();
                for section in SectionId::all().iter().copied() {
                    pooled(|| {
                        show(session, section);
                        draw(&window);
                        let now = window.frame();
                        if now != opened {
                            grown.push(format!(
                                "{locale} {section:?}: frame {now:?}, opened at {opened:?}"
                            ));
                        }
                    });
                }
                window.close();
                spin();
            });
        }
        grown
    }

    /// The title bar names the page alone. Returns what broke it.
    fn the_title_bar_names_the_page_alone(session: &Session, app: &NSApplication) -> Vec<String> {
        let window = open_shell(session, app);
        let subtitle = window.subtitle().to_string();
        close(&window);
        if subtitle.is_empty() {
            Vec::new()
        } else {
            vec![format!("the window has the subtitle {subtitle:?}")]
        }
    }

    /// The search is in the sidebar, above the list of pages, with the key inside it. Returns
    /// what broke it.
    fn the_search_is_in_the_sidebar_with_its_key(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        let window = open_shell(session, app);
        let mut broken = Vec::new();
        let content = window.contentView().expect("the window has content");
        let placeholder = session.localizer().text("ui-nav-search-placeholder");
        let Some(field) = field_with_placeholder(&content, &placeholder) else {
            close(&window);
            return vec![format!("the window has no search reading {placeholder:?}")];
        };
        let mut tables = Vec::new();
        all_of_class(&content, "NSTableView", &mut tables);
        let table = tables.first().expect("the sidebar has a list");
        let sidebar = content
            .subviews()
            .iter()
            .find(|view| table.isDescendantOf(view))
            .expect("the sidebar holds the list");
        if !field.isDescendantOf(&sidebar) {
            broken.push("the search is not in the sidebar".to_owned());
        }
        let Some(box_) = superview(&field) else {
            close(&window);
            broken.push("the search has no box".to_owned());
            return broken;
        };
        // The bordered keycap can contain the label through an AppKit content view.
        let mut labels = Vec::new();
        all_of_class(&box_, "NSTextField", &mut labels);
        let key = labels.iter().any(|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|text| text.stringValue().to_string() == "\u{2318}K")
        });
        if !key {
            broken.push("the search has no \u{2318}K key".to_owned());
        }
        close(&window);
        broken
    }

    /// The footer is gone: the content reaches the bottom of the window. Returns what broke it.
    fn the_content_reaches_the_bottom_of_the_window(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        let window = open_shell(session, app);
        let content = window.contentView().expect("the window has content");
        let page = find_class(&content, "TesseraPrefsPageView").expect("the window has a page");
        // The detail pane holds the page and, over it, the floating notice.
        let root = window
            .contentViewController()
            .expect("the window has a controller")
            .downcast::<NSSplitViewController>()
            .expect("the window is a split view")
            .splitViewItems()
            .objectAtIndex(1)
            .viewController(MainThreadMarker::new().expect("main thread"))
            .view();
        let held = root
            .subviews()
            .iter()
            .find(|child| page.isDescendantOf(child))
            .expect("the root holds the content");
        let frame = held.frame();
        let short = if root.isFlipped() {
            root.bounds().size.height - (frame.origin.y + frame.size.height)
        } else {
            frame.origin.y
        };
        close(&window);
        if short.abs() > 0.5 {
            vec![format!(
                "the content stops {short} pt short of the bottom of the window"
            )]
        } else {
            Vec::new()
        }
    }

    /// The organization switch is small. Returns what broke it.
    fn the_organization_switch_is_small(session: &Session, app: &NSApplication) -> Vec<String> {
        let window = open_shell(session, app);
        let content = window.contentView().expect("the window has content");
        let mut switches = Vec::new();
        for controller in window.titlebarAccessoryViewControllers().iter() {
            all_switches(&controller.view(), &mut switches);
        }
        if switches.is_empty() {
            // The switch is in the title bar, beside the content.
            let frame = superview(&content).unwrap_or_else(|| content.clone());
            all_switches(&frame, &mut switches);
            switches.retain(|switch| !switch.isDescendantOf(&content));
        }
        let broken = match switches.first() {
            None => vec!["the title bar has no switch".to_owned()],
            Some(switch) => {
                let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
                if switch.controlSize() == NSControlSize::Small {
                    Vec::new()
                } else {
                    vec![format!(
                        "the organization switch is {:?}",
                        switch.controlSize()
                    )]
                }
            }
        };
        close(&window);
        broken
    }

    /// The window cannot zoom or enter native full screen: the green button is off, the
    /// collection behavior forbids full screen, and AppKit's three actions do nothing. Returns
    /// what broke it.
    fn the_window_neither_zooms_nor_enters_full_screen(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        use objc2_app_kit::{NSWindowButton, NSWindowCollectionBehavior, NSWindowStyleMask};
        session.switch_to("en");
        show(session, SectionId::Session);
        let window = visible_window(app);
        settle(&window);
        let mut broken = Vec::new();
        let behavior = window.collectionBehavior();
        if !behavior.contains(NSWindowCollectionBehavior::FullScreenNone) {
            broken.push(format!(
                "collection behavior {behavior:?} allows full screen"
            ));
        }
        match window.standardWindowButton(NSWindowButton::ZoomButton) {
            Some(zoom) if zoom.isEnabled() => broken.push("the zoom button is enabled".to_owned()),
            None => broken.push("the window has no zoom button".to_owned()),
            Some(_) => {}
        }
        let width = content_size(&window).width;
        let before = window.frame();
        window.toggleFullScreen(None);
        window.zoom(None);
        window.performZoom(None);
        settle(&window);
        let after = window.frame();
        if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            broken.push("toggleFullScreen: entered full screen".to_owned());
        }
        let now = content_size(&window).width;
        if (now - width).abs() > 0.5 {
            broken.push(format!("a zoom changed the width to {now}"));
        }
        if after != before {
            broken.push(format!(
                "a zoom/full-screen action moved the frame to {after:?}, was {before:?}"
            ));
        }
        close(&window);
        broken
    }

    /// On a visible area narrower than the spec width the window opens at the width the core's
    /// `WindowSpec::fit` gives it there.
    fn a_narrower_area_opens_the_fitted_width(
        session: &Session,
        app: &NSApplication,
    ) -> Vec<String> {
        let area = WindowSpec::PREFERENCES.width() - 200;
        session.set_work_area_width_for_test(Some(area));
        show(session, SectionId::Session);
        let window = visible_window(app);
        settle(&window);
        let fitted = WindowSpec::PREFERENCES
            .fit(Size {
                width: area,
                height: u32::MAX,
            })
            .width;
        let now = content_size(&window).width;
        close(&window);
        if (now - f64::from(fitted)).abs() < 0.5 {
            Vec::new()
        } else {
            vec![format!("opened {now} wide, fit gives {fitted}")]
        }
    }

    /// The window the user asked for comes to the front: the app is a regular one before the
    /// window is ordered front (the order AppKit needs for the activation to count), the
    /// window is on screen before the app asks to be activated (the window server refuses a
    /// regular app that shows no window) and the window is on screen.
    ///
    /// macOS 14+ may deny a test process's foreground request even in a logged-in GUI session.
    fn the_window_comes_to_the_front(session: &Session, app: &NSApplication) -> Vec<String> {
        crate::common::record_front();
        show(session, SectionId::Session);
        let window = visible_window(app);
        spin();
        let mut broken = Vec::new();
        match policy_when_ordered_front() {
            Some(NSApplicationActivationPolicy::Regular) => {}
            Some(other) => broken.push(format!(
                "the app was {other:?} when the window was ordered front"
            )),
            None => broken.push("the window was never ordered front".to_owned()),
        }
        match on_screen_when_activated() {
            Some(true) => {}
            Some(false) => {
                broken.push(
                    "the app asked to be activated before the window was on screen".to_owned(),
                );
            }
            None => broken.push("the app never asked to be activated".to_owned()),
        }
        if !window.isVisible() {
            broken.push("the window is not on screen".to_owned());
        }
        // The production activation above is asynchronous: wait for it to land.
        for _ in 0..40 {
            if app.isActive() && window.isKeyWindow() {
                break;
            }
            pump_events(app, 0.05);
        }
        if !app.isActive() {
            broken.push("the app did not become active".to_owned());
        }
        if !window.isKeyWindow() {
            broken.push("the window is not the key window".to_owned());
        }
        close(&window);
        broken
    }

    /// Runs the cases whose name `wanted` accepts; the width sweep over every locale and page is
    /// the slow one and runs as a runner case of its own.
    pub fn main(case: &str, wanted: fn(&str) -> bool) {
        tessera_backend_test_support::live_session::needs_disposable_desktop(case);
        // Nobody works here, so the requests of the product reach the system again.
        tessera_ui_platform_macos::runloop::set_activation_tap(None);
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        // The case needs the product policy: a shown window makes the app regular (Dock tile).
        tessera_ui_macos::set_shown_window_policy(NSApplicationActivationPolicy::Regular);
        type Case = fn(&Session, &NSApplication) -> Vec<String>;
        let cases: [(&str, Case); 12] = [
            (
                "the_window_comes_to_the_front",
                the_window_comes_to_the_front,
            ),
            (
                "the_window_neither_zooms_nor_enters_full_screen",
                the_window_neither_zooms_nor_enters_full_screen,
            ),
            (
                "every_page_keeps_the_fixed_width",
                every_page_keeps_the_fixed_width,
            ),
            (
                "choosing_a_page_keeps_the_frame",
                choosing_a_page_keeps_the_frame,
            ),
            (
                "clicking_a_sidebar_row_keeps_the_frame",
                clicking_a_sidebar_row_keeps_the_frame,
            ),
            (
                "a_language_change_carries_only_the_height",
                a_language_change_carries_only_the_height,
            ),
            (
                "a_layout_pass_keeps_the_opened_frame",
                a_layout_pass_keeps_the_opened_frame,
            ),
            (
                "the_title_bar_names_the_page_alone",
                the_title_bar_names_the_page_alone,
            ),
            (
                "the_search_is_in_the_sidebar_with_its_key",
                the_search_is_in_the_sidebar_with_its_key,
            ),
            (
                "the_content_reaches_the_bottom_of_the_window",
                the_content_reaches_the_bottom_of_the_window,
            ),
            (
                "the_organization_switch_is_small",
                the_organization_switch_is_small,
            ),
            (
                "a_narrower_area_opens_the_fitted_width",
                a_narrower_area_opens_the_fitted_width,
            ),
        ];
        let mut failures = Vec::new();
        for (name, run) in cases.into_iter().filter(|(name, _)| wanted(name)) {
            // No run loop drains the main thread's pool between tests: without one per test the
            // views AppKit autoreleases while pages are built pile up until AttributeGraph aborts
            // ("precondition failure: exhausted data space"). The cases that lay a window out
            // many times also use a pool per step (`pooled`), so no case holds gigabytes.
            let found = objc2::rc::autoreleasepool(|_| run(&session(), &app));
            if found.is_empty() {
                println!("test {name} ... ok");
            } else {
                println!("test {name} ... FAILED\n{}", found.join("\n"));
                failures.push(format!("{name}:\n{}", found.join("\n")));
            }
        }
        let open: Vec<String> = app
            .windows()
            .iter()
            .filter(|window| window.isVisible())
            .map(|window| format!("{} {:?}", window.title(), window.frame()))
            .collect();
        assert!(
            open.is_empty(),
            "every window is closed at the end: {open:?}"
        );
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        if case == "preferences_window_widths"
            && let Some(available) = crate::common::visible_screen_height(mtm)
            && available < f64::from(WindowSpec::PREFERENCES.height())
        {
            tessera_backend_test_support::live_session::unrun(
                case,
                "a taller visible frame",
                &format!(
                    "the fixed-width checks ran at the available height; need {} pt, have {available} pt",
                    WindowSpec::PREFERENCES.height()
                ),
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main("preferences_window_frame", |name| {
        name != "every_page_keeps_the_fixed_width"
    });
}

/// The width sweep over every shipped locale and page.
#[cfg(target_os = "macos")]
pub fn run_widths() {
    native::main("preferences_window_widths", |name| {
        name == "every_page_keeps_the_fixed_width"
    });
}
