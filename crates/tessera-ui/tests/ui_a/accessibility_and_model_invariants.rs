// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic accessibility, localization, shortcut conflict, and draft invariant
//! integration tests for `tessera-ui`.
//!
//! Proves:
//! 1. Every `SectionId` and `HudModel` produces non-empty localized titles,
//!    descriptions, and control labels in both `en` and `pt-BR` with zero raw
//!    Fluent key leaks.
//! 2. A broken window rule selector is rejected and leaves the model untouched.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use tessera_core::layout::LayoutId;
use tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT;
use tessera_i18n::FluentArgs;
use tessera_i18n::Localizer;
use tessera_ui::HUD_IDS;
use tessera_ui::preferences::navigation::{NavGroup, SectionId, build_search_index};
use tessera_ui::preferences::sections::{
    AdjustmentDestination, describe_mouse_controls_for, describe_shortcuts,
    section_header_description, section_header_title,
};
use tessera_ui::preferences::{PreferencesChange, RuleFields, ShortcutActionExt};
use tessera_ui::view_model::{HudModel, PreferencesDraft};

fn is_raw_fluent_key_leak(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let prefixes = ["ui-", "error-", "hud-", "log-", "cli-", "tray-"];
    let looks_like_id = prefixes.iter().any(|prefix| trimmed.starts_with(prefix))
        && !trimmed.contains(char::is_whitespace);
    let has_unresolved_placeable = trimmed.contains('{') || trimmed.contains('}');
    looks_like_id || has_unresolved_placeable
}

fn assert_localized_non_empty_and_no_key_leak(context: &str, text: &str, raw_id: Option<&str>) {
    assert!(
        !text.trim().is_empty(),
        "{context}: localized string must not be empty"
    );
    if let Some(id) = raw_id {
        assert_ne!(
            text.trim(),
            id,
            "{context}: localized string leaked raw Fluent key '{}'",
            id
        );
    }
    assert!(
        !is_raw_fluent_key_leak(text),
        "{context}: localized string looks like a raw Fluent key or unresolved placeable: '{text}'"
    );
}

