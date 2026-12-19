// SPDX-License-Identifier: GPL-3.0-or-later
//! A new value changes only its own row. The reader moves a switch, a radio, a pop-up or a
//! number knob on a settings page of the preferences window. The native control of that row
//! stays the same object and shows the new value. Every other row of the page keeps its own
//! native control and its value: the page is not built again.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's own preferences action, then made fully
//! transparent and click-through before the run loop can draw it. Needs a macOS session with a
//! window server. A name on the command line runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSButton, NSControl, NSPopUpButton, NSSlider, NSSwitch,
        NSView, NSWindow,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::settings_state::SettingsState;
    use tessera_ui::preferences::{Margins, OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::profile::AppKitProfile;

    use crate::common::{settle, spin_for};
    use crate::new_pages::{Case, Session, model, present, run, shows_text, text_of};

    /// Makes the session of `session` hold the values the page sends, as the application does:
    /// the page reads its value back from the session after each change.
    fn holding(session: &Session) -> Rc<RefCell<PreferencesModel>> {
        let held = Rc::new(RefCell::new(model(&session.state)));
        let read = Rc::clone(&held);
        let write = Rc::clone(&held);
        session.configure_preferences(
            held.borrow().clone(),
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(move |change: PreferencesChange| {
                let mut model = write.borrow_mut();
                match change {
                    PreferencesChange::SetFocusFollowsMouse(on) => {
                        model.mouse.focus_follows_mouse = on;
                    }
                    PreferencesChange::SetNotificationStyle(style) => {
                        model.general.notification_style = style;
                    }
                    PreferencesChange::SetPadding(all) => {
                        model.general.screen_padding = Margins {
                            top: all,
                            right: all,
                            bottom: all,
                            left: all,
                        };
                    }
                    PreferencesChange::SetLanguage(tag) => {
                        // The application saves the language and speaks it from then on.
                        model.locale = Localizer::with_locale(tag.unwrap_or(model.locale)).locale();
                        model.general.language = tag;
                    }
                    _ => {}
                }
                Ok(())
            }),
        );
        held
    }

    /// The identifiers the native controls of the page `section` carry: the key of each row the
    /// core declares, and the one of the box beside a number knob.
    fn row_keys(
        model: &PreferencesModel,
        session: &Session,
        section: SectionId,
    ) -> BTreeSet<String> {
        let model = model.clone();
        let state = SettingsState::<AppKitProfile>::new(
            NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            section,
            Rc::new(session.localizer()),
            Box::new(move || {
                let mut ui = UiModel::for_locale(model.locale);
                ui.preferences = model.clone();
                PreferencesDraft::from_model(ui)
            }),
        )
        .expect("the settings page builds");
        state
            .tree()
            .nodes()
            .filter_map(|node| node.id.key("row"))
            .flat_map(|key| [key.to_owned(), format!("{key}.value")])
            .collect()
    }

    /// One native row control: its identifier and the object.
    type Row = (String, Retained<NSView>);

    /// Every native control under `view` named with one of `keys`, hidden ones too, in view
    /// order.
    fn rows(view: &NSView, keys: &BTreeSet<String>, out: &mut Vec<Row>) {
        let id = text_of(view.accessibilityIdentifier());
        if keys.contains(&id) {
            out.push((id, view.retain()));
        }
        for child in view.subviews() {
            rows(&child, keys, out);
        }
    }

    fn page_rows(window: &NSWindow, keys: &BTreeSet<String>) -> Vec<Row> {
        let mut out = Vec::new();
        rows(
            &window.contentView().expect("the window has content"),
            keys,
            &mut out,
        );
        out
    }

    /// The value a row control shows.
    fn shown(view: &NSView) -> String {
        if let Some(switch) = view.downcast_ref::<NSSwitch>() {
            return switch.state().to_string();
        }
        if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
            return popup.indexOfSelectedItem().to_string();
        }
        if let Some(slider) = view.downcast_ref::<NSSlider>() {
            return slider.doubleValue().to_string();
        }
        if let Some(button) = view.downcast_ref::<NSButton>() {
            return button.state().to_string();
        }
        view.downcast_ref::<NSControl>()
            .map(|control| control.stringValue().to_string())
            .unwrap_or_default()
    }

    /// Sends the action of `control` to its target, as AppKit does when the reader uses it.
    fn send(control: &NSControl) {
        let action = control.action().expect("the control has an action");
        // SAFETY: the action and target are the ones the page wired to its control.
        assert!(unsafe { control.sendAction_to(Some(action), control.target().as_deref()) });
    }

    /// Gives the control a new value as the reader would.
    fn flip_switch(view: &NSView) {
        let switch = view.downcast_ref::<NSSwitch>().expect("a switch");
        switch.setState(1 - switch.state());
        send(switch);
    }

    fn choose_radio(view: &NSView) {
        let radio = view.downcast_ref::<NSButton>().expect("a radio");
        radio.setState(1);
        send(radio);
    }

    fn choose_next(view: &NSView) {
        let popup = view.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        assert!(
            popup.numberOfItems() > 5,
            "a pop-up lists more than the radios would"
        );
        popup.selectItemAtIndex((popup.indexOfSelectedItem() + 1) % popup.numberOfItems());
        send(popup);
    }

    fn move_knob(view: &NSView) {
        let knob = view.downcast_ref::<NSSlider>().expect("a knob");
        let value = knob.doubleValue();
        knob.setDoubleValue(if value < knob.maxValue() {
            value + 1.0
        } else {
            value - 1.0
        });
        send(knob);
    }

    /// Opens `section`, gives the control of the row `row` that `pick` chooses a new value
    /// through `change`, and checks that only that row followed.
    fn only_the_row_changes(
        session: &Session,
        section: SectionId,
        row: &str,
        pick: fn(&NSView) -> bool,
        change: fn(&NSView),
    ) {
        let held = holding(session);
        let keys = row_keys(&held.borrow(), session, section);
        let window = present(session, section);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let before = page_rows(&window, &keys);
        let at = before
            .iter()
            .position(|(id, view)| id == row && pick(view))
            .unwrap_or_else(|| panic!("{section:?} has no {row} control to change"));
        let target = before[at].1.clone();
        let box_id = format!("{row}.value");
        let of_row = |id: &str| id == row || id == box_id;
        let values: Vec<String> = before.iter().map(|(_, view)| shown(view)).collect();

        change(&target);
        settle(&window);
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let on_screen: Vec<_> = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|open| open.isVisible())
            .collect();
        assert!(
            on_screen.len() == 1 && on_screen[0] == window,
            "{row}: the window on screen is the one opened, not a new one: {on_screen:?}"
        );

        let after = page_rows(&window, &keys);
        let ptrs = |rows: &[Row]| -> Vec<(String, *const NSView)> {
            rows.iter()
                .map(|(id, view)| (id.clone(), Retained::as_ptr(view)))
                .collect()
        };
        assert!(
            window.contentView().is_some_and(|now| now == content),
            "{row}: the window content was built again"
        );
        assert_eq!(
            ptrs(&after),
            ptrs(&before),
            "{row}: every row keeps its native control"
        );
        let (old, new) = (values[at].clone(), shown(&target));
        assert_ne!(new, old, "{row}: the control shows the new value");
        for (index, (id, view)) in after.iter().enumerate() {
            if of_row(id) {
                if id == &box_id {
                    assert_ne!(
                        shown(view),
                        values[index],
                        "{row}: the box follows the knob"
                    );
                }
                continue;
            }
            assert_eq!(shown(view), values[index], "{row}: row {id} kept its value");
        }
        println!("{row} on {section:?}: {old} -> {new}");
        window.close();
    }

    fn a_switch_updates_its_row_alone(session: &Session) {
        only_the_row_changes(
            session,
            SectionId::Mouse,
            "general.focus-follows-mouse",
            |view| view.downcast_ref::<NSSwitch>().is_some(),
            flip_switch,
        );
    }

    fn a_radio_updates_its_row_alone(session: &Session) {
        only_the_row_changes(
            session,
            SectionId::Application,
            "application.notification-style",
            |view| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|radio| radio.state() == 0)
            },
            choose_radio,
        );
    }

    fn a_popup_updates_its_row_alone(session: &Session) {
        only_the_row_changes(
            session,
            SectionId::Application,
            "application.language",
            |view| view.downcast_ref::<NSPopUpButton>().is_some(),
            choose_next,
        );
    }

    fn a_number_updates_its_row_alone(session: &Session) {
        only_the_row_changes(
            session,
            SectionId::Spacing,
            "tiling.padding",
            |view| view.downcast_ref::<NSSlider>().is_some(),
            move_knob,
        );
    }

    /// Choosing Portuguese words the window in Portuguese and builds nothing again: the same
    /// window, the same content view and the same row objects, with the sidebar in the new
    /// language.
    fn a_language_words_the_window_in_place(session: &Session) {
        let held = holding(session);
        let keys = row_keys(&held.borrow(), session, SectionId::Application);
        let window = present(session, SectionId::Application);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let (english, portuguese) = (
            Localizer::with_locale("en"),
            Localizer::with_locale("pt-BR"),
        );
        let group = |words: &Localizer| words.text("ui-nav-label-general");
        assert!(
            shows_text(&content, &group(&english)),
            "the sidebar starts in English"
        );
        let before = page_rows(&window, &keys);
        let (_, language) = before
            .iter()
            .find(|(id, view)| {
                id == "application.language" && view.downcast_ref::<NSPopUpButton>().is_some()
            })
            .expect("the Application page has the language pop-up");
        let popup = language.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        let name = portuguese.text("language-name");
        let index = (0..popup.numberOfItems())
            .find(|&index| {
                popup
                    .itemTitleAtIndex(index)
                    .to_string()
                    .eq_ignore_ascii_case(&name)
            })
            .unwrap_or_else(|| panic!("the language pop-up lists {name}"));
        popup.selectItemAtIndex(index);
        send(popup);
        settle(&window);

        assert_eq!(
            held.borrow().locale,
            "pt-BR",
            "the session speaks Portuguese"
        );
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let on_screen: Vec<_> = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|open| open.isVisible())
            .collect();
        assert!(
            on_screen.len() == 1 && on_screen[0] == window,
            "the window on screen is the one opened, not a new one: {on_screen:?}"
        );
        assert!(
            window.contentView().is_some_and(|now| now == content),
            "the window content was built again"
        );
        let after = page_rows(&window, &keys);
        let ptrs = |rows: &[Row]| -> Vec<(String, *const NSView)> {
            rows.iter()
                .map(|(id, view)| (id.clone(), Retained::as_ptr(view)))
                .collect()
        };
        assert_eq!(
            ptrs(&after),
            ptrs(&before),
            "every row keeps its native control"
        );
        assert!(
            shows_text(&content, &group(&portuguese)),
            "the sidebar is in Portuguese"
        );
        assert!(
            !shows_text(&content, &group(&english)),
            "no English sidebar text is left"
        );
        window.close();
    }

    /// Longest the run loop may go without the window's timer reading the model: only a timer
    /// that is gone (or a window that is not visible) is silent this long.
    const TIMER_SILENT: Duration = Duration::from_secs(30);

    /// Runs the run loop until the switch shows something other than `was`, or the timer has
    /// been silent for [`TIMER_SILENT`]; a slow machine delays the read, it never hides it.
    fn wait_for_flip(switch: &NSView, was: &str) -> String {
        let heard = Instant::now();
        loop {
            autoreleasepool(|_| spin_for(0.1));
            let now = shown(switch);
            if now != was || heard.elapsed() >= TIMER_SILENT {
                return now;
            }
        }
    }

    /// The shortcut toggles focus-follows-mouse at app level — the session's value, with no
    /// edit through the page (the save and the HUD are tested in `effects/tests.rs`) — and the
    /// open Mouse page follows live: the same switch shows the new value. Two paths, like the
    /// title-bar warning: the window's own 1 s run-loop timer, and the session-changed
    /// notification the app sends at once.
    fn the_shortcut_updates_the_open_mouse_page_live(session: &Session) {
        let held = holding(session);
        let keys = row_keys(&held.borrow(), session, SectionId::Mouse);
        let window = present(session, SectionId::Mouse);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let before = page_rows(&window, &keys);
        let at = before
            .iter()
            .position(|(id, view)| {
                id == "general.focus-follows-mouse" && view.downcast_ref::<NSSwitch>().is_some()
            })
            .expect("the Mouse page has the focus-follows-mouse switch");
        let (id, switch) = (before[at].0.clone(), before[at].1.clone());
        let ptrs = |rows: &[Row]| -> Vec<(String, *const NSView)> {
            rows.iter()
                .map(|(id, view)| (id.clone(), Retained::as_ptr(view)))
                .collect()
        };

        // The timer: nothing is sent to the window, which reads the model again while visible.
        let was = shown(&switch);
        held.borrow_mut().mouse.focus_follows_mouse = was == "0";
        let flipped = wait_for_flip(&switch, &was);
        assert_eq!(
            flipped,
            if was == "0" { "1" } else { "0" },
            "{id}: the open window's own timer shows the shortcut's toggle"
        );

        // The session-changed notification, read at once (no run-loop turn in between).
        let on = shown(&switch) == "0";
        held.borrow_mut().mouse.focus_follows_mouse = on;
        session.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        assert_eq!(
            shown(&switch),
            if on { "1" } else { "0" },
            "{id}: the session-changed notification shows the shortcut's toggle at once"
        );

        // The page was not built again: same content, the same row objects, switch included.
        assert!(
            window.contentView().is_some_and(|now| now == content),
            "{id}: the window content was built again"
        );
        assert_eq!(
            ptrs(&page_rows(&window, &keys)),
            ptrs(&before),
            "{id}: every row keeps its native control"
        );
        println!("{id}: the shortcut flips it live, {was} -> {flipped}");
        window.close();
    }

    /// A new accent in force (the reader turns "Follow the system color" off) updates every
    /// open settings page in place: each row control keeps its frame, at the trailing edge
    /// where the first build put it.
    fn an_accent_change_keeps_the_rows_in_place(session: &Session) {
        let held = holding(session);
        let frames = |rows: &[Row]| -> Vec<(String, String)> {
            rows.iter()
                .map(|(id, view)| {
                    let frame = view.convertRect_toView(view.bounds(), None);
                    (id.clone(), format!("{frame:?}"))
                })
                .collect()
        };
        let mut checked = 0;
        for section in SectionId::all().iter().copied() {
            let keys = row_keys(&held.borrow(), session, section);
            let window = present(session, section);
            settle(&window);
            let before = frames(&page_rows(&window, &keys));
            tessera_ui::plugin::notify_accent(Some([0xff, 0x80, 0x00]));
            session.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
            settle(&window);
            let after = frames(&page_rows(&window, &keys));
            tessera_ui::plugin::notify_accent(None);
            session.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
            window.close();
            assert_eq!(
                after, before,
                "{section:?}: every row control keeps its frame"
            );
            checked += before.len();
        }
        assert!(checked > 0, "the pages have row controls");
        println!("{checked} row controls kept their frames");
    }

    pub fn main() {
        let cases: [Case; 7] = [
            (
                "a_switch_updates_its_row_alone",
                a_switch_updates_its_row_alone,
            ),
            (
                "a_radio_updates_its_row_alone",
                a_radio_updates_its_row_alone,
            ),
            (
                "a_number_updates_its_row_alone",
                a_number_updates_its_row_alone,
            ),
            (
                "a_popup_updates_its_row_alone",
                a_popup_updates_its_row_alone,
            ),
            (
                "a_language_words_the_window_in_place",
                a_language_words_the_window_in_place,
            ),
            (
                "the_shortcut_updates_the_open_mouse_page_live",
                the_shortcut_updates_the_open_mouse_page_live,
            ),
            (
                "an_accent_change_keeps_the_rows_in_place",
                an_accent_change_keeps_the_rows_in_place,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
