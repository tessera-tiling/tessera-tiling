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

    support::qt_tests! {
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
                if node.children.is_empty() {assert_eq!(tree_text, localizer.text("ui-feedback-retry-saved"), "{locale}");} else { assert!(tree_text.contains("→"));assert_eq!(open.text("toast-undo","text"),localizer.text("ui-toast-undo")); }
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
                assert_eq!(open.text("feedback", "text"), app.feedback().text, "{locale}");
                assert!(
                    open.text("feedback", "text").contains(&localizer.text("ui-feedback-not-saved")),
                    "{locale}: the band says what the session said"
                );
                assert_eq!(
                    open.text("feedback-retry", "text"),
                    app.feedback().action,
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
                assert!(open.root.emit("feedback-retry", "triggered"));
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

            assert!(open.root.emit("feedback-retry", "triggered"));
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

            assert!(open.root.emit("feedback-retry", "triggered"));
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
