// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;

use tessera_i18n::{Localizer, ids};
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::edit::{ControlId, choice_options, option_ids};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{SessionKind, WindowManagerId};
use tessera_ui::view_model::{PreferencesDraft, UiModel};

use tessera_ui::provider::StyleLabel;

#[test]
fn no_os_named_items() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        for (style, label, message_id) in [
            (
                NotificationStyle::System,
                None,
                "ui-notification-style-system",
            ),
            (
                NotificationStyle::System,
                Some(StyleLabel(ids::UI_NOTIFICATION_STYLE_SYSTEM_GNOME)),
                "ui-notification-style-system-gnome",
            ),
            (
                NotificationStyle::System,
                Some(StyleLabel(ids::UI_NOTIFICATION_STYLE_SYSTEM_PLASMA)),
                "ui-notification-style-system-plasma",
            ),
            (NotificationStyle::Hud, None, "ui-notification-style-hud"),
        ] {
            let mut model = UiModel::for_locale(locale);
            model.preferences.general.notification_style = style;
            model.preferences.general.notice_style_label = label;
            model.preferences.about.session = SessionKind::Unreported;
            model.preferences.about.window_manager = WindowManagerId::KWin;
            let draft = PreferencesDraft::from_model(model);
            let control = draft
                .section_controls(SectionId::Application)
                .into_iter()
                .find(|control| control.id == ControlId::NotificationStyle.id())
                .expect("notification choice");
            assert_eq!(control.value, localizer.text(message_id));
        }
    }
}

/// Every page every provider builds comes from `PreferencesDraft::pages`, so a
/// provider never words a row itself: each realized string must resolve from
/// the catalog id the descriptor carries. A core-owned literal edited into a
/// page builder (or a repeated option list) fails here in at least one locale.
#[test]
fn realized_pages_repeat_only_the_catalog() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let mut model = UiModel::for_locale(locale);
        model.preferences.general.notification_style = NotificationStyle::Hud;
        let draft = PreferencesDraft::from_model(model);
        let prefs = &draft.model.preferences;

        // The control table has one owner: every id is unique, parses back to
        // its control, and its label resolves from the catalog.
        let mut seen = BTreeSet::new();
        for control in ControlId::ALL {
            assert!(
                seen.insert(control.id()),
                "{locale}: duplicate control id {}",
                control.id()
            );
            assert_eq!(
                ControlId::parse(control.id()),
                Some(*control),
                "{locale}: {} does not parse back",
                control.id()
            );
            let label = control.label_id().text(&localizer);
            assert!(
                !label.trim().is_empty() && label != control.label_id().as_str(),
                "{locale}: {} label leaked or empty",
                control.id()
            );
        }
        assert_eq!(ControlId::parse("no.such.control"), None);

        // What the providers build: the neutral pages, in both locales.
        let pages = draft.pages(&localizer);
        assert!(!pages.is_empty(), "{locale}: no pages for providers");
        for page in &pages {
            for control in &page.controls {
                if let Some(title) = control.label_text() {
                    assert_eq!(
                        control.label,
                        title.resolve(&localizer),
                        "{locale}: {} label drifted from the catalog",
                        control.id
                    );
                }
                if control.description_id.is_some() {
                    assert_eq!(
                        control.description,
                        control
                            .description_text()
                            .map(|text| text.resolve(&localizer))
                            .unwrap_or_default(),
                        "{locale}: {} description drifted from the catalog",
                        control.id
                    );
                }
                if let Some(unit_id) = control.unit_message {
                    let unit = localizer.text(unit_id.as_str());
                    assert!(
                        !unit.trim().is_empty() && unit != unit_id.as_str(),
                        "{locale}: {} unit leaked or empty",
                        control.id
                    );
                }
                if let Some(group) = &control.group {
                    assert_eq!(
                        group.title,
                        group.id.text(&localizer),
                        "{locale}: {} group drifted from the catalog",
                        control.id
                    );
                }
                for option in &control.options {
                    assert_eq!(
                        option.label,
                        option.label_id.text(&localizer),
                        "{locale}: {} option drifted from the catalog",
                        control.id
                    );
                    assert_eq!(
                        option.description,
                        option
                            .description_text()
                            .map(|text| text.resolve(&localizer))
                            .unwrap_or_default(),
                        "{locale}: {} option help drifted from the catalog",
                        control.id
                    );
                }
                // Choices have one owner: `choice_options`. A page that listed
                // its own words would drift from it here.
                match choice_options(&control.id, prefs) {
                    Some((owned, chosen)) => {
                        assert_eq!(
                            control.choices.len(),
                            owned.len(),
                            "{locale}: {} choices drifted from the owner",
                            control.id
                        );
                        for (realized, owned) in control.choices.iter().zip(&owned) {
                            assert_eq!(
                                realized.key, owned.key,
                                "{locale}: {} choice key drifted",
                                control.id
                            );
                            assert_eq!(
                                realized.text.resolve(&localizer),
                                owned.text.resolve(&localizer),
                                "{locale}: {} choice drifted from the owner",
                                control.id
                            );
                        }
                        assert_eq!(
                            control.chosen, chosen,
                            "{locale}: {} chosen drifted from the owner",
                            control.id
                        );
                    }
                    None => assert!(
                        control.choices.is_empty(),
                        "{locale}: {} carries choices without an owner",
                        control.id
                    ),
                }
            }
        }

        // The notification row generalizes `no_os_named_items`: its value and
        // its options are the catalog entries `option_ids` names, so no
        // provider can reword the channel.
        let application = pages
            .iter()
            .find(|page| page.section == SectionId::Application)
            .expect("the Application page providers build");
        let channel = application
            .controls
            .iter()
            .find(|control| control.id == ControlId::NotificationStyle.id())
            .expect("notification channel choice");
        let owned: Vec<String> = option_ids(ControlId::NotificationStyle.id(), prefs)
            .expect("notification options have one owner")
            .into_iter()
            .map(|id| id.text(&localizer))
            .collect();
        assert_eq!(
            channel
                .options
                .iter()
                .map(|option| option.label.clone())
                .collect::<Vec<_>>(),
            owned,
            "{locale}: notification options drifted from `option_ids`"
        );
        assert!(
            owned.contains(&channel.value),
            "{locale}: notification value is not one of its options"
        );
    }
}
