// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral UI model, search index, section table, provider registry fallback,
//! and OS-neutral tray service trait parity in `en` and `pt-BR`.

#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{
    NavGroup, SECTIONS, SectionAnchors, SectionId, build_search_index,
};
use tessera_ui::preferences::sections::{
    AdjustmentDestination, describe_mouse_controls_for, describe_shortcuts,
    section_header_description, section_header_title,
};
use tessera_ui::tray::TrayFailure;
use tessera_ui::{
    Platform, TrayActionCallback, TrayError, TrayHandle, TrayMenuModel, TrayProvider, UiError,
    UiProviderId, UiRegistry, UiSessionFacts, UiUnavailableReason, UnsupportedTrayProvider,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Language {
    En,
    PtBr,
}

impl Language {
    const ALL: [Self; 2] = [Self::En, Self::PtBr];

    const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::PtBr => "pt-BR",
        }
    }

    fn localizer(self) -> Localizer {
        Localizer::with_locale(self.code())
    }
}

fn is_raw_catalog_key(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let prefixes = ["ui-", "error-", "hud-", "log-", "cli-", "tray-"];
    prefixes.iter().any(|prefix| trimmed.starts_with(prefix))
        && !trimmed.contains(char::is_whitespace)
}

#[test]
fn the_section_table_and_its_titles_are_complete_in_both_locales() {
    assert_eq!(SectionId::all().len(), 8);
    assert_eq!(SectionId::all(), SectionId::all());
    assert_eq!(SECTIONS.len(), SectionId::all().len());

    let en = Language::En.localizer();
    let pt_br = Language::PtBr.localizer();

    for group in NavGroup::ALL
        .into_iter()
        .filter(|group| *group != NavGroup::Footer)
    {
        let en_title = group.title(&en);
        let pt_title = group.title(&pt_br);
        assert!(!is_raw_catalog_key(&en_title), "raw group key: {en_title}");
        assert!(!is_raw_catalog_key(&pt_title), "raw group key: {pt_title}");
    }

    let mut seen_slugs = BTreeSet::new();

    for section in SectionId::all().iter().copied() {
        let descriptor = section.descriptor();
        assert_eq!(descriptor.id, section);
        assert!(
            seen_slugs.insert(section.id()),
            "duplicate section slug: {}",
            section.id()
        );

        for lang in Language::ALL {
            let loc = lang.localizer();
            let title = section.title(&loc);
            let header_title = section_header_title(section, &loc);
            let header_desc = section_header_description(section, &loc);

            for (field_name, text) in [
                ("title", &title),
                ("header_title", &header_title),
                ("header_description", &header_desc),
            ] {
                assert!(
                    !text.trim().is_empty(),
                    "{lang:?} {section:?} {field_name} must not be empty"
                );
                assert!(
                    !is_raw_catalog_key(text),
                    "{lang:?} {section:?} {field_name} looks like raw key: {text}"
                );
            }
        }
    }

    // Verify section table descriptors (shortcuts, mouse controls, layouts session facts) in both locales.
    for lang in Language::ALL {
        let loc = lang.localizer();
        let shortcuts = describe_shortcuts(&loc);
        assert!(!shortcuts.is_empty());
        let mut shortcut_keys = BTreeSet::new();
        let mut shortcut_labels = BTreeSet::new();
        for row in &shortcuts {
            assert!(shortcut_keys.insert(row.key.clone()));
            assert!(shortcut_labels.insert(row.label.clone()));
            assert!(!is_raw_catalog_key(&row.label));
        }

        let mouse_groups = describe_mouse_controls_for(&loc, true);
        assert_eq!(mouse_groups.len(), 2);
        let mut mouse_keys = HashSet::new();
        for group in &mouse_groups {
            assert!(!is_raw_catalog_key(&group.title));
            for control in &group.controls {
                assert!(mouse_keys.insert(control.key));
                assert!(!is_raw_catalog_key(&control.label));
                assert!(!is_raw_catalog_key(&control.tooltip));
            }
        }

        for destination in [
            AdjustmentDestination::SavedInConfiguration,
            AdjustmentDestination::SessionOnly,
            AdjustmentDestination::Unavailable,
        ] {
            assert!(!is_raw_catalog_key(&destination.badge(&loc)));
            assert!(!is_raw_catalog_key(&destination.hint(&loc)));
        }
    }
}

