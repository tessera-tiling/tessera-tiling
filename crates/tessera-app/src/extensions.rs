// SPDX-License-Identifier: GPL-3.0-or-later
//! The ports an extension fills to add features to the core build.
//!
//! The core knows no extension: the composition root (`main`) hands [`Extensions`] to
//! [`crate::run`] or [`crate::run_gui`]. [`Extensions::none`] is the core build; a command
//! that only an extension runs is then refused with `error-command-unavailable`.

use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use tessera_core::commands::runs_in_extension;
use tessera_core::gate::{AllowAll, CommandGate, GateDecision};
use tessera_core::saved_session::{Launcher, UnsupportedLauncher};
use tessera_core::sync::folder::SyncFolder;
use tessera_core::{
    Command, CoreError, Effect, Session,
    commands::{Applied, apply_command},
};
use tessera_ui::Platform;
use tessera_ui::extension::{IconBundle, SectionContribution, register_icons};
use tessera_ui::preferences::McpToolRow;
use tessera_ui::preferences::navigation::{SectionDescriptor, register_sections};

use crate::platform::LoopWaker;
use crate::runtime::wakeup::WakeUnavailable;
use crate::{AppError, message_ids};

mod context_profiles;
mod custom_layouts;
mod mcp_listener;
mod pages;

pub use custom_layouts::{
    ActiveCustomLayout, CustomLayoutPort, Description, EvaluationOutcome, FinishedLayoutJob,
    LayoutResult, LayoutWaker, NoCustomLayouts, source_hash,
};

pub use context_profiles::{ContextProfilePort, NoContextProfiles, ObservedContext};
pub use mcp_listener::{McpListenerPort, McpUnavailable, NoMcpListener};
pub use pages::{
    NoPages, PageHost, PagePort, SyncComputer, SyncConflict, SyncFacts, TrayContribution,
    WindowSessionFacts,
};

/// Makes the custom-layout engine of one session.
pub type CustomLayoutsFactory = Rc<dyn Fn() -> Box<dyn CustomLayoutPort>>;

/// Makes the MCP listener of one session from the loop's wake channel.
pub type McpListenerFactory =
    Rc<dyn Fn(Result<LoopWaker, WakeUnavailable>) -> Box<dyn McpListenerPort>>;

/// Makes the context-profile follower of one session from the loop's wake channel.
pub type ContextProfilesFactory =
    Rc<dyn Fn(Result<LoopWaker, WakeUnavailable>) -> Box<dyn ContextProfilePort>>;

/// Makes the launcher a restore of one session starts missing applications with.
pub type SessionLauncherFactory = Rc<dyn Fn() -> Rc<dyn Launcher>>;

/// Opens the sync folder at a chosen path, as one machine id sees it; `None`
/// when the build has no folder mechanism.
pub type SyncFolderFactory = Rc<dyn Fn(&Path, &str) -> Option<Box<dyn SyncFolder>>>;

/// Runs commands that the core does not run itself.
pub trait CommandHandler {
    /// Whether this handler runs `command`.
    fn handles(&self, command: &Command) -> bool;
    /// Runs `command` on `session` in place of the reducer, returning the effects
    /// to perform. On [`Err`] the session is unchanged.
    fn run(&self, session: &mut Session, command: Command) -> Result<Vec<Effect>, CoreError>;
    /// Refuses `command`, before any effect, unless `license` lets `access` run it.
    /// A handler that sells nothing allows every command it runs.
    fn admit(
        &self,
        _license: &dyn LicensePort,
        _access: &LicenseState,
        _command: &Command,
    ) -> Result<(), AppError> {
        Ok(())
    }
}

/// A service that lives as long as the controller: started before the session
/// serves its first event, stopped after the last one.
pub trait DaemonService {
    /// Starts the service; an error stops the controller start.
    fn start(&self) -> Result<(), AppError>;
    /// Stops the service. It is called once, only after a successful `start`.
    fn stop(&self);
}

/// A subcommand of the `tessera` executable.
pub trait CliContribution {
    /// The first argument that selects this subcommand.
    fn subcommand(&self) -> &'static str;
    /// Runs the subcommand with the arguments after its name, writing to `out`.
    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError>;
    /// The usage lines `tessera --help` lists for the subcommand, one per line, in the
    /// language of `localizer`.
    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String;
}

