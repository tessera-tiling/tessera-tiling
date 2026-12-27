// SPDX-License-Identifier: GPL-3.0-or-later
//! The JSON Schema rendering of [`CONFIG_KEYS`].

use serde_json::{Map as JsonMap, Value as JsonValue, json};
use tessera_core::model::WindowRole;

use super::{CONFIG_KEYS, ConfigKey, KeyKind, ValueType};

/// Generates the JSON Schema (draft 2020-12) for Tessera configuration documents.
pub fn json_schema() -> String {
    let properties: JsonMap<String, JsonValue> = CONFIG_KEYS
        .iter()
        .map(|key| (key.key.to_string(), JsonValue::Object(property(key))))
        .collect();

    let layout_keys = tessera_core::actions::unbound_layout_ids()
        .collect::<Vec<_>>()
        .join("|");
    let mut binding = JsonMap::new();
    binding_property(None, &mut binding);
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://tesseratiling.app/schema/latest/config.json",
        "title": "Tessera Configuration",
        "description": "Configuration schema for Tessera, the XFCE/X11 tiling application.",
        "type": "object",
        "additionalProperties": true,
        "x-unknown-keys": "preserved-with-diagnostic",
        "patternProperties": { (format!("^({layout_keys})$")): binding },
        "properties": properties
    });

    let mut rendered = serde_json::to_string_pretty(&schema)
        .expect("serializing JSON schema to string must succeed");
    rendered.push('\n');
    rendered
}

/// The schema of one configuration key.
fn property(key: &ConfigKey) -> JsonMap<String, JsonValue> {
    let mut prop = JsonMap::new();
    prop.insert("description".into(), json!(key.doc));
    match key.value {
        ValueType::Bool => bool_property(key, &mut prop),
        ValueType::UnsignedInt { min, max } => {
            prop.insert("type".into(), json!("integer"));
            insert_bounds(&mut prop, min, max);
            if let Some(num) = key.default.and_then(|def| def.parse::<u64>().ok()) {
                prop.insert("default".into(), json!(num));
            }
        }
        ValueType::Float { min, max } => {
            prop.insert("type".into(), json!("number"));
            insert_bounds(&mut prop, min, max);
            if let Some(num) = key.default.and_then(|def| def.parse::<f64>().ok()) {
                prop.insert("default".into(), json!(num));
            }
        }
        ValueType::Str => {
            prop.insert("type".into(), json!("string"));
            insert_text_default(&mut prop, key);
        }
        ValueType::Enum(variants) => {
            prop.insert("type".into(), json!("string"));
            prop.insert("enum".into(), json!(variants));
            insert_text_default(&mut prop, key);
        }
        ValueType::List => list_property(key, &mut prop),
        ValueType::Map => map_property(key, &mut prop),
    }
    prop
}

fn bool_property(key: &ConfigKey, prop: &mut JsonMap<String, JsonValue>) {
    prop.insert("type".into(), json!("boolean"));
    match key.default {
        Some("true") => prop.insert("default".into(), json!(true)),
        Some("false") => prop.insert("default".into(), json!(false)),
        _ => None,
    };
}

fn insert_bounds<T: Into<JsonValue>>(
    prop: &mut JsonMap<String, JsonValue>,
    min: Option<T>,
    max: Option<T>,
) {
    if let Some(min) = min {
        prop.insert("minimum".into(), min.into());
    }
    if let Some(max) = max {
        prop.insert("maximum".into(), max.into());
    }
}

fn insert_text_default(prop: &mut JsonMap<String, JsonValue>, key: &ConfigKey) {
    if let Some(def) = key.default {
        prop.insert("default".into(), json!(def));
    }
}

fn list_property(key: &ConfigKey, prop: &mut JsonMap<String, JsonValue>) {
    prop.insert("type".into(), json!("array"));
    let items = match key.key {
        "workspace-assignments" => workspace_assignment_items(),
        "floating" => floating_items(),
        "profiles" => profile_items(),
        _ => json!({ "type": "string" }),
    };
    prop.insert("items".into(), items);
    if let Some(v) = key
        .default
        .and_then(|def| serde_json::from_str::<JsonValue>(def).ok())
    {
        prop.insert("default".into(), v);
    }
}

