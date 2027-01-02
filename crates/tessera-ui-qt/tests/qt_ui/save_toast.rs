// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the Preferences window as the QML draws them: after a save the toast shows the
//! text of the tree's Toast node, and after a refused one the failure band shows the lines and
//! the action of the tree's Banner node, and its Retry sends the change to the session once.
//! Each is read in `en` and in `pt-BR`: a word fixed in `Toast.qml` or in the window could not
//! be both. Qt wants the process's main thread, so this is a plain `main` over one table of
//! tests, like the other Qt tests; they run in the `qt_ui` binary.

#[cfg(all(target_os = "linux", tessera_qt_available))]
pub mod saves {
    use crate::support;
    use crate::support::fixtures::{OpenWindow, Probe};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{ArrangementChoice, PreferencesChange};
    use tessera_ui::toolkit::component::{Level, NodeKind};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::view_model::UiModel;
    use tessera_ui::{ChangeFailure, SectionId};

    const LOCALES: [&str; 2] = ["en", "pt-BR"];
    const SWITCH: &str = "general.focus-follows-mouse";

    /// Flips the switch of the Mouse page, which sends one change to the session.
    fn flip(open: &OpenWindow) {
        open.show(SectionId::Mouse);
        let name = open.row(SWITCH);
        let target = open.text(&name, "checked") != "true";
        assert!(open.root.set_text(&name, "checked", &target.to_string()));
        assert!(open.root.emit(&name, "toggled"));
        support::settle();
    }

    /// What a retry told the reader, in the language of the window.
    fn said(open: &OpenWindow) -> Option<String> {
        let app = open.app();
        let words = app.localizer();
        let controller = app.controller();
        controller
            .notices()
            .announcement()
            .map(|text| text.resolve(&words))
    }

    fn changed_mouse_setting() -> OpenWindow {
        let open = OpenWindow::builder()
            .edit(|model| model.mouse.focus_follows_mouse = false)
            .follow(|model, change| {
                if let PreferencesChange::SetFocusFollowsMouse(enabled) = change {
                    model.mouse.focus_follows_mouse = *enabled;
                }
            })
            .open();
        flip(&open);
        assert!(support::until(
            || open.text("toast-undo", "visible") == "true"
        ));
        assert_eq!(open.sent(), [PreferencesChange::SetFocusFollowsMouse(true)]);
        open
    }

