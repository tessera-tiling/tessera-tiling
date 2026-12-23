// SPDX-License-Identifier: Elastic-2.0
//! Shared wire harness: raw JSON-RPC lines over an in-memory duplex.
#![allow(dead_code, reason = "each test binary uses a different subset")]

mod sample_arguments;
pub use sample_arguments::sample_arguments;

use std::collections::BTreeSet;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tessera_control::{Request, Response};
use tessera_core::mcp::Mode;
use tessera_mcp::PROTOCOL_VERSION;
use tessera_mcp::policy::Policy;
use tessera_mcp::port::{ControlPort, SessionChangeTopic};
use tessera_mcp::server::{TesseraServer, Timeouts, serve};
use tessera_mcp::tools::ToolSpec;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::broadcast;

/// A policy in `mode` whose allow-list is exactly `names`.
pub fn only(mode: Mode, names: &[&str]) -> Policy {
    Policy {
        mode,
        allow: Some(
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<BTreeSet<_>>(),
        ),
    }
}

/// Parks the one call it gets until the test releases `response`, and signals
/// `entered` when the call arrives.
pub struct DeferredPort {
    pub response: Mutex<Option<tokio::sync::oneshot::Receiver<Response>>>,
    pub entered: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
}

impl ControlPort for DeferredPort {
    fn call(
        &self,
        _tool: Option<&'static ToolSpec>,
        _request: Request,
        _deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        self.entered
            .lock()
            .unwrap()
            .take()
            .unwrap()
            .send(())
            .unwrap();
        let receiver = self.response.lock().unwrap().take().unwrap();
        Box::pin(async move { receiver.await.unwrap() })
    }
}

/// Answers every request with `Unavailable` and records what was asked, and
/// the tool name the server passed with it.
#[derive(Default)]
pub struct FakePort {
    pub requests: Mutex<Vec<Request>>,
    pub tools: Mutex<Vec<Option<&'static str>>>,
    pub reply: Mutex<Option<Response>>,
}

impl FakePort {
    pub fn replying(response: Response) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::default(),
            tools: Mutex::default(),
            reply: Mutex::new(Some(response)),
        })
    }
}

impl ControlPort for FakePort {
    fn call(
        &self,
        tool: Option<&'static ToolSpec>,
        request: Request,
        _deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        self.tools.lock().unwrap().push(tool.map(|spec| spec.name));
        self.requests.lock().unwrap().push(request);
        let reply = self
            .reply
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(Response::Unavailable);
        Box::pin(async move { reply })
    }
}

/// A port that tells of the changes the test sends.
pub struct EventPort {
    events: broadcast::Sender<SessionChangeTopic>,
}

impl EventPort {
    pub fn new() -> (Arc<Self>, broadcast::Sender<SessionChangeTopic>) {
        let (events, _) = broadcast::channel(16);
        let sender = events.clone();
        (Arc::new(Self { events }), sender)
    }
}

impl ControlPort for EventPort {
    fn call(
        &self,
        _tool: Option<&'static ToolSpec>,
        _request: Request,
        _deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        Box::pin(async { Response::Unavailable })
    }

    fn subscribe_events(&self) -> Option<broadcast::Receiver<SessionChangeTopic>> {
        Some(self.events.subscribe())
    }
}

pub struct Wire {
    pub tx: DuplexStream,
    pub rx: BufReader<DuplexStream>,
    pub task: tokio::task::JoinHandle<()>,
}

pub fn start(server: TesseraServer) -> Wire {
    start_with(server, Timeouts::default())
}

pub fn start_with(server: TesseraServer, timeouts: Timeouts) -> Wire {
    let (client_tx, server_rx) = tokio::io::duplex(64 * 1024);
    let (server_tx, client_rx) = tokio::io::duplex(64 * 1024);
    let task = tokio::spawn(async move {
        let _ = serve(server, server_rx, server_tx, timeouts).await;
    });
    Wire {
        tx: client_tx,
        rx: BufReader::new(client_rx),
        task,
    }
}

impl Wire {
    pub async fn send(&mut self, message: Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.tx.write_all(line.as_bytes()).await.unwrap();
    }

    /// The next message is the notice that the list of tools changed.
    pub async fn expect_tools_changed(&mut self) {
        let notice = self.recv().await;
        assert_eq!(
            notice["method"], "notifications/tools/list_changed",
            "{notice}"
        );
    }

    pub async fn recv(&mut self) -> Value {
        let mut line = String::new();
        tokio::time::timeout(Duration::from_secs(5), self.rx.read_line(&mut line))
            .await
            .expect("server answered in time")
            .unwrap();
        serde_json::from_str(&line).expect("one JSON document per line")
    }

    pub async fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        self.recv().await
    }

    /// Legacy `initialize` handshake so later calls are accepted.
    pub async fn handshake(&mut self) {
        self.call(
            0,
            "initialize",
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
    }
}
