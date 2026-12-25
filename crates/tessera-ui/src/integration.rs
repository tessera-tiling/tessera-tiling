// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in window-manager integrations a person can install and remove from the
//! Diagnostics page (the application supplies which ones exist).
//!
//! Everything here is neutral: the state of the integration, the consent that must
//! precede any change ([`IntegrationFlow`]), the work done off the UI thread
//! ([`IntegrationHandle::spawn`]) and the localized texts of the state, the consent
//! prompt and the outcome. A toolkit only draws them. The application implements
//! [`IntegrationProvider`] (the files, the shell tools); a platform without the
//! integration hands the model none, so no toolkit branches on the operating system.
//!
//! Nothing changes without a [`Confirmed`]: it is minted only by
//! [`IntegrationFlow::confirm`], after [`IntegrationFlow::request`] asked the person
//! and the person said yes, and [`IntegrationProvider::apply`] takes nothing else.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

use tessera_i18n::Localizer;

/// The localized labels of an integration row, supplied by its provider.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IntegrationKind {
    script: bool,
    title_id: tessera_i18n::Message,
    description_id: tessera_i18n::Message,
    group_title_id: tessera_i18n::Message,
}

pub(crate) struct IntegrationTexts {
    pub missing: tessera_i18n::Message,
    pub old: tessera_i18n::Message,
    pub off: tessera_i18n::Message,
    pub waiting: tessera_i18n::Message,
    pub install_title: tessera_i18n::Message,
    pub update_title: tessera_i18n::Message,
    pub enable_title: tessera_i18n::Message,
    pub install: tessera_i18n::Message,
    pub remove_title: tessera_i18n::Message,
    pub remove: tessera_i18n::Message,
    pub not_enabled: tessera_i18n::Message,
    pub removed: tessera_i18n::Message,
    pub removed_warning: tessera_i18n::Message,
}
impl IntegrationKind {
    pub(crate) const fn texts(self) -> IntegrationTexts {
        use tessera_i18n::ids as m;
        if self.script {
            IntegrationTexts {
                missing: m::UI_INTEGRATION_SCRIPT_MISSING,
                old: m::UI_INTEGRATION_SCRIPT_OLD,
                off: m::UI_INTEGRATION_SCRIPT_OFF,
                waiting: m::UI_INTEGRATION_SCRIPT_WAITING,
                install_title: m::UI_INTEGRATION_SCRIPT_QUESTION_INSTALL,
                update_title: m::UI_INTEGRATION_SCRIPT_QUESTION_UPDATE,
                enable_title: m::UI_INTEGRATION_SCRIPT_QUESTION_ENABLE,
                install: m::UI_INTEGRATION_SCRIPT_CONSENT_INSTALL,
                remove_title: m::UI_INTEGRATION_SCRIPT_QUESTION_REMOVE,
                remove: m::UI_INTEGRATION_SCRIPT_CONSENT_REMOVE,
                not_enabled: m::UI_INTEGRATION_SCRIPT_RESULT_UNENABLED,
                removed: m::UI_INTEGRATION_SCRIPT_RESULT_REMOVED,
                removed_warning: m::UI_INTEGRATION_SCRIPT_RESULT_REMOVED_WARNING,
            }
        } else {
            IntegrationTexts {
                missing: tessera_i18n::ids::UI_INTEGRATION_SHELL_MISSING,
                old: tessera_i18n::ids::UI_INTEGRATION_SHELL_OLD,
                off: tessera_i18n::ids::UI_INTEGRATION_SHELL_OFF,
                waiting: tessera_i18n::ids::UI_INTEGRATION_SHELL_WAITING,
                install_title: m::UI_INTEGRATION_SHELL_QUESTION_INSTALL,
                update_title: m::UI_INTEGRATION_SHELL_QUESTION_UPDATE,
                enable_title: m::UI_INTEGRATION_SHELL_QUESTION_ENABLE,
                install: tessera_i18n::ids::UI_INTEGRATION_CONSENT_INSTALL,
                remove_title: m::UI_INTEGRATION_SHELL_QUESTION_REMOVE,
                remove: m::UI_INTEGRATION_CONSENT_REMOVE,
                not_enabled: m::UI_INTEGRATION_RESULT_INSTALLED_UNENABLED,
                removed: m::UI_INTEGRATION_RESULT_REMOVED,
                removed_warning: m::UI_INTEGRATION_RESULT_REMOVED_WARNING,
            }
        }
    }

