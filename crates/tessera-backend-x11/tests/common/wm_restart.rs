// SPDX-License-Identifier: GPL-3.0-or-later
use std::io;
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use super::{DEADLINE, connect, wait_for};

/// Owns the temporary xfwm4 until the test has finished observing the restart.
pub struct WmRestart {
    connection: RustConnection,
    root: Window,
    wm_check: Atom,
    compositor_selection: Atom,
    original_wm: Window,
    was_composited: bool,
    replacement: Child,
    took_over: bool,
}

impl WmRestart {
    pub fn start() -> Self {
        let (connection, screen) = connect();
        let root = connection.setup().roots[screen].root;
        let atom = |name: &str| {
            connection
                .intern_atom(false, name.as_bytes())
                .expect("intern atom")
                .reply()
                .expect("read atom")
                .atom
        };
        let wm_check = atom("_NET_SUPPORTING_WM_CHECK");
        let compositor_selection = atom(&format!("_NET_WM_CM_S{screen}"));
        let original_wm = wm_window(&connection, root, wm_check).expect("read the original xfwm4");
        let was_composited =
            composited(&connection, compositor_selection).expect("read the compositor selection");

        let mut restart = Self {
            connection,
            root,
            wm_check,
            compositor_selection,
            original_wm,
            was_composited,
            replacement: replace(false).expect("start temporary xfwm4 --replace"),
            took_over: false,
        };
        restart.took_over = wait_for(DEADLINE, || {
            restart.wm_window().is_some_and(|wm| wm != original_wm)
                && composited(&restart.connection, compositor_selection) == Some(false)
        });
        assert!(restart.took_over, "temporary xfwm4 never took over");
        restart
    }

    fn wm_window(&self) -> Option<Window> {
        wm_window(&self.connection, self.root, self.wm_check)
    }

    fn restore(&mut self) -> io::Result<()> {
        if !self.took_over {
            // Cancel a late startup before deciding whether xfwm4 needs to be restored.
            let _ = self.replacement.kill();
            self.replacement.wait()?;
            if self.wm_window() == Some(self.original_wm)
                && composited(&self.connection, self.compositor_selection)
                    == Some(self.was_composited)
            {
                return Ok(());
            }
        }

        let before = self.wm_window();
        let mut restored = replace(self.was_composited)?;
        let ready = wait_for(DEADLINE, || {
            self.wm_window().is_some_and(|wm| Some(wm) != before)
                && composited(&self.connection, self.compositor_selection)
                    == Some(self.was_composited)
                && self
                    .replacement
                    .try_wait()
                    .is_ok_and(|status| status.is_some())
        });
        if ready {
            // The restored xfwm4 keeps serving this display after the test ends.
            Ok(())
        } else {
            let status = restored.try_wait()?;
            Err(io::Error::other(format!(
                "xfwm4 restoration did not settle (compositor expected {}, child status {status:?})",
                self.was_composited
            )))
        }
    }
}

impl Drop for WmRestart {
    fn drop(&mut self) {
        if let Err(error) = self.restore() {
            if std::thread::panicking() {
                eprintln!("failed to restore xfwm4: {error}");
            } else {
                panic!("failed to restore xfwm4: {error}");
            }
        }
    }
}

fn replace(composited: bool) -> io::Result<Child> {
    let mode = if composited { "on" } else { "off" };
    Command::new("xfwm4")
        .arg("--replace")
        .arg(format!("--compositor={mode}"))
        .process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

fn wm_window(connection: &RustConnection, root: Window, atom: Atom) -> Option<Window> {
    let property = connection
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let window = property.value32()?.next()?;
    // The root property can outlive the process that created the check window.
    let check = connection
        .get_property(false, window, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    (check.value32()?.next()? == window).then_some(window)
}

fn composited(connection: &RustConnection, selection: Atom) -> Option<bool> {
    let owner = connection
        .get_selection_owner(selection)
        .ok()?
        .reply()
        .ok()?;
    Some(owner.owner != x11rb::NONE)
}
