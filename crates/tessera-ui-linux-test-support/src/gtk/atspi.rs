// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads this process's AT-SPI tree over the accessibility bus, the way a screen reader does.
//!
//! The probe needs the registry that `the all live session|gate` starts on its private
//! bus and announces with `TESSERA_ATSPI=1`. Without that variable [`registry_or_unrun`]
//! prints `UNRUN` (picked up by the gate summary) and the test returns; with it, a missing
//! registry, application or tree is a failure, never an empty pass.
use tessera_ui_test_support::test_support::test_env;

use std::sync::mpsc;
use std::time::Duration;

use zbus::OwnedObjectPath;
use zbus::{Connection, Proxy, connection};

/// `AtspiStateType` bits the probe asserts (`atspi-constants.h`).
pub const STATE_CHECKED: u32 = 4;
pub const STATE_FOCUSABLE: u32 = 11;
pub const STATE_SENSITIVE: u32 = 24;
pub const STATE_SHOWING: u32 = 25;

/// `AtspiRelationType` values the probe asserts (`atspi-constants.h`).
pub const RELATION_CONTROLLER_FOR: u32 = 3;
pub const RELATION_DESCRIBED_BY: u32 = 18;

/// One accessible as the registry reports it.
#[derive(Debug, Clone)]
pub struct Node {
    pub role: String,
    pub name: String,
    pub description: String,
    /// The Text interface's content, read only for a nameless node; empty otherwise. GTK 4.18 gives
    /// a Status label no name (ARIA gives that role no name from content), so a reader takes its
    /// text from here; GTK 4.20+ exposes the label's text as its name.
    pub text: String,
    /// Relation kind and the `(role, name)` of each target.
    pub relations: Vec<(u32, Vec<(String, String)>)>,
    states: u64,
    pub children: Vec<Node>,
}

impl Node {
    /// The raw AT-SPI state set, for failure messages.
    pub fn states(&self) -> u64 {
        self.states
    }

    pub fn has(&self, state: u32) -> bool {
        self.states >> state & 1 == 1
    }

    /// The `(role, name)` of every target of the given relation kind.
    pub fn related(&self, kind: u32) -> Vec<&(String, String)> {
        self.relations
            .iter()
            .filter(|(k, _)| *k == kind)
            .flat_map(|(_, targets)| targets)
            .collect()
    }

    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Node)) {
        visit(self);
        for child in &self.children {
            child.walk(visit);
        }
    }

    /// Every descendant (and this node) with the given AT-SPI role name.
    pub fn with_role<'a>(&'a self, role: &str) -> Vec<&'a Node> {
        let mut found = Vec::new();
        self.walk(&mut |n| {
            if n.role == role {
                found.push(n);
            }
        });
        found
    }
}

/// The Text interface's content of one accessible; empty when it has none.
async fn text_of(conn: &Connection, dest: &str, path: &str) -> String {
    async fn get(conn: &Connection, dest: &str, path: &str) -> zbus::Result<String> {
        let text = proxy(conn, dest, path, "org.a11y.atspi.Text").await?;
        let count: i32 = text.get_property("CharacterCount").await?;
        text.call("GetText", &(0i32, count)).await
    }
    get(conn, dest, path).await.unwrap_or_default()
}

/// Whether the harness announced a live registry; prints `UNRUN` and returns false otherwise.
pub fn registry_or_unrun(test: &str) -> bool {
    if std::env::var_os("TESSERA_ATSPI").is_some_and(|v| v == "1") {
        return true;
    }
    test_env::unrun(
        test,
        "atspi",
        "needs the AT-SPI registry of the all live session|gate (TESSERA_ATSPI=1 unset)",
    );
    false
}

async fn proxy(
    conn: &Connection,
    dest: &str,
    path: &str,
    iface: &str,
) -> zbus::Result<Proxy<'static>> {
    Proxy::new(conn, dest.to_owned(), path.to_owned(), iface.to_owned()).await
}

async fn children(
    conn: &Connection,
    dest: &str,
    path: &str,
) -> zbus::Result<Vec<(String, OwnedObjectPath)>> {
    proxy(conn, dest, path, "org.a11y.atspi.Accessible")
        .await?
        .call("GetChildren", &())
        .await
}

async fn read(conn: &Connection, dest: &str, path: &str, depth: usize) -> zbus::Result<Node> {
    let accessible = proxy(conn, dest, path, "org.a11y.atspi.Accessible").await?;
    let role: String = accessible.call("GetRoleName", &()).await?;
    let name: String = accessible.get_property("Name").await?;
    let description: String = accessible.get_property("Description").await?;
    let raw: Vec<(u32, Vec<(String, OwnedObjectPath)>)> =
        accessible.call("GetRelationSet", &()).await?;
    let mut relations = Vec::new();
    for (kind, targets) in raw {
        let mut named = Vec::new();
        for (bus, target) in targets {
            let target_path = target.as_str();
            let target = proxy(conn, &bus, target_path, "org.a11y.atspi.Accessible").await?;
            let mut name: String = target.get_property("Name").await?;
            if name.is_empty() {
                name = text_of(conn, &bus, target_path).await;
            }
            named.push((target.call("GetRoleName", &()).await?, name));
        }
        relations.push((kind, named));
    }
    let text = if name.is_empty() {
        text_of(conn, dest, path).await
    } else {
        String::new()
    };
    let words: Vec<u32> = accessible.call("GetState", &()).await?;
    let states = words
        .iter()
        .take(2)
        .enumerate()
        .fold(0u64, |acc, (i, w)| acc | u64::from(*w) << (32 * i));
    let mut kids = Vec::new();
    if depth > 0 {
        for (bus, kid) in children(conn, dest, path).await? {
            // A child that vanished while we read (defunct) is not part of the tree.
            if let Ok(node) = Box::pin(read(conn, &bus, kid.as_str(), depth - 1)).await {
                kids.push(node);
            }
        }
    }
    Ok(Node {
        role,
        name,
        description,
        text,
        relations,
        states,
        children: kids,
    })
}

