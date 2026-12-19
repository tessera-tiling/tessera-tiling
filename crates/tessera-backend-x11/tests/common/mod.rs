// SPDX-License-Identifier: GPL-3.0-or-later
//! Support for the live X tests of this crate. Pattern: none. Plain helpers.
//!
//! A live test never waits a fixed time for xfwm4. It waits for the state it
//! needs to hold, up to a deadline, and says what it waited for and what it
//! last saw when the deadline passes.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::mem::DropGuard;
use std::process::{Command, ExitStatus};
use std::time::Duration;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_core::WorkspaceId;

use tessera_backend::{
    BackendSession, DiagnosticCode, OperationResult, OutputId, WindowId, WindowInfo,
};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _, ID};
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConnectionExt, EventMask, Keycode, Keysym, ModMask, Window,
};
use x11rb::rust_connection::RustConnection;

/// The one gate of every live test, and the serializer of the live tests of one test binary.
///
/// Outside the live-session harness it prints `UNRUN` and returns `None`, so the test returns and
/// never passes silently; `TESSERA_REQUIRE_TOOLS` listing `x11` (or `all`) makes that a failure.
/// Under the script it checks [`display`], so a live test panics before it opens any session on
/// a display that is not the private one, and returns the guard that serializes the tests.
///
/// They share one X display, its pointer, keyboard grabs and RandR monitors, so two of them
/// running at once break each other. Each live test holds the guard for its whole body; a test
/// that panicked leaves the lock usable. The test name in the `UNRUN` line is the libtest thread
/// name (the whole path with `--test-threads=1` is `main`).
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn live_or_unrun() -> Option<std::sync::MutexGuard<'static, ()>> {
    if !test_env::under_test_env() {
        let test = std::thread::current()
            .name()
            .unwrap_or("live test")
            .to_owned();
        require_profile(&test, &["x11"]);
        return None;
    }
    display();
    static LIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    Some(
        LIVE.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

/// [`test_env::require_profile`] for the live X tests: outside the live-session harness altogether
/// `TESSERA_REQUIRE_TOOLS` listing `x11` (or `all`) makes the skip a failure. Under another
/// profile it stays a plain skip, because the gate runs the other profiles on purpose.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn require_profile(test: &str, profiles: &[&str]) -> bool {
    let runs = test_env::require_profile(test, profiles);
    assert!(
        runs || test_env::under_test_env() || !test_env::tool_required("x11"),
        "{test} needs the live-session harness {}, and TESSERA_REQUIRE_TOOLS requires x11",
        profiles.join("|")
    );
    runs
}

/// How long a live test waits for xfwm4 before it gives up.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub const DEADLINE: Duration = Duration::from_secs(5);

/// The one time source every live wait is bounded by.
#[path = "../smoke_x11/wait.rs"]
pub mod wait;
#[allow(dead_code)]
pub static CLOCK: SystemClock = SystemClock;
#[allow(unused_imports)]
pub use wait::{POLL, await_registered, wait_for, wait_until};

/// Asserts that a live test sees at least `min` connected outputs, naming the
/// outputs it did see when it does not.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn require_outputs<T: Debug>(outputs: &[T], min: usize) {
    assert!(
        outputs.len() >= min,
        "this test needs at least {min} connected output(s), saw {outputs:?}"
    );
}

/// Gate of the private-harness tests: `true` only under the `x11-dummy` live session (two dummy
/// RandR outputs it may reprogram). Under another profile, such as the real xfwm4 desktop of
/// profile `x11`, it prints the `UNRUN` line and returns `false` (the caller returns).
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
#[must_use]
pub fn require_dummy_harness() -> bool {
    let test = std::thread::current()
        .name()
        .unwrap_or("live test")
        .to_owned();
    require_profile(&test, &["x11-dummy"])
}

pub mod test_env;

pub mod live_window;
pub mod pick;
#[allow(dead_code)]
pub mod wm_restart;

