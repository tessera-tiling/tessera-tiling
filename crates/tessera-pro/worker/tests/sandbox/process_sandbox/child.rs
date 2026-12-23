// SPDX-License-Identifier: Elastic-2.0
//! The body that runs only in the isolated child process.
//!
//! Stages: a baseline before the hardening (every probe must succeed or fail
//! with an error other than `EPERM`, or the test would be vacuous), `apply()`,
//! then the denials, the raw syscalls and the real attacks.

use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::net::{TcpStream, UdpSocket};
use std::process::Command;

use tessera_worker::hardening::{self, HardeningReport};

use super::probes::{NR_FCHMODAT2, PROBES, Probe, SYSV_PROBES};
use super::raw_syscall;

/// Most probes that may be skipped (native `EPERM`) before the run fails. This
/// host skips only `userfaultfd` (`vm.unprivileged_userfaultfd=0`); 2 leaves
/// room for one more sysctl-gated syscall, while a container or LSM profile
/// denying many of them would otherwise turn the run into a vacuous pass.
const MAX_SKIPPED_PROBES: usize = 2;

/// Set to `1` to accept any number of skipped probes (containers).
const ALLOW_SKIPS_ENV: &str = "TESSERA_SANDBOX_ALLOW_SKIPS";

/// The objects of the parent test the child works on, read from its environment.
struct Targets {
    canary_path: String,
    tcp_addr: String,
    shm_id: libc::c_int,
    victim_pid: libc::c_long,
    scratch: CString,
}

impl Targets {
    fn from_env() -> Self {
        let number = |name: &str| {
            std::env::var(name)
                .unwrap_or_else(|_| panic!("{name} env"))
                .parse::<i64>()
                .unwrap_or_else(|_| panic!("{name} is a number"))
        };
        Self {
            canary_path: std::env::var("TESSERA_TEST_CANARY_PATH").expect("canary path env"),
            tcp_addr: std::env::var("TESSERA_TEST_TCP_ADDR").expect("tcp addr env"),
            shm_id: libc::c_int::try_from(number("TESSERA_TEST_SHM_ID")).expect("shm id fits"),
            victim_pid: libc::c_long::try_from(number("TESSERA_TEST_VICTIM_PID"))
                .expect("victim pid fits"),
            scratch: CString::new(
                std::env::var("TESSERA_TEST_SCRATCH_PATH").expect("scratch path env"),
            )
            .expect("scratch path has no NUL"),
        }
    }
}

/// What the probes returned before `apply()`.
struct Baseline {
    /// Probes whose native errno is already `EPERM`: they cannot show the filter.
    skipped: Vec<&'static str>,
    /// Probes that must turn into `EPERM` once the filter is on.
    discriminating: Vec<Probe>,
    clone3_native: Result<i32, libc::c_long>,
}

/// Body executed only in the isolated child process.
pub(super) fn run_child_probe() {
    let targets = Targets::from_env();

    assert_unhardened_baseline(&targets);
    let baseline = probe_baseline();

    // Keep an already-open file handle across the sandbox boundary to prove
    // pre-existing descriptors survive while new opens are denied.
    let mut inherited_file =
        File::open(&targets.canary_path).expect("open inherited file before sandbox");
    // The parent's SysV segment: attach it BEFORE hardening, so the attacks after
    // `apply()` are known to hit a live, attachable object.
    attach_shm_before_hardening(targets.shm_id);

    let report = apply_hardening();

    assert_sysv_segment_denied(targets.shm_id);
    assert_files_network_and_exec_denied(&targets, &report, &mut inherited_file);
    assert_raw_syscalls_denied(&baseline);
    assert_real_attacks_denied(&targets);
    assert_clone3_and_threads(&baseline);
    assert_skip_floor(&baseline.skipped);

    // Complete marker consumed by the parent assertion; the count is the final message.
    println!("CHILD_PROBE_OK skipped={}", baseline.skipped.len());
}

