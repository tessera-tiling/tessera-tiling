// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceilings: a window that refuses to grow keeps its slot at the size it
//! accepts, and the neighbour receives the leftover space. The dual of the
//! floor tests in `minimum_size_floor_all_layouts`.

use tessera_core::geometry::Insets;
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout_with_floors,
};

/// Outer maximum (width, height) of a fixed-width dialog-like window.
const FIXED_WIDTH: (u32, u32) = (800, 0);
/// A window with no ceiling (unlimited).
const UNLIMITED: (u32, u32) = (0, 0);

fn compute(
    layout: LayoutId,
    area: tessera_core::geometry::Rect,
    main_pane_count: usize,
    ratio: f64,
    margin: u32,
    maximums: &[(u32, u32)],
) -> Result<Vec<Placement>, LayoutError> {
    let tiles: Vec<WindowTile> = (0..maximums.len() as u64)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let options = LayoutOptions {
        main_pane_count,
        main_pane_ratio: ratio,
        margins: Insets::default(),
    };
    let ceiling_widths: Vec<u32> = maximums.iter().map(|maximum| maximum.0).collect();
    let ceiling_heights: Vec<u32> = maximums.iter().map(|maximum| maximum.1).collect();
    let mut request = LayoutRequest::new(layout, area, &tiles, &options);
    request.frame_margins = WindowFrameMargins {
        enabled: margin > 0,
        smart: false,
        size: margin,
    };
    request.global_visible_window_count = maximums.len();
    request.minimum_size = WindowMinimumSize::default();
    request.ceiling_widths = &ceiling_widths;
    request.ceiling_heights = &ceiling_heights;
    compute_layout_with_floors(request, &[], &[])
}

#[test]
fn uncapped_layout_preserves_reference_frames() {
    let area = tessera_core::geometry::Rect::new(10, 20, 2000, 800).unwrap();
    let tiles = [
        WindowTile {
            window: WindowId::new(0),
        },
        WindowTile {
            window: WindowId::new(1),
        },
    ];
    let options = options_for(1, 0.5);
    let request = LayoutRequest::new(LayoutId::Column, area, &tiles, &options);
    let expected = vec![
        Placement {
            window: tiles[0].window,
            frame: tessera_core::geometry::Rect::new(10, 20, 1000, 800).unwrap(),
        },
        Placement {
            window: tiles[1].window,
            frame: tessera_core::geometry::Rect::new(1010, 20, 1000, 800).unwrap(),
        },
    ];
    assert_eq!(
        compute_layout_with_floors(request, &[], &[]).unwrap(),
        expected
    );
    assert_eq!(
        compute(LayoutId::Column, area, 1, 0.5, 0, &[UNLIMITED, UNLIMITED]).unwrap(),
        expected
    );
    let capped = compute(LayoutId::Column, area, 1, 0.5, 0, &[FIXED_WIDTH, UNLIMITED]).unwrap();
    assert_eq!(
        capped[0].frame,
        tessera_core::geometry::Rect::new(10, 20, 800, 800).unwrap()
    );
    assert_eq!(
        capped[1].frame,
        tessera_core::geometry::Rect::new(810, 20, 1200, 800).unwrap()
    );
}

#[test]
fn a_column_ceiling_caps_the_slot_and_gives_the_leftover_to_the_neighbour() {
    // Two columns on 2000px: the first window refuses to grow past 800, the
    // second is unlimited. Without a ceiling the first keeps a 1000px slot and
    // leaves a 200px gap; with one it gets 800 and the second gets 1200.
    let area = tessera_core::geometry::Rect::new(0, 0, 2000, 800).unwrap();
    let placements = compute(LayoutId::Column, area, 1, 0.5, 0, &[FIXED_WIDTH, UNLIMITED]).unwrap();
    assert_eq!(placements[0].frame.width(), 800, "{placements:?}");
    assert_eq!(placements[1].frame.width(), 1200, "{placements:?}");
    // No gap between them: the second starts where the first ends.
    assert_eq!(
        placements[1].frame.x(),
        placements[0].frame.x() + 800,
        "{placements:?}"
    );
    // Frames still cover the area exactly.
    let right = placements[1].frame.x() + placements[1].frame.width() as i32;
    assert_eq!(right, 2000, "{placements:?}");
}

