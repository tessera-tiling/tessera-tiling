// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// The tool registry: schemas, argument parsing and core-bound constants.

use serde_json::{Value, json};
use tessera_control::{MAX_MUTATE_BATCH, Request};
use tessera_core::commands::{MAX_MAIN_RATIO, MIN_MAIN_RATIO};
use tessera_core::geometry::{CardinalDirection, Direction};
use tessera_core::mcp::{Basis, RejectCode, ToolClass, UnconfirmedReason};
use tessera_core::{Command, layout::LayoutId};
use tessera_mcp::tools::{registry, tool};

#[test]
fn names_are_unique_and_snake_case() {
    let mut seen = std::collections::BTreeSet::new();
    for spec in registry() {
        assert!(seen.insert(spec.name), "duplicate {}", spec.name);
        assert!(
            spec.name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{}",
            spec.name
        );
    }
}

#[test]
fn every_schema_rejects_unknown_fields() {
    for spec in registry() {
        let schema = (spec.input_schema)();
        assert_eq!(schema["type"], "object", "{}", spec.name);
        assert_eq!(
            schema["additionalProperties"],
            json!(false),
            "{}",
            spec.name
        );
        assert!(
            spec.build(&json!({"bogus": 1})).is_err(),
            "{} accepted an unknown key",
            spec.name
        );
    }
}

#[test]
fn mutating_class_matches_the_request_kind() {
    for spec in registry() {
        let sample = common::sample_arguments(spec.name);
        let request = spec
            .build(&sample)
            .unwrap_or_else(|e| panic!("{}: {e:?}", spec.name));
        let mutates = matches!(
            request,
            Request::Agent(tessera_control::AgentRequest::Mutate { .. })
                | Request::Agent(tessera_control::AgentRequest::MutateBatch(_))
                | Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(_))
                | Request::Agent(tessera_control::AgentRequest::RestoreLastArrangement)
        );
        assert_eq!(mutates, spec.class == ToolClass::Mutate, "{}", spec.name);
    }
}

#[test]
fn set_main_ratio_enforces_the_core_bounds() {
    let spec = tool("set_main_ratio").unwrap();
    for bad in [0.04, 0.96, f64::MAX] {
        assert!(spec.build(&json!({"ratio": bad})).is_err(), "{bad}");
    }
    for (good, expected) in [
        (MIN_MAIN_RATIO, MIN_MAIN_RATIO),
        (MAX_MAIN_RATIO, MAX_MAIN_RATIO),
    ] {
        assert_eq!(
            spec.build(&json!({"ratio": good})).unwrap(),
            Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "set_main_ratio",
                command: Command::SetMainPaneRatio(expected)
            })
        );
    }
    assert!(spec.build(&json!({"ratio": "0.5"})).is_err());
}

#[test]
fn direction_is_the_core_enum() {
    let spec = tool("focus_direction").unwrap();
    // No wildcard: a new `Direction` variant breaks the build here.
    let all = [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
        Direction::Clockwise,
        Direction::CounterClockwise,
    ];
    let mut wire_names = Vec::new();
    for d in all {
        let (name, expected) = match d {
            Direction::Up => ("up", Command::FocusCardinal(CardinalDirection::Up)),
            Direction::Down => ("down", Command::FocusCardinal(CardinalDirection::Down)),
            Direction::Left => ("left", Command::FocusCardinal(CardinalDirection::Left)),
            Direction::Right => ("right", Command::FocusCardinal(CardinalDirection::Right)),
            Direction::Clockwise => ("clockwise", Command::Focus(Direction::Clockwise)),
            Direction::CounterClockwise => (
                "counter_clockwise",
                Command::Focus(Direction::CounterClockwise),
            ),
        };
        wire_names.push(name);
        assert_eq!(
            spec.build(&json!({"direction": name})).unwrap(),
            Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: spec.name,
                command: expected
            })
        );
    }
    let schema = (spec.input_schema)();
    let mut advertised: Vec<&str> = schema["properties"]["direction"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    advertised.sort_unstable();
    wire_names.sort_unstable();
    assert_eq!(advertised, wire_names);
    assert!(spec.build(&json!({"direction": "Up"})).is_err());
    assert!(spec.build(&json!({"direction": "diagonal"})).is_err());
}