/// Baseline checks BEFORE hardening: prove every check below would otherwise
/// SUCCEED or fail with an error OTHER THAN EPERM. If these fail, the sandbox
/// test would be vacuous.
fn assert_unhardened_baseline(targets: &Targets) {
    let mut pre_check_file =
        File::open(&targets.canary_path).expect("baseline: open canary must work");
    let mut buf = String::new();
    pre_check_file
        .read_to_string(&mut buf)
        .expect("baseline: read canary must work");
    assert_eq!(buf, "canary content\n");

    let pre_udp = UdpSocket::bind("127.0.0.1:0");
    assert!(
        pre_udp.is_ok(),
        "baseline: udp bind must work before hardening"
    );

    let pre_tcp = TcpStream::connect(&targets.tcp_addr);
    assert!(
        pre_tcp.is_ok(),
        "baseline: tcp connect must work before hardening"
    );

    // Probing socket with invalid protocol gives EPROTONOSUPPORT or
    // EINVAL, never EPERM, before seccomp is installed.
    let raw_socket_pre = raw_syscall(
        libc::SYS_socket,
        libc::AF_INET as _,
        libc::SOCK_DGRAM as _,
        9999,
    );
    assert!(
        raw_socket_pre.is_ok_and(|e| e != libc::EPERM),
        "baseline: raw SYS_socket must not return EPERM pre-hardening: {raw_socket_pre:?}"
    );

    // Probing execve against an existing path with invalid args gives
    // EFAULT or ENOEXEC, never EPERM.
    let raw_execve_pre = raw_syscall(libc::SYS_execve, 0, 0, 0);
    assert!(
        raw_execve_pre.is_ok_and(|e| e != libc::EPERM),
        "baseline: raw SYS_execve must not return EPERM pre-hardening: {raw_execve_pre:?}"
    );
}

/// Baseline for the deny-list probes: a probe whose native errno is already
/// EPERM (e.g. userfaultfd with vm.unprivileged_userfaultfd=0, or a container
/// seccomp profile) would pass without our filter, so it is skipped loudly.
fn probe_baseline() -> Baseline {
    let mut skipped = Vec::new();
    let mut discriminating = Vec::new();
    for probe in PROBES.iter().chain(SYSV_PROBES) {
        let (name, nr, [a1, a2, a3]) = *probe;
        if raw_syscall(nr, a1, a2, a3) == Ok(libc::EPERM) {
            println!("SKIP {name}: already returns EPERM natively; it cannot show the filter");
            skipped.push(name);
        } else {
            discriminating.push(*probe);
        }
    }
    // clone3 hides its flags in a struct seccomp cannot read, so it gets ENOSYS
    // (asserted after hardening). A kernel without clone3 already does.
    let clone3_native = raw_syscall(libc::SYS_clone3, 0, 0, 0);
    if clone3_native == Ok(libc::ENOSYS) {
        println!("SKIP clone3: already returns ENOSYS natively; it cannot show the filter");
        skipped.push("clone3");
    }
    Baseline {
        skipped,
        discriminating,
        clone3_native,
    }
}

fn attach_shm_before_hardening(shm_id: libc::c_int) {
    // SAFETY: plain syscall wrapper; the id is the parent's live segment.
    let addr = unsafe { libc::shmat(shm_id, std::ptr::null(), 0) };
    assert_ne!(
        addr,
        (-1isize) as *mut libc::c_void,
        "baseline: shmat must attach before hardening"
    );
    // SAFETY: `addr` maps the 4096-byte segment just attached read-write.
    unsafe {
        *(addr as *mut u8) = 42;
        libc::shmdt(addr);
    }
}

/// Applies the hardening under test, then asserts the report fields and
/// inspects kernel no_new_privs directly.
fn apply_hardening() -> HardeningReport {
    let report = hardening::apply().expect("hardening::apply inside child");
    assert!(
        report.no_new_privs,
        "report.no_new_privs must be true after apply()"
    );
    // SAFETY: prctl PR_GET_NO_NEW_PRIVS takes 0 arguments and returns 1 when set.
    let kernel_nnp = unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) };
    assert_eq!(
        kernel_nnp, 1,
        "PR_GET_NO_NEW_PRIVS must return 1 in the running process"
    );
    report
}

