// SPDX-License-Identifier: GPL-3.0-or-later
//! The form in which each catalog addresses the person, shared by the core and the Pro catalog tests.

/// The words of the form a language does not use, in lower case. German, French, Portuguese, Russian
/// and Chinese use the polite form; Spanish and Italian the familiar one. A verb is listed only when
/// the form in use never has it ("Aktivieren Sie", not "Aktiviere").
/// shortcut: a verb that is not listed passes, add it when a text uses it.
const WRONG_FORM: &[(&str, &[&str])] = &[
    (
        "de",
        &[
            "du",
            "dich",
            "dir",
            "dein",
            "deine",
            "deinem",
            "deinen",
            "deiner",
            "deines",
            "aktiviere",
            "aktualisiere",
            "deaktiviere",
            "drücke",
            "entsperre",
            "führe",
            "installiere",
            "klicke",
            "melde",
            "nutze",
            "öffne",
            "prüfe",
            "schalte",
            "schließe",
            "starte",
            "verbinde",
            "versuche",
            "verwende",
            "wähle",
        ],
    ),
    (
        "es",
        &[
            "usted",
            "ustedes",
            "compruebe",
            "controle",
            "ejecute",
            "elija",
            "escriba",
            "guarde",
            "haga",
            "inténtelo",
            "introduzca",
            "pague",
            "pulse",
            "seleccione",
            // "su" alone is also "its".
            "su licencia",
        ],
    ),
    ("fr", &["tu", "toi", "ton", "ta", "tes"]),
    (
        "it",
        &["apra", "esegua", "faccia", "inserisca", "riprovi", "scelga"],
    ),
    ("pt-BR", &["tu", "teu", "tua", "teus", "tuas", "contigo"]),
    (
        "ru",
        &[
            "ты",
            "тебя",
            "тебе",
            "тобой",
            "твой",
            "твоя",
            "твоё",
            "твои",
        ],
    ),
    ("zh-CN", &["你"]),
];

/// The first listed word or phrase of `text` that addresses the person in the form `locale` does not use.
pub fn wrong_form(locale: &str, text: &str) -> Option<&'static str> {
    let (_, words) = WRONG_FORM.iter().find(|(l, _)| *l == locale)?;
    let text = text.to_lowercase();
    let spaced = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .fold(String::from(" "), |all, word| all + word + " ");
    words.iter().copied().find(|word| {
        // Chinese puts no space between words.
        if locale == "zh-CN" {
            text.contains(word)
        } else {
            spaced.contains(&format!(" {word} "))
        }
    })
}
