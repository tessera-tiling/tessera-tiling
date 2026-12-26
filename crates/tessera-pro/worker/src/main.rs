// SPDX-License-Identifier: Elastic-2.0
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

//! Sidecar entry point: serves layout requests over stdin/stdout.
//!
//! The process owns exactly one QuickJS context so JavaScript state persists
//! between requests. It exits after reporting a deadline miss so the parent
//! always starts a new worker with a fresh context.

use std::io::{self, BufReader, BufWriter};
use std::process::ExitCode;

use tessera_protocol::frame::{read_sidecar_frame, write_sidecar_frame};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};
use tessera_worker::SandboxRefusal;
use tessera_worker::engine::LayoutEngine;

/// Stack of the thread that owns the QuickJS runtime; the engine's own limit
/// (`JS_STACK_LIMIT`, 1 MiB) must stay well below it.
const WORKER_STACK_BYTES: usize = 8 * 1024 * 1024;

/// The sidecar's log file, named by the daemon as `--log-file <path>`; without it
/// diagnostics go to stderr only.
fn log_file_from(args: impl Iterator<Item = std::ffi::OsString>) -> Option<std::path::PathBuf> {
    args.skip_while(|arg| arg != "--log-file")
        .nth(1)
        .map(std::path::PathBuf::from)
}

fn main() -> ExitCode {
    // stdout carries the framed protocol, so every diagnostic goes to stderr.
    match tessera_logfile::LogTee::open(log_file_from(std::env::args_os())) {
        Some(tee) => tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || tee.clone())
            .with_max_level(tracing::Level::ERROR)
            .init(),
        None => tracing_subscriber::fmt()
            .with_writer(io::stderr)
            .with_max_level(tracing::Level::ERROR)
            .init(),
    }

    // On Linux (Landlock + seccomp) and macOS (Seatbelt deny-all profile), establish
    // process-level sandboxing before creating the worker thread and before reading any frames
    // from stdin.
    //
    // Fail closed: if the host kernel will not enforce the
    // sandbox (missing Landlock, disabled LSM, container profile, or an
    // unsupported seccomp arch), the worker must NOT evaluate custom scripts
    // as if protected. Instead of silently dropping frames or silently running
    // unconfined, `serve` receives the refusal reason: it answers every layout
    // request with the typed `SandboxUnavailable` wire error (which the daemon
    // localizes into the user's language), never touches QuickJS, and logs the
    // failure at ERROR level so stderr carries the evidence. It keeps answering
    // each request that way until stdin closes, then exits non-zero.
    let sandbox_status = tessera_worker::apply_sandbox();

    // QuickJS measures its stack limit from where the runtime is created, so the
    // thread must own more than `JS_STACK_LIMIT`: a Windows main thread reserves
    // only 1 MiB and would overflow before QuickJS raised a `RangeError`.
    match std::thread::Builder::new()
        .name("layout-worker".into())
        .stack_size(WORKER_STACK_BYTES)
        .spawn(move || serve(sandbox_status))
        .map(std::thread::JoinHandle::join)
    {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => {
            tracing::error!("layout worker thread panicked");
            ExitCode::FAILURE
        }
        Err(error) => {
            tracing::error!(%error, "could not start the layout worker thread");
            ExitCode::FAILURE
        }
    }
}

fn serve(sandbox_status: Result<(), SandboxRefusal>) -> ExitCode {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = BufWriter::new(stdout.lock());
    let mut engine: Result<LayoutEngine, SandboxRefusal> =
        sandbox_status.map(|()| LayoutEngine::new());
    loop {
        let payload = match read_sidecar_frame(&mut reader) {
            Ok(Some(payload)) => payload,
            Ok(None) => {
                return if engine.is_ok() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            Err(error) => {
                tracing::error!(%error, "framing error; exiting");
                return ExitCode::FAILURE;
            }
        };

        let response = respond(&mut engine, &payload);
        let deadline_missed = response
            .error
            .as_ref()
            .is_some_and(|problem| problem.code == LayoutErrorCode::DeadlineExceeded);

        let Some(encoded) = encode_response(&response) else {
            return ExitCode::FAILURE;
        };
        if let Err(error) = write_sidecar_frame(&mut writer, &encoded) {
            tracing::error!(%error, "could not write response");
            return ExitCode::FAILURE;
        }

        if deadline_missed {
            return ExitCode::SUCCESS;
        }
    }
}

fn respond(engine: &mut Result<LayoutEngine, SandboxRefusal>, payload: &[u8]) -> LayoutResponse {
    match engine {
        Ok(engine) => match serde_json::from_slice::<LayoutRequest>(payload) {
            Ok(request) => engine.evaluate(&request),
            Err(error) => LayoutResponse::failure(
                tessera_protocol::PROTOCOL_VERSION,
                LayoutErrorCode::InvalidRequest,
                format!("malformed layout request: {error}"),
            ),
        },
        Err(reason) => LayoutResponse::failure(
            tessera_protocol::PROTOCOL_VERSION,
            LayoutErrorCode::SandboxUnavailable,
            reason.to_string(),
        ),
    }
}

/// Encodes the response, swapping in a failure when it exceeds the frame
/// limit. `None` means nothing encodable was produced.
fn encode_response(response: &LayoutResponse) -> Option<Vec<u8>> {
    let encoded = match serde_json::to_vec(response) {
        Ok(encoded) => encoded,
        Err(error) => {
            tracing::error!(%error, "could not encode response");
            return None;
        }
    };
    if encoded.len() <= tessera_protocol::frame::SIDECAR_MAX_FRAME_BYTES {
        return Some(encoded);
    }
    let fallback = LayoutResponse::failure(
        tessera_protocol::PROTOCOL_VERSION,
        LayoutErrorCode::JsException,
        "layout response exceeds the frame limit",
    );
    serde_json::to_vec(&fallback)
        .map_err(|error| tracing::error!(%error, "could not encode fallback response"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::log_file_from;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn the_log_file_comes_from_the_argument() {
        assert_eq!(
            log_file_from(args(&["worker", "--log-file", "/tmp/w.log"])),
            Some(PathBuf::from("/tmp/w.log"))
        );
        assert_eq!(log_file_from(args(&["worker"])), None);
        assert_eq!(log_file_from(args(&["worker", "--log-file"])), None);
    }
}
