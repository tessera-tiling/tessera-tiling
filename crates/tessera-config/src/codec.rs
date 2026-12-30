// SPDX-License-Identifier: GPL-3.0-or-later
//! The YAML codec: decode a document into an [`AppConfig`] with its
//! diagnostics, and encode a configuration back into a document.
//!
//! The document is parsed once, into a generic [`RawValue`] map that preserves
//! scalar types and nested values (not comments or formatting). The typed
//! [`WireConfig`] that names the keys Tessera decodes is built from that map; the
//! text is parsed into it only when a value does not convert. Additional
//! preferences/bindings are validated through typed
//! views while retaining their values in the source-compatible extension map.
//! Unknown keys get an `error-config-unsupported-key` diagnostic and survive save;
//! retired keys ([`crate::RETIRED_KEYS`]) are dropped without one.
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

    use super::decode::parse_views;
    use super::encode::{parse_document, parse_raw};
    use super::{IDENTITY_FIELD_ORDER, decode_config};
    use crate::persistence::WireConfig;

    /// Reading both views from one parse gives what a typed parse and a generic parse of the
    /// same text give, in the values and in the error, for every spelling YAML allows.
    #[test]
    fn one_parse_gives_the_views_of_two() {
        const SPELLINGS: [&str; 45] = [
            "",
            "~",
            "null",
            "\"\"",
            "yes",
            "Yes",
            "no",
            "on",
            "off",
            "y",
            "n",
            "TRUE",
            "\"yes\"",
            "'off'",
            "8",
            "+8",
            "-8",
            "-0",
            "8.0",
            "8.5",
            "1_0",
            "1e1",
            "010",
            "0o10",
            "0x10",
            "\"8\"",
            "'8'",
            "4294967296",
            "18446744073709551616",
            ".nan",
            ".inf",
            "1e999",
            "2026-12-29",
            "tall",
            "\"tall\"",
            "!!str yes",
            "!!bool \"yes\"",
            "!!int \"8\"",
            "!!float 8",
            "!!binary dGFsbA==",
            "! yes",
            "!tall 8",
            "&a yes",
            "[]",
            "{}",
        ];
        const PLACES: [&str; 17] = [
            "window-margins: @\n",
            "window-margin-size: @\n",
            "small-window-size: @\n",
            "layouts: @\n",
            "layouts: [tall, @]\n",
            "floating: @\n",
            "floating: [@]\n",
            "floating: [{id: @}]\n",
            "floating: [{id: App, window-titles: @}]\n",
            "floating: [{id: App, window-titles: [@]}]\n",
            "floating: [{id: App, sticky: @, role: @}]\n",
            "floating: [{id: App, float-placement: {x_percent: @, y_percent: 0, width_percent: 50, height_percent: 50}}]\n",
            "toggle-float: {mod: mod1, key: @}\n",
            "future: @\nwindow-margins: true\n",
            "x-value: &v @\nwindow-margin-size: *v\nwindow-margins: *v\nlayouts: [*v]\n",
            "x-base: &b {window-margins: @, window-margin-size: @}\n<<: *b\nwindow-margins: true\n",
            "window-margin-size: @\nwindow-margin-size: @\n",
        ];
        const DOCUMENTS: [&str; 10] = [
            "",
            "# only a comment\n",
            "~\n",
            "[]\n",
            "text\n",
            "window-margins: ]\n",
            "window-margins: true\n---\nwindow-margins: false\n",
            "window-margin-size: bad\nfuture: 1\nfuture: 2\n",
            "floating: [{id: App, open-in-main: yes, open_in_main: no}]\n",
            "yes: 1\n8: 2\nwindow-margins: *missing\n",
        ];

        let path = Path::new("config.yml");
        let spelled = PLACES
            .iter()
            .flat_map(|place| SPELLINGS.map(|spelling| place.replace('@', spelling)));
        for yaml in spelled.chain(DOCUMENTS.map(str::to_owned)) {
            let two_parses = parse_document::<WireConfig>(&yaml, path)
                .and_then(|wire| Ok((wire, parse_raw(&yaml, path)?)));

            assert_eq!(
                format!("{:?}", parse_views(&yaml, path)),
                format!("{two_parses:?}"),
                "{yaml}"
            );
        }
    }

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
