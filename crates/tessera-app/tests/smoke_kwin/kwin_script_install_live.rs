// SPDX-License-Identifier: GPL-3.0-or-later
//! An explicit install in the same compositor and controller session.
use crate::common;
use crate::kwin_script_absent_live::{announced, kwin};
use crate::live_harness::{Controller, tessera};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tessera_app::platform::{SessionFacts, integration_for};
use tessera_ui::{IntegrationAction, IntegrationFlow, IntegrationOutcome, IntegrationState};
use x11rb::connection::Connection;

const SCRIPT: &str = "tessera-kwin-wayland";

struct Restore {
    config: PathBuf,
    original: Option<Vec<u8>>,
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
        if let Some(bytes) = &self.original {
            std::fs::write(&self.config, bytes).unwrap();
        } else if self.config.exists() {
            std::fs::remove_file(&self.config).unwrap();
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

#[test]
#[ignore = "requires the KWin VM"]
fn kwin_script_install_live() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !common::test_env::require_profile("kwin_script_install_live", &["kwin-wayland"]) {
        return;
    }
    assert_eq!(
        std::env::var("TESSERA_VM_SESSION").as_deref(),
        Ok("1"),
        "requires a test VM"
    );
    let config = PathBuf::from(std::env::var("XDG_CONFIG_HOME").unwrap()).join("kwinrc");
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
    let original = if config.exists() {
        Some(std::fs::read(&config).unwrap())
    } else {
        None
    };
    if package.exists() {
        std::fs::rename(&package, &backup).unwrap();
    }
    let restore = Restore {
        config,
        package,
        backup,
        original,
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
    let until = Instant::now() + Duration::from_secs(30);
    while announced(&bus).is_none() {
        assert!(daemon.alive() && Instant::now() < until);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(announced(&bus).unwrap().is_empty());
    assert_eq!(
        apply(IntegrationAction::Install),
        IntegrationOutcome::Enabled
    );
    let until = Instant::now() + Duration::from_secs(40);
    while !announced(&bus).is_some_and(|ops| !ops.is_empty()) {
        assert!(daemon.alive() && Instant::now() < until);
        std::thread::sleep(Duration::from_millis(100));
    }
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
    let before = read();
    let until = Instant::now() + Duration::from_secs(40);
    let tiled = loop {
        let frames = read();
        if frames != before && frames[0].intersection(frames[1]).is_none() {
            break true;
        }
        if Instant::now() >= until {
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        tiled,
        "new windows were not tiled after Hello in the original daemon"
    );

    assert!(daemon.alive());
    assert!(
        std::process::Command::new("kwriteconfig6")
            .args([
                "--file",
                "kwinrc",
                "--group",
                "Plugins",
                "--key",
                "tessera-kwin-waylandEnabled",
                "false"
            ])
            .status()
            .unwrap()
            .success()
    );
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
        std::thread::sleep(Duration::from_millis(100));
    }
    crate::integration_window::expect_window(
        daemon.0.id(),
        Duration::from_secs(2),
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