/// A change of the licence key that the user asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LicenseChange<'a> {
    /// Verify this key, take a seat for it and store it; an empty text activates the stored key.
    Activate(&'a str),
    /// Release this installation's seat; the key stays.
    Deactivate,
    /// Delete the stored key.
    Remove,
}

/// The access a licence port resolved for the session. The core never reads it: it
/// hands it back to the port that wrote it.
pub type LicenseState = serde_json::Value;

/// Whether a feature an extension grants can be used in this session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FeatureGate {
    /// The feature can be used.
    Available,
    /// The feature is supported but the current licence does not grant it.
    Locked,
    /// The feature is not offered: it is not shown.
    #[default]
    Unsupported,
}

pub use tessera_ui::extension::{Feature, FeatureSet};

/// What the licence asks of the session it follows.
pub trait LicenseHost {
    /// The access the session has now.
    fn access(&self) -> &LicenseState;
    /// Reads the licence again and puts the access it gives in force.
    fn reload_license(&mut self);
    /// Reports a failure the user does not wait for.
    fn report(&self, error: &AppError);
    /// `error` in the language of the session, for an answer the licence keeps in its access.
    fn text(&self, error: &AppError) -> String;
}

/// The licence port: the Pro access a build resolves, and what refuses a feature
/// that access does not allow. The core build has none ([`NoLicense`]).
///
/// Pattern: Strategy, with a Null Object for the core build.
pub trait LicensePort {
    /// The features granted by this snapshot.
    fn granted(&self, _access: &LicenseState) -> FeatureSet {
        FeatureSet::default()
    }
    /// The access the licence gives on `platform` now; an error when the licence file
    /// cannot be located.
    fn access(&self, platform: Option<Platform>) -> Result<LicenseState, AppError>;
    /// Whether `access` lets the session use `feature`.
    fn gate(&self, access: &LicenseState, feature: Feature) -> FeatureGate;
    /// Refuses `feature` unless `access` allows it, with the exit status the licence chose.
    fn require(&self, access: &LicenseState, feature: Feature) -> Result<(), AppError>;
    /// Applies `change` to the stored key on `platform`. It never waits for a server: a change
    /// that asks one answers `Ok` once the request started, and [`Self::access`] tells the rest.
    fn change(&self, platform: Option<Platform>, change: LicenseChange<'_>)
    -> Result<(), AppError>;
    /// What a `ReloadAccess` control request answers about `access`; `None` without a licence.
    fn report(&self, access: &LicenseState) -> Option<serde_json::Value>;
    /// Notes the seat the stored key holds, after the access was read again.
    fn plan(&self) {}
    /// One poll of the licence at monotonic time `now`, for the session `host`.
    fn follow(&self, _now: Instant, _host: &mut dyn LicenseHost) {}
    /// When the licence next needs a poll, given the session's `access`.
    fn deadline(&self, _now: Instant, _access: &LicenseState) -> Option<Instant> {
        None
    }
}

/// The licence of the core build: it grants nothing, and refuses every feature
/// that access does not allow with `error-command-unavailable`. Its access is one
/// [`FeatureGate`] for every feature (locked), so a fixture can grant a session
/// the features without a licence.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLicense;

impl LicensePort for NoLicense {
    fn access(&self, _platform: Option<Platform>) -> Result<LicenseState, AppError> {
        Ok(uniform_state(crate::extensions::FeatureGate::Locked))
    }

    fn granted(&self, access: &LicenseState) -> FeatureSet {
        [
            Feature::CUSTOM_LAYOUTS,
            Feature::CONTEXT_PROFILES,
            Feature::WINDOW_SESSIONS,
            Feature::CONFIG_SYNC,
        ]
        .into_iter()
        .filter(|feature| self.gate(access, *feature) == FeatureGate::Available)
        .collect()
    }

    fn gate(&self, access: &LicenseState, _feature: Feature) -> FeatureGate {
        uniform_gate(access)
    }

    fn require(&self, access: &LicenseState, feature: Feature) -> Result<(), AppError> {
        match self.gate(access, feature) {
            FeatureGate::Available => Ok(()),
            FeatureGate::Locked | FeatureGate::Unsupported => {
                Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
            }
        }
    }

