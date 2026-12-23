// SPDX-License-Identifier: Elastic-2.0
//! The tool registry: one static table whose per-tool argument table drives
//! both the JSON schema and the unknown/missing-key checks of the argument
//! parsing that turns a `tools/call` into a [`Request`]. The static table
//! itself lives in [`registry`].
//!
//! Every schema is closed (`additionalProperties: false`) and `build` rejects
//! unknown keys too, from the same table.

use serde_json::{Map, Value, json};
use tessera_core::commands::{MAX_MAIN_RATIO, MIN_MAIN_RATIO, WorkspaceTarget};
use tessera_core::geometry::{CardinalDirection, Direction};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::mcp::ToolClass;
use tessera_core::{Command, OutputId, WorkspaceId};

use tessera_control::{MAX_MUTATE_BATCH, ReadRequest, Request};
pub const TOOL_LIST_WINDOWS: &str = "list_windows";
pub const TOOL_SET_MAIN_RATIO: &str = "set_main_ratio";
pub const TOOL_SET_TILING: &str = "set_tiling";
pub const TOOL_SET_WINDOW_STICKY: &str = "set_window_sticky";

mod registry;

use registry::{
    BATCH, CUSTOM_LAYOUT, CYCLE_LAYOUT, DIRECTION, FORWARD, LAYOUT, MAIN_PANE, MAIN_PANE_COUNT,
    MAIN_RATIO, MOVE_TO_OUTPUT, MOVE_TO_WORKSPACE, NO_ARGS, PRESET_NAME, REGISTRY, SWAP_WINDOWS,
    THROW_WORKSPACE, TILING, WINDOW,
};

/// A rejected argument: the text goes to the agent, never to a log with titles.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ArgError(pub String);

pub struct ToolSpec {
    pub name: &'static str,
    pub class: ToolClass,
    pub subject: &'static str,
    pub needs_workspaces: bool,
    pub name_text_id: &'static str,
    pub page_text_id: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgSpec],
    pub idempotent: bool,
    pub input_schema: fn() -> Value,
    /// Closed schema of `structuredContent`, derived from typed structs.
    pub output_schema: fn() -> Value,
    build: fn(&Value) -> Result<Parsed, ArgError>,
}

enum Parsed {
    Read(ReadRequest),
    Mutate(Command),
    MutateBatch(Vec<(&'static str, Command)>),
    SelectCustomLayout(String),
    RestoreLastArrangement,
}
impl ToolSpec {
    pub fn build(&self, value: &Value) -> Result<Request, ArgError> {
        use tessera_control::AgentRequest;
        Ok(match (self.build)(value)? {
            Parsed::Read(read) => Request::Read(read),
            Parsed::Mutate(command) => Request::Agent(AgentRequest::Mutate {
                tool: self.name,
                command,
            }),
            Parsed::MutateBatch(steps) => Request::Agent(AgentRequest::MutateBatch(steps)),
            Parsed::SelectCustomLayout(key) => {
                Request::Agent(AgentRequest::SelectCustomLayout(key))
            }
            Parsed::RestoreLastArrangement => Request::Agent(AgentRequest::RestoreLastArrangement),
        })
    }
}
pub fn registry() -> &'static [ToolSpec] {
    REGISTRY
}

pub fn tool(name: &str) -> Option<&'static ToolSpec> {
    REGISTRY.iter().find(|spec| spec.name == name)
}

const DIRECTIONS: [(&str, Direction); 6] = [
    ("up", Direction::Up),
    ("down", Direction::Down),
    ("left", Direction::Left),
    ("right", Direction::Right),
    ("clockwise", Direction::Clockwise),
    ("counter_clockwise", Direction::CounterClockwise),
];

