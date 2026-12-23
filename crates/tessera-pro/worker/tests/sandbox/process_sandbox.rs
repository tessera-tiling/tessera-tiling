// SPDX-License-Identifier: Elastic-2.0
//! Tests for Linux process-level hardening of the layout worker.
//!
//! Covers:
//! 1. Landlock filesystem deny: opening a path outside the allow-list (here, any
//!    path, since the worker needs zero FS access) fails with `EACCES` /
//!    `PermissionDenied`.
//! 2. Landlock network deny: TCP connect fails with `EACCES` / `PermissionDenied`
//!    on Landlock ABI >= 4.
//! 3. Seccomp-BPF deny: UDP socket creation fails with `EPERM` / `PermissionDenied`.
//! 4. Seccomp-BPF deny: process spawning (`execve`) fails with `EPERM` /
//!    `PermissionDenied`.
//! 5. Probing the raw syscalls via `libc::syscall` proves the layer returning
//!    `EPERM` is seccomp-BPF, not Landlock (which returns `EACCES` on `execve`
//!    for any path because `AccessFs::Execute` is never granted).
//! 6. Every other deny-listed syscall (`PROBES`: io_uring, ptrace, process_vm_*,
//!    pidfd_*, memfd, bpf, userfaultfd, perf, keyctl, socketpair, execveat, the
//!    signal family, the `fcntl` owner/signal commands, `prlimit64` of another
//!    pid, inode metadata by path (truncate, chmod, chown, utime*, xattr),
//!    namespaces, keyrings, `clone(CLONE_NEW*)`, every SysV IPC call
//!    (`shm*`, `msg*`, `sem*`: ids are enumerable, so `*ctl` and the operations
//!    are as reachable as `*get`), `mq_open`/`mq_unlink` and the x32-aliased socket) is
//!    probed raw before `apply()` and after it. It must return `EPERM` after; a
//!    probe that already returns `EPERM` natively cannot show the filter and is
//!    skipped with a printed reason. More than
//!    `MAX_SKIPPED_PROBES` skips fail the run, because a host or container
//!    profile denying most probes would make it pass without testing; set
//!    `TESSERA_SANDBOX_ALLOW_SKIPS=1` to accept them.
//! 7. The canary uses a private `tempfile::tempdir` with `create_new(true)`
//!    to eliminate symlink-pre-planting risks.
//! 8. The inert `PROBES` arguments cannot carry a pid or a path, so the attacks
//!    they stand for also run for real after `apply()`, on objects of the parent
//!    test: `prlimit64(RLIMIT_CPU, {1, 1})` on a sibling process (never on the
//!    runner, which a leak would kill) and `truncate`, `chmod` and `utimensat`
//!    on a scratch file. Each must return `EPERM`, and the parent then reads
//!    back that the sibling's limits and the file's content, mode and mtime are
//!    unchanged. The caller's own limits (`prlimit64(0, ..)`) must stay
//!    readable: the worker's thread setup needs them. `shmat` and
//!    `shmctl(IPC_RMID)` on a SysV segment of the parent test must return `EPERM`
//!    too, and the parent reads back that the segment still exists.

#![cfg(all(target_os = "linux", feature = "sidecar"))]

mod child;
mod probes;

use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::SystemTime;

use tempfile::TempDir;

const CHILD_ENV: &str = "TESSERA_TEST_SANDBOX_CHILD";

/// Re-executes this test binary with an environment marker so the hardening
/// applies ONLY inside the isolated child process, never to the parent cargo test
/// harness.
#[test]
fn linux_worker_sandbox_child_enforces_filesystem_network_and_exec_denial() {
    if std::env::var_os(CHILD_ENV).is_some() {
        child::run_child_probe();
        return;
    }

    let objects = ParentObjects::create();
    let output = objects.run_child();
    objects.assert_untouched();
    assert_child_completed(&output);
}

const SCRATCH_CONTENT: &[u8] = b"scratch content\n";

/// What the parent owns and the child attacks: a canary file, a scratch file, a
/// sibling process, a SysV segment and a TCP listener. The parent judges them
/// after the run, outside the sandbox.
struct ParentObjects {
    // Held so the private directory outlives the child.
    _temp_dir: TempDir,
    canary_path: PathBuf,
    scratch_path: PathBuf,
    scratch_before: (Vec<u8>, u32, SystemTime),
    victim: Victim,
    victim_limits_before: String,
    shm: ShmSegment,
    listener: TcpListener,
}

