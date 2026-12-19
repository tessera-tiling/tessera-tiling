// SPDX-License-Identifier: GPL-3.0-or-later
//! The window and helpers the live decoration tests share. It is not a test
//! target: `live_decorations` and `live_decorations_refusals` pull it in with
//! `#[path]`, and each uses only a part of it.

use std::time::Instant;

use tessera_backend::{
    BackendError, BackendOperation, BackendSession, DecorationOutcome, Decorations,
    OperationResult, WindowId,
};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::common;
use crate::common::live_window::{LiveWindow, intern, set_cardinals, wait_until_unmanaged};
pub use crate::common::select_xfwm4;
use crate::common::wait_for;

const WINDOW_SIZE: (u16, u16) = (320, 240);

/// Hints a client may set itself: `MWM_HINTS_FUNCTIONS | MWM_HINTS_DECORATIONS`,
/// every function, and border, title and menu (xfwm4-4.20.0
/// `src/hints.h:45-61`).
#[allow(
    dead_code,
    reason = "each live test binary uses only part of this shared fixture"
)]
pub const CLIENT_MOTIF_HINTS: [u32; 5] = [0b11, 1, 0b1_1010, 0, 0];
/// `MWM_HINTS_DECORATIONS` with no decoration.
#[allow(
    dead_code,
    reason = "each live test binary uses only part of this shared fixture"
)]
pub const HIDDEN_MOTIF_HINTS: [u32; 5] = [0b10, 0, 0, 0, 0];

/// One client window with the properties a decoration test needs.
pub struct DecorationFixture {
    pub connection: RustConnection,
    pub root: Window,
    pub window: Window,
    pub motif_wm_hints: Atom,
    pub saved_motif_wm_hints: Atom,
    pub frame_extents: Atom,
    pub client_list: Atom,
}

/// The property type a fixture gives its original `_MOTIF_WM_HINTS`.
#[derive(Clone, Copy)]
pub enum HintsType {
    /// `_MOTIF_WM_HINTS` itself, the only type xfwm4 reads
    /// (`src/hints.c:113-116`).
    Motif,
    /// `CARDINAL`: xfwm4 ignores the value.
    #[allow(
        dead_code,
        reason = "each live test binary uses only part of this shared fixture"
    )]
    Cardinal,
}

impl DecorationFixture {
    pub fn new(
        name: &str,
        motif_wm_hints: Option<[u32; 5]>,
        gtk_frame_extents: Option<[u32; 4]>,
    ) -> Self {
        Self::typed(
            name,
            motif_wm_hints.map(|items| (HintsType::Motif, items)),
            gtk_frame_extents,
        )
    }

    pub fn typed(
        name: &str,
        motif_wm_hints: Option<(HintsType, [u32; 5])>,
        gtk_frame_extents: Option<[u32; 4]>,
    ) -> Self {
        Self::with_setup(name, motif_wm_hints, gtk_frame_extents, |_, _| {})
    }

    /// A fixture whose `setup` runs on the window before it is mapped.
    pub fn with_setup(
        name: &str,
        motif_wm_hints: Option<(HintsType, [u32; 5])>,
        gtk_frame_extents: Option<[u32; 4]>,
        setup: impl FnOnce(&RustConnection, Window),
    ) -> Self {
        let (connection, screen_num) = common::connect();
        let root = connection.setup().roots[screen_num].root;
        let motif_atom = intern(&connection, "_MOTIF_WM_HINTS");
        let saved_atom = intern(&connection, "_TESSERA_SAVED_MOTIF_WM_HINTS");
        let frame_extents = intern(&connection, "_NET_FRAME_EXTENTS");
        let client_list = intern(&connection, "_NET_CLIENT_LIST");
        let setup = std::cell::Cell::new(Some(setup));
        let title = format!("tessera-live-decorations-{name}");
        let window = LiveWindow::builder(title.as_bytes())
            .at(80, 80)
            .size(WINDOW_SIZE.0, WINDOW_SIZE.1)
            .no_min_size()
            .before_map(|connection, window| {
                if let Some((type_, items)) = motif_wm_hints {
                    let type_ = match type_ {
                        HintsType::Motif => motif_atom,
                        HintsType::Cardinal => AtomEnum::CARDINAL.into(),
                    };
                    connection
                        .change_property32(PropMode::REPLACE, window, motif_atom, type_, &items)
                        .expect("set _MOTIF_WM_HINTS");
                }
                if let Some(extents) = gtk_frame_extents {
                    set_cardinals(connection, window, "_GTK_FRAME_EXTENTS", &extents);
                }
                if let Ok(workspace) = std::env::var("TESSERA_LIVE_WORKSPACE") {
                    let workspace: u32 = workspace
                        .parse()
                        .expect("TESSERA_LIVE_WORKSPACE is a workspace index");
                    set_cardinals(connection, window, "_NET_WM_DESKTOP", &[workspace]);
                }
                if let Some(setup) = setup.take() {
                    setup(connection, window);
                }
            })
            .create(&connection, screen_num);
        Self {
            connection,
            root,
            window,
            motif_wm_hints: motif_atom,
            saved_motif_wm_hints: saved_atom,
            frame_extents,
            client_list,
        }
    }

