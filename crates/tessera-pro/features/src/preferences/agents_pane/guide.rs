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
            assert_eq!(guide.text, format!("{prefix}{cli}"));
            assert_eq!(guide.check.is_some(), client != Client::Other);
        }
        for client in [Client::Desktop, Client::Other] {
            let guide = client.guide(&pane, os, true);
            let value: serde_json::Value = serde_json::from_str(&guide.text).unwrap();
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
pub(crate) struct Guide {
    pub text: String,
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
            format!("\"{}\" mcp", pane.program)
        } else {
            pane.cli()
        };
        match self {
            Self::Claude => Guide {
                text: format!("claude mcp add --scope user tessera {cli}"),
                check: Some("claude mcp list"),
                first: "ui-mcp-terminal",
                next: "ui-mcp-open-claude",
                file: None,
            },
            Self::Codex => Guide {
                text: format!("codex mcp add tessera {cli}"),
                check: Some("codex mcp list"),
                first: "ui-mcp-terminal",
                next: "ui-mcp-open-codex",
                file: None,
            },
            Self::Desktop => Guide {
                text: pane.json(),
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
                text: if json { pane.json() } else { cli },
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
            format!(r#"{prefix} "C:\My Apps\Tessera\tessera.exe" mcp"#)
        );
    }
}
