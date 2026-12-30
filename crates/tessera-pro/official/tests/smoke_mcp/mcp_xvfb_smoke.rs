// SPDX-License-Identifier: Elastic-2.0
//! The official `tessera` daemon on the virtual X server (xfwm4) with the MCP
//! server switched on but no Pro licence, and the official `tessera mcp` bridge.
//!
//! Needs the live-session harness (x11 profile or wider); the user's display is
//! refused.

#[allow(unused_imports)]
use crate::common;
#[cfg(feature = "ui-plugins")]
use crate::ui_plugin;
use common::test_env;
use common::x11_session;

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use x11_session::map_titled_window;

const DEADLINE: Duration = Duration::from_secs(30);

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command(display: &str, home: &Path, runtime: &Path) -> Command {
    let executable = std::env::var_os("NEXTEST_BIN_EXE_tessera-official")
        .or_else(|| std::env::var_os("CARGO_BIN_EXE_tessera-official"))
        .expect("the test runner supplies the official binary path");
    let mut command = Command::new(executable);
    #[cfg(feature = "ui-plugins")]
    ui_plugin::provide(&mut command, env!("CARGO_TARGET_TMPDIR"));
    command
        .env("DISPLAY", display)
        .env("WAYLAND_DISPLAY", "")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_RUNTIME_DIR", runtime)
        .env("TESSERA_LANG", "en");
    command
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_pro_the_daemon_serves_no_mcp_and_the_bridge_exits_with_status_four() {
    if !test_env::require_profile("mcp_xvfb_smoke", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);

    let _window = map_titled_window(&display, "mcp-smoke-0").expect("a window");

    let home = tempfile::tempdir().expect("temp home");
    let config_dir = home.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(
        config_dir.join("tessera.yml"),
        "tiling-enabled: true\nmcp-enabled: true\nmcp-mode: control\n\
         enables-layout-hud: false\nrestore-layouts-on-launch: false\n",
    )
    .expect("config");
    let runtime = tempfile::tempdir().expect("runtime dir");
    let log = fs::File::create(home.path().join("tessera.log")).expect("log file");
    let _daemon = Process(
        command(&display, home.path(), runtime.path())
            .env("RUST_LOG", "debug")
            .stdin(Stdio::null())
            .stdout(log.try_clone().expect("log handle"))
            .stderr(log)
            .spawn()
            .expect("start the daemon"),
    );

    // The control socket shows the daemon is up; the MCP socket must not follow.
    let control = runtime.path().join("tessera-control.sock");
    let begun = Instant::now();
    while !control.exists() {
        assert!(
            begun.elapsed() < DEADLINE,
            "the daemon never bound {control:?}:\n{}",
            fs::read_to_string(home.path().join("tessera.log")).unwrap_or_default()
        );
        sleep(Duration::from_millis(100));
    }
    sleep(Duration::from_secs(2));
    let socket = tessera_mcp::ipc::socket_path(Some(runtime.path())).expect("socket path");
    assert!(!socket.exists(), "a Free daemon bound {socket:?}");

    let bridge = command(&display, home.path(), runtime.path())
        .arg("mcp")
        .stdin(Stdio::null())
        .output()
        .expect("run the bridge");
    assert_eq!(
        bridge.status.code(),
        Some(i32::from(tessera_pro::PRO_REQUIRED_EXIT)),
        "{bridge:?}"
    );
    assert!(bridge.stdout.is_empty(), "{bridge:?}");
    let refusal = tessera_i18n::Localizer::with_locale("en")
        .text(tessera_i18n::ids::ERROR_PRO_REQUIRED.as_str());
    assert!(
        String::from_utf8_lossy(&bridge.stderr).contains(&refusal),
        "{bridge:?}"
    );
    assert!(!socket.exists(), "the bridge's reload bound {socket:?}");
}
