// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The "Saved." notice of the libadwaita look is the tree's toast realized as one `AdwToast` of
//! the window's `AdwToastOverlay`: it says the text the tree gives, in the language of the
//! window, and it goes when `tessera-ui`'s state expires it, not when libadwaita's own timer
//! does. A second save replaces the toast instead of queueing a second one behind it.
//!
//! Needs a display, never `:0`: `TESSERA_REQUIRE_ADWAITA=1 the all live session cargo test -p
//! tessera-ui-adwaita --test preferences_saved_toast`.

use crate::support;

/// Both guards of a libadwaita window test: the display profile, then the libadwaita look.
/// `false` means the test printed its UNRUN line and must return.
fn require_adwaita_display(test: &str) -> bool {
    support::test_env::require_profile(test, support::DISPLAY_PROFILES)
        && support::libadwaita_or_unrun(test)
}

use std::time::{Duration, Instant};

use gtk4::prelude::*;
use support::{OpenPreferences, adwaita_look, find_named, pump_for, wait_until_within};
use tessera_i18n::Localizer;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::SessionTerms;
use tessera_ui::preferences::pages::notices::TOAST_LIFETIME;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// How long past the state's lifetime the toast may stay while the main loop catches up.
const SLACK: Duration = Duration::from_millis(1500);

/// What the tree floats for a saved `change`, in `locale`: the state of `tessera-ui` decides.
fn trees_text(change: &PreferencesChange, locale: &str) -> String {
    let window = NodeId::root(Surface::Preferences);
    let mut state = NoticesState::new(window.clone(), window.child("content"), true, false);
    state.record(change, &Ok(()), SessionTerms::default());
    state
        .toast()
        .expect("a saved preference floats a toast")
        .text
        .expect("the toast says something")
        .resolve(&Localizer::with_locale(locale))
}

/// The labels that say `text` and are on screen: inside an `AdwToast`, and anywhere else.
fn shown(window: &gtk4::ApplicationWindow, text: &str) -> (usize, usize) {
    let (mut in_toast, mut elsewhere) = (0, 0);
    support::walk(window.upcast_ref(), &mut |widget| {
        let Some(label) = widget.downcast_ref::<gtk4::Label>() else {
            return;
        };
        if label.text() != text || !label.is_mapped() {
            return;
        }
        let toast = std::iter::successors(widget.parent(), |parent| parent.parent())
            .any(|parent| parent.type_().name() == "AdwToastWidget");
        if toast {
            in_toast += 1;
        } else {
            elsewhere += 1;
        }
    });
    (in_toast, elsewhere)
}

/// Flips the tray switch, an edit the session writes to the preferences.
fn save(open: &OpenPreferences) {
    tessera_ui_gtk_toolkit::preferences::show_section(
        &open.window,
        tessera_ui::SectionId::Application,
    );
    support::settle();
    let tray = find_named(open.window.upcast_ref(), "application.show-tray-icon")
        .expect("the window has the tray switch");
    tray.set_property("active", !tray.property::<bool>("active"));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_save_floats_one_adw_toast_with_the_trees_text_until_the_state_expires_it() {
    const TEST: &str = "a_save_floats_one_adw_toast_with_the_trees_text_until_the_state_expires_it";
    if !require_adwaita_display(TEST) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let look = adwaita_look();
        let english = trees_text(&PreferencesChange::SetHideMenuBarIcon(true), "en");
        for locale in ["en", "pt-BR"] {
            let open = OpenPreferences::builder(look.clone())
                .id(&format!("savedToast.one.{locale}"))
                .locale(locale)
                .open();
            save(&open);
            assert!(
                wait_until_within(Duration::from_secs(5), || !open.changes.borrow().is_empty()),
                "{locale}: the edit is reported"
            );
            let text = trees_text(&open.changes.borrow()[0], locale);
            if locale != "en" {
                assert_ne!(text, english, "{locale}: the tree words it in {locale}");
            }
            assert!(
                wait_until_within(Duration::from_secs(5), || shown(&open.window, &text).0 > 0),
                "{locale}: the save floats an AdwToast that says {text:?}"
            );
            let appeared = Instant::now();
            assert_eq!(
                shown(&open.window, &text),
                (1, 0),
                "{locale}: one AdwToast, and no other widget says {text:?}"
            );
            assert!(
                wait_until_within(TOAST_LIFETIME + SLACK, || shown(&open.window, &text).0 == 0),
                "{locale}: the toast is still on screen {SLACK:?} after the state's lifetime"
            );
            assert!(
                appeared.elapsed() + SLACK > TOAST_LIFETIME,
                "{locale}: the toast left before the state's lifetime"
            );
            pump_for(Duration::from_secs(1));
            assert_eq!(
                shown(&open.window, &text),
                (0, 0),
                "{locale}: a toast that ended does not come back from the overlay's queue"
            );
        }
    });
}

