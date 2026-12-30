// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::platform::shim::Root;

use super::picture::paints;

/// The settled picture of `geometry` that the diagram `object` should paint. It turns reduced
/// motion on, so the item holds that frame.
fn reference(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
) -> Option<Thumbnail> {
    let image = format!("{object}-artwork");
    root.set_text(object, "lessMotion", "true");
    let width = root.text_of(&image, "width")?.parse::<f64>().ok()?.round() as u32;
    let height = root.text_of(&image, "height")?.parse::<f64>().ok()?.round() as u32;
    let dark = root.text_of(object, "dark").as_deref() == Some("true");
    let frame = Artwork::Diagram(Diagram::for_geometry(geometry, false)?).frame(
        dark,
        Some(tessera_ui::preview::preview_palette(drawn, dark)),
        None,
        Playback::Still,
    )?;

    frame.raster(width, height)
}

pub fn matches_shapes(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
) -> bool {
    reference(root, object, geometry, drawn)
        .is_some_and(|expected| paints(root, &format!("{object}-artwork"), &expected).is_ok())
}

/// Whether `object` paints the picture of `after` and no longer that of `before`.
pub fn matches_accent(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    before: &DrawnValues,
    after: &DrawnValues,
) -> bool {
    matches_shapes(root, object, geometry, after) && !matches_shapes(root, object, geometry, before)
}
