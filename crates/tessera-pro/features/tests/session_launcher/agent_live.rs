// SPDX-License-Identifier: Elastic-2.0
//! An agent on the live session: the stdio bridge, the local endpoint and the listener of the
//! official build around a session that reads and moves real windows. The access is injected, so
//! the test needs no licence.

use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tessera_app::control::PendingOps;
use tessera_app::platform::wake_channel;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only};
use tessera_i18n::Localizer;
use tessera_mcp::ipc;
use tessera_pro::access::{FeatureAccess, ProStatus};
use tessera_pro::mcp::listener::{LoopOptions, McpHost, policy_from_config, tick_jobs};
use tessera_pro::{LicenseSource, ProLicense};

const WAIT: Duration = Duration::from_secs(60);
const TURN: Duration = Duration::from_millis(20);

fn endpoint(dir: &Path) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        ipc::socket_path(Some(dir)).expect("a socket path")
    }
    #[cfg(windows)]
    {
        let name = dir.file_name().expect("a name").to_string_lossy();
        format!(r"\\.\pipe\tessera-agent-live-{}-{name}", std::process::id()).into()
    }
}

/// Two windows of one application of the test, and the rule that names it. On macOS the test
/// opens none and names no application: every window belongs to a person and stays where it is.
#[cfg(target_os = "macos")]
fn open_two(_own: &mut OwnWindows, _dir: &Path) -> &'static str {
    "tessera-no-window"
}

#[cfg(target_os = "linux")]
fn open_two(own: &mut OwnWindows, _dir: &Path) -> &'static str {
    let (program, argument, app) = if tessera_backend_gnome::doubles::gnome_live::shell_answers() {
        ("gnome-text-editor", "--standalone", "org.gnome.TextEditor")
    } else {
        ("xterm", "+sb", "XTerm")
    };
    for _ in 0..2 {
        own.start(std::process::Command::new(program).arg(argument));
    }
    app
}

#[cfg(windows)]
fn open_two(own: &mut OwnWindows, dir: &Path) -> &'static str {
    let script = dir.join("form.ps1");
    std::fs::write(&script, super::windows_restore_live::FORM).expect("the script of the form");
    for title in ["tessera-agent-1", "tessera-agent-2"] {
        own.start(
            std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(&script)
                .arg(title),
        );
    }
    "WindowsForms10.*"
}

/// The session loop of the daemon, and the agent on the other end of the bridge.
struct Desk {
    app: App,
    host: McpHost,
    pending: PendingOps,
    requests: PipeWriter,
    answers: Receiver<Value>,
    asked: u64,
}

impl Desk {
    fn turn(&mut self) {
        #[cfg(unix)]
        super::window_sessions_live::wait_for_session(&self.app, TURN);
        #[cfg(windows)]
        std::thread::sleep(TURN);
        self.app.handle(Input::Tick).result.expect("a tick");
        let policy = self.host.policy();
        for job in tick_jobs(self.host.requests()) {
            self.pending.submit(
                &mut self.app,
                &|name| policy.permits_name(name),
                job,
                Instant::now(),
            );
        }
        self.pending.evaluate(&self.app, Instant::now());
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.requests, "{message}").expect("the bridge reads");
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let id = self.asked;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let deadline = Instant::now() + WAIT;
        loop {
            self.turn();
            while let Ok(answer) = self.answers.try_recv() {
                if answer["id"] == id {
                    println!(
                        "{method} {params}: {}",
                        answer["result"]["structuredContent"]
                    );
                    assert!(answer["error"].is_null(), "{method}: {answer}");
                    return answer["result"].clone();
                }
            }
            assert!(Instant::now() < deadline, "no answer to {method}");
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.ask("tools/call", json!({"name": tool, "arguments": arguments}))["structuredContent"]
            .clone()
    }

    /// The id and the left edge of each window that the layout holds.
    #[cfg(not(target_os = "macos"))]
    fn tiled(&mut self) -> Vec<(u64, i64)> {
        let windows = self.call("list_windows", json!({}));
        let windows = windows["windows"].as_array().expect("a list of windows");
        windows
            .iter()
            .filter(|window| window["floating"] == false)
            .filter_map(|window| Some((window["id"].as_u64()?, window["frame"]["x"].as_i64()?)))
            .collect()
    }

