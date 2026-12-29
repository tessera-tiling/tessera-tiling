#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run or list one duration-balanced part of a native test harness."""
import argparse
import subprocess
import sys

# Seconds between case results in hosted job 161949508683. Unknown cases use 4 seconds.
SECONDS = {
    "preferences_new_pages": 109.4, "preferences_window_widths": 73.7,
    "appkit_provider_core_values": 64.1, "peer_factory": 58.2,
    "preferences_window_frame": 54.3, "preferences_layouts_parity": 44.6,
    "toast": 42.0, "preferences_pages_layouts": 39.1, "layouts_frames_solve": 39.0,
    "preferences_dialogs": 34.4, "sidebar_selection_fits": 33.3,
    "macos_count_moves_the_windows": 32.8, "preferences_shortcuts_page": 32.6,
    "preferences_pages_about": 30.5, "row_update": 27.7, "sidebar_selected_line": 24.2,
    "preferences_rule_editor_focus": 22.0, "layouts_detail_press": 22.0,
    "layouts_cycle_drag": 19.8, "layouts_detail_click": 19.7, "notices": 19.5,
    "sidebar_single_line": 16.8, "preferences_pages_search": 16.6,
    "preferences_pages_application": 15.0, "appkit_live_accent_refresh": 14.8,
    "rapid_move_native_conformance": 13.6, "preferences_rebuild_collapse": 12.6,
    "escape": 12.4, "shell_from_core_tree": 12.1, "headings_ax": 11.2,
    "preferences_pages_areas": 11.1, "preferences_narrow_shortcuts": 10.7,
}

parser = argparse.ArgumentParser()
parser.add_argument("binary")
parser.add_argument("--part", required=True, help="one-based part and total, for example 1/3")
parser.add_argument("--list", action="store_true")
args = parser.parse_args()
try:
    part, count = map(int, args.part.split("/"))
    if not 1 <= part <= count:
        raise ValueError
except ValueError:
    parser.error("--part must be a one-based part/total")

result = subprocess.run([args.binary, "--list"], check=True, text=True, capture_output=True)
lines = result.stdout.splitlines()
if not lines or any(not line.endswith(": test") for line in lines):
    sys.exit("native harness returned an invalid or empty case list")
names = [line.removesuffix(": test") for line in lines]
if len(names) != len(set(names)):
    sys.exit("native harness returned duplicate case names")
parts = [[] for _ in range(count)]
loads = [0.0] * count
for name in sorted(names, key=lambda name: (-SECONDS.get(name, 4.0), name)):
    index = min(range(count), key=lambda i: (loads[i], i))
    parts[index].append(name)
    loads[index] += SECONDS.get(name, 4.0)
selected = parts[part - 1]
if not selected:
    sys.exit("native part has no cases")
if args.list:
    subprocess.run([args.binary, "--list", "--exact", *selected], check=True)
else:
    process = subprocess.Popen(
        [args.binary, "--exact", *selected], stdout=subprocess.PIPE, text=True, bufsize=1
    )
    passed = False
    assert process.stdout is not None
    for line in process.stdout:
        print(line, end="", flush=True)
        passed |= line.startswith("case ") and line.rstrip().endswith(" ... ok")
    code = process.wait()
    sys.exit(1 if code == 3 and not passed else code)
