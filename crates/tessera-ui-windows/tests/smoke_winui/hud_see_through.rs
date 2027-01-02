// SPDX-License-Identifier: GPL-3.0-or-later
//! What is behind a card or the shortcuts panel shows beside it and takes the clicks there, and
//! its badge is no object for a screen reader. Needs a Windows desktop.
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::hud::{HUD_BUTTON, HUD_CARD, Hud, HudNotice, NoticeAction, spoken_text};
use tessera_ui::panel::{Panel, PanelEvent, PanelSurface};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::tray::TrayAction;
use tessera_ui::{HudHost, HudSurface};
use tessera_ui_platform_windows::util::{scale_dpi, to_logical};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiRuntimeAdapter};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput, VK_ESCAPE, keybd_event,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW, GetForegroundWindow,
    GetWindowRect, HWND_BROADCAST, IsWindowVisible, RegisterClassW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, SetCursorPos, WM_LBUTTONDOWN, WM_SETTINGCHANGE, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

#[path = "hud_see_through/fade.rs"]
mod fade;

/// The visible contrast-theme surface still gives its corners to the ground.
pub(super) fn contrast_corners(name: &str, shadow: bool, capture: &str) {
    let title = HSTRING::from(name);
    let window = shown(PCWSTR(title.as_ptr()));
    let at = fade::window_rect(window);
    let pixels = shot(at, capture);
    let expected = if shadow {
        fade::shadow_corners(window, at, GROUND)
    } else {
        [GROUND; 4]
    };
    for ((x, y), expected) in fade::corners(at).into_iter().zip(expected) {
        let i = ((y - at.top) * (at.right - at.left) + x - at.left) as usize;
        fade::close_colour(pixels[i], expected, if shadow { 2 } else { 0 }, capture);
    }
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

/// Neither white nor black: a window that Windows adds to the ground instead of clearing it shows.
const GROUND: u32 = 0x0060_90a0;

/// A window in that colour, of this thread, over the whole work area, which counts its clicks. A click makes
/// it the window in front only if it `takes_front`.
pub(super) fn ground(takes_front: bool) -> HWND {
    let style = if takes_front {
        WS_EX_TOPMOST
    } else {
        WS_EX_NOACTIVATE | WS_EX_TOPMOST
    };
    let area = crate::common::work_area::work_area();
    // SAFETY: a plain class and window of this thread.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(ground_proc),
            hbrBackground: CreateSolidBrush(COLORREF(GROUND.swap_bytes() >> 8)),
            lpszClassName: w!("TesseraGround"),
            ..Default::default()
        });
        CreateWindowExW(
            style,
            w!("TesseraGround"),
            w!("ground"),
            WS_POPUP | WS_VISIBLE,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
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

/// Keeps the picture `name` of a check that fails. The next try writes over `name`, not over this.
struct KeepRed<'a>(&'a str);

impl Drop for KeepRed<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let folder = "C:/tessera-ci/card-badge";
            let red = format!("{folder}/red-{}-{}.bmp", self.0, std::process::id());
            let _ = std::fs::copy(format!("{folder}/{}.bmp", self.0), red);
        }
    }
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

/// The badge of a card, and the badge of the shortcuts panel.
const CARD_BADGE: PCWSTR = w!("\u{2060}");
const PANEL_BADGE: PCWSTR = w!("\u{2060}\u{2060}");

/// The window titled `title`, once it is on screen.
fn shown(title: PCWSTR) -> HWND {
    // SAFETY: plain queries about windows.
    crate::common::uia::wait_until(Duration::from_secs(20), || unsafe {
        FindWindowW(PCWSTR::null(), title)
            .ok()
            .filter(|window| IsWindowVisible(*window).as_bool())
    })
    .expect("the window is shown")
}

