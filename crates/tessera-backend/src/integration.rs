// SPDX-License-Identifier: GPL-3.0-or-later
//! The compositor-side component some backends need (a shell extension, a script), as the
//! composition root and the user commands see it: where it lives, whether it is current, and
//! how it is installed and removed once the user agreed.
//!
//! The traits name no protocol constant and no file layout: each backend implements them for its
//! own component, so the application never learns an extension uuid or a script path.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::IntegrationKind;

/// What the installed component holds relative to the copy this build ships.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntegrationState {
    /// Nothing installed.
    Absent,
    /// Byte-identical to what this build ships.
    Current,
    /// Installed, but not what this build ships (edited, or left by another version).
    Drifted,
    /// Installed but unreadable; the string is the technical cause.
    Unreadable(String),
}

/// What an install did beyond writing the files.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallReport {
    /// The desktop accepted activation in this session.
    Enabled,
    /// Activation is saved, but the desktop must reload the new files.
    NextLogin,
    /// The files were written, but activation failed.
    NotEnabled(String),
    /// The files were written, but the user has turned off every component of the desktop.
    AllOff,
}

impl InstallReport {
    /// What an install reports once activation was asked for. A failed activation leaves the new
    /// files in place; a desktop that `needs_reload` to see them says so.
    #[must_use]
    pub fn of_activation(activation: Result<(), String>, needs_reload: bool) -> Self {
        match activation {
            Err(detail) => Self::NotEnabled(detail),
            Ok(()) if needs_reload => Self::NextLogin,
            Ok(()) => Self::Enabled,
        }
    }

    /// The report while the desktop has `all_off`, its main switch for components: an activated
    /// component does not run then, also not after a login.
    #[must_use]
    pub fn while_all_off(self, all_off: bool) -> Self {
        match self {
            Self::Enabled | Self::NextLogin if all_off => Self::AllOff,
            report => report,
        }
    }
}

/// Activates a published component that the running desktop can reload: unload, enable, then
/// reload, also after a failed enable, so that a component that was on before runs again.
///
/// # Errors
/// The first failed step's detail.
pub fn reactivate<E>(
    unload: impl FnOnce() -> Result<(), E>,
    enable: impl FnOnce() -> Result<(), E>,
    reload: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    unload()?;
    let enabled = enable();
    let running = reload();
    enabled.and(running)
}

/// What a removal did beyond deleting the files.
#[derive(Debug, Eq, PartialEq)]
pub struct RemoveReport {
    /// The compositor-side cleanup steps that did not complete.
    pub cleanup_failures: Vec<String>,
}

/// Whether a desktop that loads components only at login still has to load this one: it was
/// `written` after the session `started`, and it is turned on. A component that is older than the
/// session had its login, so when it does not answer it is off. A time later than now says nothing:
/// it would be newer than every session until then.
#[must_use]
pub fn loads_at_next_login(
    written: Option<SystemTime>,
    started: Option<SystemTime>,
    turned_on: impl FnOnce() -> bool,
) -> bool {
    written
        .zip(started)
        .is_some_and(|(written, started)| started < written && written <= SystemTime::now())
        && turned_on()
}

/// Most looks each phase of [`settle_removal`] takes.
pub const REMOVAL_SETTLE_POLLS: u32 = 40;

/// Removes an entry that the compositor may write back. With `expected`, first waits for the
/// compositor's own write to land; then removes the entry and reads back until it stays gone.
/// `Ok(false)` when it is still listed after the last look.
///
/// # Errors
/// The first failed read or write.
pub fn settle_removal<L, E>(
    expected: bool,
    read: &mut dyn FnMut() -> Result<L, E>,
    listed: impl Fn(&L) -> bool,
    write_without: &mut dyn FnMut(L) -> Result<(), E>,
    pause: &mut dyn FnMut(),
) -> Result<bool, E> {
    let mut list = read()?;
    if expected {
        for _ in 0..REMOVAL_SETTLE_POLLS {
            if listed(&list) {
                break;
            }
            pause();
            list = read()?;
        }
    }
    for _ in 0..REMOVAL_SETTLE_POLLS {
        if !listed(&list) {
            return Ok(true);
        }
        write_without(list)?;
        pause();
        list = read()?;
    }
    Ok(!listed(&list))
}

