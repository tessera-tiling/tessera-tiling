// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use std::time::Duration;
use tessera_core::geometry::Rect;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::toolkit::names::DefaultThemePalette;
use tessera_ui::toolkit::paint::PointF;
use tessera_ui::toolkit::paint::RectF;
use tessera_ui::toolkit::paint::Rgba;
use tessera_ui::toolkit::paint::VectorPainter;
use tessera_ui::*;

#[test]
fn comparison_has_four_sample_windows_even_for_stacked_layouts() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
    use tessera_ui::preview::artwork::{Playback, comparison_miniatures};
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::hud::HudParts;
    let mut notice = HudNotice::told(Level::Info, "offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Maximized),
        HudPictureSource::BuiltIn(LayoutId::Tall),
    ));
    let tree = Hud::tree(&notice);
    let samples = HudParts::of(&tree).unwrap().comparison.unwrap();
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        samples.now_name.text.as_ref().unwrap().resolve(&localizer),
        localizer.text(tessera_ui::preferences::layout_message(LayoutId::Maximized))
    );
    assert_eq!(
        samples
            .suggested_name
            .text
            .as_ref()
            .unwrap()
            .resolve(&localizer),
        localizer.text(tessera_ui::preferences::layout_message(LayoutId::Tall))
    );
    let before = samples.now.miniature.as_ref().unwrap();
    let after = samples.suggested.miniature.as_ref().unwrap();
    assert_eq!(before.tiled.len() + before.floating.len(), 4);
    assert_eq!(after.tiled.len() + after.floating.len(), 4);
    assert!(comparison_miniatures(before, after, Playback::At(600)).is_some());
}

#[test]
fn evaluated_comparison_uses_trial_frames_and_window_identity() {
    use tessera_core::layout::{Placement, WindowId};
    use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
    use tessera_ui::preview::artwork::{Playback, comparison_miniatures};
    use tessera_ui::toolkit::{component::Level, hud::HudParts};
    let area = Rect::new(100, 50, 1000, 500).unwrap();
    let frame = |id, x, y, w, h| Placement {
        window: WindowId::new(id),
        frame: Rect::new(x, y, w, h).unwrap(),
    };
    let before = vec![frame(1, 100, 50, 500, 500), frame(2, 600, 50, 500, 500)];
    let after = vec![frame(2, 100, 300, 1000, 250), frame(1, 100, 50, 1000, 250)];
    let picture = |name: &str, placements| HudPictureSource::Evaluated {
        name: name.into(),
        area,
        placements,
    };
    let mut notice = HudNotice::told(Level::Info, "offer");
    notice.comparison = Some((picture("Current", before), picture("Script", after)));
    let tree = Hud::tree(&notice);
    let parts = HudParts::of(&tree).unwrap().comparison.unwrap();
    let first = parts.now.miniature.as_ref().unwrap();
    let second = parts.suggested.miniature.as_ref().unwrap();
    assert_eq!(
        first.tiled.iter().map(|p| p.window).collect::<Vec<_>>(),
        second.tiled.iter().map(|p| p.window).collect::<Vec<_>>()
    );
    assert_eq!(first.tiled[0].rect.width, 80.0);
    assert_eq!(second.tiled[0].rect.width, 160.0);
    assert_eq!(second.tiled[1].rect.y, 50.0);
    assert!(comparison_miniatures(first, second, Playback::At(600)).is_some());
    assert_eq!(
        parts
            .suggested_name
            .text
            .as_ref()
            .unwrap()
            .resolve(&tessera_i18n::Localizer::with_locale("en")),
        "Script"
    );
}

#[test]
fn comparison_with_windows_entering_an_output_keeps_truthful_still_frames() {
    use tessera_core::layout::{Placement, WindowId};
    use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
    use tessera_ui::preview::artwork::{Playback, PreparedSwap, comparison_miniatures};
    use tessera_ui::toolkit::{component::Level, drawn::DrawnValues, hud::HudParts};
    let area = Rect::new(0, 0, 100, 100).unwrap();
    let picture = |ids: &[u64]| HudPictureSource::Evaluated {
        name: "script".into(),
        area,
        placements: ids
            .iter()
            .map(|id| Placement {
                window: WindowId::new(*id),
                frame: area,
            })
            .collect(),
    };
    let mut notice = HudNotice::told(Level::Info, "offer");
    notice.comparison = Some((picture(&[1, 2]), picture(&[2, 3, 4])));
    let tree = Hud::tree(&notice);
    let parts = HudParts::of(&tree).unwrap().comparison.unwrap();
    let first = parts.now.miniature.as_ref().unwrap();
    let second = parts.suggested.miniature.as_ref().unwrap();
    let (drawn_before, drawn_after) =
        comparison_miniatures(first, second, Playback::At(600)).unwrap();
    assert_eq!(&drawn_before, first);
    assert_eq!(&drawn_after, second);
    assert!(
        PreparedSwap::for_hud(first, second, &DrawnValues::DEFAULT, (80, 50), false, false)
            .is_some()
    );
    let empty = picture(&[]);
    notice.comparison = Some((empty, picture(&[2, 3, 4])));
    let tree = Hud::tree(&notice);
    let parts = HudParts::of(&tree).unwrap().comparison.unwrap();
    assert!(
        PreparedSwap::for_hud(
            parts.now.miniature.as_ref().unwrap(),
            parts.suggested.miniature.as_ref().unwrap(),
            &DrawnValues::DEFAULT,
            (80, 50),
            false,
            true
        )
        .is_some()
    );
}
#[test]
fn swap_content_runs_twice_then_holds_and_replays_with_reduced_motion() {
    use tessera_ui::hud::SwapContentTimeline;
    let mut timeline = SwapContentTimeline::new(false);
    assert_eq!(timeline.elapsed_ms(), 0);
    assert_eq!(timeline.frame_index(33), 0);
    assert!(timeline.needs_frame());
    timeline.advance(Duration::from_millis(2450));
    assert_eq!(timeline.elapsed_ms(), 2450);
    assert!(timeline.needs_frame());
    assert_eq!(timeline.frame_index(33), 0);
    timeline.advance(Duration::from_millis(2450));
    assert_eq!(timeline.elapsed_ms(), 4900);
    assert!(!timeline.needs_frame());
    assert_eq!(timeline.frame_index(33), 75);
    timeline.advance(Duration::from_secs(10));
    assert_eq!(timeline.elapsed_ms(), 4900);
    timeline.replay(true);
    assert_eq!(timeline.elapsed_ms(), 4900);
    assert!(!timeline.needs_frame());
    assert_eq!(timeline.frame_index(33), 75);
    timeline.replay(false);
    assert_eq!(timeline.elapsed_ms(), 0);
    assert!(timeline.needs_frame());
}
#[derive(Default)]
struct FakeLayer {
    shown: Vec<Rect>,
    presentations: Vec<(f64, f64)>,
    destroyed: usize,
}

