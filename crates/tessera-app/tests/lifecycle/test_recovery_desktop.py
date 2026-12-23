# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline checks for the disposable recovery build, from the workspace root."""

from pathlib import Path
import tempfile
import unittest
import shutil

import recovery_desktop as probe


class RecoveryDesktop(unittest.TestCase):
    def test_refuses_before_build(self):
        for machine in ("gnome", "kde", "xfce", "macos", "windows"):
            with self.assertRaisesRegex(SystemExit, "UNRUN"):
                probe.require_machine(machine, {})

    def test_instrumented_copy(self):
        crates = Path("crates")
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as tmp:
            root = Path(tmp)
            for name in ("tessera-app", "tessera-ui"):
                shutil.copytree(crates / name / "src", root / name / "src")
            src = root / "tessera-app/src"
            probe.instrument(src)
            self.assertIn("recovery_probe::fail_tick", (src / "wiring/events/reconcile.rs").read_text())
            self.assertIn("recovery_probe::delivered", (src / "runtime/hud_controller.rs").read_text())
            self.assertNotIn("recovery_probe", (crates / "tessera-app/src/lib.rs").read_text())

    def test_only_complete_recovery_is_success(self):
        for case in ("login", "notice", "band", "tray"):
            with self.assertRaisesRegex(RuntimeError, "UNRUN"):
                probe.verify(case, [])
            expected = ["login"] if case == "login" else [case, "replacement"]
            probe.verify(case, expected)
            with self.assertRaises(RuntimeError):
                probe.verify(case, expected + expected)


if __name__ == "__main__":
    unittest.main()