    /// The catalog ids the provider uses to label an integration.
    pub const fn new(
        title_id: tessera_i18n::Message,
        description_id: tessera_i18n::Message,
        group_title_id: tessera_i18n::Message,
    ) -> Self {
        Self {
            script: false,
            title_id,
            description_id,
            group_title_id,
        }
    }

    pub const fn script() -> Self {
        use tessera_i18n::ids as m;
        Self {
            script: true,
            title_id: m::UI_INTEGRATION_SCRIPT_TITLE,
            description_id: m::UI_INTEGRATION_SCRIPT_DESCRIPTION,
            group_title_id: m::UI_SECTION_INTEGRATION,
        }
    }

    /// The catalog id of the integration's name.
    pub const fn title_id(self) -> tessera_i18n::Message {
        self.title_id
    }

    /// The catalog id of what the integration lets Tessera do.
    pub const fn description_id(self) -> tessera_i18n::Message {
        self.description_id
    }

    /// The catalog id of the group title the row sits under.
    pub const fn group_title_id(self) -> tessera_i18n::Message {
        self.group_title_id
    }
}

/// What is installed, relative to the copy this build ships, and whether it answers.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IntegrationState {
    /// Nothing is installed.
    Absent,
    /// The files match this build, but the integration is not connected yet: the shell
    /// only loads a new extension at the next login.
    Installed,
    Waiting,
    /// The installed files differ from this build's copy.
    Outdated,
    /// The installed files cannot be read; the string is the system cause.
    Unreadable(String),
    /// The installed files match and the integration answers.
    Connected,
}

impl IntegrationState {
    /// The changes this state offers, in the order the page lists them.
    pub const fn actions(&self) -> &'static [IntegrationAction] {
        match self {
            Self::Absent => &[IntegrationAction::Install],
            Self::Waiting | Self::Connected => &[IntegrationAction::Remove],
            Self::Installed | Self::Outdated | Self::Unreadable(_) => {
                &[IntegrationAction::Install, IntegrationAction::Remove]
            }
        }
    }

    /// The catalog id of the sentence that names the state.
    pub const fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::Absent => tessera_i18n::ids::UI_INTEGRATION_STATE_ABSENT,
            Self::Waiting | Self::Installed => tessera_i18n::ids::UI_INTEGRATION_STATE_INSTALLED,
            Self::Outdated => tessera_i18n::ids::UI_INTEGRATION_STATE_OUTDATED,
            Self::Unreadable(_) => tessera_i18n::ids::UI_INTEGRATION_STATE_UNREADABLE,
            Self::Connected => tessera_i18n::ids::UI_INTEGRATION_STATE_CONNECTED,
        }
    }
}

/// The state of one integration and where it lives.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IntegrationStatus {
    pub kind: IntegrationKind,
    pub state: IntegrationState,
    /// Where the files are (or would be); shown in the consent prompt.
    pub location: String,
}

impl IntegrationStatus {
    pub const fn reason(&self) -> tessera_i18n::Message {
        match self.state {
            IntegrationState::Absent | IntegrationState::Unreadable(_) => self.kind.texts().missing,
            IntegrationState::Outdated => self.kind.texts().old,
            IntegrationState::Installed => self.kind.texts().off,
            IntegrationState::Waiting | IntegrationState::Connected => self.kind.texts().waiting,
        }
    }

    /// The state a window shows while the controller that owns the integration cannot be
    /// reached: nothing is claimed about the files.
    pub fn unreachable() -> Self {
        Self {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_STATE_UNREADABLE,
                tessera_i18n::ids::UI_INTEGRATION_STATE_UNREADABLE,
                tessera_i18n::ids::UI_INTEGRATION_STATE_UNREADABLE,
            ),
            state: IntegrationState::Unreadable(String::new()),
            location: String::new(),
        }
    }
}