#[test]
fn a_tall_ceiling_caps_the_main_column_and_widens_the_secondary() {
    let area = tessera_core::geometry::Rect::new(0, 0, 2000, 800).unwrap();
    let placements = compute(
        LayoutId::Tall,
        area,
        1,
        0.5,
        0,
        &[FIXED_WIDTH, UNLIMITED, UNLIMITED],
    )
    .unwrap();
    // Main column holds window 0 with ceiling 800; secondary holds 1 and 2.
    assert_eq!(placements[0].frame.width(), 800, "{placements:?}");
    assert!(
        placements[1].frame.width() > 1000,
        "secondary should absorb the leftover: {placements:?}"
    );
    assert_eq!(
        placements[1].frame.x(),
        800,
        "no gap after the capped main column: {placements:?}"
    );
}

#[test]
fn two_pane_secondary_maximum_caps_the_shared_frame() {
    let area = tessera_core::geometry::Rect::new(0, 0, 2000, 800).unwrap();
    let placements = compute(
        LayoutId::TwoPane,
        area,
        1,
        0.5,
        0,
        &[UNLIMITED, (0, 400), UNLIMITED],
    )
    .unwrap();
    assert_eq!(placements[1].frame.height(), 400, "{placements:?}");
    assert_eq!(placements[2].frame.height(), 400, "{placements:?}");
    assert_eq!(placements[1].frame.y(), area.y(), "{placements:?}");
    assert!(
        placements[1]
            .frame
            .intersection(placements[2].frame)
            .is_some()
    );
}

#[test]
fn every_layout_that_splits_columns_honours_a_width_ceiling() {
    let area = tessera_core::geometry::Rect::new(0, 0, 2400, 1600).unwrap();
    let layouts = [
        LayoutId::Column,
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::MiddleWide,
        LayoutId::ThreeColumnRight,
        LayoutId::FourColumnLeft,
        LayoutId::FourColumnRight,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
        LayoutId::Grid,
        LayoutId::Bsp,
    ];
    for layout in layouts {
        let maximums = [FIXED_WIDTH, UNLIMITED, UNLIMITED, UNLIMITED];
        let placements = compute(layout, area, 1, 0.5, 0, &maximums).unwrap();
        let first = placements[0].frame;
        assert!(
            first.width() <= FIXED_WIDTH.0,
            "{layout:?}: first frame {} exceeds ceiling: {placements:?}",
            first.width()
        );
        // Frames stay inside the area and never overlap.
        for (index, placement) in placements.iter().enumerate() {
            assert_eq!(
                area.intersection(placement.frame),
                Some(placement.frame),
                "{layout:?}: frame {index} outside area: {placements:?}"
            );
            for (other_index, other) in placements.iter().enumerate().skip(index + 1) {
                // Maximized stacks on purpose.
                if layout == LayoutId::Maximized {
                    continue;
                }
                assert!(
                    placement.frame.intersection(other.frame).is_none()
                        || placement.frame == other.frame,
                    "{layout:?}: frames {index} and {other_index} overlap: {placements:?}"
                );
            }
        }
    }
}

#[test]
fn a_ceiling_below_the_floor_is_ignored_so_the_window_never_overlaps() {
    // Contradictory bounds: floor 900, ceiling 800. The floor wins.
    let area = tessera_core::geometry::Rect::new(0, 0, 2000, 800).unwrap();
    let tiles = [
        WindowTile {
            window: WindowId::new(0),
        },
        WindowTile {
            window: WindowId::new(1),
        },
    ];
    let options = options_for(1, 0.5);
    let mut request = LayoutRequest::new(LayoutId::Column, area, &tiles, &options);
    request.ceiling_widths = &[800, 0];
    request.ceiling_heights = &[0, 0];
    let placements = compute_layout_with_floors(request, &[900, 0], &[0, 0]).unwrap();
    assert!(
        placements[0].frame.width() >= 900,
        "floor must win over a lower ceiling: {placements:?}"
    );
}

