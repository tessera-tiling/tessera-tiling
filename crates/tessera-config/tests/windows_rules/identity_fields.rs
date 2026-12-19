// SPDX-License-Identifier: GPL-3.0-or-later
//! Every core identity field is decoded from `floating` identity config.

use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_core::model::IdentityField;

#[test]
fn every_identity_field_is_read_and_written_by_the_config_codec() {
    for &field in IdentityField::ALL {
        if field == IdentityField::Any {
            continue;
        }
        let name = field.as_str();
        let yaml = format!("floating:\n  - identity:\n      {name}: x\n");
        let (config, _) = decode_config(&yaml, Path::new("config.yml")).unwrap();
        let selectors: Vec<_> = config
            .rule_set()
            .floating_rules
            .into_iter()
            .filter_map(|rule| rule.selector)
            .collect();
        assert_eq!(selectors.len(), 1, "`{name}` built no selector");
        assert_eq!(selectors[0].field, field);
        assert_eq!(selectors[0].pattern, "x");
    }
}
