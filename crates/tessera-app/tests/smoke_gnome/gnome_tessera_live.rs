// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary tiling real windows on a real (headless) GNOME Shell through the
//! shipped extension: the `gnome-wayland` live session runs `<this test binary>`. The extension is the
//! one the container copied into a private data home. Outside that profile the test reports UNRUN.
//!
//! What is checked is the state the extension OBSERVES afterwards (frames read back from the
//! Shell by a second connection), never what Tessera says it sent: a native Wayland window and an
//! XWayland window must end up apart, and not where they started.

use std::io::Write;
use std::process::Stdio;

use tessera_core::geometry::Rect;

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use crate::live_harness;
use common::test_env;

use gnome_live::{Client, connect_observer, observed_frames, socket, wait_for, window_titled};
use live_harness::{Controller, any_overlap, tessera};
use tessera_backend_gnome::protocol::EXTENSION_UUID;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tessera_tiles_native_wayland_and_xwayland_windows_on_gnome_through_the_extension() {
    if !test_env::require_profile("gnome_tessera_live", &["gnome-wayland"]) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-tessera-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();

    // The install state the container prepared, as the user's own command reports it. The
    // container's `peers.json` also admits the test binaries, which an install never writes, so
    // the shipped files are judged in a copy that carries the installer's own peers file.
    let data = dir.join("data");
    let copy = data.join("gnome-shell/extensions").join(EXTENSION_UUID);
    std::fs::create_dir_all(&copy).unwrap();
    let live = gnome_live::profile_data_home()
        .join("gnome-shell/extensions")
        .join(EXTENSION_UUID);
    for entry in std::fs::read_dir(&live).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != tessera_backend_gnome::integrity::PEERS_FILE {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME is set"));
    std::fs::write(
        copy.join(tessera_backend_gnome::integrity::PEERS_FILE),
        tessera_backend_gnome::integrity::peers_manifest(&home),
    )
    .unwrap();
    let status = tessera(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .env("XDG_DATA_HOME", &data)
    .args(["gnome-extension", "status"])
    .output()
    .unwrap();
    let status_text = String::from_utf8_lossy(&status.stdout).into_owned();
    assert!(
        status.status.success() && status_text.contains("matches this Tessera build"),
        "gnome-extension status: {status_text} {}",
        String::from_utf8_lossy(&status.stderr)
    );

    // Three windows: two native Wayland, one XWayland.
    let _windows = [
        Client::spawn(&[], &dir, "tessera-live-a"),
        Client::spawn(&[], &dir, "tessera-live-b"),
        Client::spawn_x11(&[], &dir, "tessera-live-x"),
    ];
    let titles = ["tessera-live-a", "tessera-live-b", "tessera-live-x"];
    // The observer is read-only and holds no controller slot, so it can read the Shell next to
    // the daemon; the state after Tessera is read through a fresh observer.
    let (mut observer, _epoch) = connect_observer(&socket());
    let identified: Vec<_> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title))
        .collect();
    let ids: Vec<u64> = identified.iter().map(|info| info.window.raw()).collect();
    // Control: with no Tessera running the windows settle where Mutter puts them, and that is
    // NOT apart; otherwise the later "apart" would prove nothing about Tessera.
    std::thread::sleep(std::time::Duration::from_millis(2000));
    let before: Vec<Rect> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).frame)
        .collect();
    assert!(
        any_overlap(&before),
        "control: the windows already sit apart without Tessera: {before:?}"
    );
    let _ = writeln!(std::io::stderr(), "frames before Tessera: {before:?}");
    drop(observer);

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );

    let settled = std::cell::RefCell::new(Vec::new());
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for("the three windows tiled apart", || {
            let frames = observed_frames(&socket(), &ids)?;
            *settled.borrow_mut() = frames.clone();
            let apart = !any_overlap(&frames);
            let moved = frames.iter().zip(&before).filter(|(a, b)| a != b).count();
            (apart && moved >= 2).then_some(())
        });
    }));
    if outcome.is_err() {
        let log = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
        panic!(
            "tessera did not tile the windows on GNOME\nbefore: {before:?}\nafter: {:?}\n--- tessera log ---\n{log}",
            settled.borrow()
        );
    }
    drop(controller);
    let _ = writeln!(
        std::io::stderr(),
        "frames after Tessera:  {:?}",
        settled.borrow()
    );
    let (mut observer, _) = connect_observer(&socket());
    let outputs = observer
        .fetch_inspection()
        .expect("GNOME reports outputs")
        .outputs
        .into_iter()
        .filter(|output| output.connected)
        .filter_map(|output| output.frame)
        .collect::<Vec<_>>();
    assert!(!outputs.is_empty(), "GNOME reports no connected outputs");
    for (title, frame) in titles.iter().zip(settled.into_inner()) {
        assert!(
            frame.width() > 100 && frame.height() > 100,
            "{title} collapsed: {frame:?}"
        );
        assert!(
            outputs
                .iter()
                .any(|output| (*output).intersection(frame) == Some(frame)),
            "{title} left outputs {outputs:?}: {frame:?}"
        );
    }
}
