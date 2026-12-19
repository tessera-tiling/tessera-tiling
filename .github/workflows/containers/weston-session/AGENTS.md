# .github/workflows/containers/weston-session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Image recipe for a private headless weston socket (`WAYLAND_DISPLAY`), with no X display and no session bus, for Wayland tests that need only a plain compositor.

## Key Files
| File | Description |
|---|---|
| `provision.sh` | One-time provisioning (Arch based) |
| `entrypoint.sh` | Runs `"$@"` with `WAYLAND_DISPLAY` set to a private headless weston socket |

## For AI Agents

### Working In This Directory
- Scripts are POSIX `sh` (`#!/bin/sh`, `set -eu`) unless the extension says otherwise; entrypoints take the command to run as arguments and exit 2 without one.
- Nothing here may touch a host display, host bus or host session: the container supplies its own.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
