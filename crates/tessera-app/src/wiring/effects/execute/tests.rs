// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::Clock;
use crate::wiring::session_helpers::{
    IsolatedFactory, Script, scripted_session, session_with_config,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tessera_backend::WindowInfo;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::{Effect, WorkspaceId};

/// Counts its readings: a drain judged against one `now` reads none.
struct CountingClock(Arc<AtomicUsize>, Instant);

impl Clock for CountingClock {
    fn now(&self) -> Instant {
        self.0.fetch_add(1, Ordering::SeqCst);
        self.1
    }

    fn pause(&self, _: Duration) {}
}

#[test]
fn a_throw_in_a_drain_is_judged_against_the_drains_now() {
    let (_dir, mut session) = session_with_config("");
    let now = Instant::now();
    let reads = Arc::new(AtomicUsize::new(0));
    session.set_clock(Box::new(CountingClock(Arc::clone(&reads), now)));
    session.effects.push(Effect::SetWindowWorkspace {
        window: WindowId::new(1),
        workspace: WorkspaceId::new(1),
        operation: tessera_core::observed::MoveOperation::new(
            tessera_core::observed::MoveOrigin::User,
        ),
    });

    session.flush_effects_at(now).unwrap();

    assert_eq!(reads.load(Ordering::SeqCst), 0, "the drain read the clock");
}

#[test]
fn a_move_to_output_in_a_drain_is_judged_against_the_drains_now() {
    static SCRIPT: Script = Script::new();
    let frame = Rect::new(0, 0, 500, 700).unwrap();
    *SCRIPT.windows.lock().unwrap() = vec![WindowInfo {
        window: WindowId::new(1),
        frame,
        client: frame,
        extents: Some(tessera_backend::FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    }];
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(path, &FACTORY);
    session.observe_backend().unwrap();
    let output = session.state.tiled_outputs()[0];
    let now = Instant::now();
    let reads = Arc::new(AtomicUsize::new(0));
    session.set_clock(Box::new(CountingClock(Arc::clone(&reads), now)));
    session.effects.push(Effect::MoveWindowToOutput {
        window: WindowId::new(1),
        output,
        operation: tessera_core::observed::MoveOperation::new(
            tessera_core::observed::MoveOrigin::User,
        ),
    });

    session.flush_effects_at(now).unwrap();

    assert_eq!(reads.load(Ordering::SeqCst), 0, "the drain read the clock");
}
