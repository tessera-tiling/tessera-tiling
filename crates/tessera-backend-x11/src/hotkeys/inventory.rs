// SPDX-License-Identifier: GPL-3.0-or-later
//! The XFCE shortcut inventory read by `xfconf-query`, bounded by a deadline.

use super::*;

/// Port that reads the raw XFCE shortcut inventory lines (`xfconf-query` format).
pub trait ShortcutInventory: Send + Sync {
    /// Returns the raw shortcut inventory text, bounded by `clock`.
    fn read_inventory(&self, clock: &dyn Clock) -> Result<String, BackendError>;
}

impl<F> ShortcutInventory for F
where
    F: Fn(&dyn Clock) -> Result<String, BackendError> + Send + Sync,
{
    fn read_inventory(&self, clock: &dyn Clock) -> Result<String, BackendError> {
        self(clock)
    }
}

/// Production XFCE shortcut inventory backed by `xfconf-query`.
///
/// Upstream xfwm4-4.20.0 loads window manager bindings via `xfce_shortcuts_provider_new("xfwm4")`
/// (`src/settings.c:1098`), which binds customized shortcuts under `/xfwm4/custom/`
/// (`src/settings.c:567-570`, `:533`, `:405-410`, `:449-468`), while desktop application commands
/// reside in `/commands/custom/`. A failed read is an error, never an empty inventory: the worker
/// logs it and leaves it to the X server to refuse the occupied chords.
#[derive(Clone, Copy, Debug, Default)]
pub struct XfconfQueryInventory;

impl ShortcutInventory for XfconfQueryInventory {
    fn read_inventory(&self, clock: &dyn Clock) -> Result<String, BackendError> {
        read_with_deadline(
            "xfconf-query",
            &[
                "--channel",
                "xfce4-keyboard-shortcuts",
                "--list",
                "--verbose",
            ],
            shortcut_query_deadline(clock.now()),
            clock,
        )
    }
}

/// The text `program` prints; an error when it is missing, fails or gives no answer by `deadline`.
pub fn read_with_deadline(
    program: &'static str,
    args: &[&str],
    deadline: Instant,
    clock: &dyn Clock,
) -> Result<String, BackendError> {
    let output = run_with_deadline(program, args, deadline, clock)?;
    if !output.status.success() {
        return Err(BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The deadline's own error: the child had `timeout` and gave no answer.
pub(super) fn no_answer(program: &'static str, timeout: Duration) -> BackendError {
    BackendError::fault(
        tessera_backend::BackendOperation::GlobalHotkeyRegister,
        tessera_backend::FaultKind::Timeout,
        format!("{program}: no answer within {timeout:?}"),
    )
}

/// Kills and reaps a child that missed its deadline.
pub(super) fn give_up(
    child: &mut std::process::Child,
    program: &'static str,
    timeout: Duration,
) -> BackendError {
    let _ = child.kill();
    let _ = child.wait();
    no_answer(program, timeout)
}

/// Runs `program`, killing and reaping it when it has not exited by `deadline`.
/// The pipes are drained on their own threads, so a large answer cannot fill a
/// pipe and stall the child. On timeout the child is killed and reaped.
pub(super) fn run_with_deadline(
    program: &'static str,
    args: &[&str],
    deadline: Instant,
    clock: &dyn Clock,
) -> Result<std::process::Output, BackendError> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?;
    fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            let _ = tx.send(bytes);
        });
        rx
    }
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let timeout = deadline.saturating_duration_since(clock.now());
    let read = |rx: &mpsc::Receiver<Vec<u8>>| {
        rx.recv_timeout(deadline.saturating_duration_since(clock.now()))
    };
    // Both pipes reach EOF when the child exits, so the answers arrive without polling.
    let (Ok(stdout), Ok(stderr)) = (read(&stdout), read(&stderr)) else {
        return Err(give_up(&mut child, program, timeout));
    };
    // A child can close its pipes and keep running, so the exit has the
    // deadline too. The waiter thread owns the child from here and sends its
    // status on a channel. The receive below waits no longer than the deadline.
    // On a timeout this call kills the child and waits for the reap, so the
    // deadline bounds every wait in this function.
    let pid = rustix::process::Pid::from_child(&child);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait());
    });
    let status = match rx.recv_timeout(deadline.saturating_duration_since(clock.now())) {
        Ok(status) => status.map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?,
        Err(_) => {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
            // SIGKILL ends the child, so the waiter's reap is already on its way.
            let _ = rx.recv();
            return Err(no_answer(program, timeout));
        }
    };
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
pub(super) mod deadline_tests {
    use super::super::run_with_deadline;
    use std::time::{Duration, Instant};
    use tessera_backend::operation::{Clock, SystemClock};
    use tessera_backend_test_support::FakeClock;