/// Read-only view of the installed component.
pub trait IntegrationProbe {
    /// Which kind of component this is.
    fn kind(&self) -> IntegrationKind;
    /// The name the compositor knows the component by (the extension uuid, the script id), for
    /// the instruction shown when the user must enable it by hand.
    fn identifier(&self) -> &'static str;
    /// Where the component is installed.
    fn location(&self) -> PathBuf;
    /// Compares the installed component with the shipped one. Only reads.
    fn state(&self) -> IntegrationState;
    /// Whether the desktop loads the installed component only at the next login. A desktop that
    /// reloads its components keeps the default.
    fn awaits_login(&self) -> bool {
        false
    }
}

/// Writes and removes the component. Call it only after the user agreed: normal startup never
/// installs, enables or removes anything.
pub trait IntegrationInstaller: IntegrationProbe {
    /// Writes the shipped component, replacing an earlier copy, and asks the compositor to
    /// enable it where that is a separate step.
    ///
    /// # Errors
    /// The I/O failure that left the files unwritten.
    fn install(&self) -> std::io::Result<InstallReport>;
    /// Removes the component and its compositor-side traces. An absent component is already
    /// removed.
    ///
    /// # Errors
    /// The I/O failure that left the files in place.
    fn remove(&self) -> std::io::Result<RemoveReport>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn an_install_reports_a_failed_activation_before_a_needed_reload() {
        let failed = || Err("off".to_owned());
        assert_eq!(
            InstallReport::of_activation(failed(), true),
            InstallReport::NotEnabled("off".to_owned())
        );
        assert_eq!(
            InstallReport::of_activation(Ok(()), true),
            InstallReport::NextLogin
        );
        assert_eq!(
            InstallReport::of_activation(Ok(()), false),
            InstallReport::Enabled
        );
    }

    #[test]
    fn a_login_does_not_help_while_all_components_are_off() {
        use InstallReport::{AllOff, Enabled, NextLogin, NotEnabled};
        for activated in [Enabled, NextLogin] {
            assert_eq!(activated.clone().while_all_off(true), AllOff);
            assert_eq!(activated.clone().while_all_off(false), activated);
        }
        let failed = NotEnabled("denied".to_owned());
        assert_eq!(failed.clone().while_all_off(true), failed);
    }

    #[test]
    fn only_a_component_newer_than_the_session_and_turned_on_waits_for_a_login() {
        let login = SystemTime::UNIX_EPOCH;
        let later = login + std::time::Duration::from_secs(1);
        let waits = |written, started, on| loads_at_next_login(Some(written), Some(started), || on);
        assert!(waits(later, login, true));
        assert!(!waits(later, login, false), "turned off");
        assert!(!waits(login, later, true), "the login came after it");
        assert!(!waits(login, login, true));
        let future = SystemTime::now() + std::time::Duration::from_secs(3600);
        assert!(!waits(future, login, true), "every login is older than it");
        assert!(!loads_at_next_login(None, Some(login), || true));
        assert!(!loads_at_next_login(Some(later), None, || true));
    }

    #[test]
    fn a_component_is_reloaded_even_after_a_failed_enable() {
        let reloaded = Cell::new(false);
        let result = reactivate(
            || Ok(()),
            || Err("enable"),
            || {
                reloaded.set(true);
                Ok(())
            },
        );
        assert_eq!((result, reloaded.get()), (Err("enable"), true));
        assert_eq!(
            reactivate(|| Err("unload"), || panic!(), || panic!()),
            Err("unload")
        );
    }

    #[test]
    fn a_removal_waits_for_the_compositors_write_and_gives_up_after_its_looks() {
        // Listed from the third read on, and written back after the first removal.
        let (reads, writes) = (Cell::new(0), Cell::new(0));
        let gone = settle_removal(
            true,
            &mut || {
                reads.set(reads.get() + 1);
                Ok::<_, ()>(reads.get() >= 3 && writes.get() < 2)
            },
            |listed| *listed,
            &mut |_| {
                writes.set(writes.get() + 1);
                Ok(())
            },
            &mut || {},
        );
        assert_eq!((gone, writes.get()), (Ok(true), 2));

        let mut writes = 0;
        let gone = settle_removal(
            false,
            &mut || Ok::<_, ()>(true),
            |listed| *listed,
            &mut |_| {
                writes += 1;
                Ok(())
            },
            &mut || {},
        );
        assert_eq!((gone, writes), (Ok(false), REMOVAL_SETTLE_POLLS));

        // A write that never lands: the first wait gives up, and nothing is left to remove.
        let mut looks = 0;
        let gone = settle_removal(
            true,
            &mut || {
                looks += 1;
                Ok::<_, ()>(false)
            },
            |listed| *listed,
            &mut |_| Ok(()),
            &mut || {},
        );
        assert_eq!((gone, looks), (Ok(true), REMOVAL_SETTLE_POLLS + 1));
    }
}
