// SPDX-License-Identifier: GPL-3.0-or-later
//! The open windows and the pick by click the rule editors offer.

use tessera_core::{layout::WindowId, model::ApplicationIdentity};
use tessera_i18n::FluentArgs;

use super::state::RulesState;

/// One open window the rule editors offer as a target.
///
/// A plain value row the composition root fills from the
/// window system, with no behaviour of its own.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OpenWindowRow {
    /// The application id a rule names: the class the window system reports, or the
    /// instance when the client publishes no class. Never empty.
    pub app: String,
    /// The name the user knows the application by, when the system says one
    /// (the localized name). The id in [`Self::app`] stays what a rule
    /// names.
    pub app_name: Option<String>,
    /// The instance part of the application id, empty when the client publishes none.
    pub instance: String,
    /// The window title, `None` when there is none to show or to match on:
    /// the window is untitled, or the user chose to redact titles.
    pub title: Option<String>,
    /// The client size in pixels, `None` when the session does not know it:
    /// the rules read it to know whether the window is a small one.
    pub size: Option<(u32, u32)>,
    /// Where the window is, `None` when no area can be named for it (a window
    /// picked by click, or one a backend with several areas does not place).
    /// A window the session has not observed yet is placed from the scan, so
    /// it is listed. The rule editors ignore it; the Areas and windows page
    /// lists only windows that have one.
    pub placement: Option<WindowPlacement>,
    /// The zero-based workspace the window is on, `None` when the window
    /// system does not say (a window picked by a click is read without it).
    pub workspace: Option<u32>,
    /// The application identity used by core window rules.
    pub identity: ApplicationIdentity,
}

impl OpenWindowRow {
    /// The readable name the system gives the application; a blank name
    /// counts as none.
    pub fn system_name(&self) -> Option<&str> {
        self.app_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
    }

    /// The name the user knows the application by: [`Self::system_name`], or
    /// the id when the system gives none.
    pub fn known_name(&self) -> &str {
        self.system_name().unwrap_or(&self.app)
    }
}

/// How a window sits in its area: one state, so a window is never both floating and full screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PlacementState {
    /// The window takes part in the layout.
    #[default]
    Tiled,
    /// The window floats instead of taking part in the layout.
    Floating,
    /// The OS shows the window in full screen; it holds no tile.
    FullScreen,
}

/// Where the session observes one window: the state the Areas and windows
/// page lists and moves from.
///
/// A plain value row the composition root fills from the
/// observed state of the core.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowPlacement {
    /// The window's id in the window system.
    pub window: WindowId,
    /// The area (workspace) the window is in, 0-based.
    pub area: u32,
    /// The output the window is on, `None` when the session does not say.
    pub output: Option<u32>,
    /// Whether the window takes part in the layout, floats or is full screen.
    pub state: PlacementState,
    /// Whether the window sits in the main pane of its area's layout. Only
    /// tiled windows of the active area can; every other window is `false`.
    pub main_pane: bool,
    /// Whether the window is on every area.
    pub sticky: bool,
    /// Whether the window is the scratchpad window.
    pub scratchpad: bool,
    /// Whether the window is the zoomed one.
    pub zoomed: bool,
}

impl WindowPlacement {
    /// A window placed on `area`, with no other observations.
    pub const fn new(window: WindowId, area: u32) -> Self {
        Self {
            window,
            area,
            output: None,
            state: PlacementState::Tiled,
            main_pane: false,
            sticky: false,
            scratchpad: false,
            zoomed: false,
        }
    }
}

/// What the preferences window knows about the open windows.
///
/// An empty list and a list that cannot be read are different facts, so the
/// editors never show the second one as the first. It is not part of
/// [`PreferencesModel`]: the rule editors read it each time their picker
/// opens, so no window title outlives the popover that showed it.
///
/// A closed set of states the editors match exhaustively.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum OpenWindows {
    /// The window system listed its windows; the list may be empty.
    Listed(Vec<OpenWindowRow>),
    /// The window system cannot list windows, or no session was asked.
    #[default]
    Unsupported,
    /// The window system could list windows but the read failed; the text is
    /// the reason, already in the reader's language.
    Failed(String),
}

/// How a pick by click ended, as the rule editors see it.
///
/// A closed set of outcomes the editors match exhaustively.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ClickPickOutcome {
    /// The reader clicked a window that names an application.
    Picked(Box<OpenWindowRow>),
    /// The pick ended without a window: Escape, the deadline, or a click on
    /// no managed window.
    Cancelled,
    /// The pick ended, but the window could not be read; the text is already
    /// localized.
    Failed(String),
}

