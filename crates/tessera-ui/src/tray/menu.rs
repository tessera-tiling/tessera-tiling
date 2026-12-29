// SPDX-License-Identifier: GPL-3.0-or-later
//! The protocol-neutral status menu: actions, entries and their labels.

use tessera_core::layout::LayoutId;

use super::TrayShortcut;
use crate::preferences::navigation::SectionId;
use crate::thumbnail::layout_thumbnail_rgba;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::tray::{tooltip_text, tray_menu};
use tessera_i18n::Localizer;

/// Lower bound for the action routes a populated tray menu must expose.
pub const TRAY_ACTIONS_MIN_COUNT: usize = 9;

/// User actions that can be triggered from the system tray menu.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum TrayAction {
    OpenConfigFile,
    /// Toggle global tiling on or off.
    ToggleTiling,
    /// Switch active layout on the focused output.
    SelectLayout(LayoutId),
    /// Switch to the discovered custom (JS) layout with this key.
    SelectCustomLayout(String),
    /// Open the Preferences window where the reader left off.
    OpenPreferences,
    OpenWelcome,
    /// Open the Preferences window on this page; one already open comes
    /// forward on it.
    OpenPage(SectionId),
    /// Ask for consent to install the missing integration.
    AskIntegrationInstall,
    /// Ask the system for the permission tiling needs, without a window of Tessera between.
    AskPermission,
    /// Open the release advertised by a notification, even after another check.
    NewVersionNotes(String),
    /// Reevaluate the open windows against the current rules and layout,
    /// keeping manual adjustments.
    Reevaluate,
    RestoreWindowPositions,
    ArrangeAgain,
    ShowShortcuts,
    /// Copy the diagnostic report to the clipboard.
    CopyReport,
    /// Ask to reset the runtime layout assignments to the configuration; the
    /// prompt's yes resets them (`preferences::ResetLayoutsConfirmation`).
    ResetLayouts,
    /// Follow the context profile with this name by hand, or let the rules
    /// choose again with `None` (Automatic).
    UseProfile(Option<String>),
    /// Restore the saved window session of this name.
    RestoreSession(String),
    SessionCard(crate::working_set::CardEvent),
    /// An explicit button on a swap offer or its confirmed receipt.
    AnswerSwap {
        id: String,
        answer: crate::preferences::SwapAnswer,
    },
    /// Relaunch the Tessera process.
    Relaunch,
    /// Cleanly terminate Tessera.
    Quit,
}

/// How the shell indicator draws one entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorKind {
    /// A plain clickable entry.
    Action,
    /// An entry with a check mark when checked.
    Check,
    /// One choice of an exclusive group, drawn as a dot when checked.
    Radio,
    /// A line between entries.
    Separator,
    /// A disabled informational line.
    Header,
    /// An entry that opens children.
    Submenu,
}

impl IndicatorKind {
    pub fn is_activatable(self) -> bool {
        matches!(self, Self::Action | Self::Check | Self::Radio)
    }
}

/// A single item in the status tray menu.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayMenuItem {
    /// Display label for the menu item.
    pub label: String,
    /// Action dispatched when this item is activated, if any.
    pub action: Option<TrayAction>,
    /// Whether this menu item is clickable / interactable.
    pub enabled: bool,
    /// Whether this menu item has a checked mark (for checkboxes or the chosen option of a
    /// single-choice group).
    pub checked: bool,
    /// Whether this item represents a visual separator.
    pub is_separator: bool,
    /// Submenu items if this item expands into a submenu.
    pub submenu: Vec<TrayMenuItem>,
    /// Positions in `submenu` of the members of this submenu's single-choice group, declared
    /// by the builder and never inferred from position. Choosing one member replaces the
    /// earlier choice. Providers draw members as radio entries where the platform has them,
    /// and as a check mark otherwise.
    pub choices: Vec<usize>,
    /// The key combination shown beside the label, when the action has a
    /// configured one. A hint only: the menu does not register it.
    pub shortcut: Option<TrayShortcut>,
    /// The layout this entry stands for, so a provider can draw its thumbnail
    /// beside the label. `None` for every entry that is not a layout choice.
    pub layout: Option<LayoutId>,
    /// Why the entry needs the user's attention, in their language: a missing
    /// permission the action leads to. A provider marks the entry (a warning
    /// symbol where the platform has one) and speaks the text; the label alone
    /// stays the entry's name.
    pub attention: Option<String>,
}

