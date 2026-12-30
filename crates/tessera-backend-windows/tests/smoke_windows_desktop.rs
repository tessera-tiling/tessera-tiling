// SPDX-License-Identifier: GPL-3.0-or-later
//! Native desktop scenarios of the Windows backend: tiling at the monitors' own scale, the
//! foreground rule, UIPI against a real elevated window, `RegisterHotKey` across a reload,
//! bounded title reads and pick cancel, shell restarts and display changes.
//!
//! Tier 4: they need the interactive session of a Windows 11 desktop and run one at a time
//! (`--test-threads=1`: they share the cursor, the keyboard and the client's window class).
//! Run with `cargo nextest run --profile tier4 --run-ignored only -p tessera-backend-windows
//! --test smoke_windows_desktop`.
//! Every scenario prints `EVIDENCE ...` lines (run with `--nocapture`) so a run can be recorded.
//! Windows of this process stand in for other applications; the ones that must belong to another
//! process (a window that holds the foreground, a window that never answers) are made by this
//! same executable, started again with `TESSERA_NATIVE_HELPER`.
#![cfg(windows)]
#![allow(unsafe_code)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tessera_backend::facets::{
    GlobalHotkeyRegister, GlobalHotkeyUnregister, KeyBinding, KeyChord, Modifiers, ShortcutAction,
    WindowFocusRequest,
};
use tessera_backend::operation::{Clock, SystemClock};
use tessera_backend::timing::{PICK_TIMEOUT, TITLE_READ_TIMEOUT_MS};
use tessera_backend::{BackendEvent, DiagnosticCode, OperationResult, SessionDriver};
use tessera_backend_test_support::windows_live;
use tessera_backend_windows::types::DesktopLayout;
use tessera_backend_windows::{
    Hwnd, RawRect, SystemWin32Client, Win32Client, WindowsUser32Session,
};
use tessera_core::geometry::Rect;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    CDS_FULLSCREEN, CDS_TYPE, ChangeDisplaySettingsExW, DEVMODEW, DISP_CHANGE_SUCCESSFUL,
    ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplaySettingsW,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    CreateProcessW, OpenProcess, OpenProcessToken, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEINPUT, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_MENU,
    VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
    GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsHungAppWindow,
    LSFW_LOCK, LockSetForegroundWindow, MSG, PostMessageW, RegisterClassW, SetCursorPos,
    SetForegroundWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_GETTEXTLENGTH, WM_LBUTTONDOWN, WNDCLASSW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

const WAIT: Duration = Duration::from_secs(5);
const HELPER_ENV: &str = "TESSERA_NATIVE_HELPER";
const ELEVATED_TASK: &str = "tessera-elevated-fixture";

type Session = WindowsUser32Session<SystemWin32Client>;

fn evidence(line: impl std::fmt::Display) {
    println!("EVIDENCE {line}");
}

/// The client first: it fixes the process to per-monitor DPI awareness, which the fixture
/// windows must be created under.
fn live() -> (Arc<SystemWin32Client>, Session) {
    windows_live::wait_for_clear_desktop();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let client = Arc::new(SystemWin32Client::new(Arc::clone(&clock)).expect("the client starts"));
    let session = WindowsUser32Session::new(Arc::clone(&client), clock);
    (client, session)
}

// ------------------------------------------------------------------ fixture windows

static CLICKS: AtomicUsize = AtomicUsize::new(0);
/// While set, a fixture window sleeps this long when asked for its title length: a window that
/// does not answer in time.
static STALL_MS: AtomicUsize = AtomicUsize::new(0);

extern "system" fn fixture_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_LBUTTONDOWN {
        CLICKS.fetch_add(1, Ordering::SeqCst);
    }
    if message == WM_GETTEXTLENGTH {
        let stall = STALL_MS.load(Ordering::SeqCst);
        if stall > 0 {
            std::thread::sleep(Duration::from_millis(stall as u64));
        }
    }
    // SAFETY: the arguments come straight from the system's dispatch of this window's message.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn register_fixture_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let class = WNDCLASSW {
            lpfnWndProc: Some(fixture_procedure),
            lpszClassName: w!("TesseraNativeDesktopFixture"),
            ..Default::default()
        };
        // SAFETY: `class` is fully initialised and its pointers are `'static`.
        assert_ne!(unsafe { RegisterClassW(&class) }, 0, "the class registers");
    });
}

/// A visible top-level window of this process, with a message pump of its own.
struct Fixture {
    hwnd: HWND,
    pump: Option<JoinHandle<()>>,
}

impl Fixture {
    /// `at` is physical pixels `(x, y, width, height)`.
    fn open(title: &str, at: (i32, i32, i32, i32)) -> Self {
        Self::open_with_ex_style(title, at, WINDOW_EX_STYLE(0))
    }

    /// Topmost fixture so an interactive session window cannot cover the click target.
    fn open_topmost(title: &str, at: (i32, i32, i32, i32)) -> Self {
        Self::open_with_ex_style(title, at, WS_EX_TOPMOST)
    }