/// Why a pick could not start. Message payloads are already localized by the
/// composition root; [`PickStartError::text`] localizes the unsupported case.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum PickStartError {
    /// The session has no click-picking capability.
    #[error("the session cannot pick a window by click")]
    Unsupported,
    /// A permission must be granted before picking can start.
    #[error("{0}")]
    NeedsPermission(String),
    /// The session failed to start picking for another localized reason.
    #[error("{0}")]
    Failed(String),
}

impl PickStartError {
    /// The refusal in the localizer's language.
    pub fn text(&self, localizer: &tessera_i18n::Localizer) -> String {
        match self {
            Self::Unsupported => localizer.text("ui-window-picker-unsupported"),
            Self::NeedsPermission(message) | Self::Failed(message) => message.clone(),
        }
    }
}

/// Starts a pick by click for the rule editors.
///
/// The composition root implements it over the session, so the window never
/// names the backend.
///
/// The composition root adapts the session's pick state to this boundary.
pub trait WindowPicker {
    /// Starts a pick. `done` runs once, on the main thread, when the pick
    /// ends. A pick that cannot start returns a typed refusal, and `done`
    /// never runs.
    fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError>;

    /// Ends the pick an editor started, because the editor left the screen
    /// (the window closed, another section is shown). The `done` callback of
    /// that pick still runs, with the cancellation.
    fn cancel(&self);
}

impl RulesState {
    /// The open window choices the picker offers as targets.
    pub fn open_window_choices(&self) -> Vec<OpenWindowRow> {
        match (self.open_windows)() {
            OpenWindows::Listed(rows) => rows,
            _ => Vec::new(),
        }
    }

    /// What the window system says about its open windows now: the list, an empty list, or
    /// why there is none. The editor reads it each time it opens, so no window title outlives it.
    ///
    /// Two accessors exist on purpose: [`Self::open_window_choices`] keeps only the rows, so it
    /// drops the reason an unreadable list is empty, which the editor must still say.
    pub fn open_windows(&self) -> OpenWindows {
        (self.open_windows)()
    }

    /// How step one names the open window `row`: the application the user knows
    /// it by and its title, or the catalog's words for a window without a
    /// title.
    ///
    /// The name carries neither the instance nor the area: the id of the
    /// application is what the rule saves, and the area is not part of the
    /// name of the window.
    pub fn window_label(&self, row: &OpenWindowRow) -> String {
        let title = row
            .title
            .clone()
            .unwrap_or_else(|| self.localizer.text("ui-window-picker-no-title"));
        let mut args = FluentArgs::new();
        args.set("app", row.known_name().to_owned());
        args.set("title", title);
        self.localizer
            .text_with("ui-window-picker-candidate", &args)
    }

    /// Why step one has no window to offer from `windows`, when it has none: the list is
    /// empty, the window system cannot list windows, or it failed to.
    pub fn windows_note(&self, windows: &OpenWindows) -> Option<String> {
        match windows {
            OpenWindows::Listed(rows) if rows.is_empty() => {
                Some(self.localizer.text("ui-window-picker-empty"))
            }
            OpenWindows::Listed(_) => None,
            OpenWindows::Unsupported => Some(self.localizer.text("ui-window-picker-unsupported")),
            OpenWindows::Failed(reason) => {
                let mut args = FluentArgs::new();
                args.set("detail", reason.clone());
                Some(self.localizer.text_with("ui-window-picker-failed", &args))
            }
        }
    }

    pub fn has_click_picker(&self) -> bool {
        self.click_picker.is_some()
    }

    /// Starts click picker if supported.
    pub fn start_click_picker(
        &self,
        done: Box<dyn FnOnce(ClickPickOutcome)>,
    ) -> Result<(), PickStartError> {
        let Some(picker) = self.click_picker.as_ref() else {
            return Err(PickStartError::Unsupported);
        };
        picker.begin(done)
    }

    pub fn cancel_click_picker(&self) {
        if let Some(picker) = self.click_picker.as_ref() {
            picker.cancel();
        }
    }

    /// The line step one shows while a pick by click waits for the reader.
    pub fn pick_waiting_text(&self) -> String {
        self.localizer.text("ui-click-pick-waiting")
    }

    /// What step one says of a pick that ended with `outcome`: nothing when it named a window.
    pub fn pick_note(&self, outcome: &ClickPickOutcome) -> Option<String> {
        match outcome {
            ClickPickOutcome::Picked(_) => None,
            ClickPickOutcome::Cancelled => Some(self.localizer.text("ui-click-pick-cancelled")),
            ClickPickOutcome::Failed(detail) => {
                let mut args = FluentArgs::new();
                args.set("detail", detail.clone());
                Some(self.localizer.text_with("ui-click-pick-failed", &args))
            }
        }
    }
}