    pub fn id(&self) -> WindowId {
        WindowId::new(u64::from(self.window))
    }

    /// One property of `window`: its type, format and 32-bit items.
    pub fn property_of(&self, window: Window, property: Atom) -> Option<(Atom, u8, Vec<u32>)> {
        let reply = self
            .connection
            .get_property(false, window, property, AtomEnum::ANY, 0, 1024)
            .expect("GetProperty")
            .reply()
            .expect("GetProperty reply");
        (reply.type_ != u32::from(AtomEnum::NONE)).then(|| {
            let items = reply
                .value32()
                .map(|items| items.collect())
                .unwrap_or_default();
            (reply.type_, reply.format, items)
        })
    }

    pub fn property(&self, property: Atom) -> Option<(Atom, u8, Vec<u32>)> {
        self.property_of(self.window, property)
    }

    pub fn motif_wm_hints(&self) -> Option<(Atom, u8, Vec<u32>)> {
        self.property(self.motif_wm_hints)
    }

    pub fn saved_motif_wm_hints(&self) -> Option<(Atom, u8, Vec<u32>)> {
        self.property(self.saved_motif_wm_hints)
    }

    /// Writes `_MOTIF_WM_HINTS` the way a client does, with its own type,
    /// and waits for the server to apply it: the adapter reads on another
    /// connection, which the server may serve first.
    #[allow(
        dead_code,
        reason = "each live test binary uses only part of this shared fixture"
    )]
    pub fn client_writes_motif_wm_hints(&self, items: [u32; 5]) {
        self.connection
            .change_property32(
                PropMode::REPLACE,
                self.window,
                self.motif_wm_hints,
                self.motif_wm_hints,
                &items,
            )
            .expect("set _MOTIF_WM_HINTS")
            .check()
            .expect("_MOTIF_WM_HINTS accepted");
    }

    /// Asks xfwm4 to make the window fullscreen, as a pager does (EWMH
    /// `_NET_WM_STATE` client message).
    pub fn request_fullscreen(&self) {
        self.request_fullscreen_change(1);
    }

    /// `action` is `_NET_WM_STATE_REMOVE` (0) or `_NET_WM_STATE_ADD` (1).
    pub fn request_fullscreen_change(&self, action: u32) {
        let message = ClientMessageEvent::new(
            32,
            self.window,
            intern(&self.connection, "_NET_WM_STATE"),
            [
                action,
                intern(&self.connection, "_NET_WM_STATE_FULLSCREEN"),
                0,
                1,
                0,
            ],
        );
        self.connection
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .expect("send _NET_WM_STATE");
        self.connection.flush().expect("flush");
    }

    /// Whether xfwm4 published `_NET_WM_STATE_FULLSCREEN` for the window, which
    /// it does once it has applied the state (`clientSetNetState` runs after
    /// `clientUpdateFullscreenState`, `src/client.c:3113-3225`).
    pub fn is_fullscreen(&self) -> bool {
        let fullscreen = intern(&self.connection, "_NET_WM_STATE_FULLSCREEN");
        self.property(intern(&self.connection, "_NET_WM_STATE"))
            .is_some_and(|(_, _, states)| states.contains(&fullscreen))
    }

    /// Waits until xfwm4 has applied the fullscreen state requested by
    /// [`Self::request_fullscreen`].
    pub fn wait_for_fullscreen(&self) {
        assert!(
            wait_for(common::DEADLINE, || self.is_fullscreen()),
            "xfwm4 never made the window {:#x} fullscreen",
            self.window
        );
    }

    /// Destroys the window and waits for the server to do it.
    #[allow(
        dead_code,
        reason = "each live test binary uses only part of this shared fixture"
    )]
    pub fn destroy(&self) {
        self.connection
            .destroy_window(self.window)
            .expect("destroy window")
            .check()
            .expect("window destroyed");
    }

    /// `_NET_FRAME_EXTENTS` as `[left, right, top, bottom]`, once xfwm4 set it.
    pub fn frame_extents(&self) -> Option<Vec<u32>> {
        self.property(self.frame_extents).map(|(_, _, items)| items)
    }

    pub fn is_managed(&self) -> bool {
        self.property_of(self.root, self.client_list)
            .is_some_and(|(_, _, clients)| clients.contains(&self.window))
    }

    /// Waits until xfwm4 manages the window, and returns its frame extents.
    pub fn managed_extents(&self) -> Vec<u32> {
        assert!(
            wait_for(common::DEADLINE, || self.is_managed()
                && self.frame_extents().is_some()),
            "xfwm4 never managed the fixture window {:#x}",
            self.window
        );
        self.frame_extents()
            .expect("managed window has frame extents")
    }

    pub fn wait_for_extents(&self, mut expected: impl FnMut(&[u32]) -> bool) -> bool {
        wait_for(common::DEADLINE, || {
            self.frame_extents()
                .is_some_and(|extents| expected(&extents))
        })
    }
}

