// SPDX-License-Identifier: Elastic-2.0
//! Exercise the Windows kernel objects, with one private name per test.
use std::path::PathBuf;
use tessera_mcp::ipc::{self, Listener};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::ClientOptions;

fn name() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!(
        r"\\.\pipe\tessera-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
    .into()
}

#[tokio::test]
async fn empty_message_ends_input_but_the_client_still_receives_the_answer() {
    let path = name();
    let mut listener = Listener::bind(&path).unwrap();
    for _ in 0..2 {
        let mut client = ClientOptions::new().open(&path).unwrap();
        let mut server = listener.accept().await.unwrap();
        assert_eq!(ipc::verify_peer(&server).unwrap(), std::process::id());
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            client.write_all(b"ping").await.unwrap();
            assert_eq!(client.write(&[]).await.unwrap(), 0);
            let mut request = Vec::new();
            server.read_to_end(&mut request).await.unwrap();
            assert_eq!(request, b"ping");
            server.write_all(b"pong").await.unwrap();
            let mut answer = [0; 4];
            client.read_exact(&mut answer).await.unwrap();
            assert_eq!(&answer, b"pong");
            drop(server);
            assert_eq!(client.read(&mut answer).await.unwrap(), 0);
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn a_second_first_instance_is_refused_while_a_client_is_served() {
    let path = name();
    let mut listener = Listener::bind(&path).unwrap();
    assert!(Listener::bind(&path).is_err());
    let _client = ClientOptions::new().open(&path).unwrap();
    let _serving = listener.accept().await.unwrap();
    assert!(Listener::bind(&path).is_err());
}

#[tokio::test]
async fn foreign_owner_is_refused_before_stdin_or_any_write() {
    use tessera_mcp::bridge::{BridgeError, Trust, run_as};
    let path = name();
    let mut listener = Listener::bind(&path).unwrap();
    let worker = tokio::task::spawn_blocking(move || {
        run_as(
            &path,
            Trust::User("S-1-0-0".into()),
            std::io::Cursor::new(b"private-request\n"),
            Vec::new(),
        )
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let mut stream = listener.accept().await.unwrap();
        let mut byte = [0];
        assert_eq!(stream.read(&mut byte).await.unwrap(), 0);
        assert!(matches!(
            worker.await.unwrap(),
            Err(BridgeError::Untrusted(_))
        ));
    })
    .await
    .unwrap();
}

/// Runs `act` on this thread as another caller of Windows, and ends that whatever `act` does.
#[allow(unsafe_code)]
fn while_impersonating<T>(
    impersonate: windows::core::Result<()>,
    act: impl FnOnce() -> T,
) -> windows::core::Result<T> {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            // SAFETY: takes no argument and changes only the token of this thread.
            unsafe { windows::Win32::Security::RevertToSelf() }
                .expect("the thread is itself again");
        }
    }
    impersonate?;
    let _back = Back;
    Ok(act())
}

/// The anonymous account is not the one of the user. Without the access list of Tessera, Windows
/// lets it read a pipe.
#[tokio::test]
#[allow(unsafe_code)]
async fn another_account_opens_nothing_and_the_user_still_does() {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::Security::ImpersonateAnonymousToken;
    use windows::Win32::System::Threading::GetCurrentThread;

    let path = name();
    let _listener = Listener::bind(&path).unwrap();
    for (read, write) in [(true, false), (false, true), (true, true)] {
        // SAFETY: the handle names this thread, which is alive.
        let anonymous = unsafe { ImpersonateAnonymousToken(GetCurrentThread()) };
        let refused = while_impersonating(anonymous, || {
            ClientOptions::new().read(read).write(write).open(&path)
        })
        .expect("Windows lends the anonymous account")
        .expect_err("another account opened the endpoint");
        assert_eq!(
            refused.raw_os_error(),
            Some(ERROR_ACCESS_DENIED.0 as i32),
            "read {read}, write {write}"
        );
    }
    ClientOptions::new()
        .open(&path)
        .expect("the account of the user opens the endpoint");
}