fn workspace_assignment_items() -> JsonValue {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string", "pattern": "\\S" },
            "window-titles": { "type": "array", "items": { "type": "string" } },
            "enabled": { "type": "boolean", "default": true },
            "workspace": { "anyOf": [
                { "type": "integer", "minimum": 0, "maximum": u32::MAX },
                { "const": "current" }
            ] },
            "monitor": {
                "type": "object",
                "properties": {
                    "key": { "type": "string", "pattern": "\\S" },
                    "name": { "type": "string", "pattern": "\\S" }
                },
                "required": ["key", "name"],
                "additionalProperties": true
            }
        },
        "required": ["id"],
        "anyOf": [{ "required": ["workspace"] }, { "required": ["monitor"] }],
        "additionalProperties": true
    })
}

fn profile_items() -> JsonValue {
    let strings = json!({ "type": "array", "items": { "type": "string" } });
    let globs = json!({ "type": "object", "additionalProperties": { "type": "string" } });
    let number = json!({ "type": "integer", "minimum": 0 });
    let flag = json!({ "type": "boolean" });
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "pattern": "^[a-z0-9-]{1,64}$" },
            "priority": {
                "type": "integer",
                "minimum": 0,
                "maximum": tessera_settings::PROFILE_PRIORITY_MAX,
                "default": 0
            },
            "when": {
                "type": "object",
                "properties": {
                    "outputs": {
                        "type": "object",
                        "properties": {
                            "connected-all": strings,
                            "connected-any": strings,
                            "count-at-least": number,
                            "count-at-most": number
                        },
                        "additionalProperties": false
                    },
                    "time": {
                        "type": "object",
                        "properties": {
                            "days": {
                                "type": "array",
                                "items": { "enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] }
                            },
                            "from": { "type": "string", "pattern": "^[0-9]{1,2}:[0-9]{2}$" },
                            "to": { "type": "string", "pattern": "^[0-9]{1,2}:[0-9]{2}$" }
                        },
                        "required": ["days", "from", "to"],
                        "additionalProperties": false
                    },
                    "focused-app": {
                        "type": "object",
                        "properties": {
                            "field": { "type": "string" },
                            "pattern": { "type": "string" }
                        },
                        "required": ["field", "pattern"],
                        "additionalProperties": false
                    },
                    "network": {
                        "type": "object",
                        "properties": {
                            "ssid": { "type": "string" },
                            "interface": { "type": "string" }
                        },
                        "additionalProperties": false
                    }
                },
                "additionalProperties": false
            },
            "set": {
                "type": "object",
                "properties": {
                    "layouts": strings,
                    "output-layouts": globs,
                    "window-margins": flag,
                    "smart-window-margins": flag,
                    "window-margin-size": number,
                    "screen-padding-top": number,
                    "screen-padding-right": number,
                    "screen-padding-bottom": number,
                    "screen-padding-left": number,
                    "window-max-count": number,
                    "rules-enabled": strings,
                    "rules-disabled": strings
                },
                "additionalProperties": false
            }
        },
        "required": ["name", "when"],
        "additionalProperties": false
    })
}

fn floating_items() -> JsonValue {
    let mut identity_fields: JsonMap<String, JsonValue> = crate::codec::IDENTITY_FIELD_ORDER
        .iter()
        .map(|field| ((*field).to_owned(), json!({ "type": "string" })))
        .collect();
    identity_fields.insert(
        "role".into(),
        json!({ "type": "string", "enum": WindowRole::ALL.map(WindowRole::as_str) }),
    );
    json!({
        "oneOf": [
            {
                "type": "string",
                "description": "Application bundle identifier or window class"
            },
            {
                "type": "object",
                "properties": {
                    "id": {
                        "type": ["string", "object"],
                        "description": "Legacy application identifier or rich application identity",
                        "properties": JsonValue::Object(identity_fields.clone()),
                        "minProperties": 1,
                        "additionalProperties": true
                    },
                    "window-titles": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Window title patterns that float"
                    },
                    "identity": {
                        "type": ["string", "object"],
                        "properties": JsonValue::Object(identity_fields),
                        "minProperties": 1,
                        "additionalProperties": true
                    },
                    "enabled": {
                        "type": "boolean",
                        "default": true,
                        "description": "Whether the rule applies to new windows; absent means enabled"
                    },
                    "role": {
                        "type": "string",
                        "enum": WindowRole::ALL.map(WindowRole::as_str)
                    }
                },
                "anyOf": [
                    { "required": ["id"] },
                    { "required": ["identity"] }
                ],
                "additionalProperties": true
            }
        ]
    })
}

