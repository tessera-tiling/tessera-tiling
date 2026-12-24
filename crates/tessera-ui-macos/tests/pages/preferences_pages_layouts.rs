// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: the direct behavior groups, the Move menu, the focus of a pressed row, the "Where to use" pop-ups and the per-monitor switch.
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

    /// A press on the card of the page: its own action, as the pointer and the keyboard give it.
    fn press(card: &NSView) {
        let none: Option<&objc2::runtime::AnyObject> = None;
        // SAFETY: the card of the page, on the main thread; its action is the page's own.
        unsafe {
            let _: () = objc2::msg_send![card, performClick: none];
        }
    }

    use objc2_app_kit::{
        NSAccessibility, NSBezelStyle, NSButton, NSEvent, NSEventModifierFlags, NSEventType,
        NSPopUpButton, NSSwitch, NSTextField, NSView,
    };
    use objc2_core_foundation::CGPoint;
    use objc2_foundation::NSString;

    use tessera_core::layout::LayoutId;

    use tessera_ui::preferences::navigation::SectionId;

    use tessera_ui::preferences::{ArrangementChoice, layout_label};

    /// New windows, limits and the folder of custom layouts are three groups of the
    /// "Behavior" card, all open on the page: no disclosure arrow folds them, and a row of
    /// each stands in sight without expanding anything.
    fn the_layouts_behavior_groups_are_open_without_folds(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        for id in [
            "ui-section-layouts-new-windows",
            "ui-section-layouts-capacity",
            "ui-section-layouts-custom",
        ] {
            let title = localizer.text(id);
            assert!(
                shows_text(&content, &title),
                "the behavior group \"{title}\" has its heading"
            );
        }
        let mut arrows = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.bezelStyle() == NSBezelStyle::Disclosure)
            },
            &mut arrows,
        );
        assert!(
            arrows.is_empty(),
            "no disclosure arrow folds a behavior group"
        );
        // A row of each group; the label of a row may carry its unit after the name.
        for id in [
            "ui-label-new-windows-to-main",
            "ui-label-window-max-count",
            "ui-layouts-folder-hint",
        ] {
            let row = localizer.text(id);
            assert!(
                find(&content, &|view: &NSView| {
                    text_of(view.accessibilityLabel()).starts_with(&row)
                        || view
                            .downcast_ref::<NSTextField>()
                            .is_some_and(|field| field.stringValue().to_string().starts_with(&row))
                })
                .is_some(),
                "\"{row}\" stands in its open group"
            );
        }
        window.close();
    }

    /// The Move menu of the Layouts page moves the shown layout instead of panicking on a
    /// `RefCell` the page still borrows, and offers only the moves that change its place; the
    /// option key and an arrow on its card move it back.
    fn the_move_menu_and_the_option_arrows_move_the_shown_layout(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let labels: Vec<String> = LayoutId::DEFAULT_CYCLE
            .iter()
            .map(|&layout| {
                localizer.text_with_pairs(
                    "ui-label-move-layout",
                    &[("name", layout_label(layout, &localizer))],
                )
            })
            .collect();
        let menu = || {
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSPopUpButton>().is_some()
                    && labels.contains(&text_of(view.accessibilityLabel()))
            })
            .expect("the Layouts page has the Move menu")
        };
        // Item 0 of the pull-down is its title; the moves follow it.
        let moves = |menu: &NSView| {
            menu.downcast_ref::<NSPopUpButton>()
                .expect("a pop-up")
                .numberOfItems()
                - 1
        };
        let first = menu();
        assert_eq!(
            moves(&first),
            2,
            "the first layout moves only later or to the end"
        );
        let first = first.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        first.selectItemAtIndex(1);
        let action = first.action().expect("the menu has an action");
        // SAFETY: the action and target are the ones the page wired to this menu.
        assert!(unsafe { first.sendAction_to(Some(action), first.target().as_deref()) });
        settle(&window);
        assert_eq!(moves(&menu()), 4, "the moved layout is second of the cycle");
        let mut cards = Vec::new();
        find_all(
            &content,
            &|view: &NSView| view.class().name().to_str() == Ok("TesseraPrefsCardView"),
            &mut cards,
        );
        let second = cards.get(1).expect("the gallery lists two layouts");
        let up = NSString::from_str("\u{F700}");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            CGPoint::ZERO,
            NSEventModifierFlags::Option,
            0.0,
            window.windowNumber(),
            None,
            &up,
            &up,
            false,
            126,
        )
        .expect("a key event");
        // SAFETY: the card of the page, on the main thread; the event is a key press.
        unsafe {
            let _: () = objc2::msg_send![&**second, keyDown: &*event];
        }
        settle(&window);
        assert_eq!(
            moves(&menu()),
            2,
            "the option and up arrow moved it back first"
        );
        window.close();
    }

    /// A layout card pressed from the keyboard is drawn again with the
    /// gallery; the focus moves to its new self instead of being lost.
    fn a_pressed_layout_row_keeps_the_focus(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let cards = || {
            let mut cards = Vec::new();
            find_all(
                &content,
                &|view: &NSView| view.class().name().to_str() == Ok("TesseraPrefsCardView"),
                &mut cards,
            );
            cards
        };
        let before = cards();
        let second = before.get(1).expect("the gallery lists two layouts");
        let name = text_of(second.accessibilityLabel());
        assert!(
            window.makeFirstResponder(Some(second)),
            "the card \"{name}\" takes the focus"
        );
        press(second);
        settle(&window);
        let after = cards();
        let focus = window.firstResponder();
        // The core names the card to focus; the focus is on it or in its control, whichever
        // place the gallery gives the same layout.
        let drawn = after
            .iter()
            .find(|card| text_of(card.accessibilityLabel()) == name)
            .expect("the pressed layout is still in the gallery");
        assert!(
            focus
                .as_deref()
                .and_then(|focus| focus.downcast_ref::<NSView>())
                .is_some_and(|focus| focus.isDescendantOf(drawn)),
            "the focus is on the drawn again row \"{name}\""
        );
        window.close();
    }

    /// The cells of "Where to use" offer every layout, with the one in use chosen: the tree
    /// declares the options of the cell, and the page draws them as they are.
    fn the_where_to_use_cells_offer_every_layout(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let tall = layout_label(LayoutId::Tall, &localizer);
        let wide = layout_label(LayoutId::Wide, &localizer);
        let mut cells = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.downcast_ref::<NSPopUpButton>().is_some_and(|popup| {
                    let titles: Vec<String> =
                        popup.itemTitles().iter().map(|t| t.to_string()).collect();
                    titles.contains(&tall) && titles.contains(&wide)
                })
            },
            &mut cells,
        );
        assert!(!cells.is_empty(), "the page has the table pop-ups");
        // The cell of the area that uses Tall shows it.
        let cell = cells[0].downcast_ref::<NSPopUpButton>().expect("a pop-up");
        assert_eq!(
            cell.titleOfSelectedItem().map(|title| title.to_string()),
            Some(tall),
            "the cell shows the layout in use"
        );
        window.close();
    }

    /// With two monitors the Layouts page draws the "Where to use" heading and the switch of
    /// the monitors once, not once for the page's own table and again for the neutral group.
    fn the_layouts_where_to_use_group_is_drawn_once(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let heading = localizer.text("ui-layouts-where-title");
        let mut headings = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|text| text.stringValue().to_string() == heading)
            },
            &mut headings,
        );
        assert_eq!(headings.len(), 1, "\"{heading}\" is drawn once");
        let title = localizer.text("ui-label-independent-per-output");
        let mut switches = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.downcast_ref::<NSSwitch>().is_some()
                    && text_of(view.accessibilityLabel()) == title
            },
            &mut switches,
        );
        assert_eq!(switches.len(), 1, "\"{title}\" has one switch");
        // The memory switch is in the same card group, and the generic rows leave it out.
        let memory = localizer.text("ui-label-per-workspace-layouts");
        let mut memory_switches = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.downcast_ref::<NSSwitch>().is_some()
                    && text_of(view.accessibilityLabel()) == memory
            },
            &mut memory_switches,
        );
        assert_eq!(memory_switches.len(), 1, "\"{memory}\" has one switch");
        window.close();
    }

    /// With two monitors the Layouts page has a card with the switch "One
    /// layout per monitor" and what off means; flipping it asks the session for the
    /// independent arrangement once, and the switch shows what the session holds.
    fn the_layouts_page_offers_the_per_monitor_switch(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let title = localizer.text("ui-label-independent-per-output");
        let description = localizer.text("ui-tooltip-independent-per-output");
        assert!(
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|text| text.stringValue().to_string() == description)
            })
            .is_some(),
            "the card says \"{description}\""
        );
        let switch = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some() && text_of(view.accessibilityLabel()) == title
        })
        .unwrap_or_else(|| panic!("the Layouts page has no \"{title}\" switch"));
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        assert_eq!(switch.state(), 0, "the session shares one layout");
        // SAFETY: a switch of the page, on the main thread; its action is the page's own.
        unsafe { switch.performClick(None) };
        settle(&window);
        assert_eq!(
            adapter.state.arrangement.get(),
            Some(ArrangementChoice::IndependentPerOutput)
        );
        // The page is drawn again for the new arrangement: the switch is read as it is now.
        let switch = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some() && text_of(view.accessibilityLabel()) == title
        })
        .expect("the switch is still on the page");
        assert_eq!(
            switch.downcast_ref::<NSSwitch>().expect("a switch").state(),
            1,
            "the session shares no more: the switch is on"
        );
        window.close();
    }

    /// The row "Add layout…" opens the gallery as a sheet of the window: the title the core
    /// declares is in it, and closing it leaves the page as it was.
    fn the_add_row_opens_the_gallery_sheet(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let label = localizer.text("ui-layouts-add-layout");
        let row = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>().is_some() && text_of(view.accessibilityLabel()) == label
        })
        .unwrap_or_else(|| panic!("the Layouts page has no \"{label}\" row"));
        press(&row);
        settle(&window);
        let sheet = window
            .attachedSheet()
            .expect("the gallery is a sheet of the Preferences window");
        crate::common::make_invisible(&sheet);
        let title = localizer.text("ui-layouts-add-title");
        let sheet_content = sheet.contentView().expect("the gallery has content");
        assert!(
            shows_text(&sheet_content, &title),
            "the sheet says \"{title}\""
        );
        window.endSheet(&sheet);
        window.close();
    }

    /// The row that adds a layout keeps the core's padding above and below its line
    /// (`.add-row` padding), wide and narrow.
    fn the_add_row_keeps_its_padding(adapter: &Session) {
        adapter.switch_to("en");
        let label = adapter.localizer().text("ui-layouts-add-layout");
        for work_area in [None, Some(430)] {
            adapter.set_work_area_width_for_test(work_area);
            let window = present(adapter, SectionId::Layouts);
            if let Some(width) = work_area {
                window.setContentSize(objc2_foundation::NSSize::new(f64::from(width), 780.0));
            }
            settle(&window);
            let content = window.contentView().expect("the window has content");
            let row = find(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>().is_some()
                    && text_of(view.accessibilityLabel()) == label
            })
            .unwrap_or_else(|| panic!("the Layouts page has no \"{label}\" row"));
            let shown = row.convertRect_toView(row.bounds(), None);
            // The bottom and top of the row a parent's frame still lets show.
            let (mut low, mut high) = (shown.origin.y, shown.origin.y + shown.size.height);
            // SAFETY: `superview` only reads the view's parent, on the main thread.
            let mut up = unsafe { row.superview() };
            for _ in 0..4 {
                let Some(view) = up else { break };
                let frame = view.convertRect_toView(view.bounds(), None);
                low = low.max(frame.origin.y);
                high = high.min(frame.origin.y + frame.size.height);
                // SAFETY: as above.
                up = unsafe { view.superview() };
            }
            let padding =
                tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::MacOs)
                    .look_box(tessera_ui::toolkit::component::Look::AddRow)
                    .expect("the core draws the add row as a box");
            let padding = f64::from(2 * padding.padding_block);
            let line_height =
                tessera_ui_tables::macos::AppKitTable.text(tessera_ui::toolkit::names::Text::Body);
            let border = f64::from(tessera_ui::toolkit::layout::TranslationTable::metric(
                &tessera_ui_tables::macos::AppKitTable,
                tessera_ui::toolkit::names::Measure::CardBorder,
            ));
            let seen = high - low;
            // The core's padding and border enclose the body line.
            assert!(
                shown.size.height >= padding + line_height
                    && seen >= padding + line_height - border,
                "the add row shows {seen} pt of {} at work area {work_area:?}",
                shown.size.height
            );
            window.close();
        }
        adapter.set_work_area_width_for_test(None);
    }

    /// Each capacity row shows its number in the typed box named for the row
    /// ("title (unit)") beside the title — no knob: `behavior_row` keeps a limit's number
    /// "in the box alone" (`preferences/pages/layouts.rs`).
    fn each_capacity_row_shows_its_number_in_a_named_box(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let named = |name: &str| {
            let mut named = Vec::new();
            find_all(
                &content,
                &|view: &NSView| text_of(view.accessibilityLabel()) == name,
                &mut named,
            );
            named
        };
        for label in [
            "ui-label-window-minimum-width",
            "ui-label-window-minimum-height",
            "ui-label-window-max-count",
        ] {
            let name = localizer.text(label);
            assert!(
                named(&name).iter().any(|view| view
                    .downcast_ref::<NSTextField>()
                    .map(|field| field.isEditable())
                    .unwrap_or(false)),
                "the row \"{name}\" shows its typed box"
            );
        }
        window.close();
    }

    /// A number typed into a capacity box lands in the session and stays in its box.
    fn a_typed_capacity_value_is_saved(adapter: &Session) {
        use tessera_ui::preferences::PreferencesChange;

        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let named = |name: &str| {
            let mut named = Vec::new();
            find_all(
                &content,
                &|view: &NSView| text_of(view.accessibilityLabel()) == name,
                &mut named,
            );
            named
        };
        for (label, typed) in [
            ("ui-label-window-minimum-width", "300"),
            ("ui-label-window-minimum-height", "200"),
            ("ui-label-window-max-count", "8"),
        ] {
            let name = localizer.text(label);
            // The row and its box carry the same name; the box is the text field among them.
            let field = named(&name)
                .into_iter()
                .find_map(|view| view.downcast::<NSTextField>().ok())
                .unwrap_or_else(|| panic!("the row \"{name}\" carries its text box"));
            field.setStringValue(&objc2_foundation::NSString::from_str(typed));
            let action = field.action().expect("the box has an action");
            // SAFETY: the action and target are the ones the page wired to its box; AppKit
            // sends the action on Return or focus loss.
            assert!(unsafe { field.sendAction_to(Some(action), field.target().as_deref()) });
            settle(&window);
            assert_eq!(
                field.stringValue().to_string(),
                typed,
                "the box of \"{name}\" shows the typed number"
            );
        }
        assert_eq!(
            adapter.state.min_width.get(),
            300,
            "the minimum width is saved"
        );
        assert_eq!(
            adapter.state.min_height.get(),
            200,
            "the minimum height is saved"
        );
        assert_eq!(
            adapter.state.max_count.get(),
            8,
            "the window limit is saved"
        );
        let reported = adapter.state.reported.borrow().clone();
        for change in [
            PreferencesChange::SetWindowMinimumWidth(300),
            PreferencesChange::SetWindowMinimumHeight(200),
            PreferencesChange::SetWindowMaxCount(8),
        ] {
            assert!(
                reported.contains(&change),
                "the page reports {change:?}: {reported:?}"
            );
        }
        window.close();
    }

    pub fn main() {
        let cases: [Case; 10] = [
            (
                "the_layouts_behavior_groups_are_open_without_folds",
                the_layouts_behavior_groups_are_open_without_folds,
            ),
            (
                "the_move_menu_and_the_option_arrows_move_the_shown_layout",
                the_move_menu_and_the_option_arrows_move_the_shown_layout,
            ),
            (
                "a_pressed_layout_row_keeps_the_focus",
                a_pressed_layout_row_keeps_the_focus,
            ),
            (
                "the_where_to_use_cells_offer_every_layout",
                the_where_to_use_cells_offer_every_layout,
            ),
            (
                "the_layouts_where_to_use_group_is_drawn_once",
                the_layouts_where_to_use_group_is_drawn_once,
            ),
            (
                "the_layouts_page_offers_the_per_monitor_switch",
                the_layouts_page_offers_the_per_monitor_switch,
            ),
            (
                "the_add_row_opens_the_gallery_sheet",
                the_add_row_opens_the_gallery_sheet,
            ),
            (
                "the_add_row_keeps_its_padding",
                the_add_row_keeps_its_padding,
            ),
            (
                "each_capacity_row_shows_its_number_in_a_named_box",
                each_capacity_row_shows_its_number_in_a_named_box,
            ),
            (
                "a_typed_capacity_value_is_saved",
                a_typed_capacity_value_is_saved,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
