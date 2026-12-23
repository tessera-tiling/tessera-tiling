// SPDX-License-Identifier: Elastic-2.0
//! Extended behavioral tests for custom layouts against the QuickJS engine.
//!
//! Out-of-bounds geometry rejection and state persistence across varied
//! payloads, against the QuickJS engine.

use serde_json::{Value, json};
use tessera_protocol::request::{Frame, LayoutChange, LayoutOperation};
use tessera_worker::{CustomLayoutError, placements};

use crate::builders::window;
use crate::request::{DEADLINE, request};
use crate::service::{placement, service};

#[test]
fn negative_screen_origin_out_of_bounds_geometry_is_rejected() {
    let service = service();
    let screen = Frame {
        x: -1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    let dummy = Frame {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    let windows = vec![window("601", dummy)];

    for bad_frame in [
        "{ x: -1922, y: 0, width: 500, height: 500 }", // beyond one-pixel tolerance
        "{ x: -100, y: 0, width: 200, height: 500 }",  // right edge exceeds 0
        "{ x: -1920, y: -5, width: 500, height: 500 }", // above screen
        "{ x: -1920, y: 600, width: 500, height: 500 }", // bottom edge exceeds 1080
    ] {
        let source = format!(
            "function layout() {{ return {{ getFrameAssignments: function (windows) {{
                var result = {{}};
                result[windows[0].id] = {bad_frame};
                return result;
            }} }}; }}"
        );
        let err = service
            .evaluate(request(&source, windows.clone(), screen, None), DEADLINE)
            .expect_err("out of bounds on negative origin must be rejected");
        assert!(
            matches!(err, CustomLayoutError::InvalidGeometry { .. }),
            "expected InvalidGeometry, got: {err:?}"
        );
    }
}

const STATEFUL_ACCORDION: &str = r#"
function layout() {
  return {
    name: "stateful-accordion",
    initialState: {
      mode: "columns",
      activeWindow: null,
      expansionFactor: 2,
      history: []
    },
    commands: {
      setMode: {
        updateState: function (state, focusedId) {
          var nextMode = state.mode === "columns" ? "rows" : "columns";
          return {
            mode: nextMode,
            activeWindow: focusedId || state.activeWindow,
            expansionFactor: state.expansionFactor,
            history: state.history.concat(["mode:" + nextMode])
          };
        }
      },
      setFactor: {
        updateState: function (state, focusedId) {
          var factor = state.expansionFactor === 2 ? 3 : 2;
          return {
            mode: state.mode,
            activeWindow: focusedId || state.activeWindow,
            expansionFactor: factor,
            history: state.history.concat(["factor:" + factor])
          };
        }
      }
    },
    updateWithChange: function (change, state) {
      var active = state.activeWindow;
      if (change.type === "remove" && change.windowID === active) {
        active = null;
      } else if (change.type === "focus") {
        active = change.windowID;
      }
      return {
        mode: state.mode,
        activeWindow: active,
        expansionFactor: state.expansionFactor,
        history: state.history.concat(["change:" + change.type])
      };
    },
    getFrameAssignments: function (windows, screenFrame, state) {
      var count = windows.length;
      if (count === 0) return {};
      var assignments = {};

      var activeIdx = -1;
      if (state && state.activeWindow) {
        for (var i = 0; i < count; i++) {
          if (windows[i].id === state.activeWindow) {
            activeIdx = i;
            break;
          }
        }
      }

      if (state && state.mode === "columns") {
        if (activeIdx >= 0 && count > 1) {
          var totalParts = (count - 1) + state.expansionFactor;
          var partWidth = Math.floor(screenFrame.width / totalParts);
          var currentX = screenFrame.x;
          for (var c = 0; c < count; c++) {
            var parts = (c === activeIdx) ? state.expansionFactor : 1;
            var isLast = (c === count - 1);
            var w = isLast ? (screenFrame.x + screenFrame.width - currentX) : (parts * partWidth);
            assignments[windows[c].id] = {
              x: currentX,
              y: screenFrame.y,
              width: w,
              height: screenFrame.height
            };
            currentX += w;
          }
        } else {
          var colWidth = Math.floor(screenFrame.width / count);
          for (var c2 = 0; c2 < count; c2++) {
            var isLastCol = (c2 === count - 1);
            var w2 = isLastCol ? (screenFrame.width - c2 * colWidth) : colWidth;
            assignments[windows[c2].id] = {
              x: screenFrame.x + c2 * colWidth,
              y: screenFrame.y,
              width: w2,
              height: screenFrame.height
            };
          }
        }
      } else {
        var rowHeight = Math.floor(screenFrame.height / count);
        for (var r = 0; r < count; r++) {
          var isLastRow = (r === count - 1);
          var h = isLastRow ? (screenFrame.height - r * rowHeight) : rowHeight;
          assignments[windows[r].id] = {
            x: screenFrame.x,
            y: screenFrame.y + r * rowHeight,
            width: screenFrame.width,
            height: h
          };
        }
      }
      return assignments;
    }
  };
}
"#;