/// The state keeps one toast: the second save replaces the first and ends one lifetime after
/// itself. A toast that waited behind the first in libadwaita's queue would show for a lifetime
/// of its own after the first ended.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_second_save_replaces_the_toast_and_ends_one_lifetime_after_itself() {
    const TEST: &str = "a_second_save_replaces_the_toast_and_ends_one_lifetime_after_itself";
    if !require_adwaita_display(TEST) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("savedToast.replace")
            .open();
        save(&open);
        assert!(
            wait_until_within(Duration::from_secs(5), || !open.changes.borrow().is_empty()),
            "the first edit is reported"
        );
        let text = trees_text(&open.changes.borrow()[0], "en");
        assert!(
            wait_until_within(Duration::from_secs(5), || shown(&open.window, &text).0 > 0),
            "the first save floats the toast"
        );
        pump_for(Duration::from_secs(1));
        save(&open);
        let second = Instant::now();
        assert!(
            wait_until_within(Duration::from_secs(5), || open.changes.borrow().len() == 2),
            "the second edit is reported"
        );
        // The first toast leaves before the second one shows, so the empty overlay between them
        // says nothing: only the clock of the second save does.
        let deadline = TOAST_LIFETIME + SLACK;
        pump_for(deadline.saturating_sub(second.elapsed()));
        assert_eq!(
            shown(&open.window, &text).0,
            0,
            "the toast is still on screen {:?} after the second save, which the state expires \
             after {TOAST_LIFETIME:?}",
            second.elapsed()
        );
        // A queued second toast shows when the first one ends; the pause lets it come.
        pump_for(Duration::from_secs(1));
        assert_eq!(
            shown(&open.window, &text),
            (0, 0),
            "the second save queued a second toast behind the first"
        );
    });
}

