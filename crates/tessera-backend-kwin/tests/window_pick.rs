// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The picker facet over a real D-Bus: a fake compositor owns `org.kde.KWin` and answers
//! `queryWindowInfo` the way KWin does (a reply when a window is clicked, `UserCancel` on
//! Escape), and the daemon's session driver turns the answer into one backend event.
//!
//! The tests claim well-known names on the session bus, so they run only inside the private
//! bus of the `all` live session.

use std::collections::HashMap;
use std::time::Duration;

use tessera_backend::SessionDriver;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{BackendEvent, BackendFactory};
use tessera_core::layout::WindowId;

use tessera_backend_kwin::KWinWaylandAdapter;
use tessera_backend_kwin::protocol::LIVENESS_MS;
use tessera_backend_kwin::protocol::{KWinCommand, KWinResponse};
use zbus::{OwnedVariant, Variant};

use crate::fake_script;

use tessera_backend_test_support::pick::picks;

use fake_script::{Daemon, QUICK, Script, answer, page, window};

/// What KWin reports for the window a click landed on (the keys `queryWindowInfo` uses).
#[derive(Clone)]
struct Clicked {
    caption: String,
    class: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Clicked {
    fn of(window: &tessera_backend_kwin::protocol::KWinWindowDto) -> Self {
        let frame = window.frame.expect("a window with a frame");
        Self {
            caption: window.title.clone().unwrap_or_default(),
            class: window.app_id.clone().unwrap_or_default(),
            x: frame.x,
            y: frame.y,
            width: i32::try_from(frame.width).expect("fits"),
            height: i32::try_from(frame.height).expect("fits"),
        }
    }

    fn reply(&self) -> HashMap<String, OwnedVariant> {
        let owned = |value: Variant<'_>| OwnedVariant::try_from(value).expect("a plain value");
        HashMap::from([
            ("uuid".to_owned(), owned(Variant::from("{0-0-0}"))),
            (
                "caption".to_owned(),
                owned(Variant::from(self.caption.clone())),
            ),
            (
                "resourceClass".to_owned(),
                owned(Variant::from(self.class.clone())),
            ),
            ("x".to_owned(), owned(Variant::from(f64::from(self.x)))),
            ("y".to_owned(), owned(Variant::from(f64::from(self.y)))),
            (
                "width".to_owned(),
                owned(Variant::from(f64::from(self.width))),
            ),
            (
                "height".to_owned(),
                owned(Variant::from(f64::from(self.height))),
            ),
        ])
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.kde.KWin.Error")]
enum KWinError {
    #[zbus(error)]
    ZBus(zbus::Error),
    UserCancel(String),
}

/// `/KWin` of the fake compositor: each `queryWindowInfo` waits for the test to say what the
/// user did.
struct FakeKWin {
    user: async_channel::Receiver<Option<Clicked>>,
}

#[zbus::interface(name = "org.kde.KWin")]
impl FakeKWin {
    #[zbus(name = "queryWindowInfo")]
    async fn query_window_info(&self) -> Result<HashMap<String, OwnedVariant>, KWinError> {
        match self.user.recv().await {
            Ok(Some(clicked)) => Ok(clicked.reply()),
            _ => Err(KWinError::UserCancel("User cancelled the query".to_owned())),
        }
    }
}

struct Pick {
    daemon: Daemon,
    _script: Script,
    driver: Box<dyn SessionDriver>,
    adapter: KWinWaylandAdapter,
    user: async_channel::Sender<Option<Clicked>>,
}

/// A daemon with an open script session whose snapshot lists `windows`; the fake compositor
/// serves `queryWindowInfo` when `serves_query` holds.
fn session(
    windows: Vec<tessera_backend_kwin::protocol::KWinWindowDto>,
    serves_query: bool,
) -> Option<Pick> {
    let daemon = Daemon::start(QUICK)?;
    let script = crate::fake_script::connect_script();
    let (user, replies) = async_channel::unbounded();
    if serves_query {
        futures_lite::future::block_on(
            script
                .0
                .object_server()
                .at("/KWin", FakeKWin { user: replies }),
        )
        .expect("export the fake KWin object");
    }
    let epoch = script.open();
    let adapter = KWinWaylandAdapter::with_client(daemon.client.clone());
    let driver = adapter.open(&adapter.probe()).expect("an open session");
    let reader = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::RequestSnapshotPage { .. } => {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, windows.clone()))
        }
        other => panic!("unexpected {other:?}"),
    });
    driver.snapshot().expect("the inventory is read");
    reader.join().expect("the script thread ends");
    Some(Pick {
        daemon,
        _script: script,
        driver,
        adapter,
        user,
    })
}

