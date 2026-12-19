// SPDX-License-Identifier: GPL-3.0-or-later
//! The YAML codec: decode a document into an [`AppConfig`] with its
//! diagnostics, and encode a configuration back into a document.
//!
//! The document is parsed twice from the same text: once into the typed
//! [`WireConfig`] that names the keys Tessera decodes, and once into a generic
//! [`RawValue`] map that preserves scalar types and nested values (not comments
//! or formatting). Additional preferences/bindings are validated through typed
//! views while retaining their values in the source-compatible extension map.
//! Unknown keys get an `error-config-unsupported-key` diagnostic and survive save;
//! retired keys ([`crate::RETIRED_KEYS`]) survive save without a diagnostic.
//! Retired layout and shortcut spellings (`retired.rs`) read as their
//! replacements without a diagnostic, and the next save writes the new spelling.

mod decode;
mod diagnostics;
mod encode;
mod retired;
mod visitors;
mod wire;

pub use decode::decode_config;
pub(crate) use decode::{apply_layouts, identity_pattern, rules_for_entry};
pub(crate) use encode::{encode_config, parse, parse_raw};
pub(crate) use retired::{holds_retired_spelling, stored_layout};
pub(crate) use visitors::{opt_small_window_size, opt_u32};
pub(crate) use wire::{FloatingWire, IDENTITY_FIELD_ORDER};

#[cfg(test)]
mod tests {
    use std::path::Path;
    use strum::VariantNames;

    use tessera_core::model::IdentityField;

    use super::{IDENTITY_FIELD_ORDER, decode_config};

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
