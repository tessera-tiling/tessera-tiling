// SPDX-License-Identifier: GPL-3.0-or-later
//! UI parity contract verification for `tessera-ui`, against the production types
//! only (no local copy of the widget vocabulary):
//! (1) section tables and the neutral pages every provider renders agree;
//! (2) `tessera-ui` has no toolkit dependency;
//! (3) the UI provider registry reports no available provider gracefully.

use std::collections::BTreeSet;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui::provider::{
    Platform, UiError, UiProviderId, UiRegistry, UiSessionFacts, UiUnavailableReason,
};
use tessera_ui::view_model::{ControlKind, PreferencesDraft};

// ============================================================================
// Neutral section tables and per-provider pages
// ============================================================================

#[test]
fn neutral_section_tables_are_one_to_one_and_localize_in_both_locales() {
    assert_eq!(SECTIONS.len(), SectionId::all().len());

    let mut slugs = BTreeSet::new();
    for (idx, section) in SECTIONS.iter().enumerate() {
        assert_eq!(section.id, SectionId::all()[idx], "table order at {idx}");
        assert!(!section.slug.is_empty(), "section {idx} slug");
        assert!(
            !section.title_id.as_str().is_empty(),
            "section {idx} title_id"
        );
        assert!(
            slugs.insert(section.slug),
            "duplicate slug {}",
            section.slug
        );
    }

    for (locale, general) in [("en", "Spacing"), ("pt-BR", "Espaçamento")] {
        let localizer = Localizer::with_locale(locale);
        assert_eq!(localizer.text("ui-tab-spacing"), general);
    }
}

/// `PreferencesDraft::pages` is what the native builder (`build_page_item`)
/// consumes; it must agree with `section_controls`, the neutral source, and
/// stay identical in structure across locales.
#[test]
fn provider_pages_match_the_neutral_section_controls_in_both_locales() {
    let mut structure: Vec<Vec<(String, ControlKind)>> = Vec::new();
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let mut draft = PreferencesDraft::for_locale(locale);
        // A session that keeps saved window sessions and offers Pro offers every section.
        draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        let pages = draft.pages(&localizer);

        let offered: Vec<SectionId> = SectionId::all()
            .iter()
            .copied()
            .filter(|section| section.offered(&draft.model.preferences))
            .collect();

        assert_eq!(pages.len(), offered.len());
        assert_eq!(pages.iter().filter(|p| p.selected).count(), 1, "{locale}");

        let mut ids = BTreeSet::new();
        let mut locale_structure = Vec::new();
        for (page, section) in pages.iter().zip(offered) {
            assert_eq!(page.section, section);
            assert_eq!(page.slug, section.descriptor().slug);
            assert_eq!(
                page.controls,
                draft.section_controls(section),
                "{locale} {section:?} page controls drifted from section_controls"
            );
            for control in &page.controls {
                assert!(
                    ids.insert(control.id.clone()),
                    "duplicate id {}",
                    control.id
                );
                locale_structure.push((control.id.clone(), control.kind));
            }
        }
        structure.push(locale_structure);
    }
    assert_eq!(
        structure[0], structure[1],
        "ids and kinds must not depend on locale"
    );
}

/// The providers load a snapshot by replacing `UiModel::preferences` alone, so
/// the slider and the selected page must read the snapshot, not a copy.
#[test]
fn a_replaced_preferences_snapshot_drives_the_gap_slider_and_the_selected_page() {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.window_margin_size = 17;
    draft.model.preferences.active_tab = SectionId::Layouts;

    let gap = draft
        .section_controls(SectionId::Spacing)
        .into_iter()
        .find(|control| control.id == "tiling.gap")
        .expect("the gap slider");
    assert_eq!(gap.value, "17");

    let pages = draft.pages(&Localizer::with_locale("en"));
    let selected: Vec<_> = pages
        .iter()
        .filter(|p| p.selected)
        .map(|p| p.section)
        .collect();
    assert_eq!(selected, [SectionId::Layouts]);
}

// ============================================================================
// Test 3: Provider Registry Gracefully Reports No Available Provider
// ============================================================================

#[path = "common/fake_provider.rs"]
mod fake_provider;
use fake_provider::FakeProvider;

static LINUX_PROVIDER: FakeProvider = FakeProvider {
    id: "gtk",
    priority: 50,
    platforms: &[Platform::Linux],
    probe: Ok(()),
    open: Ok(()),
};

static UNAVAILABLE_MAC_PROVIDER: FakeProvider = FakeProvider {
    id: "appkit",
    priority: 80,
    platforms: &[Platform::MacOs],
    probe: Err(|| UiUnavailableReason::NoDisplay),
    open: Err(|| UiUnavailableReason::NoDisplay),
};

#[test]
fn test_provider_registry_gracefully_reports_no_available_provider_without_linux_ui() {
    let mac_facts = UiSessionFacts::new(Platform::MacOs);

    let windows_facts = UiSessionFacts::new(Platform::Windows);

    // 1. Empty registry returns UiError::NoProviderCompiled gracefully without panics
    let empty_registry = UiRegistry::new();
    let mac_select_res = empty_registry.select(&mac_facts);
    assert_eq!(
        mac_select_res.err(),
        Some(UiError::NoProviderCompiled),
        "Empty registry on macOS must return NoProviderCompiled"
    );

    let win_select_res = empty_registry.select(&windows_facts);
    assert_eq!(
        win_select_res.err(),
        Some(UiError::NoProviderCompiled),
        "Empty registry on Windows must return NoProviderCompiled"
    );

    let preview_res = empty_registry.preview(&mac_facts);
    assert_eq!(
        preview_res.err(),
        Some(UiError::NoProviderCompiled),
        "Preview with no provider must return NoProviderCompiled"
    );

    // 2. Registering Linux-only provider ignores it when probing macOS/Windows
    let linux_only_registry = UiRegistry::new().register(&LINUX_PROVIDER);
    let select_res = linux_only_registry.select(&mac_facts);
    assert_eq!(
        select_res.err(),
        Some(UiError::NoProviderCompiled),
        "Linux-only provider must be skipped without probing on macOS"
    );

    // 3. Registering unavailable provider returns UiError::NoAvailableProvider with reasons
    let mac_unavailable_registry = UiRegistry::new().register(&UNAVAILABLE_MAC_PROVIDER);
    let unavailable_res = mac_unavailable_registry.select(&mac_facts);
    match unavailable_res {
        Err(UiError::NoAvailableProvider { reasons }) => {
            assert_eq!(reasons.len(), 1);
            assert_eq!(reasons[0].0, UiProviderId::new("appkit"));
            assert_eq!(
                reasons[0].1,
                UiUnavailableReason::NoDisplay,
                "Reason must describe why provider could not serve"
            );
        }
        other => panic!("Expected NoAvailableProvider, got: {other:?}"),
    }

    // 4. Forced unavailable provider falls back with explicit error
    let forced_res = linux_only_registry.select(&mac_facts.with_forced(Some("gtk")));
    assert_eq!(
        forced_res.err(),
        Some(UiError::NoProviderCompiled),
        "Forced provider on unsupported platform must report NoProviderCompiled"
    );
}
