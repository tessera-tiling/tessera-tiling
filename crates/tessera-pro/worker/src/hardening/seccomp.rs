// SPDX-License-Identifier: Elastic-2.0
//! The seccomp-BPF deny-list.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch, apply_filter,
};

use super::{FILTER_COUNT, HardeningError};

/// SysV IPC. Ids are not capabilities: they are integers of the IPC namespace,
/// enumerable with `shmctl(SHM_STAT)`, `msgctl(MSG_STAT)` and `semctl(SEM_STAT)`,
/// so denying only `*get`/`shmat` leaves `shmctl(IPC_SET/IPC_RMID)`, `msgsnd`,
/// `msgrcv`, `semop` and `semctl` working on the user's other objects (X11
/// MIT-SHM segments included). The worker uses none of them. On i686, ppc64 and
/// s390x libc exposes only the `ipc` multiplexer, not these numbers, so the list
/// is empty on every arch `TargetArch` does not accept; those fail closed in
/// `apply` before reaching it. The two definitions are a cfg/cfg-not pair: the
/// `libc::SYS_*` constants do not exist off these three architectures.
#[cfg(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
))]
const SYSV_IPC: &[libc::c_long] = &[
    libc::SYS_shmget,
    libc::SYS_shmat,
    libc::SYS_shmctl,
    libc::SYS_shmdt,
    libc::SYS_msgget,
    libc::SYS_msgctl,
    libc::SYS_msgsnd,
    libc::SYS_msgrcv,
    libc::SYS_semget,
    libc::SYS_semctl,
    libc::SYS_semop,
    libc::SYS_semtimedop,
];
#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
)))]
const SYSV_IPC: &[libc::c_long] = &[];

/// Syscalls refused whatever their arguments.
const DENIED_SYSCALLS: &[libc::c_long] = &[
    // Socket-family creation (closes UDP and raw socket gap on older Landlock ABIs).
    libc::SYS_socket,
    libc::SYS_socketpair,
    // Process execution.
    libc::SYS_execve,
    libc::SYS_execveat,
    // Asynchronous I/O; IORING_OP_SOCKET creates sockets without SYS_socket.
    libc::SYS_io_uring_setup,
    libc::SYS_io_uring_enter,
    libc::SYS_io_uring_register,
    // SysV IPC: see `SYSV_IPC`.
    // POSIX message queues share the IPC namespace by name: `mq_open` reaches the
    // user's other queues and `mq_unlink` deletes them. `mq_timedsend` and friends
    // need a descriptor only `mq_open` returns, so they stay open.
    libc::SYS_mq_open,
    libc::SYS_mq_unlink,
    // Cross-process tracing and memory access (protects the parent daemon).
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
    libc::SYS_kcmp,
    // Signals: the worker never signals anything. Without Landlock's
    // Scope::Signal (ABI 6, Linux 6.12) these would let it kill the daemon.
    // The `fcntl` owner/signal commands, the other way to signal it, are
    // refused in `fcntl_signal_rules`.
    // abort() ends in SIGSEGV (tgkill: EPERM); the client classifies by EOF, not exit status.
    libc::SYS_kill,
    libc::SYS_tkill,
    libc::SYS_tgkill,
    libc::SYS_rt_sigqueueinfo,
    libc::SYS_rt_tgsigqueueinfo,
    libc::SYS_pidfd_send_signal,
    // Descriptors and memory handles.
    libc::SYS_pidfd_open,
    libc::SYS_pidfd_getfd,
    libc::SYS_memfd_create,
    // Kernel instrumentation and introspection.
    libc::SYS_bpf,
    libc::SYS_perf_event_open,
    libc::SYS_userfaultfd,
    libc::SYS_keyctl,
    // User/mount namespaces (Landlock already refuses mounts; without a
    // namespace there is no capability for the new mount API either).
    libc::SYS_unshare,
    libc::SYS_setns,
    // Kernel keyrings (`request_key` can trigger usermode upcalls).
    libc::SYS_add_key,
    libc::SYS_request_key,
    // Inode metadata by path. No Landlock ABI has an access right for mode,
    // owner, timestamps or extended attributes, and `truncate` is covered
    // only from ABI 3 (Linux 6.2); the worker calls none of them. Their
    // descriptor forms (`ftruncate`, `fchmod`, `fchown`, `fsetxattr`,
    // `fremovexattr`) stay open: it holds pipes only.
    libc::SYS_truncate,
    libc::SYS_fchmodat,
    NR_FCHMODAT2,
    libc::SYS_fchownat,
    libc::SYS_utimensat,
    libc::SYS_setxattr,
    libc::SYS_lsetxattr,
    libc::SYS_removexattr,
    libc::SYS_lremovexattr,
    NR_SETXATTRAT,
    NR_REMOVEXATTRAT,
    NR_FILE_SETATTR,
    // Only x86_64 has the entry points that predate the `*at` calls.
    #[cfg(target_arch = "x86_64")]
    libc::SYS_chmod,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_chown,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_lchown,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_utime,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_utimes,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_futimesat,
];

