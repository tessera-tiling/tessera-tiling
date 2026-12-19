// SPDX-License-Identifier: GPL-3.0-or-later
//! Retired output terms, pt-BR search synonyms and the MCP refusal wording.

use tessera_i18n::{manifest, shipped_locales};

use super::glossary::folded_words;
use super::text_by_id;

/// Locales whose catalog no longer calls a display an "output": the word the
/// desktops' own settings use for a display replaced the X11 word. es, fr, de
/// and it follow GNOME and KDE ("pantalla", "écran", "Bildschirm", "schermo");
/// zh-CN, ja and ko follow GNOME and KDE as well ("显示器", "ディスプレイ",
/// "디스플레이"); ru follows GNOME and Windows ("дисплей"), KDE says "экран".
/// Each entry is the retired
/// stem on folded words, the ids exempt in that locale (messages where the
/// word means something else: the log stream or leaving), and the display
/// word `ui-label-output` must now be.
/// Each stem is matched as a word prefix, except where `substring` is set:
/// German glues "Ausgang" and "Ausgabe" into compounds ("Kernausgänge"), so
/// there the stem is searched inside the word, and so are the CJK stems,
/// since those scripts put no space between words ("每个输出使用").
/// Italian cannot do that:
/// "riuscita" contains "uscit".
struct RetiredOutput {
    locale: &'static str,
    stems: &'static [&'static str],
    substring: bool,
    exempt: &'static [&'static str],
    label: &'static str,
}

const RETIRED_OUTPUT_TERMS: &[RetiredOutput] = &[
    RetiredOutput {
        locale: "es",
        stems: &["salida"],
        substring: false,
        exempt: &["error-app-logging-init"],
        label: "Pantalla",
    },
    RetiredOutput {
        locale: "fr",
        stems: &["sortie"],
        substring: false,
        exempt: &[
            "error-app-logging-init",
            "log-warning-decorations-fullscreen-unfinished-at-exit",
        ],
        label: "Écran",
    },
    RetiredOutput {
        locale: "de",
        stems: &["ausgang", "ausgab"],
        substring: true,
        exempt: &["error-app-logging-init"],
        label: "Bildschirm",
    },
    RetiredOutput {
        locale: "it",
        stems: &["uscit"],
        substring: false,
        exempt: &["log-warning-decorations-fullscreen-unfinished-at-exit"],
        label: "Schermo",
    },
    RetiredOutput {
        locale: "ru",
        stems: &["выход", "вывод"],
        substring: false,
        exempt: &[
            "error-app-logging-init",
            "log-warning-decorations-fullscreen-unfinished-at-exit",
        ],
        label: "Дисплей",
    },
    RetiredOutput {
        locale: "zh-CN",
        stems: &["输出"],
        substring: true,
        exempt: &["error-app-logging-init"],
        label: "显示器",
    },
    RetiredOutput {
        locale: "ja",
        stems: &["出力"],
        substring: true,
        exempt: &["error-app-logging-init"],
        label: "ディスプレイ",
    },
    RetiredOutput {
        locale: "ko",
        stems: &["출력"],
        substring: true,
        exempt: &["error-app-logging-init"],
        label: "디스플레이",
    },
];

/// Whether `word` (already folded) holds the retired `stem`. The stem is
/// folded the same way, so a Hangul stem compares with the decomposed jamo of
/// the folded text.
fn word_has_stem(word: &str, stem: &str, substring: bool) -> bool {
    let stem = folded_words(stem).concat();
    if substring {
        word.contains(&stem)
    } else {
        word.starts_with(&stem)
    }
}

fn retired_output_term_in(
    stems: &[&str],
    substring: bool,
    id: &str,
    exempt: &[&str],
    value: &str,
) -> bool {
    !exempt.contains(&id)
        && folded_words(value).iter().any(|word| {
            stems
                .iter()
                .any(|stem| word_has_stem(word, stem, substring))
        })
}

