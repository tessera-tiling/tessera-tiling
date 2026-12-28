// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences pages.
//!
//! The Qt binding of the rich controls: the `data:` URL QML images need, and the neutral
//! states (gallery, rules, diagnostics, About) of `tessera-ui` the bridge drives.

pub mod diagram;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tessera_core::layout::LayoutId;
use tessera_ui::preview::PreviewColorScheme;

/// Every byte outside RFC 3986 "unreserved" is percent-encoded.
const URL_UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The `data:` URL of `svg` for a QML `Image.source`. Every byte outside the unreserved set
/// is percent-encoded, so `#` (the colors of the SVG), `%`, quotes and line breaks cannot
/// end or reshape the URL. `""` for no SVG, so a QML `Image` shows nothing instead of
/// loading an empty document.
pub fn svg_data_url(svg: &str) -> String {
    if svg.is_empty() {
        return String::new();
    }
    format!(
        "data:image/svg+xml;utf8,{}",
        utf8_percent_encode(svg, URL_UNRESERVED)
    )
}

/// Rasterize a sampled artwork URL at the requested physical size for Qt's image loader.
pub fn raster_artwork_url(source: &str, width: u32, height: u32) -> Option<String> {
    let encoded = source.strip_prefix("data:image/svg+xml;utf8,")?;
    let svg = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    let _reservation =
        tessera_ui::preview::artwork::PictureBudget::shared().reserve_raster(width, height, 1)?;
    let pixels = tessera_ui::preview::artwork::Frame::raster_svg(&svg, width, height)?;
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&pixels.rgba)
            .ok()?;
    }
    Some(format!(
        "data:image/png,{}",
        percent_encoding::percent_encode(&png, &NON_ALPHANUMERIC)
    ))
}

#[test]
fn artwork_url_contains_the_neutral_pixels_at_requested_size() {
    use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
    let frame = Artwork::Diagram(Diagram::Swap)
        .frame(false, None, None, Playback::Still)
        .unwrap();
    let expected = frame.raster(144, 96).unwrap();
    let url = raster_artwork_url(&svg_data_url(frame.svg()), 144, 96).unwrap();
    let bytes = percent_encoding::percent_decode_str(url.strip_prefix("data:image/png,").unwrap())
        .collect::<Vec<_>>();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut output = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut output).unwrap();
    assert_eq!((info.width, info.height), (144, 96));
    assert_eq!(&output[..info.buffer_size()], expected.rgba);
}
pub(crate) fn artwork_json(
    sample: impl Fn(
        bool,
        tessera_ui::preview::artwork::Playback,
    ) -> Option<tessera_ui::preview::artwork::Frame>,
) -> Option<serde_json::Value> {
    use tessera_ui::preview::artwork::Playback;
    let track = |dark| {
        let first = sample(dark, Playback::At(0))?;
        let frames = (0..first.duration_ms.max(first.loop_ms))
            .step_by(first.frame_ms.max(1) as usize)
            .map(|time| sample(dark, Playback::At(time)).map(|frame| svg_data_url(frame.svg())))
            .collect::<Option<Vec<_>>>()?;
        let still = svg_data_url(sample(dark, Playback::Still)?.svg());
        Some((
            serde_json::json!({"still": still, "frames": frames}),
            first.frame_ms,
            first.loop_ms,
        ))
    };
    let (light, frame_ms, loop_ms) = track(false)?;
    let (dark, _, _) = track(true)?;
    Some(serde_json::json!({"light": light, "dark": dark, "frameMs": frame_ms, "loopMs": loop_ms}))
}
#[test]
fn artwork_json_preserves_live_picture_loop() {
    use tessera_ui::preferences::pages::previews::sample_preview;
    use tessera_ui::preview::artwork::Playback;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    let drawn = DrawnValues::DEFAULT;
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "test",
        LayoutId::Tall,
        &drawn,
        None,
        5,
        Some(Default::default()),
    );
    let picture = node.preview.unwrap();
    let first = picture
        .artwork(&drawn, false, false, 160.0, 100.0, Playback::At(0))
        .unwrap();
    assert!(first.loop_ms > 0);
    let data =
        artwork_json(|dark, playback| picture.artwork(&drawn, dark, false, 160.0, 100.0, playback))
            .unwrap();
    assert_eq!(data["loopMs"], first.loop_ms);
    assert_eq!(
        data["light"]["frames"].as_array().unwrap().len(),
        first.loop_ms.div_ceil(first.frame_ms) as usize
    );
}

/// The `data:` URL of the preview of `layout` with `windows` sample windows, drawn in the dark
/// or the light colors.
pub fn layout_preview_url(
    gallery: &LayoutsGallery,
    layout: LayoutId,
    windows: u64,
    dark: bool,
) -> String {
    svg_data_url(&gallery.render_preview_for(layout, windows, scheme(dark)))
}

/// Like [`layout_preview_url`], with the gap and the screen edges the user set: the big picture
/// of the detail pane.
pub fn layout_detail_preview_url(
    gallery: &LayoutsGallery,
    layout: LayoutId,
    windows: u64,
    dark: bool,
) -> String {
    svg_data_url(&gallery.render_spaced_preview_for(layout, windows, scheme(dark)))
}

fn scheme(dark: bool) -> PreviewColorScheme {
    if dark {
        PreviewColorScheme::Dark
    } else {
        PreviewColorScheme::Light
    }
}

pub use tessera_ui::preferences::{AboutState, DiagnosticsState, LayoutsGallery, RulesState};