impl Drop for DecorationFixture {
    fn drop(&mut self) {
        let _ = self.connection.destroy_window(self.window);
        let _ = self.connection.flush();
        // The next test starts from a display xfwm4 has already cleaned up
        // (see `wait_until_unmanaged`).
        wait_until_unmanaged(&self.connection, self.root, self.window);
    }
}

pub fn decorating_session() -> BackendSession {
    let session = select_xfwm4();
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::DecorationRead),
        "Xfwm4 must advertise decorations: {:?}",
        session
            .capabilities()
            .availability(BackendOperation::DecorationRead)
    );
    session
}

/// Asks for `decorations`. A restore the adapter answers `Partial` (the frame
/// is not there yet) is asked again, as the application does on its next
/// tick, until it is finished.
pub fn set(session: &BackendSession, window: WindowId, decorations: Decorations) {
    let facet = session.decorations().expect("decorations facet");
    let deadline = Instant::now() + common::DEADLINE;
    loop {
        let result = facet
            .set_decorations(window, decorations)
            .unwrap_or_else(|error| panic!("{decorations:?} failed: {error}"));
        let waiting = matches!(result, OperationResult::Partial { .. });
        if decorations == Decorations::Hidden || !waiting || Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(common::POLL);
    }
}

/// [`set`] for a batch: the windows answered `Partial` are asked again.
#[allow(
    dead_code,
    reason = "each live test binary uses only part of this shared fixture"
)]
pub fn restore_all_settled(
    session: &BackendSession,
    windows: &[WindowId],
) -> Vec<Result<OperationResult<DecorationOutcome>, BackendError>> {
    let facet = session.decorations().expect("decorations facet");
    let mut results = facet.restore_all(windows);
    let deadline = Instant::now() + common::DEADLINE;
    while Instant::now() < deadline {
        let waiting: Vec<usize> = (0..results.len())
            .filter(|index| matches!(results[*index], Ok(OperationResult::Partial { .. })))
            .collect();
        if waiting.is_empty() {
            break;
        }
        std::thread::sleep(common::POLL);
        let asked: Vec<WindowId> = waiting.iter().map(|index| windows[*index]).collect();
        for (index, result) in waiting.into_iter().zip(facet.restore_all(&asked)) {
            results[index] = result;
        }
    }
    results
}

/// Sets one `ATOM[]` property of `window`.
#[allow(
    dead_code,
    reason = "each live test binary uses only part of this shared fixture"
)]
pub fn set_atoms(connection: &RustConnection, window: Window, property: &str, values: &[&str]) {
    let values: Vec<Atom> = values.iter().map(|name| intern(connection, name)).collect();
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            intern(connection, property),
            AtomEnum::ATOM,
            &values,
        )
        .expect("set an ATOM[] property");
}

pub fn zero(extents: &[u32]) -> bool {
    extents.iter().all(|side| *side == 0)
}
