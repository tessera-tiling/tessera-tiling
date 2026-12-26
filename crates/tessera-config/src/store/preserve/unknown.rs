// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeping the fields that no profile has when a save takes them out of a profile. A person wrote
//! them, perhaps with a typing error, so none may vanish: each one becomes a comment.

use std::ops::Range;
use std::str::FromStr;

use yaml_edit::{Mapping, YamlFile};

use super::Entries;
use super::find::key_text;
use super::lists::lines_of;
use crate::{PROFILES_KEY, RawValue, UnknownField, take_unknown};

/// The unknown fields that `wanted` leaves out, with the position of their profile.
pub(super) fn dropped_fields(held: &Entries, wanted: &Entries) -> Vec<(usize, UnknownField)> {
    let (Some(RawValue::Sequence(held)), Some(RawValue::Sequence(wanted))) =
        (held.get(PROFILES_KEY), wanted.get(PROFILES_KEY))
    else {
        return Vec::new();
    };
    if held.len() != wanted.len() {
        return Vec::new();
    }
    let unknown = |entry: &RawValue| {
        serde_json::to_value(entry)
            .map(|mut entry| take_unknown(&mut entry))
            .unwrap_or_default()
    };
    let mut dropped = Vec::new();
    for (at, (have, want)) in held.iter().zip(wanted).enumerate() {
        if have != want {
            let kept = unknown(want);
            let gone = unknown(have).into_iter();
            dropped.extend(
                gone.filter(|field| !kept.contains(field))
                    .map(|field| (at, field)),
            );
        }
    }
    dropped
}

/// `text` with each of the `dropped` fields as a comment, what the text then holds, and the lines
/// of the comments. With `in_place` a field with lines of its own stays where it is, and only gets
/// comment signs; else the comment stands above the profile. `None` when it has no place there.
pub(super) fn commented(
    mut text: String,
    mut held: Entries,
    dropped: &[(usize, UnknownField)],
    in_place: bool,
) -> Option<(String, Entries, Vec<String>)> {
    let mut notes = Vec::new();
    if dropped.is_empty() {
        return Some((text, held, notes));
    }
    let root = YamlFile::from_str(&text).ok()?.document()?.as_mapping()?;
    let list = root
        .get_sequence(PROFILES_KEY)
        .filter(|list| !list.is_flow_style())?;
    let entries = lines_of(&list, &text)?;
    let break_ = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut inserts: Vec<(usize, String)> = Vec::new();
    for (at, field) in dropped {
        let entry = list.get(*at)?;
        let own = entry
            .as_mapping()
            .and_then(|entry| own_lines(entry, &text, &field.path));
        if in_place
            && let Some((lines, column)) = &own
            && text[lines.start..][..*column].trim().is_empty()
        {
            let mut start = lines.start;
            for line in text[lines.clone()].split_inclusive('\n') {
                let depth = line.len() - line.trim_start_matches(' ').len();
                if depth >= *column && !line.trim().is_empty() {
                    inserts.push((start + column, "# ".to_owned()));
                    notes.push(format!("# {}", line[*column..].trim_end()));
                }
                start += line.len();
            }
            forget(&mut held, *at, &field.path);
            continue;
        }
        let dash = entries.get(*at)?.dash;
        let indent = &text[dash..][..text[dash..].find('-')?];
        let block = own.map_or_else(
            || field.yaml(),
            |(lines, column)| with_parents(&text[lines], column, &field.path),
        );
        for line in block.lines() {
            let note = format!("# {line}").trim_end().to_owned();
            inserts.push((dash, format!("{indent}{note}{break_}")));
            notes.push(note);
        }
    }
    inserts.sort_by_key(|(at, _)| *at);
    for (at, insert) in inserts.iter().rev() {
        text.insert_str(*at, insert);
    }
    Some((text, held, notes))
}

/// The whole lines of the field at `path` of a profile, and the column of its name. `None` when it
/// shares its line with a map on one line.
fn own_lines(entry: &Mapping, text: &str, path: &[String]) -> Option<(Range<usize>, usize)> {
    let (name, parents) = path.split_last()?;
    let mut map = entry.clone();
    for parent in parents {
        map = map.get_mapping(parent.as_str())?;
    }
    if map.is_flow_style() {
        return None;
    }
    let key = map
        .entries()
        .find(|entry| key_text(entry).as_ref() == Some(name))?
        .key_node()?
        .byte_range()
        .start as usize;
    let start = text[..key].rfind('\n').map_or(0, |line| line + 1);
    let column = key - start;
    if !text[start..key]
        .chars()
        .all(|sign| matches!(sign, ' ' | '-'))
    {
        return None;
    }
    let (mut read, mut end) = (start, start);
    for line in text[start..].split_inclusive('\n') {
        let first = read == start;
        read += line.len();
        let own = line.trim_start_matches(' ');
        let depth = line.len() - own.len();
        let own = own.trim_end();
        // A list, or the end of one in brackets, can stand as deep as the name of its field.
        let item =
            depth == column && (own == "-" || own.starts_with("- ") || own.starts_with([']', '}']));
        if own.is_empty() {
            continue;
        }
        if first || depth > column || item {
            end = read;
        } else if !own.starts_with('#') {
            break;
        }
    }
    Some((start..end, column))
}

/// The `lines` of a field without its depth, below the names of the maps that hold it.
fn with_parents(lines: &str, column: usize, path: &[String]) -> String {
    let parents = &path[..path.len().saturating_sub(1)];
    let mut block: String = parents
        .iter()
        .enumerate()
        .map(|(depth, name)| format!("{}{name}:\n", "  ".repeat(depth)))
        .collect();
    let indent = "  ".repeat(parents.len());
    for (at, line) in lines.lines().enumerate() {
        let depth = line.len() - line.trim_start_matches(' ').len();
        let own = &line[if at == 0 { column } else { depth.min(column) }..];
        block += &format!("{indent}{own}\n");
    }
    block
}

fn forget(held: &mut Entries, at: usize, path: &[String]) {
    let Some(RawValue::Sequence(profiles)) = held.get_mut(PROFILES_KEY) else {
        return;
    };
    let Some((name, parents)) = path.split_last() else {
        return;
    };
    let map = parents
        .iter()
        .try_fold(&mut profiles[at], |value, parent| match value {
            RawValue::Mapping(fields) => fields.get_mut(parent),
            _ => None,
        });
    if let Some(RawValue::Mapping(fields)) = map {
        fields.remove(name);
    }
}
