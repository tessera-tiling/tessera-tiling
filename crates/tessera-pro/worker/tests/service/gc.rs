// SPDX-License-Identifier: Elastic-2.0
//! Churn test for the QuickJS layout worker: high-frequency window addition and removal payloads.

use std::time::Duration;

use tessera_protocol::request::{Frame, JsWindow, LayoutRequest};
use tessera_worker::placements;

use crate::builders::window_100x100;
use crate::service::service;

const DEADLINE: Duration = Duration::from_millis(500);

fn screen() -> Frame {
    Frame {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    }
}

fn window(id: u64) -> JsWindow {
    window_100x100(&id.to_string())
}

fn request(source: &str, windows: Vec<JsWindow>, timeout: Duration) -> LayoutRequest {
    crate::request::make_eval_request(source, windows, screen(), None, timeout.as_millis() as u64)
}

const DYNAMIC_LAYOUT: &str = r#"
var evaluations = 0;
function layout() {
  return {
    name: "dynamic-layout",
    getFrameAssignments: function (windows, screenFrame) {
      evaluations += 1;
      var count = windows.length;
      if (count === 1 && windows[0].id === "probe") {
        return { probe: { x: evaluations, y: screenFrame.y, width: 10, height: 10 } };
      }
      if (count === 0) return {};
      var colWidth = Math.floor(screenFrame.width / count);
      var assignments = {};
      for (var i = 0; i < count; i++) {
        var isLast = i === count - 1;
        assignments[windows[i].id] = {
          x: screenFrame.x + i * colWidth,
          y: screenFrame.y,
          width: isLast ? (screenFrame.width - i * colWidth) : colWidth,
          height: screenFrame.height
        };
      }
      return assignments;
    }
  };
}
"#;

#[test]
fn high_frequency_window_addition_and_removal_payloads() {
    let service = service();
    let churn_pattern = [
        0, 1, 2, 5, 12, 25, 48, 30, 15, 6, 2, 1, 0, 3, 10, 35, 1, 0, 50, 20, 4, 0,
    ];

    for (step, &count) in churn_pattern.iter().cycle().take(120).enumerate() {
        let windows: Vec<JsWindow> = (0..count).map(|idx| window(idx as u64 + 1)).collect();
        let req = request(DYNAMIC_LAYOUT, windows, DEADLINE);

        let response = service
            .evaluate(req.clone(), DEADLINE)
            .unwrap_or_else(|err| panic!("step {step} with {count} windows failed: {err}"));
        assert!(response.error.is_none());

        let assigned_placements = placements(&req, &response)
            .unwrap_or_else(|err| panic!("placements extraction failed at step {step}: {err}"));

        assert_eq!(
            assigned_placements.len(),
            count as usize,
            "step {step}: expected {count} placements, got {}",
            assigned_placements.len()
        );

        let assigned_ids: Vec<u64> = assigned_placements.iter().map(|p| p.window.raw()).collect();
        let expected_ids: Vec<u64> = (0..count).map(|idx| idx as u64 + 1).collect();
        assert_eq!(
            assigned_ids, expected_ids,
            "step {step} assigned window IDs do not match expected payload"
        );
    }

    // The counter in the script's global scope spans every churn step that reaches
    // JavaScript (an empty window set is answered by the worker without it) and the
    // probe: one worker process served all of them.
    let reached_js = churn_pattern
        .iter()
        .cycle()
        .take(120)
        .filter(|&&n| n > 0)
        .count();
    let probe = request(DYNAMIC_LAYOUT, vec![window_100x100("probe")], DEADLINE);
    let response = service.evaluate(probe, DEADLINE).expect("probe evaluates");
    assert_eq!(
        response.assignments.expect("assignments")["probe"].x,
        (reached_js + 1) as f64,
        "high frequency churn must be served by one worker process"
    );
}