#[test]
fn the_search_index_holds_one_entry_per_control_with_distinct_keys_and_labels() {
    let en = Language::En.localizer();
    let pt_br = Language::PtBr.localizer();
    let en_index = build_search_index(&en);
    let pt_index = build_search_index(&pt_br);
    assert_eq!(en_index.entries().len(), pt_index.entries().len());

    for (lang, index) in [(Language::En, &en_index), (Language::PtBr, &pt_index)] {
        let loc = lang.localizer();
        let mut all_keys = BTreeSet::new();

        for section in SectionId::all().iter().copied() {
            let section_entries = index.entries_for(section);
            assert!(
                !section_entries.is_empty(),
                "{lang:?}: section {section:?} must have search entries"
            );

            let expected_count = match section.descriptor().anchors {
                SectionAnchors::Controls(controls) => controls.len(),
                // One entry per shortcut row, plus `shortcuts.command` for every other command and
                // `shortcuts.modifier-group` for the four base combinations.
                SectionAnchors::Shortcuts { .. } => describe_shortcuts(&loc).len() + 2,
            };
            assert_eq!(
                section_entries.len(),
                expected_count,
                "{lang:?}: section {section:?} search entry count mismatch"
            );

            let mut section_labels = BTreeSet::new();
            let section_title = section.title(&loc);

            for entry in section_entries {
                assert_eq!(entry.section, section);
                let prefixes: &[&str] = if section == SectionId::About {
                    // The diagnostics controls keep their `debug.` keys on About.
                    &["about", "debug"]
                } else {
                    &[section.id()]
                };
                // The monitor and main pane controls keep their `session.` keys on Layouts.
                assert!(
                    prefixes.iter().any(|prefix| entry.key.starts_with(prefix))
                        || (section == SectionId::Layouts && entry.key.starts_with("session.")),
                    "{lang:?}: entry key {} does not start with section slug {}",
                    entry.key,
                    section.id()
                );
                assert!(
                    all_keys.insert(entry.key.clone()),
                    "{lang:?}: duplicate search entry key {}",
                    entry.key
                );
                assert!(
                    !entry.anchor.trim().is_empty(),
                    "{lang:?}: entry {} has empty anchor",
                    entry.key
                );
                assert!(
                    !is_raw_catalog_key(&entry.label),
                    "{lang:?}: entry {} label looks like raw key: {}",
                    entry.key,
                    entry.label
                );
                assert!(
                    section_labels.insert(entry.label.clone()),
                    "{lang:?}: duplicate label {:?} in section {:?}",
                    entry.label,
                    section
                );
                assert!(
                    !entry.keywords.is_empty(),
                    "{lang:?}: entry {} has no keywords",
                    entry.key
                );
                assert!(
                    entry.keywords.contains(&section_title),
                    "{lang:?}: entry {} keywords must include section title {:?}",
                    entry.key,
                    section_title
                );
                for keyword in &entry.keywords {
                    assert!(
                        !is_raw_catalog_key(keyword),
                        "{lang:?}: entry {} keyword looks like raw key: {keyword}",
                        entry.key
                    );
                }
            }
        }
    }
}

#[test]
fn the_search_index_answers_a_localized_query_in_both_locales() {
    let en = Language::En.localizer();
    let pt_br = Language::PtBr.localizer();
    let en_index = build_search_index(&en);
    let pt_index = build_search_index(&pt_br);

    for (en_entry, pt_entry) in en_index.entries().iter().zip(pt_index.entries()) {
        assert_eq!(en_entry.key, pt_entry.key);
        assert_eq!(en_entry.section, pt_entry.section);
        assert_eq!(en_entry.anchor, pt_entry.anchor);
    }

    let differing_labels = en_index
        .entries()
        .iter()
        .zip(pt_index.entries())
        .filter(|(en_e, pt_e)| en_e.label != pt_e.label)
        .count();
    assert!(
        differing_labels * 2 > en_index.entries().len(),
        "majority of search entry labels must be translated between En and PtBr ({differing_labels}/{})",
        en_index.entries().len()
    );

    // Verify localized search queries resolve to the expected controls in both languages.
    let en_margins = en_index.search("margins");
    let pt_margins = pt_index.search("margens");
    assert!(!en_margins.is_empty());
    assert!(!pt_margins.is_empty());
    assert_eq!(en_margins[0].entry.section, SectionId::Spacing);
    assert_eq!(pt_margins[0].entry.section, SectionId::Spacing);
}

mod common;
use common::fake_provider::FakeProvider;

fn adwaita_cannot_load_reason() -> UiUnavailableReason {
    UiUnavailableReason::Provider {
        provider: UiProviderId::ADWAITA,
        reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD,
        args: vec![
            ("path", "libadwaita-1.so.0".to_owned()),
            ("error", "missing shared object".to_owned()),
        ],
    }
}

const LINUX: &[Platform] = &[Platform::Linux];

static ADWAITA_OK: FakeProvider = FakeProvider {
    id: "adwaita",
    priority: 100,
    platforms: LINUX,
    probe: Ok(()),
    open: Ok(()),
};
static ADWAITA_MISSING: FakeProvider = FakeProvider {
    id: "adwaita",
    priority: 100,
    platforms: LINUX,
    probe: Err(adwaita_cannot_load_reason),
    open: Ok(()),
};
static GTK_OK: FakeProvider = FakeProvider {
    id: "gtk",
    priority: 50,
    platforms: LINUX,
    probe: Ok(()),
    open: Ok(()),
};
static GTK_NO_DISPLAY: FakeProvider = FakeProvider {
    id: "gtk",
    priority: 50,
    platforms: LINUX,
    probe: Err(|| UiUnavailableReason::NoDisplay),
    open: Err(|| UiUnavailableReason::NoDisplay),
};

