# tessera-ui-tables

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility
The native value of every semantic name `tessera-ui` declares, one module per system: spacing, control sizes, text sizes and measures as each design guideline gives them. Pure data over `tessera-ui`, so any host computes the geometry of any system: the toolkit crates read their table from here, and the `tessera-ui` layout invariants test reads every table on one host.

This crate obeys `tessera-ui`: it gives the native value of each name that `tessera-ui` declares; known deviation: `QtTable` also holds KDE-only chrome values and its own high-contrast threshold (root `AGENTS.md`, "The neutral crates decide, the adapters obey").

## Owns
- `Cargo.toml`: the manifest; `tessera-ui` is the only dependency.
- `gtk.rs`: `GnomeHig` (GNOME HIG), `XfceGreybird` (Greybird), the `chrome` and `xfce` chrome values and `DARK_CLASS`.
- `adwaita.rs`: `Libadwaita`, which answers with `GnomeHig` where libadwaita does not differ.
- `macos.rs`: `AppKitTable` (Apple HIG), `SYSTEM_FONT_SIZE`, `font_size`, `font_weight_scale`.
- `windows.rs`: `Win32Translation` (Windows 11 design) and the virtual-key constants the shell maps shortcuts with.
- `iced.rs`: `IcedTable`, the values of the opt-in iced provider.

## Subdirectories
| Directory | Purpose |
|---|---|
| `src/` | One module per design system plus `lib.rs` (see `src/AGENTS.md`) |

## Must not
- Depend on a toolkit, an OS API or any crate but `tessera-ui`, or use `unsafe`.
- Read the live system. A value the system reports at run time (the AppKit system font size) is a constant here, and the toolkit crate checks that constant against the system in a host test.
- Decide structure, order or alignment: those come from the node `tessera-ui` resolves.

## Testing
`cargo nextest run --locked -p tessera-ui-tables` runs on every host. `tessera-ui-macos` checks `SYSTEM_FONT_SIZE` against `NSFont::systemFontSize()` (`crates/tessera-ui-macos/src/peers/text.rs`).

## Dependencies
Workspace: `tessera-ui`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