/// Syscalls newer than the `libc` 0.2.191 tables on some arch: `fchmodat2`
/// outside x86, `setxattrat` and `removexattrat` everywhere. One number on every
/// arch seccompiler targets (`common` in the kernel's `scripts/syscall.tbl`,
/// `include/uapi/asm-generic/unistd.h` for aarch64 and riscv64).
const NR_FCHMODAT2: libc::c_long = 452;
const NR_SETXATTRAT: libc::c_long = 463;
const NR_REMOVEXATTRAT: libc::c_long = 466;
const NR_FILE_SETATTR: libc::c_long = 469;

/// `include/uapi/asm-generic/fcntl.h`, shared by every arch seccompiler targets
/// (x86_64, aarch64, riscv64). `libc` exports `F_SETOWN` but not these two.
const F_SETSIG: libc::c_int = 10;
const F_SETOWN_EX: libc::c_int = 15;

/// Installs the `FILTER_COUNT` seccomp filters on the calling process.
pub(super) fn apply() -> Result<(), HardeningError> {
    let arch = seccomp_target_arch(std::env::consts::ARCH)?;
    for filter in &build_filters(arch)? {
        apply_filter(filter)?;
    }
    Ok(())
}

/// Resolves the architecture the seccomp BPF compiler must target.
///
/// seccompiler ships a BPF compiler for x86_64, aarch64 and riscv64 only. On
/// every other architecture there is no filter to install, so the worker must
/// refuse to evaluate scripts rather than run them without the deny-list. The
/// failure is typed, so the caller reports it as an unavailable sandbox instead
/// of a compilation accident.
fn seccomp_target_arch(arch: &str) -> Result<TargetArch, HardeningError> {
    TargetArch::try_from(arch).map_err(|_| HardeningError::UnsupportedArchitecture {
        arch: arch.to_owned(),
    })
}

/// The `clone3` filter followed by the deny-list filter.
fn build_filters(arch: TargetArch) -> Result<[BpfProgram; FILTER_COUNT as usize], HardeningError> {
    // `clone3` takes its flags from a struct seccomp cannot inspect. ENOSYS (not
    // EPERM) makes glibc >= 2.34 fall back to the filtered `clone` for threads
    // (`__clone_internal` retries only on ENOSYS). Seccompiler allows one match
    // action per filter, hence a second filter; the kernel applies both.
    let clone3 = compile(
        BTreeMap::from([(libc::SYS_clone3, Vec::new())]),
        libc::ENOSYS,
        arch,
    )?;
    Ok([clone3, build_filter(arch)?])
}

/// The deny-list filter: default Allow, EPERM on a match.
fn build_filter(arch: TargetArch) -> Result<BpfProgram, HardeningError> {
    // Only the x86_64 x32 guard mutates the program.
    #[cfg_attr(not(target_arch = "x86_64"), allow(unused_mut))]
    let mut program = compile(deny_list_rules()?, libc::EPERM, arch)?;
    #[cfg(target_arch = "x86_64")]
    program.splice(0..0, super::x32_guard::rules());
    Ok(program)
}

fn deny_list_rules() -> Result<BTreeMap<libc::c_long, Vec<SeccompRule>>, HardeningError> {
    let mut rules = BTreeMap::new();
    for &nr in DENIED_SYSCALLS.iter().chain(SYSV_IPC) {
        // Empty conditions vector = match all invocations of this syscall.
        add_rules(&mut rules, nr, Vec::new());
    }

    // Threads stay possible: `clone` is refused only with a CLONE_NEW* flag, so
    // the worker cannot create a user namespace and gain namespaced capabilities.
    add_rules(&mut rules, libc::SYS_clone, new_namespace_rules()?);

    // `F_SETOWN`/`F_SETOWN_EX` aim the SIGIO an inherited pipe raises at any
    // process of the worker's uid and `F_SETSIG` picks the signal, so they reach
    // the daemon without a `kill` syscall (`O_ASYNC` alone signals nobody without
    // an owner). `ioctl(FIOSETOWN)` is the same knob but needs a socket or tty:
    // the worker's pipes answer ENOTTY and it cannot create sockets. The other
    // `fcntl` commands stay open: std and QuickJS use `F_GETFL`, `F_SETFL` and
    // `F_DUPFD_CLOEXEC`.
    add_rules(&mut rules, libc::SYS_fcntl, fcntl_signal_rules()?);

    // `prlimit64` rewrites the limits of any process of the worker's uid, the
    // daemon (its parent) included: `RLIMIT_CPU` ends in SIGXCPU and SIGKILL,
    // `RLIMIT_FSIZE` in SIGXFSZ, `RLIMIT_NOFILE` or `RLIMIT_AS` hang it. Landlock
    // never mediates it and the kernel raises those signals itself, so denying
    // the `kill` family does not reach them. Pid 0, the caller, stays open:
    // glibc's `getrlimit` and thread setup use `prlimit64(0, RLIMIT_STACK, ..)`.
    add_rules(
        &mut rules,
        libc::SYS_prlimit64,
        other_process_prlimit_rules()?,
    );
    Ok(rules)
}

