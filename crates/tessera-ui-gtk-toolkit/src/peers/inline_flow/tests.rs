// SPDX-License-Identifier: GPL-3.0-or-later

use tessera_ui_test_support::assert_eq;

use super::*;
use crate::preferences::display_available;

const FIRST_LINE: &str = "Reorder the layouts with";

#[test]
#[ignore = "live session: requires a GTK display"]
fn non_expanding_early_child_yields_before_wrapping() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let early = gtk4::Label::new(Some("a long early child with several words"));
        early.set_wrap(true);
        early.set_size_request(20, -1);
        mark_give_way(early.upcast_ref(), GiveWay::Early);
        let late = gtk4::Label::new(Some("a late child with several words"));
        late.set_wrap(true);
        late.set_size_request(20, -1);
        let width = early.measure(gtk4::Orientation::Horizontal, -1).0
            + late.measure(gtk4::Orientation::Horizontal, -1).1
            + 12;
        flow.append(&early);
        flow.append(&late);
        let height = flow.measure(gtk4::Orientation::Vertical, width).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let early = early.compute_bounds(&flow).expect("early bounds");
        let late = late.compute_bounds(&flow).expect("late bounds");
        assert!(
            (early.y() - late.y()).abs() <= 1.0,
            "early {early:?}, late {late:?}"
        );
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn non_expanding_early_child_keeps_its_natural_width_with_spare_room() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let child = gtk4::Label::new(Some("a child with natural width"));
        child.set_wrap(true);
        child.set_size_request(20, -1);
        mark_give_way(child.upcast_ref(), GiveWay::Early);
        let natural = child.measure(gtk4::Orientation::Horizontal, -1).1;
        flow.append(&child);
        let height = flow.measure(gtk4::Orientation::Vertical, 300).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, 300, height), -1);
        let bounds = child.compute_bounds(&flow).expect("child bounds");
        assert!(
            (bounds.width() - natural as f32).abs() <= 1.0,
            "early child width {} differs from natural width {natural}",
            bounds.width()
        );
    });
}

/// The frames of a wrapping sentence and the short phrase after it in a wrapping group as
/// wide as the first line of the sentence, with the phrase declared an inline run or not and
/// at least `tall` high.
fn frames(inline: bool, tall: i32) -> (gtk4::graphene::Rect, gtk4::graphene::Rect) {
    gtk4::init().expect("GTK display required");
    let width = gtk4::Label::new(Some(FIRST_LINE))
        .measure(gtk4::Orientation::Horizontal, -1)
        .1
        + 4;
    let flow = gtk4::FlowBox::new();
    InlineFlow::apply(&flow);
    let sentence = gtk4::Label::new(Some(&format!("{FIRST_LINE} the keys")));
    sentence.set_wrap(true);
    let phrase = gtk4::Label::new(Some("Alt"));
    phrase.set_size_request(-1, tall);
    if inline {
        phrase.add_css_class(INLINE_RUN);
    }
    flow.append(&sentence);
    flow.append(&phrase);
    let height = flow.measure(gtk4::Orientation::Vertical, width).1;
    flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
    let bounds = |widget: &gtk4::Label| widget.compute_bounds(&flow).expect("allocated");
    (bounds(&sentence), bounds(&phrase))
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn early_give_way_keeps_width_for_a_late_expanding_peer() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let early = gtk4::Label::new(Some("early child has several words"));
        early.set_wrap(true);
        early.set_size_request(20, -1);
        early.set_hexpand(true);
        mark_give_way(early.upcast_ref(), GiveWay::Early);
        flow.append(&early);
        let late = gtk4::Label::new(Some("late child has several words"));
        late.set_wrap(true);
        late.set_size_request(20, -1);
        late.set_hexpand(true);
        flow.append(&late);
        let height = flow.measure(gtk4::Orientation::Vertical, 120).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, 120, height), -1);
        let early = early.compute_bounds(&flow).expect("early child bounds");
        let late = late.compute_bounds(&flow).expect("late child bounds");
        assert!(
            late.width() > early.width(),
            "early {early:?}, late {late:?}"
        );
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn early_give_way_keeps_natural_width_before_the_copy_button() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let command = gtk4::Label::new(Some(
            "tessera layout reorder --target custom-layout --window 1 --monitor 2 --workspace 3",
        ));
        command.set_size_request(160, -1);
        command.set_wrap(true);
        command.set_hexpand(true);
        mark_give_way(command.upcast_ref(), GiveWay::Early);
        flow.append(&command);
        let button = gtk4::Button::with_label("Copy command");
        flow.append(&button);
        let height = flow.measure(gtk4::Orientation::Vertical, 398).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, 398, height), -1);
        let command = command.compute_bounds(&flow).expect("command bounds");
        let button = button.compute_bounds(&flow).expect("copy bounds");
        assert!(
            (button.y() - command.y()).abs() <= 1.0 && button.x() > command.x(),
            "command and copy must share a line: command {command:?}, copy {button:?}"
        );
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn a_non_wrapping_row_keeps_the_label_before_its_expanding_peer() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        InlineFlow::apply_row(&row);
        let label = gtk4::Label::new(Some("first label with several words"));
        label.set_wrap(true);
        label.set_size_request(20, -1);
        let expanding = gtk4::Label::new(Some("second label with several words"));
        expanding.set_wrap(true);
        expanding.set_size_request(20, -1);
        expanding.set_hexpand(true);
        let width = label.measure(gtk4::Orientation::Horizontal, -1).1
            + expanding.measure(gtk4::Orientation::Horizontal, -1).0;
        row.append(&label);
        row.append(&expanding);
        let height = row.measure(gtk4::Orientation::Vertical, width).1;
        row.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let label = label.compute_bounds(&row).expect("label bounds");
        let expanding = expanding.compute_bounds(&row).expect("peer bounds");
        assert!(
            label.width() > expanding.width(),
            "label {label:?}, peer {expanding:?}"
        );
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn never_yielding_child_expands_in_a_non_wrapping_row() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        InlineFlow::apply_row(&row);
        let child = gtk4::Label::new(Some("expanding"));
        child.set_hexpand(true);
        mark_give_way(child.upcast_ref(), GiveWay::Never);
        row.append(&child);
        let height = row.measure(gtk4::Orientation::Vertical, 300).1;
        row.size_allocate(&gtk4::Allocation::new(0, 0, 300, height), -1);
        let bounds = child.compute_bounds(&row).expect("child bounds");
        assert_eq!(bounds.width(), 300.0);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_declared_inline_run_stands_in_the_last_line_of_the_sentence() {
    if !display_available("a_declared_inline_run_stands_in_the_last_line_of_the_sentence") {
        return;
    }
    let (sentence, phrase) = gtk4::test_synced(|| frames(true, -1));
    assert_eq!(
        (
            phrase.y() < sentence.y() + sentence.height(),
            phrase.y() + phrase.height() <= sentence.y() + sentence.height(),
        ),
        (true, true),
        "the phrase {phrase:?} is not in the last line of {sentence:?}"
    );
}

