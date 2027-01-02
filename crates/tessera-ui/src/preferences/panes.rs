// SPDX-License-Identifier: GPL-3.0-or-later
//! The pane models: what each section of the window edits.

use crate::preferences::session_facts::{SessionKind, WindowManagerId};
use crate::preferences::{
    BackendFacts, CapabilityState, DebugRuntimeFacts, DiagnosticRow, DiagnosticSummary,
    LAYOUT_ENTRIES, LayoutEntry, ShortcutRow, layout_display_names,
};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_settings::shortcuts::{Bindings, CommandBinding};

use super::shortcuts::{accelerator_of, canonical_modifiers, shortcuts_from_bindings};

/// Status of one discovered custom JavaScript layout in the user's layouts folder.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CustomLayoutRow {
    /// Layout identifier (file stem or manifest id).
    pub id: String,
    /// Display name of the custom layout.
    pub name: String,
    /// Whether the script loads.
    pub status: CustomLayoutStatus,
}

/// What is known about loading a custom layout.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CustomLayoutStatus {
    /// Nothing loaded the script yet, or nothing may.
    Unknown,
    /// The engine loaded the script.
    Loads,
    /// The script cannot be read or does not load, for this reason.
    Fails(String),
}

/// Structured model for the Layouts preferences pane.
///
/// The model is `PartialEq` but not `Eq`: the resize interval is a percentage
/// whose fractions the configuration preserves.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutsPaneModel {
    /// Active layout cycle (reorderable list of layout IDs).
    pub active_cycle: Vec<LayoutId>,
    /// All available layout entries from built-in layouts.
    pub available_layouts: Vec<LayoutEntry>,
    /// Localized layout name entries matching display order.
    pub entries: Vec<(LayoutId, String)>,
    /// Percentage of the screen each resize shortcut moves the main pane
    /// (`window-resize-step`), 1..=100.
    pub window_resize_step: f64,
    /// Discovered custom JavaScript layouts and their validation status.
    pub custom_layouts: Vec<CustomLayoutRow>,
}

impl LayoutsPaneModel {
    pub fn new(localizer: &Localizer) -> Self {
        Self {
            active_cycle: LayoutId::DEFAULT_CYCLE.to_vec(),
            available_layouts: LAYOUT_ENTRIES.to_vec(),
            entries: layout_display_names(localizer),
            window_resize_step: tessera_settings::WINDOW_RESIZE_STEP_DEFAULT,
            custom_layouts: Vec::new(),
        }
    }

    pub fn cycle(&self) -> &[LayoutId] {
        &self.active_cycle
    }

    pub fn available(&self) -> &[LayoutEntry] {
        &self.available_layouts
    }
}

impl From<Vec<(LayoutId, String)>> for LayoutsPaneModel {
    fn from(entries: Vec<(LayoutId, String)>) -> Self {
        Self {
            active_cycle: entries.iter().map(|(id, _)| *id).collect(),
            available_layouts: LAYOUT_ENTRIES.to_vec(),
            entries,
            window_resize_step: tessera_settings::WINDOW_RESIZE_STEP_DEFAULT,
            custom_layouts: Vec::new(),
        }
    }
}

