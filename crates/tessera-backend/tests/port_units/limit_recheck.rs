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
use tessera_backend_test_support::{FakeClock, assert_eq};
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

#[rstest::rstest]
#[case::maximum(900, 520, true)]
#[case::minimum(400, 506, false)]
fn limit_recheck_reaches_the_client_after_a_clamped_reply(
    #[case] requested: u32,
    #[case] reached: u32,
    #[case] maximum: bool,
) {
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let plain = |frame| ObservedFrame {
        frame,
        extents: None,
    };
    let mut session = Session::default();
    let output = OutputId::new(0);
    let area = if maximum { 1800 } else { 800 };
    session.set_work_area(output, frame(area));
    session.set_output_layout(output, LayoutId::Column);
    session.update_policy(|policy| policy.window_frame_margins.enabled = false);
    inventory(&mut session, frame(700), area);
    assert!(matches!(
        request_frame(
            &mut ledger,
            &client,
            ID,
            frame(requested),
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
        &Read(frame(reached)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(answer.len(), 1);
    assert_eq!(answer[0].status, GeometryStatus::Clamped);
    let duplicate = request_frame(
        &mut ledger,
        &client,
        ID,
        frame(requested),
        plain(frame(reached)),
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    assert!(
        matches!(duplicate, Submission::Answered(outcome) if outcome.status == GeometryStatus::Suppressed)
    );
    assert_eq!(client.0.borrow().len(), 1);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: answer[0].requested,
        effective: answer[0].effective,
        status: SettleStatus::Clamped,
    });
    inventory(&mut session, frame(reached), area);
    let (_, recheck) = session
        .size_measurement_request(ID, frame(reached))
        .expect("fresh inventory schedules a recheck");
    let result = request_frame(
        &mut ledger,
        &client,
        ID,
        recheck,
        plain(frame(reached)),
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    assert!(
        matches!(result, Submission::Send),
        "the recheck did not reach the client: {result:?}"
    );
    assert_eq!(client.0.borrow().len(), 2);
    clock.advance(timings.settle + Duration::from_millis(1));
    let confirmed = settle_pending(
        &mut ledger,
        &client,
        &Read(frame(reached)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].status, GeometryStatus::Rejected);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: recheck,
        effective: frame(reached),
        status: SettleStatus::Rejected,
    });
    inventory(&mut session, frame(reached), area);
    assert!(session.corroborate_size_reply(ID, frame(requested), frame(reached)));
    if maximum {
        assert_eq!(session.maximum_ceiling(ID).width, reached);
        let placements = session.placements_for_output(output).unwrap();
        assert_eq!(
            placements
                .iter()
                .find(|p| p.window == ID)
                .unwrap()
                .frame
                .width(),
            reached
        );
        assert_eq!(
            placements
                .iter()
                .find(|p| p.window == WindowId::new(8))
                .unwrap()
                .frame
                .width(),
            1800 - reached
        );
    } else {
        assert_eq!(session.minimum_floor(ID).width, reached);
        let placements = session.placements_for_output(output).unwrap();
        let bounded = placements.iter().find(|p| p.window == ID).unwrap().frame;
        let neighbor = placements
            .iter()
            .find(|p| p.window == WindowId::new(8))
            .unwrap()
            .frame;
        assert_eq!(bounded.width(), 506);
        assert_eq!(neighbor.width(), 294);
        assert!(
            bounded.x() + bounded.width() as i32 <= neighbor.x()
                || neighbor.x() + neighbor.width() as i32 <= bounded.x()
        );
    }
    inventory(&mut session, frame(reached), area);
    assert_eq!(session.size_measurement_request(ID, frame(reached)), None);
    assert_eq!(client.0.borrow().len(), 2);
}

#[test]
fn limit_recheck_never_sends_or_learns_while_the_window_is_dragged() {
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let mut session = Session::default();
    inventory(&mut session, frame(520), 1800);
    let first = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: frame(520),
        status: SettleStatus::Clamped,
    };
    session.measure_size_reply(first);
    inventory(&mut session, frame(520), 1800);
    let (_, target) = session.size_measurement_request(ID, frame(520)).unwrap();
    ledger.set_dragged(Some(ID));
    let answer = request_frame(
        &mut ledger,
        &client,
        ID,
        target,
        ObservedFrame {
            frame: frame(520),
            extents: None,
        },
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    let Submission::Answered(answer) = answer else {
        panic!("drag must be suppressed")
    };
    assert_eq!(answer.status, GeometryStatus::Suppressed);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: answer.requested,
        effective: answer.effective,
        status: SettleStatus::Suppressed,
    });
    inventory(&mut session, frame(520), 1800);
    assert!(!session.corroborate_size_reply(ID, frame(900), frame(520)));
    assert_eq!(session.maximum_ceiling(ID).width, 0);
    assert!(client.0.borrow().is_empty());
}