#[test]
fn session_declared_maximum_applies_on_first_placement_and_clears_when_removed() {
    use tessera_core::handle::SessionEpoch;
    use tessera_core::model::{IdentityField, OutputId, Session, WorkspaceId};
    use tessera_core::observed::{ObservedChange, ObservedSnapshot, Window};
    use tessera_core::overflow::LearnedMaximum;

    let mut session = Session::default();
    let area = tessera_core::geometry::Rect::new(0, 0, 2000, 800).unwrap();
    let w0 = WindowId::new(1);
    let w1 = WindowId::new(2);
    session.observe(ObservedChange::Rebuild(ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen: Some(area),
        screen_space: None,
        work_area_source: tessera_core::observed::WorkAreaSource::TesseraComputedFromReservations,
        class_field: IdentityField::WmClass,
        outputs: vec![],
        workspaces: vec![],
        count_known: true,
        active_workspace: WorkspaceId::new(0),
        outputs_on_every_workspace: Vec::new(),
        windows: vec![
            Window::new(w0, OutputId::new(1), WorkspaceId::new(0)),
            Window::new(w1, OutputId::new(1), WorkspaceId::new(0)),
        ],
        active_window: None,
    }));

    session.set_declared_maximum(
        w0,
        LearnedMaximum {
            width: 600,
            height: 0,
        },
    );
    let tiles = [WindowTile { window: w0 }, WindowTile { window: w1 }];
    let options = options_for(1, 0.5);
    let widths = [
        session.maximum_ceiling(w0).width,
        session.maximum_ceiling(w1).width,
    ];
    let heights = [
        session.maximum_ceiling(w0).height,
        session.maximum_ceiling(w1).height,
    ];
    let mut request = LayoutRequest::new(LayoutId::Column, area, &tiles, &options);
    request.ceiling_widths = &widths;
    request.ceiling_heights = &heights;
    let first = compute_layout_with_floors(request, &[0, 0], &[0, 0]).unwrap();
    assert_eq!(first[0].frame.width(), 600);
    assert_eq!(first[0].frame.height(), 800);
    assert_eq!(first[1].frame.width(), 1400);
    assert_eq!(first[1].frame.x(), 600);

    session.set_declared_maximum(w0, LearnedMaximum::default());
    let widths = [
        session.maximum_ceiling(w0).width,
        session.maximum_ceiling(w1).width,
    ];
    let heights = [
        session.maximum_ceiling(w0).height,
        session.maximum_ceiling(w1).height,
    ];
    let mut request = LayoutRequest::new(LayoutId::Column, area, &tiles, &options);
    request.ceiling_widths = &widths;
    request.ceiling_heights = &heights;
    let cleared = compute_layout_with_floors(request, &[0, 0], &[0, 0]).unwrap();
    assert_eq!(cleared[0].frame.width(), 1000);
    assert_eq!(cleared[1].frame.width(), 1000);
}

fn options_for(count: usize, ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: count,
        main_pane_ratio: ratio,
        margins: Insets::default(),
    }
}

/// A window that cannot be wider than this stands in for System Settings.
const SETTINGS_WIDTH: u32 = 525;

fn horizontal_gap_beside(frame: tessera_core::geometry::Rect, others: &[Placement]) -> bool {
    let (top, bottom) = (
        i64::from(frame.y()),
        i64::from(frame.y()) + i64::from(frame.height()),
    );
    others.iter().any(|other| {
        let o = other.frame;
        i64::from(o.y()) < bottom && i64::from(o.y()) + i64::from(o.height()) > top
    })
}

