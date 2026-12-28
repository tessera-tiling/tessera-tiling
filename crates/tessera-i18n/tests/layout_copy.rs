// SPDX-License-Identifier: GPL-3.0-or-later

use rstest::rstest;
use tessera_i18n::Localizer;

#[rstest]
#[case("de", "In Benutzung auf allen Arbeitsflächen")]
#[case("en", "Active in all workspaces")]
#[case("es", "En uso en todos los espacios")]
#[case("fr", "Utilisée dans tous les espaces de travail")]
#[case("it", "In uso in tutti gli spazi di lavoro")]
#[case("ja", "すべてのワークスペース で使用中")]
#[case("ko", "모든 작업 공간에서 사용 중")]
#[case("pt-BR", "Em uso em todas as áreas")]
#[case("ru", "Используется на всех рабочих пространствах")]
#[case("zh-CN", "在 所有工作区 中使用")]
fn active_on_all_workspaces(#[case] language: &str, #[case] expected: &str) {
    let catalog = Localizer::with_locale(language);
    let areas = catalog.text("ui-layouts-all-areas-inline");
    assert_eq!(
        catalog.text_with_pairs("ui-layouts-in-use-in", &[("areas", areas)]),
        expected
    );
}

#[test]
fn german_layouts_use_the_page_term_and_keep_both_search_terms() {
    let de = Localizer::with_locale("de");
    assert_eq!(de.text("ui-tab-layouts"), "Anordnungen");
    for (key, expected) in [
        (
            "cli-description",
            "Anordnungsskripte im Terminal erstellen, prüfen und beobachten.",
        ),
        (
            "suggestions-switch",
            "Für jeden Monitor eine Anordnung vorschlagen",
        ),
        (
            "suggestions-switch-help",
            "Wenn ein Monitor angeschlossen wird oder seine Form ändert, wird eine passende Anordnung angeboten. Nichts ändert sich, bis Sie sie anwenden.",
        ),
        ("centered-max-width", "Breite der Anordnung „Zentriert“"),
        (
            "centered-max-width-help",
            "Wie viel der Monitorbreite die Anordnung „Zentriert“ nutzt.",
        ),
        (
            "adaptive-min-column-help",
            "Die schmalste Spalte, die die Anordnung „Adaptive Spalten“ erzeugt.",
        ),
    ] {
        assert_eq!(de.text(format!("ui-layouts-{key}")), expected);
    }
    let terms = de.text("ui-search-synonym-layouts");
    for word in ["layout", "anordnung"] {
        assert!(terms.split_whitespace().any(|term| term == word), "{word}");
    }
}
#[test]
fn swap_offer_copy_formats_the_conflict_and_action() {
    let en = Localizer::with_locale("en");
    assert_eq!(
        en.text("ui-swap-offer-title"),
        "This swap does not fit here"
    );
    assert_eq!(
        en.text_with_pairs(
            "ui-swap-conflict-column",
            &[("first", "Music".into()), ("second", "Messages".into())]
        ),
        "Music and Messages do not fit in the same column."
    );
    assert_eq!(en.text("ui-swap-offer-apply"), "Use this layout and swap");
}
#[test]
fn swap_offer_copy_formats_counts_in_every_shipped_locale() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for count in [1, 2, 5, 21] {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("count", count);
            let text = localizer.text_with("ui-swap-offer-no-fit", &args);
            assert!(
                !text.contains("{ $count }") && !text.contains("ui-swap-offer-no-fit"),
                "{locale}: {text}"
            );
            if count != 1 {
                assert!(text.contains(&count.to_string()), "{locale}: {text}");
            }
        }
    }
}
