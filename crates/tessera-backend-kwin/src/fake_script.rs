// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script bus harness shared by the D-Bus contract tests: the daemon serves
//! `app.tesseratiling.Tessera.KWin` and a fake script drives it the way KWin's `callDBus` would.
//! The tests gate it on their bus profile and pair it with their own peer gate.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::Timeouts;
use crate::error::KWinIpcError;
use crate::protocol::{
    BUS_NAME, CommandKind, HelloRequest, INTERFACE, KWIN_NAME, KWinCommand, KWinOutputDto,
    KWinPush, KWinReply, KWinResponse, KWinSnapshotPage, KWinWindowDto, OBJECT_PATH,
    PROTOCOL_VERSION, PollRequest, REGISTER_HOTKEYS, SCRIPT_PLUGIN_ID, UNREGISTER_HOTKEYS,
    WirePoint,
};
use tessera_backend::timing::SESSION_LIVENESS;
use tessera_backend_bridge::WindowStateDto;
use tessera_backend_bridge::{WireRect, WireScale};
use tessera_core::geometry::Rect;

/// Every test claims the same well-known name on the same bus, so they take turns.
/// The bridge transport over `client`, as the session driver gets it: the window and workspace
/// commands of a test go through it.
pub fn transport(client: &std::sync::Arc<crate::KWinIpcClient>) -> crate::client::KwinBridgeClient {
    use tessera_backend_bridge::CompositorPlatform;
    crate::session::KwinPlatform::from(std::sync::Arc::clone(client)).bridge_client()
}

pub static BUS: Mutex<()> = Mutex::new(());

/// Short long-poll so a parked `Poll` ends soon, a command budget that only a broken test spends.
pub const QUICK: Timeouts = Timeouts {
    poll: Duration::from_millis(150),
    liveness: SESSION_LIVENESS,
    command: Duration::from_secs(3),
    snapshot_walk: Duration::from_secs(36),
};

/// The service on the bus. `Drop` releases the well-known name and closes the connection before
/// `_turn` releases the mutex, so the next test in the process does not race cleanup.
pub struct OnBus {
    service: Option<zbus::Connection>,
    _turn: MutexGuard<'static, ()>,
}

impl Drop for OnBus {
    fn drop(&mut self) {
        if let Some(service) = self.service.take() {
            let _ = futures_lite::future::block_on(service.release_name(BUS_NAME));
            let _ = futures_lite::future::block_on(service.close());
        }
    }
}

async fn wait_name_released(name: &'static str, timeout: Duration) -> bool {
    let Ok(conn) = zbus::Connection::session().await else {
        return false;
    };
    let Ok(dbus) = zbus::fdo::DBusProxy::new(&conn).await else {
        return false;
    };
    let Ok(mut changes) = dbus
        .receive_name_owner_changed_with_args(&[(0, name)])
        .await
    else {
        return false;
    };
    let Ok(bus_name) = zbus::names::BusName::try_from(name) else {
        return false;
    };
    if !dbus.name_has_owner(bus_name).await.unwrap_or(true) {
        return true;
    }
    futures_lite::future::or(
        async {
            while let Some(signal) = futures_lite::StreamExt::next(&mut changes).await {
                if let Ok(args) = signal.args()
                    && args.new_owner().is_none()
                {
                    return true;
                }
            }
            false
        },
        async {
            async_io::Timer::after(timeout).await;
            false
        },
    )
    .await
}

