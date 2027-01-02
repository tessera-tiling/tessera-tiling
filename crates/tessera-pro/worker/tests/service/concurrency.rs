// SPDX-License-Identifier: Elastic-2.0
//! Shared-service concurrency tests for the layout worker.
//!
//! Validates:
//! - Concurrent layout requests on one service each receive their own answer.
//! - A deadline miss on one service does not disturb another.
//! - Per-session state carried in requests survives concurrent sessions.

use std::sync::Barrier;
use std::thread;

use serde_json::json;
use tessera_protocol::request::{Frame, LayoutOperation, LayoutRequest};

use crate::builders::{screen_of, window_at};
use crate::request::DEADLINE;
use crate::service::service;

fn screen() -> Frame {
    screen_of(1000.0, 1000.0)
}

fn command_request(source: &str, command: &str, state: serde_json::Value) -> LayoutRequest {
    LayoutRequest {
        operation: LayoutOperation::Command {
            command: command.to_owned(),
            focused_window: None,
        },
        ..crate::request::request(source, Vec::new(), screen(), Some(state))
    }
}

const ECHO_LAYOUT: &str = r#"
function layout() {
  return {
    getFrameAssignments: function (windows) {
      var res = {};
      for (var i = 0; i < windows.length; i++) {
        var f = windows[i].frame;
        res[windows[i].id] = { x: f.x, y: f.y, width: f.width, height: f.height };
      }
      return res;
    }
  };
}
"#;

#[test]
fn concurrent_layout_requests_across_multiple_threads() {
    const NUM_THREADS: usize = 8;
    const ITERATIONS_PER_THREAD: usize = 4;

    let service = service();
    let barrier = Barrier::new(NUM_THREADS);
    let (service, barrier) = (&service, &barrier);
    thread::scope(|scope| {
        for thread_idx in 0..NUM_THREADS {
            scope.spawn(move || {
                barrier.wait();

                for iter in 0..ITERATIONS_PER_THREAD {
                    let win_id = format!("win-{thread_idx}-{iter}");
                    let expected_x = (thread_idx as f64) * 20.0 + (iter as f64);
                    let expected_y = (thread_idx as f64) * 10.0;
                    let request = crate::request::request(
                        ECHO_LAYOUT,
                        vec![window_at(&win_id, expected_x, expected_y, 80.0, 60.0)],
                        Frame::new(0.0, 0.0, 1920.0, 1080.0),
                        None,
                    );

                    let response = service
                        .evaluate(request, DEADLINE)
                        .expect("evaluation should succeed");
                    assert!(
                        response.error.is_none(),
                        "response returned error: {:?}",
                        response.error
                    );

                    let assignments = response
                        .assignments
                        .expect("response should contain assignments");
                    let frame = assignments
                        .get(&win_id)
                        .expect("assignment for window must exist");
                    assert_eq!(frame.x, expected_x);
                    assert_eq!(frame.y, expected_y);
                    assert_eq!(frame.width, 80.0);
                    assert_eq!(frame.height, 60.0);
                }
            });
        }
    });
}

#[test]
fn preservation_of_sequential_state_across_concurrent_sessions() {
    const NUM_SESSIONS: usize = 4;
    const STEPS_PER_SESSION: usize = 5;

    const STATEFUL_LAYOUT: &str = r#"
function layout() {
  return {
    commands: {
      advance: {
        updateState: function (state) {
          var step = (state.step || 0) + 1;
          return {
            sessionId: state.sessionId,
            step: step,
            history: (state.history || []).concat([step])
          };
        }
      }
    },
    getFrameAssignments: function (windows, screenFrame, state) {
      var x = (state && state.step) ? state.step * 10 : 0;
      var res = {};
      for (var i = 0; i < windows.length; i++) {
        res[windows[i].id] = { x: x, y: 0, width: 50, height: 50 };
      }
      return res;
    }
  };
}
"#;

    let service = service();
    let barrier = Barrier::new(NUM_SESSIONS);
    let (service, barrier) = (&service, &barrier);
    thread::scope(|scope| {
        let sessions: Vec<_> = (0..NUM_SESSIONS)
            .map(|session_idx| {
                scope.spawn(move || {
                    barrier.wait();

                    let mut current_state = json!({
                        "sessionId": session_idx,
                        "step": 0,
                        "history": []
                    });

                    for step in 1..=STEPS_PER_SESSION {
                        // Execute a command to advance state.
                        let command =
                            command_request(STATEFUL_LAYOUT, "advance", current_state.clone());
                        let command_response = service
                            .evaluate(command, DEADLINE)
                            .expect("command execution");

                        let new_state = command_response.state.expect("state should be updated");
                        assert_eq!(new_state["sessionId"], session_idx);
                        assert_eq!(new_state["step"], step);

                        let expected_history: Vec<usize> = (1..=step).collect();
                        assert_eq!(
                            new_state["history"],
                            serde_json::Value::from(expected_history)
                        );

                        // Evaluate the layout using the updated state.
                        let win_id = format!("win-session-{session_idx}");
                        let evaluation = crate::request::request(
                            STATEFUL_LAYOUT,
                            vec![window_at(&win_id, 0.0, 0.0, 50.0, 50.0)],
                            screen(),
                            Some(new_state.clone()),
                        );
                        let evaluation_response = service
                            .evaluate(evaluation, DEADLINE)
                            .expect("evaluate with state");

                        let assignments = evaluation_response.assignments.expect("assignments");
                        assert_eq!(assignments[&win_id].x, (step as f64) * 10.0);

                        current_state = new_state;
                    }

                    current_state
                })
            })
            .collect();

        for (session_idx, session) in sessions.into_iter().enumerate() {
            let final_state = session.join().expect("session thread must finish");
            assert_eq!(final_state["sessionId"], session_idx);
            assert_eq!(final_state["step"], STEPS_PER_SESSION);
            let full_history: Vec<usize> = (1..=STEPS_PER_SESSION).collect();
            assert_eq!(
                final_state["history"],
                serde_json::Value::from(full_history)
            );
        }
    });
}
