# crates/tessera-core/src/geometry

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Submodules of `geometry.rs`: scales, coordinate spaces, panel reservations, fractional frames and monitor selection.

## Key Files
| File | Description |
|---|---|
| `scale.rs` | `RationalScale`, `Rotation`, `Point` and `DpiError`. |
| `space.rs` | `CoordinateSpace`: maps the physical pixels of an output to the logical desktop and back. |
| `edges.rs` | `Edges`, `EdgeBand`, `EdgeReservation` and `work_area`: what panels reserve on a monitor. |
| `frames.rs` | `FractionalFrame` to whole-pixel `Rect` conversion, including bottom-left origins; `FrameError`. |
| `monitors.rs` | `MonitorBounds` and `monitor_for`, `place_layout` of monitors, name disambiguation and `hud_origin`. |

## For AI Agents
- Geometry is pure. Never assume that an output starts at `(0, 0)`.
- Tests: `cargo nextest run --locked -p tessera-core --test core_geometry` (`geometry`, `work_area`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
