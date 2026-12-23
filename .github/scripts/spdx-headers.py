#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Add a missing SPDX-License-Identifier line to every source file.

Usage: .github/scripts/spdx-headers.py [--check]

Idempotent: a file that already names a licence in its first lines is left alone. With --check
nothing is written, the files without a header are listed, and the exit code is 1 when any is.
A file that names the licence of the other side of crates/tessera-pro/, or a changed text of the
Elastic License there, is an error that nothing here repairs. The copy of the core has no such folder.
"""

import hashlib
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PATTERNS = ["*.rs", "*.qml", "*.js", "*.py", "*.sh", "*.ps1", "*.cjs", "*.swift"]
# Vendored third-party code keeps its upstream notices.
EXCLUDED = [
    ":!crates/tessera-ui-platform-windows/vendor",
    # Scripts as a release shipped them: the update tests need the same bytes.
    ":!crates/tessera-backend-kwin/tests/released",
]
PRO = "crates/tessera-pro/"
# licenses/ELASTIC-LICENSE-2.0.txt of the Elasticsearch repository, byte for byte.
ELASTIC_SHA256 = "48255018b41fc0e965b1115af7e6779bc218bb8a6747d561da800d5022622aa2"
GPL2_DIRS = ("crates/tessera-backend-gnome/extension/", "crates/tessera-backend-kwin/script/")
HASH_COMMENT = (".py", ".sh", ".ps1")
CODING = re.compile(r"^[ \t\f]*#.*?coding[:=]")
LOOKAHEAD = 5


def header(path):
    spdx = "GPL-2.0-or-later" if path.startswith(GPL2_DIRS) else "GPL-3.0-or-later"
    if path.startswith(PRO):
        spdx = "Elastic-2.0"
    prefix = "#" if path.endswith(HASH_COMMENT) else "//"
    return f"{prefix} SPDX-License-Identifier: {spdx}"


def with_header(text, line):
    """The text with `line` after any BOM, shebang and Python coding line, or None if present."""
    bom = "\ufeff" if text.startswith("\ufeff") else ""
    body = text[len(bom) :]
    lines = body.splitlines(keepends=True)
    if any("SPDX-License-Identifier" in each for each in lines[:LOOKAHEAD]):
        return None
    newline = "\r\n" if lines and lines[0].endswith("\r\n") else "\n"
    at = 0
    if lines and lines[0].startswith("#!") and not lines[0].startswith("#!["):
        at = 1
    if at < len(lines) and CODING.match(lines[at]):
        at += 1
    if at and not lines[at - 1].endswith(("\n", "\r")):
        lines[at - 1] += newline
    lines.insert(at, line + newline)
    return bom + "".join(lines)


def wrong_side(path, text):
    """Whether the header names the Elastic License outside the Pro folder, or another one inside."""
    named = [each for each in text.splitlines()[:LOOKAHEAD] if "SPDX-License-Identifier" in each]
    return any(("Elastic-2.0" in each) != path.startswith(PRO) for each in named)


def elastic_is_official(folder):
    text = folder / "LICENSE"
    if not folder.exists():
        return True
    return text.exists() and hashlib.sha256(text.read_bytes()).hexdigest() == ELASTIC_SHA256


def self_test():
    rs = "// SPDX-License-Identifier: GPL-3.0-or-later"
    assert with_header("fn main() {}\n", rs) == rs + "\nfn main() {}\n"
    assert with_header(rs + "\nfn main() {}\n", rs) is None
    assert with_header("#![forbid(unsafe_code)]\n", rs) == rs + "\n#![forbid(unsafe_code)]\n"
    sh = "# SPDX-License-Identifier: GPL-3.0-or-later"
    assert with_header("#!/bin/sh\r\necho\r\n", sh) == "#!/bin/sh\r\n" + sh + "\r\necho\r\n"
    py = "#!/usr/bin/env python3\n# -*- coding: utf-8 -*-\nx = 1\n"
    assert with_header(py, sh).splitlines()[2] == sh
    assert with_header("\ufeffparam()\n", sh) == "\ufeff" + sh + "\nparam()\n"
    assert with_header("", rs) == rs + "\n"
    pro = "// SPDX-License-Identifier: Elastic-2.0"
    assert header(PRO + "src/lib.rs") == pro
    assert wrong_side(PRO + "src/lib.rs", rs) and wrong_side("crates/tessera-core/src/lib.rs", pro)
    assert elastic_is_official(ROOT / "no-such-folder")
    assert not wrong_side(PRO + "src/lib.rs", pro) and not wrong_side("src/lib.rs", rs)


def main():
    self_test()
    check = sys.argv[1:] == ["--check"]
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", *PATTERNS, *EXCLUDED],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    missing, wrong = [], []
    for path in filter(None, listed.split("\0")):
        file = ROOT / path
        text = file.read_text(encoding="utf-8")
        if wrong_side(path, text):
            wrong.append(path)
        updated = with_header(text, header(path))
        if updated is None:
            continue
        missing.append(path)
        if not check:
            file.write_text(updated, encoding="utf-8", newline="")
    for path in missing:
        print(path)
    for path in wrong:
        print(f"{path}: names the licence of the other side of {PRO}")
    official = elastic_is_official(ROOT / PRO)
    if not official:
        print(f"{PRO}LICENSE: not the official text of the Elastic License 2.0")
    return 1 if (check and missing) or wrong or not official else 0


if __name__ == "__main__":
    sys.exit(main())
