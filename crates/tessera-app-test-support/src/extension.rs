// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake extension: the doubles of every `tessera_app::Extensions` port.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use tessera_app::Feature;
use tessera_app::FeatureGate;
use tessera_app::{
    AppError, CliContribution, CommandHandler, DaemonService, LicenseChange, LicensePort,
};
use tessera_core::gate::{CommandGate, GateDecision, GateRefusal};
use tessera_core::{Command, CoreError, Effect, Session};
use tessera_i18n::ids;
use tessera_ui::Platform;

/// Claims the commands equal to one of its own and runs them without effect.
pub struct FakeHandler(pub Vec<Command>);

impl CommandHandler for FakeHandler {
    fn handles(&self, command: &Command) -> bool {
        self.0.contains(command)
    }

    fn run(&self, _session: &mut Session, _command: Command) -> Result<Vec<Effect>, CoreError> {
        Ok(Vec::new())
    }
}

/// Refuses every command with one message id.
pub struct RefusingGate(pub &'static str);

impl CommandGate for RefusingGate {
    fn decide(&self, _command: &Command) -> GateDecision {
        GateDecision::Refused(GateRefusal {
            message_id: self.0,
            exit_status: 1,
        })
    }
}

/// A service that records `start <name>` and `stop <name>` in a shared log, and
/// fails to start with `failure` when it holds one.
pub struct FakeService {
    pub name: &'static str,
    pub log: Rc<RefCell<Vec<String>>>,
    pub failure: Option<tessera_i18n::Message>,
}

impl DaemonService for FakeService {
    fn start(&self) -> Result<(), AppError> {
        self.log.borrow_mut().push(format!("start {}", self.name));
        self.failure.map_or(Ok(()), |id| Err(AppError::new(id)))
    }

    fn stop(&self) {
        self.log.borrow_mut().push(format!("stop {}", self.name));
    }
}

/// A subcommand that writes its arguments, one per line.
pub struct EchoSubcommand(pub &'static str);

impl CliContribution for EchoSubcommand {
    fn subcommand(&self) -> &'static str {
        self.0
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        for argument in arguments {
            writeln!(out, "{argument}").expect("an in-memory writer");
        }
        Ok(())
    }

    fn usage(&self, _localizer: &tessera_i18n::Localizer) -> String {
        format!("{} <argument>...", self.0)
    }
}

/// A licence that grants a fixed access and refuses what it does not allow the
/// way the official licence does: exit status 4 for a locked feature. Its access is
/// one gate for every feature ([`tessera_app::uniform_state`]).
pub struct FakeLicense(pub tessera_app::LicenseState);

impl LicensePort for FakeLicense {
    fn access(&self, _platform: Option<Platform>) -> Result<tessera_app::LicenseState, AppError> {
        Ok(self.0.clone())
    }

    fn granted(&self, access: &tessera_app::LicenseState) -> tessera_ui::extension::FeatureSet {
        [
            Feature::CUSTOM_LAYOUTS,
            Feature::WINDOW_SESSIONS,
            Feature::CONFIG_SYNC,
            Feature::CONTEXT_PROFILES,
            Feature("fake-extension"),
        ]
        .into_iter()
        .filter(|feature| self.gate(access, *feature) == FeatureGate::Available)
        .collect()
    }

    fn gate(&self, access: &tessera_app::LicenseState, _feature: Feature) -> FeatureGate {
        tessera_app::uniform_gate(access)
    }

    fn require(
        &self,
        access: &tessera_app::LicenseState,
        feature: Feature,
    ) -> Result<(), AppError> {
        match self.gate(access, feature) {
            FeatureGate::Available => Ok(()),
            FeatureGate::Locked => {
                Err(AppError::new(ids::ERROR_PRO_REQUIRED).with_exit_status(Some(4)))
            }
            FeatureGate::Unsupported => Err(AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE)),
        }
    }

    fn change(
        &self,
        _platform: Option<Platform>,
        _change: LicenseChange<'_>,
    ) -> Result<(), AppError> {
        Err(AppError::new(ids::ERROR_COMMAND_UNAVAILABLE))
    }

    fn report(&self, _access: &tessera_app::LicenseState) -> Option<serde_json::Value> {
        None
    }
}

/// An entry that fails the test if called without its feature.
pub struct FakeTrayEntry;
impl tessera_app::TrayContribution for FakeTrayEntry {
    fn requires(&self) -> Feature {
        Feature("fake-extension")
    }
    fn entries(
        &self,
        menu: &tessera_ui::toolkit::id::NodeId,
        host: &dyn tessera_app::PageHost,
    ) -> Vec<tessera_ui::toolkit::component::TreeNode> {
        use tessera_ui::toolkit::component::{NodeKind, TreeNode};
        assert_eq!(host.gate(self.requires()), FeatureGate::Available);
        vec![
            TreeNode::new(menu.child("fake-extension-entry"), NodeKind::MenuItem).with_action(
                tessera_ui::tray::TrayAction::OpenPage(
                    tessera_ui::preferences::navigation::SectionId::About,
                ),
            ),
        ]
    }
}

/// A page port that detects even a discarded state request without a grant.
pub struct FakePagePort;
impl tessera_app::PagePort for FakePagePort {
    fn state(
        &self,
        section: tessera_ui::preferences::navigation::SectionId,
        host: &dyn tessera_app::PageHost,
    ) -> Option<serde_json::Value> {
        assert_eq!(host.gate(Feature("fake-extension")), FeatureGate::Available);
        Some(serde_json::Value::String(section.id().into()))
    }

    fn apply(
        &self,
        _: &mut dyn tessera_app::PageHost,
        _: tessera_ui::preferences::navigation::SectionId,
        _: serde_json::Value,
    ) -> Result<(), AppError> {
        unreachable!("the visibility test sends no changes")
    }
}
