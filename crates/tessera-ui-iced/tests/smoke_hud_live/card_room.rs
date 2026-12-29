// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt in with `--ignored card_room`: real clicks beside a card, on it and on its button, over a
//! window of another process, and what shows there. Needs a Windows desktop.

use std::io::{BufRead, BufReader};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{
    BADGE, HUD_BUTTON, HUD_CARD, HudNotice, HudPlacement, NativeWindow, NoticeAction,
};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::hud::hud;
use tessera_ui::tray::TrayAction;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
    GetSystemMetrics, GetWindowRect, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
    SM_CXSCREEN, SM_CYSCREEN, SetCursorPos, WM_LBUTTONDOWN, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, w};

const CHILD: &str = "--room-child";
const PICTURES: &str = "C:/tessera-ci/iced-badge";

pub(super) fn requested() -> Option<ExitCode> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [mode, notice] = args.as_slice()
        && mode == CHILD
    {
        return Some(card(notice));
    }
    (args == ["--ignored", "card_room"]).then(|| {
        let mut checks = Vec::new();
        for notice in ["layout", "button"] {
            for (ground, color) in [("light", 0x00ff_ffff), ("dark", 0x0020_2020)] {
                look(notice, ground, color, &mut checks);
            }
        }
        for (ground, color) in [("light", 0x00ff_ffff), ("dark", 0x0020_2020)] {
            panel_look(ground, color, &mut checks);
        }
        let checks: Vec<_> = checks
            .iter()
            .map(|(name, ok)| (name.as_str(), *ok))
            .collect();
        ExitCode::from(super::report(&checks) as u8)
    })
}

static CLICKS: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn ground_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_LBUTTONDOWN {
        CLICKS.fetch_add(1, Ordering::SeqCst);
    }
    // SAFETY: passes the arguments of the system on.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// A window of this process in one colour over the whole screen, which counts its clicks.
fn ground(name: &str, color: u32) -> HWND {
    let class = HSTRING::from(format!(
        "TesseraGround-{name}-{}",
        CLICKS.load(Ordering::SeqCst)
    ));
    // SAFETY: a plain class and window of this thread.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(ground_proc),
            hbrBackground: CreateSolidBrush(COLORREF(color)),
            lpszClassName: windows::core::PCWSTR(class.as_ptr()),
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            &class,
            w!("ground"),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            None,
            None,
            None,
            None,
        )
    }
    .expect("the ground window")
}

fn pump(time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        // SAFETY: dispatches only messages taken from the queue of this thread.
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Presses at `at`; whether the ground got it.
fn click(at: POINT) -> bool {
    let before = CLICKS.load(Ordering::SeqCst);
    // SAFETY: a real click on the test desktop.
    unsafe { SetCursorPos(at.x, at.y) }.expect("the pointer moves");
    pump(Duration::from_millis(100));
    for flags in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
        send(flags);
    }
    pump(Duration::from_millis(300));
    CLICKS.load(Ordering::SeqCst) > before
}

fn send(flags: MOUSE_EVENT_FLAGS) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: one initialized input of the size given.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

