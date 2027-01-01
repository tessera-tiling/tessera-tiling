// SPDX-License-Identifier: GPL-3.0-or-later
//! Each page, with its folds open, shows its texts whole in every shipped language in the narrow
//! and in the wide window. The pages of the official program are in `tessera-pro-preview`.
//!
//! Red when a label, a button or a pop-up is cut or shortened, when a page name is missing in the
//! title or in the list of pages, when a page makes the window wider, when the hint for the order
//! breaks between its words and its first key, when the places of a layout stay on one line, or when
//! the link beside the drag modifier stands over its keys.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSButton, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui_test_support::conformance::{drag_row_faults, fill_wrapped_parts, places_line};

use crate::common::cut_text::sweep;
use crate::common::{Language, find_text};
use crate::new_pages::{State, long_app, model};

fn busy(locale: &'static str, page: SectionId) -> PreferencesModel {
    let mut state = State::new();
    state.language = Language::new(locale);
    let mut model = model(&state);
    // An id with no place to break is shortened on purpose, with its whole text in the tip.
    model
        .floating
        .applications
        .retain(|app| app.bundle_id != long_app());
    if matches!(page, SectionId::Layouts | SectionId::Mouse) {
        fill_wrapped_parts(&mut model);
    }
    model
}

/// The first key of the hint stands in the last line of the words before it.
fn first_key_follows_its_words(words: &Localizer, content: &NSView) -> Vec<String> {
    let before = words.text("ui-layouts-reorder-hint-before-alt");
    if before.trim().is_empty() {
        return Vec::new();
    }
    let place = |text: &str| {
        let label = crate::common::find(content, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string().trim() == text.trim())
        })?;
        let cell = label.downcast_ref::<NSTextField>()?.cell()?;
        let line = cell
            .cellSizeForBounds(NSRect::new(
                NSPoint::ZERO,
                NSSize::new(100_000.0, 100_000.0),
            ))
            .height;
        Some((label.convertRect_toView(label.bounds(), None), line))
    };
    let (Some((text, line)), Some((key, _))) = (place(&before), place("⌥")) else {
        return vec!["the hint for the order is missing".to_owned()];
    };
    // Window coordinates start at the foot of the window.
    let middle = key.origin.y + key.size.height / 2.0;
    if middle < text.origin.y || middle > text.origin.y + line {
        return vec![format!(
            "the first key {key:?} is not in the last line of its words {text:?}"
        )];
    }
    Vec::new()
}

/// The line with the places of the layout in use is longer than its room, so it has more lines than
/// one. That it is whole is a check of every text.
fn places_wrap(words: &Localizer, content: &NSView) -> Option<String> {
    let line = places_line(words);
    let Some(label) = find_text(content, &line) else {
        return Some(format!("{line:?} is not shown"));
    };
    let one = label
        .cell()
        .expect("a label has a cell")
        .cellSizeForBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(100_000.0, 100_000.0),
        ))
        .height;
    (label.frame().size.height < one * 1.5).then(|| format!("{line:?} stays on one line"))
}

/// The title, the keys and the link of the drag modifier, where the window draws them.
fn drag_row(words: &Localizer, content: &NSView) -> Vec<String> {
    let link_text = words.text("ui-mouse-shortcuts-link");
    let title = find_text(content, &words.text("ui-mouse-drag-modifier"));
    let link = crate::common::find(content, &|view| {
        view.downcast_ref::<NSButton>()
            .is_some_and(|button| button.title().to_string() == link_text)
    });
    let (Some(title), Some(link)) = (title, link) else {
        return vec!["the drag modifier has no title or no link".to_owned()];
    };
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let parent = |view: &NSView| unsafe { view.superview() };
    let mut board = parent(&title);
    while board
        .as_ref()
        .is_some_and(|up| up.class().name().to_bytes() != b"TesseraWrapBoard")
    {
        board = board.and_then(|up| parent(&up));
    }
    let Some(board) = board else {
        return vec!["the title of the drag modifier stands in no line of keys".to_owned()];
    };
    // Window coordinates start at the foot of the window; the rule counts from its top.
    let top = content.bounds().size.height;
    let place = |view: &NSView| {
        let at = view.convertRect_toView(view.bounds(), None);
        Rect::new(
            at.origin.x.round() as i32,
            (top - at.origin.y - at.size.height).round() as i32,
            at.size.width.round() as u32,
            at.size.height.round() as u32,
        )
        .expect("a part with a size")
    };
    let keys: Vec<_> = board
        .subviews()
        .iter()
        .filter(|part| !part.isHidden() && !title.isDescendantOf(part))
        .map(|part| place(&part))
        .collect();
    drag_row_faults(place(&title), &keys, place(&link))
}

/// The checks that belong to one page.
fn look(page: SectionId, words: &Localizer, content: &NSView) -> Vec<String> {
    match page {
        SectionId::Layouts => {
            let mut wrong = first_key_follows_its_words(words, content);
            wrong.extend(places_wrap(words, content));
            wrong
        }
        SectionId::Mouse => drag_row(words, content),
        _ => Vec::new(),
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let pages: Vec<_> = SECTIONS.iter().map(|section| section.id).collect();
    let wrong = sweep(&[], &pages, busy, look);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
