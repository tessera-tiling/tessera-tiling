// SPDX-License-Identifier: GPL-3.0-or-later
//! The shell completions and man page of the CLI, shared by `build.rs` (which
//! checks them against `data/`) and `examples/generate_cli_assets.rs` (which
//! rewrites them). The test target `cli` reads this file too: it checks that every
//! command and option has a description, and makes the wiki page of the commands from them.

use clap_complete::{
    generate,
    shells::{Bash, Fish, Zsh},
};
use clap_mangen::Man;
use std::io;

/// `(path relative to data/, bytes)` of every generated artifact.
pub fn generated(command: impl Fn() -> clap::Command) -> io::Result<Vec<(&'static str, Vec<u8>)>> {
    let mut outputs = Vec::new();
    let mut bytes = Vec::new();
    generate(Bash, &mut command(), "tessera", &mut bytes);
    outputs.push(("completions/tessera.bash", bytes));
    let mut bytes = Vec::new();
    generate(Zsh, &mut command(), "tessera", &mut bytes);
    outputs.push(("completions/_tessera", bytes));
    let mut bytes = Vec::new();
    generate(Fish, &mut command(), "tessera", &mut bytes);
    outputs.push(("completions/tessera.fish", bytes));
    let man = manual_page(command())?;
    let normalized = format!(
        "{}\n",
        man.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
    );
    outputs.push(("tessera.1", normalized.into_bytes()));
    Ok(outputs)
}

/// Help text of the general options, for the manual page and the wiki. The running program's
/// `--help` is localized through `tessera-i18n`; these two are the English reference, so their
/// wording lives here and never reaches the grammar in `src/cli.rs`.
pub const OPTION_HELP: &[(&str, &str)] = &[
    ("help", "Print the command-line help and exit."),
    ("version", "Print the version and exit."),
    (
        "preferences",
        "Open the preferences window. This is what running `tessera` without arguments does.",
    ),
    (
        "autostart",
        "Run in the background without opening a window. The autostart entry uses this.",
    ),
    (
        "preferences_window",
        "Open only the preferences window, as a client of the running Tessera. Tessera starts this process itself.",
    ),
    ("debug_info", "Print diagnostic information and exit."),
    (
        "include_apps",
        "With `--debug-info`, include the applications the report knows about.",
    ),
    ("log", "Enable verbose logging."),
    ("verbose", "Enable verbose logging."),
    ("json", "Print the `--debug-info` report as JSON."),
    (
        "tiling_enabled",
        "Turn tiling on for this run, over the configuration file.",
    ),
    (
        "tiling_disabled",
        "Turn tiling off for this run, over the configuration file.",
    ),
    (
        "window_margins",
        "Use margins between windows for this run, over the configuration file.",
    ),
    (
        "no_window_margins",
        "Use no margins between windows for this run, over the configuration file.",
    ),
    (
        "window_max_count",
        "Set the `window-max-count` setting for this run, over the configuration file.",
    ),
    (
        "window_margin_size",
        "Set the `window-margin-size` setting for this run, over the configuration file.",
    ),
];

