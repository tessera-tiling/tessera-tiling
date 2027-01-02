// SPDX-License-Identifier: Elastic-2.0
//! Unit tests of the sidecar client.

use super::*;

#[cfg(unix)]
#[test]
fn poisoned_exchange_discards_worker_and_clears_poison() {
    let service = CustomLayoutService::with_program("cat");
    let worker = service.spawn().expect("cat stands in for the sidecar");
    service.inner.lock().expect("fresh lock").worker = Some(worker);

    std::thread::scope(|scope| {
        let _ = scope
            .spawn(|| {
                let _held = service.inner.lock().expect("fresh lock");
                panic!("interrupt the exchange");
            })
            .join();
    });
    assert!(service.inner.is_poisoned());

    let state = service.lock_state();
    assert!(
        state.worker.is_none(),
        "a poisoned exchange must not reuse the worker pipe"
    );
    drop(state);
    assert!(!service.inner.is_poisoned());
}

#[cfg(target_os = "linux")]
#[cfg(unix)]
#[test]
fn discarding_a_worker_kills_and_reaps_the_child() {
    let service = CustomLayoutService::with_program("cat");
    let worker = service.spawn().expect("cat stands in for the sidecar");
    let child_dir = std::path::PathBuf::from(format!("/proc/{}", worker.child.id()));
    let mut state = service.inner.lock().expect("fresh lock");
    state.worker = Some(worker);
    assert!(child_dir.exists(), "the child runs before the discard");

    state.discard_worker();

    assert!(
        !child_dir.exists(),
        "a discarded worker is killed and reaped, not left a zombie"
    );
}

#[cfg(unix)]
#[test]
fn responses_arrive_in_order_under_backpressure() {
    use tessera_protocol::frame::write_sidecar_frame;
    let service = CustomLayoutService::with_program("cat");
    let mut worker = service.spawn().expect("cat echoes frames");
    for n in 0..8u8 {
        write_sidecar_frame(&mut worker.stdin, &[n]).expect("write");
    }
    // The queue holds one frame; the reader blocks and nothing is dropped.
    for n in 0..8u8 {
        let frame = worker
            .responses
            .recv_timeout(Duration::from_secs(60))
            .expect("frame")
            .expect("io")
            .expect("not eof");
        assert_eq!(frame, vec![n]);
    }
}

#[cfg(unix)]
#[test]
fn dead_worker_reports_end_of_stream_not_a_hang() {
    let service = CustomLayoutService::with_program("cat");
    let mut worker = service.spawn().expect("cat");
    let _ = worker.child.kill();
    let _ = worker.child.wait();
    let eof = worker
        .responses
        .recv_timeout(Duration::from_secs(60))
        .expect("reader reports end of stream");
    assert!(matches!(eof, Ok(None)));
}

fn exe() -> io::Result<PathBuf> {
    Ok(PathBuf::from("/opt/tessera/tessera"))
}

#[test]
fn a_release_build_ignores_the_override_and_runs_the_sibling() {
    let program = worker_program(Some("/tmp/evil".into()), false, exe).expect("resolves");
    assert_eq!(program, PathBuf::from("/opt/tessera/tessera-layout-worker"));
}

#[test]
fn a_debug_build_honours_the_override() {
    let program = worker_program(Some("/tmp/worker".into()), true, exe).expect("resolves");
    assert_eq!(program, PathBuf::from("/tmp/worker"));
}
