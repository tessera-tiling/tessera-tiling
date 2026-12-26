// SPDX-License-Identifier: GPL-3.0-or-later
//! Building a scene: the layout engine's arrangement of a layout, one arrival at a time.

use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, OutputWidth, WindowId, WindowTile,
    compute_layout_with_margins,
};

use super::scene::{PreviewScene, PreviewWindow, drawn_rect};
use super::spacing::is_accent;
use super::{PreviewRect, SAMPLE_WINDOWS};
use crate::toolkit::drawn::{DrawnValues, PREVIEW_AREA};

/// Time between two arrivals, in milliseconds.
const STEP_MS: u32 = 950;
/// Time a change takes to settle, in milliseconds.
const SETTLE_MS: u32 = 620;
/// Time the finished arrangement stays on screen, in milliseconds.
const HOLD_MS: u32 = 2200;
/// Time the windows take to fade before the loop restarts, in milliseconds.
const EXIT_MS: u32 = 480;

/// Sample frames for the floating layout, which places nothing by itself.
fn floating_frames(area: Rect) -> Vec<Rect> {
    let thumbnail = DrawnValues::DEFAULT.thumbnail;
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    (0..thumbnail.floating_max)
        .filter_map(|index| {
            let step = index as f64;
            Rect::new(
                area.x()
                    + (width * (thumbnail.floating_start.0 - step * thumbnail.floating_step.0))
                        as i32,
                area.y()
                    + (height * (thumbnail.floating_start.1 - step * thumbnail.floating_step.1))
                        as i32,
                (width * thumbnail.floating_size.0) as u32,
                (height * thumbnail.floating_size.1) as u32,
            )
        })
        .collect()
}

