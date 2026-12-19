// SPDX-License-Identifier: GPL-3.0-or-later
//! The window owner across threads: the channel to the owner, a detached owner, and the picker that asks it for a window.

use super::*;

/// The id of the content every page hangs under.
#[must_use]
pub fn content_id() -> NodeId {
    window_id().child("content")
}

/// Cross-thread line to the owner thread that holds the tiling session, picker and opener.
#[derive(Clone)]
pub struct OwnerChannel {
    pub(super) requests: Sender<OwnerRequest>,
    pub(super) trigger: WakeTrigger,
}

impl OwnerChannel {
    /// Creates a channel sending [`OwnerRequest`]s and waking the owner thread through `trigger`.
    #[must_use]
    pub(crate) const fn new(requests: Sender<OwnerRequest>, trigger: WakeTrigger) -> Self {
        Self { requests, trigger }
    }

    /// Creates a channel whose owner side never responds, keeping the receiver alive in the
    /// returned guard for headless contract tests.
    #[must_use]
    pub fn detached() -> (Self, DetachedOwner) {
        let (requests, receiver) = std::sync::mpsc::channel();
        let (wake, trigger) = WakeRegistration::new(|| {}, || {});
        (
            Self { requests, trigger },
            DetachedOwner {
                _receiver: receiver,
                _wake: wake,
            },
        )
    }

    /// Sends a preference change to the owner thread without blocking.
    #[must_use]
    pub fn request_change(&self, change: PreferencesChange) -> Receiver<ChangeResponse> {
        let (reply, receiver) = sync_channel(1);
        if self
            .requests
            .send(OwnerRequest::Change(ChangeRequest { change, reply }))
            .is_ok()
        {
            self.trigger.trigger();
        }
        receiver
    }

    /// Asks the owner thread to start a pick by click without blocking.
    #[must_use]
    pub fn begin_pick(&self) -> Receiver<ClickPickOutcome> {
        let (reply, receiver) = sync_channel(1);
        if self.requests.send(OwnerRequest::BeginPick(reply)).is_ok() {
            self.trigger.trigger();
        }
        receiver
    }

    /// Ends the active pick on the owner thread.
    pub fn cancel_pick(&self) {
        if self.requests.send(OwnerRequest::CancelPick).is_ok() {
            self.trigger.trigger();
        }
    }

    /// Asks the owner thread to open `request` through the injected desktop opener.
    #[must_use]
    pub fn open_target(&self, request: OpenRequest) -> Receiver<Result<(), OpenError>> {
        let (reply, receiver) = sync_channel(1);
        if self
            .requests
            .send(OwnerRequest::Open(request, reply))
            .is_ok()
        {
            self.trigger.trigger();
        }
        receiver
    }
}

/// Keeps the owner side of [`OwnerChannel::detached`] alive without reading from it.
pub struct DetachedOwner {
    pub(super) _receiver: Receiver<OwnerRequest>,
    pub(super) _wake: WakeRegistration,
}

impl ChangePort for WinUiChangePort {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        let id = self.next_id.get().wrapping_add(1);
        self.next_id.set(id);
        self.pending.borrow_mut().push((id, reply));
        let receiver = self.channel.borrow().request_change(change);
        (self.wait)(id, receiver);
    }
}

pub(super) type PickCallback = Box<dyn FnOnce(ClickPickOutcome)>;

/// Cross-thread [`WindowPicker`] forwarding pick requests to the owner thread and completing the
/// non-`Send` callback back on the UI thread.
pub struct OwnerPicker {
    pub(super) channel: Rc<RefCell<OwnerChannel>>,
    pub(super) pending: RefCell<Option<PickCallback>>,
    pub(super) wait: WaitPick,
}

impl OwnerPicker {
    /// Creates a picker forwarding requests on `channel` and waiting off-thread via `wait`.
    #[must_use]
    pub fn new(channel: Rc<RefCell<OwnerChannel>>, wait: WaitPick) -> Self {
        Self {
            channel,
            pending: RefCell::new(None),
            wait,
        }
    }

    /// Delivers `outcome` to the pending pick callback on the UI thread.
    pub fn finish(&self, outcome: ClickPickOutcome) {
        if let Some(done) = self.pending.borrow_mut().take() {
            done(outcome);
        }
    }
}
