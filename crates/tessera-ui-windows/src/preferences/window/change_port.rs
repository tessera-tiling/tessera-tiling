// SPDX-License-Identifier: GPL-3.0-or-later
//! The non-blocking cross-thread change port and the session snapshot it answers with.

use super::*;

impl DetachedOwner {
    /// Answers every queued change request with `answer`, `model` and `OpenWindows::Unsupported`,
    /// returning the changes sent by the window.
    pub fn answer_changes(
        &self,
        model: &PreferencesModel,
        answer: Result<(), tessera_ui::ChangeFailure>,
    ) -> Vec<PreferencesChange> {
        let mut asked = Vec::new();
        while let Ok(request) = self._receiver.try_recv() {
            if let OwnerRequest::Change(request) = request {
                asked.push(request.change);
                let _ =
                    request
                        .reply
                        .send((answer.clone(), model.clone(), OpenWindows::Unsupported));
            }
        }
        asked
    }
}

/// The UI thread's cached view of the owner session's latest confirmed snapshot.
#[derive(Clone)]
pub struct SessionSnapshot {
    pub model: PreferencesModel,
    pub open_windows: OpenWindows,
}

/// Schedules an off-thread wait for one change response; delivers it back on the UI thread via
/// [`WinUiChangePort::complete`].
pub type WaitChange = Rc<dyn Fn(u64, Receiver<ChangeResponse>)>;

/// Schedules an off-thread wait for one pick-by-click outcome; delivers it back on the UI thread
/// via [`OwnerPicker::finish`].
pub type WaitPick = Rc<dyn Fn(Receiver<ClickPickOutcome>)>;

/// Non-blocking cross-thread [`ChangePort`] for the WinUI Preferences window.
///
/// [`ChangePort::submit`] sends the change to the owner thread and returns immediately; the
/// controller alone owns `ANSWER_TIMEOUT` through [`WindowCommand::ArmTimer`] and drops late
/// answers after [`WindowInput::Timer`] fires.
#[derive(Clone)]
pub struct WinUiChangePort {
    pub(super) channel: Rc<RefCell<OwnerChannel>>,
    pub(super) snapshot: Rc<RefCell<SessionSnapshot>>,
    pub(super) next_id: Rc<Cell<u64>>,
    pub(super) pending: Rc<RefCell<Vec<(u64, Reply)>>>,
    pub(super) wait: WaitChange,
}

impl WinUiChangePort {
    /// Creates a non-blocking port sending edits on `channel` and refreshing `snapshot` on reply.
    #[must_use]
    pub fn new(
        channel: Rc<RefCell<OwnerChannel>>,
        snapshot: Rc<RefCell<SessionSnapshot>>,
        wait: WaitChange,
    ) -> Self {
        Self {
            channel,
            snapshot,
            next_id: Rc::new(Cell::new(0)),
            pending: Rc::default(),
            wait,
        }
    }

    /// Applies `response` for request `id` on the UI thread, refreshes the cached snapshot, and
    /// invokes the stored [`Reply`] (which posts [`WindowInput::ChangeAnswered`] to the controller).
    pub fn complete(&self, id: u64, response: ChangeResponse) {
        let (result, model, windows) = response;
        {
            let mut snapshot = self.snapshot.borrow_mut();
            snapshot.model = model;
            snapshot.open_windows = windows;
        }
        let reply = {
            let mut pending = self.pending.borrow_mut();
            pending
                .iter()
                .position(|(known, _)| *known == id)
                .map(|index| pending.remove(index).1)
        };
        if let Some(reply) = reply {
            reply(result);
        }
    }

    /// Replaces the cached snapshot and owner channel on reopen or reload.
    pub fn refresh(
        &self,
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    ) {
        {
            let mut snapshot = self.snapshot.borrow_mut();
            snapshot.model = model;
            snapshot.open_windows = open_windows;
        }
        *self.channel.borrow_mut() = channel;
    }

    /// Latest confirmed model snapshot.
    #[must_use]
    pub fn model(&self) -> PreferencesModel {
        self.snapshot.borrow().model.clone()
    }

    /// Latest confirmed open-windows snapshot.
    #[must_use]
    pub fn open_windows(&self) -> OpenWindows {
        self.snapshot.borrow().open_windows.clone()
    }
    /// Current owner channel (updated on reopen/reload).
    #[must_use]
    pub fn channel(&self) -> OwnerChannel {
        self.channel.borrow().clone()
    }
}