/// GTK centres the text of a label in its box: a box as tall as the key cap would move the
/// words away from the cap that stands in them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_tall_inline_run_leaves_the_sentence_its_own_height() {
    if !display_available("a_tall_inline_run_leaves_the_sentence_its_own_height") {
        return;
    }
    let (plain, tall) = gtk4::test_synced(|| (frames(true, -1).0, frames(true, 40).0));
    assert_eq!(tall.height(), plain.height());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_lines_of_a_wrapped_row_stand_the_declared_gap_apart() {
    if !display_available("the_lines_of_a_wrapped_row_stand_the_declared_gap_apart") {
        return;
    }
    let (one, two) = gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        InlineFlow::ensure_row(&row, 10);
        row.add_css_class(FLOWING);
        for _ in 0..2 {
            let part = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            part.set_size_request(40, 20);
            row.append(&part);
        }
        let height = |width| row.measure(gtk4::Orientation::Vertical, width).1;
        (height(80), height(60))
    });
    assert_eq!((one, two), (20, 50));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_undeclared_phrase_takes_a_line_below_the_sentence() {
    if !display_available("an_undeclared_phrase_takes_a_line_below_the_sentence") {
        return;
    }
    let (sentence, phrase) = gtk4::test_synced(|| frames(false, -1));
    assert!(
        phrase.y() >= sentence.y() + sentence.height(),
        "the phrase {phrase:?} overlaps {sentence:?}"
    );
}