fn is_gone(title: PCWSTR) -> bool {
    // SAFETY: plain queries about windows.
    crate::common::uia::wait_until(Duration::from_secs(10), || unsafe {
        FindWindowW(PCWSTR::null(), title)
            .is_ok_and(|window| IsWindowVisible(window).as_bool())
            .eq(&false)
            .then_some(())
    })
    .is_some()
}

/// The mode of the applications, put back on drop.
struct Mode(bool);

impl Mode {
    fn set(light: bool) {
        let value = if light { "1" } else { "0" };
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let done = std::process::Command::new("reg")
            .args(["add", key, "/v", "AppsUseLightTheme", "/t", "REG_DWORD"])
            .args(["/d", value, "/f"])
            .output();
        assert!(
            done.is_ok_and(|done| done.status.success()),
            "the mode is set"
        );
        let area = HSTRING::from("ImmersiveColorSet");
        // SAFETY: tells every window of the desktop; `area` lives through the call.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(area.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                1000,
                None,
            );
        }
        crate::common::uia::pump_for(Duration::from_secs(1));
    }

    fn keep() -> Self {
        use tessera_ui::EnvironmentAppearance as _;
        let now = tessera_ui_platform_windows::WindowsEnvironmentAppearance::default();
        Self(now.color_scheme() == tessera_ui::ColorScheme::Light)
    }
}

impl Drop for Mode {
    fn drop(&mut self) {
        Self::set(self.0);
    }
}

/// The ground under the shadow of the core at `(x, y)` from the corner of a card `size` large, in
/// logical pixels. A CSS blur is a Gaussian of half its length.
fn shaded(x: f64, y: f64, size: (f64, f64)) -> u32 {
    let sigma = f64::from(HUD_CARD.shadow_blur) / 2.0;
    // The logistic curve is less than 0.01 from the normal one.
    let part = |at: f64| 1.0 / (1.0 + (-1.702 * at / sigma).exp());
    let down = y - f64::from(HUD_CARD.shadow_offset_y);
    let whole = (part(x) - part(x - size.0)) * (part(down) - part(down - size.1));
    let left = 1.0 - whole * f64::from(HUD_CARD.shadow.alpha_percent) / 100.0;
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        color << 8 | (f64::from(GROUND >> shift & 0xff) * left).round() as u32
    })
}

