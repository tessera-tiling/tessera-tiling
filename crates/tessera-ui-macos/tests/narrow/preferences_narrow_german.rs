// SPDX-License-Identifier: GPL-3.0-or-later
//! The long German texts in the narrow window.
//!
//! The preferences window on a work area 430 wide, measured on the live AppKit views (see
//! `preferences_narrow_wide.rs` for how the window opens).
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2_app_kit::{NSAttributedStringNSStringDrawing, NSTextField, NSView};
    use objc2_foundation::NSRect;

    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    use crate::narrow_form::*;

    const WIDTH: u32 = 430;

    fn german() -> PreferencesModel {
        let mut model = PreferencesModel {
            locale: "de",
            features: [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                .into_iter()
                .collect(),
            ..model()
        };
        model.general.terms.modifier_names = tessera_ui::preferences::ModifierNames::Glyphs;
        model
    }

    fn open_in_german(
        adapter: &AppKitRuntimeAdapter,
        section: SectionId,
    ) -> Retained<objc2_app_kit::NSWindow> {
        adapter.configure_preferences(
            german(),
            Rc::new(german),
            Rc::new(|| {
                let mut row = long_titled("Firefox", 1, 0);
                row.title = Some("Documentação do projeto".to_owned());
                if let Some(placement) = &mut row.placement {
                    placement.main_pane = true;
                }
                OpenWindows::Listed(vec![row])
            }),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        open(adapter, WIDTH, section)
    }

    /// The shown labels with the text `text`.
    fn labels(window: &objc2_app_kit::NSWindow, text: &str) -> Vec<Retained<NSTextField>> {
        found(window, "NSTextField")
            .into_iter()
            .filter(|view: &Retained<NSView>| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.downcast::<NSTextField>().ok())
            .filter(|label| label.stringValue().to_string().trim() == text.trim())
            .collect()
    }

    fn text(id: &str) -> String {
        Localizer::with_locale("de").text(id)
    }

    /// Whether `label` draws the whole of its text at the size it has.
    fn whole(label: &NSTextField) -> bool {
        let size = label.bounds().size;
        let cell = label.cell().expect("a label has a cell");
        if !cell.wraps() {
            return label.attributedStringValue().size().width <= size.width + 0.5;
        }
        let needs = cell.cellSizeForBounds(NSRect::new(
            objc2_foundation::NSPoint::ZERO,
            objc2_foundation::NSSize::new(size.width, f64::from(u16::MAX)),
        ));
        needs.width <= size.width + 0.5 && needs.height <= size.height + 0.5
    }

    fn no_text_is_cut(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        for (section, text) in [
            (SectionId::Session, text("ui-areas-main-pane")),
            (
                SectionId::Layouts,
                "tessera layout new my-layout".to_owned(),
            ),
        ] {
            let window = open_in_german(adapter, section);
            let shown = labels(&window, &text);
            if shown.is_empty() {
                broken.push(format!("no \"{text}\""));
            }
            for label in shown.iter().filter(|label| !whole(label)) {
                broken.push(format!("\"{text}\" is cut at {:?}", label.bounds().size));
            }
            close(&window);
        }
        broken
    }

    fn the_first_key_follows_its_words(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let window = open_in_german(adapter, SectionId::Layouts);
        let words = labels(&window, &text("ui-layouts-reorder-hint-before-alt"));
        let keys = labels(&window, "⌥");
        let mut broken = Vec::new();
        let (Some(words), Some(key)) = (words.first(), keys.first()) else {
            return vec!["no hint for the order".to_owned()];
        };
        let (words, key) = (rect(words), rect(key));
        // The origin of a window is at its foot: the last line is the lowest third of the text.
        let middle = key.origin.y + key.size.height / 2.0;
        if words.size.height < 20.0 {
            broken.push(format!("the words keep one line: {words:?}"));
        }
        if middle > words.origin.y + words.size.height / 2.0 {
            broken.push(format!(
                "the key {key:?} is not in the last line of {words:?}"
            ));
        }
        if key.origin.x > words.origin.x + words.size.width / 2.0 {
            broken.push(format!("the key {key:?} is far from its words {words:?}"));
        }
        close(&window);
        broken
    }

    fn the_hint_of_a_switch_starts_under_its_title(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let window = open_in_german(adapter, SectionId::Layouts);
        let id = tessera_ui::preferences::edit::ControlId::Arrangement.label_id();
        let titles = labels(&window, &text(id.as_str()));
        // The model gives each monitor its own layout: the switch is on.
        let hints = labels(&window, &text("ui-tooltip-independent-per-output-on"));
        let (Some(title), Some(hint)) = (titles.first(), hints.first()) else {
            return vec!["no switch for one layout per monitor".to_owned()];
        };
        let (title, hint) = (rect(title).origin.x, rect(hint).origin.x);
        close(&window);
        if (title - hint).abs() > 1.0 {
            return vec![format!("the title starts at {title}, its hint at {hint}")];
        }
        Vec::new()
    }

    pub fn main() {
        let cases: [Case; 3] = [
            ("no_text_is_cut", no_text_is_cut),
            (
                "the_first_key_follows_its_words",
                the_first_key_follows_its_words,
            ),
            (
                "the_hint_of_a_switch_starts_under_its_title",
                the_hint_of_a_switch_starts_under_its_title,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
