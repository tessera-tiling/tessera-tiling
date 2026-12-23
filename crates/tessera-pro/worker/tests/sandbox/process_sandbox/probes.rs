// SPDX-License-Identifier: Elastic-2.0
//! The deny-listed syscalls the sandbox test probes raw, and the numbers they need.

/// A deny-listed syscall probed raw, as `(name, number, args)`.
pub(super) type Probe = (&'static str, libc::c_long, [libc::c_long; 3]);

/// `fcntl` commands libc does not export for gnu targets
/// (`include/uapi/asm-generic/fcntl.h`, the values of every arch the worker runs on).
const F_SETSIG: libc::c_long = 10;
const F_SETOWN_EX: libc::c_long = 15;

/// Syscalls newer than the `libc` 0.2.191 tables on some arch: `fchmodat2`
/// outside x86, `setxattrat`, `removexattrat` and `file_setattr` everywhere. One number on every
/// arch the worker runs on (`common` in the kernel's `scripts/syscall.tbl`,
/// `include/uapi/asm-generic/unistd.h`). Written apart from the implementation's
/// copies, so a wrong one there cannot also make its probe pass.
pub(super) const NR_FCHMODAT2: libc::c_long = 452;
const NR_SETXATTRAT: libc::c_long = 463;
const NR_REMOVEXATTRAT: libc::c_long = 466;
const NR_FILE_SETATTR: libc::c_long = 469;
/// A SysV IPC key that does not correspond to an existing segment.
const SYSV_ABSENT_KEY: libc::c_long = 0x7e55_0001;

/// Deny-listed syscalls probed raw, as `(name, number, args)`. With these
/// arguments each is inert natively, so running it before `apply()` is safe:
/// most fail (`EINVAL`, `EFAULT`, `EBADF`, ...) but a few succeed as no-ops
/// (`kill(0, 0)`, `unshare(0)`, `fcntl` F_SETOWN/F_SETSIG on stdin). `ptrace`
/// uses request 1 (PEEKTEXT, ESRCH on pid 0): request 0 is PTRACE_TRACEME,
/// which would succeed and trace this process.
pub(super) const PROBES: &[Probe] = &[
    ("execveat", libc::SYS_execveat, [-1, 0, 0]),
    (
        "socketpair",
        libc::SYS_socketpair,
        [libc::AF_UNIX as _, libc::SOCK_STREAM as _, 0],
    ),
    ("io_uring_setup", libc::SYS_io_uring_setup, [0, 0, 0]),
    ("io_uring_enter", libc::SYS_io_uring_enter, [0, 0, 0]),
    ("io_uring_register", libc::SYS_io_uring_register, [0, 0, 0]),
    ("ptrace", libc::SYS_ptrace, [1, 0, 0]),
    ("process_vm_readv", libc::SYS_process_vm_readv, [0, 0, 0]),
    ("process_vm_writev", libc::SYS_process_vm_writev, [0, 0, 0]),
    ("kcmp", libc::SYS_kcmp, [0, 0, 0]),
    ("pidfd_open", libc::SYS_pidfd_open, [0, 0, 0]),
    ("pidfd_getfd", libc::SYS_pidfd_getfd, [0, 0, 0]),
    ("memfd_create", libc::SYS_memfd_create, [0, 0, 0]),
    ("bpf", libc::SYS_bpf, [0, 0, 0]),
    ("perf_event_open", libc::SYS_perf_event_open, [0, 0, 0]),
    ("userfaultfd", libc::SYS_userfaultfd, [0, 0, 0]),
    ("keyctl", libc::SYS_keyctl, [0, 0, 0]),
    // Signals: with signal 0 and null infos nothing is ever delivered natively.
    ("kill", libc::SYS_kill, [0, 0, 0]),
    ("tkill", libc::SYS_tkill, [0, 0, 0]),
    ("tgkill", libc::SYS_tgkill, [0, 0, 0]),
    ("rt_sigqueueinfo", libc::SYS_rt_sigqueueinfo, [0, 0, 0]),
    ("rt_tgsigqueueinfo", libc::SYS_rt_tgsigqueueinfo, [0, 0, 0]),
    ("pidfd_send_signal", libc::SYS_pidfd_send_signal, [0, 0, 0]),
    // The kernel signals the owner of an fd on I/O, so these `fcntl` commands
    // reach the daemon without any `kill` syscall. They are inert natively on
    // stdin (/dev/null): F_SETOWN(0) clears the owner, F_SETSIG(0) restores
    // SIGIO, F_SETOWN_EX(NULL) is EFAULT. Bit 32 of the command is truncated by
    // the kernel (still F_SETOWN), so the `Dword` match must see through it.
    (
        "fcntl(F_SETOWN)",
        libc::SYS_fcntl,
        [0, libc::F_SETOWN as _, 0],
    ),
    ("fcntl(F_SETSIG)", libc::SYS_fcntl, [0, F_SETSIG, 0]),
    ("fcntl(F_SETOWN_EX)", libc::SYS_fcntl, [0, F_SETOWN_EX, 0]),
    #[cfg(target_pointer_width = "64")]
    (
        "fcntl(F_SETOWN | 1 << 32)",
        libc::SYS_fcntl,
        [0, (1 << 32) | libc::F_SETOWN as libc::c_long, 0],
    ),
    // `prlimit64` rewrites another process's limits (`RLIMIT_CPU` ends in
    // SIGKILL, `RLIMIT_NOFILE` or `RLIMIT_AS` hang it); only pid 0, the caller,
    // stays open. A pid above `pid_max` is ESRCH natively, so the row is inert,
    // and only the filter turns it into EPERM.
    (
        "prlimit64(pid != 0)",
        libc::SYS_prlimit64,
        [i32::MAX as _, libc::RLIMIT_CPU as _, 0],
    ),
    // Inode metadata by path, which no Landlock ABI covers (`truncate` only from
    // ABI 3). Null paths keep each row inert: EFAULT, or ENOSYS on a kernel
    // without the call, never EPERM.
    ("truncate", libc::SYS_truncate, [0, 0, 0]),
    ("fchmodat", libc::SYS_fchmodat, [libc::AT_FDCWD as _, 0, 0]),
    ("fchmodat2", NR_FCHMODAT2, [libc::AT_FDCWD as _, 0, 0]),
    ("fchownat", libc::SYS_fchownat, [libc::AT_FDCWD as _, 0, 0]),
    (
        "utimensat",
        libc::SYS_utimensat,
        [libc::AT_FDCWD as _, 0, 0],
    ),
    ("setxattr", libc::SYS_setxattr, [0, 0, 0]),
    ("lsetxattr", libc::SYS_lsetxattr, [0, 0, 0]),
    ("removexattr", libc::SYS_removexattr, [0, 0, 0]),
    ("lremovexattr", libc::SYS_lremovexattr, [0, 0, 0]),
    ("setxattrat", NR_SETXATTRAT, [libc::AT_FDCWD as _, 0, 0]),
    (
        "removexattrat",
        NR_REMOVEXATTRAT,
        [libc::AT_FDCWD as _, 0, 0],
    ),
    ("file_setattr", NR_FILE_SETATTR, [libc::AT_FDCWD as _, 0, 0]),
    // Only x86_64 has the entry points that predate the `*at` calls.
    #[cfg(target_arch = "x86_64")]
    ("chmod", libc::SYS_chmod, [0, 0, 0]),
    #[cfg(target_arch = "x86_64")]
    ("chown", libc::SYS_chown, [0, 0, 0]),
    #[cfg(target_arch = "x86_64")]
    ("lchown", libc::SYS_lchown, [0, 0, 0]),
    #[cfg(target_arch = "x86_64")]
    ("utime", libc::SYS_utime, [0, 0, 0]),
    #[cfg(target_arch = "x86_64")]
    ("utimes", libc::SYS_utimes, [0, 0, 0]),
    #[cfg(target_arch = "x86_64")]
    (
        "futimesat",
        libc::SYS_futimesat,
        [libc::AT_FDCWD as _, 0, 0],
    ),
    // Namespaces and keyrings.
    ("unshare", libc::SYS_unshare, [0, 0, 0]),
    ("setns", libc::SYS_setns, [-1, 0, 0]),
    ("add_key", libc::SYS_add_key, [0, 0, 0]),
    ("request_key", libc::SYS_request_key, [0, 0, 0]),
    // `clone` stays open for threads but not with CLONE_NEW*. CLONE_THREAD
    // without CLONE_SIGHAND makes the kernel answer EINVAL before it creates
    // anything, so the native baseline never spawns a task.
    (
        "clone(NEWNS)",
        libc::SYS_clone,
        [(libc::CLONE_NEWNS | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWCGROUP)",
        libc::SYS_clone,
        [(libc::CLONE_NEWCGROUP | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWUTS)",
        libc::SYS_clone,
        [(libc::CLONE_NEWUTS | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWIPC)",
        libc::SYS_clone,
        [(libc::CLONE_NEWIPC | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWUSER)",
        libc::SYS_clone,
        [(libc::CLONE_NEWUSER | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWPID)",
        libc::SYS_clone,
        [(libc::CLONE_NEWPID | libc::CLONE_THREAD) as _, 0, 0],
    ),
    (
        "clone(NEWNET)",
        libc::SYS_clone,
        [(libc::CLONE_NEWNET | libc::CLONE_THREAD) as _, 0, 0],
    ),
    // The x32 ABI aliases syscall numbers with bit 0x4000_0000; the
    // leading BPF guard must refuse an x32 `socket`.
    #[cfg(target_arch = "x86_64")]
    (
        "x32_socket",
        libc::SYS_socket | 0x4000_0000,
        [libc::AF_INET as _, libc::SOCK_DGRAM as _, 0],
    ),
    // POSIX queues by name: a null name is EFAULT natively.
    ("mq_open", libc::SYS_mq_open, [0, 0, 0]),
    ("mq_unlink", libc::SYS_mq_unlink, [0, 0, 0]),
];

/// SysV IPC: ids are enumerable, so every call is probed, not only the ones
/// that hand out an id. Id -1 (or an absent key) makes each inert natively
/// (`ENOENT`/`EINVAL`/`EFAULT`); only seccomp-BPF turns them into EPERM.
/// The cfg matches `apply_seccomp`: libc has these numbers on these arches only.
#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
))]
pub(super) const SYSV_PROBES: &[Probe] = &[
    ("shmget", libc::SYS_shmget, [SYSV_ABSENT_KEY, 0, 0]),
    ("shmat", libc::SYS_shmat, [-1, 0, 0]),
    ("shmctl", libc::SYS_shmctl, [-1, libc::IPC_STAT as _, 0]),
    ("shmdt", libc::SYS_shmdt, [0, 0, 0]),
    ("msgget", libc::SYS_msgget, [SYSV_ABSENT_KEY, 0, 0]),
    ("msgctl", libc::SYS_msgctl, [-1, libc::IPC_STAT as _, 0]),
    ("msgsnd", libc::SYS_msgsnd, [-1, 0, 0]),
    ("msgrcv", libc::SYS_msgrcv, [-1, 0, 0]),
    ("semget", libc::SYS_semget, [SYSV_ABSENT_KEY, 0, 0]),
    ("semctl", libc::SYS_semctl, [-1, 0, libc::IPC_STAT as _]),
    ("semop", libc::SYS_semop, [-1, 0, 0]),
    ("semtimedop", libc::SYS_semtimedop, [-1, 0, 0]),
];
/// No SysV numbers in libc on the other arches: nothing to probe.
#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
)))]
pub(super) const SYSV_PROBES: &[Probe] = &[];