/// What each command of the grammar does, for the manual page and the wiki: plain text with
/// backticks around options, values and commands. One row for each last-level command.
pub const COMMAND_HELP: &[(&str, &str)] = &[
    (
        "service install",
        "Install the Tessera background service: a systemd user unit on Linux, a LaunchAgent on macOS.",
    ),
    ("service uninstall", "Remove the background service."),
    (
        "service status",
        "Say whether the background service is installed and running.",
    ),
    ("service start", "Start the background service."),
    ("service stop", "Stop the background service."),
    (
        "service enable",
        "Start the background service at each login.",
    ),
    (
        "service disable",
        "Do not start the background service at login.",
    ),
    (
        "service reload",
        "Make the running Tessera read its configuration again.",
    ),
    (
        "service restart",
        "Restart Tessera. This is the only `service` command that works on Windows.",
    ),
    (
        "debug windows",
        "Print the windows the window system reports. Field names and JSON keys are not translated, so bug reports read the same in every language.",
    ),
    (
        "debug apps",
        "Print the applications the window system reports.",
    ),
    (
        "gnome-extension install",
        "Install the Tessera extension for GNOME Shell. The command asks first; `--yes` gives the consent up front.",
    ),
    (
        "gnome-extension remove",
        "Remove the Tessera extension for GNOME Shell. The command asks first; `--yes` gives the consent up front.",
    ),
    (
        "gnome-extension status",
        "Say whether the extension is installed and matches this build.",
    ),
    (
        "kwin-script install",
        "Install the Tessera KWin script for KDE Plasma. The command asks first; `--yes` gives the consent up front.",
    ),
    (
        "kwin-script remove",
        "Remove the Tessera KWin script for KDE Plasma. The command asks first; `--yes` gives the consent up front.",
    ),
    ("kwin-script status", "Say whether the script is installed."),
    (
        "layout new",
        "Needs Tessera Pro. Write a documented custom JavaScript layout template named `<slug>.js`. It never overwrites an existing file. The slug uses lowercase letters, digits, `-` and `_`.",
    ),
    (
        "layout check",
        "Needs Tessera Pro. Validate a custom layout against 1 to 8 synthetic windows.",
    ),
    (
        "layout watch",
        "Needs Tessera Pro. Check the layout whenever the file changes, and reload the running daemon when the edit is valid.",
    ),
    (
        "layout suggest",
        "Show, for each monitor, its shape, whether its width is measured or estimated, and the layout Tessera suggests for it or why there is none. `--apply` applies the pending suggestion; nothing changes without it.",
    ),
    (
        "config doctor",
        "Check the configuration file and report its diagnostics.",
    ),
    (
        "config diff",
        "List the settings whose value differs from the built-in default.",
    ),
    (
        "sync status",
        "Print whether configuration sync is on, the sync folder, this machine, the last export and import, the other machines seen and any conflict. It asks the running daemon.",
    ),
    (
        "sync set-folder",
        "Needs Tessera Pro. Sync the configuration through `<path>`, a folder another program, such as Syncthing or a cloud drive client, keeps in step between machines. The path must be absolute.",
    ),
    (
        "sync disable",
        "Stop syncing. Nothing in the sync folder is deleted.",
    ),
    (
        "sync now",
        "Needs Tessera Pro. Export this machine's configuration and import the other machines' at once.",
    ),
    (
        "sync resolve",
        "Needs Tessera Pro. Settle a conflict on a setting or layout file by keeping this machine's value or the other machine's.",
    ),
    (
        "do",
        "Run an action, such as `cycle-layout` or `focus-cw`, on the running daemon.",
    ),
    (
        "profile list",
        "List the context profiles of the running daemon.",
    ),
    (
        "profile status",
        "Say which context profile is active and whether it was chosen by hand.",
    ),
    ("profile use", "Use the named profile until `profile auto`."),
    (
        "profile auto",
        "Give the choice back to the profile conditions.",
    ),
    (
        "session list",
        "List the saved window sessions with their window counts.",
    ),
    (
        "session show",
        "List the applications that one session places.",
    ),
    (
        "session save",
        "Needs Tessera Pro. Save the open windows as a session. `--replace` overwrites a session of the same name.",
    ),
    (
        "session restore",
        "Needs Tessera Pro. Put the windows of a session back and print what happened to each one. `--no-launch` places only the windows that are already open. The exit status is 5 when any window is not in place.",
    ),
    (
        "session delete",
        "Delete a session. `--force` removes a file that does not read.",
    ),
    ("session rename", "Needs Tessera Pro. Rename a session."),
];

/// The commands extensions add, as roff: the grammar does not have them.
const EXTENSION_COMMANDS: &str = r#".TP
\fBmcp\fR
Relay the Model Context Protocol between standard input and output and the running daemon, so an agent can read and control Tessera. It needs Tessera Pro; the configuration must have \fBmcp\-enabled: true\fR and the daemon must be running.
.TP
\fBlicense\fR \fIactivate\fR \fI<file>\fR|\fB\-\fR
Store a Tessera Pro licence key read from \fI<file>\fR, or from standard input when it is \fB\-\fR, once it verifies. The running daemon reads it at once.
.TP
\fBlicense\fR \fIstatus\fR
Print whether Tessera Pro is active and which licence file is read. When the daemon runs, it reads the file again and its answer is printed, with a warning when it differs from this command's.
.TP
\fBlicense\fR \fIremove\fR
Delete the licence key. A file that does not hold a valid key is kept.
"#;

/// One last-level command of the grammar, as a person types it.
pub struct CommandUsage {
    /// The words of the command, for example `session delete`.
    pub command: String,
    /// Its arguments and options, for example `<name>` and `[--force]`.
    pub arguments: Vec<String>,
}

/// Every last-level command of `grammar`, in its order. An option of a group stands with
/// each of its commands when the grammar accepts it after them.
pub fn command_usages(grammar: &clap::Command) -> Vec<CommandUsage> {
    fn walk(command: &clap::Command, path: &str, shared: &[String], out: &mut Vec<CommandUsage>) {
        let of_command = |only_shared: bool| {
            command
                .get_arguments()
                .filter(move |arg| !arg.is_hide_set() && (!only_shared || arg.is_global_set()))
                .map(argument_usage)
        };
        let below: Vec<_> = command
            .get_subcommands()
            .filter(|below| !below.is_hide_set())
            .collect();
        if below.is_empty() {
            out.push(CommandUsage {
                command: path.to_owned(),
                arguments: of_command(false).chain(shared.iter().cloned()).collect(),
            });
        }
        let shared: Vec<_> = of_command(true).chain(shared.iter().cloned()).collect();
        for next in below {
            walk(next, &format!("{path} {}", next.get_name()), &shared, out);
        }
    }
    let mut usages = Vec::new();
    for command in grammar.get_subcommands().filter(|top| !top.is_hide_set()) {
        walk(command, command.get_name(), &[], &mut usages);
    }
    usages
}

