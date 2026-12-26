// SPDX-License-Identifier: Elastic-2.0
//! The pipe's security descriptor is installed atomically at creation.
use super::{IpcError, pipe_policy::PipePolicy};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use tokio::net::windows::named_pipe::{NamedPipeServer, PipeMode, ServerOptions};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Pipes::{
    GetNamedPipeClientProcessId, GetNamedPipeClientSessionId, GetNamedPipeServerSessionId,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

pub type Stream = NamedPipeServer;

fn current_session() -> io::Result<u32> {
    let mut session = 0;
    // SAFETY: session points to a writable DWORD.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.map_err(io::Error::from)?;
    Ok(session)
}

pub(crate) fn verify_server_session(pipe: &impl AsRawHandle) -> io::Result<()> {
    let mut session = 0;
    // SAFETY: the connected client handle is borrowed and the output is writable.
    unsafe { GetNamedPipeServerSessionId(HANDLE(pipe.as_raw_handle()), &mut session)? };
    super::pipe_policy::check_session(current_session()?, session)
}

pub fn endpoint() -> Result<PathBuf, IpcError> {
    let session = current_session()?;
    Ok(format!(r"\\.\pipe\tessera-mcp-{session}").into())
}

struct Descriptor(PSECURITY_DESCRIPTOR);
impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: both descriptor constructors return a unique LocalAlloc allocation.
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

fn sid_text(sid: PSID) -> io::Result<String> {
    if sid.0.is_null() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut text = PWSTR::null();
    // SAFETY: the caller keeps the token buffer or security descriptor alive.
    // The returned terminated SID string belongs to us until LocalFree.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)?;
        let result = text.to_string().map_err(io::Error::other);
        LocalFree(Some(HLOCAL(text.0.cast())));
        result
    }
}

pub(crate) fn current_user() -> io::Result<String> {
    let mut token = HANDLE::default();
    // TOKEN_USER followed by the SID (at most SECURITY_MAX_SID_SIZE, 68 bytes).
    let mut buffer = [0u64; 16];
    let mut used = 0;
    // SAFETY: token is the process token, closed once even on query failure.
    // The aligned buffer holds TOKEN_USER and its SID through conversion.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            std::mem::size_of_val(&buffer) as u32,
            &mut used,
        );
        CloseHandle(token)?;
        result?;
        sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

pub(crate) fn pipe_owner(pipe: &impl AsRawHandle) -> io::Result<String> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the handle is borrowed for the call and the returned owner is
    // borrowed from the descriptor, kept alive until the SID is copied.
    unsafe {
        GetSecurityInfo(
            HANDLE(pipe.as_raw_handle()),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut descriptor),
        )
        .ok()?;
    }
    let _allocation = Descriptor(descriptor);
    sid_text(owner)
}

fn create(path: &Path, policy: PipePolicy) -> io::Result<Stream> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the terminated SDDL and output pointer are valid for the call.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(policy.descriptor),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
    }
    let descriptor = Descriptor(descriptor);
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: CreateNamedPipe copies the descriptor before returning. Both
    // attributes and the pointed-to descriptor stay alive until then.
    unsafe {
        ServerOptions::new()
            .pipe_mode(PipeMode::Message)
            .reject_remote_clients(policy.reject_remote)
            .first_pipe_instance(policy.first)
            .create_with_security_attributes_raw(path, std::ptr::from_mut(&mut attributes).cast())
    }
}

pub struct Listener {
    path: PathBuf,
    user: String,
    waiting: Stream,
}
impl Listener {
    pub fn bind(path: &Path) -> Result<Self, IpcError> {
        let user = current_user()?;
        let waiting = create(path, PipePolicy::new(&user, true))?;
        Ok(Self {
            path: path.to_owned(),
            user,
            waiting,
        })
    }
    pub async fn accept(&mut self) -> io::Result<Stream> {
        self.waiting.connect().await?;
        // Keep the name continuously occupied, including while replacing an instance.
        let next = match create(&self.path, PipePolicy::new(&self.user, false)) {
            Ok(next) => next,
            Err(error) => {
                let _ = self.waiting.disconnect();
                return Err(error);
            }
        };
        Ok(std::mem::replace(&mut self.waiting, next))
    }
}

pub fn verify_peer(stream: &Stream) -> io::Result<u32> {
    let mut session = 0;
    // SAFETY: the connected server handle is borrowed and the output is writable.
    unsafe { GetNamedPipeClientSessionId(HANDLE(stream.as_raw_handle()), &mut session)? };
    super::pipe_policy::check_session(current_session()?, session)?;
    let mut pid = 0;
    // SAFETY: the connected pipe stays open and pid is writable. The DACL
    // already authorized the open. This number is only for the audit trail.
    unsafe {
        GetNamedPipeClientProcessId(HANDLE(stream.as_raw_handle()), &mut pid)?;
    }
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::{ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, GetAce};

    #[tokio::test]
    async fn live_pipe_has_one_allow_entry_for_the_process_user_and_the_same_owner() {
        let path = PathBuf::from(format!(r"\\.\pipe\tessera-dacl-{}", std::process::id()));
        let listener = Listener::bind(&path).unwrap();
        let user = current_user().unwrap();
        assert_eq!(pipe_owner(&listener.waiting).unwrap(), user);
        let mut acl: *mut ACL = std::ptr::null_mut();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the ACL and ACE are borrowed from the live descriptor. Check
        // the entry type before reading the SID at the variable-sized tail.
        unsafe {
            GetSecurityInfo(
                HANDLE(listener.waiting.as_raw_handle()),
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(&mut acl),
                None,
                Some(&mut descriptor),
            )
            .ok()
            .unwrap();
            let _allocation = Descriptor(descriptor);
            assert!(!acl.is_null());
            assert_eq!((*acl).AceCount, 1);
            let mut entry = std::ptr::null_mut();
            GetAce(acl, 0, &mut entry).unwrap();
            let allow = entry.cast::<ACCESS_ALLOWED_ACE>();
            assert_eq!((*allow).Header.AceType, 0);
            assert_eq!((*allow).Header.AceFlags, 0);
            let sid = PSID(std::ptr::addr_of_mut!((*allow).SidStart).cast());
            assert_eq!(sid_text(sid).unwrap(), user);
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn denied_open_is_untrusted_and_busy_is_retryable() {
    use crate::bridge::{BridgeError, Trust, connect};
    let path = PathBuf::from(format!(r"\\.\pipe\tessera-denied-{}", std::process::id()));
    let user = current_user().unwrap();
    let mut policy = PipePolicy::new(&user, true);
    policy.descriptor = format!("O:{user}D:P(D;;GA;;;{user})");
    let denied = create(&path, policy).unwrap();
    assert!(matches!(
        connect(&path, Trust::own()),
        Err(BridgeError::Untrusted(_))
    ));
    drop(denied);
    let _server = Listener::bind(&path).unwrap();
    let _first = connect(&path, Trust::own()).unwrap();
    assert!(matches!(
        connect(&path, Trust::own()),
        Err(BridgeError::DaemonNotRunning(_))
    ));
}