impl<'a> IntoIterator for &'a LayoutsPaneModel {
    type Item = &'a (LayoutId, String);
    type IntoIter = std::slice::Iter<'a, (LayoutId, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

impl IntoIterator for LayoutsPaneModel {
    type Item = (LayoutId, String);
    type IntoIter = std::vec::IntoIter<(LayoutId, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

/// One shortcut the display server did not give to Tessera, as the Shortcuts
/// pane shows it beside its command.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShortcutCollisionRow {
    /// Id of the command whose combination collides (`focus-cw`, ...).
    pub command: String,
    /// The combination, in accelerator syntax as the row shows it.
    pub accelerator: String,
    /// Who holds the combination, worded in the active language.
    pub owner: String,
}

/// Whether the session's shortcuts reached the display server.
///
/// "No collisions" only means something once they did: a registration that
/// never ran, or failed (no hotkey facet, permission denied, an error), says
/// nothing about the keys.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ShortcutRegistration {
    /// No registration succeeded: the shortcuts may not work and no
    /// collision is known.
    #[default]
    NotRegistered,
    /// The last registration succeeded; `collisions` lists what it reported.
    Registered,
    /// The window manager integration is gone for now: the shortcuts are kept and
    /// registered again when it reconnects.
    Disconnected,
}

/// Structured model for the Shortcuts preferences pane.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShortcutsPaneModel {
    pub rows: Vec<ShortcutRow>,
    /// The accelerator of every command of `command_ids()`, spelled as
    /// `ShortcutRow::accelerator`; "" = off.
    pub command_accelerators: std::collections::BTreeMap<String, String>,
    /// Whether the last registration happened; without it `collisions` is
    /// empty because nothing is known, not because every key was granted.
    pub registration: ShortcutRegistration,
    /// The collisions the session's last successful registration reported;
    /// empty when every combination was granted.
    pub collisions: Vec<ShortcutCollisionRow>,
    /// Who holds each collided command's combination, by command id: `Some(name)` is another
    /// owner that really holds it (a conflict); `None` is a key the session cannot register
    /// (the row still says why, but no one holds it, so it is no conflict). A command absent
    /// from the map is a conflict worded by its row's `owner`.
    pub collision_holders: std::collections::BTreeMap<String, Option<String>>,
    /// `mod1`..`mod4` with the canonical names `control`, `option`, `shift`,
    /// `command`; `None` is a group that is not set.
    pub modifier_groups: [Option<Vec<String>>; 4],
    /// How many commands use each of the four groups.
    pub modifier_group_uses: [usize; 4],
    /// What `<Primary>` stands for in a typed accelerator; the composition root sets it.
    pub primary: tessera_core::actions::chord::PrimaryModifier,
}

impl ShortcutsPaneModel {
    pub fn new() -> Self {
        Self::from_bindings(&Bindings::default())
    }

    pub fn from_bindings(bindings: &Bindings) -> Self {
        Self {
            rows: shortcuts_from_bindings(bindings),
            command_accelerators: super::sections::command_ids()
                .into_iter()
                .map(|id| {
                    let accelerator = accelerator_of(bindings, &id);
                    (id, accelerator)
                })
                .collect(),
            registration: ShortcutRegistration::NotRegistered,
            collisions: Vec::new(),
            collision_holders: std::collections::BTreeMap::new(),
            modifier_groups: [
                Some(canonical_modifiers(&bindings.mod1)),
                Some(canonical_modifiers(&bindings.mod2)),
                bindings.mod3.as_deref().map(canonical_modifiers),
                bindings.mod4.as_deref().map(canonical_modifiers),
            ],
            modifier_group_uses: std::array::from_fn(|n| {
                let group = format!("mod{}", super::labels::display_ordinal(n as u32));
                bindings
                    .commands
                    .values()
                    .filter(|binding| {
                        matches!(binding, CommandBinding::Key(key) if key.modifier == group)
                    })
                    .count()
            }),
            primary: tessera_core::actions::chord::PrimaryModifier::Control,
        }
    }

    pub fn rows(&self) -> &[ShortcutRow] {
        &self.rows
    }

    pub fn shortcuts(&self) -> &[ShortcutRow] {
        &self.rows
    }
}

impl Default for ShortcutsPaneModel {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Vec<ShortcutRow>> for ShortcutsPaneModel {
    fn from(rows: Vec<ShortcutRow>) -> Self {
        Self {
            command_accelerators: rows
                .iter()
                .map(|row| (row.action.action_id().to_owned(), row.accelerator.clone()))
                .collect(),
            rows,
            registration: ShortcutRegistration::NotRegistered,
            collisions: Vec::new(),
            collision_holders: std::collections::BTreeMap::new(),
            modifier_groups: [None, None, None, None],
            modifier_group_uses: [0; 4],
            primary: tessera_core::actions::chord::PrimaryModifier::Control,
        }
    }
}

impl<'a> IntoIterator for &'a ShortcutsPaneModel {
    type Item = &'a ShortcutRow;
    type IntoIter = std::slice::Iter<'a, ShortcutRow>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.iter()
    }
}