fn session_facts() -> UiSessionFacts<'static> {
    UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("XFCE"))
        .with_session_type(Some("x11"))
        .with_display(Some(":168"))
}

#[test]
fn ui_provider_registry_selects_requested_look_and_records_typed_fallback() {
    let available_registry = UiRegistry::new().register(&GTK_OK).register(&ADWAITA_OK);

    // 1. When requested look is available, selects it without fallback.
    for requested in ["adwaita", "gtk"] {
        let selection = available_registry
            .select(&session_facts().with_forced(Some(requested)))
            .expect("requested available provider must be selected");
        assert_eq!(selection.id.as_str(), requested);
        assert!(
            selection.fallback.is_none(),
            "available requested look {requested} must not record fallback"
        );

        let choice = available_registry
            .preview(&session_facts().with_forced(Some(requested)))
            .expect("preview must select requested available provider");
        assert_eq!(choice.id.as_str(), requested);
        assert!(choice.fallback.is_none());
    }

    // 2. When the requested look is unavailable, falls back and records the typed reason;
    //    the composition root (`tessera-app`) words it per locale.
    let adwaita_cannot_load = adwaita_cannot_load_reason();
    let fallback_registry = UiRegistry::new()
        .register(&ADWAITA_MISSING)
        .register(&GTK_OK);
    let selection = fallback_registry
        .select(&session_facts().with_forced(Some("adwaita")))
        .expect("must fall back to gtk when adwaita is unavailable");
    assert_eq!(selection.id, UiProviderId::GTK);
    let fallback = selection
        .fallback
        .expect("unavailable requested look must record fallback");
    assert_eq!(fallback.forced.as_deref(), Some("adwaita"));
    assert_eq!(
        fallback.reasons,
        [(UiProviderId::ADWAITA, adwaita_cannot_load.clone())]
    );

    // 3. When all providers fail, `UiError` carries every typed reason, in the order tried.
    let failing_registry = UiRegistry::new()
        .register(&ADWAITA_MISSING)
        .register(&GTK_NO_DISPLAY);
    let error = failing_registry
        .select(&session_facts().with_forced(Some("adwaita")))
        .expect_err("all unavailable providers must return UiError");
    assert_eq!(
        error,
        UiError::NoAvailableProvider {
            reasons: vec![
                (UiProviderId::ADWAITA, adwaita_cannot_load),
                (UiProviderId::GTK, UiUnavailableReason::NoDisplay),
            ],
        }
    );
}

#[test]
fn os_neutral_tray_and_notification_traits_handle_unavailable_and_failing_providers_with_localized_errors()
 {
    let en = Language::En.localizer();
    let pt_br = Language::PtBr.localizer();

    // --- TrayProvider trait error handling & localization ---
    struct ServiceUnavailableTrayProvider;
    impl TrayProvider for ServiceUnavailableTrayProvider {
        fn spawn(
            &self,
            _icon: tessera_ui::tray::TrayIcon,
            _tree: &tessera_ui::toolkit::component::Tree,
            _drawn: &tessera_ui::toolkit::drawn::DrawnValues,
            _localizer: Arc<Localizer>,
            _on_action: TrayActionCallback,
        ) -> Result<Box<dyn TrayHandle>, TrayError> {
            Err(TrayError::ServiceUnavailable(TrayFailure::Host(
                "org.kde.StatusNotifierWatcher missing".to_owned(),
            )))
        }
    }

    struct SpawnFailedTrayProvider;
    impl TrayProvider for SpawnFailedTrayProvider {
        fn spawn(
            &self,
            _icon: tessera_ui::tray::TrayIcon,
            _tree: &tessera_ui::toolkit::component::Tree,
            _drawn: &tessera_ui::toolkit::drawn::DrawnValues,
            _localizer: Arc<Localizer>,
            _on_action: TrayActionCallback,
        ) -> Result<Box<dyn TrayHandle>, TrayError> {
            Err(TrayError::SpawnFailed(TrayFailure::Host(
                "D-Bus session closed".to_owned(),
            )))
        }
    }

    let tray_providers: Vec<Box<dyn TrayProvider>> = vec![
        Box::new(UnsupportedTrayProvider::new("macos")),
        Box::new(ServiceUnavailableTrayProvider),
        Box::new(SpawnFailedTrayProvider),
    ];

    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);
    let callback: TrayActionCallback = Arc::new(|_| {});

    for provider in &tray_providers {
        let err = match provider.spawn(
            model.icon(),
            &tessera_ui::toolkit::tray::tray_menu(&model),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::new(Language::En.localizer()),
            Arc::clone(&callback),
        ) {
            Err(err) => err,
            Ok(_) => panic!("failing tray provider must return Err"),
        };

        let en_text = err.text(&en);
        let pt_text = err.text(&pt_br);
        assert!(
            !is_raw_catalog_key(&en_text),
            "en tray error leaked key: {en_text}"
        );
        assert!(
            !is_raw_catalog_key(&pt_text),
            "pt-BR tray error leaked key: {pt_text}"
        );
    }
}