/// SysV IPC: the parent's segment must no longer be attachable nor removable.
fn assert_sysv_segment_denied(shm_id: libc::c_int) {
    // Before the deny-list covered `shmat` this attached and read back 42.
    // SAFETY: `shm_id` is a live segment owned by the parent; the attach is
    // read-only and detached at once.
    let attached = unsafe { libc::shmat(shm_id, std::ptr::null(), libc::SHM_RDONLY) };
    let shmat_errno = std::io::Error::last_os_error().raw_os_error();
    let leaked = (attached as isize != -1).then(|| {
        // SAFETY: the attach succeeded, so `attached` points at the 4096-byte segment.
        let byte = unsafe { *attached.cast::<u8>() };
        // SAFETY: detaches the mapping attached just above.
        unsafe { libc::shmdt(attached) };
        byte
    });
    assert!(
        leaked.is_none() && shmat_errno == Some(libc::EPERM),
        "shmat after hardening must fail with EPERM; attached and read {leaked:?}, errno {shmat_errno:?}"
    );
    // Ids are enumerable, so `shmctl` reaches any segment of the uid. Natively
    // `IPC_RMID` destroys it: the parent reads back that it survived.
    // SAFETY: the segment is the parent's; a leaked call removes only it.
    let rmid = unsafe { libc::shmctl(shm_id, libc::IPC_RMID, std::ptr::null_mut()) };
    let rmid_errno = std::io::Error::last_os_error().raw_os_error();
    assert!(
        rmid == -1 && rmid_errno == Some(libc::EPERM),
        "shmctl(IPC_RMID) after hardening must fail with EPERM; got {rmid}, errno {rmid_errno:?}"
    );
}

/// Landlock and seccomp through the std wrappers, which cannot tell the two
/// layers apart (both read as `PermissionDenied`).
fn assert_files_network_and_exec_denied(
    targets: &Targets,
    report: &HardeningReport,
    inherited_file: &mut File,
) {
    // 1. Landlock filesystem deny: fresh File::open outside allow-list MUST fail with PermissionDenied.
    let fs_err =
        File::open(&targets.canary_path).expect_err("new File::open must be denied by Landlock");
    assert_eq!(
        fs_err.kind(),
        std::io::ErrorKind::PermissionDenied,
        "expected PermissionDenied for file open, got: {fs_err:?}"
    );

    // 2. Already-open descriptor remains fully readable.
    let mut inherited_buf = String::new();
    inherited_file
        .read_to_string(&mut inherited_buf)
        .expect("inherited pre-opened file descriptor must remain readable");
    assert_eq!(inherited_buf, "canary content\n");

    // 3. Seccomp-BPF socket deny: UDP socket creation MUST fail with PermissionDenied (EPERM).
    let udp_err =
        UdpSocket::bind("127.0.0.1:0").expect_err("UDP socket creation must be denied by seccomp");
    assert_eq!(
        udp_err.kind(),
        std::io::ErrorKind::PermissionDenied,
        "expected PermissionDenied for UDP bind, got: {udp_err:?}"
    );

    // 4. Landlock network deny: TCP connect MUST fail if Landlock ABI >= 4.
    if report.effective_abi.unwrap_or(0) >= 4 {
        let tcp_err = TcpStream::connect(&targets.tcp_addr)
            .expect_err("TCP connect must be denied by Landlock (ABI >= 4)");
        assert_eq!(
            tcp_err.kind(),
            std::io::ErrorKind::PermissionDenied,
            "expected PermissionDenied for TCP connect, got: {tcp_err:?}"
        );
    }

    // 5. Seccomp-BPF exec deny: child process spawn MUST fail with PermissionDenied (EPERM).
    let exec_err = Command::new("/bin/sh")
        .arg("-c")
        .arg("exit 0")
        .spawn()
        .expect_err("process spawn (execve) must be denied by seccomp");
    assert_eq!(
        exec_err.kind(),
        std::io::ErrorKind::PermissionDenied,
        "expected PermissionDenied for execve, got: {exec_err:?}"
    );
}

/// Raw syscall discrimination probes.
///
/// `Command::spawn` fails with PermissionDenied for BOTH Landlock EACCES and
/// seccomp EPERM. Probing `libc::syscall` proves that the errno is literal
/// EPERM (from the seccomp-BPF layer), not Landlock's EACCES.
fn assert_raw_syscalls_denied(baseline: &Baseline) {
    let raw_execve = raw_syscall(libc::SYS_execve, 0, 0, 0);
    assert_eq!(
        raw_execve,
        Ok(libc::EPERM),
        "raw SYS_execve must fail with EPERM (seccomp layer), got: {raw_execve:?}"
    );

    let raw_socket = raw_syscall(
        libc::SYS_socket,
        libc::AF_INET as _,
        libc::SOCK_DGRAM as _,
        0,
    );
    assert_eq!(
        raw_socket,
        Ok(libc::EPERM),
        "raw SYS_socket must fail with EPERM, got: {raw_socket:?}"
    );

    // Every probe whose native errno differs from EPERM must now return EPERM.
    for &(name, nr, [a1, a2, a3]) in &baseline.discriminating {
        let res = raw_syscall(nr, a1, a2, a3);
        assert_eq!(
            res,
            Ok(libc::EPERM),
            "SYS_{name} must be denied with EPERM by the seccomp deny-list; got {res:?}"
        );
    }

    // The fcntl rule is narrow: the commands std and QuickJS use keep working.
    // `raw_syscall` reports `Err(result)` for a call that succeeded.
    for (name, command) in [
        ("F_GETFL", libc::F_GETFL),
        ("F_SETFL", libc::F_SETFL),
        ("F_DUPFD_CLOEXEC", libc::F_DUPFD_CLOEXEC),
    ] {
        let res = raw_syscall(libc::SYS_fcntl, 0, command as _, 0);
        assert!(
            res.is_err(),
            "fcntl({name}) must stay allowed on stdin; got errno {res:?}"
        );
    }
}

