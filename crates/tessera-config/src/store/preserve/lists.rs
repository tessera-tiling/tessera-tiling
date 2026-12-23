// SPDX-License-Identifier: GPL-3.0-or-later
//! Bringing the entries of a list to the places a save wants them in.
//!
//! The lines of an entry move as they are, with the comment lines right above them, so each entry
//! can then be edited in place. The comment above a removed entry stays, as it does in a mapping.

use std::str::FromStr;

use yaml_edit::{Mapping, Sequence, YamlFile};

use super::Entries;
use crate::RawValue;

/// More lists than a file has in the wrong order; past it the lists that are left are written whole.
const MAX_LISTS: usize = 64;

/// `existing` with the entries of each list where `wanted` has them, and what the text then holds.
/// A new entry is a null that waits for its value.
pub(super) fn align(existing: &str, held: &Entries, wanted: &Entries) -> (String, Entries) {
    let (mut text, mut held) = (existing.to_owned(), held.clone());
    for _ in 0..MAX_LISTS {
        let root = YamlFile::from_str(&text)
            .ok()
            .and_then(|file| file.document())
            .and_then(|document| document.as_mapping());
        match root.and_then(|root| in_mapping(&root, &text, &mut held, wanted)) {
            Some(next) => text = next,
            None => break,
        }
    }
    (text, held)
}

/// The fields that no profile has and that `wanted` leaves out, as comment lines with the position
/// of their profile. A person wrote them, perhaps with a typing error, so none may vanish.
pub(super) fn dropped_fields(held: &Entries, wanted: &Entries) -> Vec<(usize, String)> {
    let (Some(RawValue::Sequence(held)), Some(RawValue::Sequence(wanted))) = (
        held.get(crate::PROFILES_KEY),
        wanted.get(crate::PROFILES_KEY),
    ) else {
        return Vec::new();
    };
    if held.len() != wanted.len() {
        return Vec::new();
    }
    let unknown = |entry: &RawValue| {
        serde_json::to_value(entry)
            .map(|mut entry| crate::take_unknown(&mut entry))
            .unwrap_or_default()
    };
    let mut dropped = Vec::new();
    for (at, (have, want)) in held.iter().zip(wanted).enumerate() {
        if have != want {
            let kept = unknown(want);
            let gone = unknown(have)
                .into_iter()
                .filter(|field| !kept.contains(field));
            for field in gone {
                let lines = crate::profile_yaml(&field);
                dropped.extend(lines.lines().map(|line| (at, format!("# {line}"))));
            }
        }
    }
    dropped
}

/// `text` with each of `notes` right above its profile. `None` when a profile does not have whole
/// lines of its own.
pub(super) fn with_notes(text: String, notes: &[(usize, String)]) -> Option<String> {
    if notes.is_empty() {
        return Some(text);
    }
    let root = YamlFile::from_str(&text).ok()?.document()?.as_mapping()?;
    let list = root
        .get_sequence(crate::PROFILES_KEY)
        .filter(|list| !list.is_flow_style())?;
    let entries = lines_of(&list, &text)?;
    let break_ = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text.clone();
    for (at, note) in notes.iter().rev() {
        let dash = entries.get(*at)?.dash;
        let line = &text[dash..];
        let indent = &line[..line.find('-')?];
        out.insert_str(dash, &format!("{indent}{note}{break_}"));
    }
    Some(out)
}

/// `text` with the lines of the list `key` as `source` has them.
pub(super) fn with_list_of(text: &str, source: &str, key: &str) -> Option<String> {
    let lines = |text: &str| {
        let root = YamlFile::from_str(text).ok()?.document()?.as_mapping()?;
        let list = root
            .get_sequence(key)
            .filter(|list| !list.is_flow_style())?;
        let entries = lines_of(&list, text)?;
        let last = entries.last()?;
        Some((
            entries.first()?.comments.start..last.end,
            last.comments.clone(),
        ))
    };
    let ((old, _), (new, last)) = (lines(text)?, lines(source)?);
    // The comments of a last rule that was removed stand below the list: they come back with it.
    let below = &text[old.end..];
    let below = below.strip_prefix(&source[last]).unwrap_or(below);
    Some([&text[..old.start], &source[new], below].concat())
}

