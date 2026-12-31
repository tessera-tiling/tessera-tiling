// SPDX-License-Identifier: GPL-3.0-or-later
//! Each page, with its folds open, shows its texts whole in every shipped language in the narrow
//! and in the wide window. The pages of the official program are in `tessera-pro-preview`.
//!
//! Red when a label, a button or a pop-up is cut or shortened, when a page name is missing in the
//! title or in the list of pages, when a page makes the window wider, or when the hint for the
//! order breaks between its words and its first key.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};

use crate::common::Language;
use crate::common::cut_text::sweep;
use crate::new_pages::{State, long_app, model};

fn busy(locale: &'static str, _: SectionId) -> PreferencesModel {
    let mut state = State::new();
    state.language = Language::new(locale);
    let mut model = model(&state);
    // An id with no place to break is shortened on purpose, with its whole text in the tip.
    model
        .floating
        .applications
        .retain(|app| app.bundle_id != long_app());
    model
}

/// The first key of the hint stands in the last line of the words before it.
fn first_key_follows_its_words(
    page: SectionId,
    words: &Localizer,
    content: &NSView,
) -> Vec<String> {
    let before = words.text("ui-layouts-reorder-hint-before-alt");
    if page != SectionId::Layouts || before.trim().is_empty() {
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

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let pages: Vec<_> = SECTIONS.iter().map(|section| section.id).collect();
    let wrong = sweep(&[], &pages, busy, first_key_follows_its_words);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
