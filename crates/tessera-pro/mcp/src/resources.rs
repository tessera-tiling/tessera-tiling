// SPDX-License-Identifier: Elastic-2.0
//! The three read-only session resources, the redaction they share, and the
//! allow-list entry that guards each one.

use serde_json::Value;

use crate::port::SessionChangeTopic;
use tessera_control::{REDACTED, ReadRequest, Response};

pub struct ResourceSpec {
    pub uri: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub subject: &'static str,
    pub needs_workspaces: bool,
    pub name_text_id: &'static str,
    /// The catalog id of the text a preferences page describes the resource with.
    pub page_text_id: &'static str,
    pub request: fn() -> ReadRequest,
    /// The allow-list entry that grants the whole content: the tool that
    /// returns the very same answer, or, where no tool does, the resource's own
    /// URI, which then has to be listed to be read.
    pub grant: &'static str,
    pub topic: SessionChangeTopic,
}

pub static RESOURCES: [ResourceSpec; 3] = [
    ResourceSpec {
        uri: "tessera://session/state",
        name: "state",
        description: "Layout, main pane, tiling flag and counts of the live session.",
        subject: "layouts",
        needs_workspaces: false,
        name_text_id: "ui-mcp-action-get-tiling-state",
        page_text_id: "ui-mcp-tool-description-get-tiling-state",
        request: || ReadRequest::ReadState,
        grant: "get_tiling_state",
        topic: SessionChangeTopic::State,
    },
    ResourceSpec {
        uri: "tessera://session/rules",
        name: "rules",
        description: "Floating and workspace rules. Window title patterns are redacted.",
        subject: "settings",
        needs_workspaces: false,
        name_text_id: "ui-mcp-action-session-rules",
        page_text_id: "ui-mcp-tool-description-session-rules",
        request: || ReadRequest::ReadRules,
        grant: "tessera://session/rules",
        topic: SessionChangeTopic::Rules,
    },
    ResourceSpec {
        uri: "tessera://config/current",
        name: "config",
        description: "The typed preferences currently in effect.",
        subject: "settings",
        needs_workspaces: false,
        name_text_id: "ui-mcp-action-config-current",
        page_text_id: "ui-mcp-tool-description-config-current",
        request: || ReadRequest::ReadConfig,
        grant: "tessera://config/current",
        topic: SessionChangeTopic::Config,
    },
];

pub fn find(uri: &str) -> Option<&'static ResourceSpec> {
    RESOURCES.iter().find(|spec| spec.uri == uri)
}

/// Returns the resource spec whose state changes are published on `topic`.
pub fn for_topic(topic: SessionChangeTopic) -> &'static ResourceSpec {
    RESOURCES
        .iter()
        .find(|spec| spec.topic == topic)
        .expect("every SessionChangeTopic has a resource")
}

/// The allow-list entry a resource of that URI answers to. An unknown URI has
/// no grant: the caller reports it as unknown before asking the policy.
pub fn grant(uri: &str) -> &str {
    find(uri).map(|spec| spec.grant).unwrap_or(uri)
}

/// Defence in depth for daemon-shaped JSON (typed answers redact by
/// construction). Replaces every `window_titles` / `window-titles` entry (both spellings are
/// in use): the count stays, the patterns (which can contain what a user typed
/// or read) never leave the daemon.
pub fn redact_titles(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                match (key.as_str(), child) {
                    ("window_titles" | "window-titles", Value::Array(titles)) => {
                        titles.iter_mut().for_each(|t| *t = Value::from(REDACTED));
                    }
                    (_, child) => redact_titles(child),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_titles),
        _ => {}
    }
}

/// The JSON text of a successful read, or `None` when the daemon had no answer.
pub fn body(response: Response) -> Option<String> {
    let mut value = match response {
        Response::State(state) => serde_json::to_value(state).ok()?,
        Response::Rules(rules) => serde_json::to_value(rules).ok()?,
        Response::Json(value) => value,
        _ => return None,
    };
    redact_titles(&mut value);
    Some(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::tool;
    use tessera_control::Request;

    /// A grant through a tool means that tool asks the daemon for exactly what
    /// the resource serves, so the tool's permission covers the whole content.
    #[test]
    fn a_tool_grant_is_the_tool_that_reads_the_same_answer() {
        for spec in RESOURCES.iter().filter(|spec| spec.grant != spec.uri) {
            let registered =
                tool(spec.grant).unwrap_or_else(|| panic!("{} grants nothing", spec.grant));
            let from_tool = registered
                .build(&Value::Object(serde_json::Map::new()))
                .unwrap_or_else(|error| panic!("{}: {error}", spec.grant));
            assert_eq!(from_tool, Request::Read((spec.request)()), "{}", spec.uri);
        }
    }

    /// Where no tool reads it, the resource's own URI is the only grant, and it
    /// must not look like a second switch for a tool-backed resource.
    #[test]
    fn grants_are_either_a_tool_or_the_resources_own_uri() {
        for spec in RESOURCES.iter() {
            assert!(
                tool(spec.grant).is_some() || spec.grant == spec.uri,
                "{} is granted by something that grants nothing",
                spec.grant
            );
            if spec.grant == spec.uri {
                assert!(
                    !RESOURCES
                        .iter()
                        .any(|other| other.grant == spec.grant && other.uri != spec.uri),
                    "{} is also granted for another resource",
                    spec.grant
                );
            }
        }
    }

    /// Redaction belongs to the body, not to one URI: whatever resource's answer
    /// carries `window_titles` leaves them redacted.
    #[test]
    fn any_answer_with_window_titles_is_redacted() {
        let answer = Response::Json(serde_json::json!({
            "floating": [{ "id": "a", "window_titles": ["secret"] }]
        }));
        let body = body(answer).unwrap();
        assert!(!body.contains("secret"), "{body}");
        assert!(body.contains(REDACTED), "{body}");
    }

    /// The project spells the key `window-titles` in its YAML (tessera-config);
    /// an answer echoing that spelling must be redacted too.
    #[test]
    fn kebab_spelled_window_titles_are_redacted() {
        let answer = Response::Json(serde_json::json!({
            "floating": [{ "id": "a", "window-titles": ["secret"] }]
        }));
        let body = body(answer).unwrap();
        assert!(!body.contains("secret"), "{body}");
        assert!(body.contains(REDACTED), "{body}");
    }

    /// The typed rules answer holds no title text, whatever the key is called:
    /// it keeps the count and nothing else.
    #[test]
    fn typed_rules_carry_no_title_text() {
        use tessera_control::{FloatingRuleView, RulesView, TitlePatterns};
        let rules = RulesView {
            floating_is_blacklist: false,
            monitor_assignments: Vec::new(),
            floating: vec![FloatingRuleView {
                id: "a".into(),
                window_titles: TitlePatterns::redacting(&["secret".into(), "x".into()]),
            }],
        };
        let body = body(Response::Rules(rules)).unwrap();
        assert!(!body.contains("secret"), "{body}");
        assert!(
            body.contains(r#""window_titles":["<redacted>","<redacted>"]"#),
            "{body}"
        );
    }

    #[test]
    fn every_topic_maps_to_a_distinct_resource() {
        assert_eq!(
            for_topic(SessionChangeTopic::State).uri,
            "tessera://session/state"
        );
        assert_eq!(
            for_topic(SessionChangeTopic::Rules).uri,
            "tessera://session/rules"
        );
        assert_eq!(
            for_topic(SessionChangeTopic::Config).uri,
            "tessera://config/current"
        );
    }
}
