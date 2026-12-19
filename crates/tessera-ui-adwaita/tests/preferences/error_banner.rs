// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The failure band of the libadwaita look is the tree's drawn banner: it says the lines the
//! tree gives, in the language of the window, and its button is the retry the tree names; the
//! retry reaches `tessera-ui`'s state once.
//!
//! Needs a display, never `:0`: `TESSERA_REQUIRE_ADWAITA=1 the all live session cargo test -p
//! tessera-ui-adwaita --test preferences_error_banner`.

use crate::support;

use std::time::Duration;

use gtk4::prelude::*;
use support::{
    OpenPreferences, WriteLog, adwaita_look, find_named, find_widget, open_with_services, pump_for,
    require_adwaita_display, texts_under, wait_until_within, walk,
};
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::SessionTerms;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: "The settings could not be saved.".to_owned(),
        detail: "EACCES".to_owned(),
    }
}

/// What the tree's banner says after `failure` answered `change`, in `locale`: its lines and the
/// caption of its button. The state of `tessera-ui` decides both.
fn trees_band(
    change: &PreferencesChange,
    failure: &ChangeFailure,
    locale: &str,
) -> (Vec<String>, String) {
    let window = NodeId::root(Surface::Preferences);
    let mut state = NoticesState::new(window.clone(), window.child("content"), true, false);
    state.record(change, &Err(failure.clone()), SessionTerms::default());
    let band = state.band().expect("a failed save raises the banner");
    let localizer = Localizer::with_locale(locale);
    let say = |kind| -> Vec<String> {
        band.children
            .iter()
            .filter(|child| child.kind == kind)
            .map(|child| {
                child
                    .text
                    .as_ref()
                    .expect("the node says something")
                    .resolve(&localizer)
            })
            .collect()
    };
    let retry = say(NodeKind::Button)
        .pop()
        .expect("the banner has its retry");
    (say(NodeKind::Note), retry)
}

/// Flips the tray switch, an edit the session writes to the preferences.
fn save(window: &gtk4::ApplicationWindow) {
    tessera_ui_gtk_toolkit::preferences::show_section(window, tessera_ui::SectionId::Application);
    support::settle();
    let tray = find_named(window.upcast_ref(), "application.show-tray-icon")
        .expect("the window has the tray switch");
    tray.set_property("active", !tray.property::<bool>("active"));
}

/// The button of the window that says `caption` and is on screen.
fn button_saying(window: &gtk4::ApplicationWindow, caption: &str) -> Option<gtk4::Button> {
    find_widget(window.upcast_ref(), &|widget| {
        widget.is_mapped()
            && widget
                .downcast_ref::<gtk4::Button>()
                .is_some_and(|button| button.label().as_deref() == Some(caption))
    })
    .and_downcast()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_failed_save_raises_the_drawn_banner_with_the_trees_lines_and_retry() {
    const TEST: &str = "a_failed_save_raises_the_drawn_banner_with_the_trees_lines_and_retry";
    if !require_adwaita_display(TEST) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let look = adwaita_look();
        for locale in ["en", "pt-BR"] {
            let open = OpenPreferences::builder(look.clone())
                .id(&format!("errorBanner.adw.{locale}"))
                .locale(locale)
                .refusing(not_saved())
                .open();
            save(&open.window);
            assert!(
                wait_until_within(Duration::from_secs(5), || !open.changes.borrow().is_empty()),
                "{locale}: the edit is reported"
            );
            let (lines, retry) = trees_band(&open.changes.borrow()[0], &not_saved(), locale);
            let banner = || {
                find_widget(open.window.upcast_ref(), &|widget| {
                    (widget.has_css_class("tessera-banner")
                        || widget.has_css_class("tessera-drawn-failure"))
                        && widget.is_mapped()
                })
            };
            assert!(
                wait_until_within(Duration::from_secs(5), || banner().is_some()),
                "{locale}: the failure band is the drawn banner; the window holds none, and its \
                 retry is a {:?}",
                button_saying(&open.window, &retry).map(|button| button.type_().name())
            );
            let banner = banner().expect("waited for it");
            // The tree's lines appear as labels of their own inside the banner.
            let mut texts = Vec::new();
            texts_under(&banner, &mut texts);
            for line in &lines {
                assert!(
                    texts.iter().any(|t| t == line),
                    "{locale}: {line:?} is a line of the banner {texts:?}"
                );
            }
            // The banner holds its retry as a button that says the tree's retry.
            let button = find_widget(&banner, &|widget| {
                widget.is::<gtk4::Button>() && widget.is_mapped()
            })
            .and_downcast::<gtk4::Button>()
            .expect("the banner shows its button");
            assert_eq!(
                button.label().as_deref(),
                Some(retry.as_str()),
                "{locale}: the button is the retry of the tree"
            );
            // The session's message is text, never markup: an `&` in it must not break the banner.
            walk(&banner, &mut |widget| {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                    assert!(
                        !label.uses_markup(),
                        "{locale}: the banner does not read its lines as markup"
                    );
                }
            });
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_retry_reaches_the_state_once_and_clears_the_banner() {
    const TEST: &str = "the_retry_reaches_the_state_once_and_clears_the_banner";
    if !require_adwaita_display(TEST) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let look = adwaita_look();
        for locale in ["en", "pt-BR"] {
            let writes = WriteLog::default();
            writes.unwritable.set(true);
            let model =
                PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
            let (_app, window) = open_with_services(
                &format!("app.tesseratiling.test.errorBanner.retry.{locale}"),
                &*look,
                &writes.services(move || model.clone()),
            );
            save(&window);
            // The session refused the edit without recording it; the tree's retry is the one
            // way to send it again.
            let retry = trees_band(
                &PreferencesChange::SetHideMenuBarIcon(true),
                &not_saved(),
                locale,
            )
            .1;
            assert!(
                wait_until_within(Duration::from_secs(5), || button_saying(&window, &retry)
                    .is_some()),
                "{locale}: the failed save shows the retry {retry:?}"
            );
            assert!(
                writes.changes.borrow().is_empty(),
                "{locale}: nothing was written yet"
            );

            writes.unwritable.set(false);
            button_saying(&window, &retry)
                .expect("the retry is on screen")
                .emit_clicked();
            assert!(
                wait_until_within(Duration::from_secs(5), || !writes
                    .changes
                    .borrow()
                    .is_empty()),
                "{locale}: the retry reaches the state"
            );
            pump_for(Duration::from_millis(800));
            assert_eq!(
                writes.changes.borrow().len(),
                1,
                "{locale}: one press sends the change once: {:?}",
                writes.changes.borrow()
            );
            assert!(
                wait_until_within(Duration::from_secs(5), || button_saying(&window, &retry)
                    .is_none()),
                "{locale}: the saved change takes the banner away"
            );
            window.destroy();
        }
    });
}
