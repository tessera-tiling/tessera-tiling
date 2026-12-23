// SPDX-License-Identifier: Elastic-2.0
//! The sidecar boundary for custom layout evaluation.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;

use crate::{CustomLayoutError, CustomLayoutService, ValidatedResponse};

/// The sidecar boundary used for custom layouts; tests and callers inject a fake.
///
/// Evaluators are shared with the threads that run the requests, so they are
/// `Send + Sync + 'static`.
pub trait LayoutEvaluator: Send + Sync + 'static {
    /// Evaluates `request` within `deadline`.
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError>;

    /// Convert raw answers from injected evaluators at the same boundary as the service.
    fn evaluate_validated(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<ValidatedResponse, CustomLayoutError> {
        let response = self.evaluate(request.clone(), deadline)?;
        let placements = crate::placements(&request, &response)?;
        Ok(ValidatedResponse::new(response, placements))
    }

    /// An evaluator that shares no process and no failure count with this one; `None` when there
    /// is no process to separate.
    fn isolated(&self) -> Option<Arc<dyn LayoutEvaluator>> {
        None
    }

    /// Starts the evaluation without waiting for it.
    ///
    /// The default runs [`Self::evaluate`] on its own thread. An operating
    /// system that refuses the thread is an error the caller reports, never a
    /// panic on the event loop.
    fn evaluate_async(
        self: Arc<Self>,
        request: LayoutRequest,
        deadline: Duration,
    ) -> io::Result<JoinHandle<Result<ValidatedResponse, CustomLayoutError>>> {
        thread::Builder::new()
            .name("tessera-layout-eval".into())
            .spawn(move || self.evaluate_validated(request, deadline))
    }
}

impl LayoutEvaluator for CustomLayoutService {
    fn isolated(&self) -> Option<Arc<dyn LayoutEvaluator>> {
        Some(Arc::new(CustomLayoutService::isolated(self)))
    }

    fn evaluate_validated(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<ValidatedResponse, CustomLayoutError> {
        CustomLayoutService::evaluate_validated(self, request, deadline)
    }

    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        CustomLayoutService::evaluate(self, request, deadline)
    }
}

/// Evaluator used when the sidecar cannot be located; every call fails
/// explicitly instead of pretending a layout ran.
pub struct UnavailableEvaluator(pub String);

impl LayoutEvaluator for UnavailableEvaluator {
    fn evaluate(
        &self,
        _request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        Err(CustomLayoutError::WorkerFailed(self.0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_protocol::PROTOCOL_VERSION;
    use tessera_protocol::request::{Frame, LayoutOperation, LayoutRequest};

    fn sample_request() -> LayoutRequest {
        LayoutRequest {
            protocol_version: PROTOCOL_VERSION,
            operation: LayoutOperation::Evaluate,
            source: "export default {}".into(),
            windows: Vec::new(),
            screen_frame: Frame::new(0.0, 0.0, 1920.0, 1080.0),
            state: None,
            extended_frames: None,
            timeout_ms: 100,
        }
    }

    #[test]
    fn unavailable_evaluator_reports_worker_failed_sync_and_async() {
        let evaluator = Arc::new(UnavailableEvaluator("sidecar missing".into()));
        let sync_err = evaluator
            .evaluate(sample_request(), Duration::from_millis(10))
            .unwrap_err();
        assert!(
            matches!(sync_err, CustomLayoutError::WorkerFailed(ref msg) if msg == "sidecar missing")
        );

        let handle = evaluator
            .evaluate_async(sample_request(), Duration::from_millis(10))
            .expect("spawn evaluation thread");
        let async_err = handle.join().expect("thread join").unwrap_err();
        assert!(
            matches!(async_err, CustomLayoutError::WorkerFailed(ref msg) if msg == "sidecar missing")
        );
    }
}
