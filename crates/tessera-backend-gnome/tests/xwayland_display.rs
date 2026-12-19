// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The X11 display a live test uses is the one the Shell's Xwayland was started with, never a
//! guessed `:0`.

use std::fs;
use std::os::unix::net::UnixListener;
use std::time::{Duration, SystemTime};

use tessera_backend_gnome::doubles::shell_process::{on_demand_xwayland, xwayland_session};

#[test]
fn before_xwayland_starts_the_display_is_the_lowest_x_socket_mutter_listens_on() {
    let x11 = tempfile::tempdir().expect("x11 dir");
    let runtime = tempfile::tempdir().expect("runtime dir");
    assert_eq!(on_demand_xwayland(x11.path(), runtime.path()), None);

    let old = SystemTime::now() - Duration::from_secs(60);
    for (name, modified) in [
        (".mutter-Xwaylandauth.OLD", old),
        (".mutter-Xwaylandauth.NEW", SystemTime::now()),
        ("xauth_other", SystemTime::now()),
    ] {
        let file = fs::File::create(runtime.path().join(name)).expect("create");
        file.set_modified(modified).expect("set mtime");
    }
    // A server that is gone leaves its socket behind; a plain file is no socket at all.
    drop(UnixListener::bind(x11.path().join("X0")).expect("listen"));
    fs::File::create(x11.path().join("X1")).expect("create");
    // Mutter's public display, then its private setup display, then a gone server's newer socket.
    let _public = UnixListener::bind(x11.path().join("X2")).expect("listen");
    let _setup = UnixListener::bind(x11.path().join("X3")).expect("listen");
    drop(UnixListener::bind(x11.path().join("X4")).expect("listen"));
    assert_eq!(
        on_demand_xwayland(x11.path(), runtime.path()),
        Some((
            ":2".to_owned(),
            runtime
                .path()
                .join(".mutter-Xwaylandauth.NEW")
                .to_string_lossy()
                .into_owned()
        ))
    );
}

#[test]
fn the_display_and_authority_come_from_the_xwayland_command_line() {
    let args = [
        "/usr/bin/Xwayland",
        ":2",
        "-rootless",
        "-auth",
        "/run/user/1000/.mutter-Xwaylandauth.T931Z3",
        "-listenfd",
        "4",
    ];
    assert_eq!(
        xwayland_session(&args),
        Some((
            ":2".to_owned(),
            "/run/user/1000/.mutter-Xwaylandauth.T931Z3".to_owned()
        ))
    );
    assert_eq!(xwayland_session(&["Xwayland", ":2"]), None);
}
