// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray icon survives a real shell restart: Explorer is killed (it restarts itself in the
//! interactive session and broadcasts `TaskbarCreated`) and the icon comes back without the app
//! being touched. The icon belongs to the WinUI shell, so the reader is UI Automation: the
//! notification-area button carrying the tray tooltip is on the desktop only while Explorer holds it.
//! Needs a Windows desktop session with Explorer running. Off Windows this file is empty (UNRUN).
use crate::common;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use common::uia::{desktop_button_names, tray_icon_center, wait_until};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_menu};
use tessera_ui::{TrayHost, TrayMenuModel};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::w;

const APPEAR: Duration = Duration::from_secs(30);

fn tray_window_exists() -> bool {
    // SAFETY: plain lookup of the shell's taskbar window class.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok_and(|window| !window.0.is_null())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_icon_returns_after_explorer_restarts() {
    let adapter = Win32RuntimeAdapter::new();
    let tray_model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]);
    let tree = tray_menu(&tray_model);
    let _tray = adapter
        .create_tray(
            tray_model.icon(),
            &tree,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
            DrawnValues::DEFAULT,
        )
        .expect("the tray icon is created");
    let tooltip = tooltip_text(&tree, &Localizer::with_locale("en"));
    let shell_holds_icon = || tray_icon_center(&tooltip).is_some();
    assert!(
        wait_until(APPEAR, || shell_holds_icon().then_some(())).is_some(),
        "the shell holds the icon before the restart ({tooltip:?}); desktop buttons: {:?}",
        desktop_button_names()
    );

    let killed = Command::new("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .status()
        .expect("taskkill runs");
    assert!(killed.success(), "Explorer was running and is killed");
    // The shell forgets every icon with its process; the window disappearing proves the kill took.
    wait_until(APPEAR, || (!tray_window_exists()).then_some(()))
        .expect("the taskbar window goes away with Explorer");
    // Windows restarts Explorer itself in the interactive session; start it if it does not.
    if wait_until(Duration::from_secs(10), || {
        tray_window_exists().then_some(())
    })
    .is_none()
    {
        // explorer.exe is the session shell: it outlives the test, and waiting on it would block.
        // It starts in the Windows directory, or it keeps the folder of the run locked.
        #[allow(clippy::zombie_processes)]
        Command::new("explorer.exe")
            .current_dir(std::env::var_os("SystemRoot").expect("SystemRoot is set"))
            .spawn()
            .expect("Explorer starts");
    }
    wait_until(APPEAR, || tray_window_exists().then_some(()))
        .expect("the taskbar window comes back");
    assert!(
        wait_until(APPEAR, || shell_holds_icon().then_some(())).is_some(),
        "the icon is added again after the shell restarts (TaskbarCreated)"
    );
}