/// Ctrl+Alt+Shift as the X11 modifier mask: Shift(1) | Control(4) | Mod1(8).
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub const CTRL_ALT_SHIFT: u16 = 1 | 4 | 8;

/// The binding of Ctrl+Alt+Shift plus `key`, free in a default XFCE shortcut set.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn ctrl_alt_shift(
    key: &str,
    action: tessera_backend::ShortcutAction,
) -> tessera_backend::KeyBinding {
    tessera_backend::KeyBinding {
        chord: tessera_backend::KeyChord {
            key: key.to_owned(),
            modifiers: tessera_backend::Modifiers {
                control: true,
                alt: true,
                shift: true,
                super_key: false,
            },
        },
        action,
    }
}

/// The session of the one live Xfwm4 registry; panics when no XFCE session runs.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn select_xfwm4() -> BackendSession {
    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    match registry.select(None) {
        Ok(session) => session,
        Err(error) => panic!("this test needs a running XFCE session with Xfwm4: {error}"),
    }
}

/// The keycode that produces `keysym` in the first column of the keymap.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn keycode_of(connection: &RustConnection, keysym: u32) -> u8 {
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let mapping = connection
        .get_keyboard_mapping(first, last - first + 1)
        .expect("keyboard mapping")
        .reply()
        .expect("keyboard mapping reply");
    mapping
        .keysyms
        .chunks(usize::from(mapping.keysyms_per_keycode))
        .zip(first..=last)
        .find(|(keysyms, _)| keysyms.first() == Some(&keysym))
        .map(|(_, keycode)| keycode)
        .unwrap_or_else(|| panic!("no key produces {keysym:#x}"))
}
use live_window::{intern, wm_state};

/// The `DISPLAY` of the private display that the live-session harness starts for
/// this test. Panics when the test did not run through that script, or when
/// `DISPLAY` names the user's own display (`:0` in any spelling) outside a test VM
/// (`TESSERA_VM_SESSION=1`), so no live test drives a session the user is using.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn display() -> String {
    assert!(
        test_env::under_test_env(),
        "a live X test must run through the live-session harness <profile>"
    );
    let value = std::env::var("DISPLAY").unwrap_or_default();
    assert!(
        !value.is_empty(),
        "DISPLAY is not set; run through the live-session harness"
    );
    // `scripts/vm.sh` sets TESSERA_VM_SESSION=1 only inside a test VM, where `:0` is the VM's own
    // session and never a developer's desktop.
    let in_vm = std::env::var("TESSERA_VM_SESSION").is_ok_and(|v| v == "1");
    if let Some(reason) = refuses_user_display(&value).filter(|_| !in_vm) {
        panic!("{reason}; run through the live-session harness, which starts a private display");
    }
    value
}

/// Connects to the private display of this test.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn connect() -> (RustConnection, usize) {
    x11rb::connect(Some(&display())).expect("connect to the private X display")
}

/// [`connect`] for the unit tests of `cargo test --lib`, which package builds run
/// without a display. Outside the profiles below it prints `UNRUN` and returns
/// `None`, so the test returns without connecting and never passes silently.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn connect_or_unrun(test: &str) -> Option<(RustConnection, usize)> {
    require_profile(test, &["x11-bare", "x11", "x11-dummy", "x11-portal", "all"]).then(connect)
}

/// A plain window on workspace 0 with `rect` as both frame and client, no
/// extents, no output and default state. Tests override only the field that is
/// their target with struct-update syntax: `WindowInfo { state, ..window_info(id, rect) }`.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn window_info(id: WindowId, rect: Rect) -> WindowInfo {
    WindowInfo {
        window: id,
        frame: rect,
        client: rect,
        extents: None,
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    }
}

/// Why `value` names the user's display, or `None` when it does not.
/// Accepts the `:N`, `unix:N`, `localhost:N` and `host:N` forms, with an
/// optional `.screen` and zero-padded `N`.
pub fn refuses_user_display(value: &str) -> Option<String> {
    let (host, rest) = value.split_once(':')?;
    let number = rest.split('.').next().unwrap_or_default();
    let is_local = matches!(host, "" | "unix" | "localhost" | "127.0.0.1");
    match number.parse::<u32>() {
        Ok(0) if is_local => Some(format!("DISPLAY={value:?} is the user's display")),
        _ => None,
    }
}

