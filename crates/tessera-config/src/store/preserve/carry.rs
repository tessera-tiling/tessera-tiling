// SPDX-License-Identifier: GPL-3.0-or-later
//! Carrying a canonical rendering over the text on disk.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::str::FromStr;

use yaml_edit::YamlFile;

use super::aliases::repair_aliases;
use super::edit::{Lists, edit};
use super::lists::{align, with_list_of};
use crate::codec::{decode_config, encode_config, holds_retired_spelling, parse_raw};
use crate::error::serialization_error;
use crate::schema::is_known_key;
use crate::{AppConfig, ConfigError, RawValue};

/// Returns `existing`, the text on disk, edited to say what `encoded`, the
/// canonical rendering of the configuration being saved, says.
///
/// An entry is rewritten only when its value changed. A key Tessera decodes is
/// compared by what the file means, not how it is spelled: `12.0` is the pixel
/// count `12`, and an out-of-range value reads as its fallback, so neither is
/// a change. A key the file lacks stays absent while the configuration holds
/// its default, as an unset preference does; a key the file has is written
/// whenever its value differs, even back to the default. Nothing is written
/// unless the result decodes to the same configuration as `encoded`: the edit
/// either means what a full rewrite would, or the save fails and the file is
/// left as it is.
pub(crate) fn carry_over(
    path: &Path,
    existing: &str,
    encoded: &str,
    floating_source: Option<&str>,
) -> Result<String, ConfigError> {
    let restored =
        floating_source.and_then(|source| restored_floating(path, existing, encoded, source));
    let existing = restored.as_deref().unwrap_or(existing);
    let mut held = parse_raw(existing, path)?;
    let meaning = parse_raw(
        &encode_config(path, &decode_config(existing, path)?.0)?,
        path,
    )?;
    for (key, value) in &mut held {
        // A retired spelling means what its replacement means, yet the save
        // must still write the replacement over it.
        if is_known_key(key)
            && !holds_retired_spelling(key, value)
            && let Some(canonical) = meaning.get(key)
        {
            value.clone_from(canonical);
        }
    }
    let wanted = parse_raw(encoded, path)?;
    let defaults = parse_raw(&encode_config(path, &AppConfig::default())?, path)?;

    let expected = decode_config(encoded, path)?.0;
    // An edit of the lists entry by entry keeps the comments inside them. A list it cannot place
    // is written whole below, as a list on one line is.
    if let Ok(Ok(edited)) = catch_unwind(AssertUnwindSafe(|| {
        let (aligned, now) = align(existing, &held, &wanted);
        edit(&aligned, encoded, &now, &wanted, &defaults, Lists::ByEntry)
    })) && let Ok((actual, _)) = decode_config(&edited, path)
        && actual == expected
    {
        return Ok(edited);
    }

    // `yaml-edit` is young: a panic on an unusual file must fail the save, not
    // take the daemon down with it.
    let edited = catch_unwind(AssertUnwindSafe(|| {
        
        edit(existing, encoded, &held, &wanted, &defaults, Lists::Whole)
            .and_then(|text| profile_comments(existing, text, &held, &wanted))
    }))
    .map_err(|_| ConfigError::NotEditableInPlace)??;

    if let Ok((actual, _)) = decode_config(&edited, path)
        && actual == expected
    {
        return Ok(edited);
    }

    // The edit changed the meaning of an alias: the alias is written out as
    // the literal it had, so the value the user wrote stays.
    if let Some(repaired) = repair_aliases(path, &edited, encoded, &wanted)?
        && let Ok((actual, _)) = decode_config(&repaired, path)
        && actual == expected
    {
        return Ok(repaired);
    }

    Err(ConfigError::NotEditableInPlace)
}

/// `existing` with the rules of `source` in the lines `source` has them in, when they are the wanted
/// ones: the undo of a removed rule brings the comments of the list back too.
fn restored_floating(path: &Path, existing: &str, encoded: &str, source: &str) -> Option<String> {
    let rules = |text: &str| {
        let (config, _) = decode_config(text, path).ok()?;
        parse_raw(&encode_config(path, &config).ok()?, path)
            .ok()?
            .remove("floating")
    };
    if rules(source)? != rules(encoded)? {
        return None;
    }
    let text = catch_unwind(|| with_list_of(existing, source, "floating")).ok()??;
    (rules(&text) == rules(source)).then_some(text)
}