    fn open_with_ex_style(
        title: &str,
        at: (i32, i32, i32, i32),
        ex_style: WINDOW_EX_STYLE,
    ) -> Self {
        register_fixture_class();
        let title = HSTRING::from(title);
        let (sent, received) = mpsc::channel();
        let pump = std::thread::spawn(move || {
            // SAFETY: the class is registered; every other argument is plain data.
            let hwnd = unsafe {
                CreateWindowExW(
                    ex_style,
                    w!("TesseraNativeDesktopFixture"),
                    &title,
                    WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 | WS_VISIBLE.0),
                    at.0,
                    at.1,
                    at.2,
                    at.3,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("the fixture window is created");
            sent.send(hwnd.0 as isize).expect("the test is waiting");
            let mut message = MSG::default();
            // SAFETY: `message` is a valid out-pointer; `WM_CLOSE` below ends the loop.
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                // SAFETY: `message` was filled by `GetMessageW`.
                unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                if message.message == WM_CLOSE {
                    // SAFETY: the window belongs to this thread.
                    unsafe { DestroyWindow(message.hwnd) }.ok();
                    break;
                }
            }
        });
        let raw = received.recv_timeout(WAIT).expect("the fixture reports");
        Self {
            hwnd: HWND(raw as *mut _),
            pump: Some(pump),
        }
    }

    fn id(&self) -> tessera_core::layout::WindowId {
        self.handle().to_window_id()
    }

    fn handle(&self) -> Hwnd {
        Hwnd::new(self.hwnd.0 as u64)
    }

    fn center(&self) -> (i32, i32) {
        let rect = window_rect(self.hwnd);
        ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2)
    }

    fn cloak(&self, cloaked: bool) {
        let value = i32::from(cloaked);
        // SAFETY: `value` is a live `BOOL`-sized buffer and the size matches it.
        unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_CLOAK,
                std::ptr::from_ref(&value).cast(),
                size_of::<i32>() as u32,
            )
        }
        .expect("the owner cloaks its own window");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // SAFETY: posting to a window handle is sound for any value; a gone window just fails.
        unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.ok();
        if let Some(pump) = self.pump.take() {
            pump.join().expect("the fixture pump ends");
        }
    }
}

fn window_rect(hwnd: HWND) -> RawRect {
    let mut rect = Default::default();
    // SAFETY: `rect` is a live, writable RECT.
    unsafe { GetWindowRect(hwnd, &mut rect) }.expect("the window rect reads");
    RawRect::new(rect.left, rect.top, rect.right, rect.bottom)
}

fn foreground() -> isize {
    // SAFETY: `GetForegroundWindow` has no preconditions.
    unsafe { GetForegroundWindow() }.0 as isize
}

// ------------------------------------------------------------------------------ input

fn key_events(keys: &[(VIRTUAL_KEY, bool)]) -> Vec<INPUT> {
    keys.iter()
        .map(|&(key, up)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                    ..Default::default()
                },
            },
        })
        .collect()
}

fn send(inputs: &[INPUT]) {
    // SAFETY: `inputs` is a valid slice of fully initialised `INPUT`s and the size matches.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, inputs.len(), "every input is injected");
}

/// Ctrl+Alt+`letter`, pressed and released.
fn press_chord(letter: u8) {
    let key = VIRTUAL_KEY(u16::from(letter));
    send(&key_events(&[
        (VK_CONTROL, false),
        (VK_MENU, false),
        (key, false),
        (key, true),
        (VK_MENU, true),
        (VK_CONTROL, true),
    ]));
}

/// A Shift tap: real input makes this process the one the system lets take the foreground.
fn tap_input() {
    send(&key_events(&[(VK_SHIFT, false), (VK_SHIFT, true)]));
}

fn click_at(point: (i32, i32)) {
    // SAFETY: plain coordinates.
    unsafe { SetCursorPos(point.0, point.1) }.expect("the cursor moves");
    let input = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    send(&[input(MOUSEEVENTF_LEFTDOWN), input(MOUSEEVENTF_LEFTUP)]);
}

/// Drains the session's events until one satisfies `wanted`, or fails after `limit`.
fn wait_for(
    session: &Session,
    limit: Duration,
    wanted: impl Fn(&BackendEvent) -> bool,
) -> (Vec<BackendEvent>, Duration) {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < limit {
        seen.extend(session.events().expect("the events drain"));
        if seen.iter().any(&wanted) {
            return (seen, start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("the awaited event never arrived within {limit:?}; saw {seen:?}");
}

/// Whether no event that satisfies `unwanted` shows up within `limit`.
fn quiet_for(session: &Session, limit: Duration, unwanted: impl Fn(&BackendEvent) -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if session
            .events()
            .expect("the events drain")
            .iter()
            .any(&unwanted)
        {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    true
}

// ------------------------------------------------------------- a second process (helper)

/// This executable started again as another process: `hold-foreground` owns the foreground and
/// locks it, `hang-window` makes a window whose thread never reads its queue. It prints
/// `READY <hwnd>` once the window exists and runs until it is killed.
struct Helper {
    child: Child,
    hwnd: isize,
}

impl Helper {
    fn start(mode: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().expect("the test exe path"))
            .args(["--exact", "helper_process_entry", "--nocapture"])
            .env(HELPER_ENV, mode)
            .stdout(Stdio::piped())
            .spawn()
            .expect("the helper starts");
        let stdout = child.stdout.take().expect("the helper's stdout is piped");
        let (sent, received) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(hwnd) = line.strip_prefix("READY ") {
                    let _ = sent.send(hwnd.trim().parse::<isize>().expect("a window handle"));
                }
            }
        });
        let hwnd = received
            .recv_timeout(Duration::from_secs(20))
            .expect("the helper reports its window");
        Self { child, hwnd }
    }

    fn handle(&self) -> Hwnd {
        Hwnd::new(self.hwnd as u64)
    }

    fn id(&self) -> tessera_core::layout::WindowId {
        self.handle().to_window_id()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Not a scenario: the entry of the second process. It does nothing unless `HELPER_ENV` is set.
#[test]
fn helper_process_entry() {
    let Ok(mode) = std::env::var(HELPER_ENV) else {
        return;
    };
    let _ = SystemWin32Client::new(Arc::new(SystemClock)); // per-monitor awareness, as the app has it
    register_fixture_class();
    // SAFETY: the class is registered; every other argument is plain data.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("TesseraNativeDesktopFixture"),
            w!("tessera-helper-window"),
            WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 | WS_VISIBLE.0),
            300,
            300,
            400,
            300,
            None,
            None,
            None,
            None,
        )
    }
    .expect("the helper window is created");
    if mode == "hold-foreground" {
        tap_input();
        // SAFETY: a window of this thread and a documented lock call.
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            let _ = LockSetForegroundWindow(LSFW_LOCK);
        }
    }
    println!("READY {}", hwnd.0 as isize);
    let mut message = MSG::default();
    if mode == "hang-window" {
        // Never read the queue: the window is the one that does not answer.
        std::thread::sleep(Duration::from_secs(600));
    }
    // SAFETY: `message` is a valid out-pointer; the parent kills this process.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: `message` was filled by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