impl IntoIterator for ShortcutsPaneModel {
    type Item = ShortcutRow;
    type IntoIter = std::vec::IntoIter<ShortcutRow>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.into_iter()
    }
}

/// Structured model for the Floating preferences pane.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloatingPaneModel {
    pub applications: Vec<FloatingBundle>,
    pub selected_app_index: Option<usize>,
    pub window_titles: Vec<String>,
    pub is_blacklist: bool,
    pub float_small_windows: bool,
    pub small_window_threshold: u32,
}

impl FloatingPaneModel {
    pub fn new() -> Self {
        Self {
            applications: Vec::new(),
            selected_app_index: None,
            window_titles: Vec::new(),
            is_blacklist: true,
            float_small_windows: true,
            small_window_threshold: tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT,
        }
    }

    pub fn select_app(&mut self, index: usize) {
        if index < self.applications.len() {
            self.selected_app_index = Some(index);
            self.window_titles = self.applications[index].window_titles.clone();
        } else {
            self.selected_app_index = None;
            self.window_titles.clear();
        }
    }

    pub fn add_application(&mut self, bundle_id: impl Into<String>) {
        let bundle_id = bundle_id.into();
        if !self
            .applications
            .iter()
            .any(|app| app.bundle_id == bundle_id)
        {
            self.applications.push(FloatingBundle {
                bundle_id,
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            });
            if self.selected_app_index.is_none() {
                self.select_app(0);
            }
        }
    }

    pub fn remove_application(&mut self, index: usize) -> Option<FloatingBundle> {
        if index < self.applications.len() {
            let removed = self.applications.remove(index);
            if self.applications.is_empty() {
                self.selected_app_index = None;
                self.window_titles.clear();
            } else {
                let next_idx = index.min(self.applications.len() - 1);
                self.select_app(next_idx);
            }
            Some(removed)
        } else {
            None
        }
    }

    /// Replaces the titles of the rule at `index` and reports the change, or
    /// `None` when there is no such rule or a title is blank.
    pub fn set_rule_titles(
        &mut self,
        index: usize,
        titles: Vec<String>,
    ) -> Option<crate::preferences::PreferencesChange> {
        if titles.iter().any(|title| title.trim().is_empty()) {
            return None;
        }
        let app = self.applications.get_mut(index)?;
        app.window_titles = titles.clone();
        if self.selected_app_index == Some(index) {
            self.window_titles = titles.clone();
        }
        Some(crate::preferences::PreferencesChange::SetFloatingRuleTitles { index, titles })
    }
}

impl Default for FloatingPaneModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Structured model for the Mouse preferences pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MousePaneModel {
    pub mouse_follows_focus: bool,
    pub focus_follows_mouse: bool,
    pub mouse_swaps_windows: bool,
    pub mouse_resizes_windows: bool,
}

impl Default for MousePaneModel {
    fn default() -> Self {
        let defaults = tessera_settings::Preferences::default();
        Self {
            mouse_follows_focus: defaults.mouse_follows_focus,
            focus_follows_mouse: defaults.focus_follows_mouse,
            mouse_swaps_windows: defaults.mouse_swaps_windows,
            mouse_resizes_windows: defaults.mouse_resizes_windows,
        }
    }
}

/// Why a setting of the configuration file was not used.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum UnusedReason {
    /// Tessera has no setting of this name.
    Unknown,
    /// The setting exists; its value is not valid.
    Value,
    /// The reason names no setting.
    #[default]
    Unnamed,
}

/// A setting of the configuration file that was not used.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FileWarning {
    /// The line, the name and the reason, as the page lists them.
    pub row: String,
    /// The warning without private values, for a report that can be shared.
    #[serde(default)]
    pub report_row: String,
    /// The setting, or the id of the reason when it names none.
    pub name: String,
    pub kind: UnusedReason,
}