/// What one argument looks like on the wire; the schema is derived from it.
#[derive(Clone, Copy)]
pub enum ArgKind {
    Id(&'static str),
    Bool,
    Ratio,
    CustomKey,
    PresetName,
    MainPaneCount,
    Layout,
    Direction,
    MainPane,
    Workspace,
    BatchCommands,
}

/// One declared argument: the single source for the schema and the parser's key checks.
#[derive(Clone, Copy)]
pub struct ArgSpec {
    pub name: &'static str,
    pub kind: ArgKind,
    pub required: bool,
}

impl ArgKind {
    fn schema(self) -> Value {
        match self {
            Self::Id(what) => json!({"type": "integer", "minimum": 0, "description": what}),
            Self::Bool => json!({"type": "boolean"}),
            Self::Ratio => {
                json!({"type": "number", "minimum": MIN_MAIN_RATIO, "maximum": MAX_MAIN_RATIO})
            }
            Self::CustomKey => {
                json!({"type": "string", "minLength": 1, "maxLength": MAX_CUSTOM_LAYOUT_KEY})
            }
            Self::PresetName => {
                json!({"type": "string", "minLength": 1, "maxLength": MAX_PRESET_NAME})
            }
            Self::MainPaneCount => json!({"type": "integer", "minimum": 1}),
            Self::Layout => {
                let keys: Vec<_> = LayoutId::ALL.iter().map(|layout| layout.key()).collect();
                json!({"type": "string", "enum": keys})
            }
            Self::Direction => {
                let names: Vec<_> = DIRECTIONS.iter().map(|(name, _)| *name).collect();
                json!({"type": "string", "enum": names})
            }
            Self::MainPane => json!({"type": "string", "enum": ["expand", "shrink"]}),
            Self::Workspace => json!({"oneOf": [
                {"type": "integer", "minimum": 0},
                {"type": "string", "enum": ["left", "right"]},
            ]}),
            Self::BatchCommands => {
                let tools: Vec<_> = REGISTRY
                    .iter()
                    .filter(|spec| {
                        spec.class == ToolClass::Mutate
                            && !matches!(
                                spec.name,
                                "apply_batch" | "select_custom_layout" | "restore_last_arrangement"
                            )
                    })
                    .map(|spec| spec.name)
                    .collect();
                json!({
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_MUTATE_BATCH,
                    "items": {
                        "type": "object",
                        "properties": {
                            "tool": {"type": "string", "enum": tools},
                            "arguments": {"type": "object"},
                        },
                        "required": ["tool"],
                        "additionalProperties": false,
                    },
                })
            }
        }
    }
}

fn schema(args: &[ArgSpec]) -> Value {
    let properties: Map<String, Value> = args
        .iter()
        .map(|arg| (arg.name.to_owned(), arg.kind.schema()))
        .collect();
    let required: Vec<_> = args.iter().filter(|a| a.required).map(|a| a.name).collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// Argument reader that refuses anything the schema does not declare.
struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    fn new(value: &'a Value, table: &[ArgSpec]) -> Result<Self, ArgError> {
        let map = value
            .as_object()
            .ok_or_else(|| ArgError("arguments must be an object".into()))?;
        if let Some(key) = map
            .keys()
            .find(|key| table.iter().all(|arg| arg.name != key.as_str()))
        {
            return Err(ArgError(format!("unknown argument `{key}`")));
        }
        match table
            .iter()
            .find(|arg| arg.required && !map.contains_key(arg.name))
        {
            Some(arg) => Err(ArgError(format!("missing argument `{}`", arg.name))),
            None => Ok(Self(map)),
        }
    }

    fn get(&self, key: &str) -> Result<&'a Value, ArgError> {
        self.0
            .get(key)
            .ok_or_else(|| ArgError(format!("missing argument `{key}`")))
    }

    fn bool(&self, key: &str) -> Result<bool, ArgError> {
        self.get(key)?
            .as_bool()
            .ok_or_else(|| ArgError(format!("`{key}` must be a boolean")))
    }

    fn uint(&self, key: &str) -> Result<u64, ArgError> {
        self.get(key)?
            .as_u64()
            .ok_or_else(|| ArgError(format!("`{key}` must be a non-negative integer")))
    }

    fn uint32(&self, key: &str) -> Result<u32, ArgError> {
        u32::try_from(self.uint(key)?).map_err(|_| ArgError(format!("`{key}` is out of range")))
    }

    fn window(&self, key: &str) -> Result<WindowId, ArgError> {
        self.uint(key).map(WindowId::new)
    }

    fn str(&self, key: &str) -> Result<&'a str, ArgError> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| ArgError(format!("`{key}` must be a string")))
    }

    /// `command`, on the output the caller names or, without one, on the current output.
    fn on_output(&self, command: Command) -> Result<Parsed, ArgError> {
        if !self.0.contains_key("output") {
            return Ok(Parsed::Mutate(command));
        }
        Ok(Parsed::Mutate(Command::OnOutput {
            output: OutputId::new(self.uint32("output")?),
            command: Box::new(command),
        }))
    }

    fn direction(&self) -> Result<Direction, ArgError> {
        let name = self.str("direction")?;
        DIRECTIONS
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, direction)| *direction)
            .ok_or_else(|| ArgError(format!("unknown direction `{name}`")))
    }
}

