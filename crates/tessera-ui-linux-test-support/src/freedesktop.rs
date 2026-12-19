// SPDX-License-Identifier: GPL-3.0-or-later
//! The one configurable [`ServiceManager`] test double: it records every command, answers
//! `systemctl --user` queries without touching the host, and is `Sync`, as the
//! `Send + Sync` autostart provider contract requires.
//!
//! Pattern: none; a test double of the freedesktop mechanism adapter.

use std::sync::{LazyLock, Mutex, MutexGuard};

use tessera_ui_platform_freedesktop::autostart::{
    ServiceError, ServiceManager, ShippedFiles, UNIT,
};

/// The shipped files the autostart tests install from, instead of the host's.
pub static SHIPPED: LazyLock<ShippedFiles> = LazyLock::new(|| {
    use tessera_ui::autostart::{AUTOSTART_ARG, CONTROLLER_PROGRAM};
    use tessera_ui::{APP_NAME, APPLICATION_ID};

    ShippedFiles {
        unit: format!(
            "[Unit]\nDescription={APP_NAME} test unit\nPartOf=graphical-session.target\nConditionEnvironment=DISPLAY\n\n[Service]\nType=notify\nExecStart=/usr/bin/{CONTROLLER_PROGRAM} {AUTOSTART_ARG}\nNoNewPrivileges=yes\n\n[Install]\nWantedBy=graphical-session.target\n"
        )
        .into(),
        autostart_entry_name: format!("{APPLICATION_ID}-autostart.desktop").into(),
        autostart_entry: format!(
            "[Desktop Entry]\nType=Application\nName={APP_NAME}\nIcon={APPLICATION_ID}\nExec={CONTROLLER_PROGRAM} {AUTOSTART_ARG}\n"
        )
        .into(),
        menu_entry_name: format!("{APPLICATION_ID}.desktop").into(),
        menu_entry: format!(
            "[Desktop Entry]\nType=Application\nName={APP_NAME}\nIcon={APPLICATION_ID}\nExec={CONTROLLER_PROGRAM} --preferences\n"
        )
        .into(),
    }
});

/// A `RefCell` look-alike that is `Sync`.
#[derive(Default)]
pub struct SyncCell<T>(Mutex<T>);

impl<T> SyncCell<T> {
    /// Locks the value for reading.
    pub fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap()
    }

    /// Locks the value for writing.
    pub fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap()
    }
}

/// What a failing run reports unless the test names its own.
pub const SIMULATED_FAILURE: &str = "simulated systemctl failure";

/// The runs that fail, and how.
struct Failure {
    /// The subcommand that fails; `None` fails every run.
    subcommand: Option<&'static str>,
    error: ServiceError,
}

#[derive(Default)]
struct State {
    /// Whether the unit is enabled; unknown until a test sets it or an
    /// `enable`/`disable` run changes it.
    enabled: Option<bool>,
    /// Answer of the next query, whatever it asks.
    scripted_query: Option<Result<String, ServiceError>>,
    /// Answer of the next `unit_exists`.
    scripted_unit_exists: Option<bool>,
}

#[derive(Default)]
pub struct FakeServiceManager {
    /// Every command run so far, in order.
    pub executed: SyncCell<Vec<Vec<String>>>,
    state: Mutex<State>,
    failing: Option<Failure>,
    /// `enable`/`disable` are delivered and recorded but change nothing: a
    /// manager that accepts a request and does not apply it.
    ignores_changes: bool,
    /// Fixed answers by first query argument, after the scripted one and
    /// before the tracked `is-enabled` state.
    answers: Vec<(&'static str, &'static str)>,
    /// A query nobody answered panics instead of returning an empty answer.
    strict: bool,
}

impl FakeServiceManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// The unit starts out enabled or disabled.
    pub fn with_enabled(enabled: bool) -> Self {
        let manager = Self::default();
        manager.state.lock().unwrap().enabled = Some(enabled);
        manager
    }

    /// The next query answers `response`.
    pub fn with_query(response: Result<String, ServiceError>) -> Self {
        let manager = Self::default();
        manager.state.lock().unwrap().scripted_query = Some(response);
        manager
    }

    /// The next `unit_exists` answers `exists`.
    pub fn with_unit_exists(exists: bool) -> Self {
        let manager = Self::default();
        manager.state.lock().unwrap().scripted_unit_exists = Some(exists);
        manager
    }

    /// Answers every query whose first argument is `command` with `answer`.
    pub fn answering(mut self, command: &'static str, answer: &'static str) -> Self {
        self.answers.push((command, answer));
        self
    }

    /// systemd knows the unit: `show` names its fragment path.
    pub fn installed(self) -> Self {
        self.answering("show", "/usr/lib/systemd/user/tessera.service\n")
    }

    /// Panics on a query nobody answered.
    pub fn strict(mut self) -> Self {
        self.strict = true;
        self
    }

    /// `subcommand` fails with the simulated systemctl failure.
    pub fn failing_on(self, subcommand: &'static str) -> Self {
        self.failing(Some(subcommand), SIMULATED_FAILURE)
    }

    /// Runs of `subcommand` (every run when `None`) fail with `detail`.
    pub fn failing(self, subcommand: Option<&'static str>, detail: &'static str) -> Self {
        self.failing_with(subcommand, ServiceError::Detail(detail.to_owned()))
    }

    /// Runs of `subcommand` (every run when `None`) fail with `error`.
    pub fn failing_with(mut self, subcommand: Option<&'static str>, error: ServiceError) -> Self {
        self.failing = Some(Failure { subcommand, error });
        self
    }

    /// `enable` and `disable` succeed without changing the unit.
    pub fn ignoring_changes(mut self) -> Self {
        self.ignores_changes = true;
        self
    }

    /// Every run fails with `detail`, and no query is expected.
    pub fn failing_every_run(self, detail: &'static str) -> Self {
        self.failing(None, detail).strict()
    }
}

impl ServiceManager for FakeServiceManager {
    fn run(&self, args: &[&str]) -> Result<(), ServiceError> {
        self.executed
            .borrow_mut()
            .push(args.iter().map(|arg| arg.to_string()).collect());
        let mut state = self.state.lock().unwrap();
        if let Some(failure) = &self.failing
            && failure
                .subcommand
                .is_none_or(|subcommand| Some(subcommand) == args.first().copied())
        {
            return Err(failure.error.clone());
        }
        if !self.ignores_changes {
            match args {
                ["enable", UNIT] => state.enabled = Some(true),
                ["disable", UNIT] => state.enabled = Some(false),
                _ => {}
            }
        }
        Ok(())
    }

    fn query(&self, args: &[&str]) -> Result<String, ServiceError> {
        let mut state = self.state.lock().unwrap();
        if let Some(response) = state.scripted_query.take() {
            return response;
        }
        let first = args.first().copied();
        if let Some((_, answer)) = self.answers.iter().find(|(key, _)| Some(*key) == first) {
            return Ok((*answer).to_owned());
        }
        if let (Some("is-enabled"), Some(enabled)) = (first, state.enabled) {
            return Ok(if enabled { "enabled\n" } else { "disabled\n" }.to_owned());
        }
        assert!(!self.strict, "unexpected query: {args:?}");
        Ok(String::new())
    }

    fn unit_exists(&self, unit: &str) -> Result<bool, ServiceError> {
        if let Some(exists) = self.state.lock().unwrap().scripted_unit_exists.take() {
            return Ok(exists);
        }
        let output = self.query(&["show", unit, "-p", "FragmentPath", "--value"])?;
        Ok(!output.trim().is_empty())
    }
}
