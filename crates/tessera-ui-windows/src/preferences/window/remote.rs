// SPDX-License-Identifier: GPL-3.0-or-later
//! The live bridge to the running window: remote events sent from other threads, and the asks that open, reload or restyle it.

use super::*;
use crate::preferences::window::OwnerChannel;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::id::NodeId;
use windows_reactor::ComponentCompletion;

/// Cross-thread events delivered directly to the live component's [`ComponentCompletion`] mailbox.
pub(crate) enum RemoteEvent {
    Scheme(SchemeChoice),
    /// The core resolved the accent in force again: realize what is open.
    Accent,
    /// The window's DPI changed: the symbol images are drawn again at the new scale.
    Scale,
    Open {
        page: Option<SectionId>,
        model: Box<PreferencesModel>,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    },
    Reload {
        model: Box<PreferencesModel>,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    },
    /// The session as it is now: the window reads it when the shown page follows it.
    Follow {
        model: Box<PreferencesModel>,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    },
    /// A control of the window asks `request`; the focus returns to `focus_return` after.
    AskFrom {
        request: tessera_ui::preferences::pages::dialogs::DialogRequest,
        focus_return: Option<NodeId>,
    },
    Ask {
        question: ConfirmDialog,
        reply: Sender<NodeId>,
    },
    Closed,
}

pub(crate) struct LiveBridge {
    pub(crate) completion: Option<ComponentCompletion<Message>>,
    pub(crate) pending_asks: Vec<(ConfirmDialog, Sender<NodeId>)>,
}

static LIVE: Mutex<LiveBridge> = Mutex::new(LiveBridge {
    completion: None,
    pending_asks: Vec::new(),
});

static WELCOME: Mutex<LiveBridge> = Mutex::new(LiveBridge {
    completion: None,
    pending_asks: Vec::new(),
});

pub(crate) fn bridge_for(welcome: bool) -> &'static Mutex<LiveBridge> {
    if welcome { &WELCOME } else { &LIVE }
}

/// Whether a preferences window component is currently mounted.
pub(crate) fn is_live() -> bool {
    mounted(false)
}

pub(crate) fn mounted(welcome: bool) -> bool {
    bridge_for(welcome)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .completion
        .is_some()
}

pub(crate) fn send_remote(event: RemoteEvent) {
    send_to(false, event);
}

pub(crate) fn send_to(welcome: bool, event: RemoteEvent) {
    let completion = {
        let mut bridge = bridge_for(welcome)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(completion) = bridge.completion.clone() {
            completion
        } else {
            if let RemoteEvent::Ask { question, reply } = event {
                bridge.pending_asks.push((question, reply));
            }
            return;
        }
    };
    let _ = completion.complete(Message::Remote(event));
}

pub(crate) struct ExternalAsk {
    pub(crate) question: ConfirmDialog,
    pub(crate) reply: Sender<NodeId>,
}

/// Asks the running window to read a reloaded model on its current page, without raising it.
pub(crate) fn request_reload(
    model: PreferencesModel,
    open_windows: OpenWindows,
    channel: OwnerChannel,
) {
    if mounted(true) {
        send_to(
            true,
            RemoteEvent::Reload {
                model: Box::new(model.clone()),
                open_windows: open_windows.clone(),
                channel: channel.clone(),
            },
        );
    }
    send_remote(RemoteEvent::Reload {
        model: Box::new(model),
        open_windows,
        channel,
    });
}

/// Hands the running window the session as it is now, for a shown page that follows it.
pub(crate) fn request_follow(
    model: PreferencesModel,
    open_windows: OpenWindows,
    channel: OwnerChannel,
) {
    if mounted(true) {
        send_to(
            true,
            RemoteEvent::Follow {
                model: Box::new(model.clone()),
                open_windows: open_windows.clone(),
                channel: channel.clone(),
            },
        );
    }
    send_remote(RemoteEvent::Follow {
        model: Box::new(model),
        open_windows,
        channel,
    });
}

/// Tells the running window the colour scheme the core chose.
pub(crate) fn request_scheme(choice: SchemeChoice) {
    send_to(true, RemoteEvent::Scheme(choice));
    send_remote(RemoteEvent::Scheme(choice));
}

/// Tells the running window the core resolved the accent in force again.
pub(crate) fn request_accent() {
    send_to(true, RemoteEvent::Accent);
    send_remote(RemoteEvent::Accent);
}

/// Asks the running window's controller the question `request`, as one of its controls does.
pub(crate) fn request_ask_from(
    request: tessera_ui::preferences::pages::dialogs::DialogRequest,
    focus_return: Option<NodeId>,
) {
    send_remote(RemoteEvent::AskFrom {
        request,
        focus_return,
    });
}

/// Asks the running window to show `question`; the answer arrives on the returned receiver.
pub(crate) fn ask(question: ConfirmDialog) -> Receiver<NodeId> {
    let (reply, answer) = channel();
    send_remote(RemoteEvent::Ask { question, reply });
    answer
}

/// Asks the running window to come to the front with a fresh model, on `page` when it names one.
pub(crate) fn request_open(
    page: Option<SectionId>,
    model: PreferencesModel,
    open_windows: OpenWindows,
    channel: OwnerChannel,
) {
    send_to(
        model.welcome.is_some(),
        RemoteEvent::Open {
            page,
            model: Box::new(model),
            open_windows,
            channel,
        },
    );
}
