// SPDX-License-Identifier: GPL-3.0-or-later
//! The thumbnail of a layout in the tray flyout, decided without Win32: the core's
//! `menu_thumbnail_plan` painted through `RgbaCanvasPainter` and encoded as a PNG the flyout item
//! shows as its icon. The plan is in logical pixels; the scale (the DPI over 96) is the only
//! conversion made here.

use tessera_ui::preview::paint_menu_tile_layer;
use tessera_ui::preview::tiles::MenuThumbnailPlan;
use tessera_ui::thumbnail::RgbaCanvasPainter;
use tessera_ui::toolkit::paint::VectorPainter;

use super::png_from_rgba;

/// The thumbnail the core's `plan` declares as a PNG: the backdrop, the main window's tile
/// filled with the accent and the others only outlined with it, each on the path the plan gives.
/// `scale` is the DPI over 96.
pub(crate) fn menu_png(plan: &MenuThumbnailPlan, scale: f32) -> Option<Vec<u8>> {
    let width = (plan.size.0 as f32 * scale).round() as u32;
    let height = (plan.size.1 as f32 * scale).round() as u32;
    if width == 0 || height == 0 {
        return None;
    }
    let mut painter = RgbaCanvasPainter::new(width, height);
    let scale = f64::from(scale);
    painter.scale(scale, scale);
    paint_menu_tile_layer(&mut painter, plan);
    let icon = painter.into_icon();
    png_from_rgba(icon.width, icon.height, &icon.pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::layout::LayoutId;
    use tessera_ui::preview::tiles::menu_thumbnail_plan;
    use tessera_ui::toolkit::drawn::DrawnValues;

    #[test]
    fn a_layout_has_a_png_thumbnail_of_its_planned_size_at_every_scale() {
        let plan = menu_thumbnail_plan(LayoutId::Grid, &DrawnValues::DEFAULT).expect("a plan");
        for scale in [1.0_f32, 1.5, 2.0] {
            let png = menu_png(&plan, scale).expect("a thumbnail");
            let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
            assert_eq!(width, (plan.size.0 as f32 * scale).round() as u32);
        }
    }
}
