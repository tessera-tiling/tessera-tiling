// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the settings pages: what a page asks the window for, what the AI agents
//! strip reports and what the integration group reports.

use crate::integration::{
    IntegrationAction, IntegrationKind, IntegrationOutcome, IntegrationResult, IntegrationStatus,
    error_text, outcome_text,
};
use crate::preferences::navigation::SectionId;
use crate::preferences::{GeneralPaneModel, McpListenerState, McpToolRow, PreferencesModel};
use crate::toolkit::component::{Level, Symbol};
use crate::toolkit::input::CopyRequest;
use tessera_i18n::Localizer;
use tessera_i18n::Message;
use tessera_settings::McpMode;

/// What the page asks the window for, beyond a change of the configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettingsRequest {
    /// Ask the person before an integration change: open the consent question for `action`.
    Consent {
        action: IntegrationAction,
        status: IntegrationStatus,
    },
    /// Show another section of the window: a link names it. The session is asked nothing.
    OpenSection(SectionId),
    /// Put a text on the clipboard and say that it is there: the library writes the clipboard
    /// and shows the confirmation, and keeps no rule of its own.
    Copy(CopyRequest),
    /// Say a message of the catalog: the library shows it, and keeps no rule of its own.
    /// The core names the message, so the window knows what to say and where the notice
    /// went.
    Notice(tessera_i18n::Message),
}

/// What the AI agents page reports about the listener: the strip rule a library keeps today.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct McpSectionState {
    /// Whether the listener accepts connections.
    pub on: bool,
    /// The catalog id of the line the strip leads with.
    pub title: tessera_i18n::Message,
    /// The catalog id of the line under it.
    pub detail: Message,
    /// What the strip reports: the colour of its bar.
    pub level: Level,
    /// The icon that leads the strip.
    pub symbol: Symbol,
}

impl McpSectionState {
    /// What the listener of `general` does now: the mode while it accepts connections, and
    /// that nothing is opened otherwise. A switch left on behind a listener that could not
    /// come up says which, instead of "off".
    #[must_use]
    pub fn of(general: &GeneralPaneModel) -> Self {
        let on = general.mcp_switch_on();
        let (title, detail, level, symbol) = if on {
            (
                tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_ON,
                if general.mcp_mode == McpMode::Control {
                    tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_CONTROL
                } else {
                    tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_READ_ONLY
                },
                Level::Success,
                Symbol::StatusGranted,
            )
        } else {
            let (title, level, symbol) = match general.mcp_listener {
                McpListenerState::Failed => (
                    tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_FAILED,
                    Level::Failure,
                    Symbol::Warning,
                ),
                state @ (McpListenerState::Unsupported | McpListenerState::NotInBuild) => (
                    state
                        .status_message_id()
                        .expect("a refused listener has a status line"),
                    Level::Info,
                    Symbol::StatusDenied,
                ),
                _ => (
                    tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_OFF,
                    Level::Info,
                    Symbol::StatusDenied,
                ),
            };
            (
                title,
                tessera_i18n::ids::UI_PREFERENCES_MCP_OFF_HINT,
                level,
                symbol,
            )
        };
        Self {
            on,
            title,
            detail,
            level,
            symbol,
        }
    }

    /// The modes the page offers, in the order the radios list them.
    pub const fn modes() -> &'static [McpMode] {
        &[McpMode::ReadOnly, McpMode::Control]
    }

    /// The tools the mode allows, by the group that names them: the read tools first, then
    /// the tools that change the desktop, each group in the order the server lists them.
    /// A group with no tool is left out.
    #[must_use]
    pub fn tool_groups(
        general: &GeneralPaneModel,
    ) -> Vec<(tessera_i18n::Message, Vec<McpToolRow>)> {
        let mut groups = vec![
            (tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_READ, Vec::new()),
            (
                tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_CONTROL,
                Vec::new(),
            ),
        ];
        for tool in general.mcp_tools_offered() {
            groups[usize::from(tool.mutates)].1.push(tool.clone());
        }
        groups.retain(|(_, tools)| !tools.is_empty());
        groups
    }
}

/// The change reported by a page. An error alone cannot identify the confirmed action.
#[derive(Default)]
pub enum IntegrationFeedback {
    #[default]
    Idle,
    Running,
    Finished(IntegrationAction, IntegrationResult),
}

impl IntegrationFeedback {
    /// An integration that answers, or only waits for the login, resolves an installation failure
    /// permanently, even if the link later drops.
    pub fn follow(&mut self, model: &PreferencesModel) {
        if let Self::Finished(IntegrationAction::Install, result) = self
            && integration_failed(result)
            && model
                .debug
                .integration
                .as_ref()
                .is_some_and(|handle| handle.status().state.settles_an_install())
        {
            *self = Self::Idle;
        }
    }

    /// What the page reports in its current language.
    pub fn strip(&self, model: &PreferencesModel, localizer: &Localizer) -> IntegrationStrip {
        IntegrationStrip {
            status: model
                .debug
                .integration
                .as_ref()
                .map(|handle| handle.status().clone()),
            running: matches!(self, Self::Running),
            outcome: match self {
                Self::Finished(_, result) => model
                    .debug
                    .integration
                    .as_ref()
                    .map(|handle| integration_outcome(handle.status().kind, result, localizer)),
                _ => None,
            },
        }
    }
}

/// What the integration group's strip reports: the state of the integration, whether a change
/// runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntegrationStrip {
    /// The state the session last reported; `None` where the session offers no integration,
    /// and then the group draws nothing at all.
    pub status: Option<IntegrationStatus>,
    /// Whether a change runs, so the buttons are off.
    pub running: bool,
    /// How the last change ended: its level and the sentence that reports it. `None` while a
    /// change runs and before the first one.
    pub outcome: Option<(Level, String)>,
}

fn integration_failed(result: &IntegrationResult) -> bool {
    matches!(
        result,
        Err(_) | Ok(IntegrationOutcome::NotEnabled(_) | IntegrationOutcome::AllOff)
    )
}

/// How a finished integration change reads: a good one by its outcome, a failed one by its reason.
pub fn integration_outcome(
    kind: IntegrationKind,
    result: &IntegrationResult,
    localizer: &Localizer,
) -> (Level, String) {
    let level = if integration_failed(result) {
        Level::Failure
    } else {
        Level::Success
    };
    let text = match result {
        Ok(outcome) => outcome_text(kind, outcome, localizer),
        Err(error) => error_text(error, localizer),
    };
    (level, text)
}
