// SPDX-License-Identifier: GPL-3.0-or-later
//! Serializes geometry
//! operations the production controller dispatches into the NDJSON trail and
//! the latency CSV the real-session harness validates.
//!
//! Opt-in: nothing here runs unless the session enabled it. Every timestamp is
//! stamped through the clock the caller hands in, relative to the instant the
//! trace was enabled.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use tessera_backend::operation::TraceInstant;

use super::frame_conciliation::trace::Geo;
use tessera_backend::operation::{DiagnosticCode, OperationId};
use tessera_backend::timing::DEFAULT_CONFIRMATION_TIMEOUT;
use tessera_backend::{GeometryOutcome, GeometryStatus};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_i18n::Localizer;

const LOG_OPERATION_TRACE_NDJSON_WRITE_FAILED: &str =
    "log-warning-operation-trace-ndjson-write-failed";
const LOG_OPERATION_TRACE_CSV_WRITE_FAILED: &str = "log-warning-operation-trace-csv-write-failed";

/// Stable field names and tokens in the operation-trace wire formats.
pub mod schema {
    /// NDJSON key naming correlated operation.
    pub const OP_ID: &str = "op_id";
    /// NDJSON key naming window.
    pub const WINDOW: &str = "window";
    /// NDJSON key naming stage.
    pub const STAGE: &str = "stage";
    /// NDJSON key naming monotonic timestamp, in microseconds.
    pub const TS_US: &str = "ts_us";
    /// NDJSON key naming operation state.
    pub const STATE: &str = "state";
    /// NDJSON key naming diagnostic.
    pub const DIAGNOSTIC: &str = "diagnostic";
    /// NDJSON key naming requested frame.
    pub const REQUESTED: &str = "requested";
    /// NDJSON key naming effective frame.
    pub const EFFECTIVE: &str = "effective";
    /// NDJSON key naming deadline timestamp.
    pub const DEADLINE_MS: &str = "deadline_ms";
    /// Stage token for dispatch.
    pub const SENT: &str = "sent";
    /// Stage token for backend reread.
    pub const REREAD: &str = "reread";
    /// Stage token for backend event.
    pub const EVENT: &str = "event";
    /// Stage token for operation closure.
    pub const FINAL: &str = "final";
    /// State token for an open operation.
    pub const PENDING: &str = "pending";
    /// State token for completed operation.
    pub const APPLIED: &str = "applied";
    /// State token for incomplete operation.
    pub const PARTIAL: &str = "partial";
    /// CSV column containing event timestamp.
    pub const CSV_EVENT_MS: usize = 4;
    /// CSV column containing operation state.
    pub const CSV_STATE: usize = 7;
    /// CSV column containing diagnostic.
    pub const CSV_DIAGNOSTIC: usize = 8;
}

/// Header for `latency-metrics.csv`.
pub const CSV_HEADER: &str =
    "op_id,window,issued_ms,reread_ms,event_ms,final_ms,deadline_ms,state,diagnostic\n";

/// One dispatched operation that has no final state yet.
struct Open {
    id: OperationId,
    window: WindowId,
    requested: Rect,
    issued: TraceInstant,
    deadline: TraceInstant,
    reread: Option<TraceInstant>,
    event: Option<TraceInstant>,
}

pub(super) struct TraceFiles {
    origin: TraceInstant,
    /// Prefix of every `op_id`: `OperationId` restarts per process, the
    /// trail names one run.
    run: String,
    ndjson: File,
    csv: File,
    open: Vec<Open>,
    localizer: Localizer,
}

