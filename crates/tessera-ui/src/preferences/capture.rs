// SPDX-License-Identifier: GPL-3.0-or-later
//! The capture states of the preferences window, declared once for every provider preview
//! (`TESSERA_PREVIEW_STATE=<name>`), one per run.
//!
//! A state is data: the page it opens, how the host answers the edits (see [`Mode`]), a few
//! facts of the model set before the window opens, and the presses, switch flips, popup
//! choices and typed text that bring the real window to the state. The core decides what the
//! page then shows; a provider preview only drives the controls the way a click would and hands
//! the window (or a sheet) to the capture of its desktop.
//!
//! Controls are found by the name the core declares for them (a catalog message, resolved in
//! the run's language), never by a translated text written here. A state that only one
//! session can reach says so in [`State::notices`].

use tessera_i18n::Localizer;

use crate::NotificationAccess;
use crate::preferences::navigation::SectionId;
use crate::preferences::{
    Margins, McpListenerState, PreferencesChange, PreferencesModel, SessionTerms, SystemNotices,
};

mod states;
pub use states::*;

/// A text the catalog speaks, so a capture in another language drives the same controls.
#[derive(Clone, Copy)]
pub enum Text {
    /// A catalog message.
    Id(&'static str),
    /// A text of the sample data (an application of the sample windows), not of the catalog.
    Lit(&'static str),
    /// A catalog message with arguments, matching whatever value each argument takes: the name
    /// the core gives a control for the subject it acts on ("Remove the rule for {app}").
    Named(&'static str, &'static [&'static str]),
}

/// Stands for an argument when a named message is resolved, so the name splits around it.
const ANY: &str = "\u{E000}";

/// What a step looks for: the text a control declares, split where its message takes an
/// argument (any value matches there).
#[derive(Debug)]
pub struct Needle(Vec<String>);

impl Needle {
    /// Whether `text` is the declared text; `loose` lets a needle without arguments stand
    /// anywhere in it (a title that carries a count after the label).
    pub fn matches(&self, text: &str, loose: bool) -> bool {
        match self.0.as_slice() {
            [whole] if loose => text.contains(whole.as_str()),
            [whole] => text == whole,
            [first, middle @ .., last] => {
                let Some(mut rest) = text.strip_prefix(first.as_str()) else {
                    return false;
                };
                for part in middle {
                    let Some(at) = rest.find(part.as_str()) else {
                        return false;
                    };
                    rest = &rest[at + part.len()..];
                }
                rest.ends_with(last.as_str())
            }
            [] => false,
        }
    }
}

impl Text {
    /// The text in the localizer's language, as a control of that language declares it.
    pub fn needle(self, localizer: &Localizer) -> Needle {
        match self {
            Self::Id(id) => Needle(vec![localizer.text(id)]),
            Self::Lit(text) => Needle(vec![text.to_owned()]),
            Self::Named(id, args) => {
                let pairs: Vec<_> = args.iter().map(|arg| (*arg, ANY.to_owned())).collect();
                let name = localizer.text_with_pairs(id, &pairs);
                Needle(name.split(ANY).map(str::to_owned).collect())
            }
        }
    }
}

/// What one step does to the visible window, or to the front sheet when one is open.
#[derive(Clone, Copy)]
pub enum Step {
    /// Presses the `n`-th (from 0) visible control whose title or name contains the text.
    Press(Text, usize),
    /// The keyboard path of a press: the `n`-th (from 0) such control takes the keyboard focus
    /// with its ring visible and activates, as Enter would.
    Keyboard(Text, usize),
    /// Flips the `n`-th (from 0) visible switch with that label, as a click would.
    Flip(Text, usize),
    /// Chooses the item of the popup whose first item is the text.
    Choose(Text, isize),
    /// Picks the segment of the visible segmented control with that label (in the compact
    /// window, the item of the popup that stands for it).
    Segment(Text),
    /// Types the text in the visible field with that label and confirms it.
    Type(Text, &'static str),
    /// Lets the window settle for as long as the text of the step says, in milliseconds.
    Wait(u64),
}

/// How the host answers the edits the page sends.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Refuses every edit but the language (the read-only preview).
    Reject,
    /// Confirms every edit and keeps the ones `keep` knows, so the page shows the result.
    Accept,
    /// Answers every edit with a write failure, which the window shows as its failure band.
    NotSaved,
}

/// What the PNG holds.
#[derive(Clone, Copy)]
pub enum Shot {
    /// The preferences window.
    Window,
    /// The sheet with this catalog title.
    Sheet(&'static str),
    /// The window of the first start, which opens in place of the preferences window and has a
    /// size of its own.
    FirstStart,
}

pub struct State {
    pub name: &'static str,
    /// The only system-notice wording whose window has the controls the steps drive; `None` for all.
    pub notices: Option<SystemNotices>,
    pub page: SectionId,
    pub mode: Mode,
    /// Facts of the model set before the window opens.
    pub prepare: fn(&mut PreferencesModel),
    pub steps: &'static [Step],
    pub shot: Shot,
}

impl State {
    /// The application action that opens the window of the state.
    pub fn action(&self) -> String {
        match self.shot {
            Shot::FirstStart => crate::PREFERENCES_ACTION.to_owned(),
            Shot::Window | Shot::Sheet(_) => {
                crate::preferences::navigation::preferences_page_action(self.page)
            }
        }
    }

    /// Whether a window of a session with these `terms` has the controls the steps drive.
    pub fn reachable_with(&self, terms: &SessionTerms) -> bool {
        self.notices
            .is_none_or(|notices| notices == terms.system_notices)
    }
}

/// The facts the reference pages share, set on the model of a provider's
/// wiring before a state's `prepare`: the Application page starts at login with the overlay as
/// the notice, the language follows the system, the About page has a session of nine windows
/// and three area rules, the layout cycle is (Columns before Maximized), and the Layouts page
/// lists the prototype's two monitors by name and connector: a large one measured, with
/// Centered suggested for it, and a portrait one estimated. The session holds a licence, so every Pro page is offered with the
/// prototype's sample data: two custom scripts.
pub fn reference(model: &mut PreferencesModel) {
    use crate::preferences::{CustomLayoutRow, CustomLayoutStatus};
    use tessera_core::layout::LayoutId as L;
    pro_licensed(model);
    model.layouts.custom_layouts = ["foco-central", "grade-assimetrica"]
        .map(|id| CustomLayoutRow {
            id: id.to_owned(),
            name: format!("{id}.js"),
            status: CustomLayoutStatus::Loads,
        })
        .to_vec();
    model.application.autostart = crate::autostart::AutostartState::Enabled;
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.general.language = None;
    // The one combination the prototype's system holds moves a window to the next area. A session
    // without areas lists no such command, so its pages count no conflict.
    model.shortcuts.registration = crate::ShortcutRegistration::Registered;
    hold_shortcut(model, tessera_core::actions::ids::THROW_SPACE_RIGHT);
    model.debug.diagnostic_summary = Some(crate::preferences::DiagnosticSummary {
        outputs: model.outputs.clone(),
        window_count: 9,
        managed_window_count: 9,
        layout: L::Tall,
        scope: crate::preferences::ScopeChoice::AllOutputs,
        arrangement: crate::preferences::ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        tiling_enabled: true,
        divergences: Vec::new(),
        geometry_outcomes: Vec::new(),
        missing_operations: Vec::new(),
        observation_failures: Vec::new(),
        workspace_layout_warnings: Vec::new(),
        workspace_assignment_diagnostics: Vec::new(),
        config_warnings: Vec::new(),
    });
    model.layouts.active_cycle = vec![L::Tall, L::Wide, L::Column, L::Maximized];
    model.layout_suggestions = [
        (
            "DP-2",
            tessera_core::layout::OutputClass::Large,
            697,
            true,
            Some(L::Centered),
        ),
        (
            "DP-0",
            tessera_core::layout::OutputClass::Portrait,
            340,
            false,
            None,
        ),
    ]
    .map(
        |(output, class, width_mm, measured, layout)| crate::preferences::LayoutSuggestionRow {
            output: output.to_owned(),
            name: monitor_label(model, output),
            class,
            width_mm,
            measured,
            layout,
        },
    )
    .to_vec();
    model.workspace_assignment_rows = (1..=3)
        .map(|workspace| crate::preferences::WorkspaceAssignmentRow {
            id: format!("com.example.app{workspace}"),
            window_titles: Vec::new(),
            workspace,
            enabled: true,
        })
        .collect();
}

/// The monitor on `connector` as the Layouts page names it, "Name (connector)", or the
/// connector alone when no monitor has it.
fn monitor_label(model: &PreferencesModel, connector: &str) -> String {
    model
        .monitor_connectors
        .iter()
        .find(|(_, on)| on.as_deref() == Some(connector))
        .and_then(|(id, _)| model.monitors.iter().find(|(monitor, _)| monitor == id))
        .map_or_else(
            || connector.to_owned(),
            |(_, name)| format!("{name} ({connector})"),
        )
}

fn nothing(_: &mut PreferencesModel) {}

/// A conflict on a command every session offers.
fn shortcut_conflict(model: &mut PreferencesModel) {
    hold_shortcut(model, tessera_core::actions::ids::SWAP_SCREEN_CW);
}

/// Another application holds the combination of `command`.
fn hold_shortcut(model: &mut PreferencesModel, command: &str) {
    let accelerator = model
        .shortcuts
        .command_accelerators
        .get(command)
        .cloned()
        .unwrap_or_default();
    let owner =
        tessera_i18n::Localizer::with_locale(model.locale).text("ui-shortcut-holder-other-app");
    model.shortcuts.collisions = vec![crate::ShortcutCollisionRow {
        command: command.to_owned(),
        accelerator,
        owner: owner.clone(),
    }];
    model
        .shortcuts
        .collision_holders
        .insert(command.to_owned(), Some(owner));
}

/// The limits of the open fold its catalog message names (`ui-section-layouts-capacity`).
fn capacity_limits(model: &mut PreferencesModel) {
    model.general.window_minimum_width = 300;
    model.general.window_minimum_height = 200;
    model.general.window_max_count = 8;
    model.general.overflow_hud_warning = true;
}

fn access(model: &mut PreferencesModel, state: NotificationAccess) {
    model.general.notification_access = state;
}

fn access_granted(model: &mut PreferencesModel) {
    access(model, NotificationAccess::Granted);
}

fn access_not_asked(model: &mut PreferencesModel) {
    access(model, NotificationAccess::NotDetermined);
}

/// The "go with the window" is on: the page shows the monitor a window went to.
fn follow_moves(model: &mut PreferencesModel) {
    model.general.follow_space_thrown_windows = true;
}

fn own_accent(model: &mut PreferencesModel) {
    model.general.accent_follow = false;
    model.general.accent_color = "#336699".to_owned();
}

fn access_denied(model: &mut PreferencesModel) {
    access(model, NotificationAccess::Denied);
}

fn access_alerts_off(model: &mut PreferencesModel) {
    access(model, NotificationAccess::AlertsOff);
}

fn fresh_config_duration(model: &mut PreferencesModel) {
    model.general.hud.duration_ms = 1200;
}

fn pro_licensed(model: &mut PreferencesModel) {
    model.features = [crate::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
}

/// The session that organizes nothing: the report of the page words the tiling as off.
fn organization_off(model: &mut PreferencesModel) {
    model.tiling_enabled = false;
}

/// The same for the one session wording that has the controls it drives.
const fn only(notices: SystemNotices, state: State) -> State {
    State {
        notices: Some(notices),
        ..state
    }
}

const SELECT: Text = Text::Id("ui-areas-select-hint");

/// A state that opens `page`, drives it with `steps` and exports the window.
const fn on(name: &'static str, page: SectionId, mode: Mode, steps: &'static [Step]) -> State {
    State {
        name,
        notices: None,
        page,
        mode,
        prepare: nothing,
        steps,
        shot: Shot::Window,
    }
}

/// The same with the model prepared.
const fn with(prepare: fn(&mut PreferencesModel), state: State) -> State {
    State { prepare, ..state }
}

/// The same with a sheet as the shot.
const fn sheet(shot: &'static str, state: State) -> State {
    State {
        shot: Shot::Sheet(shot),
        ..state
    }
}

/// The window of the first start, with the model prepared.
const fn first(name: &'static str, prepare: fn(&mut PreferencesModel)) -> State {
    State {
        prepare,
        shot: Shot::FirstStart,
        ..on(name, SectionId::Application, Mode::Reject, &[])
    }
}

const fn press(id: &'static str) -> Step {
    Step::Press(Text::Id(id), 0)
}

/// The same as [`press`], over the keyboard: the ring of the focus is visible.
const fn keyboard(id: &'static str) -> Step {
    Step::Keyboard(Text::Id(id), 0)
}

const fn chip(id: &'static str) -> Step {
    Step::Segment(Text::Id(id))
}

pub fn find(name: &str) -> Option<&'static State> {
    STATES.iter().find(|state| state.name == name)
}

/// The model as it is once `change` is saved: for a preview that confirms the edits
/// ([`Mode::Accept`]), and for a page that shows a value the file could not take, whose other
/// controls follow that value. A change that moves no other control of its page may be missing:
/// the page keeps the input of the control itself.
pub fn keep(model: &mut PreferencesModel, change: &PreferencesChange) {
    use PreferencesChange as C;
    match change {
        C::SetMouseFollowsFocus(on) => model.mouse.mouse_follows_focus = *on,
        C::SetFocusFollowsMouse(on) => model.mouse.focus_follows_mouse = *on,
        C::SetMouseSwapsWindows(on) => model.mouse.mouse_swaps_windows = *on,
        C::SetMouseResizesWindows(on) => model.mouse.mouse_resizes_windows = *on,
        C::SetWorkspaceAutoBackAndForth(on) => {
            model.general.workspace_auto_back_and_forth = *on;
        }
        C::SetNotifyNewVersion(on) => model.general.updates.enabled = *on,
        C::SetNotificationStyle(style) => model.general.notification_style = *style,
        C::SetEnablesLayoutHud(on) => model.general.hud.enables_layout_hud = *on,
        C::SetEnablesWindowCountHud(on) => model.general.hud.enables_window_count_hud = *on,
        C::SetHudDuration(ms) => model.general.hud.duration_ms = *ms,
        C::SetHideMenuBarIcon(hide) => model.general.hide_menu_bar_icon = *hide,
        C::SetAutostart(on) => {
            model.application.autostart = if *on {
                crate::autostart::AutostartState::Enabled
            } else {
                crate::autostart::AutostartState::Disabled
            };
        }
        C::SetMcpEnabled(on) => {
            model.general.mcp_enabled = *on;
            model.general.mcp_listener_failure = None;
            model.general.mcp_listener = if *on {
                McpListenerState::Running
            } else {
                McpListenerState::Stopped
            };
        }
        C::SetMcpPermissions { mode, tools } => {
            model.general.mcp_mode = *mode;
            model.general.mcp_allowed_tools = tools.clone().into();
        }
        C::SetWindowMargins(on) => model.general.window_margins = *on,
        C::SetSmartWindowMargins(on) => model.general.smart_window_margins = *on,
        C::SetMargins(margins) => {
            model.general.window_margins = margins.top > 0;
            model.general.window_margin_size = margins.top;
        }
        C::SetPadding(all) => {
            model.general.screen_padding = Margins {
                top: *all,
                right: *all,
                bottom: *all,
                left: *all,
            };
        }
        C::SetPaddingSides {
            top,
            right,
            bottom,
            left,
        } => {
            model.general.screen_padding = Margins {
                top: *top,
                right: *right,
                bottom: *bottom,
                left: *left,
            };
        }
        C::SetArrangement(arrangement) => model.arrangement = *arrangement,
        C::SetAccentFollow(on) => model.general.accent_follow = *on,
        C::SetPerWorkspaceLayouts(on) => model.per_workspace_layouts = *on,
        C::SetWorkspaceLayout { workspace, layout } => {
            for row in &mut model.workspace_layout_rows {
                if row.workspace == *workspace {
                    row.layout = *layout;
                }
            }
            // The areas that follow the active one stay behind: the model does not name them.
            if *workspace == model.active_workspace {
                model.selected_layout = *layout;
            }
        }
        C::SetWorkspaceOutputLayout {
            workspace,
            output,
            layout,
        } => {
            let cells = &mut model.workspace_output_layouts;
            match cells
                .iter_mut()
                .find(|(area, name, _)| area == workspace && name == output)
            {
                Some(cell) => cell.2 = *layout,
                None => cells.push((*workspace, output.clone(), *layout)),
            }
            let shown = model
                .monitors
                .iter()
                .any(|(id, name)| Some(*id) == model.layout_output && name == output);
            if shown && *workspace == model.active_workspace {
                model.selected_layout = *layout;
            }
        }
        C::SetRestoreLayoutsOnLaunch(on) => model.general.restore_layouts_on_launch = *on,
        C::SetFloatingIsBlacklist(on) => model.floating.is_blacklist = *on,
        C::SetRules(fields) => {
            model.floating.float_small_windows = fields.small_window_threshold.is_some();
            if let Some(limit) = fields.small_window_threshold {
                model.floating.small_window_threshold = limit;
            }
        }
        C::SetRuleEnabled { source, enabled } => {
            model.set_rule_enabled(*source, *enabled);
        }
        C::SetShortcut {
            shortcut,
            accelerator,
        } => keep_shortcut(model, shortcut.action_id(), accelerator),
        C::SetCommandShortcut {
            command,
            accelerator,
        } => keep_shortcut(model, command, accelerator),
        C::SetModifierGroup { group, modifiers } => {
            let keys = (!modifiers.is_empty()).then(|| modifiers.clone());
            if let Some(held) =
                group_index(*group).and_then(|index| model.shortcuts.modifier_groups.get_mut(index))
            {
                *held = keys;
            }
        }
        C::SetDebugLayoutInfo(on) => model.debug.debug_layout_info = *on,
        C::SetWindowSessionsLaunch(on) => model.general.window_sessions_launch = *on,
        C::SetFollowSpaceThrownWindows(on) => model.general.follow_space_thrown_windows = *on,
        C::SetReturnMonitor(on) => model.general.return_windows_with_monitor = *on,
        C::RemoveFloatingRule { index } if *index < model.floating.applications.len() => {
            model.floating.applications.remove(*index);
        }
        C::RestoreFloatingRule { removed } => {
            let at = removed.index.min(model.floating.applications.len());
            model
                .floating
                .applications
                .insert(at, removed.bundle.clone());
        }
        _ => {}
    }
}

/// The combination of `command`. What the session said about the one before is not about this one.
fn keep_shortcut(model: &mut PreferencesModel, command: &str, accelerator: &str) {
    let shortcuts = &mut model.shortcuts;
    shortcuts
        .command_accelerators
        .insert(command.to_owned(), accelerator.to_owned());
    shortcuts.collision_holders.remove(command);
    let holds = |holder: &Option<String>| holder.as_deref() == Some(command);
    let freed = |other: &String| shortcuts.collision_holders.get(other).is_some_and(holds);
    shortcuts
        .collisions
        .retain(|row| row.command != command && !freed(&row.command));
    shortcuts
        .collision_holders
        .retain(|_, holder| !holds(holder));
}

/// The place of the base combination `group` (1 to 4).
pub(super) fn group_index(group: u8) -> Option<usize> {
    group.checked_sub(1).map(usize::from)
}

fn broken_configuration(model: &mut PreferencesModel) {
    model.tiling_enabled = false;
    model.configuration_fault = Some(super::ConfigurationFault {
        title: "The configuration file has an error on line 14".into(),
        code: Some("14  window-margin-size: 8px".into()),
        reason: "Use a whole number without a unit.".into(),
    });
}

/// Reference session without an answering integration. Its provider can never write files.
pub fn missing_integration(model: &mut PreferencesModel) {
    missing(
        model,
        crate::IntegrationKind::script(),
        "~/.local/share/kwin/scripts/tessera-kwin-wayland",
    );
}

/// The same session on GNOME, whose integration has its own words.
pub fn missing_gnome_integration(model: &mut PreferencesModel) {
    use tessera_i18n::ids;
    missing(
        model,
        crate::IntegrationKind::new(
            ids::UI_INTEGRATION_GNOME_TITLE,
            ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            ids::UI_SECTION_INTEGRATION,
        ),
        "~/.local/share/gnome-shell/extensions/tessera-integration@tesseratiling.app",
    );
}

/// The first question of a session that can arrange windows.
fn first_start(model: &mut PreferencesModel) {
    model.welcome = Some(crate::preferences::Welcome {
        can_arrange: true,
        start_at_login: Some(true),
        needs_permission: false,
    });
}

/// The same while something is missing: the permission on a Mac, the integration elsewhere.
fn first_start_missing(model: &mut PreferencesModel) {
    let needs_permission =
        model.about.window_manager == crate::preferences::WindowManagerId::MacosWindowServer;
    if !needs_permission {
        missing_integration(model);
    }
    model.welcome = Some(crate::preferences::Welcome {
        can_arrange: false,
        start_at_login: Some(true),
        needs_permission,
    });
}

fn missing(model: &mut PreferencesModel, kind: crate::IntegrationKind, location: &str) {
    model.debug.backend = Some(crate::preferences::BackendFacts::default());
    model.debug.integration = Some(crate::IntegrationHandle::new(std::sync::Arc::new(
        crate::integration::wire::Detached {
            status: crate::IntegrationStatus {
                kind,
                state: crate::IntegrationState::Absent,
                location: location.into(),
            },
        },
    )));
}