#[test]
fn layout_enum_is_every_core_layout() {
    let schema = (tool("select_layout").unwrap().input_schema)();
    let advertised: Vec<&str> = schema["properties"]["layout"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let core: Vec<&str> = LayoutId::ALL.iter().map(|l| l.key()).collect();
    assert_eq!(advertised, core);
}

#[test]
fn identifiers_must_be_non_negative_integers() {
    let spec = tool("focus_window").unwrap();
    for bad in [json!(-1), json!(1.5), json!("1"), Value::Null] {
        assert!(spec.build(&json!({"window": bad})).is_err(), "{bad}");
    }
    assert!(spec.build(&json!({})).is_err(), "missing required field");
}

#[test]
fn swap_windows_rejects_a_window_swapped_with_itself() {
    let spec = tool("swap_windows").unwrap();
    assert!(spec.build(&json!({"left": 1, "right": 2})).is_ok());
    assert!(spec.build(&json!({"left": 1, "right": 1})).is_err());
}

#[test]
fn every_tool_schema_is_built_from_its_arg_table() {
    for spec in registry() {
        let schema = (spec.input_schema)();
        let mut properties: Vec<&str> = schema["properties"]
            .as_object()
            .expect("schema properties must be an object")
            .keys()
            .map(String::as_str)
            .collect();
        let mut table: Vec<&str> = spec.args.iter().map(|arg| arg.name).collect();
        properties.sort_unstable();
        table.sort_unstable();
        assert_eq!(properties, table, "{}", spec.name);

        let mut required: Vec<&str> = schema["required"]
            .as_array()
            .expect("schema required must be an array")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let mut table_required: Vec<&str> = spec
            .args
            .iter()
            .filter(|arg| arg.required)
            .map(|arg| arg.name)
            .collect();
        required.sort_unstable();
        table_required.sort_unstable();
        assert_eq!(required, table_required, "{}", spec.name);

        let sample = common::sample_arguments(spec.name);
        let sample = sample.as_object().expect("sample arguments are an object");
        for key in sample.keys() {
            assert!(
                table.contains(&key.as_str()),
                "{} sample key `{key}`",
                spec.name
            );
        }
        for key in &table_required {
            assert!(
                sample.contains_key(*key),
                "{} sample misses `{key}`",
                spec.name
            );
        }
    }
}

#[test]
fn a_missing_required_argument_is_rejected_before_the_tool_runs() {
    for spec in registry()
        .iter()
        .filter(|spec| spec.args.iter().any(|a| a.required))
    {
        assert!(spec.build(&json!({})).is_err(), "{}", spec.name);
    }
}

#[test]
fn custom_layout_key_must_be_a_non_empty_bounded_string() {
    use tessera_control::Request;
    let spec = tool("select_custom_layout").unwrap();
    assert_eq!(
        spec.build(&json!({"key": "spiral"})).unwrap(),
        Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(
            "spiral".into()
        ))
    );
    for bad in [
        json!({}),
        json!({"key": ""}),
        json!({"key": 3}),
        json!({"key": "a".repeat(256)}),
    ] {
        assert!(spec.build(&bad).is_err(), "{bad}");
    }
    assert!(spec.build(&json!({"key": "x", "extra": 1})).is_err());
}

#[test]
fn read_tools_are_always_idempotent() {
    for spec in registry().iter().filter(|s| s.class == ToolClass::Read) {
        assert!(
            spec.idempotent,
            "read tool {} must be idempotent",
            spec.name
        );
    }
}

#[test]
fn every_tool_has_a_closed_typed_output_schema() {
    for spec in registry() {
        let schema = (spec.output_schema)();
        let name = spec.name;
        assert!(
            schema.get("properties").is_some() || schema.get("oneOf").is_some(),
            "{name}: untyped output schema"
        );
        if name == "get_capabilities" {
            // Operation flags are named by the backend: only booleans may extend it.
            assert_eq!(schema["additionalProperties"]["type"], "boolean");
        } else if schema.get("oneOf").is_some() {
            for branch in schema["oneOf"].as_array().unwrap() {
                assert_eq!(branch["additionalProperties"], json!(false), "{name}");
            }
        } else {
            assert_eq!(schema["additionalProperties"], json!(false), "{name}");
        }
    }
}

