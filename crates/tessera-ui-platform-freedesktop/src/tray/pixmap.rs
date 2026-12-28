// SPDX-License-Identifier: GPL-3.0-or-later
//! The images the tray hands the panel: the icon pixmaps (ARGB32) and the layout thumbnails
//! (PNG).

use std::sync::LazyLock;

use tessera_core::layout::LayoutId;
use tessera_ui::application::RgbaIcon;
use tessera_ui::thumbnail::{TrayBitmapEncoder, layout_thumbnail};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{ICON_SIZES, TrayIcon, icon_rgba};

/// Encodes straight-alpha RGBA8888 icons into StatusNotifierItem ARGB32 [`ksni::Icon`] pixmaps.
#[derive(Clone, Copy, Debug, Default)]
pub struct KsniPixmapEncoder;

impl TrayBitmapEncoder for KsniPixmapEncoder {
    type Encoded = ksni::Icon;

    fn encode(&self, icon: &RgbaIcon) -> Option<Self::Encoded> {
        let expected_len = (icon.width as usize)
            .checked_mul(icon.height as usize)?
            .checked_mul(4)?;
        if icon.pixels.len() != expected_len || icon.width == 0 || icon.height == 0 {
            return None;
        }
        let mut data = Vec::with_capacity(expected_len);
        for px in icon.pixels.as_chunks::<4>().0 {
            data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
        }
        Some(ksni::Icon {
            width: i32::try_from(icon.width).ok()?,
            height: i32::try_from(icon.height).ok()?,
            data,
        })
    }
}

/// Encodes straight-alpha RGBA8888 icons into PNG byte buffers for dbusmenu items.
#[derive(Clone, Copy, Debug, Default)]
pub struct PngBitmapEncoder;

impl TrayBitmapEncoder for PngBitmapEncoder {
    type Encoded = Vec<u8>;

    fn encode(&self, icon: &RgbaIcon) -> Option<Self::Encoded> {
        let expected_len = (icon.width as usize)
            .checked_mul(icon.height as usize)?
            .checked_mul(4)?;
        if icon.pixels.len() != expected_len || icon.width == 0 || icon.height == 0 {
            return None;
        }
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, icon.width, icon.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&icon.pixels))
            .ok()?;
        Some(png)
    }
}

/// One shared generation of GNOME pixels and StatusNotifierItem PNGs.
#[derive(Default)]
struct Thumbnails {
    drawn: Option<DrawnValues>,
    entries: std::collections::BTreeMap<LayoutId, (RgbaIcon, Option<Vec<u8>>)>,
}

fn thumbnail(layout: LayoutId, drawn: &DrawnValues, png: bool) -> Vec<u8> {
    static CACHE: LazyLock<std::sync::Mutex<Thumbnails>> = LazyLock::new(Default::default);
    let mut cache = CACHE.lock().expect("tray thumbnail cache");
    if cache.drawn.as_ref() != Some(drawn) {
        cache.entries.clear();
        cache.drawn = Some(*drawn);
    }
    let entry = match cache.entries.entry(layout) {
        std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::btree_map::Entry::Vacant(e) => {
            let Some(image) = layout_thumbnail(layout, drawn) else {
                return Vec::new();
            };
            e.insert((
                RgbaIcon {
                    width: image.width as u32,
                    height: image.height as u32,
                    pixels: image.rgba,
                },
                None,
            ))
        }
    };
    if png {
        entry
            .1
            .get_or_insert_with(|| PngBitmapEncoder.encode(&entry.0).unwrap_or_default())
            .clone()
    } else {
        entry.0.pixels.clone()
    }
}

pub(super) fn thumbnail_png(layout: LayoutId, drawn: &DrawnValues) -> Vec<u8> {
    thumbnail(layout, drawn, true)
}
pub(super) fn thumbnail_rgba(layout: LayoutId, drawn: &DrawnValues) -> Vec<u8> {
    thumbnail(layout, drawn, false)
}

/// Builds the ARGB32 pixmaps a panel reads from the straight alpha RGBA rasters of `icon`.
fn pixmaps(icon: TrayIcon) -> Vec<ksni::Icon> {
    ICON_SIZES
        .into_iter()
        .zip(icon_rgba(icon))
        .filter_map(|(size, rgba)| {
            let icon = RgbaIcon {
                width: size,
                height: size,
                pixels: rgba.to_vec(),
            };
            KsniPixmapEncoder.encode(&icon)
        })
        .collect()
}

