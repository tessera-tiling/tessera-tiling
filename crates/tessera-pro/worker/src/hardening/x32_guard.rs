// SPDX-License-Identifier: Elastic-2.0
//! The x86_64 x32 ABI guard prepended to the seccomp deny-list.
//!
//! The kernel passes x32 syscalls to BPF with `AUDIT_ARCH_X86_64` and the
//! `0x4000_0000` bit set on `nr`. Because seccompiler matches exact syscall
//! numbers and defaults to Allow, every x32 call (including x32 socket and
//! execve) would otherwise bypass the deny-list on kernels with
//! `CONFIG_X86_X32_ABI=y`.

#![forbid(unsafe_code)]

const BPF_LD: u16 = 0x00;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JMP: u16 = 0x05;
const BPF_JGE: u16 = 0x30;
const BPF_K: u16 = 0x00;
const BPF_RET: u16 = 0x06;
const X32_SYSCALL_BIT: u32 = 0x4000_0000;
const SECCOMP_DATA_NR_OFFSET: u32 = 0;
const RET_EPERM: u32 = libc::SECCOMP_RET_ERRNO | (libc::EPERM as u32 & libc::SECCOMP_RET_DATA);

/// The instructions to splice at the head of the deny-list program.
///
/// Prepending to a `BpfProgram` is safe because seccompiler's generated jumps
/// are all relative forward jumps inside the rule table, and this block
/// terminates in an absolute `ret ERRNO(EPERM)` or falls through (`jf=0`) to the
/// original arch-validation prologue.
pub(super) fn rules() -> [seccompiler::sock_filter; 3] {
    [
        // 0: A = seccomp_data.nr
        seccompiler::sock_filter {
            code: BPF_LD | BPF_W | BPF_ABS,
            jt: 0,
            jf: 0,
            k: SECCOMP_DATA_NR_OFFSET,
        },
        // 1: if (A >= 0x4000_0000) then PC += 0 (next) else PC += 1 (skip ret)
        seccompiler::sock_filter {
            code: BPF_JMP | BPF_JGE | BPF_K,
            jt: 0,
            jf: 1,
            k: X32_SYSCALL_BIT,
        },
        // 2: return EPERM
        seccompiler::sock_filter {
            code: BPF_RET | BPF_K,
            jt: 0,
            jf: 0,
            k: RET_EPERM,
        },
    ]
}