/// The application's tree from the registry, or the reason it could not be read.
fn fetch(pid: u32) -> zbus::Result<Node> {
    zbus::block_on(async {
        let session = Connection::session().await?;
        let address: String = proxy(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")
            .await?
            .call("GetAddress", &())
            .await?;
        let bus = connection::Builder::address(address.as_str())
            .build()
            .await?;
        let dbus = proxy(
            &bus,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await?;
        let root = "/org/a11y/atspi/accessible/root";
        for (name, path) in children(&bus, "org.a11y.atspi.Registry", root).await? {
            let owner: u32 = dbus
                .call("GetConnectionUnixProcessID", &(name.as_str(),))
                .await?;
            if owner == pid {
                return read(&bus, &name, path.as_str(), 40).await;
            }
        }
        Err(zbus::Error::Failure(format!(
            "process {pid} is not registered with the AT-SPI registry"
        )))
    })
}

/// Reads this process's tree while `pump` keeps the GTK main loop answering the accessibility
/// requests (the client blocks, so it runs on its own thread). Retries until `accept` holds or
/// `timeout` passes; the last error or the rejected tree is the failure.
pub fn tree_when(
    timeout: Duration,
    mut pump: impl FnMut(),
    accept: impl Fn(&Node) -> bool,
) -> Result<Node, String> {
    let pid = std::process::id();
    let (tx, rx) = mpsc::channel();
    let deadline = std::time::Instant::now() + timeout;
    let mut last = String::from("never read");
    while std::time::Instant::now() < deadline {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(pid).map_err(|e| e.to_string()));
        });
        let result = loop {
            pump();
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(r) => break r,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err("reader thread died".into()),
            }
        };
        match result {
            Ok(tree) if accept(&tree) => return Ok(tree),
            Ok(_) => last = "tree read, but it lacks the expected controls".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The text and priority of every `Object:Announcement` event the process emits through
/// `gtk_accessible_announce`, the only way GTK asks a screen reader to speak a text on its own.
#[derive(Clone)]
pub struct Announcements(std::sync::Arc<std::sync::Mutex<Vec<(String, i32)>>>);

impl Announcements {
    /// Subscribes on the accessibility bus and walks the tree once, the way a screen reader
    /// does on start: GTK realizes the AT-SPI context of a widget, and with it the connection
    /// `gtk_accessible_announce` emits on, only when a client reads the tree. Call it after
    /// presenting the window and before the action that announces. Production announces
    /// without that walk; [`Self::subscribe`] is for the tests that prove it.
    pub fn listen() -> Self {
        let announcements = Self::subscribe();
        tree_when(Duration::from_secs(10), super::settle, |_| true)
            .expect("the AT reads the tree, which realizes the contexts");
        announcements
    }

    /// Subscribes on the accessibility bus and reads nothing: no widget is realized by
    /// the listener, so an announcement reaches the bus only if production sends it from a
    /// context GTK has realized by itself.
    pub fn subscribe() -> Self {
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (ready, installed) = mpsc::channel();
        let sink = std::sync::Arc::clone(&log);
        std::thread::spawn(move || {
            zbus::block_on(async move {
                async fn subscribe() -> zbus::Result<zbus::MessageStream> {
                    let session = Connection::session().await?;
                    let address: String =
                        proxy(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")
                            .await?
                            .call("GetAddress", &())
                            .await?;
                    let bus = connection::Builder::address(address.as_str())
                        .build()
                        .await?;
                    proxy(
                        &bus,
                        "org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                    )
                    .await?
                    .call::<_, _, ()>(
                        "AddMatch",
                        &("type='signal',interface='org.a11y.atspi.Event.Object',member='Announcement'",),
                    )
                    .await?;
                    Ok(zbus::MessageStream::from(&bus))
                }
                let mut messages = match subscribe().await {
                    Ok(messages) => {
                        let _ = ready.send(Ok(()));
                        messages
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error.to_string()));
                        return;
                    }
                };
                while let Some(Ok(message)) = std::future::poll_fn(|cx| {
                    zbus::export::futures_core::Stream::poll_next(
                        std::pin::Pin::new(&mut messages),
                        cx,
                    )
                })
                .await
                {
                    // The body is `(siiva{sv})`: detail, priority, 0, the text as a variant.
                    let Ok((_, priority, _, text, _)) = message.body().deserialize::<(
                        String,
                        i32,
                        i32,
                        zbus::OwnedVariant,
                        std::collections::HashMap<String, zbus::OwnedVariant>,
                    )>() else {
                        continue;
                    };
                    if let Ok(text) = String::try_from(text) {
                        sink.lock().unwrap().push((text, priority));
                    }
                }
            });
        });
        installed
            .recv_timeout(Duration::from_secs(10))
            .expect("the announcement listener starts")
            .expect("the announcement listener subscribes on the accessibility bus");
        Self(log)
    }

    /// Forgets what was announced so far.
    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    /// Everything announced since the last [`Self::clear`].
    pub fn all(&self) -> Vec<(String, i32)> {
        self.0.lock().unwrap().clone()
    }

    /// Pumps the main loop until `text` is announced; whether it was.
    pub fn wait_for(&self, text: &str) -> bool {
        super::wait_until(|| self.all().iter().any(|(spoken, _)| spoken == text))
    }
}

mod assertions;
pub use assertions::*;
