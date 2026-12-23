// SPDX-License-Identifier: GPL-3.0-or-later
//! An explicit install in the same compositor and controller session.
use crate::common;
use crate::kwin_script_absent_live::{announced, kwin};
use crate::live_harness::{Controller, tessera};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tessera_app::platform::{SessionFacts, integration_for};
use tessera_backend_kwin::protocol::{BUS_NAME, INTERFACE, KWinInspectReply, OBJECT_PATH};
use tessera_core::geometry::Rect;
use tessera_ui::{IntegrationAction, IntegrationFlow, IntegrationOutcome, IntegrationState};
use x11rb::connection::Connection;

const SCRIPT: &str = "tessera-kwin-wayland";

#[test]
fn install_refuses_a_foreign_session_before_touching_files() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("kwinrc");
    std::fs::write(&config, b"[Plugins]\nsiblingEnabled=true\n").unwrap();
    for profile in ["gnome-wayland:1", "kwin-wayland:1"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "kwin_script_install_live::kwin_script_install_live",
                "--nocapture",
            ])
            .env("TESSERA_TEST_ENV", profile)
            .env("TESSERA_VM_SESSION", "1")
            .env("HOME", home.path())
            .env("XDG_CONFIG_HOME", home.path())
            .env("XDG_DATA_HOME", home.path())
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(3), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("UNRUN"));
        assert_eq!(
            std::fs::read(&config).unwrap(),
            b"[Plugins]\nsiblingEnabled=true\n"
        );
        assert!(!home.path().join("kwin").exists());
    }
}

struct Restore {
    config: PathBuf,
    package: PathBuf,
    backup: PathBuf,
    loaded: bool,
}

impl Drop for Restore {
    fn drop(&mut self) {
        kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.unloadScript",
            &[SCRIPT],
        );
        if self.package.exists() {
            std::fs::remove_dir_all(&self.package).unwrap();
        }
        if self.backup.exists() {
            std::fs::rename(&self.backup, &self.package).unwrap();
        }
        if self.loaded {
            let file = self.package.join("contents/code/main.js");
            kwin(
                "/Scripting",
                "org.kde.kwin.Scripting.loadScript",
                &[file.to_str().unwrap(), SCRIPT],
            );
            kwin("/Scripting", "org.kde.kwin.Scripting.start", &[]);
        }
    }
}

fn work_areas(bus: &zbus::Connection) -> Vec<Rect> {
    let reply = futures_lite::future::block_on(bus.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        "Inspect",
        &(),
    ))
    .expect("inspect the original daemon");
    let body: String = reply.body().deserialize().unwrap();
    match serde_json::from_str(&body).unwrap() {
        KWinInspectReply::NoSnapshot => Vec::new(),
        KWinInspectReply::Pages(pages) => pages
            .into_iter()
            .flat_map(|page| page.outputs)
            .filter_map(|output| output.work_area?.to_rect())
            .collect(),
    }
}

fn fills_columns([a, b]: [Rect; 2], area: Rect) -> bool {
    let (left, right) = if a.x() < b.x() { (a, b) } else { (b, a) };
    left.x() == area.x()
        && [left, right]
            .iter()
            .all(|r| r.y() == area.y() && r.height() == area.height())
        && left.width().abs_diff(right.width()) <= 1
        && left.width().checked_add(right.width()) == Some(area.width())
        && left.x().checked_add_unsigned(left.width()) == Some(right.x())
        && left.intersection(right).is_none()
}

#[test]
fn columns_accept_settled_frames_but_reject_floating_partial_or_overlapping_pairs() {
    let rect = |x, w, h| Rect::new(x, 32, w, h).unwrap();
    let area = rect(-100, 1201, 800);
    let left = rect(-100, 600, 800);
    let right = rect(500, 601, 800);
    assert!(fills_columns([right, left], area));
    assert!(!fills_columns(
        [rect(-100, 320, 240), rect(500, 320, 240)],
        area
    ));
    assert!(!fills_columns([left, rect(500, 601, 400)], area));
    assert!(!fills_columns([left, rect(499, 601, 800)], area));
    assert!(!fills_columns([left, rect(501, 601, 800)], area));
}

#[test]
#[ignore = "requires the KWin VM"]
fn kwin_script_install_live() {
    if !common::test_env::require_profile("kwin_script_install_live", &["kwin-wayland"]) {
        return;
    }
    assert_eq!(
        std::env::var("TESSERA_VM_SESSION").as_deref(),
        Ok("1"),
        "requires a test VM"
    );
    let config = PathBuf::from(std::env::var("XDG_CONFIG_HOME").unwrap());
    let setting = tessera_backend_test_support::kwin_settings::ScriptSetting::live(&config);
    let config = config.join("kwinrc");
    let package = PathBuf::from(std::env::var("XDG_DATA_HOME").unwrap())
        .join("kwin/scripts")
        .join(SCRIPT);
    let backup = package.with_extension(format!("saved-{}", std::process::id()));
    assert!(!backup.exists());
    let loaded = kwin(
        "/Scripting",
        "org.kde.kwin.Scripting.isScriptLoaded",
        &[SCRIPT],
    )
    .contains("true");
    if package.exists() {
        std::fs::rename(&package, &backup).unwrap();
    }
    let restore = Restore {
        config,
        package,
        backup,
        loaded,
    };
    if loaded {
        kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.unloadScript",
            &[SCRIPT],
        );
    }
    let provider = integration_for(
        SessionFacts::default()
            .with_desktop(Some("KDE"))
            .with_session_type(Some("wayland")),
    )
    .expect("Wayland provider");
    assert_eq!(provider.status().state, IntegrationState::Absent);
    let apply = |action| {
        let mut flow = IntegrationFlow::default();
        flow.request(action, &provider.status().state).unwrap();
        provider.apply(flow.confirm().unwrap()).unwrap()
    };
    let dir = tempfile::tempdir().unwrap();
    // The 320x240 clients otherwise float below the default 500px threshold.
    // Reserve both columns for them even when Preferences or other clients are open.
    let config_dir = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("tessera.yml"),
        r#"float-small-windows: false
