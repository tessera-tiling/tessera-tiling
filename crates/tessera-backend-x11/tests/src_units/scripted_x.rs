// SPDX-License-Identifier: GPL-3.0-or-later
//! The scripted X server of `tessera_backend_x11::scripted_x`, and the helpers that need the
//! shared test kit: a hand-advanced clock and the ordinary window state.

pub use tessera_backend_test_support::FakeClock;
pub use tessera_backend_x11::scripted_x::*;

/// A session whose clock the test advances by hand instead of sleeping.
pub fn clocked_session(
    script: Script,
) -> (
    Xfwm4Session,
    Arc<FakeClock>,
    Arc<Mutex<Server>>,
    JoinHandle<()>,
) {
    let clock = Arc::new(FakeClock::new());
    let (session, server, thread) = session_with_clock(script, clock.clone());
    (session, clock, server, thread)
}

pub fn observed(window: u32) -> (WindowId, WindowInfo) {
    let id = WindowId::new(u64::from(window));
    let frame = tessera_core::geometry::Rect::new(0, 0, 400, 300).expect("frame");
    (
        id,
        WindowInfo {
            window: id,
            frame,
            client: frame,
            extents: None,
            state: tessera_backend_test_support::ordinary(),
            membership: tessera_core::WorkspaceId::new(0).into(),
            output: None,
        },
    )
}