    /// The deadline is read off the injected clock: once it says the deadline
    /// is past, the child gets no wait at all.
    #[test]
    fn a_deadline_past_on_the_injected_clock_gives_the_child_no_wait() {
        let clock = FakeClock::new();
        let deadline = clock.now() + Duration::from_millis(500);
        clock.advance(Duration::from_secs(1));
        let started = Instant::now();
        let result = run_with_deadline("sleep", &["5"], deadline, &clock);
        assert!(result.is_err(), "a child past the deadline is an error");
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    /// A child that outlives the deadline is killed and reaped, not waited for.
    #[test]
    fn a_child_that_outlives_the_deadline_is_killed_and_reaped() {
        let pid_file =
            std::env::temp_dir().join(format!("tessera-deadline-{}.pid", std::process::id()));
        let script = format!("echo $$ > {}; exec sleep 5", pid_file.display());
        let started = Instant::now();
        let result = run_with_deadline(
            "sh",
            &["-c", &script],
            started + Duration::from_millis(500),
            &SystemClock,
        );
        let elapsed = started.elapsed();

        assert!(result.is_err(), "a child past the deadline is an error");
        assert!(
            elapsed < Duration::from_secs(3),
            "returned after {elapsed:?}, the deadline was 500ms"
        );
        let pid = std::fs::read_to_string(&pid_file).expect("the child wrote its pid");
        let _ = std::fs::remove_file(&pid_file);
        assert!(
            !std::path::Path::new(&format!("/proc/{}", pid.trim())).exists(),
            "the child {} is still alive or a zombie",
            pid.trim()
        );
    }

    /// A child that closes its pipes and keeps running still hits the deadline.
    #[test]
    fn a_child_that_closes_its_pipes_and_keeps_running_hits_the_deadline() {
        let pid_file = std::env::temp_dir().join(format!(
            "tessera-deadline-closed-{}.pid",
            std::process::id()
        ));
        let script = format!(
            "echo $$ > {}; exec >&- 2>&-; exec sleep 5",
            pid_file.display()
        );
        let started = Instant::now();
        let result = run_with_deadline(
            "sh",
            &["-c", &script],
            started + Duration::from_millis(500),
            &SystemClock,
        );
        let elapsed = started.elapsed();

        assert!(result.is_err(), "a child past the deadline is an error");
        assert!(
            elapsed >= Duration::from_millis(500),
            "returned after {elapsed:?}, before the 500ms deadline"
        );
        assert!(
            elapsed < Duration::from_secs(3),
            "returned after {elapsed:?}, the deadline was 500ms"
        );
        let pid = std::fs::read_to_string(&pid_file).expect("the child wrote its pid");
        let _ = std::fs::remove_file(&pid_file);
        assert!(
            !std::path::Path::new(&format!("/proc/{}", pid.trim())).exists(),
            "the child {} is still alive or a zombie",
            pid.trim()
        );
    }

    #[test]
    fn a_child_inside_the_deadline_returns_its_output() {
        let started = Instant::now();
        let output = run_with_deadline(
            "sh",
            &["-c", "echo ok; echo err >&2"],
            started + Duration::from_secs(5),
            &SystemClock,
        )
        .expect("output");
        assert!(output.status.success());
        assert_eq!(output.stdout, b"ok\n");
        assert_eq!(output.stderr, b"err\n");
    }

    /// An answer larger than a pipe buffer must not stall the child.
    #[test]
    fn an_answer_larger_than_a_pipe_buffer_is_read_in_full() {
        let started = Instant::now();
        let output = run_with_deadline(
            "sh",
            &["-c", "head -c 300000 /dev/zero"],
            started + Duration::from_secs(5),
            &SystemClock,
        )
        .expect("output");
        assert_eq!(output.stdout.len(), 300_000);
    }
}