// x11-bare is first in DISPLAY_PROFILES but this behavior needs a window manager.
fn window_manager_profiles() -> &'static [&'static str] {
    &support::DISPLAY_PROFILES[1..]
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_undo_toast_keeps_focus_on_a_mounted_control_and_tab_reaches_undo() {
    const TEST: &str = "an_undo_toast_keeps_focus_on_a_mounted_control_and_tab_reaches_undo";
    if !support::test_env::require_profile(TEST, window_manager_profiles())
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("savedToast.undoFocus")
            .model(|model| {
                model.active_tab = tessera_ui::preferences::PreferenceTab::Session;
                model.workspace_layout_rows = (0..2)
                    .map(|workspace| tessera_ui::preferences::WorkspaceLayoutRow {
                        workspace,
                        name: format!("Workspace {}", workspace + 1),
                        layout: tessera_core::layout::LayoutId::Tall,
                    })
                    .collect();
            })
            .open_windows(tessera_ui::preferences::OpenWindows::Listed(vec![
                tessera_ui::preferences::OpenWindowRow {
                    identity: tessera_core::model::ApplicationIdentity::from_wm_class("Firefox"),
                    app_name: None,
                    size: None,
                    app: "Firefox".into(),
                    instance: "firefox".into(),
                    title: Some("Docs".into()),
                    placement: Some(tessera_ui::preferences::WindowPlacement::new(
                        tessera_core::layout::WindowId::new(1),
                        0,
                    )),
                    workspace: Some(0),
                },
                tessera_ui::preferences::OpenWindowRow {
                    identity: tessera_core::model::ApplicationIdentity::from_wm_class("Terminal"),
                    app_name: None,
                    size: None,
                    app: "Terminal".into(),
                    instance: "terminal".into(),
                    title: Some("Shell".into()),
                    placement: Some(tessera_ui::preferences::WindowPlacement::new(
                        tessera_core::layout::WindowId::new(2),
                        0,
                    )),
                    workspace: Some(0),
                },
            ]))
            .open();
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let move_to = support::find_widget(root, &|widget| {
            widget.widget_name() == "1" && widget.is::<gtk4::DropDown>()
        })
        .expect("the first window row has a Move to dropdown");
        let kept_move_to = support::find_widget(root, &|widget| {
            widget.widget_name() == "2" && widget.is::<gtk4::DropDown>()
        })
        .expect("the second window row has a Move to dropdown");
        let kept_row = std::iter::successors(kept_move_to.parent(), |widget| widget.parent())
            .find_map(|line| {
                support::find_widget(&line, &|widget| widget.is::<gtk4::Switch>()).map(|_| line)
            })
            .expect("the second window row holds its controls");
        let switch = support::find_widget(&kept_row, &|widget| widget.is::<gtk4::Switch>())
            .expect("the second window row has a selection switch");
        // The control the keyboard stops on: the switch itself in a plain row, the row that
        // holds it in an `AdwSwitchRow`.
        let kept = std::iter::successors(Some(switch), |widget| widget.parent())
            .find(|widget| widget.can_focus() && widget.is_focusable())
            .expect("a control of the second window row takes the focus");
        assert!(
            wait_until_within(Duration::from_secs(5), || kept.is_mapped()),
            "the control to keep is on screen"
        );
        assert!(kept.grab_focus(), "the control takes the focus");
        support::settle();
        let focus_before = gtk4::prelude::RootExt::focus(&open.window);
        assert!(
            support::focus_is_inside(&open.window, &kept),
            "focus starts on the mounted control"
        );

        move_to.set_property("selected", 1u32);

        let undo_label = crate::support::en("ui-areas-undo");
        let find_undo = || -> Option<gtk4::Button> {
            let toast = support::find_widget(root, &|widget| {
                widget.type_().name() == "AdwToastWidget" && widget.is_mapped()
            })?;
            support::find_widget(&toast, &|widget| {
                widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                    button.is_mapped() && button.label().as_deref() == Some(undo_label.as_str())
                })
            })
            .and_downcast()
        };
        assert!(
            wait_until_within(Duration::from_secs(5), || find_undo().is_some()),
            "moving a window floats an Undo AdwToast"
        );
        let undo = find_undo().expect("the Undo button is mapped");

        assert_eq!(
            gtk4::prelude::RootExt::focus(&open.window),
            focus_before,
            "the Undo AdwToast moved focus off the mounted control"
        );
        assert!(
            kept.is_mapped() && support::focus_is_inside(&open.window, &kept),
            "the mounted control lost focus or visibility"
        );

        let mut reached = false;
        for _ in 0..24 {
            support::press_keys(&open.window, &["Tab"]);
            if gtk4::prelude::RootExt::focus(&open.window).as_ref() == Some(undo.upcast_ref()) {
                reached = true;
                break;
            }
        }
        assert!(
            reached,
            "pressing Tab did not reach the Undo button of the AdwToast"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn undo_of_a_setting_is_held_and_pressed_on_the_real_adwaita_button() {
    if !require_adwaita_display("undo_of_a_setting_is_held_and_pressed_on_the_real_adwaita_button")
    {
        return;
    }
    support::synced(|| {
        gtk4::init().unwrap();
        let look = adwaita_look();
        let log = support::WriteLog::default();
        let changes = log.changes.clone();
        let services = log.services(move || {
            let mut model = tessera_ui::PreferencesModel::new(&Localizer::with_locale("en"));
            model.general.hide_menu_bar_icon = matches!(
                changes.borrow().last(),
                Some(PreferencesChange::SetHideMenuBarIcon(true))
            );
            model
        });
        let (_app, window) = support::open_with_services(
            "app.tesseratiling.test.undo.adw",
            look.as_ref(),
            &services,
        );
        tessera_ui_gtk_toolkit::preferences::show_section(
            &window,
            tessera_ui::SectionId::Application,
        );
        support::settle();
        find_named(window.upcast_ref(), "application.show-tray-icon")
            .unwrap()
            .set_property("active", false);
        let label = support::en("ui-toast-undo");
        let undo = || {
            support::find_widget(window.upcast_ref(), &|w| {
                w.is_mapped()
                    && w.downcast_ref::<gtk4::Button>()
                        .is_some_and(|b| b.label().as_deref() == Some(label.as_str()))
            })
            .and_downcast::<gtk4::Button>()
        };
        assert!(wait_until_within(Duration::from_secs(5), || undo().is_some()));
        let button = undo().unwrap();
        assert!(button.grab_focus());
        assert!(!wait_until_within(
            tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME + SLACK,
            || !button.is_mapped()
        ));
        button.emit_clicked();
        assert!(wait_until_within(Duration::from_secs(5), || log
            .changes
            .borrow()
            .len()
            == 2));
        assert_eq!(
            log.changes.borrow()[1],
            PreferencesChange::SetHideMenuBarIcon(false)
        );
        window.destroy();
    });
}
