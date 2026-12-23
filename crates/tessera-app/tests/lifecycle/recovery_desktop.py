# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a disposable desktop probe. Never edit or launch the installed application."""

from pathlib import Path
import os
import shutil
import subprocess
import tempfile


def insert(source, anchor, code):
    text = source.read_text(encoding="utf-8")
    if text.count(anchor) != 1:
        raise RuntimeError(f"Expected one {anchor!r} in {source}")
    source.write_text(text.replace(anchor, code + anchor), encoding="utf-8")


def instrument(src):
    # The real entry point, instance claim, UI and restart path run on the main thread.
    insert(src / "wiring/startup.rs", "    let initial_style = session", """
    if crate::platform::restarted_after_loss() {
        assert!(!session.stopped());
        assert_eq!(startup_feedback.len(), 1);
        eprintln!("RECOVERY replacement started");
    } else if session.store.fault.is_some() {
        assert!(std::env::args().any(|arg| arg == "--autostart"));
        assert!(!open_preferences);
        assert!(!session.state().policy.tiling_enabled);
        assert!(crate::wiring::tray_model(&session).configuration_broken.is_some());
        assert_eq!(startup_feedback.len(), 1);
        let (first, second) = startup_feedback[0].actions.as_ref().unwrap();
        assert_eq!(first.action, tessera_ui::tray::TrayAction::OpenPreferences);
        assert_eq!(second.as_ref().unwrap().action, tessera_ui::tray::TrayAction::OpenConfigFile);
        eprintln!("RECOVERY paused at login");
    }
""")
    tick = src / "runtime/poller/tick.rs"
    # Substitute the backend reply only for the original controller. A restart
    # must carry the real restart marker to escape the failed session.
    insert(tick, "        match result {\n            Ok(()) => {\n                self.backend_failures.reset();", """
        let result = if std::env::var_os("TESSERA_TEST_LOSS").is_some()
            && !crate::platform::restarted_after_loss()
        {
            Err(AppError::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED))
        } else {
            result
        };
""")
    insert(tick, "                    let Some(terminal) = supervised_failure(", """
                    assert_eq!(self.backend_failures.count(), 10);
                    assert!(crate::wiring::tray_model(&self.session.borrow()).stopped);
                    assert_eq!(notice.actions.as_ref().unwrap().0.action,
                        tessera_ui::tray::TrayAction::Relaunch);
                    eprintln!("RECOVERY stopped after ten replies");
""")


if __name__ == "__main__":
    target = Path(os.environ["CARGO_TARGET_DIR"]).resolve(strict=True)
    if target.is_relative_to(Path.cwd()) and target.relative_to(Path.cwd()).parts[:1] != ("target",):
        raise ValueError("Put the disposable target outside the checkout or under target/")
    with tempfile.TemporaryDirectory(dir=target) as folder:
        root = Path(folder) / "src"
        shutil.copytree(Path.cwd(), root, ignore=shutil.ignore_patterns(
            ".git", ".worktrees", "target", "wiki", "node_modules"))
        instrument(root / "crates/tessera-app/src")
        subprocess.run(["cargo", "build", "--locked", "-p", "tessera-app", "--bins"],
                       cwd=root, check=True)
