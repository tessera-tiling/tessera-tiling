# SPDX-License-Identifier: GPL-3.0-or-later
import json
from pathlib import Path
import shutil
import sys


def main() -> None:
    directory = Path(sys.argv[1])
    wanted = set(sys.argv[2:])
    executables = {}
    for line in sys.stdin:
        message = json.loads(line)
        if message["reason"] != "compiler-artifact" or not message["executable"]:
            continue
        name = message["target"]["name"]
        if name in wanted:
            executables[name] = message["executable"]
    if missing := wanted - executables.keys():
        sys.exit(f"Cargo did not build: {', '.join(sorted(missing))}")
    directory.mkdir(parents=True, exist_ok=True)
    for name, executable in executables.items():
        shutil.copy2(executable, directory / name)


if __name__ == "__main__":
    main()