/// The schema is closed: a field the view has and the schema lacks makes a client that checks
/// answers refuse every one of them.
#[test]
fn state_output_schema_matches_the_serialized_view() {
    use tessera_control::{OutputLayoutView, StateView};
    let keys = |value: &Value| -> Vec<String> {
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    };
    let schema = (tool("get_tiling_state").unwrap().output_schema)();
    let view = StateView::new(&tessera_core::model::Session::default());
    assert_eq!(
        keys(&schema["properties"]),
        keys(&serde_json::to_value(view).unwrap())
    );

    let row = OutputLayoutView {
        id: 1,
        layout: "wide".to_owned(),
        main_ratio: 0.5,
        main_pane_count: 1,
    };
    let row_schema = &schema["properties"]["outputs"]["items"];
    let row_schema = row_schema["$ref"].as_str().map_or(row_schema, |path| {
        schema.pointer(path.trim_start_matches('#')).unwrap()
    });
    assert_eq!(
        keys(&row_schema["properties"]),
        keys(&serde_json::to_value(row).unwrap())
    );
}

#[test]
fn mutation_output_schema_lists_every_reject_code() {
    let schema = (tool("select_layout").unwrap().output_schema)().to_string();
    for code in [
        "policy_denied",
        "rate_limited",
        "invalid_argument",
        "busy",
        "backend_failed",
    ] {
        assert!(schema.contains(code), "{code}");
    }
}

/// The schema enums that `render.rs` builds mirror the core's outcome
/// vocabulary. A new core variant breaks this test.
#[test]
fn the_mutation_schema_enums_mirror_the_core_outcome_vocabulary() {
    let schema = (tool("select_layout").unwrap().output_schema)();
    let defs = &schema["$defs"];
    assert_eq!(
        schema_enum(defs, "RejectCodeOut"),
        core_enum(RejectCode::ALL),
        "RejectCodeOut must list every core RejectCode"
    );
    assert_eq!(
        schema_enum(defs, "BasisOut"),
        core_enum(Basis::ALL),
        "BasisOut must list every core Basis"
    );
    assert_eq!(
        schema_enum(defs, "UnconfirmedReasonOut"),
        core_enum(UnconfirmedReason::ALL),
        "UnconfirmedReasonOut must list every core UnconfirmedReason"
    );
}

/// The values the schema declares for one of its enums, sorted.
fn schema_enum(defs: &Value, name: &str) -> Vec<String> {
    let mut values = defs[name]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{name} has no enum"))
        .iter()
        .map(|value| value.as_str().expect("a string").to_owned())
        .collect::<Vec<_>>();
    values.sort();
    values
}