    fn change(
        &self,
        _platform: Option<Platform>,
        _change: LicenseChange<'_>,
    ) -> Result<(), AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn report(&self, _access: &LicenseState) -> Option<serde_json::Value> {
        None
    }
}

/// The access that gives every feature `gate`, as [`NoLicense`] reads it.
pub fn uniform_state(gate: FeatureGate) -> LicenseState {
    serde_json::to_value(gate).unwrap_or_default()
}

/// The gate a [`uniform_state`] access gives every feature; locked for any other value.
pub fn uniform_gate(access: &LicenseState) -> FeatureGate {
    serde_json::from_value(access.clone()).unwrap_or(FeatureGate::Locked)
}

/// What the extensions of this build contribute. The core build has none.
#[derive(Clone)]
pub struct Extensions {
    /// Decides, before any effect, whether a command may run.
    pub(crate) gate: Rc<dyn CommandGate>,
    /// The handlers of the commands the core does not run itself.
    pub(crate) handlers: Vec<Rc<dyn CommandHandler>>,
    /// The services the controller starts and stops.
    pub(crate) services: Vec<Rc<dyn DaemonService>>,
    /// The subcommands added to `tessera`.
    pub(crate) cli: Vec<Rc<dyn CliContribution>>,
    /// The licence that resolves the Pro access.
    pub(crate) license: Rc<dyn LicensePort>,
    /// Makes the custom-layout engine of each session.
    pub(crate) custom_layouts: CustomLayoutsFactory,
    /// Makes the MCP listener of each session.
    pub(crate) mcp_listener: McpListenerFactory,
    /// Makes the context-profile follower of each session.
    pub(crate) context_profiles: ContextProfilesFactory,
    /// Makes the launcher of each session's window-session restores.
    pub(crate) session_launcher: SessionLauncherFactory,
    /// Opens the folder that configuration sync publishes to.
    pub(crate) sync_folder: SyncFolderFactory,
    /// The MCP tools the preferences offer to allow.
    pub(crate) mcp_tools: Rc<[McpToolRow]>,
    /// The Preferences sections this build adds to the core ones.
    pub(crate) sections: &'static [&'static SectionDescriptor],
    /// The pages of the added sections.
    pub(crate) section_pages: Vec<std::sync::Arc<dyn SectionContribution>>,
    /// The state of the added pages and the changes they send.
    pub(crate) pages: Rc<dyn PagePort>,
    /// The entries this build adds to the tray menu.
    pub(crate) tray: Vec<Rc<dyn TrayContribution>>,
    /// The icons of the added sections and entries.
    pub(crate) icons: IconBundle,
}

impl Extensions {
    /// The core build: every core command allowed, no extension command, service or subcommand.
    pub fn none() -> Self {
        Self {
            gate: Rc::new(AllowAll),
            handlers: Vec::new(),
            services: Vec::new(),
            cli: Vec::new(),
            license: Rc::new(NoLicense),
            custom_layouts: Rc::new(|| Box::new(NoCustomLayouts)),
            mcp_listener: Rc::new(|_| Box::new(NoMcpListener::new(McpUnavailable::NotInBuild))),
            context_profiles: Rc::new(|_| Box::new(NoContextProfiles)),
            session_launcher: Rc::new(|| Rc::new(UnsupportedLauncher)),
            sync_folder: Rc::new(|_, _| None),
            mcp_tools: Rc::new([]),
            sections: &[],
            section_pages: Vec::new(),
            pages: Rc::new(NoPages),
            tray: Vec::new(),
            icons: IconBundle::default(),
        }
    }

    /// The same build, with `gate` deciding before any effect.
    pub fn with_gate(self, gate: impl CommandGate + 'static) -> Self {
        Self {
            gate: Rc::new(gate),
            ..self
        }
    }

    /// The same build, with `handler` running the commands it claims.
    pub fn with_handler(mut self, handler: impl CommandHandler + 'static) -> Self {
        self.handlers.push(Rc::new(handler));
        self
    }

    /// The same build, with `service` started after the services already added.
    pub fn with_service(mut self, service: impl DaemonService + 'static) -> Self {
        self.services.push(Rc::new(service));
        self
    }

    /// The same build, with the subcommand `contribution` added to `tessera`.
    pub fn with_subcommand(mut self, contribution: impl CliContribution + 'static) -> Self {
        self.cli.push(Rc::new(contribution));
        self
    }

    /// The same build, with `license` resolving the Pro access.
    pub fn with_license(self, license: impl LicensePort + 'static) -> Self {
        Self {
            license: Rc::new(license),
            ..self
        }
    }