fn in_mapping(
    target: &Mapping,
    text: &str,
    held: &mut Entries,
    wanted: &Entries,
) -> Option<String> {
    held.iter_mut().find_map(|(key, have)| {
        let want = wanted.get(key)?;
        if have == want {
            return None;
        }
        match (have, want) {
            (RawValue::Mapping(have), RawValue::Mapping(want)) => {
                in_mapping(&target.get_mapping(key.as_str())?, text, have, want)
            }
            (RawValue::Sequence(have), RawValue::Sequence(want)) => {
                in_list(&target.get_sequence(key.as_str())?, text, have, want)
            }
            _ => None,
        }
    })
}

fn in_list(
    target: &Sequence,
    text: &str,
    held: &mut Vec<RawValue>,
    wanted: &[RawValue],
) -> Option<String> {
    if target.is_flow_style() || target.len() != held.len() {
        return None;
    }
    if wanted.is_empty() {
        let next = emptied(target, text)?;
        held.clear();
        return Some(next);
    }
    let order = pair(held, wanted);
    if order.len() == held.len() && order.iter().enumerate().all(|(at, from)| *from == Some(at)) {
        return held
            .iter_mut()
            .zip(wanted)
            .enumerate()
            .find_map(|(at, pair)| match pair {
                (RawValue::Mapping(have), RawValue::Mapping(want)) if have != want => {
                    in_mapping(target.get(at)?.as_mapping()?, text, have, want)
                }
                _ => None,
            });
    }
    let next = rearranged(target, text, &order)?;
    *held = order
        .iter()
        .map(|from| from.map_or(RawValue::Null, |from| held[from].clone()))
        .collect();
    Some(next)
}

/// For each wanted entry the held one it comes from: the same value first, then the same name, then
/// the one most like it. With as many entries as before, an entry like no other is an edit in its
/// place.
fn pair(held: &[RawValue], wanted: &[RawValue]) -> Vec<Option<usize>> {
    let mut free = vec![true; held.len()];
    let mut order: Vec<Option<usize>> = wanted
        .iter()
        .enumerate()
        .map(|(at, want)| {
            let same = |from: &usize| free[*from] && held[*from] == *want;
            let from = Some(at)
                .filter(|at| *at < held.len() && same(at))
                .or_else(|| (0..held.len()).find(same))?;
            free[from] = false;
            Some(from)
        })
        .collect();
    // Before the likeness: a new profile can share its priority with the old place of another one.
    // Two rules can have one name, for windows with different titles.
    for (at, want) in wanted.iter().enumerate() {
        if order[at].is_none()
            && let Some(called) = name(want)
            && let Some(from) = (0..held.len())
                .filter(|from| free[*from] && name(&held[*from]) == Some(called))
                .max_by_key(|from| {
                    let like = likeness(&held[*from], want);
                    (like, *from == at, std::cmp::Reverse(*from))
                })
        {
            free[from] = false;
            order[at] = Some(from);
        }
    }
    let in_place = held.len() == wanted.len();
    for (at, want) in wanted.iter().enumerate() {
        if order[at].is_some() {
            continue;
        }
        let best = (0..held.len())
            .filter(|from| free[*from])
            .map(|from| {
                let stays = from == at && (in_place || held[from] == RawValue::Null);
                (likeness(&held[from], want), stays, from)
            })
            .filter(|(like, stays, _)| *like > 0 || *stays)
            .max_by_key(|(like, stays, from)| (*like, *stays, std::cmp::Reverse(*from)));
        if let Some((_, _, from)) = best {
            free[from] = false;
            order[at] = Some(from);
        }
    }
    order
}

/// What an entry is called: a rule by its `id`, or by the one word it is, a profile by its `name`.
fn name(entry: &RawValue) -> Option<&str> {
    let called = match entry {
        RawValue::Mapping(fields) => fields.get("id").or_else(|| fields.get("name"))?,
        word => word,
    };
    match called {
        RawValue::String(name) => Some(name),
        _ => None,
    }
}

