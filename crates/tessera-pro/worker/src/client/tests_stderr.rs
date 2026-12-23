// SPDX-License-Identifier: Elastic-2.0
//! Unit tests of the stderr reporter.

use super::stderr::*;
use super::*;
use std::io::Read;
use std::process::{Command, Stdio};

/// Runs `script` as the worker and collects what `report_worker_stderr` reports.
fn reported(script: &str) -> Vec<(String, bool)> {
    let mut child = Command::new("sh")
        .args(["-c", script])
        .stderr(Stdio::piped())
        .spawn()
        .expect("sh stands in for the sidecar");
    let stderr = child.stderr.take().expect("piped");
    let mut lines = Vec::new();
    report_worker_stderr(stderr, |text, truncated| {
        lines.push((text.to_owned(), truncated));
    });
    child.wait().expect("reap");
    lines
}

#[test]
fn control_bidi_and_separator_characters_are_dropped_from_a_reported_line() {
    assert_eq!(
        reported(
            "printf 'a\\033[2Jb\\342\\200\\250c\\342\\200\\256d\\357\\273\\277e\\n' >&2; echo after >&2"
        ),
        [("a[2Jbcde".to_owned(), false), ("after".to_owned(), false)]
    );
}

#[test]
fn a_line_beyond_the_cap_is_cut_and_the_next_line_is_still_reported() {
    let lines = reported("head -c 300000 /dev/zero | tr '\\0' x >&2; echo >&2; echo after >&2");
    assert_eq!(
        lines,
        [
            ("x".repeat(STDERR_LINE_CAP as usize), true),
            ("after".to_owned(), false)
        ]
    );
}

/// `n` bytes of `x` on stderr, no newline.
fn xs(n: usize) -> String {
    format!("head -c {n} /dev/zero | tr '\\0' x >&2")
}

#[test]
fn a_line_of_exactly_the_cap_is_whole_and_the_next_line_is_intact() {
    let cap = STDERR_LINE_CAP as usize;
    let lines = reported(&format!("{}; echo >&2; echo after >&2", xs(cap)));
    assert_eq!(
        lines,
        [("x".repeat(cap), false), ("after".to_owned(), false)]
    );
}

#[test]
fn a_line_one_byte_beyond_the_cap_is_truncated_and_the_stream_resyncs() {
    let cap = STDERR_LINE_CAP as usize;
    let lines = reported(&format!("{}; echo >&2; echo after >&2", xs(cap + 1)));
    assert_eq!(
        lines,
        [("x".repeat(cap), true), ("after".to_owned(), false)]
    );
}

#[test]
fn a_last_line_without_a_newline_is_not_truncated() {
    let cap = STDERR_LINE_CAP as usize;
    assert_eq!(
        reported("echo one >&2; printf last >&2"),
        [("one".to_owned(), false), ("last".to_owned(), false)]
    );
    // The cap reached exactly at EOF is not a cut either.
    assert_eq!(reported(&xs(cap)), [("x".repeat(cap), false)]);
}

#[test]
fn short_lines_pass_through_whole() {
    assert_eq!(
        reported("echo one >&2; echo two >&2"),
        [("one".to_owned(), false), ("two".to_owned(), false)]
    );
}

/// A stderr that serves scripted chunks and errors, in order, then EOF.
struct Scripted(std::collections::VecDeque<io::Result<Vec<u8>>>);

impl Read for Scripted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.pop_front() {
            None => Ok(0),
            Some(Err(error)) => Err(error),
            Some(Ok(mut data)) => {
                let n = data.len().min(buf.len());
                buf[..n].copy_from_slice(&data[..n]);
                if n < data.len() {
                    self.0.push_front(Ok(data.split_off(n)));
                }
                Ok(n)
            }
        }
    }
}

/// Cap bytes of `x`, then `fault` at the truncation peek, then `tail`.
fn after_fault(fault: io::Error, tail: &[u8]) -> Vec<(String, bool)> {
    let cap = STDERR_LINE_CAP as usize;
    let mut lines = Vec::new();
    report_worker_stderr(
        Scripted([Ok(vec![b'x'; cap]), Err(fault), Ok(tail.to_vec())].into()),
        |text, truncated| lines.push((text.to_owned(), truncated)),
    );
    lines
}

#[test]
fn an_interrupted_peek_is_retried_not_reported_as_a_cut() {
    let cap = STDERR_LINE_CAP as usize;
    // `yy` continues the line, so only the retry sees the cut.
    assert_eq!(
        after_fault(io::ErrorKind::Interrupted.into(), b"yy\nafter\n"),
        [("x".repeat(cap), true), ("after".to_owned(), false)]
    );
}

#[test]
fn a_failed_peek_does_not_claim_a_cut_and_ends_the_reader() {
    let cap = STDERR_LINE_CAP as usize;
    assert_eq!(
        after_fault(io::Error::other("boom"), b"\nafter\n"),
        [("x".repeat(cap), false)]
    );
}
