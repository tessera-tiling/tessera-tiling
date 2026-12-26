// SPDX-License-Identifier: GPL-3.0-or-later
//! A control of Preferences shows the value the session holds: also after a refusal, an undo and
//! a change of the language, when that value is the one the control had before.

use crate::support;
use crate::support::fixtures::{CONTROL, OpenWindow, Probe, change_language};
use tessera_settings::NotificationStyle;
use tessera_ui::SectionId;
use tessera_ui::preferences::{OVERFLOW_POLICY_OPTIONS, PreferencesChange};

const REFUSED: Option<&str> = Some("not today");
const KEY_Z: i32 = 0x5a;

/// Which options of the notice channel are marked: "On screen", "System".
fn channel(open: &OpenWindow) -> [String; 2] {
    let row = open.row("application.notification-style");
    [0, 1].map(|option| open.text(&format!("{row}-option-{option}"), "checked"))
}

fn pick_on_screen(open: &OpenWindow) {
    open.show(SectionId::Application);
    assert_eq!(channel(open), ["false", "true"], "System is the default");
    let row = open.row("application.notification-style");
    assert!(open.root.emit(&format!("{row}-option-0"), "toggle"));
    support::settle();
    assert_eq!(
        open.sent(),
        [PreferencesChange::SetNotificationStyle(
            NotificationStyle::Hud
        )]
    );
}

crate::support::qt_tests! {
    fn a_refused_radio_button_leaves_the_earlier_one_marked() {
        let open = OpenWindow::builder().refuse(REFUSED).open();
        pick_on_screen(&open);
        assert_eq!(channel(&open), ["false", "true"]);
    }

    fn an_undone_radio_button_leaves_the_earlier_one_marked() {
        let open = OpenWindow::builder()
            .follow(|model, change| {
                if let PreferencesChange::SetNotificationStyle(style) = change {
                    model.general.notification_style = *style;
                }
            })
            .open();
        pick_on_screen(&open);
        assert_eq!(channel(&open), ["true", "false"]);

        assert!(open.root.emit("sections", "forceActiveFocus"));
        support::settle();
        assert!(open.root.press_key("", KEY_Z, CONTROL, "z"));
        assert!(support::until(|| open.sent().len() == 2), "Ctrl+Z sent nothing");
        support::settle();
        assert_eq!(channel(&open), ["false", "true"]);
    }

    /// The second refusal gives the page the same words again, so nothing on it changes.
    fn a_switch_of_layouts_refused_twice_shows_its_earlier_value() {
        let open = OpenWindow::builder().refuse(REFUSED).open();
        open.show(SectionId::Layouts);
        let switch = open.row("layouts.new-windows-to-main");
        let earlier = open.text(&switch, "checked");
        for time in 1..=2 {
            let wanted = (earlier != "true").to_string();
            assert!(open.root.set_text(&switch, "checked", &wanted));
            assert!(open.root.emit(&switch, "toggled"));
            support::settle();
            assert_eq!(open.sent().len(), time);
            assert_eq!(open.text(&switch, "checked"), earlier, "refusal {time}");
        }
    }

    fn a_list_of_layouts_refused_twice_shows_its_earlier_choice() {
        let open = OpenWindow::builder().refuse(REFUSED).open();
        open.show(SectionId::Layouts);
        let list = format!("{}-box", open.row("layouts.overflow-policy"));
        assert_eq!(open.text(&list, "currentIndex"), "0", "the first policy is the default");
        for time in 1..=2 {
            assert!(open.root.set_text(&list, "currentIndex", "2"));
            assert!(open.root.emit_int(&list, "activated", 2));
            support::settle();
            assert_eq!(open.sent().len(), time);
            assert_eq!(open.text(&list, "currentIndex"), "0", "refusal {time}");
        }
    }

    fn a_change_of_the_language_keeps_the_choice_of_a_list() {
        let open = OpenWindow::builder()
            .edit(|model| model.general.overflow_policy = OVERFLOW_POLICY_OPTIONS[2])
            .open();
        open.show(SectionId::Layouts);
        let list = format!("{}-box", open.row("layouts.overflow-policy"));
        let english = open.text(&list, "displayText");
        assert_eq!(open.text(&list, "currentIndex"), "2");

        let model = open.held.borrow().clone();
        change_language(&open.services, &model, "pt-BR");

        assert!(
            support::until(|| open.text(&list, "displayText") != english),
            "the list still speaks English"
        );
        assert_eq!(open.text(&list, "currentIndex"), "2");
    }
}