impl ParentObjects {
    fn create() -> Self {
        // Use a private random temporary directory (0700) instead of a
        // predictable `/tmp/tessera-test-canary-<pid>.txt` name. The canary is
        // created with `create_new(true)` inside the private tree.
        let temp_dir = tempfile::tempdir().expect("create private temp dir for canary");
        let canary_path = temp_dir.path().join("canary.txt");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&canary_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, b"canary content\n"))
            .expect("write canary inside private temp dir");

        // Targets of the real attacks in `child` (module doc, item 8): a
        // scratch file and a sibling process, never this runner or the canary.
        let scratch_path = temp_dir.path().join("scratch.txt");
        std::fs::write(&scratch_path, SCRATCH_CONTENT).expect("write scratch file");
        std::fs::set_permissions(&scratch_path, std::fs::Permissions::from_mode(0o600))
            .expect("restrict scratch file");
        let scratch_before = scratch_state(&scratch_path);
        let victim = Victim::spawn();
        let shm = ShmSegment::create();
        let victim_limits_before = victim.limits();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");

        Self {
            _temp_dir: temp_dir,
            canary_path,
            scratch_path,
            scratch_before,
            victim,
            victim_limits_before,
            shm,
            listener,
        }
    }

    fn run_child(&self) -> Output {
        let listen_addr = self.listener.local_addr().expect("local addr").to_string();
        Command::new(std::env::current_exe().expect("current exe"))
            .arg("--nocapture")
            .arg("linux_worker_sandbox_child_enforces_filesystem_network_and_exec_denial")
            .env(CHILD_ENV, "1")
            .env("TESSERA_TEST_CANARY_PATH", &self.canary_path)
            .env("TESSERA_TEST_TCP_ADDR", &listen_addr)
            .env("TESSERA_TEST_SCRATCH_PATH", &self.scratch_path)
            .env("TESSERA_TEST_VICTIM_PID", self.victim.0.id().to_string())
            .env("TESSERA_TEST_SHM_ID", self.shm.0.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("run child probe")
    }

    /// Judged by the parent, outside the sandbox: a leaked attack changes these
    /// even when the child's own assertion is what reports it, and naming the
    /// leak first beats the child's generic failure.
    fn assert_untouched(&self) {
        assert_eq!(
            scratch_state(&self.scratch_path),
            self.scratch_before,
            "the sandboxed child changed the scratch file (content, mode, mtime)"
        );
        assert_eq!(
            self.victim.limits(),
            self.victim_limits_before,
            "the sandboxed child changed another process's resource limits"
        );
        assert!(
            self.shm.exists(),
            "the sandboxed child removed the parent's SysV segment (shmctl IPC_RMID)"
        );
    }
}

/// The child succeeded and reached its completion marker; forwards its skip
/// reasons and skip count (visible with `--nocapture`).
fn assert_child_completed(output: &Output) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "child sandbox probe failed (status={:?}):\nSTDOUT:\n{}\nSTDERR:\n{}",
        output.status.code(),
        stdout,
        stderr
    );
    assert!(
        stdout.contains("CHILD_PROBE_OK"),
        "child probe did not reach completion marker:\nSTDOUT:\n{}\nSTDERR:\n{}",
        stdout,
        stderr
    );
    for line in stdout
        .lines()
        .filter(|line| line.starts_with("SKIP ") || line.starts_with("CHILD_PROBE_OK"))
    {
        println!("{line}");
    }
}

/// A same-uid process standing in for the daemon, whose limits a leaked
/// `prlimit64` would let the child rewrite. `sleep` stays idle, so even a leaked
/// `RLIMIT_CPU` leaves it running for the parent to read its limits back.
/// Killed on drop, so a failing assertion leaves nothing behind.
struct Victim(Child);

impl Victim {
    fn spawn() -> Self {
        Self(
            Command::new("sleep")
                .arg("60")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn the victim process"),
        )
    }

    fn limits(&self) -> String {
        std::fs::read_to_string(format!("/proc/{}/limits", self.0.id()))
            .expect("read the victim's limits")
    }
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Content, permission bits and mtime of the scratch file: what `truncate`,
/// `chmod` and `utimensat` would change.
fn scratch_state(path: &Path) -> (Vec<u8>, u32, SystemTime) {
    let meta = std::fs::metadata(path).expect("stat the scratch file");
    (
        std::fs::read(path).expect("read the scratch file"),
        meta.permissions().mode() & 0o7777,
        meta.modified().expect("mtime of the scratch file"),
    )
}

/// Invokes `libc::syscall` with arguments 4 to 6 zero and returns the raw errno.
///
/// Returns `Ok(errno)` when the syscall returns -1 (as all our probes are
/// crafted to do), or `Err(ret)` if it unexpectedly succeeded.
fn raw_syscall(
    nr: libc::c_long,
    a1: libc::c_long,
    a2: libc::c_long,
    a3: libc::c_long,
) -> Result<i32, libc::c_long> {
    // SAFETY: the syscalls in our probe set are invoked with null, invalid, or
    // dummy arguments, or with pointers to live locals that the kernel only
    // reads (the real attacks in `run_child_probe`). A denied call changes
    // nothing; a leaked one reshapes only objects this test owns.
    let ret = unsafe {
        *libc::__errno_location() = 0;
        libc::syscall(
            nr,
            a1,
            a2,
            a3,
            0 as libc::c_long,
            0 as libc::c_long,
            0 as libc::c_long,
        )
    };
    if ret == -1 {
        // SAFETY: __errno_location returns a thread-local pointer valid for reading.
        let errno = unsafe { *libc::__errno_location() };
        Ok(errno)
    } else {
        Err(ret)
    }
}
/// A SysV shared memory segment of the parent test, the target of the real SysV
/// attacks. Removed on drop, by the parent: the hardened child cannot `shmctl`.
struct ShmSegment(libc::c_int);

impl ShmSegment {
    fn create() -> Self {
        // SAFETY: plain syscall wrapper with a fresh private key and no pointers.
        let id = unsafe {
            libc::shmget(
                libc::IPC_PRIVATE,
                4096,
                libc::IPC_CREAT | libc::IPC_EXCL | 0o600,
            )
        };
        assert!(id >= 0, "baseline: shmget must succeed in the parent");
        Self(id)
    }

    fn exists(&self) -> bool {
        // SAFETY: `shmid_ds` is plain data, valid when zeroed; the kernel fills it.
        let mut info: libc::shmid_ds = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is a live `shmid_ds` the kernel may write.
        unsafe { libc::shmctl(self.0, libc::IPC_STAT, &raw mut info) == 0 }
    }
}

impl Drop for ShmSegment {
    fn drop(&mut self) {
        // SAFETY: removes the segment this value owns; the null buffer is allowed for IPC_RMID.
        unsafe {
            libc::shmctl(self.0, libc::IPC_RMID, std::ptr::null_mut());
        }
    }
}
