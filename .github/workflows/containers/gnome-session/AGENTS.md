# .github/workflows/containers/gnome-session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Image recipe for a private headless GNOME Shell (Mutter, Wayland) with its own system bus (fake `org.freedesktop.login1` from python-dbusmock) and user bus. Used to exercise the GNOME adapter against a real compositor.

## Key Files
| File | Description |
|---|---|
| `provision.sh` | One-time provisioning, run in a throwaway container and committed as the image (Arch based; PipeWire and GStreamer for compositor screencasts) |
| `entrypoint.sh` | Starts the headless shell and buses, then runs `"$@"` inside it |
| `keypress.py` | Presses a key chord (numeric keysyms) on the shell's virtual keyboard; `keypress.py KEYSYM [KEYSYM...]` |
| `leave_overview.py` | Leaves the Activities overview by sending Escape |
| `screencast.py` | Saves one frame of the first monitor as PNG via the compositor's ScreenCast; `screencast.py OUT.png` |

## For AI Agents

### Working In This Directory
- Scripts are POSIX `sh` (`#!/bin/sh`, `set -eu`) unless the extension says otherwise; `entrypoint.sh` takes the command to run as arguments and does not check that one is given.
- Nothing here may touch a host display, host bus or host session: the container supplies its own.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
