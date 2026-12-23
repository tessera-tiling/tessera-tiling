// SPDX-License-Identifier: GPL-3.0-or-later
//! Moving the rows of the profile list as text, each with the comments that belong to it.

use std::ops::Range;
use std::str::FromStr;

use yaml_edit::YamlFile;

use super::Entries;
use super::edit::patch;
use crate::{PROFILES_KEY, RawValue};

/// The rows of a block list as text. A row holds the comments above it and everything indented
/// deeper than its dash.
struct Rows<'a> {
    /// The bytes of the document that the rows fill.
    span: Range<usize>,
    /// The column of the dashes.
    indent: usize,
    texts: Vec<&'a str>,
}

/// `existing` with the rows of the profile list in the order and with the values of `wanted`.
/// `None` when the list has no such rows to move: the caller then writes the whole list.
pub(super) fn carry_rows(
    existing: &str,
    encoded: &str,
    held: &Entries,
    wanted: &Entries,
) -> Option<String> {
    let (Some(RawValue::Sequence(old)), Some(RawValue::Sequence(new))) =
        (held.get(PROFILES_KEY), wanted.get(PROFILES_KEY))
    else {
        return None;
    };
    if old == new || old.is_empty() || new.is_empty() {
        return None;
    }
    let before = rows(existing, old.len())?;
    let canonical = rows(encoded, new.len())?;
    let eol = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut list = String::new();
    for ((from, row), text) in origins(old, new).into_iter().zip(new).zip(&canonical.texts) {
        let mut written = match from {
            None => shifted(text, canonical.indent, before.indent).replace('\n', eol),
            Some(i) if old[i] == *row => before.texts[i].to_owned(),
            Some(i) => patched(before.texts[i], text, &old[i], row)?,
        };
        if !written.ends_with('\n') {
            written.push_str(eol);
        }
        list.push_str(&written);
    }
    let Range { start, end } = before.span;
    Some(format!("{}{list}{}", &existing[..start], &existing[end..]))
}

/// The old row each new one comes from: the equal one, else the one of the same name, else, when
/// no row came or went, the one that is left (a rename).
fn origins(old: &[RawValue], new: &[RawValue]) -> Vec<Option<usize>> {
    let name = |row: &RawValue| match row {
        RawValue::Mapping(fields) => fields.get("name").cloned(),
        _ => None,
    };
    let mut from = vec![None; new.len()];
    let mut free = vec![true; old.len()];
    let mut take = |same: &dyn Fn(&RawValue, &RawValue) -> bool| {
        for (slot, row) in from.iter_mut().zip(new) {
            if slot.is_none()
                && let Some(i) = (0..old.len()).find(|&i| free[i] && same(&old[i], row))
            {
                free[i] = false;
                *slot = Some(i);
            }
        }
    };
    take(&|a, b| a == b);
    take(&|a, b| name(a).is_some() && name(a) == name(b));
    if old.len() == new.len() {
        take(&|_, _| true);
    }
    from
}

/// The rows of the profile list of `text`, which holds `count` of them.
fn rows(text: &str, count: usize) -> Option<Rows<'_>> {
    let file = YamlFile::from_str(text).ok()?;
    let list = file.document()?.as_mapping()?.get_sequence(PROFILES_KEY)?;
    let mut dashes = Vec::with_capacity(count);
    for i in 0..count {
        let at = list.get(i)?.byte_range().start as usize;
        dashes.push(text[..at].rfind('\n').map_or(0, |line| line + 1));
    }
    let indent = indent_of(&text[dashes[0]..]);
    let in_block = dashes.windows(2).all(|pair| pair[0] < pair[1])
        && dashes
            .iter()
            .all(|&at| text[at..].trim_start_matches(' ').starts_with("- "));
    if !in_block {
        return None;
    }
    // A blank line, or a comment no deeper than the dash, stands above the next row.
    let above = |line: &str| {
        let line_text = line.trim();
        line_text.is_empty() || (line_text.starts_with('#') && indent_of(line) <= indent)
    };
    let mut ends = Vec::with_capacity(count);
    for (i, &start) in dashes.iter().enumerate() {
        let (mut at, mut end) = (start, start);
        for line in text[start..].split_inclusive('\n') {
            let next = dashes.get(i + 1) == Some(&at);
            let outside = at > start && !above(line) && indent_of(line) <= indent;
            if next || outside {
                break;
            }
            at += line.len();
            if !above(line) {
                end = at;
            }
        }
        ends.push(end);
    }
    let first = text[..dashes[0]]
        .split_inclusive('\n')
        .rev()
        .take_while(|line| above(line))
        .map(str::len)
        .sum::<usize>();
    let mut start = dashes[0] - first;
    let span = start..*ends.last()?;
    let texts = ends
        .into_iter()
        .map(|end| &text[std::mem::replace(&mut start, end)..end])
        .collect();
    Some(Rows {
        span,
        indent,
        texts,
    })
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `text` with its lines moved from the column `from` to the column `to`.
fn shifted(text: &str, from: usize, to: usize) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let kept = &line[from.min(indent_of(line))..];
            if kept.trim().is_empty() {
                kept.to_owned()
            } else {
                format!("{}{kept}", " ".repeat(to))
            }
        })
        .collect()
}

/// The row `text`, which says `held`, edited to say `wanted`, with the spelling of `source`.
fn patched(text: &str, source: &str, held: &RawValue, wanted: &RawValue) -> Option<String> {
    let (RawValue::Mapping(held), RawValue::Mapping(wanted)) = (held, wanted) else {
        return None;
    };
    let head = format!("{PROFILES_KEY}:\n");
    let parse = |row: &str| YamlFile::from_str(&format!("{head}{row}")).ok();
    let row_of = |file: &YamlFile| {
        let list = file.document()?.as_mapping()?.get_sequence(PROFILES_KEY)?;
        list.get(0)?.as_mapping().cloned()
    };
    let (target, source) = (parse(text)?, parse(source)?);
    if !patch(
        &row_of(&target)?,
        &row_of(&source)?,
        held,
        wanted,
        &Entries::new(),
    ) {
        return None;
    }
    Some(target.to_string().strip_prefix(&head)?.to_owned())
}