impl TraceFiles {
    /// Creates `trace-<name>.ndjson` and `latency-metrics.csv` under `dir`.
    pub(super) fn create(
        dir: &Path,
        name: &str,
        origin: TraceInstant,
        locale: &str,
    ) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let ndjson = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(format!("trace-{name}.ndjson")))?;
        let csv_path = dir.join("latency-metrics.csv");
        let fresh = !csv_path.exists();
        let mut csv = OpenOptions::new()
            .create(true)
            .append(true)
            .open(csv_path)?;
        if fresh {
            csv.write_all(CSV_HEADER.as_bytes())?;
        }
        Ok(Self {
            origin,
            run: name.to_owned(),
            ndjson,
            csv,
            open: Vec::new(),
            localizer: Localizer::with_locale(locale),
        })
    }

    pub(super) fn open_ids(&self) -> Vec<OperationId> {
        self.open.iter().map(|operation| operation.id).collect()
    }

    fn us(&self, at: TraceInstant) -> u128 {
        at.saturating_duration_since(self.origin).as_micros()
    }

    fn ms(&self, at: TraceInstant) -> u128 {
        at.saturating_duration_since(self.origin).as_millis()
    }

    fn line(
        &mut self,
        operation: &Open,
        stage: &str,
        at: TraceInstant,
        state: &str,
        diagnostic: Option<DiagnosticCode>,
        effective: Option<Rect>,
    ) {
        let diagnostic = diagnostic.map_or_else(|| "null".to_owned(), |code| format!("\"{code}\""));
        let effective = effective.map_or_else(|| "null".to_owned(), |r| format!("\"{}\"", Geo(r)));
        let row = format!(
            "{{\"{}\":\"{}\",\"{}\":{},\"{}\":\"{stage}\",\"{}\":{},\"{}\":\"{state}\",\"{}\":{diagnostic},\"{}\":\"{}\",\"{}\":{effective},\"{}\":{}}}\n",
            schema::OP_ID,
            format_args!("{}-{}", self.run, operation.id),
            schema::WINDOW,
            operation.window.raw(),
            schema::STAGE,
            schema::TS_US,
            self.us(at),
            schema::STATE,
            schema::DIAGNOSTIC,
            schema::REQUESTED,
            Geo(operation.requested),
            schema::EFFECTIVE,
            schema::DEADLINE_MS,
            self.ms(operation.deadline),
        );
        if let Err(error) = self.ndjson.write_all(row.as_bytes()) {
            tracing::warn!(%error, "{}", self.localizer.text(LOG_OPERATION_TRACE_NDJSON_WRITE_FAILED));
        }
    }

    pub(super) fn sent(
        &mut self,
        id: OperationId,
        window: WindowId,
        requested: Rect,
        at: TraceInstant,
    ) {
        let operation = Open {
            id,
            window,
            requested,
            issued: at,
            deadline: at + DEFAULT_CONFIRMATION_TIMEOUT,
            reread: None,
            event: None,
        };
        self.line(&operation, schema::SENT, at, schema::PENDING, None, None);
        self.open.push(operation);
    }

    /// The re-read frame of an answer; the operation stays open.
    pub(super) fn reread(&mut self, id: OperationId, effective: Rect, at: TraceInstant) {
        if let Some(index) = self
            .open
            .iter()
            .position(|op| op.id == id && op.reread.is_none())
        {
            let mut operation = self.open.remove(index);
            operation.reread = Some(at);
            self.line(
                &operation,
                schema::REREAD,
                at,
                schema::PENDING,
                None,
                Some(effective),
            );
            self.open.insert(index, operation);
        }
    }

    pub(super) fn event(&mut self, id: OperationId, outcome: &GeometryOutcome, at: TraceInstant) {
        if let Some(index) = self.open.iter().position(|op| op.id == id) {
            let mut operation = self.open.remove(index);
            operation.event = Some(at);
            self.line(
                &operation,
                schema::EVENT,
                at,
                schema::PENDING,
                None,
                Some(outcome.effective),
            );
            self.open.insert(index, operation);
        }
    }

    /// Closes the operation on the answer the window manager gave.
    pub(super) fn finalized(
        &mut self,
        id: OperationId,
        outcome: &GeometryOutcome,
        at: TraceInstant,
    ) {
        let Some(index) = self.open.iter().position(|op| op.id == id) else {
            return;
        };
        let operation = self.open.remove(index);
        let (state, diagnostic) = if at >= operation.deadline {
            (schema::PARTIAL, Some(DiagnosticCode::ConfirmationTimeout))
        } else if outcome.status == GeometryStatus::Applied {
            (schema::APPLIED, None)
        } else {
            (schema::PARTIAL, Some(DiagnosticCode::IncompleteObservation))
        };
        self.close(operation, at, state, diagnostic, Some(outcome.effective));
    }

    /// A newer request for the window, or the window's disappearance, ended
    /// the operation before any answer.
    pub(super) fn ended(&mut self, id: OperationId, diagnostic: DiagnosticCode, at: TraceInstant) {
        if let Some(index) = self.open.iter().position(|op| op.id == id) {
            let operation = self.open.remove(index);
            self.close(operation, at, schema::PARTIAL, Some(diagnostic), None);
        }
    }

    /// Closes every operation whose deadline the clock has reached: partial
    /// `confirmation-timeout`, never `Denied`, never retried.
    pub(super) fn expire(&mut self, now: TraceInstant) {
        let (due, still_open): (Vec<_>, Vec<_>) = std::mem::take(&mut self.open)
            .into_iter()
            .partition(|operation| now >= operation.deadline);
        self.open = still_open;
        for operation in due {
            self.close(
                operation,
                now,
                schema::PARTIAL,
                Some(DiagnosticCode::ConfirmationTimeout),
                None,
            );
        }
    }

    fn close(
        &mut self,
        operation: Open,
        at: TraceInstant,
        state: &str,
        diagnostic: Option<DiagnosticCode>,
        effective: Option<Rect>,
    ) {
        self.line(&operation, schema::FINAL, at, state, diagnostic, effective);
        let row = format!(
            "{},{},{},{},{},{},{},{state},{}\n",
            format_args!("{}-{}", self.run, operation.id),
            operation.window.raw(),
            self.ms(operation.issued),
            operation
                .reread
                .map_or_else(String::new, |at| self.ms(at).to_string()),
            operation
                .event
                .map_or_else(String::new, |at| self.ms(at).to_string()),
            self.ms(at),
            self.ms(operation.deadline),
            diagnostic.map_or_else(String::new, |code| code.to_string()),
        );
        if let Err(error) = self.csv.write_all(row.as_bytes()) {
            tracing::warn!(%error, "{}", self.localizer.text(LOG_OPERATION_TRACE_CSV_WRITE_FAILED));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tessera_backend::operation::Clock;
    use tessera_backend_test_support::FakeClock;

    const CONFIRMATION_MS: u128 = DEFAULT_CONFIRMATION_TIMEOUT.as_millis();

    fn rect(x: i32, w: u32) -> Rect {
        Rect::new(x, 0, w, 100).unwrap()
    }

    fn files(dir: &Path) -> (String, String) {
        (
            std::fs::read_to_string(dir.join("trace-t.ndjson")).unwrap(),
            std::fs::read_to_string(dir.join("latency-metrics.csv")).unwrap(),
        )
    }

    #[test]
    fn a_reread_before_the_answer_fills_the_reread_column() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let mut trace = TraceFiles::create(dir.path(), "t", clock.trace_now(), "en").unwrap();
        let window = WindowId::new(7);
        let target = rect(0, 800);
        trace.sent(OperationId(1), window, target, clock.trace_now());
        clock.advance(Duration::from_millis(30));
        trace.reread(OperationId(1), target, clock.trace_now());
        clock.advance(Duration::from_millis(10));
        let outcome = GeometryOutcome::new(window, target, target, GeometryStatus::Applied);
        trace.event(OperationId(1), &outcome, clock.trace_now());
        clock.advance(Duration::from_millis(10));
        trace.finalized(OperationId(1), &outcome, clock.trace_now());
        let (ndjson, csv) = files(dir.path());
        let stages: Vec<_> = ndjson
            .lines()
            .map(|line| {
                line.split("\"stage\":\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
            })
            .collect();
        assert_eq!(stages, ["sent", "reread", "event", "final"]);
        assert!(ndjson.contains(
            "\"stage\":\"reread\",\"ts_us\":30000,\"state\":\"pending\",\"diagnostic\":null,\"requested\":\"800x100+0+0\",\"effective\":\"800x100+0+0\""
        ));
        assert_eq!(
            csv,
            format!("{CSV_HEADER}t-op-1,7,0,30,40,50,{CONFIRMATION_MS},applied,\n")
        );
    }

    #[test]
    fn an_applied_snapshot_closes_before_the_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let mut trace = TraceFiles::create(dir.path(), "t", clock.trace_now(), "en").unwrap();
        let window = WindowId::new(7);
        let target = rect(0, 800);
        trace.sent(OperationId(1), window, target, clock.trace_now());
        clock.advance(Duration::from_millis(40));
        let outcome = GeometryOutcome::new(window, target, target, GeometryStatus::Applied);
        trace.event(OperationId(1), &outcome, clock.trace_now());
        clock.advance(Duration::from_millis(10));
        trace.finalized(OperationId(1), &outcome, clock.trace_now());
        let (ndjson, csv) = files(dir.path());
        assert_eq!(ndjson.lines().count(), 3);
        assert!(
            ndjson
                .lines()
                .next()
                .unwrap()
                .contains("\"stage\":\"sent\",\"ts_us\":0,\"state\":\"pending\"")
        );
        assert!(ndjson.contains("\"requested\":\"800x100+0+0\""));
        assert!(ndjson.lines().last().unwrap().contains(
            "\"stage\":\"final\",\"ts_us\":50000,\"state\":\"applied\",\"diagnostic\":null"
        ));
        assert_eq!(
            csv,
            format!("{CSV_HEADER}t-op-1,7,0,,40,50,{CONFIRMATION_MS},applied,\n")
        );
    }

    #[test]
    fn an_unanswered_operation_times_out_by_moving_the_clock() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let mut trace = TraceFiles::create(dir.path(), "t", clock.trace_now(), "en").unwrap();
        trace.sent(
            OperationId(1),
            WindowId::new(7),
            rect(0, 800),
            clock.trace_now(),
        );
        clock.advance(DEFAULT_CONFIRMATION_TIMEOUT - Duration::from_nanos(1));
        trace.expire(clock.trace_now());
        assert_eq!(trace.open.len(), 1);
        clock.advance(Duration::from_nanos(1));
        trace.expire(clock.trace_now());
        assert!(trace.open.is_empty());
        let (_, csv) = files(dir.path());
        assert_eq!(
            csv,
            format!(
                "{CSV_HEADER}t-op-1,7,0,,,{CONFIRMATION_MS},{CONFIRMATION_MS},partial,confirmation-timeout\n"
            )
        );
    }

    #[test]
    fn a_mismatched_or_superseded_operation_is_partial_never_denied() {
        let dir = tempfile::tempdir().unwrap();
        let clock = FakeClock::new();
        let mut trace = TraceFiles::create(dir.path(), "t", clock.trace_now(), "en").unwrap();
        let window = WindowId::new(7);
        trace.sent(OperationId(1), window, rect(0, 800), clock.trace_now());
        trace.ended(
            OperationId(1),
            DiagnosticCode::Superseded,
            clock.trace_now(),
        );
        trace.sent(OperationId(2), window, rect(0, 800), clock.trace_now());
        let clamped =
            GeometryOutcome::new(window, rect(0, 800), rect(0, 700), GeometryStatus::Clamped);
        trace.finalized(OperationId(2), &clamped, clock.trace_now());
        let (ndjson, csv) = files(dir.path());
        assert!(csv.contains(&format!(
            "t-op-1,7,0,,,0,{CONFIRMATION_MS},partial,superseded\n"
        )));
        assert!(csv.contains(&format!(
            "t-op-2,7,0,,,0,{CONFIRMATION_MS},partial,incomplete-observation\n"
        )));
        assert!(ndjson.contains("\"effective\":\"700x100+0+0\""));
        assert!(!ndjson.contains("denied"));
    }
}