/// The arrangement of the first `count` windows in `area`.
pub(crate) fn arrangement_in(
    layout: LayoutId,
    count: u64,
    options: &LayoutOptions,
    area: Rect,
) -> Option<Vec<Rect>> {
    if layout == LayoutId::Floating {
        let mut frames = floating_frames(area);
        frames.truncate(usize::try_from(count).ok()?);
        return Some(frames);
    }

    let tiles: Vec<WindowTile> = (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let mut request = LayoutRequest::new(layout, area, &tiles, options);
    // The picture represents a desktop. Its canvas width is not a monitor measurement.
    if layout == LayoutId::AdaptiveColumns {
        request.width = OutputWidth::Estimated { mm: 697 };
    }
    let placements = compute_layout_with_margins(request).ok()?;

    tiles
        .iter()
        .map(|tile| {
            placements
                .iter()
                .find(|placement| placement.window == tile.window)
                .map(|placement| placement.frame)
        })
        .collect()
}

/// The arrangement of the first `count` windows.
pub(crate) fn arrangement(
    layout: LayoutId,
    count: u64,
    options: &LayoutOptions,
) -> Option<Vec<Rect>> {
    arrangement_in(layout, count, options, PREVIEW_AREA)
}

/// The drawn frames of the finished arrangement of `windows` windows, in
/// opening order; `None` when the layout engine refuses the request.
pub fn arrangement_frames(
    layout: LayoutId,
    windows: u64,
    options: &LayoutOptions,
) -> Option<Vec<PreviewRect>> {
    let frames = arrangement(layout, windows, options)?;
    Some(
        frames
            .into_iter()
            .map(|frame| drawn_rect(PREVIEW_AREA, frame, None))
            .collect(),
    )
}

/// Builds a preview scene for `layout` and `options` with the [`SAMPLE_WINDOWS`] sample windows.
///
/// Returns `None` only if the underlying layout engine produces an error; never panics.
pub fn build_scene(layout: LayoutId, options: &LayoutOptions) -> Option<PreviewScene> {
    build_scene_with(layout, options, SAMPLE_WINDOWS)
}

/// Builds a preview scene that opens `windows` windows one after the other (at least one:
/// a preview of no window shows the first). The Layouts page lets the reader change the
/// count of sample windows; only the preview changes, nothing is saved.
///
/// Returns `None` only if the underlying layout engine produces an error; never panics.
pub fn build_scene_with(
    layout: LayoutId,
    options: &LayoutOptions,
    windows: u64,
) -> Option<PreviewScene> {
    build_scene_in(layout, options, windows, PREVIEW_AREA)
}

/// Builds a preview scene in `area` that opens `windows` windows one after the other.
pub(crate) fn build_scene_in(
    layout: LayoutId,
    options: &LayoutOptions,
    windows: u64,
    area: Rect,
) -> Option<PreviewScene> {
    let windows = if layout == LayoutId::Floating {
        let floating_max =
            u64::try_from(DrawnValues::DEFAULT.thumbnail.floating_max).unwrap_or(u64::MAX);
        windows.min(floating_max)
    } else {
        windows
    };
    let steps = (1..=windows.max(1))
        .map(|count| arrangement_in(layout, count, options, area))
        .collect::<Option<Vec<_>>>()?;

    let finished = steps.last()?;
    let accent = |index: usize| is_accent(layout, options, index, finished.len());
    let windows = finished
        .iter()
        .enumerate()
        .map(|(index, frame)| PreviewWindow {
            frame: *frame,
            enter_delay_ms: u32::try_from(index).unwrap_or(0).saturating_mul(STEP_MS),
            index,
            accent: accent(index),
        })
        .collect();

    Some(PreviewScene {
        layout,
        area,
        windows,
        steps,
        enter_ms: SETTLE_MS,
        hold_ms: HOLD_MS,
        exit_ms: EXIT_MS,
        spacing: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_columns_preview_shows_two_columns_on_a_desktop() {
        let scene = build_scene(LayoutId::AdaptiveColumns, &LayoutOptions::default()).unwrap();
        let frames: Vec<_> = scene
            .windows
            .iter()
            .map(|window| {
                let frame = window.frame;
                (frame.x(), frame.y(), frame.width(), frame.height())
            })
            .collect();
        assert_eq!(
            frames,
            [
                (0, 0, 80, 50),
                (0, 50, 80, 50),
                (80, 0, 80, 50),
                (80, 50, 80, 50)
            ]
        );
    }

    #[test]
    fn column_preview_follows_the_engine_main_pane() {
        let options = LayoutOptions::default();
        let scene = build_scene_with(LayoutId::Column, &options, 4).unwrap();
        let tiles: Vec<WindowTile> = (1..=4)
            .map(|id| WindowTile {
                window: WindowId::new(id),
            })
            .collect();
        let placements =
            tessera_core::layout::compute_layout(LayoutId::Column, PREVIEW_AREA, &tiles, &options)
                .unwrap();
        assert_eq!(scene.windows.len(), 4);
        for (preview, placement) in scene.windows.iter().zip(&placements) {
            assert_eq!(preview.frame, placement.frame);
        }
        assert_eq!(scene.windows[0].frame.width(), PREVIEW_AREA.width() / 2);
    }

    #[test]
    fn floating_windows_fill_like_tiled_windows() {
        let scene = build_scene(LayoutId::Floating, &LayoutOptions::default()).unwrap();
        let plan = crate::preview::scene_plan_settled(
            &scene,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
            160.0,
            100.0,
        )
        .unwrap();
        assert!(
            plan.windows
                .iter()
                .all(|window| window.fill == crate::preview::PaletteRole::WindowFill)
        );
        assert!(
            plan.windows
                .iter()
                .all(|window| window.dash.is_some() && window.title_line.is_none())
        );
    }

    #[test]
    fn floating_frames_follow_drawn_thumbnail_values() {
        let thumbnail = DrawnValues::DEFAULT.thumbnail;
        let frames = arrangement(
            LayoutId::Floating,
            SAMPLE_WINDOWS,
            &LayoutOptions::default(),
        )
        .unwrap();
        assert_eq!(frames.len(), thumbnail.floating_max);
        let (width, height) = (
            f64::from(PREVIEW_AREA.width()),
            f64::from(PREVIEW_AREA.height()),
        );
        for (index, frame) in frames.iter().enumerate() {
            let step = index as f64;
            assert_eq!(
                *frame,
                Rect::new(
                    (width * (thumbnail.floating_start.0 - step * thumbnail.floating_step.0))
                        as i32,
                    (height * (thumbnail.floating_start.1 - step * thumbnail.floating_step.1))
                        as i32,
                    (width * thumbnail.floating_size.0) as u32,
                    (height * thumbnail.floating_size.1) as u32,
                )
                .unwrap()
            );
        }
    }

    #[test]
    fn a_scene_opens_the_windows_it_is_asked_for() {
        for windows in 1..=6_u64 {
            let scene = build_scene_with(LayoutId::ALL[0], &LayoutOptions::default(), windows)
                .expect("a scene");
            assert_eq!(scene.steps.len() as u64, windows);
            assert_eq!(scene.windows.len() as u64, windows);
        }
        // Nothing to open still shows one window; the plain scene keeps the sample count.
        let options = LayoutOptions::default();
        assert_eq!(
            build_scene_with(LayoutId::ALL[0], &options, 0),
            build_scene_with(LayoutId::ALL[0], &options, 1)
        );
        assert_eq!(
            build_scene(LayoutId::ALL[0], &options),
            build_scene_with(LayoutId::ALL[0], &options, SAMPLE_WINDOWS)
        );
    }
}