fn read(request: ReadRequest, value: &Value) -> Result<Parsed, ArgError> {
    Args::new(value, NO_ARGS)?;
    Ok(Parsed::Read(request))
}

fn mutate(command: Command, value: &Value) -> Result<Parsed, ArgError> {
    Args::new(value, NO_ARGS)?;
    Ok(Parsed::Mutate(command))
}

fn window_flag(
    value: &Value,
    table: &[ArgSpec],
    flag: &str,
    make: fn(WindowId, bool) -> Command,
) -> Result<Parsed, ArgError> {
    let args = Args::new(value, table)?;
    Ok(Parsed::Mutate(make(
        args.window("window")?,
        args.bool(flag)?,
    )))
}

fn workspace_target(value: &Value) -> Result<WorkspaceTarget, ArgError> {
    match value {
        Value::String(name) if name == "left" => Ok(WorkspaceTarget::Left),
        Value::String(name) if name == "right" => Ok(WorkspaceTarget::Right),
        other => other
            .as_u64()
            .and_then(|index| u32::try_from(index).ok())
            .map(WorkspaceTarget::Index)
            .ok_or_else(|| {
                ArgError("`workspace` must be \"left\", \"right\" or a zero-based index".into())
            }),
    }
}

fn set_main_ratio(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, MAIN_RATIO)?;
    let ratio = args
        .get("ratio")?
        .as_f64()
        .ok_or_else(|| ArgError("`ratio` must be a number".into()))?;
    if !(MIN_MAIN_RATIO..=MAX_MAIN_RATIO).contains(&ratio) {
        return Err(ArgError(format!(
            "ratio must be within {MIN_MAIN_RATIO}..={MAX_MAIN_RATIO}"
        )));
    }
    args.on_output(Command::SetMainPaneRatio(ratio))
}

fn select_layout(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, LAYOUT)?;
    let key = args.str("layout")?;
    let layout =
        LayoutId::from_key(key).ok_or_else(|| ArgError(format!("unknown layout `{key}`")))?;
    args.on_output(Command::SelectLayout(layout))
}

/// Longest custom layout key accepted: a script file stem, which no file system allows to be longer.
const MAX_CUSTOM_LAYOUT_KEY: usize = 255;
const MAX_PRESET_NAME: usize = 255;

fn select_custom_layout(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, CUSTOM_LAYOUT)?;
    let key = args.str("key")?;
    if key.is_empty() || key.len() > MAX_CUSTOM_LAYOUT_KEY {
        return Err(ArgError(format!(
            "`key` must be 1 to {MAX_CUSTOM_LAYOUT_KEY} bytes"
        )));
    }
    Ok(Parsed::SelectCustomLayout(key.to_owned()))
}

fn cycle_layout(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, CYCLE_LAYOUT)?;
    let forward = if args.0.contains_key("forward") {
        args.bool("forward")?
    } else {
        true
    };
    args.on_output(Command::CycleLayout { forward })
}

fn adjust_main_pane(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, MAIN_PANE)?;
    match args.str("direction")? {
        "expand" => args.on_output(Command::ExpandMain),
        "shrink" => args.on_output(Command::ShrinkMain),
        other => Err(ArgError(format!("unknown direction `{other}`"))),
    }
}

fn focus_direction(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, DIRECTION)?;
    let command = match args.direction()? {
        Direction::Up => Command::FocusCardinal(CardinalDirection::Up),
        Direction::Down => Command::FocusCardinal(CardinalDirection::Down),
        Direction::Left => Command::FocusCardinal(CardinalDirection::Left),
        Direction::Right => Command::FocusCardinal(CardinalDirection::Right),
        Direction::Clockwise => Command::Focus(Direction::Clockwise),
        Direction::CounterClockwise => Command::Focus(Direction::CounterClockwise),
    };
    Ok(Parsed::Mutate(command))
}

fn swap_direction(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, DIRECTION)?;
    let command = match args.direction()? {
        Direction::Up => Command::SwapCardinal(CardinalDirection::Up),
        Direction::Down => Command::SwapCardinal(CardinalDirection::Down),
        Direction::Left => Command::SwapCardinal(CardinalDirection::Left),
        Direction::Right => Command::SwapCardinal(CardinalDirection::Right),
        Direction::Clockwise => Command::Swap(Direction::Clockwise),
        Direction::CounterClockwise => Command::Swap(Direction::CounterClockwise),
    };
    Ok(Parsed::Mutate(command))
}