/// `<file>`, `[--force]`, `[--output <key>]` or `--take local|remote`.
pub fn argument_usage(arg: &clap::Arg) -> String {
    let choices: Vec<_> = arg
        .get_possible_values()
        .iter()
        .map(|value| value.get_name().to_owned())
        .collect();
    let value = if choices.is_empty() {
        let name = arg
            .get_value_names()
            .and_then(|names| names.first())
            .map_or_else(|| arg.get_id().to_string(), ToString::to_string);
        format!("<{}>", name.to_lowercase().replace('_', "-"))
    } else {
        choices.join("|")
    };
    let usage = match arg.get_long() {
        Some(long) if arg.get_action().takes_values() => format!("--{long} {value}"),
        Some(long) => format!("--{long}"),
        None => value,
    };
    if arg.is_required_set() {
        usage
    } else {
        format!("[{usage}]")
    }
}

/// The section COMMANDS, which `clap_mangen` cannot derive from the grammar.
fn commands_section(grammar: &clap::Command) -> String {
    let escaped = |text: &str| text.replace('-', "\\-");
    let mut section = String::from(".SH COMMANDS\n");
    for usage in command_usages(grammar) {
        section += &format!(".TP\n\\fB{}\\fR", escaped(&usage.command));
        for argument in &usage.arguments {
            let inner = argument.trim_matches(['[', ']']);
            let words: Vec<_> = inner
                .split(' ')
                .map(|word| {
                    let font = if word.starts_with('-') { 'B' } else { 'I' };
                    format!("\\f{font}{}\\fR", escaped(word))
                })
                .collect();
            section += &format!(" {}", argument.replace(inner, &words.join(" ")));
        }
        // A command without a row gets an empty entry: the test target `cli` names it.
        let help = COMMAND_HELP
            .iter()
            .find(|(command, _)| *command == usage.command)
            .map_or("", |(_, help)| help);
        section.push('\n');
        for (index, part) in help.split('`').enumerate() {
            if index % 2 == 1 {
                section += &format!("\\fB{}\\fR", escaped(part));
            } else {
                section += &escaped(part);
            }
        }
        section.push('\n');
    }
    section + EXTENSION_COMMANDS
}

const FILES_AND_ENVIRONMENT: &str = r#".SH FILES
.TP
\fItessera/tessera.yml\fR
The configuration file, inside the user configuration directory (\fB$XDG_CONFIG_HOME\fR, by default \fI~/.config\fR, on Linux). \fBtessera config doctor\fR checks it. Settings the program does not know are kept when it saves the file.
.SH ENVIRONMENT
.TP
\fBTESSERA_LANG\fR
The language of the program's messages. It wins over the \fBlanguage\fR setting and the system language.
.SH SEE ALSO
https://tesseratiling.app/
"#;

fn manual_page(command: clap::Command) -> io::Result<String> {
    let commands = commands_section(&command);
    let mut command = command
        .about("Tiling application that asks the window manager to arrange windows")
        .long_about(
            "Tessera observes the state of your session and asks its window manager or \
             compositor to move and resize windows. It never replaces the window manager.\n\n\
             Without arguments it opens the preferences window. The commands below run \
             without a window and print to standard output.",
        );
    for (id, help) in OPTION_HELP {
        command = command.mut_arg(*id, |arg| arg.help(*help));
    }
    let man = Man::new(command).source("Tessera").manual("User Commands");
    let mut bytes = Vec::new();
    man.render_title(&mut bytes)?;
    man.render_name_section(&mut bytes)?;
    man.render_synopsis_section(&mut bytes)?;
    man.render_description_section(&mut bytes)?;
    man.render_options_section(&mut bytes)?;
    bytes.extend_from_slice(commands.as_bytes());
    bytes.extend_from_slice(FILES_AND_ENVIRONMENT.as_bytes());
    let text = String::from_utf8(bytes).expect("clap_mangen emits UTF-8");
    // Every `render_*` call repeats the two-line quote-macro prologue; one is enough.
    let prologue = ".ie \\n(.g .ds Aq \\(aq\n.el .ds Aq '\n";
    let first = text.find(prologue).map_or(0, |at| at + prologue.len());
    Ok(format!(
        "{}{}",
        &text[..first],
        text[first..].replace(prologue, "")
    ))
}