impl TrayMenuItem {
    /// Resolves an indicator entry's role in a single-choice group.
    /// A disabled group draws its choices as plain entries, never live radios.
    pub fn indicator_kind(&self, is_choice: bool, group_enabled: bool) -> IndicatorKind {
        if self.is_separator {
            IndicatorKind::Separator
        } else if !self.submenu.is_empty() {
            IndicatorKind::Submenu
        } else if is_choice {
            if group_enabled {
                IndicatorKind::Radio
            } else {
                IndicatorKind::Action
            }
        } else if self.action.as_ref().is_some_and(TrayAction::is_checkable) {
            IndicatorKind::Check
        } else if self.action.is_none() {
            IndicatorKind::Header
        } else {
            IndicatorKind::Action
        }
    }

    /// Constructs a visual separator item.
    pub fn separator() -> Self {
        Self {
            label: String::new(),
            action: None,
            enabled: false,
            checked: false,
            is_separator: true,
            submenu: Vec::new(),
            choices: Vec::new(),
            shortcut: None,
            layout: None,
            attention: None,
        }
    }

    /// Constructs a disabled informational menu item (such as the version header).
    pub fn disabled(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            action: None,
            enabled: false,
            checked: false,
            is_separator: false,
            submenu: Vec::new(),
            choices: Vec::new(),
            shortcut: None,
            layout: None,
            attention: None,
        }
    }

    /// Constructs a standard actionable menu item.
    pub fn action(label: impl Into<String>, action: TrayAction) -> Self {
        Self {
            label: label.into(),
            action: Some(action),
            enabled: true,
            checked: false,
            is_separator: false,
            submenu: Vec::new(),
            choices: Vec::new(),
            shortcut: None,
            layout: None,
            attention: None,
        }
    }

    /// Constructs a toggleable checkbox menu item.
    pub fn checkbox(label: impl Into<String>, checked: bool, action: TrayAction) -> Self {
        Self {
            label: label.into(),
            action: Some(action),
            enabled: true,
            checked,
            is_separator: false,
            submenu: Vec::new(),
            choices: Vec::new(),
            shortcut: None,
            layout: None,
            attention: None,
        }
    }

    /// Constructs a submenu container item.
    pub fn submenu(label: impl Into<String>, items: Vec<TrayMenuItem>) -> Self {
        Self {
            label: label.into(),
            action: None,
            enabled: true,
            checked: false,
            is_separator: false,
            submenu: items,
            choices: Vec::new(),
            shortcut: None,
            layout: None,
            attention: None,
        }
    }

    /// Constructs a single-choice submenu: `options` in order, with the one at
    /// `selected` checked. An index past the end checks nothing.
    pub fn radio_submenu(
        label: impl Into<String>,
        options: Vec<(String, TrayAction)>,
        selected: usize,
    ) -> Self {
        let items: Vec<_> = options
            .into_iter()
            .enumerate()
            .map(|(index, (label, action))| {
                let mut item = Self::action(label, action);
                item.checked = index == selected;
                item
            })
            .collect();
        Self {
            choices: (0..items.len()).collect(),
            ..Self::submenu(label, items)
        }
    }

    /// Position within `choices` of the member that is checked, or `None` when no member is: the
    /// choice a provider marks in the group, declared here so it never infers it from `checked`.
    pub fn chosen(&self) -> Option<usize> {
        self.choices
            .iter()
            .position(|&index| self.submenu.get(index).is_some_and(|member| member.checked))
    }

    /// Whether this submenu declares a single-choice group.
    pub fn is_exclusive(&self) -> bool {
        !self.choices.is_empty()
    }

    /// Returns `true` if this item is a separator.
    pub fn is_separator(&self) -> bool {
        self.is_separator
    }

    /// Returns `true` if this item expands into a submenu.
    pub fn is_submenu(&self) -> bool {
        !self.submenu.is_empty()
    }

    /// Returns `true` if this item is interactable.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns `true` if this item is checked.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Returns the children of this item if it is a submenu.
    pub fn children(&self) -> &[TrayMenuItem] {
        &self.submenu
    }

    /// The finished thumbnail raster of the layout this entry stands for, or
    /// empty when the entry is not a layout choice: the provider forwards
    /// these core pixels and never rasterizes layout thumbs itself.
    pub fn thumbnail_rgba(&self, drawn: &DrawnValues) -> Vec<u8> {
        self.layout
            .map(|layout| layout_thumbnail_rgba(layout, drawn))
            .unwrap_or_default()
    }
}