    /// The same build, with `factory` making the custom-layout engine of each session.
    pub fn with_custom_layouts(
        self,
        factory: impl Fn() -> Box<dyn CustomLayoutPort> + 'static,
    ) -> Self {
        Self {
            custom_layouts: Rc::new(factory),
            ..self
        }
    }

    /// A new custom-layout engine for one session.
    pub(crate) fn custom_layouts(&self) -> Box<dyn CustomLayoutPort> {
        (self.custom_layouts)()
    }

    /// The same build, with `factory` making the MCP listener of each session.
    pub fn with_mcp_listener(
        self,
        factory: impl Fn(Result<LoopWaker, WakeUnavailable>) -> Box<dyn McpListenerPort> + 'static,
    ) -> Self {
        Self {
            mcp_listener: Rc::new(factory),
            ..self
        }
    }

    /// A new MCP listener for one session, woken through `waker`.
    pub fn mcp_listener(
        &self,
        waker: Result<LoopWaker, WakeUnavailable>,
    ) -> Box<dyn McpListenerPort> {
        (self.mcp_listener)(waker)
    }

    /// The same build, with `factory` making the context-profile follower of each session.
    pub fn with_context_profiles(
        self,
        factory: impl Fn(Result<LoopWaker, WakeUnavailable>) -> Box<dyn ContextProfilePort> + 'static,
    ) -> Self {
        Self {
            context_profiles: Rc::new(factory),
            ..self
        }
    }

    /// A new context-profile follower for one session, woken through `waker`.
    pub fn context_profiles(
        &self,
        waker: Result<LoopWaker, WakeUnavailable>,
    ) -> Box<dyn ContextProfilePort> {
        (self.context_profiles)(waker)
    }

    /// The same build, with `factory` making the launcher of each session's restores.
    pub fn with_session_launcher(self, factory: impl Fn() -> Rc<dyn Launcher> + 'static) -> Self {
        Self {
            session_launcher: Rc::new(factory),
            ..self
        }
    }

    /// A new launcher for one session's restores; the core build launches nothing.
    pub fn session_launcher(&self) -> Rc<dyn Launcher> {
        (self.session_launcher)()
    }

    /// The same build, with `factory` opening the sync folder; the core build
    /// opens none, so sync stays off.
    pub fn with_sync_folder(
        self,
        factory: impl Fn(&Path, &str) -> Option<Box<dyn SyncFolder>> + 'static,
    ) -> Self {
        Self {
            sync_folder: Rc::new(factory),
            ..self
        }
    }

    /// The same build, offering `tools` in the preferences' MCP tool list.
    pub fn with_mcp_tools(self, tools: impl IntoIterator<Item = McpToolRow>) -> Self {
        Self {
            mcp_tools: tools.into_iter().collect(),
            ..self
        }
    }

