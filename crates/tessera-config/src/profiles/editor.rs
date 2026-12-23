// SPDX-License-Identifier: GPL-3.0-or-later
//! Edits address the source entry, including when names are duplicated.
use super::*;

/// A page edit. Save and delete use file indices. Moves use ranks among valid profiles.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ProfileEdit {
    Save { index: Option<usize>, fields: Value },
    Delete { index: usize },
    Move { from: usize, to: usize },
}

/// Read-only presentation of profile values in the file format.
#[must_use]
pub fn profile_yaml(value: &Value) -> String {
    serde_saphyr::to_string(value).unwrap_or_else(|_| value.to_string())
}

// Only a leaf exposed by the editor may be removed. In particular the
// outputs map also holds count bounds and connected-any.
fn patch(target: &mut Value, fields: &Value, path: &str) -> Result<(), ProfileError> {
    let bad = ProfileError::Malformed("profile");
    let changes = fields.as_object().ok_or(bad)?;
    if target.is_null() {
        *target = serde_json::json!({});
    }
    let map = target
        .as_object_mut()
        .ok_or(ProfileError::Malformed("profile"))?;
    for (key, value) in changes {
        match (path, key.as_str()) {
            ("", "when" | "set") | ("when", "outputs") => {
                let inner = map.entry(key.clone()).or_insert(Value::Null);
                patch(inner, value, key)?;
                if inner.as_object().is_some_and(Map::is_empty) {
                    map.remove(key);
                }
            }
            ("", "name")
            | ("outputs", "connected-all")
            | ("when", "network" | "time" | "focused-app")
            | (
                "set",
                "window-margin-size"
                | "output-layouts"
                | "screen-padding-top"
                | "screen-padding-left"
                | "screen-padding-right"
                | "screen-padding-bottom",
            ) => {
                if value.is_null() {
                    map.remove(key);
                } else {
                    map.insert(key.clone(), value.clone());
                }
            }
            _ => return Err(ProfileError::UnknownField(key.clone())),
        }
    }
    Ok(())
}

/// A field that no profile has.
#[derive(Clone, Debug, PartialEq)]
pub struct UnknownField {
    /// The names of the maps that hold it, then its own.
    pub path: Vec<String>,
    pub value: Value,
}

impl UnknownField {
    /// The field inside the maps that hold it, in the file format.
    #[must_use]
    pub fn yaml(&self) -> String {
        let field = self.path.iter().rev().fold(
            self.value.clone(),
            |inner, name| serde_json::json!({ (name.as_str()): inner }),
        );
        profile_yaml(&field)
    }
}

/// Takes the fields that keep `entry` from being a profile out of it. An entry with one of them is
/// never in force, and the page cannot show it, so a saved entry must not hold it: the store writes
/// it as a comment.
#[must_use]
pub fn take_unknown(entry: &mut Value) -> Vec<UnknownField> {
    const MAPS: [(&[&str], &[&str]); 4] = [
        (&[], &["name", "priority", "when", "set"]),
        (&["when"], &["outputs", "time", "focused-app", "network"]),
        (
            &["when", "outputs"],
            &[
                "connected-all",
                "connected-any",
                "count-at-least",
                "count-at-most",
            ],
        ),
        (&["when", "network"], &["ssid", "interface"]),
    ];
    let mut taken = Vec::new();
    let mut keep = |path: &[&str], known: &dyn Fn(&str) -> bool| {
        let map = path.iter().try_fold(&mut *entry, |v, key| v.get_mut(*key));
        if let Some(map) = map.and_then(Value::as_object_mut) {
            map.retain(|key, value| {
                let keeps = known(key);
                if !keeps {
                    let above = path.iter().copied();
                    taken.push(UnknownField {
                        path: above.chain([key.as_str()]).map(str::to_owned).collect(),
                        value: value.take(),
                    });
                }
                keeps
            });
        }
    };
    for (path, known) in MAPS {
        keep(path, &|key| known.contains(&key));
    }
    keep(&["set"], &|key| OverlayKey::parse(key).is_ok());
    if !taken.is_empty() {
        drop_empty(entry, &["when", "outputs"]);
        drop_empty(entry, &["when", "network"]);
        drop_empty(entry, &["when"]);
        drop_empty(entry, &["set"]);
    }
    taken
}

