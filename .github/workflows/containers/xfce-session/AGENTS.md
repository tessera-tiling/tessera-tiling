# .github/workflows/containers/xfce-session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Image recipe for a private Xorg dummy server (two RandR outputs) with `xfce4-session` and its window manager xfwm4 as the only window manager, the profile of the first supported backend (xfwm4 on X11).

## Key Files
| File | Description |
|---|---|
| `provision.sh` | One-time provisioning (Arch based) |
| `entrypoint.sh` | Runs `"$@"` on display `:99` with `xfce4-session`; the fixed display and polled waits are safe only because the container's `/tmp` and network are private |

## For AI Agents

### Working In This Directory
- Scripts are POSIX `sh` (`#!/bin/sh`, `set -eu`) unless the extension says otherwise; entrypoints take the command to run as arguments and exit 2 without one.
- Nothing here may touch a host display, host bus or host session: the container supplies its own.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