fn preset_name(value: &Value, make: fn(String) -> Command) -> Result<Parsed, ArgError> {
    let args = Args::new(value, PRESET_NAME)?;
    let name = args.str("name")?.trim();
    if name.is_empty() || name.len() > MAX_PRESET_NAME {
        return Err(ArgError(format!(
            "`name` must be 1 to {MAX_PRESET_NAME} bytes"
        )));
    }
    Ok(Parsed::Mutate(make(name.to_owned())))
}

fn set_main_pane_count(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, MAIN_PANE_COUNT)?;
    let raw = args.uint("count")?;
    let count = usize::try_from(raw)
        .ok()
        .filter(|&c| c >= 1)
        .ok_or_else(|| ArgError("`count` must be at least 1".into()))?;
    args.on_output(Command::SetMainPaneCount(count))
}

fn focus_same_app(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, FORWARD)?;
    let forward = if args.0.contains_key("forward") {
        args.bool("forward")?
    } else {
        true
    };
    Ok(Parsed::Mutate(Command::FocusNextSameApp { forward }))
}

const BATCH_ITEM: &[ArgSpec] = &[
    ArgSpec {
        name: "tool",
        kind: ArgKind::CustomKey,
        required: true,
    },
    ArgSpec {
        name: "arguments",
        kind: ArgKind::Bool,
        required: false,
    },
];

fn apply_batch(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, BATCH)?;
    let items = args
        .get("commands")?
        .as_array()
        .ok_or_else(|| ArgError("`commands` must be an array".into()))?;
    if items.is_empty() || items.len() > MAX_MUTATE_BATCH {
        return Err(ArgError(format!(
            "`commands` must contain 1 to {MAX_MUTATE_BATCH} entries"
        )));
    }
    let mut commands = Vec::with_capacity(items.len());
    for item in items {
        let item_args = Args::new(item, BATCH_ITEM)?;
        let name = item_args.str("tool")?;
        let step_arguments = match item_args.0.get("arguments") {
            Some(val) if val.is_object() => val.clone(),
            Some(_) => {
                return Err(ArgError("`arguments` must be an object".into()));
            }
            None => Value::Object(Map::new()),
        };
        let spec = tool(name)
            .filter(|spec| spec.class == ToolClass::Mutate)
            .ok_or_else(|| ArgError(format!("unknown mutating tool `{name}`")))?;
        match (spec.build)(&step_arguments)? {
            Parsed::Mutate(command) => commands.push((spec.name, command)),
            _ => {
                return Err(ArgError(format!(
                    "`{name}` cannot be used inside `apply_batch`"
                )));
            }
        }
    }
    Ok(Parsed::MutateBatch(commands))
}

fn swap_windows(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, SWAP_WINDOWS)?;
    let (left, right) = (args.window("left")?, args.window("right")?);
    if left == right {
        return Err(ArgError(
            "`left` and `right` must be different windows".into(),
        ));
    }
    Ok(Parsed::Mutate(Command::SwapWindows { left, right }))
}

fn move_window_to_output(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, MOVE_TO_OUTPUT)?;
    Ok(Parsed::Mutate(Command::MoveWindowToOutput {
        window: args.window("window")?,
        output: OutputId::new(args.uint32("output")?),
    }))
}

fn move_window_to_workspace(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, MOVE_TO_WORKSPACE)?;
    Ok(Parsed::Mutate(Command::MoveWindowToWorkspace {
        window: args.window("window")?,
        workspace: WorkspaceId::new(args.uint32("workspace")?),
    }))
}

fn throw_focused_to_workspace(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, THROW_WORKSPACE)?;
    Ok(Parsed::Mutate(Command::ThrowWorkspace(workspace_target(
        args.get("workspace")?,
    )?)))
}

fn set_tiling(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, TILING)?;
    Ok(Parsed::Mutate(if args.bool("enabled")? {
        Command::EnableTiling
    } else {
        Command::DisableTiling
    }))
}

fn focus_window(value: &Value) -> Result<Parsed, ArgError> {
    let args = Args::new(value, WINDOW)?;
    Ok(Parsed::Mutate(Command::FocusWindow(args.window("window")?)))
}
