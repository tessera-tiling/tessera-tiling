// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed wire shapes of the `floating` key and its identity fields.

use serde::{Deserialize, Serialize};
use strum::VariantNames;
use tessera_core::model::{IdentityField, RuleSelector, WindowRole};
use tessera_core::rules::{FloatPlacement, WindowRule};
use tessera_settings::FloatingBundle;

use super::visitors::opt_string_seq;

/// Identity fields in canonical order: the order the selector rules are built
/// in and the order a rich identity's first pattern is picked in.
pub(crate) const IDENTITY_FIELD_ORDER: [&str; IdentityField::VARIANTS.len()] =
    identity_field_order();

/// `IdentityField::VARIANTS` with the trailing `any` (no pattern slot) replaced
/// by `wm_instance`, the backend-native key core has no selector field for.
const fn identity_field_order() -> [&'static str; IdentityField::VARIANTS.len()] {
    let variants = IdentityField::VARIANTS;
    let last = variants.len() - 1;
    let mut order = ["wm_instance"; IdentityField::VARIANTS.len()];
    let mut index = 0;
    while index < last {
        order[index] = variants[index];
        index += 1;
    }
    order
}

/// The identity of one `floating` rule: the legacy plain identifier or a rich
/// structure. Both spellings round-trip unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum IdentityWire {
    /// Legacy `id`: one pattern, matched against the `WM_CLASS` instance or
    /// the class (core's legacy rule semantics).
    Id(String),
    /// Rich structure: independent fields, any subset of them.
    Structured(StructuredIdentity),
}

/// A rich application identity: independent optional fields where a missing
/// field never matches and any populated field may name the application.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StructuredIdentity {
    #[serde(default)]
    pub(crate) wm_class: Option<String>,
    #[serde(default)]
    pub(crate) wm_instance: Option<String>,
    #[serde(default)]
    pub(crate) bundle_id: Option<String>,
    #[serde(default)]
    pub(crate) process_name: Option<String>,
    #[serde(default)]
    pub(crate) app_user_model_id: Option<String>,
    #[serde(default)]
    pub(crate) app_id: Option<String>,
    #[serde(default)]
    pub(crate) role: Option<WindowRole>,
}

impl StructuredIdentity {
    /// The slot a core identity field names; `any` has none.
    fn slot_mut(&mut self, field: IdentityField) -> Option<&mut Option<String>> {
        match field {
            IdentityField::WmClass => Some(&mut self.wm_class),
            IdentityField::BundleId => Some(&mut self.bundle_id),
            IdentityField::ProcessName => Some(&mut self.process_name),
            IdentityField::AppUserModelId => Some(&mut self.app_user_model_id),
            IdentityField::AppId => Some(&mut self.app_id),
            IdentityField::Any => None,
        }
    }

