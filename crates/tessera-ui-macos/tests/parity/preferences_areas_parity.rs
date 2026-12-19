// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page,
//! built for real by the AppKit provider from the tree of `tessera-ui` and driven like a reader:
//! the description follows the kind of card, the list is titled "Windows in X", the bar of the
//! selection shows only with a selection and floats over the page, moving a window floats
//! "<app> moved to X." with Undo, Undo puts the window back, and a filter nothing matches keeps
//! the title and says how to clear it.
//!
//! `harness = false`: the page is made of `NSView`s that only exist on the process main thread.
//! The window opens through the application's own preferences action and is made transparent and
//! click-through before the run loop can draw it. Needs a macOS session with a window server.
//!
//! What this does not prove: the look (colors, outline, shadow); that is compared on the
//! captures.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_areas_parity_support.rs");

    use tessera_ui_tables::macos::AppKitTable;

    fn the_description_follows_the_kind_of_card(session: &Session) {
        let localizer = Localizer::with_locale("en");
        for (monitors, id) in [
            (true, "ui-header-desc-session-monitors"),
            (false, "ui-header-desc-session"),
        ] {
            session.monitors.set(monitors);
            let window = present(session);
            settle(&window);
            let content = window.contentView().expect("the window has content");
            assert!(
                shows(&content, &localizer.text(id)),
                "monitors {monitors}: the description is {id}"
            );
            window.close();
        }
    }

    /// Two monitors put a chip per monitor under the topology picture; the chip chosen narrows
    /// the list to the windows of that monitor, and the first one is chosen when the page opens.
    /// A chip shows the monitor's name and is read as the filter it applies.
    fn the_monitor_tabs_narrow_the_list(session: &Session) {
        let localizer = Localizer::with_locale("en");
        let window = present(session);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let chip = |name: &str| {
            let spoken =
                localizer.text_with_pairs("ui-areas-filter-for", &[("name", name.to_owned())]);
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>().is_some()
                    && text_of(view.accessibilityLabel()) == spoken
            })
            .unwrap_or_else(|| panic!("the board offers the {name} chip, read as its filter"))
        };
        let chosen = |name: &str| {
            chip(name)
                .downcast_ref::<NSButton>()
                .is_some_and(|button| button.state() == 1)
        };
        // A window row is read as "{app}, {title}, workspace {area}": its accessible name.
        let lists = |app: &str| {
            find(&content, &|view: &NSView| {
                text_of(view.accessibilityLabel()).starts_with(&format!("{app}, "))
            })
            .is_some()
        };
        assert!(chosen("Monitor 1"), "the page opens on the first monitor");
        assert!(!chosen("Monitor 2"), "one chip at a time");
        assert!(lists("Firefox"), "the first monitor lists its windows");

        // The second monitor holds no window of the card shown: the list says it is empty.
        click(&chip("Monitor 2"));
        settle(&window);
        assert!(
            !lists("Firefox"),
            "the chip narrows the list to its monitor"
        );
        assert!(
            shows(&content, &localizer.text("ui-areas-empty-area")),
            "an empty monitor says the card has no window"
        );
        window.close();
    }

    /// A monitor plugged in or out while the window is open changes the page in place: the chip
    /// of the second monitor is there with two, gone with one, back when it returns, and the
    /// window is the same one all along (the reload rebuilds its content, not the window).
    fn a_monitor_plugged_or_unplugged_changes_the_open_page_in_place(session: &Session) {
        let localizer = Localizer::with_locale("en");
        let window = present(session);
        settle(&window);
        let chip = |window: &NSWindow, name: &str| {
            let spoken =
                localizer.text_with_pairs("ui-areas-filter-for", &[("name", name.to_owned())]);
            let content = window.contentView().expect("the window has content");
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>().is_some()
                    && text_of(view.accessibilityLabel()) == spoken
            })
            .is_some()
        };
        let reload = |window: &NSWindow| {
            objc2::rc::autoreleasepool(|_| {
                tessera_ui::ActionBus::activate_action(
                    &session.adapter,
                    tessera_ui::PREFERENCES_RELOADED_ACTION,
                );
            });
            settle(window);
        };
        assert!(
            chip(&window, "Monitor 1") && chip(&window, "Monitor 2"),
            "two monitors: two chips"
        );

        session.plugged.set(1);
        reload(&window);
        assert!(window.isVisible(), "the window stays open");
        assert!(
            !chip(&window, "Monitor 2"),
            "one monitor: the second chip is gone"
        );

        session.plugged.set(2);
        reload(&window);
        assert!(window.isVisible(), "the window stays open");
        assert!(
            chip(&window, "Monitor 2"),
            "plugged again: the chip returns"
        );
        window.close();
    }

    /// A name whose title under it is the same word, in a smaller type, stays on one line: the
    /// column is as wide as the name, never narrower.
    fn a_name_stays_whole_beside_a_title_as_short(session: &Session) {
        let window = present(session);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let name = |content: &NSView| {
            find(content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == "Calculadora")
            })
            .expect("the name is listed")
        };
        let name = name(&content);
        let field = name.downcast_ref::<NSTextField>().expect("a label");
        let one_line = field.intrinsicContentSize().height;
        assert!(
            name.frame().size.height <= one_line + 1.0,
            "the name wraps: {} high for a line of {one_line}",
            name.frame().size.height
        );
        assert!(
            name.frame().size.width + 0.5 >= field.intrinsicContentSize().width,
            "the name is cut: {} wide for a text of {}",
            name.frame().size.width,
            field.intrinsicContentSize().width
        );
        window.close();
    }

    fn the_areas_page_selects_moves_undoes_and_filters(session: &Session) {
        let localizer = Localizer::with_locale("en");
        let window = present(session);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let heading =
            localizer.text_with_pairs("ui-areas-heading", &[("name", "1 · Monitor 1".to_owned())]);
        assert!(
            shows(&content, &heading),
            "the list is titled \"{heading}\""
        );
        assert!(
            shows(&content, &localizer.text("ui-areas-organized")),
            "a row says it is organized"
        );

        // The bar of the selection is the group that holds "Clear selection".
        let clear = |content: &NSView| {
            find(content, &|view: &NSView| {
                view.downcast_ref::<NSButton>().is_some_and(|button| {
                    button.title().to_string() == localizer.text("ui-areas-clear-selection")
                })
            })
        };
        // SAFETY: reading the superview of a view of the page, on the main thread.
        let bar =
            |content: &NSView| clear(content).and_then(|button| unsafe { button.superview() });
        assert!(bar(&content).is_none(), "no bar without a selection");

        // A row is the view its accessible name names ("{app}, {title}, workspace {area}");
        // the check box in it selects the window.
        let row = |name: &str| {
            find(&content, &|view: &NSView| {
                text_of(view.accessibilityLabel()).starts_with(name)
            })
        };
        let select = |name: &str| {
            let row = row(name).unwrap_or_else(|| panic!("the {name} row is listed"));
            let switch = find(&row, &|view: &NSView| {
                view.downcast_ref::<NSButton>().is_some()
                    && view.downcast_ref::<NSPopUpButton>().is_none()
            })
            .unwrap_or_else(|| panic!("the {name} row has its check box"));
            assert!(scrolls(&switch), "the list scrolls with the page");
            let switch = switch.downcast_ref::<NSButton>().expect("a check box");
            switch.setState(NSControlStateValueOn);
            send(switch);
        };
        select("Firefox, ");
        settle(&window);
        let count = |n: u32| {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("count", n);
            localizer.text_with("ui-areas-selected", &args)
        };
        let selected = bar(&content).expect("a selected window shows the bar");
        assert!(shows(&selected, &count(1)), "the bar says \"{}\"", count(1));
        assert!(!scrolls(&selected), "the bar floats over the page");
        // The page ends under the bar: the last row scrolls clear of it.
        // SAFETY: reading the superview of the bar, on the main thread.
        let scroller =
            std::iter::successors(Some(selected.clone()), |view| unsafe { view.superview() })
                .find_map(|area| {
                    area.subviews()
                        .iter()
                        .find_map(|view| view.downcast::<objc2_app_kit::NSScrollView>().ok())
                })
                .expect("the bar floats over the scroll area");
        assert!(
            scroller.contentInsets().bottom >= selected.frame().size.height,
            "the page leaves room under its rows for the bar"
        );
        // The bar stands in the column of the page: centred over the scroll area, never wider
        // than the column the core caps the page at.
        let (bar_at, area_at) = (
            selected.convertRect_toView(selected.bounds(), None),
            scroller.convertRect_toView(scroller.bounds(), None),
        );
        let column =
            f64::from(tessera_ui_tables::macos::AppKitTable.metric(Measure::PageColumnMaxWidth));
        assert!(
            bar_at.size.width <= column + 0.5,
            "the bar ({bar_at:?}) is no wider than the column ({column})"
        );
        let (left, right) = (
            bar_at.origin.x - area_at.origin.x,
            area_at.origin.x + area_at.size.width - bar_at.origin.x - bar_at.size.width,
        );
        assert!(
            (left - right).abs() <= 1.0,
            "the bar is centred over the page ({left} left, {right} right)"
        );
        // `.bulk`: outlined in the accent and lifted off the page by a shadow.
        // SAFETY: reading the superviews of the bar, on the main thread.
        let surface = std::iter::successors(clear(&content), |view| unsafe { view.superview() })
            .find_map(|view| view.downcast::<NSBox>().ok())
            .expect("the bar is drawn on a surface");
        assert_eq!(
            surface.borderWidth(),
            f64::from(AppKitTable.metric(Measure::CardBorder)),
            "the bar outline uses the core card-border width"
        );
        assert_eq!(
            surface.borderColor(),
            tessera_ui_macos::peers::accent_color(),
            "the outline of the bar is the accent"
        );
        assert!(
            surface
                .layer()
                .is_some_and(|layer| layer.shadowOpacity() > 0.0),
            "the bar casts a shadow"
        );

        // A second one: the count is plural. Clearing hides the bar.
        select("Mail, ");
        settle(&window);
        assert!(
            shows(&bar(&content).expect("the bar stays"), &count(2)),
            "the bar says \"{}\"",
            count(2)
        );
        click(&clear(&content).expect("the bar has \"Clear selection\""));
        settle(&window);
        assert!(bar(&content).is_none(), "clearing hides the bar");
        assert!(
            scroller.contentInsets().bottom == 0.0,
            "without the bar the page ends at its own foot"
        );

        // Move one window from its row: the notice names the app and offers Undo.
        let move_to =
            localizer.text_with_pairs("ui-areas-move-to-for", &[("app", "Firefox".to_owned())]);
        let menu = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSPopUpButton>().is_some()
                && text_of(view.accessibilityLabel()) == move_to
        })
        .expect("the Firefox row offers the localized move action");
        let menu = menu.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        menu.selectItemAtIndex(0);
        send(menu);
        settle(&window);
        let moved = localizer.text_with_pairs(
            "ui-areas-moved",
            &[
                ("moved", "1".to_owned()),
                ("app", "Firefox".to_owned()),
                ("area", "2".to_owned()),
            ],
        );
        assert!(
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string().starts_with(&moved))
            })
            .is_some(),
            "the notice uses the localized movement text"
        );
        assert!(row("Firefox, ").is_none(), "the moved window left the list");
        // The notice floats over the foot of the page: the page ends above it, so the last row
        // can be scrolled clear of it while it is shown.
        let notice = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field
                    .stringValue()
                    .to_string()
                    .starts_with("Firefox moved to ")
            })
        })
        // SAFETY: reading the superview of a view of the page, on the main thread.
        .and_then(|text| unsafe { text.superview() })
        .expect("the notice text stands in its pill");
        assert!(
            scroller.contentInsets().bottom >= notice.frame().size.height,
            "the page leaves room under its rows for the notice"
        );
        let undo = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == localizer.text("ui-areas-undo"))
        })
        .expect("the notice offers Undo");
        click(&undo);
        settle(&window);
        assert!(row("Firefox, ").is_some(), "Undo puts the window back");
        assert!(
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>().is_some_and(|field| {
                    field
                        .stringValue()
                        .to_string()
                        .starts_with("Firefox moved to ")
                })
            })
            .is_none(),
            "an undo that lost no window leaves no notice"
        );
        assert!(
            scroller.contentInsets().bottom == 0.0,
            "without the notice the page ends at its own foot"
        );

        // The bar and the notice together: the bar stands over the notice, and the page ends
        // above both, so the last row scrolls clear of them.
        select("Mail, ");
        settle(&window);
        let menu = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSPopUpButton>().is_some()
                && text_of(view.accessibilityLabel()) == move_to
        })
        .expect("the Firefox row offers \"Move to…\" again");
        let menu = menu.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        menu.selectItemAtIndex(0);
        send(menu);
        settle(&window);
        let notice = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string().starts_with(&moved))
        })
        // SAFETY: reading the superview of a view of the page, on the main thread.
        .and_then(|text| unsafe { text.superview() })
        .expect("the notice shows beside the selection");
        let bar = bar(&content).expect("the selection stays while the notice is shown");
        let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        let (bar_at, notice_at, area_at) =
            (in_window(&bar), in_window(&notice), in_window(&scroller));
        // The origin is the bottom left: the bar's bottom is at or over the top of the notice.
        assert!(
            bar_at.origin.y >= notice_at.origin.y + notice_at.size.height - 0.5,
            "the bar ({bar_at:?}) stands over the notice ({notice_at:?})"
        );
        assert!(
            scroller.contentInsets().bottom
                >= bar_at.origin.y + bar_at.size.height - area_at.origin.y,
            "the page ends above the bar and the notice"
        );
        click(&clear(&content).expect("the bar has \"Clear selection\""));
        settle(&window);

        // A filter nothing matches: the title stays, with the sentence and its hint.
        let search = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable()
                    && text_of(field.accessibilityLabel()) == localizer.text("ui-areas-search")
            })
        })
        .expect("the list has its filter");
        let field = search.downcast_ref::<NSTextField>().expect("a text field");
        field.setStringValue(&NSString::from_str("no such window"));
        let delegate = field.delegate().expect("the filter has a delegate");
        // SAFETY: the delegate answers `controlTextDidChange:` with the notification of the
        // field it comes from, as AppKit sends it after a keystroke.
        let _: () = unsafe {
            let edit = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(field),
            );
            msg_send![&*delegate, controlTextDidChange: &*edit]
        };
        settle(&window);
        assert!(
            shows(&content, &heading),
            "the title stays with an empty filter"
        );
        for id in ["ui-areas-empty-search", "ui-areas-empty-search-hint"] {
            assert!(
                shows(&content, &localizer.text(id)),
                "the empty filter shows {id}"
            );
        }
        field.setStringValue(&NSString::from_str("Mail"));
        // SAFETY: this is the field's own text-change notification.
        let _: () = unsafe {
            let edit = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(field),
            );
            msg_send![&*delegate, controlTextDidChange: &*edit]
        };
        settle(&window);
        assert!(row("Mail, ").is_some(), "a matching window remains visible");
        assert!(
            !shows(&content, &localizer.text("ui-areas-empty-search")),
            "a matching filter hides the empty message"
        );
        window.close();
    }

    fn the_card_layout_and_organization_switch_send_changes(session: &Session) {
        let window = present(session);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let localizer = Localizer::with_locale("en");
        let name =
            localizer.text_with_pairs("ui-areas-layout-in-use-for", &[("area", "1".to_owned())]);
        let choice = find(&content, &|view| {
            view.downcast_ref::<NSPopUpButton>().is_some()
                && text_of(view.accessibilityLabel()) == name
        })
        .expect("the first card has its layout chooser");
        let choice = choice.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        let next = if choice.indexOfSelectedItem() == 0 {
            1
        } else {
            0
        };
        choice.selectItemAtIndex(next);
        send(choice);
        settle(&window);
        assert!(
            session.changes.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::SetWorkspaceLayout { workspace: 0, layout }
                    if *layout != LayoutId::Tall
            )),
            "the card sends the chosen layout for its area"
        );
        let switch = window
            .titlebarAccessoryViewControllers()
            .iter()
            .find_map(|controller| {
                find(&controller.view(), &|view| {
                    view.downcast_ref::<NSSwitch>().is_some()
                })
            })
            .expect("the title bar has the organization switch");
        let switch = switch.downcast_ref::<NSControl>().expect("a control");
        send(switch);
        settle(&window);
        assert!(
            session
                .changes
                .borrow()
                .contains(&PreferencesChange::SetTilingEnabled(
                    !model(false).tiling_enabled
                )),
            "the switch sends the opposite organization state"
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, fn(&Session));
        let cases: [Case; 6] = [
            (
                "the_description_follows_the_kind_of_card",
                the_description_follows_the_kind_of_card,
            ),
            (
                "the_monitor_tabs_narrow_the_list",
                the_monitor_tabs_narrow_the_list,
            ),
            (
                "a_monitor_plugged_or_unplugged_changes_the_open_page_in_place",
                a_monitor_plugged_or_unplugged_changes_the_open_page_in_place,
            ),
            (
                "a_name_stays_whole_beside_a_title_as_short",
                a_name_stays_whole_beside_a_title_as_short,
            ),
            (
                "the_areas_page_selects_moves_undoes_and_filters",
                the_areas_page_selects_moves_undoes_and_filters,
            ),
            (
                "the_card_layout_and_organization_switch_send_changes",
                the_card_layout_and_organization_switch_send_changes,
            ),
        ];
        let results = cases.map(|(name, run)| {
            crate::common::run_case(mtm, name, || {
                objc2::rc::autoreleasepool(|_| {
                    let session = session();
                    run(&session);
                });
            })
        });
        let open: Vec<String> = app
            .windows()
            .iter()
            .filter(|window| window.isVisible())
            .map(|window| window.title().to_string())
            .collect();
        assert!(
            open.is_empty(),
            "every window is closed at the end: {open:?}"
        );
        crate::common::finish(&results);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
