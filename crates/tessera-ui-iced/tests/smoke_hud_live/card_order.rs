// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt in with `--ignored card_order`. The foreground must belong to a different process.

use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, HudPlacement, NativeWindow, NoticeAction};
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::hud::hud;
use tessera_ui::tray::TrayAction;
use tessera_ui::{AppLifecycle, HudHost, Timers};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, FindWindowW, GWL_EXSTYLE, GetForegroundWindow,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    LSFW_LOCK, LockSetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, SM_CXSCREEN, SM_CYSCREEN,
    SetForegroundWindow, WINDOW_STYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE, WindowFromPoint,
};
use windows::core::w;

pub(super) fn requested() -> Option<ExitCode> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [mode, handle] = args.as_slice()
        && mode == "--card-child"
    {
        return Some(card(handle.parse().expect("foreground handle")));
    }
    (args == ["--ignored", "card_order"]).then(foreground)
}

/// `SS_NOTIFY`: without it a static window answers `HTTRANSPARENT` and `WindowFromPoint` skips it.
const SS_NOTIFY: WINDOW_STYLE = WINDOW_STYLE(0x100);

fn foreground() -> ExitCode {
    // SAFETY: built-in class, static UTF-16 strings, no borrowed window data.
    let cover = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Card foreground"),
            WS_POPUP | WS_VISIBLE | SS_NOTIFY,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            None,
            None,
            None,
            None,
        )
        .expect("create the foreground window")
    };
    // SAFETY: this thread owns the window.
    unsafe {
        let _ = SetForegroundWindow(cover);
        assert_eq!(
            GetForegroundWindow(),
            cover,
            "UNRUN: cannot establish foreground"
        );
        assert_eq!(
            WindowFromPoint(POINT { x: 512, y: 384 }),
            cover,
            "UNRUN: work area obscured"
        );
        // The foreground process started the child, so without the lock the child may take the front.
        LockSetForegroundWindow(LSFW_LOCK).expect("UNRUN: cannot lock the foreground");
    }
    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .arg("--card-child")
        .arg((cover.0 as isize).to_string())
        .env_remove("TESSERA_TEST_REPORT")
        .spawn()
        .expect("start iced");
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        if let Some(status) = child.try_wait().expect("iced status") {
            return if status.success() {
                ExitCode::SUCCESS
            } else {
                super::finish_report(tessera_ui_test_support::report::Outcome::Failed(&format!(
                    "child exited with {status}, see its output"
                )));
                ExitCode::FAILURE
            };
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("UNRUN: iced did not finish");
        }
        // SAFETY: dispatch only messages taken from this thread's queue.
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn card(cover: isize) -> ExitCode {
    let runtime = IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    );
    let localizer = Arc::new(Localizer::with_locale("en"));
    let surface = runtime.create_hud(
        Duration::from_secs(60),
        Arc::clone(&localizer),
        super::DrawnValues::DEFAULT,
    );
    let notice = HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Problem")
        .with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &localizer,
        );
    surface.place_within(Rect::new(0, 0, 1024, 768).expect("work area"));
    // SAFETY: queries only, before opening any HUD.
    unsafe {
        assert!(
            FindWindowW(None, w!("Tessera HUD")).is_err(),
            "UNRUN: existing HUD"
        );
        assert_eq!(
            GetForegroundWindow().0 as isize,
            cover,
            "UNRUN: foreground lost before show"
        );
    }
    surface.input().expect("HUD input").bind(Arc::new(|_| {}));
    surface.show(&hud(&notice));
    let deadline = Instant::now() + Duration::from_secs(30);
    runtime.every(Duration::from_millis(20), Box::new(move || {
        if let Some((hwnd, style, middle, foreground)) = sample() {
            println!("DETAIL card_order: hud={hwnd:?} ex_style={style:#x} middle={middle:?} foreground={foreground:?} before={cover:#x}");
            std::process::exit(super::report(&[
                ("interactive", style & WS_EX_TRANSPARENT.0 == 0),
                ("topmost", style & WS_EX_TOPMOST.0 != 0),
                ("card at its middle", middle == hwnd),
                ("foreground unchanged", foreground.0 as isize == cover),
            ]));
        }
        assert!(Instant::now() < deadline, "UNRUN: no visible dressed card");
        true
    }));
    runtime.run(&[]);
    ExitCode::FAILURE
}

fn sample() -> Option<(HWND, u32, HWND, HWND)> {
    // SAFETY: the title is static, output slots are live, and these calls only query windows.
    unsafe {
        let hwnd = FindWindowW(None, w!("Tessera HUD")).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let dressed = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
        if pid != std::process::id()
            || !IsWindowVisible(hwnd).as_bool()
            || style & dressed != dressed
        {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return None;
        }
        let point = POINT {
            x: rect.left.midpoint(rect.right),
            y: rect.top.midpoint(rect.bottom),
        };
        Some((hwnd, style, WindowFromPoint(point), GetForegroundWindow()))
    }
}
