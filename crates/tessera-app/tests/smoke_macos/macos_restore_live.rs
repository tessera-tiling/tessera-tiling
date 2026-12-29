// SPDX-License-Identifier: GPL-3.0-or-later
//! Restore a test-owned window through a signed Smoke controller.

use std::time::{Duration, Instant};
use tessera_app_test_support::macos_smoke_controller::MacSmokeController;
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only_titles, wait_for_mac_app};

pub fn run() {
    tessera_backend_test_support::live_session::needs_disposable_desktop("put_windows_back_live");
    let Some(bundle) = std::env::var_os("TESSERA_TEST_APP") else {
        tessera_backend_test_support::live_session::exit_unrun(
            "put_windows_back_live",
            "TESSERA_TEST_APP",
            "no signed Smoke product bundle was supplied",
        );
    };
    let client = SystemAxClient::new();
    if !client.is_process_trusted() {
        tessera_backend_test_support::live_session::exit_unrun(
            "put_windows_back_live",
            "Accessibility",
            "the Smoke test has no Accessibility grant",
        );
    }
    let title = format!("tessera-restore-{}", std::process::id());
    let foreign_title = format!("tessera-restore-foreign-{}", std::process::id());
    let mut windows = OwnWindows::default();
    let pid = windows.open(&[&title]);
    let foreign_pid = windows.open(&[&foreign_title]);
    assert!(wait_for_mac_app(
        pid,
        Instant::now() + Duration::from_secs(20)
    ));
    assert!(wait_for_mac_app(
        foreign_pid,
        Instant::now() + Duration::from_secs(20)
    ));
    let deadline = Instant::now() + Duration::from_secs(20);
    let (window, foreign) = loop {
        let list = client.windows().expect("window inventory");
        let own = list.iter().find(|w| w.pid == Some(pid) && w.title == title);
        let foreign = list
            .iter()
            .find(|w| w.pid == Some(foreign_pid) && w.title == foreign_title);
        if let (Some(own), Some(foreign)) = (own, foreign) {
            break (own.clone(), foreign.clone());
        }
        assert!(
            Instant::now() < deadline,
            "the owned and foreign windows did not appear"
        );
        wait_for_mac_app(pid, deadline);
    };
    assert_eq!(
        window.app_id, foreign.app_id,
        "foreign fixture must share the app identity"
    );
    let before = window.frame;
    let foreign_before = foreign.frame;
    let check_foreign = || {
        assert_eq!(
            client
                .window(foreign.window_id)
                .expect("foreign window")
                .frame,
            foreign_before,
            "foreign window moved"
        )
    };
    let until = |check: &mut dyn FnMut() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(25);
        while !check() {
            check_foreign();
            assert!(Instant::now() < deadline, "window did not settle");
            wait_for_mac_app(pid, deadline);
        }
        check_foreign();
    };
    let config = tiles_only_titles(&window.app_id, &[&title]);
    for repeat in 0..2 {
        let controller = match MacSmokeController::start(std::path::Path::new(&bundle), &config) {
            Ok(controller) => controller,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                drop(windows);
                tessera_backend_test_support::live_session::exit_unrun(
                    "put_windows_back_live",
                    "Accessibility",
                    "the copied Smoke bundle has no Accessibility grant",
                );
            }
            Err(error) => panic!("signed isolated Smoke controller: {error}"),
        };
        until(&mut || client.window(window.window_id).expect("owned window").frame != before);
        assert!(
            controller
                .command()
                .args(["do", "restore-window-positions"])
                .status()
                .expect("restore command")
                .success()
        );
        until(&mut || client.window(window.window_id).expect("owned window").frame == before);
        if repeat == 0 {
            assert!(
                controller
                    .command()
                    .args(["do", "enable-tiling"])
                    .status()
                    .expect("enable command")
                    .success()
            );
            until(&mut || client.window(window.window_id).expect("owned window").frame != before);
            assert!(
                controller
                    .command()
                    .args(["do", "restore-window-positions"])
                    .status()
                    .expect("restore command")
                    .success()
            );
            until(&mut || client.window(window.window_id).expect("owned window").frame == before);
        }
        drop(controller);
        check_foreign();
    }
    println!("test put_windows_back_live ... ok");
    println!("test result: ok. 1 passed; 0 failed");
}
