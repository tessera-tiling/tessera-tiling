// SPDX-License-Identifier: GPL-3.0-or-later
//! The logging contract: target per backend, mandatory span fields, level policy.

use std::io::Write;
use std::sync::{Arc, Mutex};

use tessera_backend::operation::{OperationId, TraceStage};
use tessera_backend::registry::BackendSlug;
use tessera_backend::trace::{self, backend_span, log_event_detail, log_lost_integration};

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("sink").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn captured(emit: impl FnOnce()) -> String {
    let sink = Sink::default();
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::NEW)
        .finish();
    tracing::subscriber::with_default(subscriber, emit);
    String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8")
}

#[test]
fn an_operation_span_carries_operation_id_epoch_and_stage() {
    let slug = BackendSlug::new("kwin_wayland");
    let out = captured(|| {
        let _entered = backend_span(slug, OperationId(7), 3, TraceStage::Reread).entered();
    });
    for field in ["operation_id=7", "epoch=3", "stage=reread"] {
        assert!(out.contains(field), "missing `{field}` in {out}");
    }
    assert!(out.contains("tessera::backend::kwin_wayland"), "{out}");
}

#[test]
fn every_helper_logs_under_the_backend_target_and_policy_level() {
    for slug in ["xfwm4", "kwin_wayland", "gnome_wayland", "macos", "windows"] {
        assert_eq!(
            trace::target(BackendSlug::new(slug)),
            format!("tessera::backend::{slug}")
        );
    }
    let slug = BackendSlug::new("macos");
    let out = captured(|| {
        log_lost_integration(slug, &"hook lost");
        log_event_detail(slug, &"one event");
    });
    assert!(
        out.contains("WARN tessera::backend::macos: hook lost"),
        "{out}"
    );
    assert!(
        out.contains("DEBUG tessera::backend::macos: one event"),
        "{out}"
    );
    assert_eq!(trace::target(BackendSlug::new("other")), trace::TARGET);
}
