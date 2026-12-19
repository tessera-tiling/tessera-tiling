// SPDX-License-Identifier: GPL-3.0-or-later
//! `WindowSticky::set_window_sticky` against the scripted X server: applied
//! only when the state read back confirms the request, explicitly
//! unconfirmed when the server never shows it.

use tessera_backend::{OperationResult, WindowSticky, WindowStickyOutcome};

use crate::scripted_x::*;

const CLIENT: u32 = 0x0060_0001;

/// A session whose server lists `CLIENT` on no desktop yet.
fn sticky_session() -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    let mut script = Script::default();
    script_desktops(&mut script, &[CLIENT]);
    session(script)
}

fn set_sticky(session: &Xfwm4Session, sticky: bool) -> OperationResult<WindowStickyOutcome> {
    session
        .set_window_sticky(WindowId::new(u64::from(CLIENT)), sticky)
        .expect("the scripted session answers sticky")
}

#[test]
fn a_sticky_request_the_server_never_shows_is_unconfirmed() {
    let (session, server, thread) = sticky_session();

    let answer = set_sticky(&session, true);
    assert_eq!(
        answer,
        OperationResult::Partial {
            observed: None,
            detail: tessera_backend::DiagnosticCode::IncompleteObservation,
        },
        "a delivered request the state read cannot confirm is not applied"
    );
    assert!(
        server.lock().unwrap().log.contains(&25),
        "the request was still sent"
    );

    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_sticky_request_the_state_read_confirms_is_applied() {
    let (session, server, thread) = sticky_session();
    // The server reacts to the send the way the window manager does.
    server.lock().unwrap().script.sticky_on_send = Some(CLIENT);

    let answer = set_sticky(&session, true);
    assert!(
        matches!(
            answer,
            OperationResult::Applied {
                observed: WindowStickyOutcome::Executed { window, sticky: true },
                ..
            } if window == WindowId::new(u64::from(CLIENT))
        ),
        "the confirmed request is applied, got {answer:?}"
    );

    drop(session);
    thread.join().expect("the scripted server");
}
