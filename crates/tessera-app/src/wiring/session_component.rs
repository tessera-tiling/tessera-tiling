// SPDX-License-Identifier: GPL-3.0-or-later
//! The seam the session's followers move behind: a component states what it
//! does on a tick, on a configuration change and at shutdown, and reaches the
//! session only through the borrows of [`SessionContext`].

use tessera_core::Command;

use super::Clock;
use super::config_store::ConfigStore;
use super::diagnostics::Diagnostics;
use crate::AppError;

/// What a component may touch, built by `App` for each call. It carries no
/// backend and no UI handle; a component that needs more gets a named field.
pub(super) struct SessionContext<'a> {
    /// The session's time source.
    pub clock: &'a dyn Clock,
    /// The configuration file and the configuration in effect (read it through
    /// [`Self::config`]); the place a component persists.
    pub store: &'a mut ConfigStore,
    /// Where a component records a failure it reports but does not repair.
    #[expect(dead_code, reason = "no component records a failure yet")]
    pub diagnostics: &'a mut Diagnostics,
    /// The commands a component asks for; `App` applies them in order after
    /// the call, through the one command entry.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "no component asks for a command yet")
    )]
    pub commands: &'a mut Vec<Command>,
}

impl SessionContext<'_> {
    /// The configuration in effect.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "no component reads the configuration yet")
    )]
    pub fn config(&self) -> &tessera_config::AppConfig {
        &self.store.config
    }
}

/// A follower of the session. `App` holds each as a named field and calls them
/// in one fixed order; the trait makes the lifecycle uniform and testable.
pub(super) trait SessionComponent {
    /// One poll of the session.
    fn tick(&mut self, ctx: &mut SessionContext<'_>) -> Result<(), AppError>;

    /// The configuration was read again from its file.
    fn on_config_changed(&mut self, _ctx: &mut SessionContext<'_>) {}

    /// The session ends; the components shut down in the reverse of tick order.
    fn shut_down(&mut self, _ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
        Ok(())
    }
}

/// Shuts `components` down in the reverse of their order. Every one runs even
/// when an earlier one failed; the failures come back in the order they happened.
pub(super) fn shut_down_reversed(
    components: &mut [&mut dyn SessionComponent],
    ctx: &mut SessionContext<'_>,
) -> Vec<AppError> {
    components
        .iter_mut()
        .rev()
        .filter_map(|component| component.shut_down(ctx).err())
        .collect()
}

/// A context over owned parts, for tests that drive a component without a session.
#[cfg(test)]
pub(super) struct FakeSessionContext {
    pub clock: tessera_backend::operation::SystemClock,
    pub store: ConfigStore,
    pub diagnostics: Diagnostics,
    pub commands: Vec<Command>,
    _dir: tempfile::TempDir,
}

#[cfg(test)]
impl FakeSessionContext {
    /// A context over the default configuration in a private directory.
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("private directory");
        let (store, _) = ConfigStore::load(
            dir.path().join("tessera.yml"),
            &tessera_config::ConfigOverrides::default(),
        )
        .expect("default configuration");
        Self {
            clock: tessera_backend::operation::SystemClock,
            store,
            diagnostics: Diagnostics::default(),
            commands: Vec::new(),
            _dir: dir,
        }
    }

    pub fn context(&mut self) -> SessionContext<'_> {
        SessionContext {
            clock: &self.clock,
            store: &mut self.store,
            diagnostics: &mut self.diagnostics,
            commands: &mut self.commands,
        }
    }
}

#[cfg(test)]
mod tests {
    use tessera_app_test_support::assert_eq;

    use super::*;

    struct Counting(u32);

    impl SessionComponent for Counting {
        fn tick(&mut self, ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
            self.0 += 1;
            ctx.commands.push(Command::ToggleTiling);
            Ok(())
        }
    }

    #[test]
    fn a_component_runs_against_the_fake_context_and_asks_for_commands() {
        let mut fake = FakeSessionContext::new();
        let mut component = Counting(0);
        component.tick(&mut fake.context()).unwrap();
        component.on_config_changed(&mut fake.context());
        assert!(component.shut_down(&mut fake.context()).is_ok());
        assert_eq!(component.0, 1);
        assert_eq!(fake.commands, vec![Command::ToggleTiling]);
        assert!(fake.context().config().tiling_enabled);
    }

    /// Asks for `command` when it shuts down, then fails if `fails`.
    struct Stopping {
        command: Command,
        fails: bool,
    }

    impl SessionComponent for Stopping {
        fn tick(&mut self, _ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
            Ok(())
        }

        fn shut_down(&mut self, ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
            ctx.commands.push(self.command.clone());
            if self.fails {
                return Err(AppError::new(
                    tessera_i18n::ids::ERROR_ACCESS_STORE_UNAVAILABLE,
                ));
            }
            Ok(())
        }
    }

    #[test]
    fn shut_down_runs_in_reverse_order_past_a_failing_component() {
        let mut fake = FakeSessionContext::new();
        let mut first = Stopping {
            command: Command::FocusMain,
            fails: false,
        };
        let mut failing = Stopping {
            command: Command::SwapMain,
            fails: true,
        };
        let mut last = Stopping {
            command: Command::Relaunch,
            fails: false,
        };

        let failures = shut_down_reversed(
            &mut [&mut first, &mut failing, &mut last],
            &mut fake.context(),
        );

        assert_eq!(
            failures
                .iter()
                .map(AppError::message_id)
                .collect::<Vec<_>>(),
            vec![tessera_i18n::ids::ERROR_ACCESS_STORE_UNAVAILABLE]
        );
        assert_eq!(
            fake.commands,
            vec![Command::Relaunch, Command::SwapMain, Command::FocusMain]
        );
    }
}
