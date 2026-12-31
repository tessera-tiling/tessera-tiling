// SPDX-License-Identifier: GPL-3.0-or-later
//! The click pick: KWin's `queryWindowInfo` selector, run on its own thread beside the script
//! round trips, with its own deadline and outcome slot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use async_io::Timer;
use futures_lite::future;
use tessera_backend::registry::BackendEvent;
use tessera_backend::timing::PICK_TIMEOUT;
use tessera_backend::timing::{INTROSPECT_LIMIT, PICK_TICK};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use super::KWinIpcClient;
use crate::error::KWinIpcError;
use crate::origin::KWIN_NAME;
use crate::protocol::KWIN_PATH;
use crate::service::Shared;

/// The client's pick state.
#[derive(Default)]
pub(super) struct PickState {
    /// The click pick: when it ends, and what ended it, not yet reported.
    slot: Arc<Mutex<PickSlot>>,
    /// The daemon's own session-bus connection for `queryWindowInfo`, opened on first use. It is
    /// not the serving connection: that one's service holds `Shared`, so keeping it here would
    /// be a cycle that stops dropping it from releasing the bus name.
    bus: Mutex<Option<zbus::Connection>>,
    /// Whether KWin offers `queryWindowInfo`, asked once per script session.
    mechanism: Mutex<Option<(u64, bool)>>,
}

/// What `queryWindowInfo` says about the window a click landed on: the caption, the resource
/// class and the frame, the three things the script's snapshot carries for a window too.
#[derive(Debug)]
struct Clicked {
    caption: String,
    class: String,
    frame: Rect,
}

#[derive(Debug)]
enum PickEnd {
    Clicked(Clicked),
    Cancelled,
}

