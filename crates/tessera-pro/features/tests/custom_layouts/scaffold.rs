// SPDX-License-Identifier: Elastic-2.0
//! `tessera layout new` writes a script that `tessera layout check` accepts.

use std::time::Duration;

use tessera_pro::custom_layout::LayoutEvaluator;
use tessera_pro::layout_cli::{check_layout_file, write_new_layout};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;

/// The production worker engine, a fresh one for each request.
struct Engine;

impl LayoutEvaluator for Engine {
    fn evaluate(
        &self,
        mut request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        // A busy machine can hold the test back for longer than the limit of the product.
        request.timeout_ms = 60_000;
        Ok(LayoutEngine::new().evaluate(&request))
    }
}

#[test]
fn a_scaffolded_layout_passes_its_own_check() {
    let dir = tempfile::tempdir().expect("temporary folder");
    let script = write_new_layout(dir.path(), "my-grid").expect("scaffold");

    let evaluator: std::sync::Arc<dyn LayoutEvaluator> = std::sync::Arc::new(Engine);
    let report = check_layout_file(&script, &evaluator);

    assert!(
        report.ok,
        "the scaffold fails its check: {:?}",
        report.errors
    );
    assert_eq!(report.checked_counts, (1..=8).collect::<Vec<_>>());
}