/// One cycle step of an EWMH operation: the first call is `Applied` with the executed outcome
/// (`is_executed`), or `Partial` with `IncompleteObservation` when the manager had not applied
/// the request within the adapter's bounded reread. Then the effect must show within
/// `DEADLINE`, and asking again must be `Applied` with the outcome `is_repeat` names (no-op, or executed again
/// for an operation without a no-op path), so a
/// `Partial` is never a silent pass: it needs the repeat to confirm it.
///
/// Returns the first result, so a caller sees whether it was `Partial`.
#[must_use]
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn assert_executed_then_noop<T: Debug>(
    step: &str,
    first: OperationResult<T>,
    is_executed: impl Fn(&T) -> bool,
    effect_observed: impl FnMut() -> bool,
    repeat: impl FnOnce() -> OperationResult<T>,
    is_repeat: impl Fn(&T) -> bool,
) -> OperationResult<T> {
    match &first {
        OperationResult::Applied { observed, .. } => assert!(
            is_executed(observed),
            "{step}: first call must be Applied(Executed) for the requested target, got {first:?}"
        ),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        } => {}
        _ => panic!(
            "{step}: first call must be Applied(Executed) or Partial(IncompleteObservation, no observed), got {first:?}"
        ),
    }
    assert!(
        wait_for(DEADLINE, effect_observed),
        "{step}: effect never observed after first call {first:?}"
    );
    let again = repeat();
    assert!(
        matches!(&again, OperationResult::Applied { observed, .. } if is_repeat(observed)),
        "{step}: repeat after the effect must be Applied with the confirmed outcome, got {again:?}"
    );
    first
}

/// Waits up to five seconds for `window_id` to show in the session snapshot;
/// panics when it never does.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn wait_for_window_in_snapshot(
    session: &dyn tessera_backend::SessionDriver,
    window_id: tessera_backend::WindowId,
) {
    assert!(
        wait_for(DEADLINE, || session
            .snapshot()
            .is_ok_and(|snapshot| snapshot.window(window_id).is_some())),
        "window {window_id:?} never appeared in session snapshot"
    );
}

/// Returns once xfwm4 has handled every event the server queued for it before
/// the call, and every event it asked the server to send back while doing so.
///
/// A test that asserts that nothing happened (a frame did not change, the
/// focus did not move) cannot poll for the change. It needs to know xfwm4 has
/// had its turn, and a fixed sleep only guesses that. This asks xfwm4 for
/// something it answers in the open, then waits for the answer. xfwm4 reads its
/// events in the order the server generated them and handles them one at a
/// time, so the answer proves it handled everything older (a `PropertyNotify`,
/// a `ButtonPress`). The request goes both ways, add and then remove
/// `_NET_WM_STATE_SKIP_PAGER`, a state that changes neither the frame nor the
/// focus. The second answer is not redundant: xfwm4 answers a focus request
/// before the `FocusIn` it causes comes back, and the second round trip starts
/// after that event was queued.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn xfwm4_has_caught_up(connection: &RustConnection, root: Window, window: Window) {
    let skip_pager = intern(connection, "_NET_WM_STATE_SKIP_PAGER");
    for (action, present) in [(1_u32, true), (0, false)] {
        let message = ClientMessageEvent::new(
            32,
            window,
            intern(connection, "_NET_WM_STATE"),
            [action, skip_pager, 0, 1, 0],
        );
        connection
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .expect("send _NET_WM_STATE");
        connection.flush().expect("flush");
        wait_until(
            &format!(
                "xfwm4 to {} _NET_WM_STATE_SKIP_PAGER on {window:#x}",
                if present { "set" } else { "clear" }
            ),
            DEADLINE,
            || wm_state(connection, window),
            |state| state.contains(&skip_pager) == present,
        );
    }
}
/// Asserts every operation's records, in order, start at `dispatched` and end
/// at `finalized`. `records` are `(operation id, stage)` in trace order.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn assert_each_op_dispatched_then_finalized<Id: Debug + Ord + Copy, S: Debug + PartialEq>(
    records: &[(Id, S)],
    dispatched: S,
    finalized: S,
) {
    let mut ids: Vec<Id> = records.iter().map(|(id, _)| *id).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let stages: Vec<&S> = records
            .iter()
            .filter(|(record_id, _)| *record_id == id)
            .map(|(_, stage)| stage)
            .collect();
        assert_eq!(
            stages.first(),
            Some(&&dispatched),
            "op {id:?} must start at {dispatched:?}"
        );
        assert_eq!(
            stages.last(),
            Some(&&finalized),
            "op {id:?} must end at {finalized:?}"
        );
    }
}

