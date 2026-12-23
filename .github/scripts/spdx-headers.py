#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Add a missing SPDX-License-Identifier line to every public source file.

Usage: .github/scripts/spdx-headers.py [--check]

Idempotent: a file that already names a licence in its first lines is left alone. With --check
nothing is written, the files without a header are listed, and the exit code is 1 when any is.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PATTERNS = ["*.rs", "*.qml", "*.js", "*.py", "*.sh", "*.ps1", "*.cjs", "*.swift"]
# The private tree keeps its own licence; vendored third-party code keeps its upstream notices.
EXCLUDED = [
    ":!crates/tessera-pro",
    ":!crates/tessera-ui-platform-windows/vendor",
]
GPL2_DIRS = ("crates/tessera-backend-gnome/extension/", "crates/tessera-backend-kwin/script/")
HASH_COMMENT = (".py", ".sh", ".ps1")
CODING = re.compile(r"^[ \t\f]*#.*?coding[:=]")
LOOKAHEAD = 5


def header(path):
    spdx = "GPL-2.0-or-later" if path.startswith(GPL2_DIRS) else "GPL-3.0-or-later"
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
    missing = []
    for path in filter(None, listed.split("\0")):
        file = ROOT / path
        text = file.read_text(encoding="utf-8")
        updated = with_header(text, header(path))
        if updated is None:
            continue
        missing.append(path)
        if not check:
            file.write_text(updated, encoding="utf-8", newline="")
    for path in missing:
        print(path)
    return 1 if check and missing else 0


if __name__ == "__main__":
    sys.exit(main())
