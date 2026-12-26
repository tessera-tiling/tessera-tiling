// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// The audit event every call leaves behind.
//
// Its own test binary on purpose: `tracing` caches per-callsite interest
// process-wide, so a sibling test that emits the event with no subscriber
// installed can silence it here.

use std::io;
use std::sync::{Arc, Mutex};

use common::{FakePort, start};
use serde_json::json;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::TesseraServer;
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test]
async fn audit_event_has_ids_but_no_arguments_or_titles() {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .with_target(true)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::control())
        .with_peer_pid(Some(4242));
    let mut wire = start(server);
    wire.handshake().await;
    // The poisoned value is an argument; it must not reach the log.
    wire.call(
        1,
        "tools/call",
        json!({"name": "select_layout", "arguments": {"layout": "private-window-title"}}),
    )
    .await;
    wire.call(
        2,
        "resources/read",
        json!({"uri": "tessera://session/state"}),
    )
    .await;

    wire.call(
        3,
        "tools/call",
        json!({"name":"private-secret","arguments":{}}),
    )
    .await;
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = log
        .lines()
        .filter(|l| l.contains("tessera::mcp::audit"))
        .collect();
    assert_eq!(lines.len(), 3, "{log}");
    assert!(lines[0].contains("tool=select_layout"), "{}", lines[0]);
    assert!(lines[0].contains("outcome=rejected"), "{}", lines[0]);
    assert!(lines[0].contains("pid=4242"), "{}", lines[0]);
    assert!(lines[0].contains("duration_ms="), "{}", lines[0]);
    assert!(
        lines[1].contains("resource=tessera://session/state"),
        "{}",
        lines[1]
    );
    assert!(!log.contains("private-window-title"));
    assert!(!log.contains("private-secret"));
}
