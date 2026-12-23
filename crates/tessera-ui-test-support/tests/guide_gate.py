# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the panel gate with independent captures and a missing or changed state."""
import subprocess
import tempfile
import unittest
from pathlib import Path
from PIL import Image


class Gate(unittest.TestCase):
    def test_each_state_is_required(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            native, prototype = root / "native" / "xfce", root / "prototype" / "xfce"
            for folder in (native, prototype):
                folder.mkdir(parents=True)
                for index, state in enumerate(("tray-panel", "held-base", "menu", "notice")):
                    Image.new("RGB", (64, 64), (index * 40, 0, 0)).save(folder / f"{state}.png")

            def gate():
                return subprocess.run(
                    ["bash", Path(__file__).with_name("guide_gate.sh"), "gtk", prototype.parent, native.parent],
                    capture_output=True, text=True, check=False,
                )

            result = gate()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.count("PASS"), 4)
            Image.new("RGB", (64, 64), "white").save(native / "held-base.png")
            self.assertNotEqual(gate().returncode, 0)
            (native / "held-base.png").unlink()
            self.assertNotEqual(gate().returncode, 0)


if __name__ == "__main__":
    unittest.main()
