// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Exercises GTK's real GApplication uniqueness over a private session bus.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tessera_ui::AppLifecycle;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;

const READY: &str = "TESSERA_PRIMARY_READY";
const FINISHED: &str = "TESSERA_SECONDARY_REMOTE";
const PRIVATE_RUNNER: &str = "TESSERA_PRIVATE_BUS_RUNNER";
const TIMEOUT: Duration = Duration::from_secs(15);

fn line_within(child: &mut Child, expected: &str) -> mpsc::Receiver<String> {
    let stdout = child.stdout.take().expect("child stdout is piped");
    let mut stderr = child.stderr.take().expect("child stderr is piped");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let _ = tx.send(line);
        }
    });
    let (error_tx, error_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut diagnostic = String::new();
        let _ = std::io::Read::read_to_string(&mut stderr, &mut diagnostic);
        let _ = error_tx.send(diagnostic);
    });
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Ok(line)) if line.trim() == expected => return error_rx,
            Ok(Ok(_)) => continue,
            Ok(Err(error)) => panic!("reading child output: {error}"),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let status = child.try_wait().expect("check child after timeout");
                let diagnostic = error_rx
                    .recv_timeout(Duration::from_secs(1))
                    .unwrap_or_default();
                panic!(
                    "timed out waiting for {expected}; status: {status:?}; stderr: {diagnostic}"
                );
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let status = child.try_wait().expect("check child after stdout EOF");
                let diagnostic = error_rx
                    .recv_timeout(Duration::from_secs(1))
                    .unwrap_or_default();
                panic!(
                    "child closed stdout before {expected}; status: {status:?}; stderr: {diagnostic}"
                );
            }
        }
    }
}

fn child_process(mode: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("test executable path"));
    command
        .arg("--exact")
        .arg("child_entrypoint")
        .arg("--nocapture")
        .env("TESSERA_INSTANCE_CHILD", mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn reap(child: &mut Child) {
    if child.try_wait().expect("check child status").is_none() {
        child.kill().expect("kill test child");
    }
    let _ = child.wait();
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        reap(&mut self.0);
    }
}

#[test]
fn child_entrypoint() {
    let Ok(mode) = std::env::var("TESSERA_INSTANCE_CHILD") else {
        return;
    };
    let lifecycle = GtkRuntimeAdapter::new(std::rc::Rc::new(
        tessera_ui_gtk_toolkit::preferences::PlainLook,
    ));
    assert_eq!(
        lifecycle.application_id().as_deref(),
        Some(tessera_ui::APPLICATION_ID)
    );
    if mode == "primary" {
        lifecycle.register().expect("primary registers");
        assert!(!lifecycle.is_remote());
        println!("{READY}");
        std::io::stdout().flush().expect("flush primary handshake");
        let (released, release) = mpsc::channel();
        std::thread::spawn(move || {
            let mut byte = [0];
            let _ = released.send(std::io::stdin().read_exact(&mut byte));
        });
        let context = gtk4::glib::MainContext::default();
        let deadline = Instant::now() + TIMEOUT * 2;
        loop {
            while context.pending() {
                context.iteration(false);
            }
            if let Ok(result) = release.try_recv() {
                result.expect("parent releases primary");
                break;
            }
            assert!(Instant::now() < deadline, "parent did not release primary");
            std::thread::sleep(Duration::from_millis(10));
        }
        return;
    }
    assert_eq!(mode, "secondary");
    lifecycle
        .register()
        .expect("secondary registration succeeds");
    assert!(lifecycle.is_remote(), "second process joins primary");
    println!("{FINISHED}");
    std::io::stdout()
        .flush()
        .expect("flush secondary handshake");
}

#[test]
#[ignore = "run explicitly: starts an isolated D-Bus session"]
fn two_processes_share_the_production_gtk_application() {
    if std::env::var_os(PRIVATE_RUNNER).is_none() {
        let mut runner = Command::new("dbus-run-session")
            .arg("--")
            .arg(std::env::current_exe().expect("test executable path"))
            .arg("--exact")
            .arg("--include-ignored")
            .arg("two_processes_share_the_production_gtk_application")
            .arg("--nocapture")
            .env(PRIVATE_RUNNER, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap_or_else(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    tessera_ui_test_support::test_support::test_env::unrun(
                        "smoke_single_instance",
                        "dbus-run-session",
                        "the private-bus runner is unavailable",
                    );
                }
                panic!("start private-bus runner: {error}");
            });
        let deadline = Instant::now() + TIMEOUT * 3;
        let status = loop {
            if let Some(status) = runner.try_wait().expect("check private-bus runner") {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = runner.kill();
                let _ = runner.wait();
                panic!("timed out waiting for private-bus test runner");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success(), "private-bus runner exited with {status}");
        return;
    }

    let mut primary = ChildGuard(
        child_process("primary")
            .spawn()
            .expect("spawn primary process"),
    );
    let _primary_stderr = line_within(&mut primary.0, READY);
    assert!(primary.0.try_wait().expect("check primary").is_none());

    let secondary = child_process("secondary")
        .spawn()
        .expect("spawn secondary process");
    let mut secondary_guard = ChildGuard(secondary);
    let secondary_stderr = line_within(&mut secondary_guard.0, FINISHED);
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = secondary_guard.0.try_wait().expect("check secondary") {
            break status;
        }
        assert!(Instant::now() < deadline, "secondary did not exit");
        std::thread::sleep(Duration::from_millis(10));
    };
    let diagnostic = secondary_stderr
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    assert!(
        status.success(),
        "secondary exited with {status}; stderr: {diagnostic}"
    );

    primary.0.stdin.take().unwrap().write_all(&[1]).unwrap();
}
