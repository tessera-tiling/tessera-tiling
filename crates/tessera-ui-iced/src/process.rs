// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window of a layer-shell session lives in its own process: the layer
//! daemon keeps the HUD and this handle keeps at most one window process beside it.
//! The window process is `tessera --preferences-window` with `TESSERA_UI=iced`; it takes no single-instance
//! claim, so a second launch never redirects it. An open while one is alive does nothing here:
//! the window hears the page it must show from the controller, over its preferences session.

use std::process::{Child, Command};

use tessera_ui::preferences::navigation::SectionId;

/// Set in the window process: it draws its window as an ordinary toplevel even in a
/// layer-shell session, and never spawns a window process of its own.
pub(crate) const WINDOW_PROCESS_VARIABLE: &str = "TESSERA_PREFERENCES_WINDOW_PROCESS";

/// Where the HUD of this process goes: the daemon's `placement`, except in the window process.
pub(crate) fn placement_in(
    placement: tessera_ui::hud::HudPlacement,
    window_process: bool,
) -> tessera_ui::hud::HudPlacement {
    if window_process {
        tessera_ui::hud::HudPlacement::WindowManager(tessera_ui::hud::UNOPENED_WINDOW)
    } else {
        placement
    }
}

/// The preferences window process, at most one.
pub(crate) struct PreferencesProcess {
    program: std::path::PathBuf,
    args: Vec<String>,
    child: Option<Child>,
}

impl PreferencesProcess {
    /// The window process of this executable.
    pub(crate) fn of_this_executable() -> std::io::Result<Self> {
        Ok(Self::new(
            std::env::current_exe()?,
            ["--preferences-window"].map(String::from).to_vec(),
        ))
    }

    pub(crate) fn new(program: std::path::PathBuf, args: Vec<String>) -> Self {
        Self {
            program,
            args,
            child: None,
        }
    }

    /// Whether a window process is alive; a process that exited clears the handle.
    pub(crate) fn alive(&mut self) -> bool {
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(None))
        {
            return true;
        }
        self.forget_child();
        false
    }

    fn forget_child(&mut self) {
        if let Some(child) = self.child.take() {
            tessera_core::own_processes::forget(child.id());
        }
    }

    /// Spawns the window process unless one is alive, on `page` when one is named. Answers
    /// whether it spawned.
    pub(crate) fn open(&mut self, page: Option<SectionId>) -> std::io::Result<bool> {
        if self.alive() {
            return Ok(false);
        }
        let child = Command::new(&self.program)
            .args(&self.args)
            .args(page.into_iter().flat_map(|page| ["--page", page.id()]))
            // The window is drawn by this provider, whatever the configuration says.
            .env(tessera_ui::UI_OVERRIDE_VARIABLE, "iced")
            .env(WINDOW_PROCESS_VARIABLE, "1")
            .spawn()?;
        tessera_core::own_processes::register(child.id());
        self.child = Some(child);
        Ok(true)
    }
}

impl Drop for PreferencesProcess {
    /// The daemon's exit takes the window with it.
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.forget_child();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// The window process is always this executable: no way to name another program.
    #[test]
    fn the_window_process_is_this_executable() {
        let process = PreferencesProcess::of_this_executable().expect("current exe");
        assert_eq!(process.program, std::env::current_exe().unwrap());
        assert_eq!(process.args, ["--preferences-window"]);
    }

    fn sleeper(seconds: &str) -> PreferencesProcess {
        PreferencesProcess::new("/bin/sleep".into(), vec![seconds.to_owned()])
    }

    /// A second open while the window process lives spawns nothing.
    #[test]
    fn a_live_window_is_never_spawned_twice() {
        let mut process = sleeper("30");
        assert!(process.open(None).expect("spawn"));
        assert!(!process.open(None).expect("no second spawn"));
        assert!(process.alive());
    }

    /// Once the window process exited, the next open spawns a fresh one.
    #[test]
    fn a_closed_window_is_respawned() {
        let mut process = sleeper("0");
        assert!(process.open(None).expect("spawn"));
        while process.alive() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(process.open(None).expect("respawn"));
    }

    /// A program that cannot start is an error, not a silent no-op.
    #[test]
    fn a_missing_program_is_an_error() {
        let mut process = PreferencesProcess::new("/nonexistent/tessera".into(), Vec::new());
        assert!(process.open(None).is_err());
    }
}

#[cfg(test)]
mod placement_tests {
    use super::*;
    use tessera_ui::hud::HudPlacement;

    /// The window process of a layer-shell session is a toplevel, not a layer surface.
    #[test]
    fn the_window_process_never_places_as_a_surface() {
        assert!(matches!(
            placement_in(HudPlacement::Surface, true),
            HudPlacement::WindowManager(_)
        ));
        assert!(matches!(
            placement_in(HudPlacement::Surface, false),
            HudPlacement::Surface
        ));
    }
}