/// Structured model for the Debug preferences pane.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DebugPaneModel {
    /// Configuration values the session loaded but could not decode (the stored
    /// preferences or bindings); the model fell back to defaults for them. The
    /// session lists these among the report's config warnings.
    pub config_decode_failures: Vec<DiagnosticRow>,
    pub debug_layout_info: bool,
    /// Typed session snapshot; `None` until the session reports one.
    pub diagnostic_summary: Option<DiagnosticSummary>,
    /// The UI provider serving this process and why it is not the first
    /// choice; `None` when the session did not report one.
    pub ui_provider: Option<crate::UiChoice>,
    /// The technical reason (path, system error) the last change could not
    /// be written for; `None` when no write failed. Never shown on the
    /// feedback line: only the diagnostic report may carry it.
    pub last_write_failure: Option<String>,
    pub window_sizes_unsaved: bool,
    pub file_warnings: Vec<FileWarning>,
    pub first_arrangement_failure: Option<String>,
    pub log_folder: Option<String>,
    /// The opt-in window-manager integration this session offers (for example a shell
    /// extension); `None` where the platform has none, and the page shows no row.
    /// On the wire as its state only; a remote window binds the provider of its own connection.
    #[serde(with = "crate::integration::wire")]
    pub integration: Option<crate::integration::IntegrationHandle>,
    /// The window-management backend serving the session; `None` when the session did not
    /// report one. The copyable report prints it as the CLI `--debug-info` does.
    pub backend: Option<BackendFacts>,
    /// Session facts supplied by the composition root for the diagnostic report.
    pub runtime: DebugRuntimeFacts,
}

impl DebugPaneModel {
    /// The rows of the settings that were not used.
    pub fn file_warning_rows(&self) -> Vec<String> {
        self.file_warnings.iter().map(|w| w.row.clone()).collect()
    }
    /// Whether the session reaches a window manager at all: false only when a backend is
    /// reported and claims no operation (the extension is absent), so the controls that act
    /// through it are shown disabled. A session that reports no backend is not judged.
    pub fn integration_reason(&self) -> Option<tessera_i18n::Message> {
        if self.window_manager_reachable() {
            return None;
        }
        Some(self.integration.as_ref()?.status().reason())
    }
    pub fn window_manager_reachable(&self) -> bool {
        self.backend.as_ref().is_none_or(|backend| {
            backend
                .capabilities
                .iter()
                // Event support says nothing about the connection to the window manager.
                .any(|(name, code)| {
                    name != super::debug::MOUSE_RESIZE
                        && CapabilityState::from_code(code).is_available()
                })
        })
    }
}

/// What the About pane states about the running environment.
///
/// Every field is a plain fact of the session; one the session did not report
/// says so instead of showing a blank.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AboutPaneModel {
    /// The UI provider drawing the window (for example `gtk`).
    pub ui_provider: String,
    /// The toolkit with its exact run-time version (`Qt 6.12.0`), empty when the provider named
    /// none; only the copied text states it, the tag shows `ui_provider`.
    pub toolkit_version: String,
    /// The kind of session Tessera runs in.
    pub session: SessionKind,
    /// The window manager or compositor Tessera observes.
    pub window_manager: WindowManagerId,
    /// The language in use, by its own name.
    pub language: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pane names the layouts with the localizer it was given.
    /// No environment default decides the names.
    #[test]
    fn layouts_pane_model_has_no_environment_default() {
        let english = Localizer::with_locale("en");
        let portuguese = Localizer::with_locale("pt-BR");

        let english_model = LayoutsPaneModel::new(&english);
        let portuguese_model = LayoutsPaneModel::new(&portuguese);

        assert_eq!(
            english_model.entries,
            layout_display_names(&english),
            "the model names the layouts with the localizer it was given"
        );
        assert_ne!(
            english_model.entries, portuguese_model.entries,
            "two localizers give two sets of names, so the names do not come from the environment"
        );
    }
    #[test]
    fn floating_pane_uses_the_core_small_window_size_default() {
        let expected = tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT;

        assert_eq!(FloatingPaneModel::new().small_window_threshold, expected);
        assert_eq!(
            FloatingPaneModel::default().small_window_threshold,
            expected
        );
    }
}