#[test]
fn state_persistence_across_evaluations_with_varied_commands_and_window_payloads() {
    let service = service();
    let screen = Frame {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };
    let dummy = Frame {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };

    // Step 1: Initial evaluation with 2 windows -> uses initialState
    let windows_step1 = vec![window("10", dummy), window("20", dummy)];
    let req_step1 = request(STATEFUL_ACCORDION, windows_step1, screen, None);
    let resp_step1 = service
        .evaluate(req_step1.clone(), DEADLINE)
        .expect("step 1 evaluates");
    let result_step1 = placements(&req_step1, &resp_step1).expect("step 1 placements");
    assert_eq!(
        result_step1,
        vec![
            placement(10, 0, 0, 500, 800),
            placement(20, 500, 0, 500, 800),
        ]
    );
    let state_step1 = resp_step1.state.expect("state returned");
    assert_eq!(state_step1["mode"], "columns");
    assert_eq!(state_step1["expansionFactor"], 2);

    // Step 2: Command with focused window payload -> increases factor to 3, sets activeWindow="20"
    let mut cmd_step2 = request(
        STATEFUL_ACCORDION,
        vec![],
        screen,
        Some(state_step1.clone()),
    );
    cmd_step2.operation = LayoutOperation::Command {
        command: "setFactor".to_owned(),
        focused_window: Some("20".to_owned()),
    };
    let resp_step2 = service
        .evaluate(cmd_step2, DEADLINE)
        .expect("step 2 command evaluates");
    let state_step2 = resp_step2.state.expect("step 2 state");
    assert_eq!(state_step2["expansionFactor"], 3);
    assert_eq!(state_step2["activeWindow"], "20");
    assert_eq!(state_step2["history"], json!(["factor:3"]));

    // Step 3: Evaluate with updated state and varied window payload: 3 windows ("10", "20", "30")
    // Total parts: (3 - 1) + 3 = 5 parts. Each part is 1000 / 5 = 200.
    // Window 10: 1 part = 200 width.
    // Window 20 (active): 3 parts = 600 width.
    // Window 30: 1 part (isLast) = 200 width.
    let windows_step3 = vec![
        window("10", dummy),
        window("20", dummy),
        window("30", dummy),
    ];
    let req_step3 = request(
        STATEFUL_ACCORDION,
        windows_step3,
        screen,
        Some(state_step2.clone()),
    );
    let resp_step3 = service
        .evaluate(req_step3.clone(), DEADLINE)
        .expect("step 3 evaluates");
    let result_step3 = placements(&req_step3, &resp_step3).expect("step 3 placements");
    assert_eq!(
        result_step3,
        vec![
            placement(10, 0, 0, 200, 800),
            placement(20, 200, 0, 600, 800),
            placement(30, 800, 0, 200, 800),
        ]
    );

    // Step 4: Command without focused window -> toggleMode to "rows"
    let mut cmd_step4 = request(
        STATEFUL_ACCORDION,
        vec![],
        screen,
        Some(state_step2.clone()),
    );
    cmd_step4.operation = LayoutOperation::Command {
        command: "setMode".to_owned(),
        focused_window: None,
    };
    let resp_step4 = service
        .evaluate(cmd_step4, DEADLINE)
        .expect("step 4 command evaluates");
    let state_step4 = resp_step4.state.expect("step 4 state");
    assert_eq!(state_step4["mode"], "rows");
    assert_eq!(state_step4["history"], json!(["factor:3", "mode:rows"]));

    // Step 5: Evaluate in rows mode with 4 windows ("10", "20", "30", "40")
    let windows_step5 = vec![
        window("10", dummy),
        window("20", dummy),
        window("30", dummy),
        window("40", dummy),
    ];
    let req_step5 = request(
        STATEFUL_ACCORDION,
        windows_step5,
        screen,
        Some(state_step4.clone()),
    );
    let resp_step5 = service
        .evaluate(req_step5.clone(), DEADLINE)
        .expect("step 5 evaluates");
    let result_step5 = placements(&req_step5, &resp_step5).expect("step 5 placements");
    assert_eq!(
        result_step5,
        vec![
            placement(10, 0, 0, 1000, 200),
            placement(20, 0, 200, 1000, 200),
            placement(30, 0, 400, 1000, 200),
            placement(40, 0, 600, 1000, 200),
        ]
    );

    // Step 6: LayoutChange::Remove for the active window "20"
    let mut change_step6 = request(
        STATEFUL_ACCORDION,
        vec![],
        screen,
        Some(state_step4.clone()),
    );
    change_step6.operation = LayoutOperation::Change {
        change: LayoutChange::Remove {
            window_id: Some("20".to_owned()),
        },
    };
    let resp_step6 = service
        .evaluate(change_step6, DEADLINE)
        .expect("step 6 change evaluates");
    let state_step6 = resp_step6.state.expect("step 6 state");
    assert_eq!(state_step6["activeWindow"], Value::Null);
    assert_eq!(
        state_step6["history"],
        json!(["factor:3", "mode:rows", "change:remove"])
    );

    // Step 7: Command to toggle mode back to "columns"
    let mut cmd_step7 = request(
        STATEFUL_ACCORDION,
        vec![],
        screen,
        Some(state_step6.clone()),
    );
    cmd_step7.operation = LayoutOperation::Command {
        command: "setMode".to_owned(),
        focused_window: None,
    };
    let resp_step7 = service
        .evaluate(cmd_step7, DEADLINE)
        .expect("step 7 command evaluates");
    let state_step7 = resp_step7.state.expect("step 7 state");
    assert_eq!(state_step7["mode"], "columns");

    // Step 8: Evaluate remaining windows ("10", "30") in columns mode
    let windows_step8 = vec![window("10", dummy), window("30", dummy)];
    let req_step8 = request(
        STATEFUL_ACCORDION,
        windows_step8,
        screen,
        Some(state_step7.clone()),
    );
    let resp_step8 = service
        .evaluate(req_step8.clone(), DEADLINE)
        .expect("step 8 evaluates");
    let result_step8 = placements(&req_step8, &resp_step8).expect("step 8 placements");
    assert_eq!(
        result_step8,
        vec![
            placement(10, 0, 0, 500, 800),
            placement(30, 500, 0, 500, 800),
        ]
    );
}
