// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Coverage for the preference tabs; it needs a display
//! (the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences`).
//! Everything the panes decide
//! (validation, which value reaches the session, the debug report, catalog
//! coverage) lives in plain functions that run here.

use crate::support;

use support::{find_stack, looks, sections_list, sidebar_rows, texts_under};

use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::{PreferencesModel, SectionId};

mod debug;
mod decorations;
mod layouts_groups;
mod look_choice;
mod ordering;
mod refused_choices;
/// The Shortcuts tab has a row for every command once "All" is chosen.
mod shortcuts_all;