/// Over the ground: the room above `window` is clear and passes the clicks on, the badge is
/// drawn at the end where reading starts and passes them on too, and the four corners are clear.
fn check_edge(window: HWND, name: &str, direction: TextDirection, shadow: bool) -> RECT {
    let mut at = RECT::default();
    // SAFETY: a live window and a live out-pointer.
    unsafe { GetWindowRect(window, &raw mut at) }.expect("the window's place");
    // SAFETY: a live window.
    let dpi = unsafe { GetDpiForWindow(window) };
    let px = |logical: u32| scale_dpi(logical, dpi);
    let around = RECT {
        left: at.left - 20,
        top: at.top - px(40),
        right: at.right + 20,
        bottom: at.bottom + px(56),
    };
    let pixels = shot(around, name);
    let _red = KeepRed(name);
    let wide = around.right - around.left;
    let pixel = |x: i32, y: i32| pixels[((y - around.top) * wide + x - around.left) as usize];
    let long = |device: i32| f64::from(device) * 96.0 / f64::from(dpi);
    let size = (long(at.right - at.left), long(at.bottom - at.top));
    // The ground, under the shadow if there is one. The layers of the shadow are near the curve.
    let is_ground = |x: i32, y: i32| {
        let expected = if shadow {
            shaded(long(x - at.left), long(y - at.top), size)
        } else {
            GROUND
        };
        let near = if shadow { 9 } else { 0 };
        [0, 8, 16].into_iter().all(|shift| {
            let part = |color: u32| color >> shift & 0xff;
            part(pixel(x, y)).abs_diff(part(expected)) <= near
        })
    };
    let (start, end) = match direction {
        TextDirection::Ltr => (at.left + px(20), at.right - px(30)),
        TextDirection::Rtl => (at.right - px(20), at.left + px(30)),
    };
    let above = at.top - px(8);
    assert!(is_ground(end, above), "{name}: the room is clear");
    for down in [6, 20, 40] {
        let y = at.bottom + px(down);
        let drawn = pixel(end, y);
        assert!(
            is_ground(end, y),
            "{name}: {drawn:06x} {down} under the card"
        );
    }
    assert_ne!(pixel(start, above), GROUND, "{name}: the badge is drawn");
    // Below the edge of the window the badge covers the card too.
    let logical = |device: i32| to_logical(device.unsigned_abs(), dpi);
    let card = Rect::new(
        0,
        0,
        logical(at.right - at.left),
        logical(at.bottom - at.top),
    );
    let badge = card
        .and_then(|card| HUD_CARD.badge(card, direction))
        .expect("the core's place of the badge");
    let middle = at.left + px((badge.x() + badge.width() as i32 / 2).unsigned_abs());
    // The badge covers the card inside its tile only, not to the corners of its own window.
    let inward = if direction == TextDirection::Ltr {
        1
    } else {
        -1
    };
    let card = pixel(middle + inward * px(40), at.top + px(23));
    let corner = pixel(middle + inward * px(24), at.top + px(23));
    assert_eq!(
        corner, card,
        "{name}: the window of the badge is clear over the card"
    );
    let tile = pixel(middle - px(12), at.top + px(10));
    assert_ne!(
        tile, card,
        "{name}: the badge stands above the edge of the card"
    );
    for (corner, x, y) in [
        ("top left", at.left, at.top),
        ("top right", at.right - 1, at.top),
        ("bottom left", at.left, at.bottom - 1),
        ("bottom right", at.right - 1, at.bottom - 1),
    ] {
        if !is_ground(x, y) {
            // Shows whether the corner stays like this.
            crate::common::uia::pump_for(Duration::from_secs(1));
            shot(around, &format!("red-{name}-later-{}", std::process::id()));
        }
        let drawn = pixel(x, y);
        assert!(
            is_ground(x, y),
            "{name}: {drawn:06x} in the {corner} corner"
        );
    }
    for (place, x, y) in [
        ("room", end, above),
        ("badge", start, above),
        ("shadow", end, at.bottom + px(20)),
    ] {
        let at = POINT { x, y };
        assert!(click(at), "{name}: a click on the {place} goes below");
    }
    at
}

/// A screen reader finds `window` under the desktop, with the name `name`, and nothing of the
/// badge: neither its window, nor its picture, nor a stop for the keyboard.
fn check_objects(window: HWND, name: &str, badge: HWND) {
    use windows::Win32::UI::Accessibility::{TreeScope_Children, TreeScope_Subtree};
    let found = crate::common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let process = root.CurrentProcessId()?;
            let title = root.CurrentName()?.display().to_string();
            let seen = automation.ControlViewCondition()?;
            let all = automation
                .GetRootElement()?
                .FindAll(TreeScope_Children, &seen)?;
            let mut beside = Vec::new();
            for index in 0..all.Length()? {
                let object = all.GetElement(index)?;
                if object.CurrentProcessId()? == process {
                    beside.push(object.CurrentName()?.display().to_string());
                }
            }
            let badge = automation.ElementFromHandle(badge)?;
            let parts = badge.FindAll(TreeScope_Subtree, &seen)?;
            let mut heard = Vec::new();
            for index in 0..parts.Length()? {
                let part = parts.GetElement(index)?;
                heard.push(format!(
                    "{:?} {} {}",
                    part.CurrentControlType()?,
                    part.CurrentClassName()?.display(),
                    part.CurrentName()?.display()
                ));
            }
            Ok((title, beside, heard))
        }
    });
    let (title, beside, heard) = found.expect("the tree can be read");
    assert_eq!(title, name, "the name of the window");
    assert_eq!(
        (beside, heard),
        (vec![name.to_owned()], Vec::new()),
        "the objects of this program on the desktop, and those of the badge"
    );
}

