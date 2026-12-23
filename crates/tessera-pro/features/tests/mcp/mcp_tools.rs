// SPDX-License-Identifier: Elastic-2.0
//! The MCP tools the official build offers in its preferences.

use tessera_app_test_support::assert_eq;
use tessera_ui::preferences::McpToolRow;

/// The official build offers every tool its MCP server serves, in the server's
/// order, each marked by whether it changes the desktop, then the resources no tool covers.
#[test]
fn the_official_build_offers_every_name_its_server_grants() {
    let served: Vec<McpToolRow> = tessera_mcp::tools::registry()
        .iter()
        .map(|tool| {
            (
                tool.name,
                tool.class == tessera_core::mcp::ToolClass::Mutate,
            )
        })
        .chain([
            ("tessera://session/rules", false),
            ("tessera://config/current", false),
        ])
        .map(|(name, mutates)| McpToolRow {
            name: name.to_owned(),
            mutates,
        })
        .collect();
    assert_eq!(tessera_pro::extensions().mcp_tools(), served.as_slice());
}

/// Every name the server grants has a description of its own, which every shipped locale
/// translates.
#[test]
fn every_granted_mcp_name_has_its_own_description() {
    use std::collections::{BTreeSet, HashSet};
    use tessera_i18n::{Localizer, shipped_locales};
    use tessera_pro::preferences::agents::tool_description;

    tessera_pro::i18n::register();
    let tools: Vec<_> = tessera_mcp::policy::grants().collect();
    assert!(!tools.is_empty(), "the server grants something");
    let locales: BTreeSet<&str> = shipped_locales().into_iter().collect();
    assert_eq!(locales.len(), 10, "expected 10 shipped i18n catalogs");

    let mut seen = HashSet::with_capacity(tools.len());
    for tool in tools {
        let name = tool.name;
        let id = tool_description(name).unwrap_or_else(|| panic!("{name} has no description id"));
        assert_eq!(id.as_str(), tool.page_text_id);
        assert!(
            seen.insert(id),
            "duplicate description id {} for {name}",
            id.as_str()
        );
        for locale in &locales {
            let source = (tessera_pro::i18n::BUNDLE.source)(locale).expect("shipped catalog");
            assert!(
                source.lines().any(|line| line
                    .split_once('=')
                    .is_some_and(|(key, _)| key.trim() == tool.page_text_id)),
                "{locale} is missing {name}"
            );
            let text = id.text(&Localizer::with_locale(locale));
            assert!(
                !text.trim().is_empty() && text != id.as_str(),
                "{locale} catalog did not resolve {} for tool {name}",
                id.as_str()
            );
        }
    }
    assert_eq!(tool_description("unregistered_mcp_tool"), None);
}