/// How an [`IntegrationHandle`] travels in the model of a remote window: its state only; the
/// window binds the provider of its own connection after decoding.
pub(crate) mod wire {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{
        Confirmed, IntegrationError, IntegrationFault, IntegrationHandle, IntegrationOutcome,
        IntegrationProvider, IntegrationStatus,
    };

    pub(crate) fn serialize<S: Serializer>(
        handle: &Option<IntegrationHandle>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        handle
            .as_ref()
            .map(IntegrationHandle::status)
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<IntegrationHandle>, D::Error> {
        let status = Option::<IntegrationStatus>::deserialize(deserializer)?;
        Ok(status.map(|status| {
            IntegrationHandle::with_status(
                Arc::new(Detached {
                    status: status.clone(),
                }),
                status,
            )
        }))
    }

    /// The provider of a decoded handle nobody bound: it knows its state and changes nothing.
    pub(crate) struct Detached {
        pub(crate) status: IntegrationStatus,
    }

    impl IntegrationProvider for Detached {
        fn status(&self) -> IntegrationStatus {
            self.status.clone()
        }

        fn apply(&self, _confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
            Err(IntegrationError {
                fault: IntegrationFault::Interrupted,
                detail: String::new(),
            })
        }
    }
}

/// A change to the integration.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IntegrationAction {
    /// Install it, or replace an outdated copy.
    Install,
    /// Disable it and delete its files.
    Remove,
}

/// The person's yes to one [`IntegrationAction`], and the only key to
/// [`IntegrationProvider::apply`]. Only [`IntegrationFlow::confirm`] makes one.
#[derive(Debug, PartialEq)]
pub struct Confirmed {
    action: IntegrationAction,
}

impl Confirmed {
    /// The consent a window gave in another process: the controller trusts its own user's
    /// session, and the minting stays inside this crate.
    pub(crate) const fn remote(action: IntegrationAction) -> Self {
        Self { action }
    }

    /// What the person agreed to.
    pub const fn action(&self) -> IntegrationAction {
        self.action
    }
}

/// Why [`IntegrationFlow::request`] declined.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowRefusal {
    /// A prompt is open or a change is running.
    Busy,
    /// The state does not offer that change (removing what is not installed).
    NotOffered,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Asking(IntegrationAction),
    Running,
}

/// The consent state machine of one integration row: ask, then run, never the
/// other way round.
#[derive(Clone, Debug, Default)]
pub struct IntegrationFlow {
    phase: Phase,
}

impl IntegrationFlow {
    /// Opens the consent prompt for `action`; nothing runs.
    pub fn request(
        &mut self,
        action: IntegrationAction,
        state: &IntegrationState,
    ) -> Result<(), FlowRefusal> {
        if self.phase != Phase::Idle {
            return Err(FlowRefusal::Busy);
        }
        if !state.actions().contains(&action) {
            return Err(FlowRefusal::NotOffered);
        }
        self.phase = Phase::Asking(action);
        Ok(())
    }

    /// The change the open prompt asks about.
    pub fn asking(&self) -> Option<IntegrationAction> {
        match self.phase {
            Phase::Asking(action) => Some(action),
            Phase::Idle | Phase::Running => None,
        }
    }

    /// The person said yes: the key to run the change the prompt asked about.
    /// `None` when no prompt is open, so a stray call changes nothing.
    pub fn confirm(&mut self) -> Option<Confirmed> {
        let Phase::Asking(action) = self.phase else {
            return None;
        };
        self.phase = Phase::Running;
        Some(Confirmed { action })
    }

    /// The person said no (or closed the prompt): nothing was changed.
    pub fn cancel(&mut self) {
        if matches!(self.phase, Phase::Asking(_)) {
            self.phase = Phase::Idle;
        }
    }

    /// Whether a change is running.
    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running)
    }

    /// The running change ended, well or not.
    pub fn finish(&mut self) {
        if self.is_running() {
            self.phase = Phase::Idle;
        }
    }
}