// ---------------------------------------------------------------------- 3.1 tiling

fn window_dpi(window: HWND) -> u32 {
    // SAFETY: `GetDpiForWindow` accepts any window handle.
    unsafe { GetDpiForWindow(window) }
}

/// Two normal windows tile into the halves of every monitor; each frame the system reports
/// equals the one `DesktopLayout` computes for that monitor's own scale.
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn two_windows_tile_onto_the_computed_frame_of_every_monitor() {
    let (client, session) = live();
    let monitors = client.enum_monitors().expect("the monitors read");
    let layout = DesktopLayout::new(&monitors).expect("the monitors form one layout");
    let mixed = monitors
        .windows(2)
        .any(|pair| pair[0].dpi_x != pair[1].dpi_x);
    evidence(format!(
        "3.1 monitors={} mixed_dpi={mixed} dpi_by_monitor={:?}",
        monitors.len(),
        monitors
            .iter()
            .map(|m| (m.name.as_str(), m.dpi_x))
            .collect::<Vec<_>>()
    ));
    let facet = session
        .geometry_request()
        .expect("the session places windows");

    for placed in layout.placed() {
        let monitor = &placed.monitor;
        let frame = placed.logical_frame().expect("the monitor's logical frame");
        evidence(format!(
            "3.1 monitor={} rcMonitor={:?} work_area={:?} dpi={}x{} logical_frame={frame:?}",
            monitor.name, monitor.monitor_rect, monitor.work_area, monitor.dpi_x, monitor.dpi_y
        ));
        let half = frame.width() / 2;
        let targets = [
            Rect::new(frame.x(), frame.y(), half, frame.height()).expect("a left half"),
            Rect::new(
                frame.x() + half as i32,
                frame.y(),
                frame.width() - half,
                frame.height(),
            )
            .expect("a right half"),
        ];
        let physical = monitor.monitor_rect;
        let windows: Vec<Fixture> = (0..2)
            .map(|index| {
                Fixture::open(
                    &format!("tessera-tile-{index}"),
                    (physical.left + 80 + 40 * index, physical.top + 80, 420, 300),
                )
            })
            .collect();
        let mut placed_frames = Vec::new();
        for (window, target) in windows.iter().zip(targets) {
            let result = facet.request(window.id(), target).expect("answered");
            assert!(
                matches!(result, OperationResult::Applied { .. }),
                "{result:?}"
            );
            let observed = client
                .get_dwm_extended_frame_bounds(window.handle())
                .expect("the frame reads");
            let expected = placed.physical_rect(target).expect("the physical target");
            evidence(format!(
                "3.1 window_dpi={} target_logical={target:?} expected_physical={expected:?} \
                 observed_physical={observed:?} window_rect={:?} result={result:?}",
                window_dpi(window.hwnd),
                window_rect(window.hwnd)
            ));
            assert_eq!(window_dpi(window.hwnd), monitor.dpi_x);
            assert_eq!(observed, expected, "the frame is the computed one");
            placed_frames.push(observed);
        }
        let (a, b) = (placed_frames[0], placed_frames[1]);
        assert!(
            a.right <= b.left || b.right <= a.left,
            "{a:?} overlaps {b:?}"
        );
    }
}

// ------------------------------------------------------------------- 3.3 foreground

/// The request is reported applied exactly when `GetForegroundWindow` became the target.
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn a_focus_request_is_applied_only_when_the_foreground_changed_to_the_target() {
    let (_client, session) = live();
    let a = Fixture::open("tessera-focus-a", (100, 100, 400, 300));
    let b = Fixture::open("tessera-focus-b", (550, 100, 400, 300));

    // Granted: real input first, so the system lets this process take the foreground.
    tap_input();
    let before = foreground();
    let granted = WindowFocusRequest::focus(&session, b.id()).expect("answered");
    let after = foreground();
    evidence(format!(
        "3.3 granted before={before:#x} target={:#x} after={after:#x} result={granted:?}",
        b.hwnd.0 as isize
    ));
    assert_eq!(after, b.hwnd.0 as isize);
    assert!(
        matches!(granted, OperationResult::Applied { .. }),
        "{granted:?}"
    );
    let again = WindowFocusRequest::focus(&session, b.id()).expect("answered");
    assert!(
        matches!(again, OperationResult::Applied { .. }),
        "{again:?}"
    );

    // Refused: another process owns and locks the foreground; no input reaches this one.
    let holder = Helper::start("hold-foreground");
    std::thread::sleep(Duration::from_millis(500));
    let before = foreground();
    assert_eq!(before, holder.hwnd, "the helper holds the foreground");
    let refused = WindowFocusRequest::focus(&session, a.id()).expect("answered");
    let after = foreground();
    evidence(format!(
        "3.3 refused before={before:#x} target={:#x} after={after:#x} result={refused:?}",
        a.hwnd.0 as isize
    ));
    assert_eq!(after, before, "the foreground did not change");
    assert!(
        !matches!(refused, OperationResult::Applied { .. }),
        "a refused request is not applied: {refused:?}"
    );
}

