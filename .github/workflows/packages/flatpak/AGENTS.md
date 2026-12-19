# .github/workflows/packages/flatpak

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Flatpak recipe that repackages the staged payload written by `portable.py stage flatpak` (next to this file as `payload/`). Permissions are minimal: no `--filesystem`, `--device`, session or system bus socket, or network share.

## Key Files
| File | Description |
|---|---|
| `app.tesseratiling.Tessera.yml` | Flatpak manifest; `linux/package-portable.sh` stages the payload and runs `flatpak-builder` |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