/// The pixels of `area` of the screen as `0x00RRGGBB`, row by row from the top.
fn shot(area: RECT, name: &str) -> Vec<u32> {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let mut pixels = vec![0u32; (width * height) as usize];
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: copies a part of the screen into `pixels`, which has room for it.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(copy, bitmap.into());
        let (left, top) = (area.left, area.top);
        BitBlt(copy, 0, 0, width, height, Some(screen), left, top, SRCCOPY).expect("a copy");
        SelectObject(copy, old);
        let bits = Some(pixels.as_mut_ptr().cast());
        GetDIBits(
            copy,
            bitmap,
            0,
            height as u32,
            bits,
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
    }
    let mut file = b"BM".to_vec();
    file.extend((54 + 4 * pixels.len() as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend([54, 0, 0, 0, 40, 0, 0, 0]);
    file.extend(width.to_le_bytes());
    file.extend((-height).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    file.extend(pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
    std::fs::create_dir_all(PICTURES).expect("the folder of the pictures");
    std::fs::write(format!("{PICTURES}/{name}.bmp"), file).expect("the picture");
    pixels.iter().map(|pixel| pixel & 0x00ff_ffff).collect()
}

fn look(notice: &str, ground_name: &str, color: u32, checks: &mut Vec<(String, bool)>) {
    let name = format!("{notice}-{ground_name}");
    let below = ground(&name, color);
    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .args([CHILD, notice])
        .env_remove("TESSERA_TEST_REPORT")
        .stdout(Stdio::piped())
        .spawn()
        .expect("start iced");
    let output = child.stdout.take().expect("the output of the card");
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let _ = said.send(line);
        }
    });
    let deadline = Instant::now() + Duration::from_secs(40);
    let window = loop {
        // SAFETY: queries by a static title.
        let found = unsafe { FindWindowW(None, w!("Tessera HUD")) }.ok();
        // SAFETY: a plain query.
        if let Some(found) = found.filter(|hwnd| unsafe { IsWindowVisible(*hwnd) }.as_bool()) {
            break Some(found);
        }
        if Instant::now() > deadline {
            break None;
        }
        pump(Duration::from_millis(100));
    };
    let mut check = |what: &str, ok: bool| checks.push((format!("{name}: {what}"), ok));
    check("the card shows", window.is_some());
    if let Some(window) = window {
        // The fade ends.
        pump(Duration::from_secs(2));
        let mut at = RECT::default();
        // SAFETY: a live out-pointer; a window that closed only makes the call fail.
        unsafe { GetWindowRect(window, &mut at) }.expect("the place of the card");
        // SAFETY: a plain query.
        let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
        let px = |logical: u32| logical as i32 * dpi / 96;
        let around = RECT {
            left: at.left - px(20),
            top: at.top - px(20),
            right: at.right + px(20),
            bottom: at.bottom + px(20),
        };
        let pixels = shot(around, &name);
        let wide = around.right - around.left;
        let pixel = |x: i32, y: i32| pixels[((y - around.top) * wide + x - around.left) as usize];
        let (middle, half) = (at.left.midpoint(at.right), at.top.midpoint(at.bottom));
        for (place, x, y) in [
            ("above the card", middle, at.top - 4),
            ("left of the card", at.left - 4, half),
            ("top left corner", at.left + 1, at.top + 1),
            ("bottom right corner", at.right - 2, at.bottom - 2),
        ] {
            println!(
                "DETAIL card_room: {name} {place} {:06x} dpi {dpi}",
                pixel(x, y)
            );
            check(
                &format!("{place} shows the window below"),
                pixel(x, y) == color,
            );
            let through = click(POINT { x, y });
            check(
                &format!("a click {place} reaches the window below"),
                through,
            );
        }
        let badge = (at.left + px(BADGE.start + 4), at.top + px(BADGE.space + 4));
        let fill = (at.right - px(4), half);
        check(
            "the badge stands on the card",
            pixel(badge.0, badge.1) != pixel(fill.0, fill.1),
        );
        let presses = notice == "button";
        for (place, (x, y)) in [("the badge", badge), ("the card", fill)] {
            let through = click(POINT { x, y });
            check(
                &format!("{place} keeps a click only with a button"),
                through != presses,
            );
        }
        if presses {
            let button = POINT {
                x: at.left + px(HUD_CARD.padding_left + HUD_BUTTON.padding),
                y: at.bottom - px(HUD_CARD.padding_bottom + HUD_CARD.title_font_size),
            };
            check("the button keeps its click", !click(button));
            let said: Vec<_> = heard.try_iter().collect();
            println!("DETAIL card_room: {name} said {said:?}");
            check("one press runs the action once", said == ["PRESSED"]);
            // SAFETY: a plain query; a closed window is not visible.
            let gone = !unsafe { IsWindowVisible(window) }.as_bool();
            check("the press closes the card", gone);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    // SAFETY: this thread owns the window.
    let _ = unsafe { DestroyWindow(below) };
}

/// The shortcuts panel: its corners show the window below, and a click there reaches it.
fn panel_look(ground_name: &str, color: u32, checks: &mut Vec<(String, bool)>) {
    let name = format!("panel-{ground_name}");
    let below = ground(&name, color);
    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .args([CHILD, "panel"])
        .env_remove("TESSERA_TEST_REPORT")
        .spawn()
        .expect("start iced");
    let title = HSTRING::from(shortcuts(&Localizer::with_locale("en")).title);
    let deadline = Instant::now() + Duration::from_secs(40);
    let window = loop {
        // SAFETY: queries by a live title.
        let found = unsafe { FindWindowW(None, &title) }.ok();
        // SAFETY: a plain query.
        let found = found.filter(|hwnd| unsafe { IsWindowVisible(*hwnd) }.as_bool());
        if found.is_some() || Instant::now() > deadline {
            break found;
        }
        pump(Duration::from_millis(100));
    };
    checks.push((format!("{name}: the panel shows"), window.is_some()));
    if let Some(window) = window {
        pump(Duration::from_secs(1));
        let mut at = RECT::default();
        // SAFETY: a live out-pointer; a window that closed only makes the call fail.
        unsafe { GetWindowRect(window, &mut at) }.expect("the place of the panel");
        let pixels = shot(at, &name);
        let last = POINT {
            x: at.right - at.left - 2,
            y: at.bottom - at.top - 2,
        };
        let wide = at.right - at.left;
        for (x, y) in [(1, 1), (last.x, 1), (1, last.y), (last.x, last.y)] {
            let clear = pixels[(y * wide + x) as usize] == color;
            checks.push((
                format!("{name}: corner {x},{y} shows the window below"),
                clear,
            ));
        }
        let through = click(POINT {
            x: at.left + 1,
            y: at.top + 1,
        });
        checks.push((format!("{name}: a click in a corner reaches it"), through));
    }
    let _ = child.kill();
    let _ = child.wait();
    // SAFETY: this thread owns the window.
    let _ = unsafe { DestroyWindow(below) };
}

fn shortcuts(localizer: &Localizer) -> tessera_ui::panel::Panel {
    let model = tessera_ui::PreferencesModel::new(localizer);
    tessera_ui::panel::Panel::build(&model, localizer, 2, 3, "tall", [10, 132, 255])
}

/// The process of the card. It says each press of the button.
fn card(notice: &str) -> ExitCode {
    let runtime = IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    );
    let localizer = Arc::new(Localizer::with_locale("en"));
    if notice == "panel" {
        let mut panel = runtime.create_panel().expect("iced has a panel");
        panel.place_within(Rect::new(0, 0, 1280, 800).expect("work area"));
        panel.show(&shortcuts(&localizer));
        runtime.run(&[]);
        return ExitCode::FAILURE;
    }
    let surface = runtime.create_hud(
        Duration::from_secs(60),
        Arc::clone(&localizer),
        super::DrawnValues::DEFAULT,
    );
    let notice = if notice == "button" {
        HudNotice::told(Level::Info, "Problem").with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &localizer,
        )
    } else {
        HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &localizer)
    };
    surface.place_within(Rect::new(0, 0, 1024, 768).expect("work area"));
    surface
        .input()
        .expect("HUD input")
        .bind(Arc::new(|_| println!("PRESSED")));
    surface.show(&hud(&notice));
    runtime.run(&[]);
    ExitCode::FAILURE
}
