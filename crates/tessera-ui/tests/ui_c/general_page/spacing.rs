// SPDX-License-Identifier: GPL-3.0-or-later
//! The Spacing page: the screen edges, the title bars and the margins, each control
//! enabled only where the session can act on it.

use tessera_i18n::shipped_locales;
use tessera_ui::view_model::{ControlKind, SectionControlDescriptor};

use super::{find, general_after};

/// The notes of `controls`, which depend on the model.
fn notes(controls: &[SectionControlDescriptor]) -> Vec<(&str, &str)> {
    controls
        .iter()
        .filter(|control| control.kind == ControlKind::Note)
        .map(|control| (control.id.as_str(), control.label.as_str()))
        .collect()
}

/// With sides that differ there is no note: the single field is disabled and each
/// side has its own slider, enabled, holding its value; an even padding keeps the
/// field enabled.
#[test]
fn an_uneven_screen_padding_shows_the_banner_and_locks_the_sides() {
    for locale in shipped_locales() {
        let even = general_after(locale, |_| {});
        assert!(find(&even, "spacing.padding-uneven").is_none(), "{locale}");
        assert!(find(&even, "tiling.padding").unwrap().enabled);

        let uneven = general_after(locale, |general| {
            general.screen_padding = tessera_ui::preferences::Margins {
                top: 7,
                right: 8,
                bottom: 9,
                left: 10,
            }
        });
        assert!(
            find(&uneven, "spacing.padding-uneven").is_none(),
            "{locale}: no note"
        );
        assert!(!find(&uneven, "tiling.padding").unwrap().enabled);
        for (id, value) in [
            ("spacing.padding-top", "7"),
            ("spacing.padding-right", "8"),
            ("spacing.padding-bottom", "9"),
            ("spacing.padding-left", "10"),
        ] {
            let side = find(&uneven, id).unwrap_or_else(|| panic!("{locale}: {id}"));
            assert_eq!(side.kind, ControlKind::Slider);
            assert!(side.enabled, "{locale}: {id}");
            assert_eq!(side.value, value, "{locale}: {id}");
            assert_eq!(
                side.group.as_ref().unwrap().id,
                tessera_i18n::ids::UI_SECTION_SPACING_SCREEN_EDGES
            );
        }
    }
}

/// An adapter that cannot hide title bars leaves the section out (no note, no choice);
/// under the choice a note per reason lists why a tiled window keeps its decorations.
#[test]
fn the_decorations_group_carries_the_notes_the_gtk_tab_shows() {
    use tessera_ui::preferences::DecorationsSupport;

    for locale in shipped_locales() {
        let unsupported = general_after(locale, |general| {
            general.decorations_support = DecorationsSupport::Unsupported;
        });
        assert!(notes(&unsupported).is_empty(), "{locale}");
        assert!(
            find(&unsupported, "spacing.look").is_none(),
            "{locale}: a choice that is not offered is not shown"
        );
        assert!(
            !unsupported
                .iter()
                .any(|control| control.group.as_ref().is_some_and(
                    |group| group.id == tessera_i18n::ids::UI_SECTION_SPACING_TITLE_BARS
                )),
            "{locale}: no heading either"
        );
        assert!(
            !unsupported
                .iter()
                .any(|control| control.id.starts_with("spacing.window-decorations-refused")),
            "{locale}"
        );

        let supported = general_after(locale, |general| {
            general.decorations_support = DecorationsSupport::Supported {
                refusals: vec!["first reason".to_owned(), "second reason".to_owned()],
            };
        });
        assert_eq!(
            notes(&supported),
            [
                ("spacing.window-decorations-refused.0", "first reason"),
                ("spacing.window-decorations-refused.1", "second reason"),
            ],
            "{locale}"
        );
        let ids: Vec<&str> = supported.iter().map(|c| c.id.as_str()).collect();
        let at = |id| ids.iter().position(|known| *known == id).unwrap();
        assert_eq!(
            at("spacing.window-decorations-refused.0"),
            at("spacing.look") + 1
        );
        for control in &supported {
            if control.id.starts_with("spacing.look") {
                assert_eq!(
                    control.group.as_ref().unwrap().id,
                    tessera_i18n::ids::UI_SECTION_SPACING_TITLE_BARS
                );
            }
        }

        let none = general_after(locale, |general| {
            general.decorations_support = DecorationsSupport::Supported { refusals: vec![] };
        });
        assert!(notes(&none).is_empty(), "{locale}");
        assert!(find(&none, "spacing.look").unwrap().enabled, "{locale}");
    }
}

/// GTK keeps the size entry read-only while the window margins are off.
#[test]
fn the_margin_size_is_enabled_only_while_the_window_margins_are_on() {
    for on in [false, true] {
        let controls = general_after("en", |general| general.window_margins = on);
        assert_eq!(find(&controls, "tiling.gap").unwrap().enabled, on);
        assert!(find(&controls, "tiling.outer-margins").unwrap().enabled);
    }
}
