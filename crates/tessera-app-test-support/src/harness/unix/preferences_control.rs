// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window as a raw client of the controller's control socket.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use tessera_backend_gnome::doubles::gnome_live::wait_for;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::remote::{ClientMessage, ServerMessage, decode_server, encode_client};

const WATCHDOG: Duration = Duration::from_secs(40);

/// A preferences session of the controller at `socket`. It asks again while the controller starts,
/// as the preferences window does.
pub fn connect(socket: &Path) -> (BufReader<UnixStream>, UnixStream) {
    wait_for("the controller to open a preferences session", || {
        let stream = UnixStream::connect(socket).ok()?;
        stream.set_read_timeout(Some(WATCHDOG)).expect("a timeout");
        let mut writer = stream.try_clone().expect("a second handle");
        writeln!(writer, r#"{{"op":"preferences_session"}}"#).expect("asks for a session");
        let mut reader = BufReader::new(stream);
        let mut ack = String::new();
        reader.read_line(&mut ack).expect("the acknowledgement");
        if ack.contains(tessera_i18n::ids::ERROR_APP_STARTING.as_str()) {
            return None;
        }
        assert!(ack.contains(r#""ok":true"#), "{ack}");
        Some((reader, writer))
    })
}

fn reply(reader: &mut BufReader<UnixStream>) -> ServerMessage {
    let mut line = String::new();
    reader.read_line(&mut line).expect("the controller answers");
    decode_server(line.trim()).expect("a message of this wire version")
}

/// The main pane count the controller reports now.
pub fn main_pane_count(socket: &Path) -> u32 {
    snapshot(socket).main_pane_count
}

/// The running controller’s current preferences, including the effective tiling switch.
pub fn snapshot(socket: &Path) -> tessera_ui::preferences::PreferencesModel {
    let (mut reader, mut writer) = connect(socket);
    writeln!(writer, "{}", encode_client(&ClientMessage::Snapshot)).expect("writes");
    let ServerMessage::Model(model) = reply(&mut reader) else {
        panic!("a snapshot is answered with the model");
    };
    model
}

/// Sets the main pane count through the preferences change path; the model it answers with.
pub fn set_main_pane_count(socket: &Path, count: u32) -> u32 {
    let (mut reader, mut writer) = connect(socket);
    let change = ClientMessage::Apply(PreferencesChange::SetMainPaneCount(count));
    writeln!(writer, "{}", encode_client(&change)).expect("writes");
    let ServerMessage::Applied { result, model } = reply(&mut reader) else {
        panic!("a change is answered with its result");
    };
    assert_eq!(result, Ok(()), "the change was refused");
    model.main_pane_count
}

/// How many windows share the leftmost column: the main pane of a tall layout.
fn main_column(frames: &[tessera_core::geometry::Rect]) -> usize {
    let left = frames
        .iter()
        .map(|frame| frame.x())
        .min()
        .unwrap_or_default();
    frames
        .iter()
        .filter(|frame| (frame.x() - left).abs() <= 2)
        .count()
}

fn wait_main_column(
    read: &impl Fn() -> Vec<tessera_core::geometry::Rect>,
    want: usize,
) -> Vec<tessera_core::geometry::Rect> {
    wait_for("the main column to reach the wanted count", || {
        let frames = read();
        (main_column(&frames) == want).then_some(frames)
    })
}

/// A main pane count set in the preferences retiles the windows once and is still in force
/// after the controller restarts. `read` gives the frames of three tiled windows (one main
/// window first); `start` runs a controller until the returned guard drops.
pub fn main_pane_change_retiles_once_and_survives_a_restart<D>(
    socket: &Path,
    read: impl Fn() -> Vec<tessera_core::geometry::Rect>,
    start: impl Fn() -> D,
) {
    let controller = start();
    let before = wait_main_column(&read, 1);
    assert_eq!(main_column(&before), 1, "one main window first: {before:?}");
    assert_eq!(main_pane_count(socket), 1);

    assert_eq!(set_main_pane_count(socket, 2), 2);
    let after = wait_main_column(&read, 2);
    assert_eq!(main_column(&after), 2, "two main windows: {after:?}");

    let held_until = Instant::now() + Duration::from_secs(2);
    wait_for("the windows to stay put", || {
        assert_eq!(read(), after, "the windows stay where the change put them");
        (Instant::now() >= held_until).then_some(())
    });

    drop(controller);
    let _restarted = start();
    // A compositor script connects after the controller: the saved count is in force once the
    // controller knows the workspaces.
    wait_for("the restart to keep the count", || {
        (main_pane_count(socket) == 2).then_some(())
    });
    let again = wait_main_column(&read, 2);
    assert_eq!(main_column(&again), 2, "still two after restart: {again:?}");
}