    /// The same build, with the Preferences `sections` added to the core ones and `pages`
    /// building their pages.
    pub fn with_sections(
        self,
        sections: &'static [&'static SectionDescriptor],
        pages: impl IntoIterator<Item = std::sync::Arc<dyn SectionContribution>>,
    ) -> Self {
        Self {
            sections,
            section_pages: pages.into_iter().collect(),
            ..self
        }
    }

    /// The same build, with `pages` filling the state of the added pages and applying their
    /// changes.
    pub fn with_pages(self, pages: impl PagePort + 'static) -> Self {
        Self {
            pages: Rc::new(pages),
            ..self
        }
    }

    /// The same build, with the entries of `contribution` added to the tray menu after the ones
    /// already added.
    pub fn with_tray(mut self, contribution: impl TrayContribution + 'static) -> Self {
        self.tray.push(Rc::new(contribution));
        self
    }

    /// The same build, shipping the icons of `bundle` for its sections and entries.
    pub fn with_icons(self, bundle: IconBundle) -> Self {
        Self {
            icons: bundle,
            ..self
        }
    }

    /// The tray menu entries this build adds, in the order they were added.
    pub fn tray(&self) -> &[Rc<dyn TrayContribution>] {
        &self.tray
    }

    /// The pages of the sections this build adds, for the session of each Preferences window.
    pub fn section_pages(&self) -> &[std::sync::Arc<dyn SectionContribution>] {
        &self.section_pages
    }

    /// Makes the sections and icons this build adds known to the process, before any window
    /// lists or draws them.
    pub(crate) fn register_ui(&self) -> Result<(), AppError> {
        if !self.sections.is_empty() {
            register_sections(self.sections)
                // A slug clash is a build defect; its text names the slug for the report.
                .map_err(|error| {
                    AppError::with_detail(message_ids::LIFECYCLE, error.to_string())
                })?;
        }
        if !self.icons.icons.is_empty() {
            register_icons(self.icons).map_err(|error| {
                AppError::with_detail(message_ids::LIFECYCLE, error.to_string())
            })?;
        }
        Ok(())
    }

    /// The MCP tools this build offers, in the order the preferences list them.
    pub fn mcp_tools(&self) -> &[McpToolRow] {
        &self.mcp_tools
    }

    /// The licence of this build.
    pub fn license(&self) -> &dyn LicensePort {
        self.license.as_ref()
    }

    /// Whether the core build must refuse `command`: it belongs to an extension
    /// (a Pro feature) and no handler of this build runs it.
    pub(crate) fn lacks_handler(&self, command: &Command) -> bool {
        runs_in_extension(command) && self.handler(command).is_none()
    }

    /// The handler of this build that runs `command`, if one does.
    pub(crate) fn handler(&self, command: &Command) -> Option<&dyn CommandHandler> {
        self.handlers
            .iter()
            .find(|handler| handler.handles(command))
            .map(|handler| handler.as_ref())
    }

    /// Runs `command` on `state` by the one route every input takes: the handler of this build
    /// that runs it, else the reducer.
    pub(crate) fn run_command(
        &self,
        state: &mut Session,
        command: Command,
    ) -> Result<Applied, CoreError> {
        match self.handler(&command) {
            Some(handler) => {
                let before = state.clone();
                let effects = handler.run(state, command)?;
                Ok(Applied::between(&before, state, effects))
            }
            None => apply_command(state, command),
        }
    }

    /// The contribution that runs the subcommand `name`, if one does.
    pub fn subcommand(&self, name: &str) -> Option<&dyn CliContribution> {
        self.cli
            .iter()
            .find(|contribution| contribution.subcommand() == name)
            .map(|contribution| contribution.as_ref())
    }

    /// The usage lines of the added subcommands, in the order they were added.
    pub(crate) fn usage(&self, localizer: &tessera_i18n::Localizer) -> Vec<String> {
        self.cli
            .iter()
            .flat_map(|contribution| {
                let usage = contribution.usage(localizer);
                usage.lines().map(str::to_owned).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Starts every service in order, runs `serve`, then stops them in reverse order.
    /// A service that fails to start stops the ones already started, and `serve` never runs.
    pub fn serve<T>(&self, serve: impl FnOnce() -> T) -> Result<T, AppError> {
        for (started, service) in self.services.iter().enumerate() {
            if let Err(error) = service.start() {
                self.services[..started]
                    .iter()
                    .rev()
                    .for_each(|service| service.stop());
                return Err(error);
            }
        }
        let served = serve();
        self.services
            .iter()
            .rev()
            .for_each(|service| service.stop());
        Ok(served)
    }

    /// The extension gate's decision.
    pub(crate) fn decide(&self, command: &Command) -> GateDecision {
        self.gate.decide(command)
    }
}

#[cfg(test)]
mod tests {

    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui_test_support::assert_eq;
    use tessera_ui_test_support::test_support::extension::{
        CLASHING_SECTIONS, FAKE_ICONS, FAKE_SECTION, FAKE_SECTIONS, FakeSection,
    };

    use super::Extensions;
    use crate::message_ids;

    #[test]
    fn the_added_sections_are_registered_with_their_pages() {
        let extensions = Extensions::none().with_sections(
            &FAKE_SECTIONS,
            [std::sync::Arc::new(FakeSection)
                as std::sync::Arc<
                    dyn tessera_ui::extension::SectionContribution,
                >],
        );
        extensions.register_ui().expect("the slug is free");
        assert!(SectionId::all().contains(&FAKE_SECTION));
        assert_eq!(extensions.section_pages().len(), 1);
    }

    #[test]
    fn the_added_icons_are_registered() {
        Extensions::none()
            .with_icons(FAKE_ICONS)
            .register_ui()
            .expect("the icons register once");
        assert_eq!(tessera_ui::extension::registered_icons(), FAKE_ICONS);
    }

    #[test]
    fn a_clashing_section_stops_the_start() {
        let error = Extensions::none()
            .with_sections(&CLASHING_SECTIONS, [])
            .register_ui()
            .expect_err("the slug is a core slug");
        assert_eq!(error.message_id(), message_ids::LIFECYCLE);
    }
}