/// The token of this process without its administrator rights, as a normal program of the same
/// person has. `None` when this process has none to give up.
#[allow(unsafe_code)]
fn normal_token() -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::{
        CreateRestrictedToken, CreateWellKnownSid, GetTokenInformation, LUA_TOKEN, PSID,
        SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ALL_ACCESS, TOKEN_ELEVATION,
        TOKEN_MANDATORY_LABEL, TokenElevation, TokenIntegrityLevel, WinMediumLabelSid,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    /// `SE_GROUP_INTEGRITY`.
    const INTEGRITY: u32 = 0x20;

    let (mut own, mut normal) = (HANDLE::default(), HANDLE::default());
    let mut elevation = TOKEN_ELEVATION::default();
    let mut used = 0;
    // The longest SID has 68 bytes; words keep it aligned.
    let mut sid = [0_u32; 17];
    let mut length = size_of_val(&sid) as u32;
    // SAFETY: every pointer names a live local of the size that is passed with it, and each token
    // goes to one owner, which closes it.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own).expect("the own token");
        let _own = OwnedHandle::from_raw_handle(own.0);
        GetTokenInformation(
            own,
            TokenElevation,
            Some(std::ptr::from_mut(&mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut used,
        )
        .expect("whether this process is an administrator");
        if elevation.TokenIsElevated == 0 {
            return None;
        }
        CreateRestrictedToken(own, LUA_TOKEN, None, None, None, &mut normal)
            .expect("a token without the administrator rights");
        let owned = OwnedHandle::from_raw_handle(normal.0);
        let medium = PSID(sid.as_mut_ptr().cast());
        CreateWellKnownSid(WinMediumLabelSid, None, Some(medium), &mut length)
            .expect("the level of a normal program");
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: medium,
                Attributes: INTEGRITY,
            },
        };
        SetTokenInformation(
            normal,
            TokenIntegrityLevel,
            std::ptr::from_ref(&label).cast(),
            size_of::<TOKEN_MANDATORY_LABEL>() as u32 + length,
        )
        .expect("the token takes the level of a normal program");
        Some(owned)
    }
}

/// Tessera runs as administrator and the agent does not: the agent hears something soon.
#[tokio::test]
#[allow(unsafe_code)]
async fn a_normal_program_never_waits_for_an_administrator() {
    use std::io::Write as _;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::ImpersonateLoggedOnUser;

    let Some(token) = normal_token() else {
        // Not through a print macro, which the harness captures. Status 3 is "not run".
        let _ = writeln!(
            std::io::stderr(),
            "UNRUN: a_normal_program_never_waits_for_an_administrator: needs administrator rights"
        );
        std::process::exit(3);
    };
    let path = name();
    let mut listener = Listener::bind(&path).unwrap();
    let (reply, agent) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        // SAFETY: the token is open until this closure ends.
        let normal = unsafe { ImpersonateLoggedOnUser(HANDLE(token.as_raw_handle())) };
        let heard = while_impersonating(normal, || {
            tessera_mcp::bridge::run(&path, std::io::Cursor::new(b"question\n"), Vec::new())
        })
        .expect("Windows lends the token");
        let _ = reply.send(heard);
    });
    let serve = async {
        // A client that Windows refuses never comes: only the agent ends the wait then.
        if let Ok(mut stream) = listener.accept().await {
            let mut question = Vec::new();
            let _ = stream.read_to_end(&mut question).await;
            let _ = stream.write_all(b"answer\n").await;
        }
        std::future::pending::<()>().await;
    };
    let heard = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        tokio::select! {
            heard = agent => heard.expect("the agent ends"),
            () = serve => unreachable!("the service has no end"),
        }
    })
    .await
    .expect("the agent hangs");
    println!("the normal program heard {heard:?}");
}
