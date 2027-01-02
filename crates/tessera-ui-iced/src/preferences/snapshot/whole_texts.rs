// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of every page in the ten languages, as the window paints them.

use super::*;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

/// Red when a text ends in an ellipsis the language did not write, when it is larger than its
/// frame, when a page name does not fit its row, and when a chord breaks between its keys.
fn check(width: u32) {
    let license = content_id()
        .keyed("page", SectionId::About.id())
        .child("help")
        .child("card")
        .child("license");
    let mut faults = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        let model = tessera_ui::view_model::UiModel::for_locale(locale).preferences;
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut host = super::super::tests::host_of(model.clone(), Rc::clone(&sink));
        let words = Rc::new(tessera_i18n::Localizer::with_locale(locale));
        host.session.set_localizer(Rc::clone(&words));
        let offered = SECTIONS.iter().map(|section| section.id);
        for section in offered.filter(|section| section.offered(&model)) {
            host.open(section);
            host.resized(width, 900);
            if section == SectionId::About {
                let closed = sink.borrow().len();
                host.event(UiEvent::Control {
                    node: license.clone(),
                    input: Edit::Press,
                });
                assert!(sink.borrow().len() > closed, "the licence fold opens");
            }
            let items = sink.borrow();
            let name = section.title(&words);
            assert!(
                width == SWEPT_WIDTHS[0] || items.iter().any(|item| item.semantics.name == name),
                "{locale}: the sidebar has a row '{name}'"
            );
            let found = items.iter().filter_map(cut).chain(split_chords(&items));
            let page = section.id();
            faults.extend(found.map(|fault| format!("{locale}, {page}, {width}: {fault}")));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_text_is_whole_in_a_wide_window_in_every_language() {
    check(SWEPT_WIDTHS[1]);
}

#[test]
fn every_text_is_whole_in_a_narrow_window_in_every_language() {
    check(SWEPT_WIDTHS[0]);
}

/// How `item` cuts its text, if it does.
fn cut(item: &Item) -> Option<String> {
    let (left, top, width, height) = item.frame;
    if width == 0 || height == 0 {
        return None;
    }
    let size = item.style.size.unwrap_or(crate::surface_draw::BODY);
    let drawn = |text: &str, room: f32| shaped(text, room, size, item.style.bold);
    let (text, needs, room) = match &item.widget {
        Widget::Label(text) => {
            let needs = drawn(text, width as f32);
            (text, (needs.width, needs.height), (width, height))
        }
        Widget::Group { title, at } => {
            let room = at.map_or(width, |(_, _, room)| room);
            (
                title,
                (drawn(title, room as f32).width, 0.0),
                (room, height),
            )
        }
        Widget::Button(text) => {
            let needs = drawn(text, f32::INFINITY);
            (text, (needs.width, needs.height), (width, height))
        }
        Widget::Tab { label, row, .. } => {
            let around = 2 * row.padding.inline + IcedTable.metric(Measure::NavIconSize) + row.gap;
            let needs = drawn(label, f32::INFINITY);
            let across = needs.width + around as f32;
            (label, (across, needs.height), (width, height))
        }
        _ => return None,
    };
    // A label or a title the core keeps on one line arrives here with its tail already cut.
    let one_line = matches!(item.widget, Widget::Label(_) | Widget::Group { .. });
    let shortened = one_line && text.ends_with('…') && !item.semantics.name.contains(text.as_str());
    let outside = needs.0 > room.0 as f32 + 1.0 || needs.1 > room.1 as f32 + 1.0;
    (shortened || outside)
        .then(|| format!("'{text}' needs {needs:?} and has {room:?} at {left}, {top}"))
}

/// The chords whose second key stands on another line than the first one.
fn split_chords(items: &[Item]) -> Vec<String> {
    let key = |id: &str| items.iter().find(|item| item.id.to_string() == id);
    items
        .iter()
        .filter_map(|first| {
            let id = first.id.to_string();
            let second = key(&format!("{}key:1", id.strip_suffix("key:0")?))?;
            (first.frame.1.abs_diff(second.frame.1) > first.frame.3 / 2)
                .then(|| format!("the keys of {id} are on two lines"))
        })
        .collect()
}
