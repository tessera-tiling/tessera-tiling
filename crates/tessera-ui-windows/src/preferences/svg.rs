// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows picture serialization and raster encoding.
use tessera_ui::preview::{PicturePlan, PreviewPalette};
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::toolkit::paint::Rgba;

/// The picture of `frame` in `width` × `height`, or `None` when the core draws nothing there.
pub fn preview_svg(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> Option<String> {
    frame
        .artwork(
            drawn,
            scheme == ColorScheme::Dark,
            false,
            width,
            height,
            tessera_ui::preview::artwork::Playback::Still,
        )
        .map(|artwork| artwork.into_svg())
}

pub fn artwork_png(
    artwork: &tessera_ui::preview::artwork::Frame,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    thumbnail_png(&artwork.raster(width, height)?)
}

/// The pixels of the picture as WinUI draws them: blue first, the colours multiplied by alpha.
pub(crate) fn artwork_bgra(
    artwork: &tessera_ui::preview::artwork::Frame,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    let mut pixels = artwork.raster(width, height)?.rgba;
    premultiplied_bgra(&mut pixels);
    Some(pixels)
}

fn premultiplied_bgra(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = *pixel;
        let on = |colour: u8| ((u16::from(colour) * u16::from(a) + 127) / 255) as u8;
        *pixel = [on(b), on(g), on(r), a];
    }
}

pub(crate) fn thumbnail_png(pixels: &tessera_ui::thumbnail::Thumbnail) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut bytes,
        u32::try_from(pixels.width).ok()?,
        u32::try_from(pixels.height).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fastest);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&pixels.rgba)
        .ok()?;
    Some(bytes)
}

/// The label of the "+N" badge of a picture, in the pixels of its rectangle. `SvgImageSource`
/// draws no `<text>`: the pill comes in the SVG and the caller lays this label over it.
pub struct BadgeLabel {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub size: f64,
    pub bold: bool,
    pub ink: Rgba,
}

/// The badge label of `plan` in the colours of `palette`, when the plan has a badge.
pub fn plan_badge(plan: &PicturePlan, palette: &PreviewPalette) -> Option<BadgeLabel> {
    let badge = plan.badge.as_ref()?;
    let scale = plan.fit.scale;
    let pill = badge.width();
    Some(BadgeLabel {
        x: plan.fit.left + scale * (badge.corner.0 - pill),
        y: plan.fit.top + scale * (badge.corner.1 - badge.height),
        width: scale * pill,
        height: scale * badge.height,
        size: scale * badge.text_size,
        bold: !matches!(badge.weight, Weight::Regular),
        ink: Rgba::from_preview(palette.color(badge.ink), 1.0),
        text: badge.label.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::pages::previews::layout_preview;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    fn count(svg: &str, tag: &str) -> usize {
        svg.matches(&format!("<{tag} ")).count()
    }

    #[test]
    fn pixels_for_winui_are_blue_first_and_multiplied_by_their_alpha() {
        let mut pixels = [200, 100, 50, 255, 200, 100, 50, 128, 200, 100, 50, 0];
        premultiplied_bgra(&mut pixels);
        assert_eq!(pixels, [50, 100, 200, 255, 25, 50, 100, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn layout_preview_paints_windows_in_the_palette_of_the_scheme() {
        let node = layout_preview(
            &NodeId::root(Surface::Preferences),
            "k",
            LayoutId::TwoPane,
            &DrawnValues::DEFAULT,
        );
        let frame = node.preview.expect("layout preview declares a frame");
        let width = frame.cap_width.unwrap_or(480.0);
        let height = width * frame.aspect;
        let light = preview_svg(
            &frame,
            &DrawnValues::DEFAULT,
            ColorScheme::Light,
            width,
            height,
        )
        .expect("plan");
        let dark = preview_svg(
            &frame,
            &DrawnValues::DEFAULT,
            ColorScheme::Dark,
            width,
            height,
        )
        .expect("plan");
        let expected = frame
            .artwork(
                &DrawnValues::DEFAULT,
                false,
                false,
                width,
                height,
                tessera_ui::preview::artwork::Playback::Still,
            )
            .expect("neutral artwork");
        assert_eq!(
            light,
            expected.svg(),
            "WinUI must display the neutral picture"
        );
        assert!(count(&light, "rect") >= 2, "screen and windows are rects");
        assert_ne!(light, dark);
        let encoded = artwork_png(&expected, width.round() as u32, height.round() as u32).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(encoded))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        let expected_pixels = expected.raster(info.width, info.height).unwrap();
        assert_eq!(&pixels[..info.buffer_size()], expected_pixels.rgba);
    }
}