/// Connector names of the private Xorg dummy harness.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub const PRIMARY: &str = "DUMMY0";
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub const SECONDARY: &str = "DUMMY1";

/// Runs `xrandr` with `args` and returns its exit status. Panics when `xrandr` cannot be spawned.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn xrandr_status(args: &[&str]) -> ExitStatus {
    Command::new("xrandr")
        .args(args)
        .status()
        .expect("spawn xrandr")
}

/// Runs `xrandr` with `args` and asserts that the server accepted it.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn xrandr(args: &[&str]) {
    let status = xrandr_status(args);
    assert!(status.success(), "xrandr {args:?} failed: {status}");
}

/// Map each connected output name to (id, frame). Panics on a missing frame.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn snapshot(session: &BackendSession) -> BTreeMap<String, (OutputId, Rect)> {
    session
        .output_enumeration()
        .expect("Xfwm4Session must expose OutputEnumeration")
        .outputs()
        .expect("enumerate outputs")
        .into_iter()
        .filter(|info| info.connected)
        .map(|info| {
            let frame = info.frame.expect("connected output must carry a frame");
            (info.name, (info.output, frame))
        })
        .collect()
}

/// Restores the harness layout (secondary right of primary) on drop, even when an assertion fails.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn restore_dummy_layout() -> DropGuard<(), impl FnOnce(())> {
    DropGuard::new((), |()| {
        let _ = xrandr_status(&[
            "--output",
            PRIMARY,
            "--mode",
            DUMMY_MODE,
            "--pos",
            "0x0",
            "--primary",
            "--output",
            SECONDARY,
            "--mode",
            DUMMY_MODE,
            "--right-of",
            PRIMARY,
        ]);
    })
}

/// Locks `group` on the core keyboard and flushes. The protocol reply says
/// whether the server has XKB at all.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn lock_group<C: Connection>(connection: &C, group: xkb::Group) -> Result<(), String> {
    let supported = connection
        .xkb_use_extension(1, 0)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?
        .supported;
    if !supported {
        return Err("the test display has no XKB extension".to_owned());
    }
    connection
        .xkb_latch_lock_state(
            u16::from(ID::USE_CORE_KBD),
            ModMask::default(),
            ModMask::default(),
            true,
            group,
            ModMask::default(),
            false,
            0,
        )
        .map_err(|error| error.to_string())?
        .check()
        .map_err(|error| error.to_string())?;
    connection.flush().map_err(|error| error.to_string())
}

/// Captures the layout the display has now and restores it on drop, locking
/// group 1, even when an assertion fails, so the later test binaries of the
/// same display see the layout they expect.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn restore_xkb_layout(display: &str) -> DropGuard<String, impl FnOnce(String)> {
    let output = Command::new("setxkbmap")
        .args(["-display", display, "-query"])
        .output()
        .expect("run setxkbmap -query");
    let text = String::from_utf8_lossy(&output.stdout);
    let field = |name: &str| {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| key.trim() == name)
            .map(|(_, value)| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let layout = field("layout");
    let variant = field("variant");
    DropGuard::new(display.to_owned(), move |display| {
        if let Some(layout) = &layout {
            let mut args = vec!["-display", display.as_str(), "-layout", layout.as_str()];
            if let Some(variant) = &variant {
                args.extend(["-variant", variant.as_str()]);
            }
            let _ = Command::new("setxkbmap").args(args).status();
        }
        if let Ok((connection, _)) = x11rb::connect(Some(&display)) {
            let _ = lock_group(&connection, xkb::Group::M1);
        }
    })
}