// ------------------------------------------------------------------------ 3.4 UIPI

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn is_elevated(pid: u32) -> bool {
    // SAFETY: plain values; the handles are closed below.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return true; // a process that refuses even this query outranks this one
        };
        let mut token = HANDLE::default();
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let read = OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok()
            && GetTokenInformation(
                token,
                TokenElevation,
                Some((&raw mut elevation).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            )
            .is_ok();
        let _ = CloseHandle(token);
        let _ = CloseHandle(process);
        read && elevation.TokenIsElevated != 0
    }
}

/// Ends the elevated fixture's task when the scenario leaves.
struct ElevatedWindow;

impl Drop for ElevatedWindow {
    fn drop(&mut self) {
        schtasks(&["/End", "/TN", ELEVATED_TASK]);
    }
}

/// A real administrator window (a highest-privilege scheduled task registered once from an
/// elevated shell, `scripts/VM-ACCESS.md`) against this standard-rights process: never listed,
/// never moved, and the refusal says so.
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn an_elevated_window_is_neither_listed_nor_controlled() {
    let (client, session) = live();
    // A normal window of ours takes the foreground before the elevated window exists. The
    // elevated window may take it on start; from then on UIPI drops every key, click and cursor
    // move this process sends, so Windows refuses it the foreground.
    let holder = Fixture::open("tessera-uipi-holder", (700, 300, 400, 300));
    tap_input();
    let held = WindowFocusRequest::focus(&session, holder.id()).expect("answered");
    assert!(matches!(held, OperationResult::Applied { .. }), "{held:?}");
    assert!(
        schtasks(&["/Run", "/TN", ELEVATED_TASK]),
        "BLOCKED(fixture): scheduled task {ELEVATED_TASK} is not registered or will not start"
    );
    let _elevated = ElevatedWindow;
    let start = Instant::now();
    let hwnd = loop {
        // SAFETY: the title is a NUL-terminated literal.
        if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), w!("tessera-elevated-fixture")) } {
            break hwnd;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "BLOCKED(fixture): the elevated window never appeared"
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    let mut pid = 0u32;
    // SAFETY: `pid` is a live, writable u32.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    assert!(is_elevated(pid), "the fixture window must be elevated");
    assert!(
        !is_elevated(std::process::id()),
        "this process must hold standard rights"
    );
    let id = Hwnd::new(hwnd.0 as u64).to_window_id();
    let frame_before = window_rect(hwnd);

    let listed = session.snapshot().expect("the inventory reads");
    assert!(
        listed.window(id).is_none(),
        "an elevated window is never listed"
    );
    assert!(
        client
            .enum_windows()
            .expect("the windows enumerate")
            .iter()
            .all(|record| record.hwnd.raw() != hwnd.0 as u64)
    );

    let target = Rect::new(50, 50, 400, 300).expect("a target");
    let tiled = session
        .geometry_request()
        .expect("the session places windows")
        .request(id, target)
        .expect("answered");
    let focus_before = foreground();
    let focused = WindowFocusRequest::focus(&session, id).expect("answered");
    let focus_after = foreground();
    evidence(format!(
        "3.4 elevated_pid={pid} listed=false tile_result={tiled:?} frame_before={frame_before:?} \
         frame_after={:?} focus_result={focused:?} foreground_before={focus_before:#x} \
         foreground_after={focus_after:#x}",
        window_rect(hwnd)
    ));
    assert!(
        matches!(
            tiled,
            OperationResult::Denied {
                reason: DiagnosticCode::PermissionRequired
            }
        ),
        "{tiled:?}"
    );
    assert_eq!(window_rect(hwnd), frame_before, "the window did not move");
    assert_eq!(
        matches!(focused, OperationResult::Applied { .. }),
        focus_after == hwnd.0 as isize,
        "applied only when the foreground is the target: {focused:?}"
    );
}

// ------------------------------------------------------------------------ 3.6 hotkeys

fn chord(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.into(),
            modifiers: Modifiers {
                control: true,
                alt: true,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

fn triggered(action: ShortcutAction) -> impl Fn(&BackendEvent) -> bool {
    move |event| *event == BackendEvent::ShortcutTriggered(action)
}

fn collisions(result: &OperationResult<tessera_backend::facets::HotkeyRegisterOutcome>) -> usize {
    match result {
        OperationResult::Applied { observed, .. } => observed.collisions().len(),
        other => panic!("expected Applied, got {other:?}"),
    }
}

/// Another owner of Ctrl+Alt+`letter`, on a thread of its own (`RegisterHotKey` belongs to the
/// registering thread). Dropping it releases the chord.
struct ForeignHotkey(Option<(mpsc::Sender<()>, JoinHandle<()>)>);

impl ForeignHotkey {
    fn hold(letter: u8) -> Self {
        let (release, wait) = mpsc::channel::<()>();
        let (ready, registered) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let modifiers = HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_CONTROL.0 | MOD_NOREPEAT.0);
            // SAFETY: a null window registers for this thread's queue.
            let ok = unsafe { RegisterHotKey(None, 4242, modifiers, u32::from(letter)) }.is_ok();
            ready.send(ok).expect("the test waits");
            let _ = wait.recv();
            // SAFETY: the id was registered on this thread.
            let _ = unsafe { UnregisterHotKey(None, 4242) };
        });
        assert!(
            registered.recv().expect("registered"),
            "the foreign chord registers"
        );
        Self(Some((release, thread)))
    }
}

