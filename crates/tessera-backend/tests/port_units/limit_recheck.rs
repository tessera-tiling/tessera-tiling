// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::time::Duration;
use tessera_backend::confirm::{
    request_frame, settle_pending, FrameReader, FrameReply, FrameRequestLedger, FrameTransport,
    ObservedFrame, OnReplace, Reread, Submission,
};
use tessera_backend::facets::GeometryStatus;
use tessera_backend::operation::Clock;
use tessera_backend::timing::BackendTimings;
use tessera_backend::BackendError;
use tessera_backend_test_support::{assert_eq, FakeClock};
use tessera_core::conciliation::{SettleOutcome, SettleStatus};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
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
fn inventory(state: &mut Session, current: Rect) {
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let mut window = Window::new(ID, output, workspace);
    window.observed.frame = Some(current);
    state.observe(ObservedChange::Rebuild(ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen: Some(frame(1800)),
        screen_space: None,
        work_area_source: WorkAreaSource::PlatformEnforcedReservation,
        class_field: IdentityField::WmClass,
        outputs: Vec::new(),
        workspaces: Vec::new(),
        count_known: false,
        active_workspace: workspace,
        outputs_on_every_workspace: Vec::new(),
        windows: vec![window],
        active_window: Some(ID),
    }));
}

#[test]
fn limit_recheck_reaches_the_client_after_a_clamped_reply() {
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let plain = |frame| ObservedFrame {
        frame,
        extents: None,
    };
    let mut session = Session::default();
    inventory(&mut session, frame(700));
    assert!(matches!(
        request_frame(
            &mut ledger,
            &client,
            ID,
            frame(900),
            plain(frame(700)),
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let answer = settle_pending(
        &mut ledger,
        &client,
        &Read(frame(520)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(answer.len(), 1);
    assert_eq!(answer[0].status, GeometryStatus::Clamped);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: answer[0].requested,
        effective: answer[0].effective,
        status: SettleStatus::Clamped,
    });
    inventory(&mut session, frame(520));
    let (_, recheck) = session
        .size_measurement_request(ID, frame(520))
        .expect("fresh inventory schedules a recheck");
    let result = request_frame(
        &mut ledger,
        &client,
        ID,
        recheck,
        plain(frame(520)),
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    assert!(
        matches!(result, Submission::Send),
        "the recheck did not reach the client: {result:?}"
    );
    assert_eq!(client.0.borrow().len(), 2);
}