#[derive(Default)]
struct PickSlot {
    /// Set while a pick is running; the pick gives up at this instant.
    deadline: Option<Instant>,
    /// KWin's selector is still open: it has no way to be closed from here, so a pick that
    /// ended without a click leaves it waiting, and the next pick adopts it.
    query_open: bool,
    ended: Vec<PickEnd>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl KWinIpcClient {
    /// Whether a click pick can run: a script session is open and KWin serves `queryWindowInfo`.
    pub fn can_pick(&self) -> bool {
        if !self.is_connected() {
            return false;
        }
        let epoch = self.epoch();
        let mut known = locked(&self.pick.mechanism);
        if let Some((seen, offered)) = *known
            && seen == epoch
        {
            return offered;
        }
        let offered = self
            .pick_connection()
            .is_ok_and(|bus| kwin_offers_query(&bus));
        *known = Some((epoch, offered));
        offered
    }

    fn pick_connection(&self) -> Result<zbus::Connection, KWinIpcError> {
        let mut bus = locked(&self.pick.bus);
        if let Some(open) = bus.as_ref().filter(|open| !open.is_closed()) {
            return Ok(open.clone());
        }
        let open = future::block_on(zbus::Connection::session())
            .map_err(|error| KWinIpcError::Bus(error.to_string()))?;
        Ok(bus.insert(open).clone())
    }

    /// Closes the connection of the pick, as a bus that drops it does.
    #[cfg(feature = "test-doubles")]
    pub fn lose_pick_connection(&self) {
        let open = locked(&self.pick.bus).clone().expect("a pick connection");
        future::block_on(open.close()).expect("the pick connection closes");
    }

    /// Starts KWin's click selector; while a pick runs this changes nothing. The outcome comes
    /// back through [`Self::drain_pick_events`], and the wake pipe is signalled.
    pub fn begin_pick(&self) -> Result<(), KWinIpcError> {
        let mut slot = locked(&self.pick.slot);
        let Some(start_selector) = tessera_backend::inspection::begin_pick_selector(
            slot.deadline.is_some(),
            slot.query_open,
        ) else {
            return Ok(());
        };
        if start_selector {
            let bus = self.pick_connection()?;
            let (run, shared) = (Arc::clone(&self.pick.slot), Arc::clone(&self.shared));
            std::thread::Builder::new()
                .name("kwin-pick".to_owned())
                .spawn(move || await_click(&run, &shared, bus))
                .map_err(|error| KWinIpcError::Bus(error.to_string()))?;
            slot.query_open = true;
        }
        slot.deadline = Some(Instant::now() + PICK_TIMEOUT);
        Ok(())
    }

    /// Ends the running pick as cancelled; with none running it changes nothing.
    pub fn cancel_pick(&self) {
        let mut slot = locked(&self.pick.slot);
        if slot.deadline.take().is_some() {
            slot.ended.push(PickEnd::Cancelled);
            drop(slot);
            self.shared.wake();
        }
    }

    /// The pick outcomes since the last call. A click is named by the id the snapshot uses only
    /// when exactly one window of it has the clicked caption, class and frame: KWin's reply
    /// carries its own window uuid, which the script's snapshot does not, and a guess between
    /// look-alike windows would hand the user the wrong rule target, so that is a cancel.
    pub fn drain_pick_events(&self) -> Vec<BackendEvent> {
        let ended = std::mem::take(&mut locked(&self.pick.slot).ended);
        ended
            .into_iter()
            .map(|end| match end {
                PickEnd::Clicked(clicked) => self
                    .resolve_click(&clicked)
                    .map_or(BackendEvent::PickCancelled, |window| {
                        BackendEvent::WindowPicked { window }
                    }),
                PickEnd::Cancelled => BackendEvent::PickCancelled,
            })
            .collect()
    }

    fn resolve_click(&self, clicked: &Clicked) -> Option<WindowId> {
        let state = self.shared.state();
        tessera_backend::inspection::unique_picked_window(
            &clicked.caption,
            &clicked.class,
            clicked.frame,
            state.metadata.iter().map(|(window, metadata)| {
                (
                    *window,
                    metadata.title.as_str(),
                    metadata.class.as_str(),
                    state.gate.frame(window.raw()),
                )
            }),
        )
    }
}

/// Whether KWin's own interface lists `queryWindowInfo`.
fn kwin_offers_query(bus: &zbus::Connection) -> bool {
    let described = bus.call_method(
        Some(KWIN_NAME),
        KWIN_PATH,
        Some("org.freedesktop.DBus.Introspectable"),
        "Introspect",
        &(),
    );
    let limit = async {
        Timer::after(INTROSPECT_LIMIT).await;
        None
    };
    match future::block_on(future::or(async { Some(described.await) }, limit)) {
        Some(Ok(reply)) => reply
            .body()
            .deserialize::<String>()
            .is_ok_and(|xml| xml.contains("\"queryWindowInfo\"")),
        _ => false,
    }
}

/// The pick thread: waits for KWin's reply to `queryWindowInfo`, enforcing the deadline of
/// whichever pick is running meanwhile. The query itself has no deadline in KWin, so it keeps
/// waiting after a cancel or a timeout, and its answer then belongs to no pick.
fn await_click(run: &Mutex<PickSlot>, shared: &Shared, bus: zbus::Connection) {
    let mut query = Box::pin(async move {
        bus.call_method(
            Some(KWIN_NAME),
            KWIN_PATH,
            Some(KWIN_NAME),
            "queryWindowInfo",
            &(),
        )
        .await
    });
    let reply = loop {
        let tick = async {
            Timer::after(PICK_TICK).await;
            None
        };
        if let Some(reply) = future::block_on(future::or(async { Some((&mut query).await) }, tick))
        {
            break reply;
        }
        let mut slot = locked(run);
        if slot
            .deadline
            .is_some_and(|deadline| deadline <= Instant::now())
        {
            slot.deadline = None;
            slot.ended.push(PickEnd::Cancelled);
            drop(slot);
            shared.wake();
        }
    };
    let end = match reply {
        Ok(reply) => clicked(&reply).map_or(PickEnd::Cancelled, PickEnd::Clicked),
        // `UserCancel` (Escape) and `InvalidWindow` (an unmanaged surface) are KWin's answers.
        Err(error) => {
            tessera_backend::trace::log_event_detail(
                crate::adapter::KWIN_WAYLAND_SLUG,
                &format_args!("queryWindowInfo ended without a window error={}", error),
            );
            PickEnd::Cancelled
        }
    };
    let mut slot = locked(run);
    slot.query_open = false;
    if slot.deadline.take().is_some() {
        slot.ended.push(end);
        drop(slot);
        shared.wake();
    }
}

fn clicked(reply: &zbus::Message) -> Option<Clicked> {
    let info: HashMap<String, zbus::OwnedVariant> = reply.body().deserialize().ok()?;
    let text = |key: &str| Some(info.get(key)?.downcast_ref::<&str>().ok()?.to_owned());
    // KWin 6 reports the frame in `qreal`; the script's snapshot rounds the same numbers.
    let number = |key: &str| {
        let value = info.get(key)?;
        let real = value
            .downcast_ref::<f64>()
            .ok()
            .or_else(|| value.downcast_ref::<i32>().ok().map(f64::from))?
            .round();
        #[allow(
            clippy::cast_possible_truncation,
            reason = "bounded by the check; a pixel coordinate"
        )]
        (real.abs() < f64::from(i32::MAX)).then_some(real as i32)
    };
    Some(Clicked {
        caption: text("caption")?,
        class: text("resourceClass")?,
        frame: Rect::new(
            number("x")?,
            number("y")?,
            u32::try_from(number("width")?).ok()?,
            u32::try_from(number("height")?).ok()?,
        )?,
    })
}