/// Removes the map at `path` when it holds nothing.
fn drop_empty(entry: &mut Value, path: &[&str]) {
    let Some((last, above)) = path.split_last() else {
        return;
    };
    if let Some(map) = above.iter().try_fold(entry, |v, key| v.get_mut(*key))
        && map[*last].as_object().is_some_and(Map::is_empty)
        && let Some(map) = map.as_object_mut()
    {
        map.remove(*last);
    }
}

impl AppConfig {
    /// Source entries, including those skipped by the follower.
    #[must_use]
    pub fn profile_entries(&self) -> Vec<Value> {
        self.extra
            .get(PROFILES_KEY)
            .and_then(|v| serde_json::to_value(v).ok())
            .and_then(|v| {
                if let Value::Array(list) = v {
                    Some(list)
                } else {
                    None
                }
            })
            .unwrap_or_default()
    }

    /// File positions in selection order. An invalid entry never takes a rank.
    #[must_use]
    pub fn profile_order(&self) -> Vec<usize> {
        let mut names = BTreeSet::new();
        let mut ranked: Vec<_> = self
            .profile_entries()
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let p = decode_profile(v).ok()?;
                names
                    .insert(p.name)
                    .then_some((std::cmp::Reverse(p.priority), i))
            })
            .collect();
        ranked.sort_unstable();
        ranked.into_iter().map(|(_, i)| i).collect()
    }

    /// Applies one validated change without regenerating any unedited fields.
    /// Returns the file position of the saved profile, if any.
    pub fn set_profiles(&mut self, edit: &ProfileEdit) -> Result<Option<usize>, ProfileError> {
        let invalid = || ProfileError::Malformed("profiles");
        if self
            .extra
            .get(PROFILES_KEY)
            .is_some_and(|v| !matches!(v, RawValue::Sequence(_) | RawValue::Null))
        {
            return Err(invalid());
        }
        let mut entries = self.profile_entries();
        let mut order = self.profile_order();
        let mut saved = None;
        let mut reorder = false;
        match edit {
            ProfileEdit::Delete { index } => {
                if *index >= entries.len() {
                    return Err(invalid());
                }
                entries.remove(*index);
            }
            ProfileEdit::Move { from, to } => {
                if *from >= order.len() || *to >= order.len() {
                    return Err(invalid());
                }
                let old = order.remove(*from);
                order.insert(*to, old);
                reorder = true;
            }
            ProfileEdit::Save { index, fields } => {
                let i = index.unwrap_or(entries.len());
                if index.is_none() {
                    entries.push(serde_json::json!({}));
                }
                let entry = entries.get_mut(i).ok_or_else(invalid)?;
                patch(entry, fields, "")?;
                let _ = take_unknown(entry);
                if !order.contains(&i) {
                    entry["priority"] = 0.into();
                    if index.is_none() {
                        order.insert(0, i);
                    } else {
                        order.push(i);
                    }
                    reorder = true;
                }
                let p = decode_profile(entry)?;
                if entry
                    .get("set")
                    .and_then(Value::as_object)
                    .is_none_or(Map::is_empty)
                {
                    return Err(ProfileError::Malformed("set"));
                }
                if entries
                    .iter()
                    .enumerate()
                    .any(|(j, v)| j != i && v["name"] == p.name.as_str())
                {
                    return Err(ProfileError::DuplicateName);
                }
                saved = Some(i);
            }
        }
        if reorder {
            let mut slots = order.clone();
            slots.sort_unstable();
            let step = 10.min(100 / order.len());
            let source = entries.clone();
            let original = saved;
            for (rank, (&i, slot)) in order.iter().zip(slots).enumerate() {
                entries[slot] = source[i].clone();
                entries[slot]["priority"] = (step * (order.len() - rank)).into();
                if original == Some(i) {
                    saved = Some(slot);
                }
            }
        }
        let raw = serde_json::from_value(Value::Array(entries)).map_err(|_| invalid())?;
        self.extra.insert(PROFILES_KEY.to_owned(), raw);
        Ok(saved)
    }
}