/// Model encapsulating the runtime state necessary to generate the tray menu.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayMenuModel {
    pub waiting_for_answer: bool,
    pub integration: Option<crate::IntegrationStatus>,
    /// Whether global tiling is currently enabled.
    pub tiling_enabled: bool,
    /// The currently active layout on the focused output.
    pub active_layout: LayoutId,
    /// The layout cycle available on the focused output.
    pub layout_cycle: Vec<LayoutId>,
    /// The configured key combination of "Arrange windows"; `None` when the
    /// user left the action unbound.
    pub toggle_shortcut: Option<TrayShortcut>,
    /// The configured key combination of "Reorganize windows now"; `None`
    /// when that command is unbound. A disabled entry keeps the hint.
    pub panel_shortcut: Option<TrayShortcut>,
    pub reevaluate_shortcut: Option<TrayShortcut>,
    /// The optional shortcut for returning windows to their original positions.
    pub restore_shortcut: Option<TrayShortcut>,
    /// No open window has an original position to go back to.
    pub nothing_to_put_back: bool,
    /// Direct `select-<layout>-layout` hints. A layout absent here, including
    /// every custom layout, shows no hint.
    pub layout_shortcuts: Vec<(LayoutId, TrayShortcut)>,
    /// Whether a grant tiling needs is missing: the state
    /// line, the tooltip and the icon say organization is paused, "Organize
    /// windows" is marked for attention, unchecked, and opens the permissions
    /// page, and "Layout" and "Reorganize windows now" are unavailable.
    pub permission_missing: bool,
    pub configuration_broken: Option<String>,
    pub stopped: bool,
    /// Keys of the discovered custom (JS) layouts, offered after the native
    /// ones in the layout submenu.
    pub custom_layouts: Vec<String>,
    /// The custom layout that owns the arrangement, if any; it replaces the
    /// native check mark.
    pub active_custom_layout: Option<String>,
    /// The place the active layout applies to; the layout submenu then reads
    /// `"Layout in <place>"`. `None` keeps `"Layout: <name>"`.
    pub layout_place: Option<TrayLayoutPlace>,
    /// The context profiles the Profile submenu offers; `None` where profiles
    /// are not offered, which leaves the submenu out.
    pub profiles: Option<TrayProfiles>,
    /// Ready-to-render entries from extensions.
    pub entries: Vec<crate::toolkit::component::TreeNode>,
}

/// The context profiles as the tray offers them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TrayProfiles {
    /// The valid profiles by the name the user gave them, in file order.
    pub names: Vec<String>,
    /// The profile chosen by hand; `None` is Automatic.
    pub manual: Option<String>,
}

/// The place a layout applies to: a workspace or a monitor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrayLayoutPlace {
    /// The workspace, numbered from zero, and the name the window manager gave
    /// it, when it gave one.
    Workspace { index: u32, name: Option<String> },
    /// The monitor, by the label the backend gave it.
    Monitor(String),
}

impl TrayMenuModel {
    pub fn with_configuration(mut self, fault: Option<String>, stopped: bool) -> Self {
        self.configuration_broken = fault;
        self.stopped = stopped;
        self
    }

    /// Creates a new model.
    pub fn new(
        tiling_enabled: bool,
        active_layout: LayoutId,
        layout_cycle: impl Into<Vec<LayoutId>>,
    ) -> Self {
        let mut layout_cycle = layout_cycle.into();
        // The cycle is never empty: with none configured it is the active layout.
        if layout_cycle.is_empty() {
            layout_cycle.push(active_layout);
        }
        Self {
            integration: None,
            waiting_for_answer: false,
            tiling_enabled,
            active_layout,
            layout_cycle,
            toggle_shortcut: None,
            restore_shortcut: None,
            nothing_to_put_back: false,
            panel_shortcut: None,
            reevaluate_shortcut: None,
            layout_shortcuts: Vec::new(),
            permission_missing: false,
            configuration_broken: None,
            stopped: false,
            custom_layouts: Vec::new(),
            active_custom_layout: None,
            layout_place: None,

            profiles: None,
            entries: Vec::new(),
        }
    }

    /// The same model with the shortcut hint of "Arrange windows" set.
    #[must_use]
    pub fn with_toggle_shortcut(mut self, shortcut: Option<TrayShortcut>) -> Self {
        self.toggle_shortcut = shortcut;
        self
    }