/// What a change did.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IntegrationOutcome {
    /// Activation succeeded in this session.
    Enabled,
    /// The next login loads the installed files.
    NextLogin,
    /// Files were installed but the desktop refused activation.
    NotEnabled(String),
    /// The files are gone; `cleanup_failures` are the shell steps that did not complete.
    Removed { cleanup_failures: Vec<String> },
}

/// The closed set of reasons a change fails.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IntegrationFault {
    /// The user's data directory could not be resolved.
    DataDirectoryUnknown,
    /// Reading, writing or deleting the files failed.
    Files,
    /// The worker that ran the change stopped before it answered.
    Interrupted,
}

impl IntegrationFault {
    /// The catalog id of the sentence that names the failure.
    pub const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::DataDirectoryUnknown => tessera_i18n::ids::UI_INTEGRATION_ERROR_DATA_DIRECTORY,
            Self::Files => tessera_i18n::ids::UI_INTEGRATION_ERROR_FILES,
            Self::Interrupted => tessera_i18n::ids::UI_INTEGRATION_ERROR_INTERRUPTED,
        }
    }
}

/// A failed change: the closed reason and the system detail. `Display` is the
/// fault's catalog id and the detail; [`error_text`] words it for a reader.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize)]
#[error("{}{}", fault.message_id().as_str(), detail_suffix(detail))]
pub struct IntegrationError {
    pub fault: IntegrationFault,
    pub detail: String,
}

/// `: detail`, or nothing when the failure has no system detail.
pub(crate) fn detail_suffix(detail: &str) -> String {
    if detail.is_empty() {
        String::new()
    } else {
        format!(": {detail}")
    }
}

/// What the application does for the UI: report the state, and change it with consent.
pub trait IntegrationProvider: Send + Sync {
    /// Reads the state now.
    fn status(&self) -> IntegrationStatus;

    /// Reads the state now for a decision that must not act on an older one; `None` when the
    /// provider could not answer. A provider whose [`status`](Self::status) is always live keeps
    /// the default.
    fn fresh_status(&self) -> Option<IntegrationStatus> {
        Some(self.status())
    }

    /// Runs the confirmed change. It may block: the UI calls it off its own thread.
    fn apply(&self, confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError>;
}

/// The result of one background change.
pub type IntegrationResult = Result<IntegrationOutcome, IntegrationError>;

/// How often the UI checks whether an integration change has ended.
pub const INTEGRATION_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// A change running on a worker thread; the UI polls it from its own timer.
pub struct IntegrationJob {
    receiver: Receiver<IntegrationResult>,
}

impl IntegrationJob {
    /// The result once the change ended, `None` while it runs.
    pub fn poll(&self) -> Option<IntegrationResult> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Self::interrupted())),
        }
    }

    /// Blocks until the change ended or `timeout` passed: the result, or `None` on the timeout.
    /// For callers that have no timer of their own to poll from.
    pub fn wait(&self, timeout: Duration) -> Option<IntegrationResult> {
        match self.receiver.recv_timeout(timeout) {
            Ok(result) => Some(result),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(Self::interrupted())),
        }
    }

    fn interrupted() -> IntegrationError {
        IntegrationError {
            fault: IntegrationFault::Interrupted,
            detail: String::new(),
        }
    }
}

/// The provider and the state it reported when the model was built.
#[derive(Clone)]
pub struct IntegrationHandle {
    provider: Arc<dyn IntegrationProvider>,
    status: IntegrationStatus,
}

impl IntegrationHandle {
    /// Wraps `provider`, reading its state once.
    pub fn new(provider: Arc<dyn IntegrationProvider>) -> Self {
        let status = provider.status();
        Self { provider, status }
    }

    /// A handle that reports `status` and acts through `provider`.
    pub(crate) fn with_status(
        provider: Arc<dyn IntegrationProvider>,
        status: IntegrationStatus,
    ) -> Self {
        Self { provider, status }
    }

    /// The provider this handle acts through.
    pub fn provider(&self) -> Arc<dyn IntegrationProvider> {
        Arc::clone(&self.provider)
    }

