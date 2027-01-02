// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::time::Duration;
use tessera_backend::BackendError;
use tessera_backend::confirm::{
    FrameReader, FrameReply, FrameRequestLedger, FrameTransport, ObservedFrame, OnReplace, Reread,
    Submission, request_frame, settle_pending,
};
use tessera_backend::facets::GeometryStatus;
use tessera_backend::operation::Clock;
use tessera_backend::timing::BackendTimings;
use tessera_backend_test_support::FakeClock;
use tessera_core::conciliation::{SettleOutcome, SettleStatus};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{IdentityField, OutputId, Session, WorkspaceId};
use tessera_core::observed::{ObservedChange, ObservedSnapshot, Window, WorkAreaSource};

const ID: WindowId = WindowId::new(7);

#[derive(Default)]
struct Client(RefCell<Vec<Rect>>);
impl FrameTransport for Client {
    fn send(&self, _: WindowId, frame: Rect) -> Result<FrameReply, BackendError> {
        self.0.borrow_mut().push(frame);
        Ok(FrameReply::Sent)
    }
}
struct Read(Rect);
impl FrameReader for Read {
    fn read(&self, _: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        Ok(Some(ObservedFrame {
            frame: self.0,
            extents: None,
        }))
    }
}
fn frame(width: u32) -> Rect {
    Rect::new(0, 0, width, 800).unwrap()
}
fn inventory(state: &mut Session, current: Rect, area: u32) {
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let mut window = Window::new(ID, output, workspace);
    window.observed.frame = Some(current);
    state.observe(ObservedChange::Rebuild(ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen: Some(frame(area)),
        screen_space: None,
        work_area_source: WorkAreaSource::PlatformEnforcedReservation,
        class_field: IdentityField::WmClass,
        outputs: Vec::new(),
        workspaces: Vec::new(),
        count_known: false,
        active_workspace: workspace,
        outputs_on_every_workspace: Vec::new(),
        windows: vec![window, Window::new(WindowId::new(8), output, workspace)],
        active_window: Some(ID),
    }));
}

#[path = "limit_recheck/learned_bounds.rs"]
mod learned_bounds;
#[path = "limit_recheck/rechecks.rs"]
mod rechecks;