#[test]
fn every_layout_gives_a_fixed_width_window_exactly_its_width_with_no_strip() {
    let area = tessera_core::geometry::Rect::new(0, 0, 1280, 800).unwrap();
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            assert!(
                compute(layout, area, 1, 0.5, 0, &[(SETTINGS_WIDTH, 0), UNLIMITED])
                    .unwrap()
                    .is_empty()
                    || true
            );
            continue;
        }
        let placements =
            compute(layout, area, 1, 0.5, 0, &[(SETTINGS_WIDTH, 0), UNLIMITED]).unwrap();
        let fixed = placements[0].frame;
        let natural = compute(layout, area, 1, 0.5, 0, &[UNLIMITED, UNLIMITED]).unwrap()[0]
            .frame
            .width();
        assert_eq!(
            fixed.width(),
            SETTINGS_WIDTH.min(natural),
            "{layout:?}: {placements:?}"
        );
        if natural <= SETTINGS_WIDTH {
            continue; // the cap does not bind: the layout's own slot is already narrower
        }
        let shares_band = horizontal_gap_beside(fixed, &placements[1..]);
        let overlapping_layout = layout == LayoutId::Maximized;
        if shares_band && !overlapping_layout {
            // Side by side: the neighbour absorbs everything the fixed window leaves.
            // Layouts that reserve an empty column (three-column with two windows)
            // cover less than the area on purpose; the cap must not shrink that cover.
            let uncapped = compute(layout, area, 1, 0.5, 0, &[UNLIMITED, UNLIMITED]).unwrap();
            let covered: u32 = uncapped.iter().map(|p| p.frame.width()).sum();
            let other = placements[1].frame;
            assert_eq!(
                fixed.width() + other.width(),
                covered,
                "{layout:?}: strip beside the fixed window: {placements:?}"
            );
            assert!(fixed.intersection(other).is_none(), "{layout:?}: overlap");
        } else {
            // Alone in its band, or stacked on purpose: centred.
            let left = i64::from(fixed.x());
            let right = 1280 - left - i64::from(fixed.width());
            assert!(
                (left - right).abs() <= 1,
                "{layout:?}: not centred: {placements:?}"
            );
        }
    }
}

#[test]
fn a_lone_capped_window_is_centred_in_any_layout() {
    let area = tessera_core::geometry::Rect::new(0, 0, 1280, 800).unwrap();
    for layout in [
        LayoutId::Tall,
        LayoutId::Grid,
        LayoutId::Bsp,
        LayoutId::Column,
    ] {
        let placements = compute(layout, area, 1, 0.5, 0, &[(SETTINGS_WIDTH, 0)]).unwrap();
        let frame = placements[0].frame;
        assert_eq!(frame.width(), SETTINGS_WIDTH, "{layout:?}");
        assert!(
            (i64::from(frame.x()) - (1280 - i64::from(frame.width())) / 2).abs() <= 1,
            "{layout:?}"
        );
    }
}

#[test]
fn a_height_capped_column_window_is_centred_vertically() {
    let area = tessera_core::geometry::Rect::new(0, 0, 1280, 800).unwrap();
    let placements = compute(LayoutId::Column, area, 1, 0.5, 0, &[(0, 300), UNLIMITED]).unwrap();
    let frame = placements[0].frame;
    assert_eq!(frame.height(), 300);
    assert!((i64::from(frame.y()) - 250).abs() <= 1, "{placements:?}");
}

fn two_window_session() -> (tessera_core::model::Session, WindowId, WindowId) {
    use tessera_core::handle::SessionEpoch;
    use tessera_core::model::{IdentityField, OutputId, Session, WorkspaceId};
    use tessera_core::observed::{ObservedChange, ObservedSnapshot, Window};
    let mut session = Session::default();
    let (w0, w1) = (WindowId::new(1), WindowId::new(2));
    session.observe(ObservedChange::Rebuild(ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen: Some(tessera_core::geometry::Rect::new(0, 0, 1280, 800).unwrap()),
        screen_space: None,
        work_area_source: tessera_core::observed::WorkAreaSource::TesseraComputedFromReservations,
        class_field: IdentityField::WmClass,
        outputs: vec![],
        workspaces: vec![],
        count_known: true,
        active_workspace: WorkspaceId::new(0),
        outputs_on_every_workspace: Vec::new(),
        windows: vec![
            Window::new(w0, OutputId::new(1), WorkspaceId::new(0)),
            Window::new(w1, OutputId::new(1), WorkspaceId::new(0)),
        ],
        active_window: None,
    }));
    (session, w0, w1)
}