fn language(direction: TextDirection) -> Arc<Localizer> {
    Arc::new(Localizer::with_locale("en").with_text_direction(direction))
}

fn cards(localizer: &Arc<Localizer>) -> Box<dyn HudSurface> {
    let hud = Win32RuntimeAdapter::new().create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(localizer),
        DrawnValues::DEFAULT,
    );
    hud.input().expect("input").bind(Arc::new(|_| {}));
    hud.place_within(crate::common::work_area::primary_work_area());
    hud
}

fn with_button(localizer: &Localizer) -> HudNotice {
    let open = NoticeAction {
        label: TextRef::verbatim("Open"),
        action: TrayAction::OpenPreferences,
    };
    HudNotice::told(Level::Info, "A card with a button").with_actions(open, None, localizer)
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn what_is_behind_a_card_shows_beside_its_badge_and_takes_the_clicks_there() {
    let _live = crate::common::uia::live_window();
    let _mode = Mode::keep();
    let ground = ground(false);
    for (mode, light) in [("light", true), ("dark", false)] {
        Mode::set(light);
        for direction in [TextDirection::Ltr, TextDirection::Rtl] {
            let en = language(direction);
            let hud = cards(&en);
            let button = with_button(&en);
            let warning = HudNotice::told(Level::Warning, "The settings file has a problem");
            for (kind, notice, takes_click) in [
                (
                    "layout",
                    HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &en),
                    false,
                ),
                (
                    "notice",
                    HudNotice::told(Level::Info, "Tiling is on"),
                    false,
                ),
                ("warning", warning, false),
                ("button", button, true),
            ] {
                let tree = Hud::tree(&notice);
                hud.show(&tree);
                let title = HSTRING::from(spoken_text(&tree, &en));
                let window = shown(PCWSTR(title.as_ptr()));
                crate::common::uia::pump_for(Duration::from_secs(2));
                let name = format!("{kind}-{mode}-{direction:?}");
                let at = check_edge(window, &name, direction, true);
                // SAFETY: a live window.
                let dpi = unsafe { GetDpiForWindow(window) };
                let card = POINT {
                    x: at.left + scale_dpi(8, dpi),
                    y: at.top + scale_dpi(40, dpi),
                };
                // A card without a button takes no click at all.
                assert_eq!(click(card), !takes_click, "{name}: a click on the card");
            }
            hud.destroy();
            crate::common::uia::pump_for(Duration::from_secs(1));
        }
    }
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_badge_is_no_second_object_for_a_screen_reader() {
    let _live = crate::common::uia::live_window();
    let en = language(TextDirection::Ltr);
    let hud = cards(&en);
    let tree = Hud::tree(&with_button(&en));
    hud.show(&tree);
    let name = spoken_text(&tree, &en);
    let title = HSTRING::from(&name);
    let card = shown(PCWSTR(title.as_ptr()));
    let badge = shown(CARD_BADGE);
    crate::common::uia::pump_for(Duration::from_secs(1));
    check_objects(card, &name, badge);
    hud.destroy();
    assert!(is_gone(CARD_BADGE), "the badge goes with its card");

    let (mut guide, panel) = open_panel(TextDirection::Ltr);
    let title = HSTRING::from(&panel.title);
    let window = shown(PCWSTR(title.as_ptr()));
    let badge = shown(PANEL_BADGE);
    crate::common::uia::pump_for(Duration::from_secs(1));
    check_objects(window, &panel.title, badge);
    guide.close();
    assert!(is_gone(PANEL_BADGE), "the badge goes with the panel");
}

/// The shortcuts panel on the primary work area, as the application opens it.
fn open_panel(direction: TextDirection) -> (Box<dyn PanelSurface>, Panel) {
    let mut panel = tessera_ui_test_support::conformance::guide::fixture("dark");
    panel.direction = direction;
    let mut guide = WinUiRuntimeAdapter::new()
        .create_panel()
        .expect("Windows has the panel");
    guide.place_within(crate::common::work_area::primary_work_area());
    guide.show(&panel);
    (guide, panel)
}

fn ends(guide: &mut dyn PanelSurface) -> Option<PanelEvent> {
    crate::common::uia::wait_until(Duration::from_secs(10), || {
        guide
            .event()
            .filter(|event| !matches!(event, PanelEvent::Held(_)))
    })
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_shortcuts_panel_has_its_badge_in_a_window_that_takes_no_click() {
    let _live = crate::common::uia::live_window();
    let _mode = Mode::keep();
    for (mode, light) in [("light", true), ("dark", false)] {
        Mode::set(light);
        for direction in [TextDirection::Ltr, TextDirection::Rtl] {
            let ground = ground(false);
            let (mut guide, mut panel) = open_panel(direction);
            let title = HSTRING::from(&panel.title);
            let window = shown(PCWSTR(title.as_ptr()));
            shown(PANEL_BADGE);
            crate::common::uia::pump_for(Duration::from_secs(2));
            // SAFETY: reads the foreground window.
            let front = unsafe { GetForegroundWindow() };
            assert_eq!(front, window, "the panel is in front");
            // Each held key shows the panel again.
            panel.held = panel.bands[0].chord;
            guide.show(&panel);
            panel.held = Default::default();
            guide.show(&panel);
            crate::common::uia::pump_for(Duration::from_secs(1));
            check_edge(
                window,
                &format!("panel-{mode}-{direction:?}"),
                direction,
                false,
            );
            assert!(
                matches!(guide.event(), Some(PanelEvent::Held(_))),
                "a click on the badge does not end the panel"
            );
            guide.close();
            assert!(is_gone(PCWSTR(title.as_ptr())), "the panel closes");
            assert!(is_gone(PANEL_BADGE), "the badge goes with the panel");
            // SAFETY: the window belongs to this thread.
            let _ = unsafe { DestroyWindow(ground) };
        }
    }
}

/// The three ways of the prototype to close the panel.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn esc_the_shortcut_and_a_click_outside_close_the_panel() {
    let _live = crate::common::uia::live_window();
    let press = |key: u8| {
        // SAFETY: a real key on the test desktop, down and up.
        unsafe {
            keybd_event(key, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
        }
    };
    let ground = ground(true);
    for way in ["Esc", "outside", "shortcut"] {
        let (mut guide, panel) = open_panel(TextDirection::Ltr);
        let title = HSTRING::from(&panel.title);
        let window = shown(PCWSTR(title.as_ptr()));
        crate::common::uia::pump_for(Duration::from_secs(2));
        let mut at = RECT::default();
        // SAFETY: a live window, a live out-pointer and the foreground window.
        unsafe {
            GetWindowRect(window, &raw mut at).expect("the panel's place");
            assert_eq!(
                GetForegroundWindow(),
                window,
                "{way}: the panel is in front"
            );
        }
        match way {
            "Esc" => press(VK_ESCAPE.0 as u8),
            "outside" => {
                let outside = POINT {
                    x: at.left - 40,
                    y: at.top + 60,
                };
                assert!(click(outside), "the window behind gets the click");
            }
            // The application answers its shortcut, which opened the panel, with this.
            _ => guide.close(),
        }
        assert!(
            matches!(ends(&mut *guide), Some(PanelEvent::Closed)),
            "{way}"
        );
        assert!(is_gone(PCWSTR(title.as_ptr())), "{way} closes the panel");
    }
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_button_of_a_card_keeps_the_space_of_the_core_from_the_text() {
    use tessera_ui::toolkit::layout::TranslationTable as _;
    let _live = crate::common::uia::live_window();
    let en = language(TextDirection::Ltr);
    let hud = cards(&en);
    let detail = with_button(&en).with_line("A detail");
    for (above, notice) in [
        ("A card with a button", with_button(&en)),
        ("A detail", detail),
    ] {
        let tree = Hud::tree(&notice);
        hud.show(&tree);
        let title = HSTRING::from(spoken_text(&tree, &en));
        let window = shown(PCWSTR(title.as_ptr()));
        crate::common::uia::pump_for(Duration::from_secs(1));
        let place = |name: &str| {
            crate::common::uia::with_uia(window, |automation, root| {
                // SAFETY: a plain query of the live element.
                unsafe {
                    crate::common::uia::named_element(automation, root, name)?
                        .CurrentBoundingRectangle()
                }
            })
            .expect("the part is on the card")
        };
        let gap = HudParts::of(&tree)
            .and_then(|parts| parts.gap)
            .expect("the core's space");
        let gap = crate::common::uia::px(window, Win32Translation.spacing(gap));
        let drawn = place("Open").top - place(above).bottom;
        assert!(
            drawn.abs_diff(gap) <= 1,
            "{drawn} pixels, the core says {gap}"
        );
        let mut at = RECT::default();
        // SAFETY: a live window and a live out-pointer.
        unsafe { GetWindowRect(window, &raw mut at) }.expect("the card's place");
        let under = at.bottom - place("Open").bottom;
        let padding = crate::common::uia::px(window, HUD_CARD.padding_bottom);
        assert!(
            under.abs_diff(padding) <= 1,
            "{under} pixels under the button, the core says {padding}"
        );
    }
    hud.destroy();
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_button_of_a_card_has_the_look_of_the_core() {
    use tessera_ui::toolkit::names::ColorSpec;
    use windows::Win32::UI::Accessibility::TreeScope_Descendants;
    let _live = crate::common::uia::live_window();
    let _mode = Mode::keep();
    let ground = ground(false);
    let en = language(TextDirection::Ltr);
    for (mode, light) in [("light", true), ("dark", false)] {
        Mode::set(light);
        let hud = cards(&en);
        let tree = Hud::tree(&with_button(&en));
        hud.show(&tree);
        let title = HSTRING::from(spoken_text(&tree, &en));
        let window = shown(PCWSTR(title.as_ptr()));
        // SAFETY: moves the pointer away from the card.
        unsafe { SetCursorPos(1, 1) }.expect("the pointer moves");
        crate::common::uia::pump_for(Duration::from_secs(2));
        let (button, label) = crate::common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let button = crate::common::uia::named_element(automation, root, "Open")?;
                let label =
                    button.FindFirst(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                Ok((
                    button.CurrentBoundingRectangle()?,
                    label.CurrentBoundingRectangle()?,
                ))
            }
        })
        .expect("the button and its label");
        let px = |logical| crate::common::uia::px(window, logical);
        let high = button.bottom - button.top;
        assert!(high.abs_diff(px(HUD_BUTTON.height)) <= 1, "{high} high");
        // The label has a little more room than its letters.
        for side in [label.left - button.left, button.right - label.right] {
            let padding = px(HUD_BUTTON.padding);
            assert!(
                (padding - 1..=padding + px(3)).contains(&side),
                "{side} pixels beside the label, the core says {padding}"
            );
        }
        let around = RECT {
            left: button.left - px(6),
            ..button
        };
        let middle = (high / 2 * (around.right - around.left)) as usize;
        let look = |name: &str, fill: ColorSpec| {
            let pixels = shot(around, name);
            let (card, drawn) = (pixels[middle], pixels[middle + px(12) as usize]);
            assert_eq!(pixels[px(6) as usize], card, "{name}: the corner is round");
            let words = Win32Translation::role(fill.role, true);
            for shift in [0, 8, 16] {
                let part = |color: u32| i64::from(color >> shift & 0xff);
                // The table writes blue where a pixel has red.
                let ink = i64::from(words >> (16 - shift) & 0xff);
                let core = part(card) + (ink - part(card)) * i64::from(fill.alpha) / 100;
                assert!(
                    part(drawn).abs_diff(core) <= 2,
                    "{name}: {drawn:06x} on {card:06x}, the core says {core:02x} at {shift}"
                );
            }
        };
        look(&format!("button-rest-{mode}"), HUD_BUTTON.fill);
        // SAFETY: moves the pointer onto the button.
        unsafe { SetCursorPos(button.left + px(20), button.top + px(4)) }
            .expect("the pointer moves");
        // WinUI hears of a pointer that a device moves, not of one that a program places.
        let step = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 1,
                    dwFlags: MOUSEEVENTF_MOVE,
                    ..Default::default()
                },
            },
        };
        for _ in 0..8 {
            // SAFETY: one initialized input of the size given.
            unsafe { SendInput(&[step], size_of::<INPUT>() as i32) };
            crate::common::uia::pump_for(Duration::from_millis(60));
        }
        crate::common::uia::pump_for(Duration::from_secs(1));
        look(&format!("button-hover-{mode}"), HUD_BUTTON.hover);
        hud.destroy();
        crate::common::uia::pump_for(Duration::from_secs(1));
    }
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_card_cuts_no_line_of_its_text() {
    let _live = crate::common::uia::live_window();
    let en = language(TextDirection::Ltr);
    let hud = cards(&en);
    let ground = ground(false);
    // The two cards differ in the room under the text only: a line that is cut on the first one
    // reaches lower on the second one.
    let depth = |text: &str, notice: HudNotice, name: &str| {
        let tree = Hud::tree(&notice);
        hud.show(&tree);
        let title = HSTRING::from(spoken_text(&tree, &en));
        let window = shown(PCWSTR(title.as_ptr()));
        crate::common::uia::pump_for(Duration::from_secs(2));
        let mut at = RECT::default();
        // SAFETY: a live window and a live out-pointer.
        unsafe { GetWindowRect(window, &raw mut at) }.expect("the card's place");
        let px = |logical| crate::common::uia::px(window, logical);
        // From under the badge to the end of the first line, left of the end of the text.
        let part = RECT {
            left: at.left + px(HUD_CARD.padding_left),
            top: at.top + px(HUD_CARD.padding_top),
            right: at.left + px(HUD_CARD.padding_left) + px(60),
            bottom: at.top + px(HUD_CARD.padding_top) + px(HUD_CARD.title_font_size * 3 / 2),
        };
        let pixels = shot(part, name);
        let wide = (part.right - part.left) as usize;
        let inked = |row: &[u32]| row.iter().any(|pixel| pixel & 0xff > 0x90);
        let rows: Vec<bool> = pixels.chunks(wide).map(inked).collect();
        let first = rows.iter().position(|ink| *ink).expect(text);
        let last = rows.iter().rposition(|ink| *ink).expect(text);
        last - first
    };
    let text = "gjpqy";
    let alone = depth(text, HudNotice::told(Level::Info, text), "line-alone");
    let more = HudNotice::told(Level::Info, text).with_line("aeo");
    let above = depth(text, more, "line-above");
    assert_eq!(alone, above, "the height of the letters of one line");
    hud.destroy();
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_card_in_portuguese_has_its_shadow_and_its_badge() {
    let _live = crate::common::uia::live_window();
    let _mode = Mode::keep();
    let ground = ground(false);
    let pt = Arc::new(Localizer::with_locale("pt-BR"));
    for (mode, light) in [("light", true), ("dark", false)] {
        Mode::set(light);
        let hud = cards(&pt);
        let warning = HudNotice::told(Level::Warning, "O arquivo de configuração tem um problema")
            .with_line("Linha 12: valor não aceito");
        let open = NoticeAction {
            label: TextRef::verbatim("Abrir"),
            action: TrayAction::OpenPreferences,
        };
        for (kind, notice) in [
            (
                "layout",
                HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &pt),
            ),
            ("warning", warning.clone()),
            ("button", warning.with_actions(open, None, &pt)),
        ] {
            let tree = Hud::tree(&notice);
            hud.show(&tree);
            let title = HSTRING::from(spoken_text(&tree, &pt));
            let window = shown(PCWSTR(title.as_ptr()));
            crate::common::uia::pump_for(Duration::from_secs(2));
            check_edge(
                window,
                &format!("pt-{kind}-{mode}"),
                TextDirection::Ltr,
                true,
            );
        }
        hud.destroy();
        crate::common::uia::pump_for(Duration::from_secs(1));
    }
    // SAFETY: the window belongs to this thread.
    let _ = unsafe { DestroyWindow(ground) };
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_painted_german_layout_card_meets_contrast() {
    use tessera_ui_test_support::conformance::hud::{
        PaintedHudContrast, assert_painted_hud_contrast, painted_label_pair,
    };

    let _live = crate::common::uia::live_window();
    let _mode = Mode::keep();
    let below = ground(false);
    let de = Arc::new(Localizer::with_locale("de"));
    let layout = HudNotice::layout_card(LayoutId::Tall, Some("Arbeitsbereich"), Some(3), &de);
    let notice = layout.clone().with_actions(
        NoticeAction {
            label: TextRef::verbatim("Öffnen"),
            action: TrayAction::OpenPreferences,
        },
        None,
        &de,
    );
    let tree = Hud::tree(&notice);
    let title = HSTRING::from(spoken_text(&tree, &de));
    assert_painted_hud_contrast(|scheme, accent| {
        Mode::set(!scheme.is_dark());
        tessera_ui::plugin::notify_accent(Some(accent));
        let hud = cards(&de);
        hud.show(&tree);
        let window = shown(PCWSTR(title.as_ptr()));
        crate::common::uia::pump_for(Duration::from_secs(2));
        let mut frame = RECT::default();
        // SAFETY: a live window and a live out-pointer.
        unsafe { GetWindowRect(window, &raw mut frame) }.expect("the card's place");
        let place = |name: &str| {
            crate::common::uia::with_uia(window, |automation, root| {
                // SAFETY: plain queries over the live UI Automation tree.
                unsafe {
                    crate::common::uia::named_element(automation, root, name)?
                        .CurrentBoundingRectangle()
                }
            })
            .expect("a shown card part")
        };
        for text in [layout.title.as_deref(), layout.detail.as_deref()]
            .into_iter()
            .flatten()
        {
            let at = place(text);
            assert!(
                at.left >= frame.left
                    && at.right <= frame.right
                    && at.top >= frame.top
                    && at.bottom <= frame.bottom
                    && at.right > at.left
                    && at.bottom > at.top,
                "German text fits: {text}: {at:?}"
            );
        }
        let pixels = shot(frame, "german-layout-contrast");
        let stride = (frame.right - frame.left) as usize;
        let at = |x: i32, y: i32| {
            let pixel = pixels[(y - frame.top) as usize * stride + (x - frame.left) as usize];
            [16, 8, 0].map(|shift| (pixel >> shift) as u8)
        };
        let b = place("Öffnen");
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        let label = painted_label_pair(
            (b.top + h / 4..b.bottom - h / 4)
                .flat_map(|y| (b.left + w / 8..b.right - w / 8).map(move |x| at(x, y))),
        );
        let px = |logical| crate::common::uia::px(window, logical);
        let x = frame.left + px(HUD_CARD.padding_left);
        let y =
            (frame.top + px(HUD_CARD.padding_top) + frame.bottom - px(HUD_CARD.padding_bottom)) / 2;
        let drawing = [
            at(x + px(HUD_CARD.thumbnail_width / 4), y),
            at(x + px(1), y),
        ];
        hud.destroy();
        crate::common::uia::pump_for(Duration::from_millis(200));
        PaintedHudContrast { label, drawing }
    });
    tessera_ui::plugin::notify_accent(None);
    // SAFETY: the ground window belongs to this thread.
    let _ = unsafe { DestroyWindow(below) };
}
