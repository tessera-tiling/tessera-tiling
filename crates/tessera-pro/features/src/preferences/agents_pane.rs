// SPDX-License-Identifier: Elastic-2.0
//! What the AI agents page knows besides the core's model: the command an agent application
//! starts Tessera with, and the two texts the reader copies, both built from it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use tessera_ui::Platform;
pub(crate) mod guide;

/// The name packages install the program under.
const PROGRAM: &str = "tessera";

/// What the AI agents page reads.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentsPaneModel {
    /// The program an agent application runs, as a bare name or a full path.
    pub program: String,
}

impl Default for AgentsPaneModel {
    fn default() -> Self {
        Self {
            program: PROGRAM.to_owned(),
        }
    }
}

impl AgentsPaneModel {
    /// The command for the running `program`, given the search `path` of this process.
    ///
    /// The bare name survives a package update, so it stays wherever it names the running
    /// program. An application started from the macOS Dock has no search path of the user, so
    /// there the full path is the only command that works.
    #[must_use]
    pub fn of(platform: Option<Platform>, program: Option<&Path>, path: Option<&OsStr>) -> Self {
        let Some(program) = program else {
            return Self::default();
        };
        if platform == Some(Platform::Windows) {
            // The graphical launcher has no console. Its sibling handles stdio.
            let path = program.to_string_lossy();
            // Give client configuration a conventional drive path when possible.
            let path = path
                .strip_prefix(r"\\?\")
                .filter(|p| p.as_bytes().get(1..3) == Some(b":\\"))
                .unwrap_or(&path);
            let directory = path.rfind(['/', '\\']).map_or("", |i| &path[..=i]);
            return Self {
                program: format!("{directory}tessera.exe"),
            };
        }
        let real = |program: &Path| program.canonicalize().ok();
        let running = real(program);
        let on_path = running.is_some()
            && path.is_some_and(|path| {
                std::env::split_paths(path).any(|dir| real(&dir.join(PROGRAM)) == running)
            });
        if on_path && !matches!(platform, Some(Platform::MacOs | Platform::Windows)) {
            return Self::default();
        }
        Self {
            program: program.to_string_lossy().into_owned(),
        }
    }

    /// The command line, its program quoted for a shell where it needs it.
    #[must_use]
    pub fn cli(&self) -> String {
        if self.program.ends_with(r"\tessera.exe") || self.program.ends_with("/tessera.exe") {
            return format!("& '{}' mcp", self.program.replace('\'', "''"));
        }
        let plain = |c: char| c.is_alphanumeric() || "/._-+".contains(c);
        if self.program.chars().all(plain) {
            format!("{} mcp", self.program)
        } else {
            format!("'{}' mcp", self.program.replace('\'', r"'\''"))
        }
    }

    /// The `mcpServers` configuration.
    #[must_use]
    pub fn json(&self) -> String {
        let program = serde_json::Value::from(self.program.as_str());
        format!(
            "{{\n  \"mcpServers\": {{\n    \"tessera\": {{\n      \"command\": {program},\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}"
        )
    }
}

/// The page of this process, read once: neither the program nor its search path changes.
pub fn pane() -> &'static AgentsPaneModel {
    static PANE: LazyLock<AgentsPaneModel> = LazyLock::new(|| {
        AgentsPaneModel::of(
            Platform::from_os(std::env::consts::OS),
            std::env::current_exe().ok().map(installed).as_deref(),
            std::env::var_os("PATH").as_deref(),
        )
    });
    &PANE
}

/// The path of the installed program: Linux marks a running one that an update replaced.
fn installed(program: PathBuf) -> PathBuf {
    match program.to_str().and_then(|p| p.strip_suffix(" (deleted)")) {
        Some(path) => PathBuf::from(path),
        None => program,
    }
}

#[test]
fn windows_copies_the_console_program_next_to_the_gui() {
    let pane = AgentsPaneModel::of(
        Some(Platform::Windows),
        Some(Path::new(r"C:\Program Files\Tessera\tessera-gui.exe")),
        None,
    );
    let json: serde_json::Value = serde_json::from_str(&pane.json()).unwrap();
    assert_eq!(
        json["mcpServers"]["tessera"]["command"],
        r"C:\Program Files\Tessera\tessera.exe"
    );
    assert_eq!(
        pane.cli(),
        r#"& 'C:\Program Files\Tessera\tessera.exe' mcp"#
    );
}