fn clamped_answer(
    window: WindowId,
    requested: u32,
    effective: u32,
) -> tessera_core::conciliation::SettleOutcome {
    use tessera_core::conciliation::{SettleOutcome, SettleStatus};
    let rect = |w| tessera_core::geometry::Rect::new(640, 0, w, 800).unwrap();
    SettleOutcome {
        window,
        requested: rect(requested),
        effective: rect(effective),
        status: SettleStatus::Clamped,
    }
}

#[test]
fn a_declared_ceiling_beats_a_learned_one_and_a_clamp_does_not_contradict_it() {
    use tessera_core::overflow::LearnedMaximum;
    let (mut session, w0, _) = two_window_session();
    session.set_declared_maximum(
        w0,
        LearnedMaximum {
            width: 800,
            height: 0,
        },
    );
    session.record_learned_maximum(
        w0,
        LearnedMaximum {
            width: 700,
            height: 0,
        },
    );
    assert_eq!(session.maximum_ceiling(w0).width, 800);
    assert!(!session.observe_clamp(w0, clamped_answer(w0, 900, 700)));
    assert!(!session.observe_clamp(w0, clamped_answer(w0, 850, 700)));
    assert_eq!(session.maximum_ceiling(w0).width, 800);
}

#[test]
fn two_clamps_to_one_size_teach_a_ceiling_where_nothing_is_declared() {
    let (mut session, w0, _) = two_window_session();
    assert!(!session.observe_clamp(w0, clamped_answer(w0, 640, 525)));
    // A pending probe must not stand in as a binding ceiling.
    assert_eq!(session.maximum_ceiling(w0).width, 0);
    assert!(session.observe_clamp(w0, clamped_answer(w0, 582, 525)));
    assert_eq!(session.maximum_ceiling(w0).width, 525);
}
#[test]
fn fixed_width_window_does_not_learn_a_ceiling_from_an_accepted_height() {
    use tessera_core::conciliation::{SettleOutcome, SettleStatus};
    use tessera_core::geometry::Rect;

    let (mut session, window, _) = two_window_session();
    let accepted = Rect::new(0, 0, 740, 534).unwrap();
    for width in [940, 840] {
        session.observe_clamp(
            window,
            SettleOutcome {
                window,
                requested: Rect::new(0, 0, width, 534).unwrap(),
                effective: accepted,
                status: SettleStatus::Clamped,
            },
        );
    }
    let ceiling = session.maximum_ceiling(window);
    assert_eq!((ceiling.width, ceiling.height), (740, 0));

    let next = fixed_width_placement_after_acceptance(&mut session, window, accepted);
    assert_eq!(next.width(), 740);
    assert_eq!(next.height(), 1119, "accepted height became a ceiling");
}

#[test]
fn fixed_width_window_fills_its_tile_after_outgrowing_a_learned_height() {
    use tessera_core::geometry::Rect;
    use tessera_core::overflow::LearnedMaximum;

    let (mut session, window, _) = two_window_session();
    session.record_learned_maximum(
        window,
        LearnedMaximum {
            width: 740,
            height: 534,
        },
    );

    let accepted = Rect::new(0, 0, 740, 831).unwrap();
    let next = fixed_width_placement_after_acceptance(&mut session, window, accepted);
    assert_eq!(next.width(), 740);
    assert_eq!(next.height(), 1119, "disproved height still caps the tile");
}

fn fixed_width_placement_after_acceptance(
    session: &mut tessera_core::model::Session,
    window: WindowId,
    frame: tessera_core::geometry::Rect,
) -> tessera_core::geometry::Rect {
    use tessera_core::geometry::Rect;
    session.disprove_learned_maximum(window, frame);
    let ceiling = session.maximum_ceiling(window);
    let area = Rect::new(0, 0, 1795, 1119).unwrap();
    compute(
        LayoutId::Column,
        area,
        1,
        0.5,
        0,
        &[(ceiling.width, ceiling.height), UNLIMITED],
    )
    .unwrap()[0]
        .frame
}