/// Compiles `rules` into a filter that answers matches with `errno` and allows
/// everything else.
fn compile(
    rules: BTreeMap<libc::c_long, Vec<SeccompRule>>,
    errno: i32,
    arch: TargetArch,
) -> Result<BpfProgram, HardeningError> {
    let filter = SeccompFilter::new(
        rules,
        SeccompAction::Allow,
        SeccompAction::Errno(errno as u32),
        arch,
    )?;
    Ok(filter.try_into()?)
}

/// Registers the rule chain of `nr`. `BTreeMap::insert` would silently replace an
/// earlier chain for the same syscall, and the later one is not always the
/// stricter, so a duplicate is a programming error that fails loudly.
fn add_rules(
    rules: &mut BTreeMap<libc::c_long, Vec<SeccompRule>>,
    nr: libc::c_long,
    chain: Vec<SeccompRule>,
) {
    assert!(
        rules.insert(nr, chain).is_none(),
        "seccomp rules for syscall {nr} are defined twice; one would silently replace the other"
    );
}

/// One rule per namespace-creating `clone` flag (`MaskedEq` is an equality, so
/// the flags cannot share a rule). `Dword`: the kernel reads only the low 32
/// bits of `clone`'s flags. `CLONE_NEWTIME` overlaps `CSIGNAL` and is reachable
/// only through `unshare`/`clone3`, both denied.
fn new_namespace_rules() -> Result<Vec<SeccompRule>, HardeningError> {
    [
        libc::CLONE_NEWNS,
        libc::CLONE_NEWCGROUP,
        libc::CLONE_NEWUTS,
        libc::CLONE_NEWIPC,
        libc::CLONE_NEWUSER,
        libc::CLONE_NEWPID,
        libc::CLONE_NEWNET,
    ]
    .into_iter()
    .map(|flag| {
        let flag = flag as u64;
        let condition = SeccompCondition::new(
            0,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::MaskedEq(flag),
            flag,
        )?;
        Ok(SeccompRule::new(vec![condition])?)
    })
    .collect()
}

/// One rule per `fcntl` command that aims an async-I/O signal at a process. The
/// command is `fcntl`'s second argument and an `int`, so `Dword`: the kernel
/// truncates it to 32 bits and `0x1_0000_0008` still means `F_SETOWN`.
fn fcntl_signal_rules() -> Result<Vec<SeccompRule>, HardeningError> {
    [libc::F_SETOWN, F_SETOWN_EX, F_SETSIG]
        .into_iter()
        .map(|command| {
            let condition = SeccompCondition::new(
                1,
                SeccompCmpArgLen::Dword,
                SeccompCmpOp::Eq,
                command as u64,
            )?;
            Ok(SeccompRule::new(vec![condition])?)
        })
        .collect()
}

/// `prlimit64` is refused for every pid but 0, the caller. The pid is the first
/// argument and a `pid_t` (`int`), so `Dword`: the kernel truncates it to 32
/// bits, `1 << 32` still means the caller and `(1 << 32) | pid` still means `pid`.
fn other_process_prlimit_rules() -> Result<Vec<SeccompRule>, HardeningError> {
    let other_pid = SeccompCondition::new(0, SeccompCmpArgLen::Dword, SeccompCmpOp::Ne, 0)?;
    Ok(vec![SeccompRule::new(vec![other_pid])?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "defined twice")]
    fn a_second_rule_chain_for_one_syscall_panics_instead_of_replacing_the_first() {
        let mut rules = BTreeMap::new();
        add_rules(&mut rules, libc::SYS_clone, Vec::new());
        add_rules(
            &mut rules,
            libc::SYS_clone,
            new_namespace_rules().expect("clone rules"),
        );
    }

    /// An architecture seccompiler has no BPF compiler for cannot install the
    /// deny-list, so the worker must fail closed with a typed error instead of
    /// running scripts without the filter.
    #[test]
    fn an_architecture_without_a_seccomp_compiler_is_refused_with_a_typed_error() {
        for arch in ["x86_64", "aarch64", "riscv64"] {
            assert!(
                seccomp_target_arch(arch).is_ok(),
                "{arch} must have a seccomp BPF compiler"
            );
        }
        for arch in ["powerpc64le", "s390x", "i686"] {
            assert!(
                matches!(
                    seccomp_target_arch(arch),
                    Err(HardeningError::UnsupportedArchitecture { .. })
                ),
                "{arch} must fail closed with a typed error"
            );
        }
    }
}
