// SPDX-License-Identifier: GPL-3.0-or-later
//! Decisions about the effects of window actions.

use super::edit::Edit;
use super::window_controller::WindowInput;
use super::{ChangeFailure, PreferencesChange};
use super::{GeneralPaneModel, McpListenerState};
use crate::toolkit::component::{Level, TextArg, TextRef};
use crate::toolkit::id::NodeId;

/// Reports the session answer first. Only an accepted change revisits the model.
pub fn report_change(
    change: PreferencesChange,
    outcome: Result<(), ChangeFailure>,
    mut post: impl FnMut(WindowInput),
) -> bool {
    let saved = outcome.is_ok();
    post(WindowInput::ChangeAnswered(change, outcome));
    if saved {
        post(WindowInput::ModelChanged);
    }
    saved
}

/// An accepted language choice asks the visible window to use the new language.
pub const LANGUAGE_CHOSEN_ACTION: &str = "preferences-language-chosen";

/// Saves the preference and dispatches the language action only for an accepted language choice.
pub fn save_with_language_action(
    change: PreferencesChange,
    save: impl FnOnce(PreferencesChange) -> Result<(), ChangeFailure>,
    activate: impl FnOnce(&'static str),
) -> Result<(), ChangeFailure> {
    let language = matches!(change, PreferencesChange::SetLanguage(_));
    let result = save(change);
    if language && result.is_ok() {
        activate(LANGUAGE_CHOSEN_ACTION);
    }
    result
}

/// The explanation used when the system cannot open the requested license target.
pub fn license_open_failure(error: crate::OpenError) -> TextRef {
    TextRef::new(tessera_i18n::ids::ERROR_UI_LICENSE_OPEN_FAILED)
        .arg("reason", TextArg::Data(error.to_string()))
}

/// A failed direct URL open gives a failure notice and then refreshes the window.
pub fn report_open_target(
    outcome: Result<(), crate::OpenError>,
    notice: impl FnOnce(Level, TextRef),
    refresh: impl FnOnce(WindowInput),
) {
    if let Err(error) = outcome {
        notice(Level::Failure, license_open_failure(error));
        refresh(WindowInput::ModelChanged);
    }
}

/// Session facts that a page following the listener tracks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ListenerFacts {
    listener: McpListenerState,
    switch_on: bool,
    mode: tessera_settings::McpMode,
    agent_revision: u64,
}

impl ListenerFacts {
    pub fn read(general: &GeneralPaneModel) -> Self {
        Self {
            listener: general.mcp_listener,
            switch_on: general.mcp_switch_on(),
            mode: general.mcp_mode,
            agent_revision: general.agent_revision,
        }
    }

    /// A changed fact or a page deadline refreshes the model. Only a listener transition speaks.
    pub fn refresh_from(
        self,
        previous: Self,
        due: impl FnOnce() -> bool,
    ) -> Option<ListenerRefresh> {
        if self == previous && !due() {
            return None;
        }
        Some(ListenerRefresh {
            announcement: (self.listener != previous.listener)
                .then(|| self.listener.status_message_id())
                .flatten(),
        })
    }
}

/// A followed page needs fresh session facts, possibly with a listener announcement.
pub struct ListenerRefresh {
    pub announcement: Option<tessera_i18n::Message>,
}

/// A press or toggle must read the node again after the controller has handled the edit.
pub fn control_to_refresh(input: &WindowInput) -> Option<&NodeId> {
    match input {
        WindowInput::Edit(node, Edit::Press | Edit::Toggle(_)) => Some(node),
        _ => None,
    }
}

/// Whether a launch brings Preferences up immediately.
pub const fn launch_activates(login_item: bool) -> bool {
    !login_item
}

/// What keeps the session running when its last Preferences window closes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowAnchor {
    HiddenWindow,
    ReactorTray,
}

/// How the provider closes Preferences under the active anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowClose {
    Hide,
    Destroy,
}

impl WindowAnchor {
    pub const fn for_reactor_tray(present: bool) -> Self {
        if present {
            Self::ReactorTray
        } else {
            Self::HiddenWindow
        }
    }

    #[must_use]
    pub const fn on_close(self) -> WindowClose {
        match self {
            Self::HiddenWindow => WindowClose::Hide,
            Self::ReactorTray => WindowClose::Destroy,
        }
    }
}

#[cfg(test)]
mod tests;