/// The design's §Termos table retires "output" for a display. Every
/// translated locale says it with its desktops' word; the old word survives
/// only as a search synonym.
#[test]
fn the_retired_output_terms_appear_only_as_search_synonyms() {
    for RetiredOutput {
        locale,
        stems,
        substring,
        exempt,
        label,
    } in RETIRED_OUTPUT_TERMS
    {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        assert_eq!(text["ui-label-output"], *label, "{locale}: ui-label-output");
        for (id, value) in &text {
            if id == "ui-search-synonym-monitors" {
                continue;
            }
            assert!(
                !retired_output_term_in(stems, *substring, id, exempt, value),
                "{locale}: {id} '{value}' uses the retired output terms {stems:?}"
            );
        }
        let synonyms = &text["ui-search-synonym-monitors"];
        assert!(
            folded_words(synonyms)
                .iter()
                .any(|w| word_has_stem(w, stems[0], *substring)),
            "{locale}: ui-search-synonym-monitors '{synonyms}' must keep the retired '{}'",
            stems[0]
        );
    }
}

/// The retired-output check must see inflections, accents in any form and
/// German compounds, and must not flag the exempt ids or look-alike words.
#[test]
fn the_retired_output_check_catches_inflections_and_scopes_its_exceptions() {
    for (stem, substring, value) in [
        ("salida", false, "Todas las Salidas"),
        ("sortie", false, "Toutes les SORTIES"),
        ("ausgang", true, "Alle Ausgänge"),
        ("ausgang", true, "Ausga\u{0308}nge"),
        ("ausgang", true, "Identitätsraum der Kernausgänge erschöpft"),
        ("ausgab", true, "Alle Ausgaben"),
        ("uscit", false, "Tutte le uscite"),
        ("uscit", false, "Uscita { $name }"),
        ("выход", false, "Все ВЫХОДЫ"),
        ("вывод", false, "назначенный выводу"),
        ("输出", true, "为每个输出使用不同的布局"),
        ("出力", true, "ディスプレイごとの出力"),
        ("출력", true, "모든 출력"),
    ] {
        assert!(
            retired_output_term_in(&[stem], substring, "m", &[], value),
            "'{value}'"
        );
    }
    assert!(!retired_output_term_in(
        &["salida"],
        false,
        "error-app-logging-init",
        &["error-app-logging-init"],
        "no se pudo iniciar la salida del registro"
    ));
    assert!(!retired_output_term_in(
        &["ausgang", "ausgab"],
        true,
        "error-app-logging-init",
        &["error-app-logging-init"],
        "die Protokollausgabe konnte nicht gestartet werden"
    ));
    for (stem, substring, value) in [
        ("uscit", false, "avvio del servizio non riuscita"),
        ("salida", false, "Pantalla"),
        ("ausgang", true, "Bildschirm"),
        ("sortie", false, "Écran"),
        ("выход", false, "Дисплеи"),
        ("输出", true, "显示器"),
        ("出力", true, "ディスプレイ"),
        ("출력", true, "디스플레이"),
    ] {
        assert!(
            !retired_output_term_in(&[stem], substring, "m", &[], value),
            "'{value}'"
        );
    }
}

/// The retired display and workspace words stay findable, and so does the
/// main-area word: "painel principal" is not retired, it is the badge in Areas
/// (`ui-areas-main-pane`, "Main pane" in en) next to "área principal" for the
/// layout region. The pt-BR synonyms keep all of them, the en synonyms keep the
/// two English words, and every shipped locale defines the same ids.
#[test]
fn the_pt_br_search_synonyms_keep_the_other_retired_terms() {
    let text = text_by_id(manifest::catalog_source("pt-BR").expect("pt-BR is shipped"));
    for (id, terms) in [
        ("ui-search-synonym-monitors", &["saída", "saídas"][..]),
        (
            "ui-search-synonym-main-area",
            &["painel principal", "painéis principais"][..],
        ),
        (
            "ui-search-synonym-workspaces",
            &["espaço de trabalho", "espaços de trabalho"][..],
        ),
    ] {
        for term in terms {
            assert!(
                text[id].contains(term),
                "pt-BR: {id} '{}' must keep '{term}'",
                text[id]
            );
        }
    }
    for (locale, badge, terms) in [
        (
            "pt-BR",
            "Painel principal",
            &["painel principal", "área principal"][..],
        ),
        ("en", "Main pane", &["main pane", "main area"][..]),
    ] {
        let text = text_by_id(manifest::catalog_source(locale).expect("locale is shipped"));
        assert_eq!(text["ui-areas-main-pane"], badge, "{locale}: Areas badge");
        for term in terms {
            assert!(
                text["ui-search-synonym-main-area"].contains(term),
                "{locale}: main-area synonyms must keep '{term}'"
            );
        }
    }
    for locale in shipped_locales() {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        for id in [
            "ui-search-synonym-main-area",
            "ui-search-synonym-workspaces",
        ] {
            assert!(
                text.get(id).is_some_and(|value| !value.trim().is_empty()),
                "{locale}: {id} is missing"
            );
        }
    }
}

