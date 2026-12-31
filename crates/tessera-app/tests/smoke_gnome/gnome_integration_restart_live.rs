// SPDX-License-Identifier: GPL-3.0-or-later
//! "Restart Tessera" on a real (headless) GNOME Shell while the extension is disabled: the
//! `gnome-wayland` live session runs `<this test binary>`. Outside that profile the test reports
//! UNRUN.

use std::path::PathBuf;

use crate::common::{cli, test_env};
use crate::gnome_live::{
    Client, extension_call, extension_state, observed_windows, socket, wait_for,
};
use crate::integration_restart::{Desktop, Placed, exercise};
use crate::live_harness::tessera;

struct Gnome {
    dir: PathBuf,
    windows: Vec<Client>,
}

impl Desktop for Gnome {
    fn open(&mut self, title: &str) {
        self.windows.push(Client::spawn(&[], &self.dir, title));
    }

    fn windows(&mut self) -> Option<Vec<Placed>> {
        observed_windows(&socket()).filter(|windows| windows.len() == self.windows.len())
    }

    fn integration_off(&mut self) {
        assert!(extension_call("DisableExtension"), "the Shell refused");
        wait_for("the extension to read as inactive", || {
            (extension_state() == Some(2.0)).then_some(())
        });
    }

    fn integration_on(&mut self) {
        assert!(extension_call("EnableExtension"), "the Shell refused");
        wait_for("the extension to be active again", || {
            (extension_state() == Some(1.0)).then_some(())
        });
    }
}

impl Drop for Gnome {
    /// A failed test leaves the extension on for the next one.
    fn drop(&mut self) {
        extension_call("EnableExtension");
    }
}

/// Red when the restart is dropped while the extension is away, and when the restarted Tessera
/// leaves the windows as they are.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tessera_restarted_without_the_extension_arranges_the_windows_again() {
    if !test_env::require_profile("gnome_integration_restart_live", &["gnome-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut desktop = Gnome {
        dir: dir.path().to_owned(),
        windows: Vec::new(),
    };
    exercise(&mut desktop, dir.path(), |config| {
        let binary = cli::cli_test_binary();
        let binary = binary.to_str().expect("UTF-8 executable path");
        tessera(binary, env!("CARGO_TARGET_TMPDIR"), config)
    });
}