    /// Reads the layout until `ready` holds for it.
    #[cfg(not(target_os = "macos"))]
    fn tiled_when(&mut self, what: &str, ready: impl Fn(&[(u64, i64)]) -> bool) -> Vec<(u64, i64)> {
        let deadline = Instant::now() + WAIT;
        loop {
            let tiled = self.tiled();
            if ready(&tiled) {
                return tiled;
            }
            assert!(Instant::now() < deadline, "{what}: {tiled:?}");
            // The listener limits the reads of an agent in each second.
            for _ in 0..10 {
                self.turn();
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn agent_live_reads_and_changes_the_session() {
    if tessera_backend_test_support::live_session::require_profile(
        "agent_live_reads_and_changes_the_session",
        &["x11", "gnome-wayland", "kwin-wayland", "windows"],
    ) {
        run();
    }
}

pub fn run() {
    let dir = tempfile::tempdir().expect("temporary directory");
    #[cfg(unix)]
    super::window_sessions_live::admit_live_peer();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("the session integrations");
    tessera_app::platform::wait_for_integrations();
    let mut own = OwnWindows::default();
    let config = dir.path().join("tessera.yml");
    let rule = tiles_only(open_two(&mut own, dir.path()));
    std::fs::write(
        &config,
        format!("{rule}mcp-enabled: true\nmcp-mode: control\n"),
    )
    .expect("config");
    let registry = tessera_app::platform::backend_registry().expect("a backend for this session");
    let (mut app, _) = App::load_with_registry_and_env(
        config.clone(),
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv::hermetic(),
    )
    .expect("the session loads");
    app.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    app.handle(Input::Start).result.expect("the session starts");

    let endpoint = endpoint(dir.path());
    let (waker, _wakes) = wake_channel().expect("a wake channel");
    let host = McpHost::start_with(
        &endpoint,
        policy_from_config(app.config(), &Localizer::with_locale("en")),
        waker,
        Arc::new(ipc::verify_peer),
        LoopOptions::default(),
    )
    .expect("the listener starts");

    let (input, requests) = std::io::pipe().expect("a pipe");
    let (output, written) = std::io::pipe().expect("a pipe");
    let bridge = std::thread::spawn(move || {
        tessera_pro::mcp_cli::bridge::run_with(
            &config,
            &endpoint,
            &ProLicense::new(LicenseSource::of(None)),
            || Ok(FeatureAccess::offered(ProStatus::Licensed { holder: None }).state()),
            || {},
            &Localizer::with_locale("en"),
            input,
            written,
        )
        .map_err(|error| error.render(&Localizer::with_locale("en")))
    });
    let (answer, answers) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let line = serde_json::from_str(&line).expect("each line is one JSON message");
            if answer.send(line).is_err() {
                break;
            }
        }
    });
    let mut desk = Desk {
        app,
        host,
        pending: PendingOps::default(),
        requests,
        answers,
        asked: 0,
    };

    let hello = json!({
        "protocolVersion": tessera_mcp::PROTOCOL_VERSION,
        "capabilities": {},
        "clientInfo": {"name": "agent-live", "version": "1"},
    });
    let server = desk.ask("initialize", hello);
    assert_eq!(server["protocolVersion"], tessera_mcp::PROTOCOL_VERSION);
    desk.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let tools = desk.ask("tools/list", json!({}));
    assert_eq!(
        tools["tools"].as_array().map(Vec::len),
        Some(tessera_mcp::tools::registry().len())
    );
    assert_eq!(desk.call("get_tiling_state", json!({}))["layout"], "tall");

    #[cfg(not(target_os = "macos"))]
    {
        let [(first, a), (second, b)] = desk.tiled_when(
            "the layout holds both windows",
            |tiled| matches!(tiled, [(_, a), (_, b)] if a != b),
        )[..] else {
            unreachable!("the wait asks for two windows")
        };
        let swap = desk.call("swap_windows", json!({"left": first, "right": second}));
        assert_eq!(swap["outcome"], "confirmed", "{swap}");
        desk.tiled_when("the two windows change places", |tiled| {
            let x = |id| {
                tiled
                    .iter()
                    .find(|window| window.0 == id)
                    .map(|window| window.1)
            };
            x(first).cmp(&x(second)) == b.cmp(&a)
        });
    }

    #[cfg(any(target_os = "macos", windows))]
    {
        let windows = desk.call("list_windows", json!({}));
        let window = &windows["windows"][0]["id"];
        assert!(window.is_u64(), "UNRUN: the desktop has no window");
        let refusal = desk.call(
            "move_window_to_workspace",
            json!({"window": window, "workspace": 1}),
        );
        assert_eq!(refusal["outcome"], "unsupported", "{refusal}");
        assert_eq!(
            refusal["detail"],
            tessera_control::unsupported_text("window_workspace_move")
        );
    }

    let ratio = desk.call("set_main_ratio", json!({"ratio": 0.65}));
    assert_eq!(ratio["state"]["main_ratio"], 0.65, "{ratio}");
    let wide = desk.call("select_layout", json!({"layout": "wide"}));
    assert_eq!(wide["state"]["layout"], "wide", "{wide}");
    desk.pending.undo_last_arrangement(&mut desk.app);
    let undone = desk.call("get_tiling_state", json!({}));
    assert_eq!(undone["layout"], "tall", "{undone}");
    assert_eq!(undone["main_ratio"], 0.65, "{undone}");

    let Desk { requests, .. } = desk;
    drop(requests);
    assert_eq!(bridge.join().expect("the bridge ends"), Ok(()));
}