    /// The same model with the shortcut hint of "Reorganize windows now" set.
    #[must_use]
    pub fn with_panel_shortcut(mut self, shortcut: Option<TrayShortcut>) -> Self {
        self.panel_shortcut = shortcut;
        self
    }
    pub fn with_reevaluate_shortcut(mut self, shortcut: Option<TrayShortcut>) -> Self {
        self.reevaluate_shortcut = shortcut;
        self
    }

    #[must_use]
    pub fn with_restore_shortcut(mut self, shortcut: Option<TrayShortcut>) -> Self {
        self.restore_shortcut = shortcut;
        self
    }
    /// The same model with direct layout-selection hints. Layouts not listed
    /// stay unbound.
    #[must_use]
    pub fn with_layout_shortcuts(mut self, shortcuts: Vec<(LayoutId, TrayShortcut)>) -> Self {
        self.layout_shortcuts = shortcuts;
        self
    }

    pub(crate) fn layout_hint(&self, layout: LayoutId) -> Option<&TrayShortcut> {
        self.layout_shortcuts
            .iter()
            .find(|(id, _)| *id == layout)
            .map(|(_, shortcut)| shortcut)
    }

    /// The same model with the missing-permission state set.
    #[must_use]
    pub fn with_permission_missing(mut self, missing: bool) -> Self {
        self.permission_missing = missing;
        self
    }

    /// The same model with the discovered custom layouts, the active one last in the arguments.
    #[must_use]
    pub fn with_custom_layouts(mut self, keys: Vec<String>, active: Option<String>) -> Self {
        self.custom_layouts = keys;
        self.active_custom_layout = active;

        self
    }

    /// The same model with the place the layout applies to.
    #[must_use]
    pub fn with_layout_place(mut self, place: Option<TrayLayoutPlace>) -> Self {
        self.layout_place = place;
        self
    }

    /// The same model with the context profiles the tray offers.
    #[must_use]
    pub fn with_profiles(mut self, profiles: Option<TrayProfiles>) -> Self {
        self.profiles = profiles;
        self
    }

    /// Whether windows are being organized: tiling is on and nothing the
    /// system withholds stops it. The icon shows this, never `tiling_enabled`
    /// alone.
    pub fn organizing(&self) -> bool {
        self.tiling_enabled
            && !self.permission_missing
            && self.configuration_broken.is_none()
            && !self.stopped
    }

    /// The icon the tray shows: [`Self::organizing`] decides.
    pub fn icon(&self) -> TrayIcon {
        if self.organizing() {
            TrayIcon::Enabled
        } else {
            TrayIcon::Disabled
        }
    }

    /// The status in words: the organization state and the active layout.
    ///
    /// It is the tooltip of the tray icon, so the icon swap is never the
    /// only cue.
    pub fn tooltip(&self, localizer: &Localizer) -> String {
        tooltip_text(&tray_menu(self), localizer)
    }
}

/// Fluent catalog id for each layout.
///
/// Reads the shared `LAYOUT_ENTRIES` table in `preferences`.
pub const fn layout_message(layout: LayoutId) -> tessera_i18n::Message {
    crate::preferences::layout_message(layout)
}

impl TrayAction {
    /// Returns `true` when the action is rendered as a checkable menu entry.
    pub fn is_checkable(&self) -> bool {
        matches!(
            self,
            Self::ToggleTiling
                | Self::SelectLayout(_)
                | Self::SelectCustomLayout(_)
                | Self::UseProfile(_)
        )
    }
}

/// Which tray icon a backend shows; the backend maps it to its own art.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayIcon {
    /// Windows are being organized.
    Enabled,
    /// Tiling is off or the system withholds what it needs.
    Disabled,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout entry forwards the core's finished raster; any other entry
    /// forwards nothing, so the provider never rasterizes layout thumbs.
    #[test]
    fn thumbnail_rgba_forwards_the_core_raster_for_layout_entries() {
        let drawn = DrawnValues::DEFAULT;
        let mut entry = TrayMenuItem::action("tall", TrayAction::SelectLayout(LayoutId::Tall));
        entry.layout = Some(LayoutId::Tall);
        assert_eq!(
            entry.thumbnail_rgba(&drawn),
            layout_thumbnail_rgba(LayoutId::Tall, &drawn)
        );
        assert!(!entry.thumbnail_rgba(&drawn).is_empty());
        assert!(TrayMenuItem::separator().thumbnail_rgba(&drawn).is_empty());
    }
}
