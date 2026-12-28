// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::platform::shim::Root;

fn reference(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
) -> Option<tessera_ui::thumbnail::Thumbnail> {
    let image = format!("{object}-artwork");
    root.set_text(object, "frameIndex", "100000");
    if root.text_of(&image, "status").as_deref() != Some("Ready") {
        return None;
    }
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

fn at(image: &tessera_ui::thumbnail::Thumbnail, x: usize, y: usize) -> [u8; 4] {
    let p = &image.rgba[(y * image.width + x) * 4..][..4];
    let a = u16::from(p[3]);
    [
        p[3],
        (u16::from(p[0]) * a / 255) as u8,
        (u16::from(p[1]) * a / 255) as u8,
        (u16::from(p[2]) * a / 255) as u8,
    ]
}
fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..4).all(|i| a[i].abs_diff(b[i]) <= 12)
}

fn uniform(image: &tessera_ui::thumbnail::Thumbnail, x: usize, y: usize) -> bool {
    let center = at(image, x, y);
    (y - 1..=y + 1).all(|yy| {
        (x - 1..=x + 1).all(|xx| (0..4).all(|i| at(image, xx, yy)[i].abs_diff(center[i]) <= 8))
    })
}

pub fn matches_shapes(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
) -> bool {
    let Some(reference) = reference(root, object, geometry, drawn) else {
        return false;
    };
    let name = format!("{object}-artwork");
    if reference.width < 3 || reference.height < 3 {
        return false;
    }
    (0..8).all(|row| {
        (0..12).all(|column| {
            let left = (column * reference.width / 12).max(1);
            let right =
                (((column + 1) * reference.width / 12).saturating_sub(1)).min(reference.width - 2);
            let top = (row * reference.height / 8).max(1);
            let bottom =
                (((row + 1) * reference.height / 8).saturating_sub(1)).min(reference.height - 2);
            if left > right || top > bottom {
                return true;
            }
            let center = ((left + right) / 2, (top + bottom) / 2);
            let sample = (top..=bottom)
                .flat_map(|y| (left..=right).map(move |x| (x, y)))
                .filter(|&(x, y)| uniform(&reference, x, y))
                .min_by_key(|&(x, y)| x.abs_diff(center.0).pow(2) + y.abs_diff(center.1).pow(2));
            sample.is_none_or(|(x, y)| {
                root.item_pixel(&name, x as f64, y as f64)
                    .is_some_and(|actual| close(actual, at(&reference, x, y)))
            })
        })
    })
}

pub fn matches_accent(
    root: Root,
    object: &str,
    geometry: &DiagramGeometry,
    before: &DrawnValues,
    after: &DrawnValues,
) -> bool {
    let (Some(old), Some(new)) = (
        reference(root, object, geometry, before),
        reference(root, object, geometry, after),
    ) else {
        return false;
    };
    let mut best = None;
    for y in (new.height / 4)..(new.height * 3 / 4) {
        for x in (new.width * 3 / 5)..(new.width * 9 / 10) {
            let a = at(&old, x, y);
            let b = at(&new, x, y);
            let diff = (1..4).map(|i| u32::from(a[i].abs_diff(b[i]))).sum::<u32>();
            if a[0] > 240
                && b[0] > 240
                && uniform(&old, x, y)
                && uniform(&new, x, y)
                && best
                    .as_ref()
                    .is_none_or(|(distance, _, _)| diff > *distance)
            {
                best = Some((diff, x, y));
            }
        }
    }
    let Some((distance, x, y)) = best.filter(|(distance, _, _)| *distance > 60) else {
        return false;
    };
    let _ = distance;
    root.item_pixel(&format!("{object}-artwork"), x as f64, y as f64)
        .is_some_and(|actual| close(actual, at(&new, x, y)) && !close(actual, at(&old, x, y)))
}