/// The wire names of the core variants, sorted.
fn core_enum<T: serde::Serialize>(variants: &[T]) -> Vec<String> {
    let mut names = variants
        .iter()
        .map(|variant| {
            serde_json::to_value(variant)
                .expect("a JSON value")
                .as_str()
                .expect("a string")
                .to_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn navigation_zoom_and_presentation_tools_have_closed_schemas_and_build_expected_commands() {
    let cases = [
        ("toggle_zoom_focused", json!({}), Command::ToggleZoomFocused),
        (
            "focus_direction",
            json!({"direction": "left"}),
            Command::FocusCardinal(CardinalDirection::Left),
        ),
        (
            "swap_direction",
            json!({"direction": "right"}),
            Command::SwapCardinal(CardinalDirection::Right),
        ),
        (
            "focus_previous_window",
            json!({}),
            Command::FocusPreviousWindow,
        ),
        (
            "select_previous_workspace",
            json!({}),
            Command::SelectPreviousWorkspace,
        ),
        (
            "toggle_presentation_mode",
            json!({}),
            Command::TogglePresentationMode,
        ),
        (
            "save_preset",
            json!({"name": "coding"}),
            Command::SavePreset("coding".into()),
        ),
        (
            "apply_preset",
            json!({"name": "coding"}),
            Command::ApplyPreset("coding".into()),
        ),
        ("equalize_splits", json!({}), Command::EqualizeSplits),
        ("flip_bsp_split", json!({}), Command::FlipBspSplit),
        (
            "set_main_pane_count",
            json!({"count": 2}),
            Command::SetMainPaneCount(2),
        ),
        (
            "focus_same_app",
            json!({}),
            Command::FocusNextSameApp { forward: true },
        ),
        (
            "focus_same_app",
            json!({"forward": false}),
            Command::FocusNextSameApp { forward: false },
        ),
        (
            "save_focused_window_rule",
            json!({}),
            Command::SaveFocusedWindowRule,
        ),
    ];

    for (name, args, expected) in cases {
        let spec = tool(name).unwrap_or_else(|| panic!("missing tool {name}"));
        let schema = (spec.input_schema)();
        assert_eq!(schema["additionalProperties"], json!(false), "{name}");
        assert_eq!(
            spec.build(&args).unwrap(),
            Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: spec.name,
                command: expected
            })
        );
        assert!(
            spec.build(&json!({"unexpected": true})).is_err(),
            "{name} must reject unknown arguments"
        );
    }
}

#[test]
fn presets_and_batch_tools_have_closed_schemas_and_bounds() {
    let list_spec = tool("list_presets").expect("missing list_presets");
    assert_eq!(list_spec.class, ToolClass::Read);
    assert_eq!(
        list_spec.build(&json!({})).unwrap(),
        Request::Read(tessera_control::ReadRequest::ReadPresets)
    );
    assert!(list_spec.build(&json!({"extra": 1})).is_err());

    let count_spec = tool("set_main_pane_count").unwrap();
    assert!(count_spec.build(&json!({"count": 0})).is_err());
    assert!(count_spec.build(&json!({"count": -1})).is_err());

    let save_spec = tool("save_preset").unwrap();
    assert!(save_spec.build(&json!({"name": "   "})).is_err());

    let batch_spec = tool("apply_batch").expect("missing apply_batch");
    assert_eq!(batch_spec.class, ToolClass::Mutate);
    let schema = (batch_spec.input_schema)();
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(
        schema["properties"]["commands"]["items"]["additionalProperties"],
        json!(false)
    );
    assert_eq!(
        batch_spec
            .build(&json!({
                "commands": [
                    {"tool": "select_layout", "arguments": {"layout": "tall"}},
                    {"tool": "equalize_splits"}
                ]
            }))
            .unwrap(),
        Request::Agent(tessera_control::AgentRequest::MutateBatch(vec![
            ("select_layout", Command::SelectLayout(LayoutId::Tall)),
            ("equalize_splits", Command::EqualizeSplits),
        ]))
    );
    assert!(batch_spec.build(&json!({"commands": []})).is_err());
    let too_many: Vec<Value> = (0..=MAX_MUTATE_BATCH)
        .map(|_| json!({"tool": "focus_main"}))
        .collect();
    assert!(batch_spec.build(&json!({"commands": too_many})).is_err());
    assert!(
        batch_spec
            .build(&json!({"commands": [{"tool": "get_tiling_state"}]}))
            .is_err(),
        "read tools must be rejected in apply_batch"
    );
    assert!(
        batch_spec
            .build(&json!({"commands": [{"tool": "apply_batch"}]}))
            .is_err(),
        "nested apply_batch must be rejected"
    );
    assert!(
        batch_spec
            .build(&json!({"commands": [{"tool": "focus_main", "extra": 1}]}))
            .is_err(),
        "unknown item keys must be rejected"
    );
}

/// Each layout tool can name the one output it changes; without a name it acts as before.
#[test]
fn a_layout_tool_changes_the_output_it_names() {
    for (name, mut arguments, command) in [
        (
            "select_layout",
            json!({"layout": "wide"}),
            Command::SelectLayout(LayoutId::Wide),
        ),
        (
            "cycle_layout",
            json!({}),
            Command::CycleLayout { forward: true },
        ),
        (
            "set_main_ratio",
            json!({"ratio": 0.6}),
            Command::SetMainPaneRatio(0.6),
        ),
        (
            "adjust_main_pane",
            json!({"direction": "expand"}),
            Command::ExpandMain,
        ),
        (
            "adjust_main_pane",
            json!({"direction": "shrink"}),
            Command::ShrinkMain,
        ),
        (
            "set_main_pane_count",
            json!({"count": 2}),
            Command::SetMainPaneCount(2),
        ),
    ] {
        let spec = tool(name).unwrap();
        let mutate = |command| {
            Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: name,
                command,
            })
        };
        assert_eq!(spec.build(&arguments), Ok(mutate(command.clone())));

        arguments["output"] = json!(1);
        let named = Command::OnOutput {
            output: tessera_core::OutputId::new(1),
            command: Box::new(command),
        };
        assert_eq!(spec.build(&arguments), Ok(mutate(named)));

        arguments["output"] = json!("B");
        assert!(spec.build(&arguments).is_err(), "{name}");
    }
}
