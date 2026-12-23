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
