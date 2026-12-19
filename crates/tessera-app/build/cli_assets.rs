// SPDX-License-Identifier: GPL-3.0-or-later
//! The shell completions and man page of the CLI, shared by `build.rs` (which
//! checks them against `data/`) and `examples/generate_cli_assets.rs` (which
//! rewrites them).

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

/// Help text of the manual page only. The running program's `--help` is localized through
/// `tessera-i18n`; the manual page is the one English reference, so its wording lives here
/// and never reaches the grammar in `src/cli.rs`.
const OPTION_HELP: &[(&str, &str)] = &[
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

/// The sections `clap_mangen` cannot derive from the grammar, as roff.
const COMMANDS: &str = r#".SH COMMANDS
.TP
\fBservice\fR \fIinstall\fR|\fIuninstall\fR|\fIstatus\fR|\fIstart\fR|\fIstop\fR|\fIenable\fR|\fIdisable\fR|\fIreload\fR|\fIrestart\fR [\fB\-\-json\fR]
Manage the Tessera background service: a systemd user unit on Linux, a LaunchAgent on macOS.
.TP
\fBdebug\fR \fIwindows\fR [\fB\-\-include\-unmanaged\fR] [\fB\-\-redact\-window\-titles\fR] [\fB\-\-json\fR]
Print the windows the window system reports. Field names and JSON keys are not translated, so bug reports read the same in every language.
.TP
\fBdebug\fR \fIapps\fR [\fB\-\-include\-unmanaged\fR] [\fB\-\-json\fR]
Print the applications the window system reports.
.TP
\fBmcp\fR
Relay the Model Context Protocol between standard input and output and the running daemon, so an agent can read and control Tessera. It needs Tessera Pro; the configuration must have \fBmcp\-enabled: true\fR and the daemon must be running.
.TP
\fBgnome\-extension\fR \fIinstall\fR|\fIremove\fR [\fB\-\-yes\fR]
Install or remove the Tessera extension for GNOME Shell. Nothing changes without your consent: the command asks on the terminal, and \fB\-\-yes\fR gives the consent up front.
.TP
\fBgnome\-extension\fR \fIstatus\fR
Say whether the extension is installed and matches this build.
.TP
\fBkwin\-script\fR \fIinstall\fR|\fIremove\fR [\fB\-\-yes\fR]
Install or remove the Tessera KWin script for KDE Plasma. Like the GNOME extension, it asks first unless \fB\-\-yes\fR is given.
.TP
\fBkwin\-script\fR \fIstatus\fR
Say whether the script is installed.
.TP
\fBlayout\fR \fInew\fR \fI<slug>\fR [\fB\-\-json\fR]
Needs Tessera Pro. Write a documented custom JavaScript layout template named \fI<slug>\fR.js. It never overwrites an existing file. The slug uses lowercase letters, digits, \fB\-\fR and \fB_\fR.
.TP
\fBlayout\fR \fIcheck\fR \fI<file>\fR [\fB\-\-json\fR]
Needs Tessera Pro. Validate a custom layout against 1 to 8 synthetic windows.
.TP
\fBlayout\fR \fIwatch\fR \fI<file>\fR [\fB\-\-json\fR]
Needs Tessera Pro. Check the layout whenever the file changes, and reload the running daemon when the edit is valid.
.TP
\fBlayout\fR \fIsuggest\fR [\fB\-\-output\fR \fI<key>\fR] [\fB\-\-apply\fR] [\fB\-\-json\fR]
Show, for each monitor, its shape, whether its width is measured or estimated, and the layout Tessera suggests for it or why there is none. \fB\-\-apply\fR applies the pending suggestion; nothing changes without it.
.TP
\fBconfig\fR \fIdoctor\fR [\fB\-\-json\fR]
Check the configuration file and report its diagnostics.
.TP
\fBconfig\fR \fIdiff\fR [\fB\-\-json\fR]
List the settings whose value differs from the built\-in default.
.TP
\fBlicense\fR \fIactivate\fR \fI<file>\fR|\fB\-\fR
Store a Tessera Pro licence key read from \fI<file>\fR, or from standard input when it is \fB\-\fR, once it verifies. The running daemon reads it at once.
.TP
\fBlicense\fR \fIstatus\fR
Print whether Tessera Pro is active and which licence file is read. When the daemon runs, it reads the file again and its answer is printed, with a warning when it differs from this command's.
.TP
\fBlicense\fR \fIremove\fR
Delete the licence key. A file that does not hold a valid key is kept.
.TP
\fBsync\fR \fIstatus\fR
Print whether configuration sync is on, the sync folder, this machine, the last export and import, the other machines seen and any conflict. It asks the running daemon.
.TP
\fBsync\fR \fIset\-folder\fR \fI<path>\fR
Needs Tessera Pro. Sync the configuration through \fI<path>\fR, a folder another program, such as Syncthing or a cloud drive client, keeps in step between machines. The path must be absolute.
.TP
\fBsync\fR \fIdisable\fR
Stop syncing. Nothing in the sync folder is deleted.
.TP
\fBsync\fR \fInow\fR
Needs Tessera Pro. Export this machine's configuration and import the other machines' at once.
.TP
\fBsync\fR \fIresolve\fR \fI<key>\fR \fB\-\-take\fR \fIlocal\fR|\fIremote\fR
Needs Tessera Pro. Settle a conflict on a setting or layout file by keeping this machine's value or the other machine's.
.TP
\fBdo\fR \fI<action>\fR [\fB\-\-json\fR]
Run an action, such as \fBcycle\-layout\fR or \fBfocus\-cw\fR, on the running daemon.
.TP
\fBprofile\fR \fIlist\fR|\fIstatus\fR [\fB\-\-json\fR]
List the context profiles of the running daemon, or say which one is active and whether it was chosen by hand.
.TP
\fBprofile\fR \fIuse\fR \fI<name>\fR|\fIauto\fR [\fB\-\-json\fR]
Use the named profile until \fBauto\fR hands the choice back to the profile conditions.
.TP
\fBsession\fR \fIlist\fR|\fIshow\fR \fI<name>\fR [\fB\-\-json\fR]
List the saved window sessions with their window counts, or the applications one session places.
.TP
\fBsession\fR \fIsave\fR \fI<name>\fR [\fB\-\-replace\fR] | \fIrestore\fR \fI<name>\fR [\fB\-\-no\-launch\fR] | \fIdelete\fR \fI<name>\fR [\fB\-\-force\fR] | \fIrename\fR \fI<old>\fR \fI<new>\fR
Save the open windows as a session, put them back, delete or rename one. Saving, restoring and renaming need Pro. A restore prints what happened to each window and exits with status 5 when any window is not in place.
"#;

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
    bytes.extend_from_slice(COMMANDS.as_bytes());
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
