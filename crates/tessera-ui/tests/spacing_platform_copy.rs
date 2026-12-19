// SPDX-License-Identifier: GPL-3.0-or-later
//! The Appearance texts that name what the platform has: macOS has a menu bar and a Dock
//! (no desktop panels). A section the session cannot back at all (the usable area on macOS,
//! the title bars with no window-manager adapter) is not shown: no heading, no control, no note.

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::DecorationsSupport;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::view_model::{
    PreferencesDraft, SectionControlDescriptor, UiModel, usable_area_tooltip_id_on,
};
use tessera_ui::{Platform, SectionId};

const EVERY: [Option<Platform>; 4] = [
    None,
    Some(Platform::Linux),
    Some(Platform::MacOs),
    Some(Platform::Windows),
];

fn controls_after(
    locale: &str,
    change: impl FnOnce(&mut tessera_ui::preferences::GeneralPaneModel),
) -> Vec<SectionControlDescriptor> {
    let mut model = UiModel::for_locale(locale);
    change(&mut model.preferences.general);
    PreferencesDraft::from_model(model).section_controls(SectionId::Spacing)
}

fn has_group(controls: &[SectionControlDescriptor], id: &str) -> bool {
    controls.iter().any(|control| {
        control
            .group
            .as_ref()
            .is_some_and(|group| group.id.as_str() == id)
    })
}

#[test]
fn the_usable_area_description_names_the_bars_of_the_platform() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for platform in EVERY {
            let id = match platform {
                Some(Platform::MacOs) => tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR_MACOS,
                Some(Platform::Windows) => tessera_i18n::ids::UI_TOOLTIP_IGNORE_TASKBAR,
                _ => tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR,
            };
            assert_eq!(
                usable_area_tooltip_id_on(terms(platform)),
                id,
                "{platform:?}"
            );
            let row = controls_after(locale, |general| general.terms = terms(platform))
                .into_iter()
                .find(|control| control.id == "spacing.ignore-menu-bar")
                .expect("the usable-area switch");
            assert_eq!(
                row.description,
                id.text(&localizer),
                "{locale} {platform:?}"
            );
            assert_eq!(row.description_id, Some(id), "{locale} {platform:?}");
        }
    }
}

#[test]
fn a_usable_area_the_session_cannot_back_is_not_shown_at_all() {
    for locale in shipped_locales() {
        let controls = controls_after(locale, |general| {
            general
                .unavailable
                .insert(ControlId::IgnoreMenuBar.id().to_owned(), String::new());
        });
        assert!(
            !has_group(&controls, "ui-section-spacing-usable-area"),
            "{locale}"
        );
        assert!(
            !controls
                .iter()
                .any(|control| control.id.starts_with("spacing.ignore-menu-bar")),
            "{locale}: neither the switch nor its reason"
        );
        // The other groups stay.
        assert!(
            has_group(&controls, "ui-section-spacing-screen-edges"),
            "{locale}"
        );
    }
}

#[test]
fn title_bars_the_adapter_cannot_hide_are_not_shown_at_all() {
    for locale in shipped_locales() {
        let controls = controls_after(locale, |general| {
            general.decorations_support = DecorationsSupport::Unsupported;
        });
        assert!(
            !has_group(&controls, "ui-section-spacing-title-bars"),
            "{locale}"
        );
        assert!(
            !controls
                .iter()
                .any(|control| control.id.starts_with("spacing.look")
                    || control.id == "spacing.look"),
            "{locale}: no control and no note"
        );

        let supported = controls_after(locale, |general| {
            general.decorations_support = DecorationsSupport::Supported { refusals: vec![] };
        });
        assert!(
            has_group(&supported, "ui-section-spacing-title-bars"),
            "{locale}"
        );
    }
}

#[test]
fn the_macos_tooltip_exists_in_every_locale_and_differs_from_the_neutral_one() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let (neutral, macos) = (
            "ui-tooltip-ignore-menu-bar",
            "ui-tooltip-ignore-menu-bar-macos",
        );
        let text = localizer.text(macos);
        assert_ne!(text, macos, "{locale}: missing {macos}");
        assert_ne!(text, localizer.text(neutral), "{locale}: {macos}");
    }
}

/// The page description promises title bars only while the session offers them.
#[test]
fn the_appearance_description_promises_only_the_title_bars_it_offers() {
    let page_description = |locale: &str, supported: bool| {
        let mut model = UiModel::for_locale(locale);
        if supported {
            model.preferences.general.decorations_support =
                DecorationsSupport::Supported { refusals: vec![] };
        }
        let localizer = Localizer::with_locale(locale);
        let pages = PreferencesDraft::from_model(model).pages(&localizer);
        pages
            .into_iter()
            .find(|page| page.section == SectionId::Spacing)
            .expect("the Spacing page")
            .description
    };
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        assert_eq!(
            page_description(locale, true),
            localizer.text("ui-header-desc-spacing"),
            "{locale}"
        );
        let without = localizer.text("ui-header-desc-spacing-no-title-bars");
        assert_ne!(without, "ui-header-desc-spacing-no-title-bars", "{locale}");
        assert_eq!(page_description(locale, false), without, "{locale}");
    }
}

/// One distance for the four sides is a slider with its own explanation; while the sides
/// differ the line is a disabled entry.
#[test]
fn padding_is_a_slider_while_the_sides_are_equal() {
    use tessera_ui::view_model::ControlKind;
    for locale in shipped_locales() {
        let line = |sides: (u32, u32)| {
            controls_after(locale, |general| {
                general.screen_padding.top = sides.0;
                general.screen_padding.bottom = sides.1;
                general.screen_padding.left = sides.0;
                general.screen_padding.right = sides.0;
            })
            .into_iter()
            .find(|control| control.id == ControlId::TilingPadding.id())
            .expect("the distance line")
        };
        let even = line((4, 4));
        assert_eq!(even.kind, ControlKind::Slider, "{locale}");
        assert!(even.enabled, "{locale}");
        assert_eq!(
            even.description_id,
            Some(tessera_i18n::ids::UI_TOOLTIP_PADDING),
            "{locale}"
        );
        assert_ne!(
            even.description, "ui-tooltip-padding",
            "{locale}: missing text"
        );
        let uneven = line((4, 8));
        assert_eq!(uneven.kind, ControlKind::TextEntry, "{locale}");
        assert!(!uneven.enabled, "{locale}");
    }
}

use tessera_ui::session_terms as terms;
