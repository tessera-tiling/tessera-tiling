// SPDX-License-Identifier: Elastic-2.0
//! The real `tessera-layout-worker` binary and its sandbox.
//!
//! `process_sandbox` proves what `hardening::apply` enforces; these
//! tests cover the wiring in `main.rs`: the sidecar never evaluates a script
//! unless the sandbox is established, and the live process proves its
//! confinement in `/proc/<pid>/status` before receiving any framed request.

#![cfg(all(target_os = "linux", feature = "sidecar"))]

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use seccompiler::{
    BpfProgram, SeccompAction, SeccompFilter, SeccompRule, TargetArch, apply_filter,
};
use serde_json::Value;
use tessera_protocol::frame::{read_sidecar_frame, write_sidecar_frame};
use tessera_worker::hardening;

use crate::{FULL_SCREEN_LAYOUT, raw_evaluate_request};

struct Outcome {
    response: Value,
    status: ExitStatus,
    stderr: String,
}

/// Starts the sidecar with an optional pre-installed seccomp deny rule.
fn spawn_worker(deny: Option<(libc::c_long, i32)>) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tessera-layout-worker"));
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some((syscall, errno)) = deny {
        let filter = SeccompFilter::new(
            [(syscall, Vec::<SeccompRule>::new())].into(),
            SeccompAction::Allow,
            SeccompAction::Errno(u32::try_from(errno).expect("errno is positive")),
            TargetArch::try_from(std::env::consts::ARCH).expect("seccompiler supports this arch"),
        )
        .expect("deny filter");
        let program: BpfProgram = filter.try_into().expect("compile deny filter");
        // SAFETY: the closure only runs `prctl` and `seccomp` (through
        // seccompiler) between fork and exec; it allocates only when failing.
        unsafe {
            command.pre_exec(move || {
                apply_filter(&program).map_err(|error| std::io::Error::other(error.to_string()))
            });
        }
    }
    command.spawn().expect("start worker")
}

/// Sends one evaluate request, reads the reply, then closes stdin and waits.
fn evaluate_once(deny: Option<(libc::c_long, i32)>) -> Outcome {
    let request = raw_evaluate_request(FULL_SCREEN_LAYOUT, 1000);
    let mut child = spawn_worker(deny);
    let mut stdin = child.stdin.take().expect("worker stdin");
    write_sidecar_frame(
        &mut stdin,
        &serde_json::to_vec(&request).expect("serialize request"),
    )
    .expect("send request");
    let mut stdout = child.stdout.take().expect("worker stdout");
    let payload = read_sidecar_frame(&mut stdout)
        .expect("read response")
        .expect("the worker must answer before it exits");
    drop(stdin);
    let status = child.wait().expect("wait for worker");
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("worker stderr")
        .read_to_string(&mut stderr)
        .expect("read stderr");
    Outcome {
        response: serde_json::from_slice(&payload).expect("decode response"),
        status,
        stderr,
    }
}

/// The control for the refusal test: the same request is served when nothing
/// interferes, so a refusal below cannot come from a bad request. It is also
/// the control for the seccomp deny-list: the worker thread is spawned and the
/// QuickJS script evaluated while every denied syscall (signals, namespaces,
/// `clone3`) is in force, so an over-broad entry turns this test red.
#[test]
fn worker_binary_evaluates_scripts_inside_its_sandbox() {
    let outcome = evaluate_once(None);
    assert!(
        outcome.response["error"].is_null(),
        "the worker must serve this request: {}\nstderr: {}",
        outcome.response,
        outcome.stderr
    );
    assert_eq!(
        outcome.response["assignments"]["1"]["width"].as_f64(),
        Some(100.0),
        "the layout script must have run: {}",
        outcome.response
    );
    assert!(outcome.status.success(), "{:?}", outcome.status);
}