/// What each locale must keep saying, as a lowercase term: the refusals name
/// the backend requirement (not an XFCE-only claim) and the daemon refusal
/// names the listener. Reverting a translation to the old claim fails here.
const MCP_REQUIRED_TERMS: &[(&str, &str, &str, &str)] = &[
    // (locale, backend term, listener term, platform term)
    ("de", "backend", "listener", "betriebssystem"),
    ("en", "backend", "listener", "operating system"),
    ("es", "backend", "oyente", "sistema operativo"),
    ("fr", "backend", "écouteur", "système d'exploitation"),
    ("it", "backend", "listener", "sistema operativo"),
    ("ja", "バックエンド", "リスナー", "オペレーティングシステム"),
    ("ko", "백엔드", "리스너", "운영 체제"),
    ("pt-BR", "backend", "ouvinte", "sistema operacional"),
    ("ru", "бэкенд", "слушател", "операционной системе"),
    ("zh-CN", "后端", "监听器", "操作系统"),
];

/// The bridge refuses when no backend serves the session (or on a platform
/// without the bridge), and the daemon listener can fail to start: each text
/// must say so, in every locale, and must not claim XFCE/X11 is the only
/// session where MCP works.
#[test]
fn the_mcp_refusal_messages_exist_everywhere_and_describe_the_backend_requirement() {
    let english = text_by_id(manifest::catalog_source("en").expect("English catalog is shipped"));
    let unsupported = &english["cli-mcp-unsupported-profile"];
    assert!(
        unsupported.contains("backend") && !unsupported.contains("experimental"),
        "en: {unsupported}"
    );
    assert!(!unsupported.contains("only available"), "en: {unsupported}");
    let platform = &english["cli-mcp-unsupported-platform"];
    assert!(
        !platform.contains("backend") && !platform.contains("XFCE"),
        "en: {platform}"
    );
    let not_running = &english["cli-mcp-daemon-not-running"];
    assert!(not_running.contains("listener"), "en: {not_running}");
    let locales: Vec<_> = shipped_locales().into_iter().collect();
    assert_eq!(
        locales.len(),
        MCP_REQUIRED_TERMS.len(),
        "every shipped locale needs a required-terms row"
    );
    for locale in locales {
        let text = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        for id in [
            "cli-mcp-disabled",
            "cli-mcp-daemon-not-running",
            "cli-mcp-daemon-closed",
            "cli-mcp-daemon-untrusted",
            "cli-mcp-unsupported-profile",
            "cli-mcp-unsupported-platform",
        ] {
            assert!(text.contains_key(id), "{locale}: {id} is missing");
        }
        let (_, backend, listener, platform_term) = MCP_REQUIRED_TERMS
            .iter()
            .find(|row| row.0 == locale)
            .unwrap_or_else(|| panic!("{locale}: no required-terms row"));
        assert!(
            text["cli-mcp-unsupported-profile"]
                .to_lowercase()
                .contains(backend),
            "{locale}: cli-mcp-unsupported-profile must name the backend term {backend:?}: {}",
            text["cli-mcp-unsupported-profile"]
        );
        assert!(
            text["cli-mcp-daemon-not-running"]
                .to_lowercase()
                .contains(listener),
            "{locale}: cli-mcp-daemon-not-running must name the listener term {listener:?}: {}",
            text["cli-mcp-daemon-not-running"]
        );
        assert!(
            text["cli-mcp-unsupported-platform"]
                .to_lowercase()
                .contains(platform_term),
            "{locale}: cli-mcp-unsupported-platform must name the platform term {platform_term:?}: {}",
            text["cli-mcp-unsupported-platform"]
        );
        assert!(
            !text["cli-mcp-unsupported-platform"]
                .to_lowercase()
                .contains(backend),
            "{locale}: the platform refusal must not talk about a backend"
        );
        if locale != "en" {
            for id in [
                "cli-mcp-daemon-not-running",
                "cli-mcp-unsupported-profile",
                "cli-mcp-unsupported-platform",
            ] {
                assert_ne!(text[id], english[id], "{locale}: {id} is not translated");
            }
        }
    }
}