impl HudWindowLayer for FakeLayer {
    fn show_at(&mut self, bounds: Rect) {
        self.shown.push(bounds);
    }

    fn set_presentation(&mut self, opacity: f64, scale: f64) {
        self.presentations.push((opacity, scale));
    }

    fn hide(&mut self) {}

    fn destroy(&mut self) {
        self.destroyed += 1;
    }
}

#[derive(Default)]
struct RecordingPainter {
    fills: usize,
}

impl VectorPainter for RecordingPainter {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _dx: f64, _dy: f64) {}
    fn scale(&mut self, _sx: f64, _sy: f64) {}
    fn fill_rounded_rect(&mut self, _rect: RectF, _radius: f64, _color: Rgba) {
        self.fills += 1;
    }
    fn stroke_rounded_rect(
        &mut self,
        _rect: RectF,
        _radius: f64,
        _color: Rgba,
        _width: f64,
        _dash: Option<(f64, f64)>,
    ) {
    }
    fn stroke_polyline(&mut self, _points: &[PointF], _color: Rgba, _width: f64, _caps: bool) {}
    fn fill_polygon(&mut self, _points: &[PointF], _color: Rgba) {}
    fn draw_centered_text(
        &mut self,
        _rect: RectF,
        _text: &str,
        _size: f64,
        _weight: Weight,
        _color: Rgba,
    ) {
    }
}

#[test]
fn timeline_fades_in_holds_and_hides() {
    let mut timeline = HudTimeline::new(HUD_CARD, Duration::from_millis(500));
    assert!(!timeline.is_visible());
    assert_eq!(timeline.opacity(), 0.0);

    timeline.trigger();
    assert!(timeline.is_visible());
    assert_eq!(timeline.opacity(), 0.0);

    let mid = timeline.advance(Duration::from_millis(80));
    assert!(matches!(mid.phase, HudPhase::FadingIn { .. }));
    assert!(mid.opacity > 0.5 && mid.opacity < 1.0);
    assert!(mid.scale > 0.96 && mid.scale < 1.0);
    assert!(mid.changed);

    let settled = timeline.advance(Duration::from_millis(80));
    assert_eq!(
        settled.phase,
        HudPhase::Visible {
            elapsed: Duration::ZERO
        }
    );
    assert_eq!(settled.opacity, 1.0);
    assert_eq!(settled.scale, 1.0);

    let still_visible = timeline.advance(Duration::from_millis(300));
    assert!(still_visible.visible);

    let done = timeline.advance(Duration::from_millis(200));
    assert_eq!(done.phase, HudPhase::Hidden);
    assert!(!done.visible);
    assert_eq!(done.opacity, 0.0);
}

#[test]
fn reduced_motion_skips_fade_in_and_destroy_is_terminal() {
    let mut timeline =
        HudTimeline::new(HUD_CARD, Duration::from_millis(200)).with_reduced_motion(true);
    timeline.trigger();
    assert_eq!(
        timeline.phase(),
        HudPhase::Visible {
            elapsed: Duration::ZERO
        }
    );
    assert_eq!(timeline.opacity(), 1.0);
    assert_eq!(timeline.scale(), 1.0);

    let mut layer = FakeLayer::default();
    let bounds = Rect::new(10, 20, 200, 80).expect("non-zero rect");
    timeline.sync_layer(&mut layer, bounds);
    assert_eq!(layer.shown, vec![bounds]);
    assert_eq!(layer.presentations, vec![(1.0, 1.0)]);

    timeline.destroy();
    timeline.trigger();
    assert_eq!(timeline.phase(), HudPhase::Destroyed);
    timeline.sync_layer(&mut layer, bounds);
    assert_eq!(layer.destroyed, 1);
}

#[test]
fn paint_delegates_to_paint_hud_card() {
    let timeline = HudTimeline::new(HUD_CARD, Duration::from_millis(200));
    let mut painter = RecordingPainter::default();
    timeline.paint(
        &mut painter,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 90.0,
        },
        &DefaultThemePalette,
        ColorScheme::Dark,
    );
    assert_eq!(painter.fills, 1);
}
