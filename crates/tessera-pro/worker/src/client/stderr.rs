// SPDX-License-Identifier: Elastic-2.0
//! Reporting of the worker's stderr stream.

use std::io::{self, BufRead, BufReader, Read};

pub(super) const STDERR_LINE_CAP: u64 = 64 * 1024;

/// Reports the worker's stderr one line per event, until EOF or a read error.
///
/// The worker owns its stderr: it never inherits the daemon's stream, and it
/// never loses its own either. A QuickJS panic is the only evidence of a
/// broken custom script, so the line is reported instead of dropped. The
/// worker runs untrusted script, so a line is cut at [`STDERR_LINE_CAP`]
/// (reported with `truncated`) instead of growing the daemon without bound.
pub(super) fn report_worker_stderr(stderr: impl Read, mut report: impl FnMut(&str, bool)) {
    let mut reader = BufReader::new(stderr);
    let mut line = Vec::new();
    let mut skipping = false;
    loop {
        line.clear();
        // shortcut: a truncated line keeps only its first 64 KiB; raise the cap if scripts need more.
        match (&mut reader)
            .take(STDERR_LINE_CAP)
            .read_until(b'\n', &mut line)
        {
            Ok(0) => break,
            Ok(_) => {
                // A failed peek ends the reader: the line is reported uncut, the error logged.
                let mut failed = false;
                let more = line_goes_on(&mut reader, &line).unwrap_or_else(|error| {
                    tracing::error!(%error, "could not read the layout worker stderr");
                    failed = true;
                    false
                });
                // The worker runs untrusted script: its stderr is logged verbatim, so
                // control, BiDi and line-separator characters are dropped first.
                let text: String = String::from_utf8_lossy(&line)
                    .trim_end()
                    .chars()
                    .filter(|c| !tessera_core::text::is_hostile(*c))
                    .collect();
                if !skipping && !text.is_empty() {
                    report(&text, more);
                }
                // The remainder of a capped line is read and dropped up to its newline.
                skipping = more;
                if failed {
                    break;
                }
            }
            Err(error) => {
                tracing::error!(%error, "could not read the layout worker stderr");
                break;
            }
        }
    }
}

/// Whether the line just read continues past the cap. Only a read that hit the
/// cap can: a newline or EOF before it ends the line, and a newline right at
/// the cap is consumed here, so a line of exactly the cap is not truncated.
fn line_goes_on(reader: &mut impl BufRead, line: &[u8]) -> io::Result<bool> {
    if line.last() == Some(&b'\n') || (line.len() as u64) < STDERR_LINE_CAP {
        return Ok(false);
    }
    let next = loop {
        match reader.fill_buf() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            peek => break peek?.first().copied(),
        }
    };
    if next == Some(b'\n') {
        reader.consume(1);
    }
    Ok(next.is_some_and(|byte| byte != b'\n'))
}