impl Drop for ForeignHotkey {
    fn drop(&mut self) {
        if let Some((release, thread)) = self.0.take() {
            let _ = release.send(());
            let _ = thread.join();
        }
    }
}

/// A reload that keeps one chord, adds one and drops one, on the real `RegisterHotKey`.
fn reload_scenario(session: &Session, label: &str) {
    session.events().expect("the pending events drain");
    let first = [
        chord("j", ShortcutAction::FocusMain),
        chord("k", ShortcutAction::SwapMain),
    ];
    let result = GlobalHotkeyRegister::register(session, &first).expect("register");
    evidence(format!("{label} first={result:?}"));
    assert_eq!(collisions(&result), 0);
    press_chord(b'J');
    wait_for(session, WAIT, triggered(ShortcutAction::FocusMain));
    press_chord(b'K');
    wait_for(session, WAIT, triggered(ShortcutAction::SwapMain));

    // The reload: j stays, l arrives, k goes. The kept chord is Tessera's own registration.
    let second = [
        chord("j", ShortcutAction::FocusMain),
        chord("l", ShortcutAction::FocusLeft),
    ];
    let result = GlobalHotkeyRegister::register(session, &second).expect("reload");
    evidence(format!("{label} reload={result:?}"));
    assert_eq!(
        collisions(&result),
        0,
        "no false collision with its own registrations"
    );
    press_chord(b'J');
    wait_for(session, WAIT, triggered(ShortcutAction::FocusMain));
    press_chord(b'L');
    wait_for(session, WAIT, triggered(ShortcutAction::FocusLeft));
    press_chord(b'K');
    assert!(
        quiet_for(
            session,
            Duration::from_secs(1),
            triggered(ShortcutAction::SwapMain)
        ),
        "the removed chord does nothing"
    );
}

#[test]
#[ignore = "needs an interactive Windows desktop"]
fn a_reload_keeps_the_kept_chords_and_stops_the_removed_one() {
    let (_client, session) = live();
    reload_scenario(&session, "3.6");

    // A chord another application owns is a collision, and a free one next to it still works.
    let foreign = ForeignHotkey::hold(b'M');
    let result = GlobalHotkeyRegister::register(
        &session,
        &[
            chord("m", ShortcutAction::FocusMain),
            chord("j", ShortcutAction::FocusMain),
        ],
    )
    .expect("register");
    evidence(format!("3.6 foreign={result:?}"));
    assert_eq!(collisions(&result), 1);
    press_chord(b'J');
    wait_for(&session, WAIT, triggered(ShortcutAction::FocusMain));
    drop(foreign);

    GlobalHotkeyUnregister::unregister(&session).expect("released");
    press_chord(b'J');
    assert!(quiet_for(
        &session,
        Duration::from_secs(1),
        triggered(ShortcutAction::FocusMain)
    ));
}

// --------------------------------------------------------- 3.7 bounded titles and picks

/// A pick nobody answers ends by itself after `PICK_TIMEOUT`, and its hooks go with it: a click
/// afterwards reaches the window under the pointer again.
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn a_pick_without_an_answer_times_out_and_releases_its_hooks() {
    let (_client, session) = live();
    let fixture = Fixture::open_topmost("tessera-pick-timeout", (200, 200, 400, 300));
    session.events().expect("the pending events drain");
    session
        .picker()
        .expect("the session serves the picker")
        .begin_pick()
        .expect("the pick starts");
    let (_, elapsed) = wait_for(&session, PICK_TIMEOUT + Duration::from_secs(10), |event| {
        matches!(event, BackendEvent::PickCancelled)
    });
    evidence(format!(
        "3.7 pick_cancel_after={elapsed:?} configured={PICK_TIMEOUT:?}"
    ));
    assert!(
        elapsed >= PICK_TIMEOUT - Duration::from_secs(1),
        "{elapsed:?}"
    );
    let clicks = CLICKS.load(Ordering::SeqCst);
    click_at(fixture.center());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        CLICKS.load(Ordering::SeqCst),
        clicks + 1,
        "the click reached the window: the hooks are gone"
    );
}

