// SPDX-License-Identifier: Elastic-2.0
//! Instructions for the client that will start the bridge.
use super::{AgentsPaneModel, Platform};

#[test]
fn agents_pane_clients() {
    for os in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        let win = os == Platform::Windows;
        let pane = AgentsPaneModel {
            program: if win {
                r"C:\My Apps\tessera.exe"
            } else {
                "/My Apps/tessera"
            }
            .into(),
        };
        let cli = if win {
            r#""C:\My Apps\tessera.exe" mcp"#
        } else {
            "'/My Apps/tessera' mcp"
        };
        for (client, prefix) in [
            (Client::Claude, "claude mcp add --scope user tessera "),
            (Client::Codex, "codex mcp add tessera "),
            (Client::Other, ""),
        ] {
            let guide = client.guide(&pane, os, false);
            assert_eq!(guide.text, Some(format!("{prefix}{cli}")));
            assert_eq!(guide.check.is_some(), client != Client::Other);
        }
        for client in [Client::Desktop, Client::Other] {
            let guide = client.guide(&pane, os, true);
            let value: serde_json::Value = serde_json::from_str(&guide.text.unwrap()).unwrap();
            let server = &value["mcpServers"]["tessera"];
            assert_eq!(server["command"], pane.program);
            assert_eq!(server["args"], serde_json::json!(["mcp"]));
            assert!(guide.check.is_none());
            assert_eq!(guide.file.is_some(), client == Client::Desktop);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Client {
    #[default]
    Claude,
    Codex,
    Desktop,
    Other,
}
/// What PowerShell or the command prompt changes inside double quotes. PowerShell also reads the
/// typographic double quotes as the end of the text.
const CHANGED_IN_QUOTES: [char; 6] = ['$', '`', '%', '\u{201c}', '\u{201d}', '\u{201e}'];

pub(crate) struct Guide {
    /// The text to copy, or nothing when no text keeps the path of the program in each shell.
    pub text: Option<String>,
    pub file: Option<&'static str>,
    pub check: Option<&'static str>,
    pub first: &'static str,
    pub next: &'static str,
}
impl Client {
    pub const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Claude, "claude-code", "Claude Code"),
        (Self::Codex, "codex", "Codex"),
        (Self::Desktop, "claude-desktop", "Claude Desktop"),
        (Self::Other, "other", ""),
    ];
    pub fn guide(self, pane: &AgentsPaneModel, os: Platform, json: bool) -> Guide {
        let cli = if os == Platform::Windows {
            (!pane.program.contains(CHANGED_IN_QUOTES)).then(|| format!("\"{}\" mcp", pane.program))
        } else {
            Some(pane.cli())
        };
        match self {
            Self::Claude => Guide {
                text: cli.map(|cli| format!("claude mcp add --scope user tessera {cli}")),
                check: Some("claude mcp list"),
                first: "ui-mcp-terminal",
                next: "ui-mcp-open-claude",
                file: None,
            },
            Self::Codex => Guide {
                text: cli.map(|cli| format!("codex mcp add tessera {cli}")),
                check: Some("codex mcp list"),
                first: "ui-mcp-terminal",
                next: "ui-mcp-open-codex",
                file: None,
            },
            Self::Desktop => Guide {
                text: Some(pane.json()),
                check: None,
                first: "ui-mcp-file",
                next: "ui-mcp-open-desktop",
                file: match os {
                    Platform::Linux => Some("~/.config/Claude/claude_desktop_config.json"),
                    Platform::MacOs => {
                        Some("~/Library/Application Support/Claude/claude_desktop_config.json")
                    }
                    Platform::Windows => Some(r"%APPDATA%\Claude\claude_desktop_config.json"),
                    _ => None,
                },
            },
            Self::Other => Guide {
                text: if json { Some(pane.json()) } else { cli },
                check: None,
                file: None,
                first: "ui-mcp-server",
                next: "ui-mcp-restart",
            },
        }
    }
}