/// The pixmaps of `icon`.
pub(super) fn tray_pixmaps(icon: TrayIcon) -> Vec<ksni::Icon> {
    // The pixmap depends on the icon only, so each is built once.
    static ENABLED: LazyLock<Vec<ksni::Icon>> = LazyLock::new(|| pixmaps(TrayIcon::Enabled));
    static DISABLED: LazyLock<Vec<ksni::Icon>> = LazyLock::new(|| pixmaps(TrayIcon::Disabled));
    match icon {
        TrayIcon::Enabled => ENABLED.clone(),
        TrayIcon::Disabled => DISABLED.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_pixmaps_are_self_contained_and_change_with_state() {
        let enabled = tray_pixmaps(TrayIcon::Enabled);
        let disabled = tray_pixmaps(TrayIcon::Disabled);
        let dims = |icons: &[ksni::Icon]| {
            icons
                .iter()
                .map(|icon| (icon.width, icon.height))
                .collect::<Vec<_>>()
        };
        let sizes = ICON_SIZES.map(|size| (size as i32, size as i32));
        assert_eq!(dims(&enabled), sizes);
        assert_eq!(dims(&disabled), sizes);
        for icon in enabled.iter().chain(&disabled) {
            let alphas = icon.data.as_chunks::<4>().0.iter().map(|argb| argb[0]);
            assert!(
                alphas.clone().any(|a| a > 0),
                "{}px pixmap is fully transparent",
                icon.width
            );
            assert!(
                alphas.clone().any(|a| a == 0),
                "{}px pixmap has no transparent corner",
                icon.width
            );
        }
        for (active, inactive) in enabled.iter().zip(&disabled) {
            assert_eq!(
                active.data.len(),
                (active.width * active.height * 4) as usize
            );
            assert_ne!(active.data, inactive.data);
        }
    }

    /// The panel reads ARGB32 (alpha first); the rasters are straight RGBA.
    #[test]
    fn tray_pixmap_bytes_are_the_raster_pixels_reordered_to_argb() {
        for icon in [TrayIcon::Enabled, TrayIcon::Disabled] {
            for (pixmap, rgba) in tray_pixmaps(icon).iter().zip(icon_rgba(icon)) {
                let expected: Vec<u8> = rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|px| [px[3], px[0], px[1], px[2]])
                    .collect();
                assert_eq!(
                    pixmap.data, expected,
                    "{}px pixmap ({icon:?}) is the raster as ARGB",
                    pixmap.width
                );
            }
        }
    }

    #[test]
    fn the_thumbnail_png_is_the_raster_of_tessera_ui() {
        let raster = layout_thumbnail(LayoutId::Tall, &DrawnValues::DEFAULT).unwrap();
        let png = thumbnail_png(LayoutId::Tall, &DrawnValues::DEFAULT);
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(
            (info.width as usize, info.height as usize),
            (raster.width, raster.height)
        );
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        assert_eq!(pixels, raster.rgba);
    }

    #[test]
    fn tray_bitmap_encoders_roundtrip_rgba_canvas_painter_output() {
        use tessera_ui::thumbnail::RgbaCanvasPainter;
        use tessera_ui::toolkit::paint::{RectF, Rgba, VectorPainter};

        let mut painter = RgbaCanvasPainter::new(8, 8);
        painter.fill_rounded_rect(
            RectF {
                x: 1.0,
                y: 1.0,
                width: 6.0,
                height: 6.0,
            },
            0.0,
            Rgba {
                red: 10,
                green: 20,
                blue: 30,
                alpha: 1.0,
            },
        );
        let icon = painter.into_icon();

        let ksni_icon = KsniPixmapEncoder.encode(&icon).expect("ksni encode");
        assert_eq!((ksni_icon.width, ksni_icon.height), (8, 8));
        assert_eq!(ksni_icon.data.len(), 8 * 8 * 4);
        // Pixel (2, 2) is inside the filled rect: ARGB = [255, 10, 20, 30].
        let offset = (2 * 8 + 2) * 4;
        assert_eq!(&ksni_icon.data[offset..offset + 4], &[255, 10, 20, 30]);

        let png_bytes = PngBitmapEncoder.encode(&icon).expect("png encode");
        assert!(png_bytes.starts_with(&[0x89, b'P', b'N', b'G']));

        let empty = RgbaIcon {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        };
        assert!(KsniPixmapEncoder.encode(&empty).is_none());
        assert_eq!(PngBitmapEncoder.encode(&empty), None);
    }
}