#[test]
fn all_sections_localize_without_key_leaks_in_en_and_pt_br() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        assert_eq!(localizer.locale(), locale);

        let draft = PreferencesDraft::for_locale(locale);
        let mut seen_slugs = BTreeSet::new();

        for section in SectionId::all().iter().copied() {
            assert!(
                seen_slugs.insert(section.id()),
                "duplicate SectionId slug: {}",
                section.id()
            );

            let title = section.title(&localizer);
            let header_title = section_header_title(section, &localizer);
            let description = section_header_description(section, &localizer);

            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} {section:?} title"),
                &title,
                Some(section.message_id().as_str()),
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} {section:?} header_title"),
                &header_title,
                Some(section.descriptor().title_id.as_str()),
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} {section:?} description"),
                &description,
                Some(section.descriptor().header_description_id.as_str()),
            );

            // A section without controls (About) shows only its heading.
            let controls = draft.section_controls(section);
            let mut control_ids = BTreeSet::new();
            for control in &controls {
                assert!(
                    control_ids.insert(control.id.clone()),
                    "{locale} {section:?} duplicate control id '{}'",
                    control.id
                );
                assert_localized_non_empty_and_no_key_leak(
                    &format!("{locale} {section:?} control '{}' label", control.id),
                    &control.label,
                    None,
                );
                // A control without an explanation of its own carries none, never a blank one.
                if control.description_id.is_some() {
                    assert_localized_non_empty_and_no_key_leak(
                        &format!("{locale} {section:?} control '{}' description", control.id),
                        &control.description,
                        None,
                    );
                } else if control.id == tessera_ui::preferences::edit::ControlId::TilingGap.id() {
                    // The margin size words its own help with the size it keeps (no id: the
                    // line has an argument); it is empty while the size applies.
                    assert!(
                        !control.description.contains("{$"),
                        "{}",
                        control.description
                    );
                } else {
                    assert!(
                        control.description.is_empty(),
                        "{locale} {section:?} control '{}' has a description without an id",
                        control.id
                    );
                }
            }
        }

        // Also verify all 6 neutral `SectionId` rows, navigation groups, search index,
        // mouse control descriptions, shortcut row descriptions, and layout session facts.
        // The last group has no title: nothing to localize.
        for group in NavGroup::ALL
            .into_iter()
            .filter(|group| *group != NavGroup::Footer)
        {
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} NavGroup::{group:?}"),
                &group.title(&localizer),
                group.message_id().map(|id| id.as_str()),
            );
        }

        let search_index = build_search_index(&localizer);
        for neutral in SectionId::all().iter().copied() {
            let desc = neutral.descriptor();
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} SectionId::{neutral:?} title"),
                &neutral.title(&localizer),
                Some(desc.title_id.as_str()),
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} SectionId::{neutral:?} header_title"),
                &section_header_title(neutral, &localizer),
                Some(desc.title_id.as_str()),
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} SectionId::{neutral:?} header_description"),
                &section_header_description(neutral, &localizer),
                Some(desc.header_description_id.as_str()),
            );

            let section_entries = search_index.entries_for(neutral);
            assert!(
                !section_entries.is_empty(),
                "{locale} SectionId::{neutral:?} must have search entries"
            );
            for entry in section_entries {
                assert_localized_non_empty_and_no_key_leak(
                    &format!("{locale} search entry '{}'", entry.key),
                    &entry.label,
                    None,
                );
                for keyword in &entry.keywords {
                    assert!(
                        !keyword.trim().is_empty(),
                        "{locale} search entry '{}' has empty keyword",
                        entry.key
                    );
                    assert!(
                        !is_raw_fluent_key_leak(keyword),
                        "{locale} search entry '{}' leaked raw key in keyword: '{keyword}'",
                        entry.key
                    );
                }
            }
        }

        for shortcut_row in describe_shortcuts(&localizer) {
            assert_eq!(
                shortcut_row.destination,
                AdjustmentDestination::SavedInConfiguration
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} shortcut '{}'", shortcut_row.key),
                &shortcut_row.label,
                Some(shortcut_row.action.message_id().as_str()),
            );
        }

        for mouse_group in describe_mouse_controls_for(&localizer, true) {
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} mouse group '{}'", mouse_group.group_id),
                &mouse_group.title,
                None,
            );
            for ctrl in &mouse_group.controls {
                assert_localized_non_empty_and_no_key_leak(
                    &format!("{locale} mouse control '{}' label", ctrl.key.id()),
                    &ctrl.label,
                    None,
                );
                assert_localized_non_empty_and_no_key_leak(
                    &format!("{locale} mouse control '{}' tooltip", ctrl.key.id()),
                    &ctrl.tooltip,
                    None,
                );
            }
        }
    }

    // Verify `en` and `pt-BR` produce distinct localized strings across sections and controls.
    let en = Localizer::with_locale("en");
    let pt = Localizer::with_locale("pt-BR");
    let en_draft = PreferencesDraft::for_locale("en");
    let pt_draft = PreferencesDraft::for_locale("pt-BR");

    for section in SectionId::all().iter().copied() {
        assert_ne!(
            section_header_description(section, &en),
            section_header_description(section, &pt),
            "{section:?} description must be distinct between en and pt-BR"
        );

        let en_controls = en_draft.section_controls(section);
        let pt_controls = pt_draft.section_controls(section);
        assert_eq!(en_controls.len(), pt_controls.len());
        for (en_ctrl, pt_ctrl) in en_controls.iter().zip(pt_controls.iter()) {
            assert_eq!(en_ctrl.id, pt_ctrl.id);
            assert_ne!(
                en_ctrl.label, pt_ctrl.label,
                "control '{}' label in {section:?} must differ between en and pt-BR",
                en_ctrl.id
            );
            if en_ctrl.description_id.is_some() {
                assert_ne!(
                    en_ctrl.description, pt_ctrl.description,
                    "control '{}' description in {section:?} must differ between en and pt-BR",
                    en_ctrl.id
                );
            }
        }
    }
}