fn map_property(key: &ConfigKey, prop: &mut JsonMap<String, JsonValue>) {
    if key.kind == KeyKind::Binding {
        binding_property(key.default, prop);
        return;
    }
    let additional = match key.key {
        "tessera-workspace-layouts" => workspace_layouts_entry(),
        "topology-profiles" => json!({
            "type": "object",
            "properties": {
                "workspace": { "type": "integer", "minimum": 0, "maximum": u32::MAX },
                "main-pane-ratio": main_ratio(),
                "workspace-ratios": {
                    "description": "Main pane ratios of the other workspaces by workspace number",
                    "type": "object",
                    "propertyNames": { "pattern": "^[0-9]+$" },
                    "additionalProperties": main_ratio()
                }
            }
        }),
        "tessera-output-layouts" => output_layouts_entry(),
        "tessera-desktops" => json!({ "type": "integer", "minimum": 0 }),
        "tessera-layout-suggestions" => json!({
            "type": "array",
            "items": {
                "type": "string",
                "enum": ["portrait", "standard", "ultrawide", "super-ultrawide", "large"]
            },
            "description": "Output classes whose layout suggestion was dismissed for this output"
        }),
        _ => json!(true),
    };
    prop.insert("type".into(), json!("object"));
    prop.insert("additionalProperties".into(), additional);
}

fn binding_property(default: Option<&str>, prop: &mut JsonMap<String, JsonValue>) {
    prop.insert(
        "anyOf".into(),
        json!([
            {
                "type": "boolean",
                "const": false,
                "description": "Explicitly disable this shortcut command"
            },
            {
                "type": "object",
                "properties": {
                    "mod": {
                        "type": "string",
                        "description": "Modifier group name (e.g. mod1, mod2, mod3, mod4)"
                    },
                    "key": {
                        "type": "string",
                        "description": "Key name (e.g. space, return, a, left)"
                    }
                },
                "required": ["mod", "key"],
                "additionalProperties": true
            }
        ]),
    );
    if let Some(def) = default {
        if def == "false" {
            prop.insert("default".into(), json!(false));
        } else if let Ok(v) = serde_json::from_str::<JsonValue>(def) {
            prop.insert("default".into(), v);
        }
    }
}

fn main_ratio() -> JsonValue {
    json!({
        "type": "number",
        "minimum": tessera_core::commands::MIN_MAIN_RATIO,
        "maximum": tessera_core::commands::MAX_MAIN_RATIO
    })
}

/// A layout key, or a mapping that also carries its layout options.
fn layout_entry(description: &str) -> JsonValue {
    json!({
        "description": description,
        "oneOf": [
            { "type": "string" },
            {
                "type": "object",
                "properties": {
                    "layout": { "type": "string" },
                    "main-pane-ratio": main_ratio(),
                    "main-pane-count": { "type": "integer", "minimum": 1 },
                    "custom-layout": {
                        "type": "string",
                        "description": "Custom layout in force; `layout` is used without it"
                    }
                },
                "required": ["layout"],
                "additionalProperties": true
            }
        ]
    })
}

fn output_layouts_entry() -> JsonValue {
    let mut output = layout_entry(
        "Layout of an output: a layout key, or a mapping that also carries its layout options. The entry `*` is the one of every output",
    );
    output["oneOf"][1]["properties"]["bsp-splits"] = json!({
        "type": "object",
        "description": "In the entry `*`: remembered split positions per workspace index and output connector name, as in `0/DP-1`",
        "additionalProperties": { "type": "array", "items": { "type": "integer", "minimum": 0 } }
    });
    output["oneOf"][1]["properties"]["bsp-flipped"] = json!({
        "type": "object",
        "description": "In the entry `*`: which BSP splits are flipped, keyed like `bsp-splits`",
        "additionalProperties": { "type": "array", "items": { "type": "boolean" } }
    });
    output
}

fn workspace_layouts_entry() -> JsonValue {
    let mut workspace = layout_entry(
        "Layout of a workspace: a layout key, or a mapping that also carries its layout options and per-output layouts",
    );
    workspace["oneOf"][1]["properties"]["outputs"] = json!({
        "type": "object",
        "description": "Layouts of the workspace per output connector name",
        "additionalProperties": layout_entry(
            "Layout of the workspace on one output: a layout key, or a mapping that also carries its layout options",
        )
    });
    workspace["oneOf"][1]["properties"]["bsp-splits"] = json!({
        "type": "object",
        "description": "Remembered BSP split positions per output connector name, in thousandths, pre-order",
        "additionalProperties": { "type": "array", "items": { "type": "integer", "minimum": 0 } }
    });
    workspace["oneOf"][1]["properties"]["bsp-flipped"] = json!({
        "type": "object",
        "description": "Which BSP splits are flipped, per output connector name, one flag for each split in the order of `bsp-splits`",
        "additionalProperties": { "type": "array", "items": { "type": "boolean" } }
    });
    workspace
}