/// The attacks the inert rows stand for, run for real on objects of the parent
/// test (module doc, item 8). A leak reshapes only those.
fn assert_real_attacks_denied(targets: &Targets) {
    let cpu_limit = libc::rlimit64 {
        rlim_cur: 1,
        rlim_max: 1,
    };
    let res = raw_syscall(
        libc::SYS_prlimit64,
        targets.victim_pid,
        libc::RLIMIT_CPU as _,
        std::ptr::from_ref(&cpu_limit) as libc::c_long,
    );
    assert_eq!(
        res,
        Ok(libc::EPERM),
        "prlimit64(sibling, RLIMIT_CPU, {{1, 1}}) must be denied with EPERM; got {res:?}"
    );
    // Only other pids are refused: glibc reads the caller's own stack limit with
    // `prlimit64(0, RLIMIT_STACK, ..)` when it sets up a thread.
    let own = raw_syscall(libc::SYS_prlimit64, 0, libc::RLIMIT_STACK as _, 0);
    assert!(
        own.is_err(),
        "prlimit64(0, RLIMIT_STACK) on the caller must stay allowed; got errno {own:?}"
    );

    let path = targets.scratch.as_ptr() as libc::c_long;
    let epoch = [libc::timespec {
        tv_sec: 1,
        tv_nsec: 0,
    }; 2];
    let attacks: &[Probe] = &[
        ("truncate(scratch, 0)", libc::SYS_truncate, [path, 0, 0]),
        (
            "fchmodat(scratch, 0o777)",
            libc::SYS_fchmodat,
            [libc::AT_FDCWD as _, path, 0o777],
        ),
        (
            "fchmodat2(scratch, 0o777)",
            NR_FCHMODAT2,
            [libc::AT_FDCWD as _, path, 0o777],
        ),
        (
            "utimensat(scratch, 1970)",
            libc::SYS_utimensat,
            [libc::AT_FDCWD as _, path, epoch.as_ptr() as libc::c_long],
        ),
        #[cfg(target_arch = "x86_64")]
        ("chmod(scratch, 0o777)", libc::SYS_chmod, [path, 0o777, 0]),
    ];
    for &(name, nr, [a1, a2, a3]) in attacks {
        let res = raw_syscall(nr, a1, a2, a3);
        assert_eq!(
            res,
            Ok(libc::EPERM),
            "{name} must be denied with EPERM by seccomp (Landlock answers truncate with EACCES); got {res:?}"
        );
    }
}

/// `clone3` must report ENOSYS, not EPERM: glibc retries with `clone` only on
/// ENOSYS, so EPERM would break thread creation. Prove a thread still spawns.
fn assert_clone3_and_threads(baseline: &Baseline) {
    if baseline.clone3_native != Ok(libc::ENOSYS) {
        let res = raw_syscall(libc::SYS_clone3, 0, 0, 0);
        assert_eq!(
            res,
            Ok(libc::ENOSYS),
            "SYS_clone3 must return ENOSYS; got {res:?}"
        );
    }
    std::thread::spawn(|| ())
        .join()
        .expect("a thread must still be spawnable (clone3 ENOSYS, plain clone allowed)");
}

/// A profile that already answers EPERM to most probes hides the filter from
/// them: fail loudly instead of passing a run that tested little.
fn assert_skip_floor(skipped: &[&str]) {
    assert!(
        std::env::var(ALLOW_SKIPS_ENV).is_ok_and(|v| v == "1")
            || skipped.len() <= MAX_SKIPPED_PROBES,
        "probes skipped: {} {skipped:?}, limit {MAX_SKIPPED_PROBES}; the host or container \
         already denies them, so this run cannot show the filter. \
         Set {ALLOW_SKIPS_ENV}=1 to accept that.",
        skipped.len()
    );
}
