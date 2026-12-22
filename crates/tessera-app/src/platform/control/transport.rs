// SPDX-License-Identifier: GPL-3.0-or-later
//! The control port's socket on each OS: a Unix domain socket in the runtime directory,
//! or a loopback TCP port elsewhere.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;

use crate::control::ControlJob;
use crate::platform::LoopWaker;
use crate::platform::preferences_session::{PreferencesFeed, serve_session};
use crate::{AppError, message_ids};

use super::{
    CONTROL_TIMEOUT, ControlReply, Listening, WireCommand, handle_client_line, opens_session,
};

#[cfg(unix)]
const CONTROL_SOCKET_NAME: &str = "tessera-control.sock";
#[cfg(not(unix))]
const CONTROL_TCP_FILE: &str = "tessera-control.port";

/// A new secret for the port: 128 bits of the operating system's randomness, as hexadecimal
/// digits. It takes no argument, so nothing another user can read enters it.
#[cfg(any(not(unix), test))]
pub(super) fn secret() -> std::io::Result<String> {
    let bits = crate::platform::machine_id_bits()?;
    Ok(format!("{:032x}", u128::from_be_bytes(bits)))
}

/// The socket in `runtime_dir`, only when the program behind it runs as this user: a folder that
/// other users can write to could hold a socket of theirs.
#[cfg(unix)]
fn connect(runtime_dir: &Path) -> Result<ControlStream, AppError> {
    let failed = |error: &dyn std::fmt::Display| {
        AppError::with_detail(message_ids::COMMAND, error.to_string())
    };
    let stream = ControlStream::connect(runtime_dir.join(CONTROL_SOCKET_NAME))
        .map_err(|error| failed(&error))?;
    tessera_control::peer::verify_peer(&stream).map_err(|error| failed(&error))?;
    Ok(stream)
}

#[cfg(unix)]
pub(super) fn bind_and_spawn(
    runtime_dir: &Path,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    stop: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    std::fs::create_dir_all(runtime_dir)?;
    let _ = std::fs::set_permissions(runtime_dir, std::fs::Permissions::from_mode(0o700));
    let socket_path = runtime_dir.join(CONTROL_SOCKET_NAME);
    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }
    let listener = UnixListener::bind(&socket_path)?;
    let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));
    let thread = std::thread::Builder::new()
        .name("tessera-control".to_owned())
        .spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok(_) if stop.load(Ordering::Relaxed) => break,
                    Ok((mut stream, _)) => {
                        if tessera_control::peer::verify_peer(&stream).is_err() {
                            continue;
                        }
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(CONTROL_TIMEOUT));
                        let _ = stream.set_write_timeout(Some(CONTROL_TIMEOUT));
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() && opens_session(&line, None) {
                            // Buffered bytes after the first line belong to the session: the
                            // window waits for the acknowledgement before it sends more.
                            if let (Ok(reading), Ok(closing)) =
                                (stream.try_clone(), stream.try_clone())
                            {
                                let _ = writeln!(stream, "{{\"ok\":true}}");
                                let _ = stream.flush();
                                let _ = stream.set_read_timeout(None);
                                let feed = feed.clone();
                                std::thread::spawn(move || {
                                    serve_session(
                                        reading,
                                        stream,
                                        move || {
                                            let _ = closing.shutdown(std::net::Shutdown::Both);
                                        },
                                        &feed,
                                    )
                                });
                            }
                        } else if !line.trim().is_empty() {
                            let reply =
                                handle_client_line(&line, None, &sender, &waker, &preferences);
                            let json = reply.to_json_value().to_string();
                            let _ = writeln!(stream, "{json}");
                            let _ = stream.flush();
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        })?;
    let target = socket_path.clone();
    let wake: Box<dyn Fn() + Send> = Box::new(move || {
        let _ = UnixStream::connect(&target);
    });
    Ok((thread, socket_path, wake))
}