    fn check_icons() {
        use crate::support::fixtures::{PinnedScheme, QmlProbe};
        let probe = QmlProbe::write_file(
            "NoticeInk.qml",
            r#"import QtQuick
 import QtQuick.Controls as Controls
 import org.kde.kirigami as K
 Controls.ApplicationWindow {
 width: 500; height: 480; visible: true
 Column {
 width: parent.width
 K.InlineMessage { objectName: "layout-suggestion"; width: parent.width; visible: true; type: K.MessageType.Information; text: "Use wide layout" }
 K.InlineMessage { objectName: "warning"; width: parent.width; visible: true; type: K.MessageType.Warning; text: "Warning" }
 K.InlineMessage { objectName: "information"; width: parent.width; visible: true; type: K.MessageType.Information; text: "Information" }
 K.InlineMessage { objectName: "save-failed"; width: parent.width; visible: true; type: K.MessageType.Error; text: "Disk full" }
 }
 }"#,
        );
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let open = OpenWindow::builder().open_at(&probe.url);
            support::settle();
            for name in ["layout-suggestion", "warning", "information", "save-failed"] {
                let ratio = open.root.notice_contrast(name);
                assert!(ratio >= 3.0, "{name} dark={dark}: {ratio}");
            }
        }
    }
    fn check_announcements() {
        use tessera_ui_qt::platform::shim::{self, Politeness};
        struct Recording;
        impl Drop for Recording {
            fn drop(&mut self) {
                shim::record_announcements(false);
            }
        }
        let open = OpenWindow::builder()
            .edit(|model| model.stopped = true)
            .judge(|_, before| {
                Err(ChangeFailure::NotSaved {
                    message: if before < 2 {
                        "Disk full"
                    } else {
                        "Volume read only"
                    }
                    .to_owned(),
                    detail: String::new(),
                })
            })
            .open();
        shim::record_announcements(true);
        let _recording = Recording;
        for reason in ["Disk full", "Disk full", "Volume read only"] {
            flip(&open);
            let failure = open.text("feedback-1", "text");
            assert_eq!(failure.matches(reason).count(), 1);
            assert_eq!(open.text("feedback-1-retry", "visible"), "true");
            assert_ne!(
                open.root.text_of("feedback-1-second", "visible").as_deref(),
                Some("true")
            );
            let heard = shim::take_announcements();
            assert_eq!(heard.len(), 1, "{heard:?}");
            assert_eq!(heard[0].0, Politeness::Assertive);
            assert_eq!(heard[0].1, failure.replace('\n', " "));
            open.app()
                .post(tessera_ui::preferences::window_controller::WindowInput::ModelChanged);
            assert!(open.root.grab_stats().is_some());
            support::settle();
            assert!(shim::take_announcements().is_empty());
        }
    }

    support::qt_tests! {
        fn painted_notice_icons_in_both_schemes() {
            check_icons();
        }

        fn changed_failure_announces_once_per_reason() {
            check_announcements();
        }

        fn a_window_notice_press_restores_the_confirmed_switch() {
            let open = changed_mouse_setting();
            assert!(open.root.emit("toast-undo", "forceActiveFocus"));
            assert!(support::until(|| open.text("toast", "held") == "true"));
            assert!(open.root.emit("toast-undo", "clicked"));
            assert!(support::until(|| open.sent().len() == 2));
            assert_eq!(open.sent()[1], PreferencesChange::SetFocusFollowsMouse(false));
        }

        fn undo_stays_in_empty_and_filled_search_then_reaches_the_sidebar() {
            const CONTROL: i32 = 0x0400_0000;
            let open = changed_mouse_setting();
            for value in ["", "mouse"] {
                assert!(open.root.set_text("search", "text", value));
                assert!(open.root.emit("search", "forceActiveFocus"));
                support::settle();
                assert_eq!(open.text("search", "activeFocus"), "true");
                assert_eq!(open.text("undo-shortcut", "enabled"), "false");
                assert!(open.root.press_key("", 0x5a, CONTROL, "z"));
                support::settle();
                assert_eq!(open.sent().len(), 1, "search {value:?}");
            }
            assert!(open.root.set_text("search", "text", ""));
            assert!(open.root.emit("sections", "forceActiveFocus"));
            support::settle();
            assert_eq!(open.text("undo-shortcut", "enabled"), "true");
            assert!(open.root.press_key("", 0x5a, CONTROL, "z"));
            assert!(support::until(|| open.sent().len() == 2));
            assert_eq!(open.sent()[1], PreferencesChange::SetFocusFollowsMouse(false));
        }

        fn a_save_floats_the_toast_the_tree_gives() {
            let mut shown = Vec::new();
            for locale in LOCALES {
                let localizer = Localizer::with_locale(locale);
                let open = OpenWindow::builder().locale(locale).open();
                assert_eq!(open.text("toast", "visible"), "false", "{locale}: nothing saved yet");
                flip(&open);
                assert!(
                    support::until(|| open.text("toast", "visible") == "true"),
                    "{locale}: the saved edit never floated its notice"
                );

                let node = open.app().controller().notices().toast().expect("the tree has the toast");
                assert_eq!(node.kind, NodeKind::Toast);
                assert_eq!(node.level, Level::Info);
                let tree_text = node
                    .text
                    .expect("the toast node carries its text")
                    .resolve(&localizer);
                assert_eq!(open.text("toast-message", "text"), tree_text, "{locale}");
                assert_eq!(tree_text, localizer.text("ui-feedback-retry-saved"), "{locale}");
                assert_eq!(open.text("toast", "error"), "false", "{locale}");
                shown.push(tree_text);
            }
            assert_ne!(shown[0], shown[1], "the text follows the language");
        }

        fn the_per_monitor_switch_sends_its_change_and_floats_the_toast() {
            let open = OpenWindow::builder()
                .edit(|model| {
                    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
                    model.per_workspace_layouts = false;
                })
                .open();
            open.show(SectionId::Layouts);
            let switch = "layouts-switch-session.arrangement";
            assert!(open.root.set_text(switch, "checked", "true"));
            assert!(open.root.emit(switch, "toggled"));
            support::settle();
            assert_eq!(
                open.sent(),
                [PreferencesChange::SetArrangement(ArrangementChoice::IndependentPerOutput)]
            );
            assert!(
                support::until(|| open.text("toast", "visible") == "true"),
                "the per-monitor switch never floated Saved."
            );
        }

        fn adjust_each_side_sends_its_change_and_floats_the_toast() {
            let base = UiModel::for_locale("en").preferences.general.screen_padding;
            let open = OpenWindow::builder()
                .edit(move |model| model.general.screen_padding.top = base.top + 4)
                .open();
            open.show(SectionId::Spacing);
            let switch = "settings-row-spacing.padding-sides";
            assert_eq!(open.text(switch, "checked"), "true", "the sides start apart");
            assert!(open.root.set_text(switch, "checked", "false"));
            assert!(open.root.emit(switch, "toggled"));
            support::settle();
            assert_eq!(open.sent(), [PreferencesChange::SetPadding(base.top + 4)]);
            assert!(
                support::until(|| open.text("toast", "visible") == "true"),
                "adjust each side never floated Saved."
            );
        }

        fn the_toast_floats_the_core_gap_above_the_window_foot() {
            let probe = tessera_ui_test_support::test_support::DRAWN_PROBE;
            let open = OpenWindow::builder().drawn(probe).open();
            flip(&open);
            assert!(
                support::until(|| open.text("toast", "visible") == "true"),
                "the saved edit never floated its notice"
            );
            assert_ne!(probe.toast.edge_gap, DrawnValues::DEFAULT.toast.edge_gap);
            let foot = open.number("toast", "parent.height");
            let bottom = open.number("toast", "y") + open.number("toast", "height");
            assert_eq!(foot - bottom, f64::from(probe.toast.edge_gap));
        }

        fn the_toast_leaves_the_tree_when_its_timer_ends() {
            let open = OpenWindow::builder().open();
            flip(&open);
            assert!(
                support::until(|| open.text("toast", "visible") == "true"),
                "the saved edit never floated its notice"
            );
            assert!(open.app().controller().notices().toast().is_some(), "the tree holds the floating toast");

            // The core times the toast (five seconds): the window hides it when that timer ends.
            assert!(
                support::until(|| open.text("toast", "visible") == "false"),
                "the timer closes the toast"
            );
            assert!(
                open.app().controller().notices().toast().is_none(),
                "the closed toast left the notices of the tree"
            );
        }

        fn a_refused_save_shows_the_band_and_retry_reaches_the_state_once() {
            for locale in LOCALES {
                let localizer = Localizer::with_locale(locale);
                let message = localizer.text("ui-feedback-not-saved");
                let open = OpenWindow::builder()
                    .locale(locale)
                    .judge(move |_, _| {
                        Err(ChangeFailure::NotSaved {
                            message: message.clone(),
                            detail: "disk full".to_owned(),
                        })
                    })
                    .open();
                open.show(SectionId::Mouse);
                assert_eq!(open.text("feedback", "visible"), "false", "{locale}");
                flip(&open);

                let app = open.app();
                let band = app.controller().notices().band().expect("the tree has the failure band");
                assert_eq!(band.kind, NodeKind::Banner);
                assert_eq!(band.level, Level::Failure);
                assert_eq!(open.text("feedback", "visible"), "true", "{locale}");
                assert_eq!(open.text("feedback", "text"), app.feedback().bands[0].text, "{locale}");
                assert!(
                    open.text("feedback", "text").contains(&localizer.text("ui-feedback-not-saved")),
                    "{locale}: the band says what the session said"
                );
                assert_eq!(
                    open.text("feedback-retry", "text"),
                    app.feedback().bands[0].buttons[0].label,
                    "{locale}"
                );
                assert_eq!(
                    open.text("feedback-retry", "text"),
                    localizer.text("ui-feedback-retry"),
                    "{locale}"
                );
                // The failure floats once, in red, with the text of its toast node.
                assert_eq!(open.text("toast", "error"), "true", "{locale}");
                assert_eq!(
                    open.text("toast-message", "text"),
                    app.controller().notices().toast()
                        .and_then(|node| node.text)
                        .expect("the failure toast carries its text")
                        .resolve(&localizer),
                    "{locale}"
                );

                let before = open.sent.borrow().len();
                assert!(open.root.emit("feedback-retry", "clicked"));
                support::settle();
                assert_eq!(open.sent.borrow().len(), before + 1, "{locale}: Retry reaches the state once");
            }
        }
        fn a_retry_says_what_it_did_even_when_the_band_reads_the_same() {
            let localizer = Localizer::with_locale("en");
            let message = localizer.text("ui-feedback-not-saved");
            let failed = localizer.text("ui-feedback-retry-failed");
            let saved = localizer.text("ui-feedback-retry-saved");
            // The session refuses the first two answers (the edit, then its retry) with the
            // same message and takes the third: `judge` counts how many came before.
            let open = OpenWindow::builder()
                .judge(move |_, before| {
                    if before < 2 {
                        Err(ChangeFailure::NotSaved {
                            message: message.clone(),
                            detail: "disk full".to_owned(),
                        })
                    } else {
                        Ok(())
                    }
                })
                .open();
            flip(&open);

            let app = open.app();
            let band = open.text("feedback", "text");
            let toast = open.text("toast-message", "text");
            let sent = open.sent.borrow().len();

            assert!(open.root.emit("feedback-retry", "clicked"));
            support::settle();
            assert_eq!(
                open.sent.borrow().len(),
                sent + 1,
                "Retry reaches the state once"
            );
            assert_eq!(
                said(&open).as_deref(),
                Some(failed.as_str()),
                "a retry that fails again says so"
            );
            assert_eq!(open.text("feedback", "text"), band, "the band reads the same");
            assert_eq!(
                open.text("toast-message", "text"),
                toast,
                "the same message floats no new toast"
            );

            assert!(open.root.emit("feedback-retry", "clicked"));
            support::settle();
            assert_eq!(
                said(&open).as_deref(),
                Some(saved.as_str()),
                "a retry that saves says so"
            );
            assert!(app.controller().notices().band().is_none(), "the saved retry takes the band away");
            assert_eq!(open.text("feedback", "visible"), "false");
        }

    }
}
