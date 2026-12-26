// SPDX-License-Identifier: GPL-3.0-or-later
//! The reference pages of the wiki, made from the action table, the key registry, the
//! catalog and the command grammar, and compared with the copies in `data/wiki-reference/`.

use clap::CommandFactory;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tessera_app::cli::CliArgs;
use tessera_app_build_support::cli_assets::{
    COMMAND_HELP, OPTION_HELP, argument_usage, command_usages,
};
use tessera_app_test_support::assert_eq;
use tessera_config::persistence::decode_config;
use tessera_config::{CONFIG_KEYS, KeyKind, ValueType};
use tessera_core::{actions, layout::LayoutId};
use tessera_i18n::Localizer;
use tessera_settings::shortcuts::{Bindings, CommandBinding};
use tessera_ui::preferences::{command_label, sections::ShortcutSubject};

use crate::cli::cli_parity::is_refused_by_the_core_build;

const NO_VALUE: &str = "none";

/// The three pages, `(file name, text)`.
fn pages() -> [(&'static str, String); 3] {
    [
        ("shortcuts-reference.md", shortcuts_page()),
        ("settings-reference.md", settings_page()),
        ("commands-reference.md", commands_page()),
    ]
}

fn page(title: &str, intro: &str, sections: &[String]) -> String {
    format!(
        "# {title}\n\nMade from the code, version {}. Do not edit by hand.\n\n{intro}\n\n{}",
        env!("CARGO_PKG_VERSION"),
        sections.join("\n")
    )
}

fn table<const N: usize>(header: [&str; N], rows: impl IntoIterator<Item = [String; N]>) -> String {
    let line = |cells: [String; N]| format!("| {} |\n", cells.join(" | "));
    let mut text = line(header.map(str::to_owned)) + &line([(); N].map(|()| "---".to_owned()));
    for row in rows {
        text += &line(row.map(|cell| cell.replace('|', "\\|")));
    }
    text
}

fn code(text: &str) -> String {
    format!("`{text}`")
}

fn shortcuts_page() -> String {
    let localizer = Localizer::with_locale("en");
    let bindings = Bindings::default();
    let bases = [
        ("mod1", Some(&bindings.mod1)),
        ("mod2", Some(&bindings.mod2)),
        ("mod3", bindings.mod3.as_ref()),
        ("mod4", bindings.mod4.as_ref()),
    ]
    .map(|(base, keys)| {
        let keys = keys.map_or(NO_VALUE.to_owned(), |keys| code(&keys.join("+")));
        [code(base), keys]
    });
    let mut ids = actions::action_ids();
    for layout in LayoutId::ALL {
        let id = format!("select-{}-layout", layout.key());
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    // The configuration is the judge of what it accepts.
    ids.retain(|id| {
        decode_config(&format!("{id}: false"), Path::new("tessera.yml"))
            .is_ok_and(|(_, diagnostics)| diagnostics.is_empty())
    });
    let subject = |id: &str| {
        let layout = actions::layout_selection_layout(id).map(|_| ShortcutSubject::Layouts);
        ShortcutSubject::of_command(id).or(layout)
    };
    let mut sections = vec![format!(
        "## Base combinations\n\n{}",
        table(["Base", "Default keys"], bases)
    )];
    // An action that no group of the Shortcuts page claims stands under "Other".
    for group in ShortcutSubject::ORDER.map(Some).into_iter().chain([None]) {
        let rows: Vec<_> = ids
            .iter()
            .filter(|id| subject(id) == group)
            .map(|id| {
                let chord = match bindings.commands.get(id) {
                    Some(CommandBinding::Key(key)) => {
                        code(&format!("{}+{}", key.modifier, key.key))
                    }
                    Some(CommandBinding::Disabled) | None => NO_VALUE.to_owned(),
                };
                [code(id), command_label(id, &localizer), chord]
            })
            .collect();
        if !rows.is_empty() {
            let title = group.map_or("Other".to_owned(), |group| {
                group.title_id().text(&localizer)
            });
            sections.push(format!(
                "## {title}\n\n{}",
                table(["Action", "Name", "Default shortcut"], rows)
            ));
        }
    }
    page(
        "Shortcuts reference",
        "This page lists each action that can have a shortcut. \
         For the names of the keys on your system and for examples, see [[Shortcuts|shortcuts]].",
        &sections,
    )
}

fn settings_page() -> String {
    let rows = CONFIG_KEYS
        .iter()
        .filter(|setting| setting.kind != KeyKind::Binding)
        .map(|setting| {
            [
                code(setting.key),
                values(setting.key, setting.value),
                setting.default.map_or(NO_VALUE.to_owned(), code),
                setting.doc.to_owned(),
            ]
        });
    page(
        "Settings reference",
        "This page lists each setting of `tessera.yml`, except the shortcuts. \
         For the place of the file and for examples, see [[Configuration reference|configuration]]. \
         For the shortcuts, see [[Shortcuts reference|shortcuts-reference]].",
        &[table(["Setting", "Values", "Default", "Description"], rows)],
    )
}

/// What `key` accepts, as the registry says it.
fn values(key: &str, value: ValueType) -> String {
    let choices = |names: &[&str]| {
        names
            .iter()
            .map(|name| code(name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let limits = |min: Option<String>, max: Option<String>| match (min, max) {
        (Some(min), Some(max)) => format!(", {min} to {max}"),
        (Some(min), None) => format!(", {min} or more"),
        (None, Some(max)) => format!(", {max} or less"),
        (None, None) => String::new(),
    };
    match value {
        ValueType::Bool => choices(&["true", "false"]),
        ValueType::UnsignedInt { min, max } => {
            let limits = limits(min.map(|n| n.to_string()), max.map(|n| n.to_string()));
            format!("whole number{limits}")
        }
        ValueType::Float { min, max } => {
            let limits = limits(min.map(|n| n.to_string()), max.map(|n| n.to_string()));
            format!("number{limits}")
        }
        // The registry calls it free text; the catalogs are the list of languages.
        ValueType::Str if key == "language" => {
            choices(&[vec!["auto"], tessera_i18n::shipped_locales()].concat())
        }
        ValueType::Str => "text".to_owned(),
        ValueType::Enum(names) => choices(names),
        ValueType::Map => "mapping".to_owned(),
        ValueType::List => "list".to_owned(),
    }
}

fn commands_page() -> String {
    let grammar = CliArgs::command();
    let help = |table: &[(&str, &str)], id: &str| {
        let row = table.iter().find(|(described, _)| *described == id);
        row.map_or(String::new(), |(_, help)| (*help).to_owned())
    };
    let options = grammar
        .get_arguments()
        .filter(|option| !option.is_hide_set())
        .map(|option| {
            let long = argument_usage(option);
            let long = long.trim_matches(['[', ']']);
            let short = option.get_short().map(|short| format!("-{short}"));
            let names: Vec<_> = [long]
                .into_iter()
                .chain(short.as_deref())
                .map(code)
                .collect();
            [
                names.join(", "),
                help(OPTION_HELP, option.get_id().as_str()),
            ]
        });
    let mut sections = vec![format!(
        "## General options\n\n{}",
        table(["Option", "Description"], options)
    )];
    let usages = command_usages(&grammar);
    let group = |command: &str| command.split(' ').next().unwrap_or_default().to_owned();
    for usages in usages.chunk_by(|a, b| group(&a.command) == group(&b.command)) {
        let refused: Vec<_> = usages
            .iter()
            .filter(|usage| is_refused_by_the_core_build(&usage.command))
            .map(|usage| code(&usage.command))
            .collect();
        let note = if refused.is_empty() {
            String::new()
        } else {
            format!(
                "The core build refuses these commands: {}. See [[Tessera Pro|tessera-pro]].\n\n",
                refused.join(", ")
            )
        };
        let rows = usages.iter().map(|usage| {
            let arguments: Vec<_> = usage.arguments.iter().map(|text| code(text)).collect();
            [
                code(&format!("tessera {}", usage.command)),
                arguments.join(" "),
                help(COMMAND_HELP, &usage.command),
            ]
        });
        sections.push(format!(
            "## {}\n\n{note}{}",
            group(&usages[0].command),
            table(["Command", "Arguments and options", "Description"], rows)
        ));
    }
    page(
        "Commands reference",
        "This page lists each command of `tessera` and its options. \
         Square brackets show what you can leave out. \
         For examples, and for the commands `mcp` and `license`, \
         see [[CLI and diagnostics|cli-and-diagnostics]].",
        &sections,
    )
}

/// One line of a page. A row of a table has its first cell as `key` and all its cells with
/// their columns; any other line is its own `key`.
struct Line<'a> {
    text: &'a str,
    key: String,
    cells: Vec<(String, String)>,
}

fn lines(page: &str) -> Vec<Line<'_>> {
    let cells = |line: &str| -> Vec<String> {
        let line = line.trim_matches('|').replace("\\|", "\0");
        line.split('|')
            .map(|cell| cell.trim().replace('\0', "|"))
            .collect()
    };
    let mut header: Option<Vec<String>> = None;
    let mut found = Vec::new();
    for text in page.lines().filter(|line| !line.is_empty()) {
        let row = text.starts_with('|').then(|| cells(text));
        let cells: Vec<_> = match (&header, &row) {
            (Some(columns), Some(row)) => {
                std::iter::zip(columns.iter().cloned(), row.iter().cloned()).collect()
            }
            _ => Vec::new(),
        };
        header = row.and_then(|row| header.or(Some(row)));
        let key = cells
            .first()
            .map_or(text.to_owned(), |(_, cell)| cell.clone());
        found.push(Line { text, key, cells });
    }
    found
}

/// Every difference between the `page` in the repository and the text `made` from the code.
fn differences(name: &str, page: &str, made: &str) -> Vec<String> {
    let (page_lines, made_lines) = (lines(page), lines(made));
    let mut found = Vec::new();
    for line in &page_lines {
        let Some(twin) = made_lines.iter().find(|twin| twin.key == line.key) else {
            found.push(only_in(name, "the page", line));
            continue;
        };
        for ((column, old), (_, new)) in std::iter::zip(&line.cells, &twin.cells) {
            if old != new {
                found.push(format!(
                    "{name}, {}, {column}: the page has \"{old}\", the code has \"{new}\"",
                    line.key
                ));
            }
        }
    }
    for line in &made_lines {
        if !page_lines.iter().any(|twin| twin.key == line.key) {
            found.push(only_in(name, "the code", line));
        }
    }
    if found.is_empty() && page != made {
        found.push(format!(
            "{name}: the order of the lines or the spacing differs"
        ));
    }
    found
}

fn only_in(name: &str, side: &str, line: &Line<'_>) -> String {
    let row = if line.cells.is_empty() {
        String::new()
    } else {
        format!(", {}", line.key)
    };
    format!("{name}{row}: only {side} has \"{}\"", line.text)
}

fn report(found: &[String]) -> String {
    format!(
        "Differences between the wiki pages and the code: {}\n- {}\n\
         Write the pages again: UPDATE_WIKI=1 cargo nextest run --locked -p tessera-app \
         --test cli -E 'test(wiki_reference_pages_match_the_code)'",
        found.len(),
        found.join("\n- ")
    )
}

#[test]
fn every_command_and_option_has_a_description() {
    let grammar = CliArgs::command();
    let described = |table: &'static [(&str, &str)]| {
        for (id, text) in table {
            assert!(!text.trim().is_empty(), "{id} has no description");
        }
        let ids: BTreeSet<String> = table.iter().map(|(id, _)| (*id).to_owned()).collect();
        assert_eq!(ids.len(), table.len(), "a row is there twice");
        ids
    };
    assert_eq!(
        described(COMMAND_HELP),
        command_usages(&grammar)
            .into_iter()
            .map(|usage| usage.command)
            .collect::<BTreeSet<_>>(),
        "the rows of COMMAND_HELP are the commands of the grammar"
    );
    assert_eq!(
        described(OPTION_HELP),
        grammar
            .get_arguments()
            .filter(|option| !option.is_hide_set())
            .map(|option| option.get_id().to_string())
            .collect::<BTreeSet<_>>(),
        "the rows of OPTION_HELP are the general options of the grammar"
    );
}

/// The folder of the pages. The runtime directory first: a test binary replayed from an
/// archive on another host must read the guest checkout, not the build host path.
fn pages_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    Path::new(&manifest).join("data/wiki-reference")
}

#[test]
fn wiki_reference_pages_match_the_code() {
    let dir = pages_dir();
    let mut found = Vec::new();
    for (name, made) in pages() {
        let path = dir.join(name);
        if std::env::var_os("UPDATE_WIKI").is_some() {
            std::fs::create_dir_all(&dir).expect("create the folder of the pages");
            std::fs::write(&path, &made).expect("write the page");
        }
        match std::fs::read_to_string(&path) {
            Ok(page) => found.extend(differences(name, &page, &made)),
            Err(error) => found.push(format!("{}: {error}", path.display())),
        }
    }
    assert!(found.is_empty(), "{}", report(&found));
}

#[test]
fn every_difference_is_named() {
    let page = "# T\n\n| Setting | Default |\n|---|---|\n| `a` | `1` |\n| `old` | `x\\|y` |\n| `c` | `3` |\n";
    let made =
        "# T\n\n| Setting | Default |\n|---|---|\n| `a` | `2` |\n| `c` | `3` |\n| `new` | `4` |\n";
    assert_eq!(differences("p.md", page, page), Vec::<String>::new());
    let found = differences("p.md", page, made);
    assert_eq!(
        report(&found),
        "Differences between the wiki pages and the code: 3\n\
         - p.md, `a`, Default: the page has \"`1`\", the code has \"`2`\"\n\
         - p.md, `old`: only the page has \"| `old` | `x\\|y` |\"\n\
         - p.md, `new`: only the code has \"| `new` | `4` |\"\n\
         Write the pages again: UPDATE_WIKI=1 cargo nextest run --locked -p tessera-app \
         --test cli -E 'test(wiki_reference_pages_match_the_code)'"
    );
    let moved = "# T\n\n| Setting | Default |\n|---|---|\n| `c` | `3` |\n| `a` | `1` |\n| `old` | `x\\|y` |\n";
    assert_eq!(
        differences("p.md", page, moved),
        ["p.md: the order of the lines or the spacing differs"]
    );
}
