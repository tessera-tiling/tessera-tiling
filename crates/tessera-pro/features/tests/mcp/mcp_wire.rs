// SPDX-License-Identifier: Elastic-2.0
//! The MCP listener and the JSON-RPC lines a client speaks to it over the real local socket,
//! display-free: no GTK, no backend.

#[cfg(windows)]
use std::fs::File as UnixStream;
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;

pub fn endpoint(dir: &Path) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        ipc::socket_path(Some(dir)).unwrap()
    }
    #[cfg(windows)]
    {
        format!(
            r"\\.\pipe\tessera-test-{}-{}",
            std::process::id(),
            dir.file_name().unwrap().to_string_lossy()
        )
        .into()
    }
}
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tessera_app::platform::wake_channel;
use tessera_mcp::PROTOCOL_VERSION;
use tessera_mcp::ipc;
use tessera_mcp::policy::Policy;
use tessera_pro::mcp::listener::{LoopOptions, McpHost};

/// A listener bound under `dir` with the production defaults.
pub fn start(dir: &Path, policy: Policy) -> McpHost {
    start_with_options(dir, policy, LoopOptions::default())
}

/// A listener bound under `dir` that admits the peers of this user, with `options` injected.
pub fn start_with_options(dir: &Path, policy: Policy, options: LoopOptions) -> McpHost {
    let (waker, _wakes) = wake_channel().unwrap();
    McpHost::start_with(
        &endpoint(dir),
        policy,
        waker,
        Arc::new(ipc::verify_peer),
        options,
    )
    .unwrap()
}

/// Waits until exactly `agents` are connected to `host`, or fails after five seconds.
pub fn wait_agents(host: &McpHost, agents: usize) {
    assert!(
        host.wait_agents(agents, Duration::from_secs(5)),
        "{} agents connected, not {agents}",
        host.agents()
    );
}

/// One client connection: a JSON-RPC line out, a JSON-RPC line back.
pub struct Wire {
    pub reader: BufReader<UnixStream>,
    pub writer: UnixStream,
}

impl Wire {
    pub fn connect(dir: &Path) -> Self {
        Self::connect_with_timeout(dir, Duration::from_secs(10))
    }

    pub fn connect_with_timeout(dir: &Path, timeout: Duration) -> Self {
        #[cfg(unix)]
        return Self::over(
            UnixStream::connect(ipc::socket_path(Some(dir)).unwrap()).unwrap(),
            timeout,
        );
        #[cfg(windows)]
        {
            let until = std::time::Instant::now() + timeout;
            loop {
                match std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(endpoint(dir))
                {
                    Ok(stream) => {
                        return Self {
                            reader: BufReader::new(stream.try_clone().unwrap()),
                            writer: stream,
                        };
                    }
                    Err(e)
                        if e.raw_os_error() == Some(231) && std::time::Instant::now() < until =>
                    {
                        std::thread::yield_now()
                    }
                    Err(e) => panic!("pipe open failed: {e}"),
                }
            }
        }
    }

    /// A connection over an already connected `stream`.
    ///
    /// macOS answers EINVAL to the timeout `setsockopt` once the peer has closed the socket, as
    /// the listener does to a refused newcomer. A closed socket never blocks, so that one error
    /// needs no timeout and the caller reads the closure; every other error is real.
    #[cfg(unix)]
    pub fn over(stream: UnixStream, timeout: Duration) -> Self {
        for set in [
            stream.set_read_timeout(Some(timeout)),
            stream.set_write_timeout(Some(timeout)),
        ] {
            match set {
                Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => {}
                other => other.unwrap(),
            }
        }
        Self {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
        }
    }

    /// A connection that finished the handshake.
    pub fn established(dir: &Path) -> Self {
        let mut wire = Self::connect(dir);
        wire.handshake();
        wire
    }

    pub fn send(&mut self, value: Value) {
        writeln!(self.writer, "{value}").unwrap();
    }

    pub fn recv(&mut self) -> Value {
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line:?}"))
    }

    pub fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        self.recv()
    }

    /// Initializes the session; answers the server's reply to `initialize`.
    pub fn handshake(&mut self) -> Value {
        let reply = self.call(
            1,
            "initialize",
            json!({"protocolVersion":PROTOCOL_VERSION,"capabilities":{},
                "clientInfo":{"name":"test","version":"0"}}),
        );
        assert_eq!(reply["result"]["serverInfo"]["name"], "tessera", "{reply}");
        self.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        reply
    }

    /// The next message is the notice that the list of tools changed.
    pub fn expect_tools_changed(&mut self) {
        let notice = self.recv();
        assert_eq!(
            notice["method"], "notifications/tools/list_changed",
            "{notice}"
        );
    }

    pub fn tool_names(&mut self, id: u64) -> Vec<String> {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":"tools/list"}));
        self.recv()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    pub fn read_resource(&mut self, id: u64, uri: &str) -> Value {
        self.call(id, "resources/read", json!({"uri":uri}))
    }
}
