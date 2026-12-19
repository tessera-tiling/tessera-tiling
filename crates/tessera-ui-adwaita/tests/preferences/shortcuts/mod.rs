// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Shortcuts page in a real preferences window, once per compiled look: the core declares it
//! as a tree (`ShortcutsPageState`) and the generic peers realize it, so these tests drive the
//! controls a reader reaches (the filter, the recorder and the "More options" row of a command,
//! the toggle of the base combinations) and read what the window answers. What the tree says
//! (the groups, the order, the collision lines, the refusal text) is the core's to test.
//!
//! The windows need a display, never the user's session:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences shortcuts::`.

use crate::rules::{feedback, wait_for_feedback};
use crate::support::{self, OpenPreferences, en, en_with, find_named, find_widget, looks, settle};

use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::chord::{ChordKey, ChordMods, accelerator_of};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shortcuts::page;
use tessera_ui::preferences::sections::{
    describe_command_shortcuts, describe_shortcuts, shortcut_change,
};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::ShortcutsState;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::GtkLook;

mod commands;
mod conflicts;
mod focus_walk;
mod geometry;
mod recording;

/// The window of `look` on the Shortcuts section, changes answered by `refusal` when there is one.
fn open(
    style: &str,
    look: Rc<dyn GtkLook>,
    refusal: Option<ChangeFailure>,
) -> (OpenPreferences, gtk4::Widget) {
    let mut builder = OpenPreferences::builder(look).id(&format!("shortcuts.{style}"));
    if let Some(refusal) = refusal {
        builder = builder.refusing(refusal);
    }
    let open = builder.open();
    let page = support::show_section(&open.window, SectionId::Shortcuts, style);
    (open, page)
}

/// The command of the first row of the page, which the search lands on, and its action name.
fn first_command() -> (String, String) {
    let first = describe_shortcuts(&crate::support::en_localizer()).remove(0);
    (
        first.key.trim_start_matches("shortcuts.").to_owned(),
        first.label,
    )
}

/// The prompt the core tree declares for the recorder of `command`, in English: the id comes
/// from the node, never from a literal catalog key.
fn recorder_prompt(command: &str) -> String {
    let localizer = crate::support::en_localizer();
    let model = PreferencesModel::from_config(Settings::default(), &localizer);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = page(
        &content,
        &model,
        &describe_command_shortcuts(&localizer, &model),
        &ShortcutsState::default(),
    );
    let tree = Tree::new(page).expect("the page is a tree");
    let recorder = tree
        .nodes()
        .find(|node| {
            node.kind == NodeKind::ShortcutRecorder && node.id.to_string().contains(command)
        })
        .expect("the page declares the recorder of the command");
    recorder
        .text
        .as_ref()
        .expect("the recorder declares its prompt")
        .resolve(&localizer)
}

/// The recorder button of the command row `command`.
fn recorder(root: &gtk4::Widget, command: &str) -> gtk4::Button {
    support::named(root, &format!("shortcuts.{command}"))
}

/// What the recorder shows: the prompt or text of its label, or the keycaps that spell the
/// combination (`Ctrl`, `+`, `Alt`) joined as the combination reads.
fn combo_of(button: &gtk4::Button) -> Option<String> {
    button.label().map(|label| label.to_string()).or_else(|| {
        let mut texts = Vec::new();
        support::texts_under(button.upcast_ref(), &mut texts);
        (!texts.is_empty()).then(|| texts.concat())
    })
}

/// The change of `command` to `accelerator`, as the page sends it.
fn changed(command: &str, accelerator: &str) -> PreferencesChange {
    shortcut_change(command, accelerator.to_owned())
}

/// How many key controllers of `button` claim `keyval` pressed with `state`: `key-pressed` is the
/// signal `connect_key_pressed` attaches to, and a `true` return is the handler's `Stop`.
fn claims(button: &gtk4::Button, keyval: Key, keycode: u32, state: ModifierType) -> usize {
    let controllers = button.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|index| {
            controllers
                .item(index)?
                .downcast::<gtk4::EventControllerKey>()
                .ok()
        })
        .filter(|controller| {
            controller.emit_by_name::<bool>("key-pressed", &[&keyval, &keycode, &state])
        })
        .count()
}

/// Every text shown under `root`.
fn texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    support::texts_under(root, &mut texts);
    texts
}
