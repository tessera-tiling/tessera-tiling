// SPDX-License-Identifier: GPL-3.0-or-later
//! The wire policy Rust owns and both compositor-side scripts enforce.
//!
//! The GNOME extension and the KWin script run inside their compositors and cannot import Rust, so
//! each carries a copy of the values it enforces. One [`ExtensionPolicy`] holds the values both
//! share (protocol version, frame and page limits, announced operations); each compositor adds
//! its own, and one renderer per artifact writes the copy: [`ExtensionPolicy::render_module`] for
//! the GNOME `POLICY` block and [`ExtensionPolicy::render_constants`] for the KWin script header.

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{MAX_FRAME_BYTES, MAX_WINDOWS_PER_PAGE};

/// The values a compositor-side script enforces.
#[derive(Clone, Debug)]
pub struct ExtensionPolicy {
    protocol_version: u32,
    operations: Vec<&'static str>,
    extra: Vec<(&'static str, Value)>,
}

impl ExtensionPolicy {
    /// A policy of `protocol_version` whose script announces `operations`, by wire name.
    #[must_use]
    pub fn new(protocol_version: u32, operations: Vec<&'static str>) -> Self {
        Self {
            protocol_version,
            operations,
            extra: Vec::new(),
        }
    }

    /// Adds one value the compositor's script enforces; `name` is its key in the module and its
    /// constant (upper-cased) in the script header.
    ///
    /// # Panics
    ///
    /// When `value` does not serialize, which a plain value never fails to do.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Serialize) -> Self {
        let value = serde_json::to_value(value).expect("a policy value serializes");
        self.extra.push((name, value));
        self
    }

    /// The policy as the object the GNOME extension imports: the shared values in their places,
    /// then every added value under its name. A name the shared layout holds already (`limits`,
    /// `operations`) is merged key by key.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut policy = Map::new();
        policy.insert("protocol_version".to_owned(), json!(self.protocol_version));
        policy.insert(
            "geometry".to_owned(),
            json!({ "unmaximize_before_move": tessera_backend::limits::UNMAXIMIZE_BEFORE_MOVE }),
        );
        policy.insert(
            "limits".to_owned(),
            json!({
                "max_frame_bytes": MAX_FRAME_BYTES,
                "max_windows_per_page": MAX_WINDOWS_PER_PAGE,
            }),
        );
        policy.insert(
            "operations".to_owned(),
            json!({ "announced": self.operations }),
        );
        for (name, value) in &self.extra {
            match (policy.get_mut(*name), value) {
                (Some(Value::Object(held)), Value::Object(more)) => {
                    held.extend(more.clone());
                }
                _ => {
                    policy.insert((*name).to_owned(), value.clone());
                }
            }
        }
        Value::Object(policy)
    }

    /// The `POLICY` module of the GNOME extension.
    ///
    /// # Panics
    ///
    /// When the policy does not serialize, which a plain value never fails to do.
    #[must_use]
    pub fn render_module(&self) -> String {
        format!(
            "export const POLICY = {};",
            serde_json::to_string_pretty(&self.to_value()).expect("the policy serializes")
        )
    }

    /// The constants header of the KWin script: the shared values, then every added value, one
    /// `const NAME = <json>;` each.
    ///
    /// # Panics
    ///
    /// When a value does not serialize, which a plain value never fails to do.
    #[must_use]
    pub fn render_constants(&self) -> String {
        let shared = [
            ("PROTOCOL_VERSION".to_owned(), json!(self.protocol_version)),
            (
                "MAX_WINDOWS_PER_PAGE".to_owned(),
                json!(MAX_WINDOWS_PER_PAGE),
            ),
            ("OPERATIONS".to_owned(), json!(self.operations)),
            (
                "UNMAXIMIZE_BEFORE_MOVE".to_owned(),
                json!(tessera_backend::limits::UNMAXIMIZE_BEFORE_MOVE),
            ),
        ];
        let extra = self
            .extra
            .iter()
            .map(|(name, value)| (name.to_ascii_uppercase(), value.clone()));
        let mut out = String::new();
        for (name, value) in shared.into_iter().chain(extra) {
            let value = serde_json::to_string(&value).expect("the value serializes");
            out.push_str(&format!("const {name} = {value};\n"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> ExtensionPolicy {
        ExtensionPolicy::new(5, vec!["window_move", "window_focus_request"])
            .with("limits", json!({ "max_connections": 8 }))
            .with("socket_name", "x.sock")
    }

    #[test]
    fn the_module_holds_the_shared_values_and_merges_the_added_limits() {
        let value = policy().to_value();
        assert_eq!(value["protocol_version"], 5);
        assert_eq!(value["geometry"]["unmaximize_before_move"], true);
        assert_eq!(value["limits"]["max_frame_bytes"], MAX_FRAME_BYTES);
        assert_eq!(
            value["limits"]["max_windows_per_page"],
            MAX_WINDOWS_PER_PAGE
        );
        assert_eq!(value["limits"]["max_connections"], 8);
        assert_eq!(
            value["operations"]["announced"],
            json!(["window_move", "window_focus_request"])
        );
        assert_eq!(value["socket_name"], "x.sock");
        assert!(
            policy()
                .render_module()
                .starts_with("export const POLICY = {")
        );
    }

    #[test]
    fn the_script_header_declares_each_value_once_as_a_constant() {
        let header = policy().render_constants();
        assert!(header.contains("const UNMAXIMIZE_BEFORE_MOVE = true;\n"));
        assert!(header.contains("const PROTOCOL_VERSION = 5;\n"));
        assert!(header.contains(&format!(
            "const MAX_WINDOWS_PER_PAGE = {MAX_WINDOWS_PER_PAGE};\n"
        )));
        assert!(
            header.contains("const OPERATIONS = [\"window_move\",\"window_focus_request\"];\n")
        );
        assert!(header.contains("const SOCKET_NAME = \"x.sock\";\n"));
        assert_eq!(header.matches("const PROTOCOL_VERSION").count(), 1);
    }
}