/// A window that does not answer does not hold the reads: the inventory, the metadata and a
/// placement all come back inside a bound, and the placement is refused as unresponsive.
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn a_window_that_does_not_answer_is_read_within_a_bound() {
    let (client, session) = live();

    // This process: the title length is asked through a bounded send.
    let own = Fixture::open("tessera-stalled-own", (200, 200, 400, 300));
    STALL_MS.store(3_000, Ordering::SeqCst);
    let start = Instant::now();
    let listed = client.enum_windows().expect("the windows enumerate");
    let own_read = start.elapsed();
    STALL_MS.store(0, Ordering::SeqCst);
    evidence(format!(
        "3.7 own_stalled_inventory={own_read:?} timeout_ms={TITLE_READ_TIMEOUT_MS} listed={}",
        listed.iter().any(|record| record.hwnd == own.handle())
    ));
    assert!(own_read < Duration::from_secs(2), "{own_read:?}");

    // Another process whose thread never reads its queue.
    let helper = Helper::start("hang-window");
    let end = Instant::now() + Duration::from_secs(15);
    // SAFETY: `IsHungAppWindow` accepts any handle value.
    while !unsafe { IsHungAppWindow(HWND(helper.hwnd as *mut _)) }.as_bool() {
        assert!(Instant::now() < end, "the window never counted as hung");
        std::thread::sleep(Duration::from_millis(250));
    }
    let start = Instant::now();
    let inventory = client.enum_windows().expect("the windows enumerate");
    let inventory_read = start.elapsed();
    let start = Instant::now();
    let metadata = client.window_metadata(helper.handle());
    let metadata_read = start.elapsed();
    let start = Instant::now();
    let placement = session
        .geometry_request()
        .expect("the session places windows")
        .request(helper.id(), Rect::new(10, 10, 400, 300).expect("a target"))
        .expect("answered");
    let placement_read = start.elapsed();
    evidence(format!(
        "3.7 hung_other_process inventory={inventory_read:?} listed={} metadata={metadata_read:?} \
         ({metadata:?}) placement={placement_read:?} result={placement:?}",
        inventory
            .iter()
            .any(|record| record.hwnd == helper.handle())
    ));
    assert!(
        inventory_read < Duration::from_secs(2),
        "{inventory_read:?}"
    );
    assert!(metadata_read < Duration::from_secs(2), "{metadata_read:?}");
    assert!(
        placement_read < Duration::from_secs(2),
        "{placement_read:?}"
    );
    assert!(
        matches!(
            placement,
            OperationResult::Denied {
                reason: DiagnosticCode::RequestFailed
            }
        ),
        "{placement:?}"
    );
}

/// What the desktop id queries do around a cloaked window (the call count itself is not
/// observable from outside the process).
#[test]
#[ignore = "needs an interactive Windows desktop"]
fn a_cloaked_window_is_the_one_the_desktop_query_looks_at() {
    let (client, _session) = live();
    let fixture = Fixture::open("tessera-cloaked", (200, 200, 400, 300));
    let visible = client.enum_windows().expect("the windows enumerate");
    let visible_record = visible
        .iter()
        .find(|record| record.hwnd == fixture.handle());
    let uncloaked_desktops = client.window_desktops().expect("the desktops read");
    fixture.cloak(true);
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    let cloaked_desktops = client.window_desktops().expect("the desktops read");
    let cloaked_read = start.elapsed();
    let hidden = client.enum_windows().expect("the windows enumerate");
    evidence(format!(
        "3.7 uncloaked_listed={} uncloaked_desktop_id={:?} window_desktops_uncloaked={} \
         window_desktops_cloaked={} read={cloaked_read:?} cloaked_listed={}",
        visible_record.is_some(),
        visible_record.map(|record| record.desktop_id),
        uncloaked_desktops.len(),
        cloaked_desktops.len(),
        hidden.iter().any(|record| record.hwnd == fixture.handle())
    ));
    assert!(visible_record.is_some(), "an uncloaked window is listed");
    assert!(
        hidden.iter().all(|record| record.hwnd != fixture.handle()),
        "a cloaked window is not listed"
    );
    assert!(cloaked_read < Duration::from_secs(2), "{cloaked_read:?}");
}

// --------------------------------------------------- 3.2 / 3.8 shell restart and display

fn taskbar_exists() -> bool {
    // SAFETY: the class name is a NUL-terminated literal and no window title is given.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.is_ok()
}