/// How many fields two entries have in common.
fn likeness(one: &RawValue, other: &RawValue) -> usize {
    match (one, other) {
        (RawValue::Mapping(one), RawValue::Mapping(other)) => one
            .iter()
            .filter(|(key, value)| other.get(*key) == Some(value))
            .count(),
        _ => 0,
    }
}

/// The lines of one entry of a list: the comments above it, then its own.
struct Lines {
    comments: std::ops::Range<usize>,
    dash: usize,
    end: usize,
}

/// `text` with the entries of `list` in `order`. `None` when an entry does not have whole lines of
/// its own.
fn rearranged(list: &Sequence, text: &str, order: &[Option<usize>]) -> Option<String> {
    let entries = lines_of(list, text)?;
    let (first, last) = (entries.first()?, entries.last()?);
    let break_ = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let whole = |part: &str| match part {
        "" => String::new(),
        part if part.ends_with('\n') => part.to_owned(),
        part => format!("{part}{break_}"),
    };
    let mut left_behind = String::new();
    let mut parts = Vec::with_capacity(entries.len());
    for (from, entry) in entries.iter().enumerate() {
        let comments = whole(&text[entry.comments.clone()]);
        if order.contains(&Some(from)) {
            let own = whole(&text[entry.dash..entry.end]);
            parts.push(std::mem::take(&mut left_behind) + &comments + &own);
        } else {
            left_behind += &comments;
            parts.push(String::new());
        }
    }
    let line = &text[first.dash..];
    let indent = &line[..line.find('-')?];
    let mut out = text[..first.comments.start].to_owned();
    for from in order {
        match from {
            Some(from) => out += &parts[*from],
            None => out += &format!("{indent}- null{break_}"),
        }
    }
    Some(out + &left_behind + &text[last.end..])
}

/// `text` with no entry left in `list`, and the comments that stood above them below its key.
fn emptied(list: &Sequence, text: &str) -> Option<String> {
    let entries = lines_of(list, text)?;
    let above = &text[..entries.first()?.comments.start];
    let key = above.trim_end_matches(['\r', '\n']);
    let comments: String = entries
        .iter()
        .map(|entry| &text[entry.comments.clone()])
        .collect();
    let below = &text[entries.last()?.end..];
    key.ends_with(':')
        .then(|| [key, " []", &above[key.len()..], &comments, below].concat())
}

fn lines_of(list: &Sequence, text: &str) -> Option<Vec<Lines>> {
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |line| line + 1);
    let starts_with = |at: usize, sign: char| text[at..].trim_start_matches(' ').starts_with(sign);
    let mut entries: Vec<Lines> = Vec::new();
    let mut column = None;
    for at in 0..list.len() {
        let range = list.get(at)?.byte_range();
        let mut dash = line_start(range.start as usize);
        while !starts_with(dash, '-') {
            dash = line_start(dash.checked_sub(1)?);
        }
        if *column.get_or_insert(text[dash..].find('-')?) != text[dash..].find('-')? {
            return None;
        }
        // What stands between two entries belongs to the second one. Above the first one only the
        // comment lines right over it do: the others speak of the list.
        let mut above = dash;
        match entries.last() {
            Some(before) if before.end > dash => return None,
            Some(before) => above = before.end,
            None => {
                while above > 0 && starts_with(line_start(above - 1), '#') {
                    above = line_start(above - 1);
                }
            }
        }
        // The node can hold the lines after the entry: those are blank, or comments that do not
        // stand deeper than its dash. A deeper one can be a line of a text block.
        let column = text[dash..].find('-')?;
        let deeper = |line: &str| line.len() - line.trim_start().len() > column;
        let own = &text[range.start as usize..range.end as usize];
        let mut end = range.start as usize;
        let mut read = end;
        for line in own.split_inclusive('\n') {
            read += line.len();
            if !line.trim().is_empty() && (!line.trim_start().starts_with('#') || deeper(line)) {
                end = read;
            }
        }
        if !text[..end].ends_with('\n') {
            end += text[end..]
                .find('\n')
                .map_or(text.len() - end, |line| line + 1);
        }
        entries.push(Lines {
            comments: above..dash,
            dash,
            end,
        });
    }
    Some(entries)
}
