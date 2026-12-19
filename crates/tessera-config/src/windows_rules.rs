// SPDX-License-Identifier: GPL-3.0-or-later
//! Window rules stored in the configuration: `floating` templates, the
//! `workspace-assignments` extension and the undo of a rule removal, which
//! lives here.

use std::collections::BTreeMap;

use floating::{match_candidate, template_of};
use tessera_core::rules::WindowRule;
use tessera_settings::{RemovedFloatingRule, StoredValue};

use crate::{AppConfig, FloatingBundle, RawValue};

pub(crate) mod floating;
pub(crate) mod workspace_assignments;

fn remove_template(
    extra: &mut BTreeMap<String, RawValue>,
    index: usize,
    bundle: &FloatingBundle,
) -> Option<Option<RawValue>> {
    let Some(source) = extra.get_mut("floating") else {
        return Some(None);
    };
    let RawValue::Sequence(entries) = source else {
        return None;
    };
    let templates = entries
        .iter()
        .map(template_of)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let used = vec![false; templates.len()];
    let matched = match_candidate(&templates, &used, bundle, index);
    let Some((match_index, _)) = matched else {
        return Some(None);
    };
    let removed = entries.remove(match_index);
    Some(Some(removed))
}

fn restore_template(extra: &mut BTreeMap<String, RawValue>, index: usize, template: RawValue) {
    if let Some(RawValue::Sequence(entries)) = extra.get_mut("floating") {
        let idx = index.min(entries.len());
        entries.insert(idx, template);
    } else {
        extra.insert("floating".into(), RawValue::Sequence(vec![template]));
    }
}

impl AppConfig {
    /// Explicitly removes a floating rule by index.
    ///
    /// Synchronizes both `floating` and any corresponding template in `extra["floating"]`
    /// so the rule can be removed safely without causing an unmatched extension error on save.
    /// Returns the removed rule and its template for recovery.
    pub fn remove_floating_rule(&mut self, index: usize) -> Option<RemovedFloatingRule> {
        if index >= self.floating.len() {
            return None;
        }
        let bundle = self.floating[index].clone();
        // Validate and update the template on a copy before changing the typed list.
        // The original source order is the identity for duplicate id/title pairs.
        let mut extra = self.extra.clone();
        let template = remove_template(&mut extra, index, &bundle)?;

        self.floating.remove(index);
        self.extra = extra;
        Some(RemovedFloatingRule {
            bundle,
            template: template.as_ref().map(StoredValue::from),
            index,
        })
    }

    /// Restores a previously removed floating rule at its original or clamped index,
    /// restoring its decoded bundle and its extension template.
    pub fn restore_floating_rule(&mut self, removed: RemovedFloatingRule) {
        let insert_idx = removed.index.min(self.floating.len());
        self.floating.insert(insert_idx, removed.bundle);
        if let Some(template) = removed.template.as_ref().map(RawValue::from) {
            restore_template(&mut self.extra, insert_idx, template);
        }
    }

    /// The rules each `floating` entry derives, one group per entry: the
    /// entry's selectors and legacy ids match as alternatives, so consumers
    /// that judge an entry as a whole need the grouping; `.concat()` flattens.
    pub fn window_rule_groups(&self) -> Vec<Vec<WindowRule>> {
        let template_slice = self.extra.get("floating").and_then(|v| match v {
            RawValue::Sequence(entries) => Some(entries.as_slice()),
            _ => None,
        });
        self.floating
            .iter()
            .enumerate()
            .map(|(i, b)| crate::codec::rules_for_entry(b, template_slice.and_then(|t| t.get(i))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::load_config;

    #[test]
    fn removing_then_restoring_a_rule_returns_the_entry_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(
            &path,
            "floating:\n  - id: Gimp\n    future-key: kept\n  - id: Calc\n",
        )
        .unwrap();
        let (mut config, _) = load_config(&path).unwrap();
        let before = config.clone();

        let removed = config.remove_floating_rule(0).unwrap();
        assert_eq!(config.floating.len(), 1);
        assert_ne!(config.extra, before.extra);
        config.restore_floating_rule(removed);

        assert_eq!(config, before);
    }
}
