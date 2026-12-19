// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page: no notice sample, the window-count switch, the notices group and the duration row.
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

    use crate::common::{find_view as find, settle};

    use crate::new_pages::*;

    use objc2_app_kit::{NSAccessibility, NSButton, NSSlider, NSSwitch, NSTextField, NSView};

    use tessera_core::layout::LayoutId;

    use tessera_ui::preferences::navigation::SectionId;

    /// The Application page draws no sample of the notice in either channel: the core declares
    /// none, as shows none. Neither the card of the overlay (the layout name) nor
    /// the sentence of the system notification stands on the page.
    fn the_application_page_draws_no_notice_sample(adapter: &Session) {
        use tessera_ui::hud::HudNotice;
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        // What a sample would read: the first monitor of `model` and six windows.
        let notice = HudNotice::layout_card(LayoutId::Tall, Some("DP-1"), Some(6), &localizer);
        let title = notice.title.clone().unwrap_or_else(|| notice.text.clone());
        let system = localizer.text_with_pairs("hud-layout-changed", &[("name", title.clone())]);
        for overlay in [false, true] {
            adapter.state.overlay.set(overlay);
            let window = present(adapter, SectionId::Application);
            settle(&window);
            let content = window.contentView().expect("the window has content");
            let shows = |text: &str| shows_text(&content, text);
            assert_eq!(
                (shows(&title), shows(&system)),
                (false, false),
                "overlay channel: {overlay}"
            );
            window.close();
        }
    }

    /// "Display duration" is a title, a 150-point slider, a value box aligned to
    /// the right and the unit "ms" after it; the unit is not in the title.
    fn the_duration_row_has_a_150_point_slider_and_its_unit(adapter: &Session) {
        adapter.switch_to("en");
        adapter.state.overlay.set(true);
        let window = present(adapter, SectionId::Application);
        settle(&window);
        let localizer = adapter.localizer();
        let title = localizer.text("ui-label-hud-duration");
        let unit = localizer.text("ui-unit-milliseconds");
        let name = format!("{title} ({unit})");
        let content = window.contentView().expect("the window has content");
        let mut named = Vec::new();
        find_all(
            &content,
            &|view: &NSView| text_of(view.accessibilityLabel()) == name,
            &mut named,
        );
        let slider = named
            .iter()
            .find(|view| view.downcast_ref::<NSSlider>().is_some())
            .expect("the row has its slider");
        let value = named
            .iter()
            .find_map(|view| view.downcast_ref::<NSTextField>())
            .expect("the row has its value box");
        assert_eq!(slider.frame().size.width, 150.0, "the slider is 150 wide");
        assert_eq!(
            value.alignment(),
            objc2_app_kit::NSTextAlignment::Right,
            "the value is aligned to the right"
        );
        assert!(shows_text(&content, &unit), "the unit stands after the box");
        assert!(shows_text(&content, &title), "the title is the label alone");
        assert!(!shows_text(&content, &name), "the unit is not in the title");
        // The unit ends where the other controls of the card end: the switch of the row above.
        let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        let unit_label = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == unit)
        })
        .expect("the unit is drawn");
        let switch_name = localizer.text("ui-label-enables-window-count-hud");
        let switch = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some()
                && text_of(view.accessibilityLabel()) == switch_name
        })
        .expect("the card has the window count switch");
        let (unit_at, switch_at) = (in_window(&unit_label), in_window(&switch));
        assert!(
            (unit_at.origin.x + unit_at.size.width - (switch_at.origin.x + switch_at.size.width))
                .abs()
                < 3.0,
            "the unit ends where the switches end: {unit_at:?} against {switch_at:?}"
        );
        window.close();
    }

    /// In the notices group the help of a radio fills the row (it
    /// wrapped at 189 pt), "Test notice" stands under the radios in the same card, and
    /// "Test notice" has its help line.
    fn the_notices_group_holds_the_radios_and_the_test(adapter: &Session) {
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        let window = present(adapter, SectionId::Application);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        let text_field = |text: &str| {
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == text)
            })
            .unwrap_or_else(|| panic!("the Application page shows no \"{text}\""))
        };
        let help = text_field(&localizer.text("ui-notification-style-overlay-help"));
        let help_rect = in_window(&help);
        // One line that the row holds whole: a help that wrapped at 189 pt took two or more.
        let card = in_window(&card_of(&help).expect("the radio help is in a card"));
        assert!(
            help_rect.size.height < 20.0
                && help_rect.origin.x + help_rect.size.width
                    <= card.origin.x + card.size.width + 0.5,
            "the radio help fills the row on one line: {help_rect:?} in {card:?}"
        );
        let title = localizer.text("ui-button-test-notification");
        let test = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .unwrap_or_else(|| panic!("the Application page has no \"{title}\" button"));
        let test_rect = in_window(&test);
        // Window coordinates grow upward: the radios are above the test.
        assert!(
            help_rect.origin.y > test_rect.origin.y + test_rect.size.height,
            "order: radios {help_rect:?}, test {test_rect:?}"
        );
        let card = card_of(&help).expect("the radio help is in a card");
        assert!(
            card_of(&test).is_some_and(|other| std::ptr::eq(&*other, &*card)),
            "the test is in the card of the radios"
        );
        let explanation = localizer.text("ui-help-test-notification");
        assert!(
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == explanation)
            })
            .is_some(),
            "\"Test notice\" says what it does"
        );
        window.close();
    }

    /// The Application page realized from its tree: the rows of the page are the peers of its
    /// nodes, the switch of the window count sends what the reader did and nothing else, and
    /// the control shows the model the session confirmed: a refused change goes back.
    fn the_application_page_realized_from_the_tree_follows_its_switch(adapter: &Session) {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        use objc2::MainThreadMarker;
        use tessera_ui::preferences::PreferencesChange;
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        let state = Rc::clone(&adapter.state);
        state.overlay.set(true);
        state.window_count.set(true);
        let sent = Rc::new(RefCell::new(Vec::new()));
        let refuse = Rc::new(Cell::new(true));
        let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>> = {
            let (state, sent, refuse) = (Rc::clone(&state), Rc::clone(&sent), Rc::clone(&refuse));
            Rc::new(move |change| {
                sent.borrow_mut().push(change.clone());
                if refuse.get() {
                    return Err(tessera_ui::ChangeFailure::Rejected("no".to_owned()));
                }
                if let PreferencesChange::SetEnablesWindowCountHud(on) = change {
                    state.window_count.set(on);
                }
                Ok(())
            })
        };
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let (_session, window) = crate::common::window_over(
            {
                let state = Rc::clone(&state);
                Rc::new(move || model(&state))
            },
            on_change,
            SectionId::Application,
            mtm,
        );
        let page = window.contentView().expect("the window has content");
        let name = localizer.text("ui-label-enables-window-count-hud");
        let switch = find(&page, &|view: &NSView| {
            view.downcast_ref::<NSSwitch>().is_some() && text_of(view.accessibilityLabel()) == name
        })
        .unwrap_or_else(|| panic!("the Application page has no \"{name}\" switch"));
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        let flip = || {
            switch.setState(1 - switch.state());
            let action = switch.action().expect("the switch has an action");
            // SAFETY: the action and target are the ones the page wired to its switch.
            assert!(unsafe { switch.sendAction_to(Some(action), switch.target().as_deref()) });
        };
        assert_eq!(switch.state(), 1, "the switch shows the saved model");
        flip();
        assert_eq!(
            *sent.borrow(),
            [PreferencesChange::SetEnablesWindowCountHud(false)],
            "the switch sends what the reader did, and nothing else"
        );
        assert_eq!(
            switch.state(),
            1,
            "a refused change goes back to the saved value"
        );
        refuse.set(false);
        flip();
        assert_eq!(switch.state(), 0, "the confirmed change stays");
        assert_eq!(sent.borrow().len(), 2);
        window.close();
    }

    fn action(
        session: &Session,
        label: &str,
        exercise: impl FnOnce(&NSView),
    ) -> Vec<tessera_ui::preferences::PreferencesChange> {
        use objc2::MainThreadMarker;
        use std::cell::RefCell;
        use std::rc::Rc;
        use tessera_ui::preferences::PreferencesChange;
        session.switch_to("en");
        session.state.overlay.set(true);
        let changes = Rc::new(RefCell::new(Vec::new()));
        let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>> = {
            let changes = Rc::clone(&changes);
            Rc::new(move |change: PreferencesChange| {
                changes.borrow_mut().push(change);
                Ok(())
            })
        };
        let (_session, window) = crate::common::window_over(
            {
                let state = Rc::clone(&session.state);
                Rc::new(move || {
                    let mut model = model(&state);
                    model.general.notification_access = tessera_ui::NotificationAccess::Denied;
                    model
                })
            },
            on_change,
            SectionId::Application,
            MainThreadMarker::new().expect("main thread"),
        );
        let page = window.contentView().expect("the window has content");
        let name = if label.starts_with("ui-") {
            session.localizer().text(label)
        } else {
            label.to_owned()
        };
        let control = find(&page, &|view: &NSView| {
            (view.downcast_ref::<NSSwitch>().is_some()
                || view
                    .downcast_ref::<objc2_app_kit::NSPopUpButton>()
                    .is_some()
                || view.downcast_ref::<NSSlider>().is_some())
                && text_of(view.accessibilityLabel()) == name
                || view
                    .downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == name)
        })
        .unwrap_or_else(|| panic!("missing control {name}"));
        exercise(&control);
        window.close();
        changes.borrow().clone()
    }

    fn send(control: &objc2_app_kit::NSControl) {
        let action = control.action().expect("control action");
        // SAFETY: the target and action are attached by the page.
        assert!(unsafe { control.sendAction_to(Some(action), control.target().as_deref()) });
    }

    fn language_sends_the_choice(session: &Session) {
        use objc2_app_kit::NSPopUpButton;
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-label-language", |view| {
            let popup = view
                .downcast_ref::<NSPopUpButton>()
                .expect("language popup");
            popup.selectItemAtIndex(1);
            send(popup);
        });
        assert!(matches!(
            changes.as_slice(),
            [PreferencesChange::SetLanguage(Some(_))]
        ));
    }

    fn theme_sends_the_choice(session: &Session) {
        use objc2_app_kit::NSPopUpButton;
        use tessera_settings::ThemePreference;
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-label-theme", |view| {
            let popup = view.downcast_ref::<NSPopUpButton>().expect("theme popup");
            popup.selectItemAtIndex(2);
            send(popup);
        });
        assert_eq!(
            changes,
            [PreferencesChange::SetTheme(ThemePreference::Dark)]
        );
    }

    fn theme_changes_application_appearance_live(_session: &Session) {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication};
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
        use tessera_ui_macos::AppKitProviderFactory;

        let mtm = MainThreadMarker::new().expect("main thread");
        let app = NSApplication::sharedApplication(mtm);
        let facts = UiSessionFacts::new(Platform::MacOs).with_scheme(SchemeChoice::Dark);
        let _handle = AppKitProviderFactory::SYSTEM
            .open(&facts)
            .expect("appkit provider opens");
        // SAFETY: AppKit exports these constants for the process lifetime.
        let (aqua, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        assert_eq!(
            app.appearance().map(|a| a.name().to_string()),
            Some(dark.to_string()),
            "start scheme Dark sets DarkAqua"
        );
        tessera_ui::plugin::notify_scheme(SchemeChoice::Light);
        assert_eq!(
            app.appearance().map(|a| a.name().to_string()),
            Some(aqua.to_string()),
            "Light sets Aqua"
        );
        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        assert!(
            app.appearance().is_none(),
            "System clears explicit appearance override"
        );
    }
    fn autostart_is_on_by_default_and_the_switch_turns_it_off(session: &Session) {
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-label-autostart", |view| {
            let switch = view.downcast_ref::<NSSwitch>().expect("autostart switch");
            assert_eq!(
                switch.state(),
                1,
                "start at login is on in the default model"
            );
            switch.setState(0);
            send(switch);
        });
        assert_eq!(changes, [PreferencesChange::SetAutostart(false)]);
    }

    fn icon_sends_the_switch(session: &Session) {
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-label-show-tray-icon", |view| {
            let switch = view.downcast_ref::<NSSwitch>().expect("icon switch");
            switch.setState(0);
            send(switch);
        });
        assert_eq!(changes, [PreferencesChange::SetHideMenuBarIcon(true)]);
    }

    fn duration_sends_the_value(session: &Session) {
        use tessera_ui::preferences::PreferencesChange;
        let label = format!(
            "{} ({})",
            session.localizer().text("ui-label-hud-duration"),
            session.localizer().text("ui-unit-milliseconds")
        );
        let changes = action(session, &label, |view| {
            let slider = view.downcast_ref::<NSSlider>().expect("duration slider");
            slider.setDoubleValue(1800.0);
            send(slider);
        });
        assert_eq!(changes, [PreferencesChange::SetHudDuration(1800)]);
    }

    fn test_notice_sends_the_action(session: &Session) {
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-button-test-notification", click);
        assert_eq!(changes, [PreferencesChange::TestNotification]);
    }

    fn notification_settings_sends_the_action(session: &Session) {
        use tessera_ui::preferences::PreferencesChange;
        let changes = action(session, "ui-button-open-notification-settings", click);
        assert_eq!(changes, [PreferencesChange::OpenNotificationSettings]);
    }

    /// The four rows of the overlay channel are the chosen channel's own: the system
    /// channel hides them, and the overlay channel shows them again in place with the
    /// values they hold.
    fn the_hud_rows_follow_the_notice_style(adapter: &Session) {
        use tessera_settings::NotificationStyle;
        use tessera_ui::preferences::PreferencesChange;
        use tessera_ui::view_model::notification_style_message_id_on;

        adapter.switch_to("en");
        adapter.state.overlay.set(true);
        adapter.state.window_count.set(false);
        let window = present(adapter, SectionId::Application);
        settle(&window);
        let localizer = adapter.localizer();
        let content = window.contentView().expect("the window has content");
        let frame = |view: &NSView| {
            let at = view.convertRect_toView(view.bounds(), None);
            (at.origin.x, at.origin.y, at.size.width, at.size.height)
        };
        let named = |name: &str| {
            let mut named = Vec::new();
            find_all(
                &content,
                &|view: &NSView| text_of(view.accessibilityLabel()) == name,
                &mut named,
            );
            named
        };
        let mut rows = Vec::new();
        for id in [
            "ui-label-enables-layout-hud",
            "ui-label-enables-layout-hud-on-space-change",
            "ui-label-enables-window-count-hud",
        ] {
            let name = localizer.text(id);
            let switch = named(&name)
                .into_iter()
                .find_map(|view| view.downcast::<NSSwitch>().ok())
                .unwrap_or_else(|| panic!("the overlay channel shows the switch \"{name}\""));
            rows.push((name, switch));
        }
        let duration = format!(
            "{} ({})",
            localizer.text("ui-label-hud-duration"),
            localizer.text("ui-unit-milliseconds")
        );
        let knob = named(&duration)
            .into_iter()
            .find_map(|view| view.downcast::<NSSlider>().ok())
            .unwrap_or_else(|| panic!("the overlay channel shows the slider \"{duration}\""));
        // What the session holds stands in the rows before they are hidden: the count is
        // off and the stored duration is in the slider.
        assert_eq!(
            rows[2].1.state(),
            0,
            "the saved window count is off, and the switch shows it"
        );
        let saved_knob = knob.doubleValue();
        let before: Vec<_> = rows.iter().map(|(_, switch)| frame(switch)).collect();
        let before_knob = frame(&knob);
        let general = &model(&adapter.state).general;
        let title = |style: NotificationStyle| {
            notification_style_message_id_on(style, general.terms, general.notice_style_label)
                .text(&localizer)
        };
        let radio = |name: &str| {
            find(&content, &|view: &NSView| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == name)
            })
            .unwrap_or_else(|| panic!("the page offers the radio \"{name}\""))
        };

        click(&radio(&title(NotificationStyle::System)));
        settle(&window);
        for (name, _) in &rows {
            assert!(
                named(name).is_empty(),
                "the system channel takes away the row \"{name}\""
            );
        }
        assert!(
            named(&duration).is_empty(),
            "the system channel takes away the row \"{duration}\""
        );
        click(&radio(&title(NotificationStyle::Hud)));
        settle(&window);
        for ((name, expected), position) in rows.iter().zip(before) {
            let back = named(name)
                .into_iter()
                .find_map(|view| view.downcast::<NSSwitch>().ok())
                .unwrap_or_else(|| panic!("the overlay channel shows \"{name}\" again"));
            assert_eq!(
                back.state(),
                expected.state(),
                "the row \"{name}\" comes back with the state it had"
            );
            let at = frame(&back);
            for (now, was) in [at.0, at.1, at.2, at.3]
                .iter()
                .zip([position.0, position.1, position.2, position.3])
            {
                assert!(
                    (now - was).abs() < 0.5,
                    "the row \"{name}\" comes back where it stood: {at:?} against {position:?}"
                );
            }
        }
        let back = named(&duration)
            .into_iter()
            .find_map(|view| view.downcast::<NSSlider>().ok())
            .unwrap_or_else(|| panic!("the overlay channel shows \"{duration}\" again"));
        assert_eq!(
            back.doubleValue(),
            saved_knob,
            "the duration row keeps the value of the session while it is away"
        );
        let at = frame(&back);
        for (now, was) in [at.0, at.1, at.2, at.3].iter().zip([
            before_knob.0,
            before_knob.1,
            before_knob.2,
            before_knob.3,
        ]) {
            assert!(
                (now - was).abs() < 0.5,
                "the duration row comes back where it stood: {at:?} against {before_knob:?}"
            );
        }
        assert_eq!(
            adapter.state.reported.borrow().last().cloned(),
            Some(PreferencesChange::SetNotificationStyle(
                NotificationStyle::Hud
            )),
            "the last thing the page sends is the style the reader picked back"
        );
        window.close();
    }

    /// A pop-up in a row with a description is as wide as its content: the title column
    /// takes the room the row has left, as the prototype's rows do.
    fn the_described_row_popups_keep_their_own_width(adapter: &Session) {
        use objc2_app_kit::NSPopUpButton;
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Application);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let mut popups = Vec::new();
        find_all(
            &content,
            &|view: &NSView| view.downcast_ref::<NSPopUpButton>().is_some(),
            &mut popups,
        );
        assert!(popups.len() >= 2, "Language and Theme are pop-ups");
        for popup in &popups {
            let (width, own) = (popup.frame().size.width, popup.fittingSize().width);
            assert!(
                width <= own + 1.0,
                "the pop-up \"{}\" is {width} wide, its content {own}",
                text_of(popup.accessibilityLabel())
            );
        }
        window.close();
    }

    pub fn main() {
        let cases: [Case; 14] = [
            (
                "the_described_row_popups_keep_their_own_width",
                the_described_row_popups_keep_their_own_width,
            ),
            ("language_sends_the_choice", language_sends_the_choice),
            ("theme_sends_the_choice", theme_sends_the_choice),
            (
                "theme_changes_application_appearance_live",
                theme_changes_application_appearance_live,
            ),
            (
                "autostart_is_on_by_default_and_the_switch_turns_it_off",
                autostart_is_on_by_default_and_the_switch_turns_it_off,
            ),
            ("icon_sends_the_switch", icon_sends_the_switch),
            ("duration_sends_the_value", duration_sends_the_value),
            ("test_notice_sends_the_action", test_notice_sends_the_action),
            (
                "notification_settings_sends_the_action",
                notification_settings_sends_the_action,
            ),
            (
                "the_application_page_realized_from_the_tree_follows_its_switch",
                the_application_page_realized_from_the_tree_follows_its_switch,
            ),
            (
                "the_application_page_draws_no_notice_sample",
                the_application_page_draws_no_notice_sample,
            ),
            (
                "the_notices_group_holds_the_radios_and_the_test",
                the_notices_group_holds_the_radios_and_the_test,
            ),
            (
                "the_duration_row_has_a_150_point_slider_and_its_unit",
                the_duration_row_has_a_150_point_slider_and_its_unit,
            ),
            (
                "the_hud_rows_follow_the_notice_style",
                the_hud_rows_follow_the_notice_style,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
