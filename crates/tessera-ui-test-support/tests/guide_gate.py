# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the standalone panel gate with native observations."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path


class Gate(unittest.TestCase):
    def test_each_native_provider_requires_three_matching_modes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for provider in ("gtk", "adwaita", "qt", "macos", "winui"):
                with self.subTest(provider=provider):
                    self.check_provider(root, provider)

    def check_provider(self, root, provider):
        def gate(status, counts):
            result = subprocess.run(
                ["bash", Path(__file__).with_name("guide_gate.sh"), provider, root, root],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(result.returncode, status, result.stdout + result.stderr)
            self.assertIn(f"COUNT {provider} structure {counts}", result.stdout.splitlines())

        folder = root / provider
        folder.mkdir()
        role = {"macos": "AXWindow", "winui": "window"}.get(provider, "dialog")
        cell = dict(text="Change", name="Change", edit=True, x=1, y=2, width=40,
                    height=20, size=13, ink=[0, 0, 0], fill=[255, 255, 255], radius=4, line=None)
        idle = dict(role=role, title="Shortcuts", width=90, height=40, cells=[cell])
        held = dict(idle, cells=[dict(cell, ink=[0, 0, 255])])
        expected = dict(idle=idle, held=held, released=idle,
                        events=["held", "released", "change", "closed"])
        for mode in ("light", "dark", "contrast"):
            if mode == "contrast":
                gate(3, "PASS=2 FAIL=0 UNRUN=1 EXCEPTION=0")
            path = folder / f"shortcuts-panel.{mode}.observed.json"
            dump = dict(provider=provider, mode=mode, expected=expected, observed=expected)
            path.write_text(json.dumps(dump))
        gate(0, "PASS=3 FAIL=0 UNRUN=0 EXCEPTION=0")
        dump["observed"] = dict(expected, held=idle)
        path.write_text(json.dumps(dump))
        gate(1, "PASS=2 FAIL=1 UNRUN=0 EXCEPTION=0")


if __name__ == "__main__":
    unittest.main()