/// When the kernel will not enforce the sandbox the worker must not
/// run the script. It answers with the typed `sandbox_unavailable` code (the
/// daemon localizes it), logs at ERROR level, and exits non-zero.
#[test]
fn worker_binary_refuses_scripts_when_its_sandbox_cannot_be_enforced() {
    let scenarios = [
        (
            libc::SYS_landlock_create_ruleset,
            libc::ENOSYS,
            "kernel without Landlock",
        ),
        (
            libc::SYS_landlock_create_ruleset,
            libc::EPERM,
            "container profile hiding Landlock",
        ),
        (
            libc::SYS_landlock_create_ruleset,
            libc::EOPNOTSUPP,
            "Landlock disabled at boot",
        ),
        (
            libc::SYS_seccomp,
            libc::ENOSYS,
            "kernel without seccomp filters",
        ),
    ];
    for (syscall, errno, scenario) in scenarios {
        let outcome = evaluate_once(Some((syscall, errno)));
        assert_eq!(
            outcome.response["error"]["code"], "sandbox_unavailable",
            "{scenario}: {}",
            outcome.response
        );
        assert!(
            outcome.response["assignments"].is_null(),
            "{scenario}: the script must not run outside the sandbox: {}",
            outcome.response
        );
        assert!(
            !outcome.status.success(),
            "{scenario}: a worker without its sandbox must exit non-zero, got {:?}",
            outcome.status
        );
        assert!(
            outcome.stderr.contains("sandbox unavailable"),
            "{scenario}: the degradation must be logged at ERROR level: {}",
            outcome.stderr
        );
    }
}

/// Reads one numeric `/proc/<pid>/status` field.
fn status_field(status: &str, key: &str) -> Option<u32> {
    status.lines().find_map(|line| {
        line.strip_prefix(key)?
            .strip_prefix(":\t")?
            .trim()
            .parse()
            .ok()
    })
}

/// Spawn the real `CARGO_BIN_EXE_tessera-layout-worker` binary, and
/// before sending ANY data on stdin, read `/proc/<pid>/status` to assert
/// `Seccomp: 2` (filter mode), `NoNewPrivs: 1` and a `Seccomp_filters` count of
/// this process's own plus `hardening::FILTER_COUNT`: both the `clone3` filter
/// and the deny-list, not just whichever is installed first.
///
/// Seccomp mode and no-new-privs are inherited across fork and exec, so a
/// harness already under a seccomp profile (container default) or NNP would
/// show the first two from the worker's first instruction. Only the filter
/// count proves the worker installed its own filters. Linux < 5.9 has no count:
/// there an unconfined harness is required and `Seccomp: 2` alone is accepted.
///
/// This proves the wiring in `main.rs`: hardening is applied BEFORE reading
/// frames from stdin.
#[test]
fn worker_binary_status_shows_seccomp_and_no_new_privs_before_reading_stdin() {
    // `thread-self`: filters are per thread, and this thread forks the worker.
    let own = std::fs::read_to_string("/proc/thread-self/status").expect("read own status");
    let inherited = status_field(&own, "Seccomp_filters");
    assert!(
        inherited.is_some() || status_field(&own, "Seccomp") == Some(0),
        "no Seccomp_filters in /proc status (Linux < 5.9) and the harness is already confined; \
         the worker's own filters cannot be told apart"
    );

    let mut child = spawn_worker(None);
    let pid = child.id();
    let status_path = format!("/proc/{pid}/status");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut last = String::new();
    let mut confined = false;

    while Instant::now() < deadline {
        if let Ok(status) = std::fs::read_to_string(&status_path) {
            confined = status_field(&status, "Seccomp") == Some(2)
                && status_field(&status, "NoNewPrivs") == Some(1)
                && inherited.is_none_or(|inherited| {
                    status_field(&status, "Seccomp_filters")
                        .is_some_and(|n| n >= inherited + hardening::FILTER_COUNT)
                });
            last = status;
            if confined {
                break;
            }
        }
        if let Ok(Some(exit)) = child.try_wait() {
            panic!("worker exited before sandbox status appeared: {exit:?}");
        }
        std::thread::yield_now();
    }

    // Cleanly close stdin and let the child terminate.
    drop(child.stdin.take());
    let _ = child.wait();

    assert!(
        confined,
        "/proc/{pid}/status never showed Seccomp 2, NoNewPrivs 1 and {} installed filters \
         (this harness has {inherited:?}) before stdin was written; last status:\n{last}",
        hardening::FILTER_COUNT
    );
}
