# .github/workflows/containers/kwin-session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Image recipe for a private headless `kwin_wayland` (`--virtual`, two outputs) with the shipped Tessera KWin script loaded from a private `XDG_DATA_HOME`, plus a plain tool-container mode.

## Key Files
| File | Description |
|---|---|
| `provision.sh` | One-time provisioning (Arch based, pinned to a dated Arch archive snapshot) |
| `entrypoint-wayland.sh` | Runs `"$@"` on a private session bus with headless `kwin_wayland` and the Tessera KWin script |
| `entrypoint-exec.sh` | Runs `"$@"` with no compositor, display or bus of its own (dunst, Xvfb, xprop, dbus-daemon, node as tools) |
| `plasmashell.sh` | Starts `plasmashell` on the session `entrypoint-wayland.sh` brought up and waits for its bus name; `plasmashell.sh [LOG]` |

## For AI Agents

### Working In This Directory
- Scripts are POSIX `sh` (`#!/bin/sh`, `set -eu`) unless the extension says otherwise; entrypoints take the command to run as arguments and exit 2 without one.
- Nothing here may touch a host display, host bus or host session: the container supplies its own.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