/// Serves the daemon side on the session bus, waiting for this process's previous test to
/// release the name.
pub fn claim_bus(
    serve: impl Fn(zbus::connection::Builder<'static>) -> Result<zbus::Connection, KWinIpcError>,
) -> OnBus {
    let turn = BUS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut attempts = 0;
    let service = loop {
        let builder = zbus::connection::Builder::session();
        match serve(builder) {
            Ok(service) => break service,
            Err(KWinIpcError::NameTaken)
                if attempts < 20
                    && futures_lite::future::block_on(wait_name_released(
                        BUS_NAME,
                        Duration::from_secs(20),
                    )) =>
            {
                attempts += 1;
            }
            Err(error) => panic!("serving {BUS_NAME}: {error}"),
        }
    };
    OnBus {
        service: Some(service),
        _turn: turn,
    }
}

/// What KWin's `callDBus` is to the real script: one blocking call per frame.
#[derive(Clone)]
pub struct Script(pub zbus::Connection);

impl Script {
    /// A connection that owns `org.kde.KWin`, the way KWin's `callDBus` sends from its own
    /// connection. Retries while the previous test's connection releases the name.
    pub fn connect() -> Self {
        let connection = futures_lite::future::block_on(async {
            for _ in 0..20 {
                match zbus::connection::Builder::session()
                    .method_timeout(Duration::from_secs(10))
                    .name(KWIN_NAME)
                    .build()
                    .await
                {
                    Ok(connection) => return connection,
                    Err(zbus::Error::NameTaken) => {
                        assert!(
                            wait_name_released(KWIN_NAME, Duration::from_secs(20)).await,
                            "claim {KWIN_NAME}: the name never freed up"
                        );
                    }
                    Err(error) => panic!("claim {KWIN_NAME}: {error}"),
                }
            }
            panic!("claim {KWIN_NAME}: the name never freed up");
        });
        Self(connection)
    }

    /// A connection with its own unique bus name that owns no well-known name: the non-KWin
    /// same-user peer whose `Hello` must be refused.
    pub fn stranger() -> Self {
        let connection = futures_lite::future::block_on(
            zbus::connection::Builder::session()
                .method_timeout(Duration::from_secs(10))
                .build(),
        )
        .expect("the stranger reaches the session bus");
        Self(connection)
    }

    pub fn call(&self, method: &str, frame: &str) -> KWinReply {
        let reply = futures_lite::future::block_on(self.0.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            method,
            &frame,
        ))
        .unwrap_or_else(|error| panic!("{method}: {error}"));
        let body: String = reply.body().deserialize().expect("a reply is one string");
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{method} reply {body}: {error}"))
    }

    /// The operations the shipped script announces in its `Hello`: `OPERATIONS` in `main.js`,
    /// pinned to the Rust enum by `script_contract.rs`. The mock answers the same handshake the
    /// real compositor does, so every facet the script provides is reachable.
    pub fn shipped_operations() -> Vec<String> {
        CommandKind::ALL
            .into_iter()
            .map(|kind| kind.wire_name().to_owned())
            .chain([REGISTER_HOTKEYS.to_owned(), UNREGISTER_HOTKEYS.to_owned()])
            .collect()
    }

    pub fn hello_as(&self, protocol_version: u32, script_plugin_id: &str) -> KWinReply {
        let request = HelloRequest {
            protocol_version,
            script_plugin_id: script_plugin_id.to_owned(),
            supported_operations: Self::shipped_operations(),
        };
        self.call("Hello", &json(&request))
    }

    pub fn hello(&self) -> KWinReply {
        self.hello_as(PROTOCOL_VERSION, SCRIPT_PLUGIN_ID)
    }

    /// A `Hello` announcing exactly `operations`; returns the epoch it opened.
    pub fn hello_announcing(&self, operations: &[&str]) -> u64 {
        let request = HelloRequest {
            protocol_version: PROTOCOL_VERSION,
            script_plugin_id: SCRIPT_PLUGIN_ID.to_owned(),
            supported_operations: operations.iter().map(|op| (*op).to_owned()).collect(),
        };
        match self.call("Hello", &json(&request)) {
            KWinReply::HelloAck(ack) => ack.session_epoch,
            other => panic!("hello refused: {other:?}"),
        }
    }

    /// A `Hello` that must be accepted; returns the epoch it opened.
    pub fn open(&self) -> u64 {
        match self.hello() {
            KWinReply::HelloAck(ack) => ack.session_epoch,
            other => panic!("hello refused: {other:?}"),
        }
    }

    pub fn poll(&self, epoch: u64) -> KWinReply {
        self.call("Poll", &json(&PollRequest { epoch }))
    }

    pub fn push(&self, push: &KWinPush) -> KWinReply {
        self.call("Push", &json(push))
    }
}

pub fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("a frame serializes")
}

/// Plays the script's loop for `rounds` commands on the opener's connection (the daemon binds
/// a session to its opening bus peer): poll, answer with `respond`, push the response. The
/// thread returns the commands it was handed.
pub fn answer(
    script: &Script,
    epoch: u64,
    rounds: usize,
    mut respond: impl FnMut(&KWinCommand) -> KWinResponse + Send + 'static,
) -> JoinHandle<Vec<KWinCommand>> {
    let script = script.clone();
    // The daemon's own budgets bound the rounds: each command within `QUICK.command`, a snapshot
    // walk within `QUICK.snapshot_walk`. The script gives up only once the daemon would have.
    let budget = QUICK.snapshot_walk.max(
        QUICK
            .command
            .saturating_mul(u32::try_from(rounds).unwrap_or(u32::MAX)),
    );
    thread::spawn(move || {
        let start = Instant::now();
        let mut seen = Vec::new();
        while seen.len() < rounds {
            assert!(
                start.elapsed() < budget,
                "the daemon sent {} of {rounds} commands in {:?}",
                seen.len(),
                start.elapsed()
            );
            match script.poll(epoch) {
                KWinReply::Command(command) => {
                    let response = respond(&command);
                    seen.push(command);
                    let taken = script.push(&KWinPush::Response { epoch, response });
                    assert_eq!(taken, KWinReply::Accepted);
                }
                KWinReply::Idle => {}
                other => panic!("poll answered {other:?}"),
            }
        }
        seen
    })
}

pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("a positive size is a valid rectangle")
}

pub fn window(id: u64) -> KWinWindowDto {
    KWinWindowDto {
        id,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(10, 20, 640, 480)),
        client_rect: None,
        workspaces: vec![1],
        state: WindowStateDto::default(),
        title: Some(format!("window {id}")),
        app_id: Some("org.example.app".to_owned()),
        parent: tessera_backend_bridge::WireParent::None,
        output: Some(1),
        pid: None,
        min_size: None,
        max_size: None,
    }
}

pub fn page(
    epoch: u64,
    page_index: usize,
    total_pages: usize,
    windows: Vec<KWinWindowDto>,
) -> KWinSnapshotPage {
    KWinSnapshotPage {
        epoch,
        page_index,
        total_pages,
        windows,
        outputs: vec![KWinOutputDto {
            identity: None,
            id: 1,
            name: "DP-1".to_owned(),
            geometry: Some(WireRect::new(0, 0, 1920, 1080)),
            work_area: Some(WireRect::new(0, 32, 1920, 1048)),
            scale: Some(WireScale(1.0)),
            primary: true,
        }],
        active_workspace: 1,
        workspaces_count: 3,
        workspace_keys: Vec::new(),
        focused_window: Some(1001),
        pointer: Some(WirePoint { x: 1500, y: 300 }),
    }
}
