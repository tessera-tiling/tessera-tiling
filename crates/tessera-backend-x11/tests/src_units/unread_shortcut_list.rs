// SPDX-License-Identifier: GPL-3.0-or-later
//! Tessera takes its keys also when the list of the desktop's own shortcuts cannot be read: the
//! program that prints it is missing (a Flatpak has none), fails or hangs.

use std::os::fd::AsFd;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::{
    BackendError, BackendOperation, BindingCollision, BindingOwner, GlobalHotkeyRegister,
    HotkeyRegisterOutcome, KeyBinding, OperationResult, ShortcutAction,
};
use tessera_backend_test_support::contract::chord;
use tessera_backend_x11::ThreadWorkerSpawner;
use tessera_backend_x11::session_internals::{ShortcutWorker, read_with_deadline};

use crate::scripted_x::*;

/// The keycode of `j` in the scripted keymap.
const J: u8 = 8;

fn binding(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: chord(key, true, true),
        action,
    }
}

fn bindings() -> [KeyBinding; 2] {
    [
        binding("j", ShortcutAction::FocusClockwise),
        binding("t", ShortcutAction::ToggleFloat),
    ]
}

/// Registers [`bindings`] while `inventory` reads the desktop's shortcuts, and returns the answer
/// with the number of grabs the server got.
fn register(
    script: Script,
    inventory: impl Fn(&dyn Clock) -> Result<String, BackendError> + Send + Sync + 'static,
) -> (HotkeyRegisterOutcome, usize) {
    let (session, server, thread) =
        session_with_outputs_and_inventory(script, Arc::new(SystemClock), Arc::new(inventory));
    session.register(&bindings()).expect("the request is taken");
    let deadline = Instant::now() + Duration::from_secs(10);
    let answer = loop {
        if let Some(answer) = session
            .poll_reregister_keymap()
            .expect("an unread list is no failure of the registration")
        {
            break answer;
        }
        assert!(Instant::now() < deadline, "the registration has no answer");
        let fd = session.wake_fd().expect("a wake descriptor");
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let step = Timespec::try_from(Duration::from_millis(100)).expect("poll timeout");
        poll(&mut fds, Some(&step)).expect("wait for the worker");
    };
    let OperationResult::Applied { observed, .. } = answer else {
        panic!("the registration must be applied, got {answer:?}");
    };
    let grabs = server
        .lock()
        .unwrap()
        .log
        .iter()
        .filter(|opcode| **opcode == X_GRAB_KEY)
        .count();
    drop(session);
    thread.join().expect("the scripted server");
    (observed, grabs)
}

fn assert_every_key_is_taken(program: &'static str, args: &'static [&'static str]) {
    let (observed, grabs) = register(Script::default(), move |clock| {
        read_with_deadline(
            program,
            args,
            clock.now() + Duration::from_millis(300),
            clock,
        )
    });
    assert_eq!(
        observed,
        HotkeyRegisterOutcome::Executed { collisions: vec![] }
    );
    assert!(
        grabs >= bindings().len(),
        "{grabs} grabs reached the server"
    );
}

#[test]
fn a_missing_program_does_not_stop_the_keys() {
    assert_every_key_is_taken("tessera-has-no-such-program", &[]);
}

#[test]
fn a_program_that_fails_does_not_stop_the_keys() {
    assert_every_key_is_taken("sh", &["-c", "echo no bus >&2; exit 1"]);
}

#[test]
fn a_program_that_hangs_does_not_stop_the_keys() {
    assert_every_key_is_taken("sleep", &["60"]);
}

/// Without the list the X server is the one that tells which key is in use.
#[test]
fn without_the_list_a_key_the_desktop_holds_is_reported_and_the_others_are_taken() {
    let script = Script {
        held_keys: HashSet::from([J]),
        ..Script::default()
    };
    let (observed, _) = register(script, |_: &dyn Clock| Err(unread()));

    let [held, _] = bindings();
    assert_eq!(
        observed,
        HotkeyRegisterOutcome::Executed {
            collisions: vec![BindingCollision {
                binding: held,
                owner: BindingOwner::Grabbed,
            }]
        }
    );
}

#[test]
fn a_key_on_the_list_is_reported_with_its_command_and_the_others_are_taken() {
    let (observed, _) = register(Script::default(), |_: &dyn Clock| {
        Ok("/commands/custom/<Primary><Alt>t xfce4-terminal\n".to_owned())
    });

    let [_, listed] = bindings();
    assert_eq!(
        observed,
        HotkeyRegisterOutcome::Executed {
            collisions: vec![BindingCollision {
                binding: listed,
                owner: BindingOwner::occupied_command("xfce4-terminal"),
            }]
        }
    );
}

fn unread() -> BackendError {
    BackendError::protocol(BackendOperation::GlobalHotkeyRegister, "no list")
}

/// Counts the warnings of the thread it is set on.
#[derive(Clone, Default)]
struct Warnings(Arc<AtomicUsize>);

impl tracing::Subscriber for Warnings {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        *metadata.level() == tracing::Level::WARN
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, _: &tracing::Event<'_>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Each keymap change reads the list again, and a Flatpak never has it.
#[test]
fn a_list_that_is_never_read_is_logged_once() {
    let (x_side, _peer) = UnixStream::pair().expect("socket pair");
    let worker = ShortcutWorker::with_ports(
        x_side.as_fd(),
        Arc::new(SystemClock),
        Arc::new(|_: &dyn Clock| Err(unread())),
        Arc::new(ThreadWorkerSpawner),
    )
    .expect("shortcut worker");
    let warnings = Warnings::default();

    tracing::subscriber::with_default(warnings.clone(), || {
        for _ in 0..2 {
            let request = worker.request_query(bindings().to_vec()).expect("request");
            worker.run_keymap_queries(request);
            let answer = worker.take_ready_query().expect("answer");
            assert_eq!(answer.occupied, Ok(vec![]));
        }
    });

    assert_eq!(warnings.0.load(Ordering::SeqCst), 1);
}