#[test]
fn hud_model_and_hud_messages_localize_without_raw_key_leaks_in_en_and_pt_br() {
    let en = Localizer::with_locale("en");
    let pt = Localizer::with_locale("pt-BR");

    for &hud_id in HUD_IDS {
        let mut args = FluentArgs::new();
        args.set("name", "Tall");
        args.set("version", "1.0.0");
        args.set("requested", "1000x800+0+0");
        args.set("effective", "960x780+0+20");
        args.set("layout", "Tall");
        args.set("count", "3");
        args.set("app", "org.mozilla.firefox");
        args.set("title", "Tessera");
        args.set("body", "Tall");
        args.set("policy", "Float");
        args.set("window", "Editor");
        args.set("detail", "Work · 3 windows");
        args.set("place", "Work");
        args.set("windows", "3 windows");
        args.set("path", "System Settings");
        args.set("output", "DP-2");
        args.set("profile", "Evening");
        args.set("reason", "too small");
        args.set("entry", "Arrange windows");

        let en_text = if hud_id == "hud-window-title" {
            en.text(hud_id)
        } else {
            en.text_with(hud_id, &args)
        };
        let pt_text = if hud_id == "hud-window-title" {
            pt.text(hud_id)
        } else {
            pt.text_with(hud_id, &args)
        };

        assert_localized_non_empty_and_no_key_leak(&format!("en {hud_id}"), &en_text, Some(hud_id));
        assert_localized_non_empty_and_no_key_leak(
            &format!("pt-BR {hud_id}"),
            &pt_text,
            Some(hud_id),
        );
    }

    for layout in LayoutId::ALL {
        let model = HudModel {
            visible: true,
            workspace_index: 1,
            workspace_name: None,
            active_layout: layout,
            window_count: Some(4),
            debug_line: Some("tick=42".to_owned()),
            timeout: tessera_ui::hud::HUD_TIMEOUT,
        };

        let en_title = model.window_title(&en);
        let pt_title = model.window_title(&pt);
        assert_localized_non_empty_and_no_key_leak(
            "en hud.window_title",
            &en_title,
            Some("hud-window-title"),
        );
        assert_localized_non_empty_and_no_key_leak(
            "pt-BR hud.window_title",
            &pt_title,
            Some("hud-window-title"),
        );

        let en_ws = model.workspace_banner(&en);
        let pt_ws = model.workspace_banner(&pt);
        assert_localized_non_empty_and_no_key_leak("en hud.workspace_banner", &en_ws, None);
        assert_localized_non_empty_and_no_key_leak("pt-BR hud.workspace_banner", &pt_ws, None);
        assert_ne!(en_ws, pt_ws);

        let en_layout = model.layout_banner(&en);
        let pt_layout = model.layout_banner(&pt);
        assert_localized_non_empty_and_no_key_leak("en hud.layout_banner", &en_layout, None);
        assert_localized_non_empty_and_no_key_leak("pt-BR hud.layout_banner", &pt_layout, None);
        assert_ne!(en_layout, pt_layout);

        let en_count = model.window_count_banner(&en).expect("window count banner");
        let pt_count = model.window_count_banner(&pt).expect("window count banner");
        assert_localized_non_empty_and_no_key_leak("en hud.window_count_banner", &en_count, None);
        assert_localized_non_empty_and_no_key_leak(
            "pt-BR hud.window_count_banner",
            &pt_count,
            None,
        );
        assert_ne!(en_count, pt_count);
    }
}

#[test]
fn window_rule_edit_rejects_broken_selectors_and_leaves_the_model_untouched() {
    use tessera_ui::preferences::FieldError;
    use tessera_ui::preferences::edit::{Edit, change_for};

    const RULES: &str = "window-rules.applications";
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let model = tessera_ui::view_model::UiModel::for_locale(locale).preferences;
        let before = model.clone();

        let accepted = change_for(
            RULES,
            Edit::Text("org.xfce.terminal, org.mozilla.firefox".to_owned()),
            &model,
            &localizer,
        );
        assert_eq!(
            accepted,
            Some(Ok(PreferencesChange::SetRules(RuleFields {
                float_rules: "org.xfce.terminal, org.mozilla.firefox".to_owned(),
                include_rules: String::new(),
                exclude_rules: String::new(),
                small_window_threshold: Some(SMALL_WINDOW_SIZE_DEFAULT),
            })))
        );

        for bad in [" , ", "org.gimp.GIMP, ", ", org.gimp.GIMP"] {
            let rejected = change_for(RULES, Edit::Text(bad.to_owned()), &model, &localizer);
            let Some(Err(error)) = rejected else {
                panic!("selector {bad:?} must be rejected, got {rejected:?}");
            };
            assert_eq!(
                error,
                FieldError::new(tessera_i18n::ids::ERROR_UI_WINDOW_RULE_INVALID)
            );
            assert_localized_non_empty_and_no_key_leak(
                &format!("{locale} rule rejection message"),
                &error.text(&localizer),
                None,
            );
        }
        assert_eq!(model, before, "a rejected edit must not touch the model");
    }
}