/// Reuses each unchanged floating entry's original syntax, including inline
/// titles and unknown fields. Matching consumes entries once, so duplicates
/// retain their own spelling. Unaddressable source lists keep the encoded values.
pub(crate) fn with_floating_source(
    path: &Path,
    encoded: &str,
    original: &str,
) -> Result<String, ConfigError> {
    let wanted = parse_raw(encoded, path)?;
    let held = parse_raw(
        &encode_config(path, &decode_config(original, path)?.0)?,
        path,
    )?;
    let (Some(RawValue::Sequence(wanted)), Some(RawValue::Sequence(held))) =
        (wanted.get("floating"), held.get("floating"))
    else {
        return Ok(encoded.to_owned());
    };
    catch_unwind(AssertUnwindSafe(|| {
        let target = YamlFile::from_str(encoded).map_err(serialization_error)?;
        let source = YamlFile::from_str(original).map_err(serialization_error)?;
        let target_map = target
            .document()
            .and_then(|doc| doc.as_mapping())
            .ok_or(ConfigError::NotEditableInPlace)?;
        let source_map = source
            .document()
            .and_then(|doc| doc.as_mapping())
            .ok_or(ConfigError::NotEditableInPlace)?;
        let Some(source_list) = source_map.get_sequence("floating") else {
            return Ok(encoded.to_owned());
        };
        if wanted == held {
            target_map.set("floating", &source_list);
        } else {
            let target_list = target_map
                .get_sequence("floating")
                .ok_or(ConfigError::NotEditableInPlace)?;
            let mut used = vec![false; held.len()];
            for (output, value) in wanted.iter().enumerate() {
                if let Some(index) = held
                    .iter()
                    .enumerate()
                    .position(|(index, candidate)| !used[index] && candidate == value)
                {
                    used[index] = true;
                    let node = source_list
                        .get(index)
                        .ok_or(ConfigError::NotEditableInPlace)?;
                    if !target_list.set(output, &node) {
                        return Err(ConfigError::NotEditableInPlace);
                    }
                }
            }
        }
        Ok(target.to_string())
    }))
    .map_err(|_| ConfigError::NotEditableInPlace)?
}

/// Preserve comments lost by replacing a sequence. Attach them to the same
/// named entry (or the same position for a rename). Use syntax tokens so
/// strings and block scalars containing '#' are never turned into comments.
fn profile_comments(
    original: &str,
    mut edited: String,
    held: &super::Entries,
    wanted: &super::Entries,
) -> Result<String, ConfigError> {
    let key = crate::PROFILES_KEY;
    if held.get(key) == wanted.get(key) {
        return Ok(edited);
    }
    let Some(RawValue::Sequence(old)) = held.get(key) else {
        return Ok(edited);
    };
    let source = YamlFile::from_str(original).map_err(serialization_error)?;
    let target = YamlFile::from_str(&edited).map_err(serialization_error)?;
    let list = |doc: &YamlFile| doc.document()?.as_mapping()?.get_sequence(key);
    let Some(before) = list(&source) else {
        return Err(ConfigError::NotEditableInPlace);
    };
    let after = list(&target);
    let new = match wanted.get(key) {
        Some(RawValue::Sequence(rows)) => rows.as_slice(),
        _ => &[],
    };
    let name = |row: &RawValue| match row {
        RawValue::Mapping(m) => m.get("name").cloned(),
        _ => None,
    };
    let mut kept: Vec<_> = target.comments().map(|c| c.text().to_owned()).collect();
    let mut inserts = std::collections::BTreeMap::<usize, String>::new();
    for c in source.comments() {
        if let Some(pos) = kept.iter().position(|s| s == c.text()) {
            kept.remove(pos);
            continue;
        }
        let offset = u32::from(c.text_range().start());
        let index = (0..old.len()).rev().find(|&i| {
            before
                .get(i)
                .is_some_and(|n| n.byte_range().start <= offset)
        });
        let row = index.and_then(|i| {
            let j = new
                .iter()
                .position(|v| v == &old[i])
                .or_else(|| new.iter().position(|v| name(v) == name(&old[i])))
                .unwrap_or(i);
            after.as_ref()?.get(j)
        });
        let start = row.map_or(edited.len(), |n| n.byte_range().start as usize);
        let line = edited[..start].rfind('\n').map_or(0, |i| i + 1);
        let indent = edited[line..start]
            .chars()
            .take_while(|c| *c == ' ')
            .count();
        let entry = inserts.entry(line).or_default();
        entry.push_str(&" ".repeat(indent));
        entry.push_str(c.text());
        entry.push_str(if original.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        });
    }
    for (at, text) in inserts.into_iter().rev() {
        edited.insert_str(at, &text);
    }
    Ok(edited)
}
