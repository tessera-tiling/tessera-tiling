// SPDX-License-Identifier: GPL-3.0-or-later
//! One anonymous request to the public release feed. No redirect is followed.
use std::{sync::Arc, time::Duration};
use ureq::tls::{RootCerts, TlsConfig};

pub(crate) const STABLE: &str =
    "https://api.github.com/repos/tessera-tiling/tessera-tiling/releases/latest";
pub(crate) const PREVIEW: &str =
    "https://api.github.com/repos/tessera-tiling/tessera-tiling/releases?per_page=10";
const LIMIT: u64 = 4 * 1024 * 1024;

pub(crate) fn read(url: &str) -> Option<(u16, Vec<u8>)> {
    if !matches!(url, STABLE | PREVIEW) {
        return None;
    }
    request(url, true)
}

pub(crate) fn request(url: &str, secure: bool) -> Option<(u16, Vec<u8>)> {
    #[allow(
        deprecated,
        reason = "The supported TLS provider in this build is ring"
    )]
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(secure)
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();
    let mut reply = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let status = reply.status().as_u16();
    // Even an incomplete or oversized response consumes today's check.
    let body = if status == 200 {
        reply
            .body_mut()
            .with_config()
            .limit(LIMIT)
            .read_to_vec()
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Some((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_http_is_refused() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        assert!(request(&format!("http://{}", listener.local_addr().unwrap()), true).is_none());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
    #[test]
    fn local_request_is_anonymous_and_never_follows_a_redirect() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let headers = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .collect::<Vec<_>>();
            write!(
                stream,
                "HTTP/1.1 302 Found\r\nLocation: http://{addr}/other\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
            headers
        });
        assert_eq!(request(&format!("http://{addr}/"), false).unwrap().0, 302);
        for h in server.join().unwrap() {
            let h = h.to_ascii_lowercase();
            assert!(
                h == "get / http/1.1"
                    || h == format!("host: {addr}")
                    || h == "accept: application/vnd.github+json"
                    || h.strip_prefix("user-agent: ureq/")
                        .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
                    || h == "accept-encoding: identity",
                "{h}"
            );
        }
    }
    #[test]
    #[ignore = "reads the public release list"]
    fn the_public_list_of_releases_answers() {
        for address in [STABLE, PREVIEW] {
            let (status, bytes) = read(address).expect("no response");
            println!("{address} {status} {} bytes", bytes.len());
            if address == STABLE && status == 404 {
                continue;
            }
            assert_eq!(status, 200);
            let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert!(data.as_array().map_or_else(
                || data["tag_name"].is_string(),
                |items| items.iter().any(|r| {
                    r["tag_name"]
                        .as_str()
                        .is_some_and(|v| semver::Version::parse(v).is_ok())
                })
            ));
        }
    }
}

#[cfg(test)]
mod limits {
    use super::*;
    #[test]
    fn large_or_incomplete_body_counts_as_an_answer_without_data() {
        use std::io::{BufRead, BufReader, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            for line in BufReader::new(&socket).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                LIMIT + 1
            )
            .unwrap();
            let _ = socket.write_all(&vec![b'x'; LIMIT as usize + 1]);
        });
        assert_eq!(
            request(&format!("http://{address}/"), false),
            Some((200, vec![]))
        );
        worker.join().unwrap();
    }
}