layouts: [tall]
floating-is-blacklist: false
floating:
  - id: "*"
    window-titles: ["^install-[ab]$"]
"#,
    )
    .unwrap();
    let mut daemon = Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &dir.path().join("config"),
        )
        .args(["--preferences", "--tiling-enabled"])
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .spawn()
        .unwrap(),
    );
    crate::integration_window::expect_window(
        daemon.0.id(),
        Duration::from_secs(10),
        &[
            "Areas and windows",
            "The KDE Plasma integration is missing",
            "Install…",
        ],
    );
    let bus = futures_lite::future::block_on(zbus::connection::Builder::session().build()).unwrap();
    // Sample the bus and frame predicates on a timer. Keep blocking calls outside the runtime.
    let timer = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let mut interval = timer.block_on(async { tokio::time::interval(Duration::from_millis(100)) });
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut next_sample = || timer.block_on(interval.tick());
    let until = Instant::now() + Duration::from_secs(30);
    while announced(&bus).is_none() {
        assert!(daemon.alive() && Instant::now() < until);
        next_sample();
    }
    assert!(announced(&bus).unwrap().is_empty());
    assert_eq!(
        apply(IntegrationAction::Install),
        IntegrationOutcome::Enabled
    );
    let installed = Instant::now();
    let until = installed + Duration::from_secs(40);
    while !announced(&bus).is_some_and(|ops| !ops.is_empty()) {
        assert!(daemon.alive() && Instant::now() < until);
        next_sample();
    }
    let hello = Instant::now();
    crate::integration_window::expect_window_without(
        daemon.0.id(),
        Duration::from_secs(12),
        &["Areas and windows"],
        &["The KDE Plasma integration is missing", "Install…"],
    );
    eprintln!(
        "missing banner cleared by {:?} after install, {:?} after observing Hello",
        installed.elapsed(),
        hello.elapsed()
    );
    let display = crate::kwin_drag_retile_live::xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let windows = ["install-a", "install-b"]
        .map(|title| common::x11_session::map_titled_window(&display, title).unwrap());
    let read = || {
        windows
            .each_ref()
            .map(|w| common::x11_session::read_visible_frame(&conn, root, w.id()).unwrap())
    };
    let socket =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap()).join("tessera-control.sock");
    let tiling = || common::preferences_control::snapshot(&socket).tiling_enabled;
    let first = read();
    let mut areas = work_areas(&bus);
    let enabled = tiling();
    eprintln!("first frames={first:?} work_areas={areas:?} tiling_enabled={enabled}");
    let until = Instant::now() + Duration::from_secs(40);
    let mut frames = first;
    loop {
        if areas.iter().any(|area| fills_columns(frames, *area)) && tiling() {
            break;
        }
        assert!(
            Instant::now() < until,
            "new windows were not tiled after Hello in the original daemon: frames={frames:?} work_areas={areas:?} tiling_enabled={}",
            tiling()
        );
        next_sample();
        frames = read();
        areas = work_areas(&bus);
    }

    assert!(daemon.alive());
    setting.set(false);
    kwin(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &[SCRIPT],
    );
    kwin("/KWin", "org.kde.KWin.reconfigure", &[]);
    let until = Instant::now() + Duration::from_secs(45);
    while !announced(&bus).is_some_and(|ops| ops.is_empty()) {
        assert!(
            daemon.alive() && Instant::now() < until,
            "script loss was not detected"
        );
        next_sample();
    }
    crate::integration_window::expect_window(
        daemon.0.id(),
        // InspectOperations clears before the controller and Qt publish the new banner.
        Duration::from_secs(12),
        &["The KDE Plasma integration is off", "Turn on…"],
    );
    drop(daemon);

    // Only after both the same-process tiling and the loss notification were observed.
    let start = Instant::now();
    let menu = Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &dir.path().join("config"),
        )
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .spawn()
        .unwrap(),
    );
    crate::integration_window::expect_window(
        menu.0.id(),
        Duration::from_secs(5),
        &["Areas and windows", "Waiting for KWin to answer."],
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    crate::integration_window::expect_window(
        menu.0.id(),
        Duration::from_secs(12),
        &["The KDE Plasma integration is off", "Turn on…"],
    );
    std::fs::write(restore.package.join("contents/code/main.js"), "// old").unwrap();
    assert_eq!(provider.status().state, IntegrationState::Outdated);
    assert_eq!(
        apply(IntegrationAction::Install),
        IntegrationOutcome::Enabled
    );
    assert_eq!(
        apply(IntegrationAction::Remove),
        IntegrationOutcome::Removed {
            cleanup_failures: Vec::new()
        }
    );
    assert!(
        !std::fs::read_to_string(&restore.config)
            .unwrap_or_default()
            .contains("tessera-kwin-waylandEnabled")
    );
    assert!(!restore.package.exists());
}
