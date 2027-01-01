# Asset provenance

Every file under `assets/` is Tessera's own artwork; no third-party font, sound or raster
image is bundled (audit 2026-12-09: no font or sound file is tracked; `cargo` dependency
fonts are not compiled in, `ui-iced` stays off in every package recipe).

| Path | What | Origin |
|---|---|---|
| `artwork/{light,dark}/` | Optical layouts, diagrams, control and status symbols, brand marks | Tessera's approved SVG originals, prototype revision `ae7e7143bbb405648d36779d509497efc44a75a2` |
| `icons/app.tesseratiling.Tessera.svg`, `icons/tessera-window.svg`, `icons/tessera.ico` | Application icon ("Vitral") | Drawn for Tessera |
| `icons/tessera-tray*.svg`, `tray/`, `menubar/` | Tray and menu-bar images | Approved light compact and disabled marks in `artwork/light/brand/`, copied as SVG or rasterized with `rsvg-convert` at their displayed sizes |
| `icons/tessera-badge-80.rgba` | Badge of the cards, for a library without an SVG renderer | `rsvg-convert -w 80 -h 80 -f png icons/app.tesseratiling.Tessera.svg`, then `magick png:- -depth 8 rgba:icons/tessera-badge-80.rgba` |
| `layouts/*.svg` | Public layout illustrations | Approved light 160 px layouts, except `fullscreen.svg`, which uses the 101 px original |
| `icons/app.tesseratiling.Tessera-*-symbolic.svg`, `icons/tessera-app-editor-symbolic.svg` | Sidebar pictograms and the mark of a regular expression (symbolic-icon convention, `#2e3436` / `currentColor`) | Drawn for Tessera; origin not recorded in the commit history. The context-profiles icon was drawn for Tessera with that section; it and the other extension section icons now live in the extension crate. 15 path fingerprints did not match Adwaita, Breeze, Breeze Light or Oxygen on vm-kde. The owner confirms they are first-party. |
| `icons/edit.svg` | Rule edit pencil | Copied from the approved Tessera Preferences prototype `assets/light/icons/edit.svg` |
| `.github/workflows/packages/macos/AppIcon.icns` | macOS icon | Generated from the SVGs above by `generate-icns.sh` |