fn two_windows() -> Vec<tessera_backend_kwin::protocol::KWinWindowDto> {
    let first = window(1001);
    let mut second = window(1002);
    second.frame = Some(tessera_backend_bridge::WireRect::new(700, 50, 300, 200));
    second.title = Some("xterm".to_owned());
    second.app_id = Some("XTerm".to_owned());
    vec![first, second]
}

const PATIENCE: Duration = Duration::from_millis(LIVENESS_MS / 10);

#[test]
fn without_a_script_the_facet_is_absent() {
    let adapter = KWinWaylandAdapter::new();
    let driver = adapter.open_inspection().expect("the dump opens anyway");
    assert!(driver.picker().is_none());
    assert!(
        !adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowPick)
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_compositor_without_the_query_leaves_the_facet_unsupported() {
    let Some(pick) = session(two_windows(), false) else {
        return;
    };
    assert!(
        pick.driver.picker().is_none(),
        "no queryWindowInfo, no facet"
    );
    assert!(
        !pick
            .adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowPick)
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_facet_is_announced_when_the_compositor_serves_the_query() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    pick.driver.picker().expect("the facet is announced");
    assert!(
        pick.adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowPick)
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_yields_exactly_one_picked_event_with_the_snapshot_id() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    let facet = pick.driver.picker().expect("the facet");
    facet.begin_pick().expect("the pick starts");
    // A second begin while one runs changes nothing.
    facet.begin_pick().expect("the pick is already running");
    pick.user
        .send_blocking(Some(Clicked::of(&two_windows()[1])))
        .expect("the compositor is listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::WindowPicked {
            window: WindowId::new(1002)
        }]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pick_after_the_bus_dropped_its_connection_still_reaches_the_user() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    let facet = pick.driver.picker().expect("the facet");
    pick.daemon.client.lose_pick_connection();
    facet.begin_pick().expect("the pick opens a new connection");
    pick.user
        .send_blocking(Some(Clicked::of(&two_windows()[1])))
        .expect("the compositor is listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::WindowPicked {
            window: WindowId::new(1002)
        }]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_ends_the_pick_cancelled_once() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    pick.driver
        .picker()
        .expect("the facet")
        .begin_pick()
        .expect("starts");
    pick.user.send_blocking(None).expect("listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::PickCancelled]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_on_a_window_the_inventory_lacks_is_a_cancel_not_a_guess() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    let mut stranger = Clicked::of(&two_windows()[1]);
    stranger.caption = "not in the snapshot".to_owned();
    pick.driver
        .picker()
        .expect("the facet")
        .begin_pick()
        .expect("starts");
    pick.user.send_blocking(Some(stranger)).expect("listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::PickCancelled]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_windows_that_look_alike_are_a_cancel_not_a_guess() {
    let twin = window(1001);
    let mut other = window(1002);
    other.frame = twin.frame;
    other.title = twin.title.clone();
    other.app_id = twin.app_id.clone();
    let Some(pick) = session(vec![twin.clone(), other], true) else {
        return;
    };
    pick.driver
        .picker()
        .expect("the facet")
        .begin_pick()
        .expect("starts");
    pick.user
        .send_blocking(Some(Clicked::of(&twin)))
        .expect("listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::PickCancelled]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn cancel_ends_the_running_pick_once_and_a_late_click_adds_nothing() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    let facet = pick.driver.picker().expect("the facet");
    // Without a running pick, cancel reports nothing.
    facet.cancel_pick().expect("nothing to cancel");
    assert!(picks(pick.driver.as_ref(), Duration::from_millis(100)).is_empty());

    facet.begin_pick().expect("starts");
    facet.cancel_pick().expect("cancels");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::PickCancelled]
    );
    pick.user
        .send_blocking(Some(Clicked::of(&two_windows()[1])))
        .expect("listening");
    assert!(picks(pick.driver.as_ref(), Duration::from_millis(300)).is_empty());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_new_pick_after_a_cancel_still_reaches_the_user() {
    let Some(pick) = session(two_windows(), true) else {
        return;
    };
    let facet = pick.driver.picker().expect("the facet");
    facet.begin_pick().expect("starts");
    facet.cancel_pick().expect("cancels");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::PickCancelled]
    );
    // The compositor's query is still open: the next pick adopts it.
    facet.begin_pick().expect("starts again");
    pick.user
        .send_blocking(Some(Clicked::of(&two_windows()[0])))
        .expect("listening");
    assert_eq!(
        picks(pick.driver.as_ref(), PATIENCE),
        [BackendEvent::WindowPicked {
            window: WindowId::new(1001)
        }]
    );
}