#[cfg(unix)]
pub(super) fn send_wire_command(
    runtime_dir: &Path,
    command: WireCommand,
) -> Result<ControlReply, AppError> {
    let mut stream = connect(runtime_dir)?;
    stream
        .set_read_timeout(Some(CONTROL_TIMEOUT))
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    stream
        .set_write_timeout(Some(CONTROL_TIMEOUT))
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let line = command.to_json_line(None);
    writeln!(stream, "{line}")
        .and_then(|()| stream.flush())
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let mut reader = BufReader::new(&stream);
    let mut reply_line = String::new();
    reader
        .read_line(&mut reply_line)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    ControlReply::from_json_str(&reply_line)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

#[cfg(not(unix))]
pub(super) fn bind_and_spawn(
    runtime_dir: &Path,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    stop: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::net::TcpListener;

    std::fs::create_dir_all(runtime_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let port = address.port();
    let token = secret()?;
    let port_file = runtime_dir.join(CONTROL_TCP_FILE);
    std::fs::write(&port_file, format!("{port}\n{token}\n"))?;
    let thread = std::thread::Builder::new()
        .name("tessera-control".to_owned())
        .spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok(_) if stop.load(Ordering::Relaxed) => break,
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(CONTROL_TIMEOUT));
                        let _ = stream.set_write_timeout(Some(CONTROL_TIMEOUT));
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() && opens_session(&line, Some(&token))
                        {
                            // Buffered bytes after the first line belong to the session: the
                            // window waits for the acknowledgement before it sends more.
                            if let (Ok(reading), Ok(closing)) =
                                (stream.try_clone(), stream.try_clone())
                            {
                                let _ = writeln!(stream, "{{\"ok\":true}}");
                                let _ = stream.flush();
                                let _ = stream.set_read_timeout(None);
                                let feed = feed.clone();
                                std::thread::spawn(move || {
                                    serve_session(
                                        reading,
                                        stream,
                                        move || {
                                            let _ = closing.shutdown(std::net::Shutdown::Both);
                                        },
                                        &feed,
                                    )
                                });
                            }
                        } else if !line.trim().is_empty() {
                            let reply = handle_client_line(
                                &line,
                                Some(&token),
                                &sender,
                                &waker,
                                &preferences,
                            );
                            let json = reply.to_json_value().to_string();
                            let _ = writeln!(stream, "{json}");
                            let _ = stream.flush();
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        })?;
    let wake: Box<dyn Fn() + Send> = Box::new(move || {
        let _ = std::net::TcpStream::connect(address);
    });
    Ok((thread, port_file, wake))
}

/// The stream a preferences window speaks the controller's protocol on.
#[cfg(unix)]
pub(super) type ControlStream = std::os::unix::net::UnixStream;
#[cfg(not(unix))]
pub(super) type ControlStream = std::net::TcpStream;

/// Connects to `runtime_dir`'s controller and turns the connection into a preferences session:
/// the handshake line is acknowledged before the session's own wire starts.
pub(super) fn open_preferences_stream(
    runtime_dir: &Path,
) -> Result<(ControlStream, ControlStream), AppError> {
    let failed = |error: &dyn std::fmt::Display| {
        AppError::with_detail(message_ids::COMMAND, error.to_string())
    };
    #[cfg(unix)]
    let (stream, token) = (connect(runtime_dir)?, None::<String>);
    #[cfg(not(unix))]
    let (stream, token) = {
        let content =
            std::fs::read_to_string(runtime_dir.join(CONTROL_TCP_FILE)).map_err(|e| failed(&e))?;
        let mut lines = content.lines();
        let port: u16 = lines
            .next()
            .and_then(|port| port.trim().parse().ok())
            .ok_or_else(|| failed(&"malformed control port file"))?;
        let token = lines
            .next()
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or_else(|| failed(&"malformed control port file"))?
            .to_owned();
        (
            ControlStream::connect(("127.0.0.1", port)).map_err(|e| failed(&e))?,
            Some(token),
        )
    };
    let mut writer = stream.try_clone().map_err(|e| failed(&e))?;
    writeln!(
        writer,
        "{}",
        WireCommand::PreferencesSession.to_json_line(token.as_deref())
    )
    .and_then(|()| writer.flush())
    .map_err(|e| failed(&e))?;
    let mut ack = String::new();
    {
        let _ = stream.set_read_timeout(Some(CONTROL_TIMEOUT));
        BufReader::new(&stream)
            .read_line(&mut ack)
            .map_err(|e| failed(&e))?;
        let _ = stream.set_read_timeout(None);
    }
    if !ControlReply::from_json_str(&ack).is_ok_and(|reply| reply.ok) {
        return Err(failed(&"the controller refused the preferences session"));
    }
    Ok((stream, writer))
}

#[cfg(not(unix))]
pub(super) fn send_wire_command(
    runtime_dir: &Path,
    command: WireCommand,
) -> Result<ControlReply, AppError> {
    use std::net::TcpStream;

    let port_file = runtime_dir.join(CONTROL_TCP_FILE);
    let content = std::fs::read_to_string(&port_file)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let mut lines = content.lines();
    let port: u16 = lines
        .next()
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| AppError::with_detail(message_ids::COMMAND, "invalid control port file"))?;
    let token = lines
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::with_detail(message_ids::COMMAND, "missing control token"))?
        .to_owned();
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    stream
        .set_read_timeout(Some(CONTROL_TIMEOUT))
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    stream
        .set_write_timeout(Some(CONTROL_TIMEOUT))
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let line = command.to_json_line(Some(&token));
    writeln!(stream, "{line}")
        .and_then(|()| stream.flush())
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let mut reader = BufReader::new(&stream);
    let mut reply_line = String::new();
    reader
        .read_line(&mut reply_line)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    ControlReply::from_json_str(&reply_line)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}
