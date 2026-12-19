// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera debug` shows the conciliator's orders as the daemon reports them.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

use serde_json::{Value, json};
use tessera_app::cli::debug_cli::{append_conciliator, read_conciliator};
use tessera_control::{
    ReconciliationOrder, ReconciliationOrderKind, ReconciliationResponse, ReconciliationWait,
};

/// A daemon that answers `read_reconciliation` on the control socket with one
/// pending iconify order (running, 1 attempt, 420 ms left), inside the
/// envelope the control port adds to every answer.
fn fake_daemon(listener: UnixListener) {
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut out = stream.try_clone().unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        let request: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["op"], "read_reconciliation");
        let mut answer = serde_json::to_value(ReconciliationResponse {
            divergences: Vec::new(),
            explained: Vec::new(),
            pending: vec![2],
            orders: vec![ReconciliationOrder {
                window: 2,
                order: ReconciliationOrderKind::Iconify,
                frame: None,
                workspace: None,
                generation: 1,
                attempts: 1,
                wait: ReconciliationWait::Running,
                due_in_ms: Some(420),
                outcome: None,
                given_up: false,
                slow: false,
            }],
            resync_required: false,
        })
        .unwrap();
        answer["ok"] = json!(false);
        answer["pid"] = json!(7);
        writeln!(out, "{answer}").unwrap();
    });
}

#[test]
fn debug_lists_a_pending_order_with_deadline_attempts_and_wait() {
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(UnixListener::bind(dir.path().join("tessera-control.sock")).unwrap());

    let view = read_conciliator(dir.path()).expect("the daemon answers");
    let text = append_conciliator("dump".into(), Some(&view), false);

    assert!(
        text.contains("window 2 iconify wait=running due-in-ms=420 attempts=1"),
        "{text}"
    );
    assert!(text.contains("pending: 1"), "{text}");
    let json: Value =
        serde_json::from_str(&append_conciliator("{}".into(), Some(&view), true)).unwrap();
    assert_eq!(json["conciliator"]["orders"][0]["wait"], "running");
    assert!(json["conciliator"]["orders"][0]["frame"].is_null());
    assert!(json["conciliator"]["orders"][0]["workspace"].is_null());
    assert!(json["conciliator"]["orders"][0]["outcome"].is_null());
    assert_eq!(json["conciliator"].get("ok"), None);
    assert_eq!(json["conciliator"].get("pid"), None);
}

#[test]
fn debug_says_so_when_no_daemon_runs() {
    let dir = tempfile::tempdir().unwrap();
    assert!(read_conciliator(dir.path()).is_none());
    assert!(append_conciliator("dump".into(), None, false).ends_with("conciliator: unavailable"));
}
