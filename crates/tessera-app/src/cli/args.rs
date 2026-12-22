// SPDX-License-Identifier: GPL-3.0-or-later
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Clone, Debug, Parser)]
#[command(
    name = "tessera",
    disable_help_flag = true,
    disable_version_flag = true,
    args_override_self = true
)]
pub struct CliArgs {
    #[arg(short = 'h', long, global = true)]
    pub help: bool,
    #[arg(short = 'V', long, global = true, exclusive = true)]
    pub version: bool,
    #[arg(long, overrides_with_all = ["autostart", "preferences_window"])]
    pub preferences: bool,
    #[arg(long, overrides_with_all = ["preferences", "preferences_window"])]
    pub autostart: bool,
    #[arg(long, overrides_with_all = ["preferences", "autostart"])]
    pub preferences_window: bool,
    // The page the window opens on, by its slug. Only the process that spawns the window names it.
    #[arg(long, hide = true, requires = "preferences_window")]
    pub page: Option<String>,
    #[arg(long)]
    pub debug_info: bool,
    #[arg(long)]
    pub include_apps: bool,
    #[arg(long, global = true)]
    pub log: bool,
    #[arg(short = 'v', long = "verbose", global = true)]
    pub verbose: bool,
    // `--debug-info` output; `service` and `debug` declare their own `--json` (`JsonFlag`).
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub overrides: OverrideFlags,
    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum CliCommand {
    Service {
        #[command(subcommand)]
        action: ServiceCommand,
        #[command(flatten)]
        output: JsonFlag,
    },
    Debug {
        #[command(subcommand)]
        action: DebugAction,
        #[command(flatten)]
        flags: DebugFlags,
        #[command(flatten)]
        output: JsonFlag,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera gnome-extension <action>`: the opt-in GNOME Shell extension, installed and
    // removed only on the user's explicit request.
    GnomeExtension {
        #[command(subcommand)]
        action: GnomeExtensionAction,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera kwin-script <action>`: the opt-in KWin script, installed and
    // removed only on the user's explicit request.
    KwinScript {
        #[command(subcommand)]
        action: KwinScriptAction,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera layout new|check|watch`: scaffold or validate a custom JavaScript layout;
    // `tessera layout suggest`: the layout suggestion of each output.
    Layout {
        #[command(subcommand)]
        action: LayoutAction,
        #[command(flatten)]
        output: JsonFlag,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera config doctor|diff`: inspect configuration health and differences from defaults.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
        #[command(flatten)]
        output: JsonFlag,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera sync status|set-folder|disable|now|resolve`: configuration sync through a folder.
    Sync {
        #[command(subcommand)]
        action: SyncAction,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera do <action>`: execute a canonical action on the running daemon.
    Do {
        action: String,
        #[command(flatten)]
        output: JsonFlag,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera profile list|status|use <name>|auto`: read or choose the running daemon's
    // context profile.
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
        #[command(flatten)]
        output: JsonFlag,
    },
    // Plain comment: a doc comment would become help text in the generated artifacts.
    // `tessera session save|restore|list|show|delete|rename`: the running daemon's saved
    // window sessions.
    Session {
        #[command(subcommand)]
        action: SessionAction,
        #[command(flatten)]
        output: JsonFlag,
    },
}

// `--json` for the subcommands that print JSON, accepted before and after their
// action. Plain comment: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Copy, Debug, Default, Args)]
pub struct JsonFlag {
    // Own id: it must not collide with the root `--json` in clap's global propagation.
    #[arg(long = "json", id = "subcommand_json", global = true)]
    pub json: bool,
}

// The `debug windows` flags, accepted before and after the action. Plain
// comments: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Copy, Debug, Default, Args)]
pub struct DebugFlags {
    #[arg(long = "include-unmanaged")]
    pub include_unmanaged: bool,
    #[arg(long = "redact-window-titles")]
    pub redact_window_titles: bool,
}

// The configuration overrides: one flag per `ConfigOverrides` field, declared only
// at the root: a subcommand rejects them (`cli::set_override` names the
// one typed before it), so a new flag needs no second list. Plain comments: a doc comment would become help
// text in the generated artifacts.
#[derive(Clone, Debug, Default, Args)]
pub struct OverrideFlags {
    #[arg(long, overrides_with = "tiling_disabled")]
    pub tiling_enabled: bool,
    #[arg(long, overrides_with = "tiling_enabled")]
    pub tiling_disabled: bool,
    #[arg(long, overrides_with = "no_window_margins")]
    pub window_margins: bool,
    #[arg(long, overrides_with = "window_margins")]
    pub no_window_margins: bool,
    #[arg(long, value_hint = clap::ValueHint::Other)]
    pub window_max_count: Option<u32>,
    #[arg(long, value_hint = clap::ValueHint::Other)]
    pub window_margin_size: Option<u32>,
}

// `tessera service <command>`: the user-unit verbs. The variant names are the
// command-line words; `service_cli` maps them to `systemctl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Subcommand)]
pub enum ServiceCommand {
    Install,
    Uninstall,
    Status,
    Start,
    Stop,
    Enable,
    Disable,
    Reload,
    Restart,
}

// `tessera gnome-extension <action>`. `--yes` is the consent given up front: without it
// the command asks on the terminal and changes nothing unless the answer is yes. Plain
// comments: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Subcommand)]
pub enum GnomeExtensionAction {
    Install {
        #[arg(long)]
        yes: bool,
    },
    Remove {
        #[arg(long)]
        yes: bool,
    },
    Status,
}

// `tessera kwin-script <action>`. `--yes` is the consent given up front: without it
// the command asks on the terminal and changes nothing unless the answer is yes. Plain
// comments: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Subcommand)]
pub enum KwinScriptAction {
    Install {
        #[arg(long)]
        yes: bool,
    },
    Remove {
        #[arg(long)]
        yes: bool,
    },
    Status,
}

#[derive(Clone, Debug, Subcommand)]
pub enum DebugAction {
    Windows {
        #[command(flatten)]
        flags: DebugFlags,
    },
    Apps {
        #[arg(long = "include-unmanaged")]
        include_unmanaged: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum LayoutAction {
    New {
        slug: String,
    },
    Check {
        file: std::path::PathBuf,
    },
    Watch {
        file: std::path::PathBuf,
    },
    Suggest {
        #[arg(long, value_name = "key")]
        output: Option<String>,
        #[arg(long)]
        apply: bool,
    },
}

// `resolve <key|file> --take local|remote` settles one recorded conflict.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum SyncAction {
    Status,
    SetFolder {
        path: std::path::PathBuf,
    },
    Disable,
    Now,
    Resolve {
        key: String,
        #[arg(long)]
        take: SyncSide,
    },
}

// The value a resolved conflict keeps: this machine's or the other machine's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum SyncSide {
    Local,
    Remote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Subcommand)]
pub enum ConfigAction {
    Doctor,
    Diff,
}

// `use <name>` holds the choice until `auto` hands it back to the conditions. Plain
// comments: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum ProfileAction {
    List,
    Status,
    Use { name: String },
    Auto,
}

// `save --replace` overwrites a session of the same name, `restore --no-launch` places only
// the windows already open, `delete --force` removes a file that does not read. Plain
// comments: a doc comment would become help text in the generated artifacts.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum SessionAction {
    Save {
        name: String,
        #[arg(long)]
        replace: bool,
    },
    Restore {
        name: String,
        #[arg(long)]
        no_launch: bool,
    },
    List,
    Show {
        name: String,
    },
    Delete {
        name: String,
        #[arg(long)]
        force: bool,
    },
    Rename {
        from: String,
        to: String,
    },
}
