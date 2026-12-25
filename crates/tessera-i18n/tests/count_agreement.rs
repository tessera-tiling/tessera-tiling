// SPDX-License-Identifier: GPL-3.0-or-later
//! The messages that count tools and changed shortcuts agree in number in the locales whose
//! CLDR categories differ from English: pt-BR and fr read 0 as `one`, ru picks the noun form
//! from the count (21 is `one`, 22 is `few`, 5 and 0 are `many`).

use tessera_i18n::{FluentArgs, Localizer};

fn render(locale: &str, id: &str, numbers: &[(&str, u32)]) -> String {
    let mut args = FluentArgs::new();
    for (name, value) in numbers {
        args.set(*name, *value);
    }
    Localizer::with_locale(locale).text_with(id, &args)
}

fn assert_each(locale: &str, id: &str, cases: &[(&[(&str, u32)], &str)]) {
    for (numbers, expected) in cases {
        let text = render(locale, id, numbers);
        assert_eq!(&text, expected, "{locale} {id} {numbers:?}");
    }
}

#[test]
fn the_no_room_reason_agrees_in_number() {
    assert_each(
        "en",
        "ui-layouts-count-no-room",
        &[
            (
                &[("count", 1)],
                "1 does not fit: the windows need more room.",
            ),
            (&[("count", 2)], "2 do not fit: the windows need more room."),
            (&[("count", 0)], "0 do not fit: the windows need more room."),
        ],
    );
    let mut args = FluentArgs::new();
    args.set("count", 1u32);
    args.set("output", "HDMI-1");
    assert_eq!(
        Localizer::with_locale("en").text_with("ui-layouts-count-no-room-on", &args),
        "1 does not fit: the windows on HDMI-1 need more room."
    );
}

#[test]
fn the_tool_count_agrees_in_number() {
    let id = "ui-preferences-mcp-tools-count";
    assert_each(
        "en",
        id,
        &[
            (&[("chosen", 1), ("total", 3)], "1 tool allowed of 3"),
            (&[("chosen", 0), ("total", 3)], "0 tools allowed of 3"),
            (&[("chosen", 2), ("total", 3)], "2 tools allowed of 3"),
        ],
    );
    assert_each(
        "pt-BR",
        id,
        &[
            (
                &[("chosen", 0), ("total", 3)],
                "0 ferramentas liberadas de 3",
            ),
            (&[("chosen", 1), ("total", 3)], "1 ferramenta liberada de 3"),
            (
                &[("chosen", 2), ("total", 3)],
                "2 ferramentas liberadas de 3",
            ),
        ],
    );
    assert_each(
        "fr",
        id,
        &[
            (&[("chosen", 0), ("total", 3)], "0 outil autorisé sur 3"),
            (&[("chosen", 1), ("total", 3)], "1 outil autorisé sur 3"),
            (&[("chosen", 2), ("total", 3)], "2 outils autorisés sur 3"),
        ],
    );
    assert_each(
        "ru",
        id,
        &[
            (&[("chosen", 1), ("total", 2)], "1 инструмент разрешён из 2"),
            (
                &[("chosen", 2), ("total", 5)],
                "2 инструмента разрешено из 5",
            ),
            (
                &[("chosen", 5), ("total", 5)],
                "5 инструментов разрешено из 5",
            ),
            (
                &[("chosen", 21), ("total", 30)],
                "21 инструмент разрешён из 30",
            ),
            (
                &[("chosen", 0), ("total", 22)],
                "0 инструментов разрешено из 22",
            ),
        ],
    );
}

#[test]
fn the_changed_shortcuts_message_agrees_in_number() {
    let id = "ui-shortcuts-bases-saved";
    assert_each(
        "pt-BR",
        id,
        &[
            (&[("count", 0)], "Salvo. 0 atalhos mudaram."),
            (&[("count", 1)], "Salvo. 1 atalho mudou."),
            (&[("count", 2)], "Salvo. 2 atalhos mudaram."),
        ],
    );
    assert_each(
        "fr",
        id,
        &[
            (&[("count", 0)], "Enregistré. 0 raccourci a changé."),
            (&[("count", 1)], "Enregistré. 1 raccourci a changé."),
            (&[("count", 2)], "Enregistré. 2 raccourcis ont changé."),
        ],
    );
    assert_each(
        "ru",
        id,
        &[
            (&[("count", 0)], "Сохранено. Изменено 0 сочетаний."),
            (&[("count", 1)], "Сохранено. Изменено 1 сочетание."),
            (&[("count", 2)], "Сохранено. Изменено 2 сочетания."),
            (&[("count", 5)], "Сохранено. Изменено 5 сочетаний."),
            (&[("count", 21)], "Сохранено. Изменено 21 сочетание."),
        ],
    );
}

#[test]
fn the_saved_and_applied_message_reads_zero_as_plural_in_pt_br() {
    let id = "ui-rules-saved-applied";
    assert_each(
        "pt-BR",
        id,
        &[
            (
                &[("count", 0)],
                "Regra salva e aplicada a 0 janelas abertas.",
            ),
            (&[("count", 1)], "Regra salva e aplicada a 1 janela aberta."),
            (
                &[("count", 2)],
                "Regra salva e aplicada a 2 janelas abertas.",
            ),
        ],
    );
}