/// Explorer dies and comes back: the session reports a new epoch, the real hotkeys still fire
/// and a placement still lands. Kills the shell, so it runs alone.
#[test]
#[ignore = "kills explorer, which breaks tests running beside it; run alone: --ignored"]
fn the_session_keeps_hotkeys_and_placement_through_an_explorer_restart() {
    let (client, session) = live();
    let fixture = Fixture::open("tessera-explorer-restart", (200, 200, 420, 300));
    session.events().expect("the pending events drain");
    let registered =
        GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
            .expect("register");
    assert_eq!(collisions(&registered), 0);
    assert!(taskbar_exists(), "the test needs a running shell");

    let killed = Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .status()
        .expect("taskkill runs");
    assert!(killed.success(), "explorer.exe was not killed");
    let start = Instant::now();
    let mut respawned = false;
    let mut seen = Vec::new();
    loop {
        seen.extend(session.events().expect("the events drain"));
        if seen.iter().any(|event| {
            matches!(
                event,
                BackendEvent::SessionInvalidated {
                    reason: tessera_backend::SessionInvalidation::SessionRestarted,
                    ..
                }
            )
        }) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(90),
            "no restart; saw {seen:?}"
        );
        if !respawned && start.elapsed() > Duration::from_secs(15) && !taskbar_exists() {
            // The shell outlives the test: it must not inherit the crate directory or any handle
            // of this process, or it keeps the staged sources and the run log open.
            let root = std::env::var_os("SystemRoot").expect("SystemRoot is set");
            let shell = HSTRING::from(std::path::Path::new(&root).join("explorer.exe").as_os_str());
            let startup = STARTUPINFOW {
                cb: std::mem::size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            let mut started = PROCESS_INFORMATION::default();
            // SAFETY: every pointer names a live local for the duration of the call.
            unsafe {
                CreateProcessW(
                    &shell,
                    None,
                    None,
                    None,
                    false,
                    PROCESS_CREATION_FLAGS(0),
                    None,
                    &HSTRING::from(root.as_os_str()),
                    &startup,
                    &mut started,
                )
            }
            .expect("explorer starts");
            // SAFETY: CreateProcessW returned these handles and nothing else owns them.
            unsafe {
                let _ = CloseHandle(started.hThread);
                let _ = CloseHandle(started.hProcess);
            }
            respawned = true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    while !taskbar_exists() {
        assert!(
            start.elapsed() < Duration::from_secs(90),
            "the shell never came back"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    evidence(format!(
        "3.8 explorer_restart recovered_after={:?} manual_respawn={respawned}",
        start.elapsed()
    ));
    std::thread::sleep(Duration::from_secs(3));

    press_chord(b'J');
    wait_for(&session, WAIT, triggered(ShortcutAction::FocusMain));
    let monitors = client.enum_monitors().expect("the monitors read");
    let frame = monitors[0].monitor_rect;
    let target = Rect::new(frame.left + 100, frame.top + 100, 500, 350).expect("a target");
    let result = session
        .geometry_request()
        .expect("the session places windows")
        .request(fixture.id(), target)
        .expect("answered");
    evidence(format!("3.8 after_restart placement={result:?}"));
    assert!(
        matches!(result, OperationResult::Applied { .. }),
        "{result:?}"
    );
}

fn current_mode() -> DEVMODEW {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: `mode` is initialised with its size; a null device name is the primary display.
    let read = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) };
    assert!(read.as_bool());
    mode
}

/// Restores the display mode when the scenario leaves.
struct DisplayMode;

impl Drop for DisplayMode {
    fn drop(&mut self) {
        // SAFETY: a null mode restores the registry settings.
        unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    }
}

/// A live display mode change reaches the backend: the output frame follows it.
#[test]
#[ignore = "changes the display mode; run alone: --ignored"]
fn a_live_display_change_reaches_the_output_frames() {
    let (client, session) = live();
    let outputs = |session: &Session| {
        session
            .output_enumeration()
            .expect("the session serves outputs")
            .outputs()
            .expect("the outputs read")
    };
    let before = outputs(&session);
    let current = current_mode();
    let mut smaller = current;
    let mut index = 0;
    let found = loop {
        // SAFETY: `smaller` is initialised with its size and `index` walks the mode list.
        if !unsafe {
            EnumDisplaySettingsW(
                PCWSTR::null(),
                ENUM_DISPLAY_SETTINGS_MODE(index),
                &mut smaller,
            )
        }
        .as_bool()
        {
            break false;
        }
        if smaller.dmPelsWidth < current.dmPelsWidth
            && smaller.dmPelsHeight < current.dmPelsHeight
            && smaller.dmBitsPerPel == current.dmBitsPerPel
        {
            break true;
        }
        index += 1;
    };
    assert!(
        found,
        "BLOCKED(fixture): the display offers no smaller mode"
    );
    let _restore = DisplayMode;
    // SAFETY: `smaller` came from `EnumDisplaySettingsW`.
    let changed = unsafe {
        ChangeDisplaySettingsExW(PCWSTR::null(), Some(&smaller), None, CDS_FULLSCREEN, None)
    };
    assert_eq!(changed, DISP_CHANGE_SUCCESSFUL, "the mode changes");
    // The session forgets its monitor cache when it drains the display-change event.
    let end = Instant::now() + Duration::from_secs(10);
    let after = loop {
        session.events().expect("the events drain");
        let read = outputs(&session);
        if read != before || Instant::now() > end {
            break read;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    evidence(format!(
        "3.2 display_change before={:?} after={:?} monitors={:?}",
        before.iter().map(|o| o.frame).collect::<Vec<_>>(),
        after.iter().map(|o| o.frame).collect::<Vec<_>>(),
        client.enum_monitors().expect("the monitors read")
    ));
    // The mode of the primary display changes, and it is not always the first output.
    assert_ne!(
        before.iter().map(|o| o.frame).collect::<Vec<_>>(),
        after.iter().map(|o| o.frame).collect::<Vec<_>>(),
        "the output frame follows the display"
    );
}

fn banner_sender() -> Command {
    // Keep this sender registered until the test closes its stdin. Its unique
    // id lets us remove just this test's history and registration on exit.
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", r#"
$ErrorActionPreference = 'Stop'
$null = [Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]
$id = 'Tessera.Live.' + [guid]::NewGuid().ToString('N')
$key = "HKCU:\Software\Classes\AppUserModelId\$id"
$null = New-Item $key
try {
    $null = New-ItemProperty $key -Name DisplayName -Value 'Tessera test'
    $xml = New-Object Windows.Data.Xml.Dom.XmlDocument
    $xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Foreground test</text></binding></visual></toast>')
    $manager = [Windows.UI.Notifications.ToastNotificationManager]
    $notifier = $manager::CreateToastNotifier($id)
    # Windows keeps no setting for a new sender before its first notice: the read is null until then.
    $toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
    $notifier.Show($toast)
    $shown = [DateTime]::UtcNow
    while ($null -eq ($setting = $notifier.Setting) -and ([DateTime]::UtcNow - $shown).TotalSeconds -lt 2) { Start-Sleep -Milliseconds 50 }
    if ($null -eq $setting) { throw 'Windows gives no setting for the sender after its first notice' }
    [Console]::WriteLine("Setting=$setting")
    if ("$setting" -eq 'Enabled') { [Console]::WriteLine("ShownUtc=" + $shown.ToString('o')) }
    [Console]::Out.Flush()
    $null = [Console]::ReadLine()
    $manager::History.Clear($id)
} finally {
    try { if ($notifier -and $toast) { $notifier.Hide($toast) } }
    finally { Remove-Item $key }
}
"#]);
    command
}

#[test]
#[ignore = "posts a notification on an interactive Windows desktop"]
fn banner_sender_reports_setting_and_show_time() {
    let output = banner_sender()
        .output()
        .expect("run sender with closed stdin");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    let mut lines = report.lines();
    match lines.next() {
        Some("Setting=Enabled") => {}
        Some(
            "Setting=DisabledForApplication"
            | "Setting=DisabledForUser"
            | "Setting=DisabledByGroupPolicy"
            | "Setting=DisabledByManifest",
        ) => {
            assert_eq!(lines.next(), None);
            println!("UNRUN: {report}");
            return;
        }
        _ => panic!("missing notifier setting in {report:?}"),
    }
    let shown = lines.next().unwrap().strip_prefix("ShownUtc=").unwrap();
    assert!(shown.ends_with('Z') && shown.contains('T'), "{shown}");
}

fn notification_state() -> Result<(&'static str, bool), String> {
    use windows::Win32::UI::Shell::{
        QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
        QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };

    // SAFETY: the shell query takes no input and returns the state by value.
    Ok(match unsafe { SHQueryUserNotificationState() } {
        Ok(QUNS_ACCEPTS_NOTIFICATIONS) => ("accepting notifications", false),
        Ok(QUNS_QUIET_TIME) => ("quiet time", true),
        Ok(QUNS_RUNNING_D3D_FULL_SCREEN) => ("full-screen Direct3D", true),
        Ok(QUNS_PRESENTATION_MODE) => ("presentation mode", true),
        Ok(QUNS_BUSY) => ("busy", true),
        Ok(QUNS_NOT_PRESENT) => ("user absent", true),
        Ok(QUNS_APP) => ("immersive app", true),
        other => return Err(format!("SHQueryUserNotificationState: {other:?}")),
    })
}

fn observe_banner(reports: &mpsc::Receiver<String>) -> Result<bool, String> {
    let read = || {
        reports
            .recv_timeout(Duration::from_secs(20))
            .map_err(|error| format!("waiting for sender: {error}"))
    };
    let setting = read()?;
    let (state, suppressed) =
        notification_state().map_err(|error| format!("{setting}, {error}"))?;
    let evidence = format!("{setting}, SHQueryUserNotificationState={state}");
    match setting.as_str() {
        "Setting=Enabled" => {}
        "Setting=DisabledForApplication"
        | "Setting=DisabledForUser"
        | "Setting=DisabledByGroupPolicy"
        | "Setting=DisabledByManifest" => {
            println!("UNRUN: {evidence}");
            return Ok(false);
        }
        _ => return Err(format!("unknown notifier setting: {evidence}")),
    }
    let shown = read().map_err(|error| format!("{error}, {evidence}"))?;
    if !shown.starts_with("ShownUtc=") || !shown.ends_with('Z') {
        return Err(format!("missing Show completion: {shown}, {evidence}"));
    }
    let start = Instant::now();
    let evidence = format!("{evidence}, {shown}");
    if suppressed {
        println!("UNRUN: {evidence}");
        return Ok(false);
    }
    println!("EVIDENCE {evidence}");
    let limit = Duration::from_secs(10);
    while !windows_live::banner_visible() {
        let Some(left) = limit.checked_sub(start.elapsed()) else {
            return Err(format!("test banner never appeared: {evidence}"));
        };
        match reports.recv_timeout(left.min(Duration::from_millis(50))) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(format!("sender exited early: {evidence}"));
            }
            Ok(line) => return Err(format!("unexpected sender output {line}: {evidence}")),
        }
    }
    Ok(true)
}

#[test]
#[ignore = "requires an interactive Windows desktop with banners enabled"]
fn a_new_fixture_waits_for_the_test_banner() {
    assert!(
        !windows_live::banner_visible(),
        "need a clear desktop before posting"
    );
    let mut sender = banner_sender()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the test sender");
    let stdout = sender.stdout.take().expect("sender stdout");
    let (sent, reports) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sent.send(line).is_err() {
                break;
            }
        }
    });
    let observed = observe_banner(&reports);
    let opened_during_banner = if matches!(observed, Ok(true)) {
        let _session = live();
        let _window = Fixture::open("tessera-after-banner", (100, 100, 400, 300));
        windows_live::banner_visible()
    } else {
        false
    };
    let early = sender.try_wait().expect("check sender").is_some();
    // Closing stdin releases the sender's registration even on skip or timeout.
    let output = sender.wait_with_output().expect("clean up the test sender");
    reader.join().expect("read sender reports");
    assert!(
        !early && output.status.success(),
        "banner sender exited (early={early}, {}): {} ({observed:?})",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    observed.unwrap_or_else(|error| panic!("{error}"));
    assert!(
        !windows_live::banner_visible(),
        "the sender leaves no test banner behind"
    );
    assert!(
        !opened_during_banner,
        "fixture opened during a notification"
    );
}

#[test]
fn only_visible_shell_banners_delay_startup_for_at_most_thirty_seconds() {
    use windows_live::{Readiness, is_banner, readiness};

    let class = "Windows.UI.Core.CoreWindow";
    let image = r"C:\Windows\SystemApps\ShellExperienceHost.EXE";
    assert!(is_banner(true, 0, class, image));
    assert!(!is_banner(false, 0, class, image));
    assert!(!is_banner(true, 2, class, image));
    assert!(!is_banner(true, 0, "Other", image));
    assert!(!is_banner(true, 0, class, "OtherShellExperienceHost.exe"));

    let limit = Duration::from_secs(30);
    let last = Duration::from_millis(1);
    assert_eq!(readiness(false, Duration::ZERO), Readiness::Ready);
    assert_eq!(
        readiness(true, Duration::ZERO),
        Readiness::Wait(Duration::from_millis(100))
    );
    assert_eq!(readiness(true, limit - last), Readiness::Wait(last));
    assert_eq!(readiness(true, limit), Readiness::TimedOut);
    assert_eq!(readiness(false, limit), Readiness::Ready);
}
