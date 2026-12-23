// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless coverage for the per-section states of the redesigned preferences.
//!
//! Each of the six sections promises something specific: which adjustments are
//! saved in the configuration, which only hold for the session, and which are
//! unavailable. Those promises are plain data, so they are checked here without
//! a display.

use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::sections::{
    AdjustmentDestination, SectionSummary, ShortcutFilter, ShortcutRowDescription, ShortcutSubject,
    describe_command_shortcuts, describe_mouse_controls_for, describe_shortcuts,
    destination_group_title, filter_command_shortcuts, filter_shortcuts, mark_shortcut_conflicts,
};
use tessera_ui::preferences::{PreferencesModel, ShortcutsPaneModel};
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};

mod pane_model;
mod section_promises;
mod support;

use support::*;