mod compact_keys {
    use super::*;

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn compact_chord_moves_as_one_after_wrapped_text() {
        gtk4::test_synced(|| {
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let text =
                gtk4::Label::new(Some("A long instruction about moving a row with the keys"));
            text.set_wrap(true);
            flow.append(&text);
            let keys = ["Alt", " + ", "↑"].map(|s| gtk4::Label::new(Some(s)));
            keys[0].add_css_class(INLINE_RUN);
            keys[0].add_css_class("keycap");
            keys[2].add_css_class("keycap");
            for key in &keys {
                key.set_size_request(-1, 40);
                flow.append(key);
            }
            for width in [150, 180, 210, 240, 270] {
                let height = flow.measure(gtk4::Orientation::Vertical, width).1;
                flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
                // The layout places the slot around a label; the theme may give the label itself
                // a margin inside its slot.
                let slot = |label: &gtk4::Label| {
                    let slot = label.parent().expect("a slot");
                    slot.compute_bounds(&flow).expect("allocated")
                };
                let first = slot(&keys[0]);
                assert!(first.y() >= slot(&text).y() + slot(&text).height());
                assert!(keys.iter().all(|key| slot(key).y() == first.y()));
            }
        });
    }
}
#[test]
#[ignore = "live session: requires a GTK display"]
fn a_chord_that_fits_alone_moves_when_it_does_not_fit_after_a_prefix() {
    gtk4::test_synced(|| {
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let prefix = gtk4::Label::new(Some("prefix"));
        prefix.set_size_request(25, 20);
        flow.append(&prefix);
        let parts = ["Alt", "+", "Shift"].map(|text| gtk4::Label::new(Some(text)));
        for (index, part) in parts.iter().enumerate() {
            part.set_size_request(30, 20);
            if index > 0 {
                part.add_css_class(KEEP_WITH_PREVIOUS);
            }
            if index == 2 {
                part.add_css_class(CAN_BREAK_BEFORE);
            }
            flow.append(part);
        }

        let width = parts
            .iter()
            .map(|part| {
                part.parent()
                    .expect("slot")
                    .measure(gtk4::Orientation::Horizontal, -1)
                    .1
            })
            .sum::<i32>()
            + i32::try_from(flow.column_spacing()).unwrap() * 2;
        let height = flow.measure(gtk4::Orientation::Vertical, width).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let y = |part: &gtk4::Label| {
            part.parent()
                .expect("slot")
                .compute_bounds(&flow)
                .expect("allocated")
                .y()
        };
        assert!(
            y(&parts[0]) > y(&prefix),
            "the chord did not move as a whole"
        );
        assert!(parts.iter().all(|part| y(part) == y(&parts[0])));
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn an_oversized_chord_breaks_only_before_a_key() {
    gtk4::test_synced(|| {
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let prefix = gtk4::Label::new(Some("prefix"));
        prefix.set_size_request(20, 20);
        flow.append(&prefix);
        let parts = ["Ctrl", "+", "Alt", "+", "Shift"].map(|text| gtk4::Label::new(Some(text)));
        for (index, part) in parts.iter().enumerate() {
            part.set_size_request(32, 20);
            if index > 0 {
                part.add_css_class(KEEP_WITH_PREVIOUS);
            }
            if index > 1 && index % 2 == 0 {
                part.add_css_class(CAN_BREAK_BEFORE);
            }
            flow.append(part);
        }

        let width = 55;
        let height = flow.measure(gtk4::Orientation::Vertical, width).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let y = |part: &gtk4::Label| {
            part.parent()
                .expect("slot")
                .compute_bounds(&flow)
                .expect("allocated")
                .y()
        };
        assert!(
            y(&parts[0]) > y(&prefix),
            "the oversized chord did not start on its own line"
        );
        for key in [0, 2, 4] {
            if key > 0 {
                assert!(
                    y(&parts[key]) > y(&parts[key - 1]),
                    "key {key} did not start a line"
                );
            }
            if key < 4 {
                assert_eq!(
                    y(&parts[key]),
                    y(&parts[key + 1]),
                    "join after key {key} wrapped alone"
                );
            }
        }
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn a_four_key_chord_wraps_at_key_boundaries() {
    gtk4::test_synced(|| {
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let parts = ["Ctrl", "+", "Alt", "+", "Shift", "+", "Super"]
            .map(|text| gtk4::Label::new(Some(text)));
        for (index, part) in parts.iter().enumerate() {
            part.set_size_request(30, 20);
            if index > 0 {
                part.add_css_class(KEEP_WITH_PREVIOUS);
            }
            if index > 1 && index % 2 == 0 {
                part.add_css_class(CAN_BREAK_BEFORE);
            }
            flow.append(part);
        }

        let width = 65;
        let height = flow.measure(gtk4::Orientation::Vertical, width).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let y = |part: &gtk4::Label| {
            part.parent()
                .expect("slot")
                .compute_bounds(&flow)
                .expect("allocated")
                .y()
        };
        for key in [0, 2, 4, 6] {
            if key > 0 {
                assert!(
                    y(&parts[key]) > y(&parts[key - 1]),
                    "key {key} did not wrap"
                );
            }
            if key < 6 {
                assert_eq!(
                    y(&parts[key]),
                    y(&parts[key + 1]),
                    "join after key {key} wrapped alone"
                );
            }
        }
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn equal_segments_share_the_whole_line_and_go_back_to_their_own_widths() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let slots = [43, 60, 72].map(|width| {
            let part = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            part.set_size_request(width, 20);
            flow.append(&part);
            part.parent().expect("slot")
        });
        let widths = |equal: bool| {
            InlineFlow::set_equal(&flow, equal);
            let height = flow.measure(gtk4::Orientation::Vertical, 390).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, 390, height), -1);
            slots.each_ref().map(|slot| slot.width())
        };
        let own = slots
            .each_ref()
            .map(|slot| slot.measure(gtk4::Orientation::Horizontal, -1).1);
        assert_eq!(widths(true), [130, 130, 130]);
        assert_eq!(widths(false), own);
    });
}