    /// Fill every field `self` leaves empty from `other`, field by field.
    fn fill_from(&mut self, mut other: StructuredIdentity) {
        for &field in IdentityField::ALL {
            if let (Some(mine), Some(theirs)) = (self.slot_mut(field), other.slot_mut(field)) {
                *mine = mine.take().or_else(|| theirs.take());
            }
        }
        self.wm_instance = self.wm_instance.take().or(other.wm_instance);
        self.role = self.role.take().or(other.role);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum FloatingWire {
    Id(String),
    Detailed {
        #[serde(default)]
        id: Box<Option<IdentityWire>>,
        #[serde(rename = "window-titles", default, deserialize_with = "opt_string_seq")]
        window_titles: Vec<String>,
        #[serde(default)]
        identity: Box<Option<IdentityWire>>,
        #[serde(default)]
        role: Option<WindowRole>,
        /// Wayland desktop entry identifier.
        #[serde(default)]
        app_id: Option<String>,
        /// macOS bundle identifier.
        #[serde(default)]
        bundle_id: Option<String>,
        /// Windows process name.
        #[serde(default)]
        process_name: Option<String>,
        /// Per-rule switch; absent means enabled.
        #[serde(default)]
        enabled: Option<bool>,
        /// Open matching tiled windows in the main pane.
        #[serde(rename = "open-in-main", alias = "open_in_main", default)]
        open_in_main: Option<bool>,
        /// Pin matching windows across all workspaces.
        #[serde(default)]
        sticky: Option<bool>,
        /// Open matching windows in real OS fullscreen.
        #[serde(rename = "open-fullscreen", alias = "open_fullscreen", default)]
        open_fullscreen: Option<bool>,
        /// Initial floating geometry in work-area percentages.
        #[serde(rename = "float-placement", alias = "float_placement", default)]
        float_placement: Option<FloatPlacement>,
    },
}

impl FloatingWire {
    pub(super) fn into_parts(self) -> (Option<String>, FloatingBundle, Vec<WindowRule>) {
        let (
            id,
            window_titles,
            identity,
            role,
            native,
            enabled,
            open_in_main,
            sticky,
            open_fullscreen,
            float_placement,
        ) = match self {
            Self::Id(id) => (
                Box::new(Some(IdentityWire::Id(id))),
                Vec::new(),
                Box::new(None),
                None,
                StructuredIdentity::default(),
                true,
                false,
                false,
                false,
                None,
            ),
            Self::Detailed {
                id,
                window_titles,
                identity,
                role,
                app_id,
                bundle_id,
                process_name,
                enabled,
                open_in_main,
                sticky,
                open_fullscreen,
                float_placement,
            } => (
                id,
                window_titles,
                identity,
                role,
                StructuredIdentity {
                    app_id,
                    bundle_id,
                    process_name,
                    ..Default::default()
                },
                enabled.unwrap_or(true),
                open_in_main.unwrap_or(false),
                sticky.unwrap_or(false),
                open_fullscreen.unwrap_or(false),
                float_placement,
            ),
        };
        // A rule names its identity as a legacy plain identifier or as a rich
        // structure under `id`/`identity` (the `id` slot wins field by field);
        // the backend-native keys fill the fields both left empty.
        let mut structured = StructuredIdentity::default();
        let mut legacy_ids = Vec::new();
        for wire in [*id, *identity] {
            match wire {
                Some(IdentityWire::Id(value)) => legacy_ids.push(value),
                Some(IdentityWire::Structured(fields)) => structured.fill_from(fields),
                None => {}
            }
        }
        structured.fill_from(native);
        let effective_role = role.or(structured.role);
        let mut selectors = Vec::new();
        for &field in IdentityField::ALL {
            if let Some(pattern) = structured.slot_mut(field).and_then(Option::take) {
                selectors.push(RuleSelector::new(field, pattern));
            }
        }
        // `wm_instance` has no core selector field: it is kept as a legacy glob
        // over the WM_CLASS instance (which core matches against the instance
        // or the class, the documented legacy semantics).
        let instance_id = structured.wm_instance;
        let pattern = legacy_ids
            .first()
            .cloned()
            .or_else(|| selectors.first().map(|selector| selector.pattern.clone()))
            .or_else(|| instance_id.clone());
        let mut rules: Vec<WindowRule> = selectors
            .into_iter()
            .map(|selector| {
                let mut rule = WindowRule::with_selector(selector)
                    .with_title_patterns(window_titles.clone())
                    .with_enabled(enabled)
                    .with_open_in_main(open_in_main)
                    .with_sticky(sticky)
                    .with_open_fullscreen(open_fullscreen)
                    .with_float_placement(float_placement);
                if let Some(role) = effective_role {
                    rule = rule.with_role(role);
                }
                rule
            })
            .collect();
        for id in legacy_ids.into_iter().chain(instance_id) {
            let mut rule = WindowRule::with_titles(id, window_titles.clone())
                .with_enabled(enabled)
                .with_open_in_main(open_in_main)
                .with_sticky(sticky)
                .with_open_fullscreen(open_fullscreen)
                .with_float_placement(float_placement);
            if let Some(role) = effective_role {
                rule = rule.with_role(role);
            }
            rules.push(rule);
        }
        (
            pattern.clone(),
            FloatingBundle {
                bundle_id: pattern.unwrap_or_default(),
                window_titles,
                enabled,
                open_in_main,
                sticky,
                open_fullscreen,
                float_placement,
            },
            rules,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use strum::VariantNames;

    use tessera_core::model::IdentityField;

    use super::IDENTITY_FIELD_ORDER;
    use crate::codec::decode_config;

    /// A new `IdentityField` variant must reach every hand-written list: the
    /// canonical order, the generated schema and the identity -> selector
    /// mapping. Before this test an omission in the last one was accepted
    /// silently and the rule never matched.
    #[test]
    fn every_identity_field_is_wired_through_order_schema_and_selectors() {
        let schema: serde_json::Value = serde_json::from_str(&crate::json_schema()).unwrap();
        let schema_fields = &schema["properties"]["floating"]["items"]["oneOf"][1]["properties"]["identity"]
            ["properties"];
        assert!(
            schema_fields.is_object(),
            "identity schema moved: {schema_fields}"
        );

        for name in IdentityField::VARIANTS
            .iter()
            .filter(|name| **name != "any")
        {
            assert!(
                IDENTITY_FIELD_ORDER.contains(name),
                "`{name}` missing from IDENTITY_FIELD_ORDER"
            );
            assert!(
                schema_fields.get(*name).is_some(),
                "`{name}` missing from the floating identity JSON schema"
            );

            let yaml = format!("floating:\n  - identity:\n      {name}: x\n");
            let (config, _) = decode_config(&yaml, Path::new("config.yml")).unwrap();
            let selectors: Vec<_> = config
                .rule_set()
                .floating_rules
                .into_iter()
                .filter_map(|rule| rule.selector)
                .collect();
            assert_eq!(
                selectors.len(),
                1,
                "`identity: {{{name}: x}}` built no selector"
            );
            assert_eq!(selectors[0].field.as_str(), *name);
            assert_eq!(selectors[0].pattern, "x");
        }
    }

    #[test]
    fn identity_field_order_follows_core_variants() {
        let mut expected: Vec<&str> = IdentityField::VARIANTS.to_vec();
        assert_eq!(expected.pop(), Some("any"));
        expected.push("wm_instance");
        assert_eq!(IDENTITY_FIELD_ORDER.to_vec(), expected);
    }
}
