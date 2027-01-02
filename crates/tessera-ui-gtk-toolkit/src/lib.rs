// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The GTK 4 toolkit shared by Tessera's two GTK UI providers.
//!
//! This crate owns everything drawn with GTK: the preferences window, its
//! sections and row factory ([`preferences`]), the heads-up display surface
//! ([`hud::GtkHud`]), the peers and the runtime. It implements no `UiProvider`:
//! `tessera-ui-gtk` (plain GTK) and `tessera-ui-adwaita` (libadwaita) depend on it
//! and never on each other. The model,
//! the changes, the section table and the provider registry are toolkit-neutral
//! and live in `tessera_ui`; this crate renders them and reports every
//! [`PreferencesChange`] back.
//!
//! Everything user-visible is localized through `tessera-i18n`; no English or
//! Portuguese copy is embedded in this crate. Built against the GTK 4.18 API
//! (`v4_18`, workspace `Cargo.toml`).

#![forbid(unsafe_code)]

pub mod hud;
mod panel;

pub mod peers;
/// The one name of the card's box, in the subclass and in the declared tables of the looks.
pub const CARD_BOX_TYPE: &str = peers::card_box::TYPE_NAME;
pub mod platform;
pub mod preferences;
pub mod profile;
pub mod runtime;

pub use hud::{GtkHud, hud_shadow_margin, hud_stylesheet};
pub use platform::{
    GtkScreenReaderAnnouncer, GtkSystemAppearance, on_display, runtime_initialized,
};
pub use preferences::{
    GtkEnvironmentAppearance, PreferencesServices, present_preferences,
    present_preferences_with_services,
};
pub use runtime::GtkRuntimeAdapter;

use std::rc::Rc;

use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use preferences::PreferencesLauncher;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::{
    PreferencesChange, PreferencesModel, SET_LANGUAGE_ACTION, action_names, action_request,
};

/// Adds preferences actions to a GTK application built by this crate; every
/// preferences window is drawn with the injected `look` and built from the
/// [`preferences::PreferencesServices`]: the snapshot, the edit sink, and the
/// optional open-windows source and pick by click the rule editors offer. With
/// no open-windows source their picker says the list is unsupported.
///
/// Provider-facing: the runtime of a provider ([`GtkRuntimeAdapter`]) goes
/// through it with its own look; toolkit-level integration tests too.
pub fn configure_application_with_look(
    app: &gtk4::Application,
    look: Rc<dyn preferences::GtkLook>,
    model: PreferencesModel,
    services: preferences::PreferencesServices,
) {
    let launcher = PreferencesLauncher::new(app, look, services);

    for name in action_names(&model) {
        let action = gio::SimpleAction::new(&name, None);
        let action_model = model.clone();
        let launcher = launcher.clone();

        action.connect_activate(move |_, _| {
            let Some(change) = action_request(&name, &action_model) else {
                return;
            };

            if change == PreferencesChange::OpenPreferences {
                // One preferences window per process: activating the action
                // again brings the open one forward as it is (its drafts and an
                // open rule editor stay), instead of stacking duplicates.
                launcher.open(None);
            } else {
                // Already reported: the app's sink (`preferences_on_change`, tessera-app
                // `wiring/startup.rs`) logs every `Err` with `report` and shows its
                // feedback before returning it; this action has no widget to show the
                // `ChangeFailure` on.
                let _ = (launcher.services().on_change())(change);
            }
        });

        app.add_action(&action);
    }

    // One action per page: the tray's "Open <page>" brings the window forward
    // on it, whether it is closed, hidden or already open.
    for section in SectionId::all().iter().copied() {
        let action = gio::SimpleAction::new(&preferences_page_action(section), None);
        let launcher = launcher.clone();
        action.connect_activate(move |_, _| launcher.open(Some(section)));
        app.add_action(&action);
    }

    // An applied reload (`tessera service reload`, SIGHUP) or a monitor plugged in or out: a
    // window on screen reads the session again, on its page, so it shows the configuration now
    // in force. A reload that switched the language already recorded it before this action
    // runs, and the window is then built again in it. A closed window is left alone and nothing
    // opens by itself.
    let reloaded_action = gio::SimpleAction::new(tessera_ui::PREFERENCES_RELOADED_ACTION, None);
    reloaded_action.connect_activate({
        let launcher = launcher.clone();
        move |_, _| launcher.reloaded()
    });
    app.add_action(&reloaded_action);

    // A window that opened or closed on its own: a window on screen reads the session again,
    // as when it is brought forward; nothing is rebuilt and nothing opens.
    let session_action = gio::SimpleAction::new(tessera_ui::SESSION_CHANGED_ACTION, None);
    session_action.connect_activate({
        let launcher = launcher.clone();
        move |_, _| launcher.follow_session()
    });
    app.add_action(&session_action);

    // The tray's "Restore layouts…": the About page comes forward and asks, as its own button
    // does; nothing is restored before the confirm button.
    let reset_action = gio::SimpleAction::new(tessera_ui::RESET_LAYOUTS_ACTION, None);
    reset_action.connect_activate({
        let launcher = launcher.clone();
        move |_, _| {
            launcher.open(Some(SectionId::About));
            launcher.ask_reset_layouts();
        }
    });
    app.add_action(&reset_action);

    let integration_action =
        gio::SimpleAction::new(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION, None);
    integration_action.connect_activate({
        let launcher = launcher.clone();
        move |_, _| {
            launcher.open(Some(SectionId::Session));
            launcher.ask_integration_install();
        }
    });
    app.add_action(&integration_action);

    // Runtime language switch: the language is asked of the application's sink, as a choice
    // made in the window is. The sink records it, the snapshots it serves word the windows in
    // it, and only an accepted switch rebuilds a visible preferences window from a fresh
    // snapshot. While a question or the rule editor of it is open the rebuild waits for it to
    // close. A window the reader closed is only dropped, so it never reappears on its own. A
    // refusal is already reported by the sink and changes nothing.
    let language_action =
        gio::SimpleAction::new(SET_LANGUAGE_ACTION, Some(glib::VariantTy::STRING));
    language_action.connect_activate(move |_, parameter| {
        let Some(tag) = parameter.and_then(glib::Variant::str) else {
            return;
        };
        // A tag this build does not ship degrades to English, like every locale entry point.
        let tag = tessera_i18n::Localizer::with_locale(tag).locale();
        let _ = tessera_ui::preferences::window_actions::save_with_language_action(
            PreferencesChange::SetLanguage(Some(tag)),
            |change| (launcher.services().on_change())(change),
            |_| launcher.language_switched(),
        );
    });
    app.add_action(&language_action);

    // Shortcuts come from the model, so the preferences window and the action
    // map can never disagree about the accelerator for a command.
    for row in &model.shortcuts {
        let detailed = format!("app.{}", row.action.action_id());
        app.set_accels_for_action(&detailed, &[row.accelerator.as_str()]);
    }
}