    /// The state when the model was built.
    pub fn status(&self) -> &IntegrationStatus {
        &self.status
    }

    /// Reads the state again, after a change.
    pub fn refresh(&self) -> IntegrationStatus {
        self.provider.status()
    }

    /// The state read now; `None` when the provider could not answer.
    pub fn fresh_status(&self) -> Option<IntegrationStatus> {
        self.provider.fresh_status()
    }

    /// Runs the confirmed change on a worker thread.
    pub fn spawn(&self, confirmed: Confirmed) -> IntegrationJob {
        let (sender, receiver) = mpsc::channel();
        let provider = Arc::clone(&self.provider);
        let spawned = std::thread::Builder::new()
            .name("tessera-integration".to_owned())
            .spawn(move || {
                // The receiver is gone when the window closed first: nobody to tell.
                let _ = sender.send(provider.apply(confirmed));
            });
        if let Err(error) = spawned {
            let (failed, receiver) = mpsc::channel();
            let _ = failed.send(Err(IntegrationError {
                fault: IntegrationFault::Interrupted,
                detail: error.to_string(),
            }));
            return IntegrationJob { receiver };
        }
        IntegrationJob { receiver }
    }
}

impl fmt::Debug for IntegrationHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IntegrationHandle")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl PartialEq for IntegrationHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.provider, &other.provider) && self.status == other.status
    }
}

/// The anchor of the group, the install button and the remove button.
pub const ANCHOR_GROUP: &str = "debug.integration";
pub const ANCHOR_INSTALL: &str = "debug.integration-install";
pub const ANCHOR_REMOVE: &str = "debug.integration-remove";

/// The catalog id of the button that runs `action` from `state`; an install over an
/// outdated copy is an update.
pub const fn action_label_id(
    action: IntegrationAction,
    state: &IntegrationState,
) -> tessera_i18n::Message {
    match (action, state) {
        (IntegrationAction::Install, IntegrationState::Outdated) => {
            tessera_i18n::ids::UI_INTEGRATION_ACTION_UPDATE
        }
        (IntegrationAction::Install, IntegrationState::Installed) => {
            tessera_i18n::ids::UI_INTEGRATION_ACTION_ENABLE
        }
        (IntegrationAction::Install, _) => tessera_i18n::ids::UI_INTEGRATION_ACTION_INSTALL,
        (IntegrationAction::Remove, _) => tessera_i18n::ids::UI_INTEGRATION_ACTION_REMOVE,
    }
}

/// The anchor of the button for `action`.
pub const fn action_anchor(action: IntegrationAction) -> &'static str {
    match action {
        IntegrationAction::Install => ANCHOR_INSTALL,
        IntegrationAction::Remove => ANCHOR_REMOVE,
    }
}

/// The sentence that reports a finished change of an integration of `kind`, including the
/// log-out-and-in advice the shell needs before it loads or unloads the extension.
pub fn outcome_text(
    kind: IntegrationKind,
    outcome: &IntegrationOutcome,
    localizer: &Localizer,
) -> String {
    match outcome {
        IntegrationOutcome::Enabled => localizer.text("ui-integration-result-on"),
        IntegrationOutcome::NextLogin => localizer.text("ui-integration-result-installed"),
        IntegrationOutcome::NotEnabled(detail) => localizer.text_with_pairs(
            kind.texts().not_enabled.as_str(),
            &[("detail", detail.clone())],
        ),
        IntegrationOutcome::Removed { cleanup_failures } if cleanup_failures.is_empty() => {
            kind.texts().removed.text(localizer)
        }
        IntegrationOutcome::Removed { cleanup_failures } => localizer.text_with_pairs(
            kind.texts().removed_warning.as_str(),
            &[("detail", cleanup_failures.join("; "))],
        ),
    }
}

/// The sentence that reports a failed change.
pub fn error_text(error: &IntegrationError, localizer: &Localizer) -> String {
    localizer.text_with_pairs(
        error.fault.message_id().as_str(),
        &[("detail", error.detail.clone())],
    )
}