/// Puts back the keysyms of the keycode a test edits, even when the test fails.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn restore_keycode(
    display: String,
    keycode: Keycode,
    keysyms_per_keycode: u8,
    keysyms: Vec<Keysym>,
) -> DropGuard<Vec<Keysym>, impl FnOnce(Vec<Keysym>)> {
    DropGuard::new(keysyms, move |keysyms| {
        if let Ok((connection, _)) = x11rb::connect(Some(&display))
            && let Ok(cookie) =
                connection.change_keyboard_mapping(1, keycode, keysyms_per_keycode, &keysyms)
        {
            let _ = cookie.check();
        }
    })
}

/// The bytes a format-32 property reply carries, one native-endian word per value.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn cardinals(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

/// The mode both outputs of the private Xorg dummy harness run.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub const DUMMY_MODE: &str = "T1920";

/// Opens the one Xfwm4 session an isolated live test drives.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn open_registry_session() -> BackendSession {
    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    registry
        .select(None)
        .unwrap_or_else(|error| panic!("this test needs an isolated Xfwm4 session: {error}"))
}

/// Adapter bridging `tessera_backend_test_support::RoundTripCounter` to [`tessera_backend_x11::X11Observer`].
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub struct CountingObserver(pub std::sync::Arc<tessera_backend_test_support::RoundTripCounter>);

impl tessera_backend_x11::X11Observer for CountingObserver {
    fn on_pointer_query(&self) {
        self.0.record_pointer_query();
    }

    fn on_root_read(&self) {
        self.0.record_root_read();
    }
}

/// Builds [`SessionOptions`] wired to `clock` and a [`QueryHook`] wrapping the real XFCE
/// inventory reader and thread spawner.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn options_with_query_hook(
    clock: std::sync::Arc<dyn Clock>,
    hook: &std::sync::Arc<tessera_backend_test_support::QueryHook>,
) -> tessera_backend_x11::SessionOptions {
    use tessera_backend_x11::SessionOptions;
    use tessera_backend_x11::ShortcutInventory;
    use tessera_backend_x11::ShortcutWorkerSpawner;
    use tessera_backend_x11::ThreadWorkerSpawner;
    use tessera_backend_x11::XfconfQueryInventory;
    let query_hook = std::sync::Arc::clone(hook);
    let spawn_hook = std::sync::Arc::clone(hook);
    SessionOptions::default()
        .with_clock(clock)
        .with_shortcut_inventory(std::sync::Arc::new(move |clock: &dyn Clock| {
            query_hook.run_query(
                tessera_backend::BackendOperation::GlobalHotkeyRegister,
                || XfconfQueryInventory.read_inventory(clock),
            )
        }))
        .with_shortcut_spawner(std::sync::Arc::new(move |job: Box<dyn FnOnce() + Send>| {
            spawn_hook.run_spawn(|| ThreadWorkerSpawner.spawn(job))
        }))
}
#[cfg(test)]
mod display_guard_tests {
    use super::refuses_user_display;

    #[test]
    fn refuses_every_spelling_of_display_zero() {
        for value in [
            ":0",
            ":00",
            ":0.0",
            "unix:0",
            "localhost:0.0",
            "127.0.0.1:0",
        ] {
            assert!(
                refuses_user_display(value).is_some(),
                "{value} must be refused"
            );
        }
    }

    #[test]
    fn accepts_private_displays() {
        for value in [":200", ":1", "unix:201", "localhost:203.0"] {
            assert!(
                refuses_user_display(value).is_none(),
                "{value} must be accepted"
            );
        }
    }
}