#[test]
fn windows_clients_take_the_console_path_as_one_argument() {
    let pane = AgentsPaneModel::of(
        Some(Platform::Windows),
        Some(std::path::Path::new(
            r"\\?\C:\My Apps\Tessera\tessera-gui.exe",
        )),
        None,
    );
    for (client, prefix) in [
        (Client::Claude, "claude mcp add --scope user tessera"),
        (Client::Codex, "codex mcp add tessera"),
    ] {
        assert_eq!(
            client.guide(&pane, Platform::Windows, false).text,
            Some(format!(r#"{prefix} "C:\My Apps\Tessera\tessera.exe" mcp"#))
        );
    }
}

#[test]
fn a_windows_path_that_a_shell_changes_has_no_command() {
    let program = |folder: &str| AgentsPaneModel {
        program: format!(r"C:\{folder}\tessera.exe"),
    };
    let commands = [
        (Client::Claude, "claude mcp add --scope user tessera "),
        (Client::Codex, "codex mcp add tessera "),
        (Client::Other, ""),
    ];
    for folder in [
        "My $Apps",
        "a`b",
        "%TEMP%",
        "a\u{201c}b",
        "a\u{201d}b",
        "a\u{201e}b",
    ] {
        let pane = program(folder);
        for (client, _) in commands {
            assert_eq!(client.guide(&pane, Platform::Windows, false).text, None);
        }
        for client in [Client::Desktop, Client::Other] {
            let guide = client.guide(&pane, Platform::Windows, true);
            assert_eq!(guide.text, Some(pane.json()));
        }
    }
    for folder in ["My Apps", "Tom & Jerry", "Apps (x86)", "it's", "a^b!"] {
        for (client, prefix) in commands {
            assert_eq!(
                client
                    .guide(&program(folder), Platform::Windows, false)
                    .text,
                Some(format!(r#"{prefix}"C:\{folder}\tessera.exe" mcp"#))
            );
        }
    }
}
#[cfg(all(test, unix))]
mod unix_shell;
#[cfg(all(test, windows))]
mod windows_shells {
    use super::{AgentsPaneModel, Client, Platform};
    use std::path::Path;
    use std::process::Command;

    fn execute(shell: &str, home: &Path, text: &str) -> String {
        let mut cmd = Command::new(shell);
        if shell == "cmd.exe" {
            cmd.args(["/d", "/s", "/c", text]);
        } else {
            cmd.args(["-NoProfile", "-NonInteractive", "-Command", text]);
        }
        cmd.env_clear();
        for key in ["PATH", "PATHEXT", "SystemRoot", "WINDIR", "ComSpec"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        cmd.env("HOME", home)
            .env("USERPROFILE", home)
            .env("APPDATA", home.join("appdata"))
            .env("LOCALAPPDATA", home.join("localappdata"))
            .env("TMP", home)
            .env("TEMP", home)
            .env("CLAUDE_CONFIG_DIR", home.join("claude"))
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("CODEX_HOME", home.join("codex"))
            .current_dir(home);
        let output = cmd
            .output()
            .unwrap_or_else(|error| panic!("{shell}: {error}"));
        assert!(
            output.status.success(),
            "{shell}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("shell output is UTF-8")
    }

    fn stores_both_commands(shell: &str) {
        for tool in [shell, "claude", "codex"] {
            let found = Command::new("where.exe")
                .arg(tool)
                .output()
                .is_ok_and(|output| output.status.success());
            if !found {
                tessera_backend_test_support::live_session::exit_unrun(
                    "copied_agent_commands",
                    tool,
                    "the required shell or agent CLI is not installed",
                );
            }
        }
        let home = tempfile::tempdir().expect("private configuration directory");
        for folder in ["claude", "codex", "appdata", "localappdata"] {
            std::fs::create_dir(home.path().join(folder)).unwrap();
        }
        let pane = AgentsPaneModel::of(
            Some(Platform::Windows),
            Some(Path::new(r"C:\Program Files\Tessera\tessera-gui.exe")),
            None,
        );
        for client in [Client::Claude, Client::Codex] {
            let text = client.guide(&pane, Platform::Windows, false).text.unwrap();
            execute(shell, home.path(), &text);
        }
        let config = std::fs::read(home.path().join("claude").join(".claude.json"))
            .expect("Claude stores its user configuration in the private directory");
        let claude: serde_json::Value = serde_json::from_slice(&config).unwrap();
        let codex: serde_json::Value =
            serde_json::from_str(&execute(shell, home.path(), "codex mcp get tessera --json"))
                .unwrap();
        for server in [&claude["mcpServers"]["tessera"], &codex["transport"]] {
            assert_eq!(server["command"], r"C:\Program Files\Tessera\tessera.exe");
            assert_eq!(server["args"], serde_json::json!(["mcp"]));
        }
    }

    #[test]
    #[ignore = "requires Windows PowerShell and installed Claude Code and Codex"]
    fn copied_commands_store_the_server_in_windows_powershell() {
        stores_both_commands("powershell.exe");
    }

    #[test]
    #[ignore = "requires PowerShell 7 and installed Claude Code and Codex"]
    fn copied_commands_store_the_server_in_powershell_7() {
        stores_both_commands("pwsh.exe");
    }

    #[test]
    #[ignore = "requires Windows command prompt and installed Claude Code and Codex"]
    fn copied_commands_store_the_server_in_command_prompt() {
        stores_both_commands("cmd.exe");
    }
}
