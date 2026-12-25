// SPDX-License-Identifier: GPL-3.0-or-later
//! What is behind a card shows beside it and takes the clicks there. Needs a Windows desktop.
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::HudHost;
use tessera_ui::hud::{HUD_CARD, Hud, HudNotice, NoticeAction, spoken_text};
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::TrayAction;
use tessera_ui_platform_windows::util::scale_dpi;
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateRectRgn, CreateSolidBrush, DCX_CACHE, DCX_WINDOW, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    FillRect, GetDC, GetDCEx, GetDIBits, GetStockObject, HBRUSH, ReleaseDC, SRCCOPY, SelectObject,
    SetWindowRgn, WHITE_BRUSH,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW, GWL_EXSTYLE, GWL_STYLE,
    GetClassNameW, GetWindowLongPtrW, GetWindowRect, IsWindowVisible, LWA_ALPHA, LWA_COLORKEY,
    RegisterClassW, SetCursorPos, SetLayeredWindowAttributes, WM_LBUTTONDOWN, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WindowFromPoint,
};
use windows::core::{HSTRING, PCWSTR, w};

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

/// A white window of this thread over the whole work area, which counts its clicks.
fn ground() -> HWND {
    let area = crate::common::work_area::primary_work_area();
    // SAFETY: a plain class and window of this thread.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(ground_proc),
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: w!("TesseraGround"),
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            w!("TesseraGround"),
            w!("ground"),
            WS_POPUP | WS_VISIBLE,
            area.x(),
            area.y(),
            area.width() as i32,
            area.height() as i32,
            None,
            None,
            None,
            None,
        )
    }
    .expect("the ground window")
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
        let rows = height as u32;
        let bits = Some(pixels.as_mut_ptr().cast());
        GetDIBits(copy, bitmap, 0, rows, bits, &raw mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
    }
    let mut file = b"BM".to_vec();
    file.extend((54 + 4 * pixels.len() as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(54u32.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend(width.to_le_bytes());
    file.extend((-height).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    file.extend(pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
    std::fs::create_dir_all("C:/tessera-ci/card-badge").unwrap();
    std::fs::write(format!("C:/tessera-ci/card-badge/{name}.bmp"), file).unwrap();
    pixels.iter().map(|pixel| pixel & 0x00ff_ffff).collect()
}

fn click(at: POINT) -> bool {
    let before = CLICKS.load(Ordering::SeqCst);
    let press = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: a real click on the test desktop.
    unsafe {
        SetCursorPos(at.x, at.y).expect("the pointer moves");
        crate::common::uia::pump_for(Duration::from_millis(60));
        SendInput(
            &[press(MOUSEEVENTF_LEFTDOWN), press(MOUSEEVENTF_LEFTUP)],
            size_of::<INPUT>() as i32,
        );
    }
    crate::common::uia::pump_for(Duration::from_millis(250));
    CLICKS.load(Ordering::SeqCst) > before
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn probe() {
    let _live = crate::common::uia::live_window();
    let en = Arc::new(Localizer::with_locale("en"));
    let ground = ground();
    let hud = Win32RuntimeAdapter::new().create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.input().expect("input").bind(Arc::new(|_| {}));
    hud.place_within(crate::common::work_area::primary_work_area());
    let open = NoticeAction {
        label: TextRef::verbatim("Open"),
        action: TrayAction::OpenPreferences,
    };
    for (name, notice) in [
        (
            "layout",
            HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &en),
        ),
        (
            "button",
            HudNotice::from("A card with a button".to_owned()).with_actions(open, None, &en),
        ),
    ] {
        let tree = Hud::tree(&notice);
        hud.show(&tree);
        let title = HSTRING::from(spoken_text(&tree, &en));
        // SAFETY: plain calls on live windows of this process, with live out-pointers.
        let window = crate::common::uia::wait_until(Duration::from_secs(20), || unsafe {
            FindWindowW(PCWSTR::null(), &title)
                .ok()
                .filter(|window| IsWindowVisible(*window).as_bool())
        })
        .expect("the card is shown");
        crate::common::uia::pump_for(Duration::from_secs(2));
        let mut at = RECT::default();
        // SAFETY: plain calls on live windows of this process, with live out-pointers.
        unsafe { GetWindowRect(window, &raw mut at) }.unwrap();
        // SAFETY: plain calls on live windows of this process, with live out-pointers.
        let room = scale_dpi(HUD_CARD.badge_room(), unsafe { GetDpiForWindow(window) });
        eprintln!(
            "PROBE {name} {at:?} room {room} style {:#x} ex {:#x} failures {:?}",
            // SAFETY: plain calls on live windows of this process, with live out-pointers.
            unsafe { GetWindowLongPtrW(window, GWL_STYLE) },
            // SAFETY: plain calls on live windows of this process, with live out-pointers.
            unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) },
            tessera_ui_platform_windows::shell::take_failures()
        );
        let around = RECT {
            left: at.left - 20,
            top: at.top - 20,
            right: at.right + 20,
            bottom: at.bottom + 20,
        };
        let probe = |step: &str| {
            crate::common::uia::pump_for(Duration::from_millis(500));
            let wide = around.right - around.left;
            let pixels = shot(around, &format!("{name}-{step}"));
            for (place, x, y) in [
                ("room", at.right - 30, at.top + 5),
                ("badge", at.left + 30, at.top + 12),
                ("corner", at.left + 1, at.top + room + 1),
                ("low corner", at.right - 2, at.bottom - 2),
                ("card", at.left + 8, at.top + room + 40),
            ] {
                let mut class = [0u16; 64];
                // SAFETY: plain calls on live windows of this process, with live out-pointers.
                let hit = unsafe { WindowFromPoint(POINT { x, y }) };
                // SAFETY: plain calls on live windows of this process, with live out-pointers.
                let len = unsafe { GetClassNameW(hit, &mut class) }.max(0) as usize;
                let pixel = pixels[((y - around.top) * wide + x - around.left) as usize];
                let through = click(POINT { x, y });
                eprintln!(
                    "PROBE {name} {step} {place}: {pixel:06x} hit {} through {through}",
                    String::from_utf16_lossy(&class[..len])
                );
            }
        };
        probe("plain");
        if name == "button" {
            // SAFETY: plain calls on live windows of this process, with live out-pointers.
            unsafe {
                let paint = |fill: u32, area: RECT| {
                    let dc = GetDCEx(Some(window), None, DCX_CACHE | DCX_WINDOW);
                    let brush = CreateSolidBrush(COLORREF(fill));
                    let done = FillRect(dc, &raw const area, brush);
                    let _ = DeleteObject(brush.into());
                    ReleaseDC(Some(window), dc);
                    done
                };
                let whole = RECT {
                    left: 0,
                    top: 0,
                    right: at.right - at.left,
                    bottom: at.bottom - at.top,
                };
                let set =
                    SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA | LWA_COLORKEY);
                eprintln!("PROBE key {set:?} {}", paint(0, whole));
                probe("key-black");
                eprintln!(
                    "PROBE paint {}",
                    paint(0x0001_0101, RECT { top: room, ..whole })
                );
                probe("key-card");
                let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
                let region = CreateRectRgn(0, room, whole.right, whole.bottom);
                eprintln!("PROBE region {}", SetWindowRgn(window, Some(region), true));
                probe("region");
                let _ = SetWindowRgn(window, None, true);
                let _ = SetLayeredWindowAttributes(window, COLORREF(0), 128, LWA_ALPHA);
                probe("half");
            }
        }
    }
    hud.destroy();
    crate::common::uia::pump_for(Duration::from_secs(1));
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}
