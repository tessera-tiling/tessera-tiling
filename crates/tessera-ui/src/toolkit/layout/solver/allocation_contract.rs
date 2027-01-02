// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn measure(minimum: i32, natural: i32, rule: SizeRule) -> FlowMeasure {
    FlowMeasure {
        minimum,
        natural,
        rule,
    }
}

#[test]
fn allocation_awards_the_spare_pixel_to_the_first_expander() {
    let sizes = [measure(10, 20, SizeRule::Intrinsic); 3];
    assert_eq!(
        allocate_measured_flow(Axis::Horizontal, &sizes, 63, |at| at != 1, |_| 0),
        [22, 20, 21]
    );
    assert_eq!(
        allocate_measured_flow(Axis::Horizontal, &sizes, 32, |_| false, |_| 0),
        [12, 10, 10]
    );
    assert_eq!(
        allocate_measured_flow(Axis::Vertical, &sizes, 42, |at| at != 1, |_| 0),
        [20, 12, 10]
    );
}

#[test]
fn allocation_keeps_fill_minima_and_shares_visible_widths_after_margins() {
    let sizes = [
        measure(50, 60, SizeRule::Fill),
        measure(10, 30, SizeRule::Fill),
        measure(10, 30, SizeRule::Fill),
        measure(10, 10, SizeRule::Intrinsic),
    ];
    assert_eq!(
        allocate_measured_flow(
            Axis::Horizontal,
            &sizes,
            123,
            |_| false,
            |at| [10, 3, 6, 0][at]
        ),
        [50, 30, 33, 10]
    );
    let half = SizeRule::Fraction(1, std::num::NonZeroU16::new(2).unwrap());
    let sizes = [
        measure(10, 10, half),
        measure(10, 50, SizeRule::Intrinsic),
        measure(10, 10, SizeRule::Fill),
    ];
    assert_eq!(
        allocate_measured_flow(Axis::Horizontal, &sizes, 82, |_| false, |_| 0),
        [41, 31, 10]
    );
}

#[test]
fn allocation_respects_full_line_capability_and_does_not_award_inline_remainder() {
    let part = |accepts_full_line: bool| InlineMeasure {
        minimum: 10,
        natural: 22,
        grows: true,
        full_line: true,
        accepts_full_line,
        give_way: GiveWay::Late,
    };
    assert_eq!(
        allocate_inline_line([part(true)].into_iter(), 53, 0, true, true),
        [53]
    );
    assert_eq!(
        allocate_inline_line([part(false); 2].into_iter(), 53, 0, true, true),
        [26, 26]
    );
    let fixed = InlineMeasure {
        grows: false,
        natural: 30,
        ..part(false)
    };
    assert_eq!(
        allocate_inline_line([fixed; 2].into_iter(), 45, 0, true, false),
        [15, 30]
    );
}

#[test]
fn allocation_caps_the_compact_wrap_room_before_applying_its_insets() {
    let narrow = WindowSpec::PREFERENCES.narrow_width();
    let compact = CompactWrap::new(
        true,
        Compact::Wrap,
        narrow + 100,
        12,
        4,
        Some(Spacing::Tight),
        &super::super::tests::Table,
    );
    assert_eq!(compact.room(), narrow - 24 - 8);
    assert_eq!(compact.gap(), 4);
    assert_eq!(
        compact.part_width(SizeRule::Intrinsic, true, None, || unreachable!()),
        compact.room()
    );
    assert_eq!(compact.part_width(SizeRule::Fill, true, None, || 37), 37);
    let least = compact.part_width(SizeRule::Fill, false, Some(260), || unreachable!());
    assert_eq!(least, 260);
    assert_eq!(
        WrapTrack::Fields.track(NodeKind::Choice, SizeRule::Intrinsic, true),
        TrackShare::Equal
    );
    assert_eq!(
        WrapTrack::Fields.track(NodeKind::Choice, SizeRule::Fill, false),
        TrackShare::Intrinsic
    );
    assert_eq!(
        WrapTrack::Fields.track(NodeKind::TextField, SizeRule::Intrinsic, false),
        TrackShare::Equal
    );
    assert!(layout_pass_allowed(3, 3));
    assert!(!layout_pass_allowed(3, 4));
}

#[test]
fn allocation_keeps_native_content_width_and_rtl_on_its_own_line() {
    assert!(can_inline_sentence(100, 100, false));
    assert!(!can_inline_sentence(100, 100, true));
    assert_eq!(
        peer_cross_alignment(
            Align::Stretch,
            Axis::Vertical,
            NodeKind::Info,
            Span::Content,
            || true
        ),
        Align::Start
    );
    assert_eq!(
        peer_cross_alignment(
            Align::Start,
            Axis::Vertical,
            NodeKind::Info,
            Span::Full,
            || true
        ),
        Align::Stretch
    );
    let stretch = allocate_row(false, true, Align::Start, || true);
    assert!(!stretch.expand_title);
    assert_eq!(stretch.controls, Align::Stretch);
    let trailing = allocate_row(false, true, Align::Start, || false);
    assert!(trailing.expand_title);
    assert_eq!(trailing.controls, Align::End);
    assert_eq!(text_scaled_length(31, desktop_text_scale(Some(120.0))), 39);
    assert_eq!(text_scaled_length(31, desktop_text_scale(Some(72.0))), 31);
}

#[test]
fn a_number_box_grows_with_the_text_and_is_never_under_its_declared_width() {
    for (scale, expected) in [(0.8, 76), (1.0, 76), (1.5, 114), (2.25, 171)] {
        assert_eq!(number_box_width(76, scale), expected, "text scale {scale}");
    }
}
