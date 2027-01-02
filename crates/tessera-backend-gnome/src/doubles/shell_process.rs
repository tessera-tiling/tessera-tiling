// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shell processes of this user, read from `/proc`: which ones live, how to start a
//! replacement, and the display of the Xwayland a Shell started.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

/// Starts a replacement `gnome-shell`, the way `entrypoint.sh` started the first one; the
/// environment (session bus, runtime dir, data home, enabled extension) is inherited from the
/// container. Never killed: the container ends with its processes. A thread reaps it if it exits earlier.
pub fn start_replacement_shell() {
    let mut child = Command::new("gnome-shell")
        .args(["--headless", "--wayland"])
        .args([
            "--virtual-monitor",
            "1920x1080",
            "--virtual-monitor",
            "1920x1080",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("gnome-shell is part of the gnome-session image");
    thread::spawn(move || child.wait());
}

/// Whether the `/proc/<pid>` directory is a process of this user. The real uid comes from
/// `status`: the directory owner is root for a process that is not dumpable (a Shell is).
pub fn is_own_process(proc_dir: &Path) -> bool {
    let own = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(real_uid);
    own.is_some()
        && fs::read_to_string(proc_dir.join("status"))
            .ok()
            .and_then(real_uid)
            == own
}

fn real_uid(status: String) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The pids of the live `gnome-shell` processes. A killed one stays a zombie (its parent, the
/// entrypoint's shell, became this test binary by `exec`), so state `Z` does not count.
pub fn shell_pids() -> Vec<u32> {
    let mut pids = Vec::new();
    for entry in fs::read_dir("/proc").expect("/proc is readable") {
        let path = entry.expect("a /proc entry").path();
        // Only this user's Shells: on a VM the greeter's belongs to another user.
        if !is_own_process(&path) {
            continue;
        }
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            continue;
        };
        // `pid (comm) state ...`: comm may hold spaces and parentheses, so cut at the last `)`.
        let Some((head, tail)) = stat.rsplit_once(')') else {
            continue;
        };
        let alive = tail
            .trim_start()
            .chars()
            .next()
            .is_some_and(|state| state != 'Z');
        // `comm` is cut at 15 bytes: `gnome-shell-cal…` (the calendar server) is another name.
        if alive
            && head.ends_with("(gnome-shell")
            && let Some(pid) = path.file_name().and_then(|n| n.to_str()?.parse().ok())
        {
            pids.push(pid);
        }
    }
    pids
}

/// The display and authority file in the command line of an Xwayland (`Xwayland :2 -rootless
/// -auth /run/user/1000/.mutter-Xwaylandauth.X -listenfd 4 …`), or `None` when it names either not.
pub fn xwayland_session(args: &[&str]) -> Option<(String, String)> {
    let display = args.iter().find(|a| a.starts_with(':'))?;
    let auth = args
        .iter()
        .position(|a| *a == "-auth")
        .and_then(|i| args.get(i + 1))?;
    Some(((*display).to_owned(), (*auth).to_owned()))
}

/// The display and authority of the Xwayland this user's Shell started or, while none runs yet
/// (Mutter starts Xwayland on demand), the ones Mutter listens on.
pub fn session_xwayland() -> Option<(String, String)> {
    running_xwayland().or_else(|| {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
        on_demand_xwayland(Path::new("/tmp/.X11-unix"), Path::new(&runtime))
    })
}

/// `session` with the X11 display and authority of the Shell's own Xwayland where neither it nor this
/// process names them: its command line names the display and the authority file it was started with.
pub(super) fn with_x11_display<'a>(session: &[(&'a str, String)]) -> Vec<(&'a str, String)> {
    let mut session = session.to_vec();
    let named = |session: &[(&str, String)], key: &str| {
        session.iter().any(|(name, _)| *name == key) || std::env::var_os(key).is_some()
    };
    if !named(&session, "DISPLAY") || !named(&session, "XAUTHORITY") {
        let (display, auth) = session_xwayland()
            .expect("no Xwayland of this user's session is running, so the X11 display is unknown");
        if !named(&session, "DISPLAY") {
            session.push(("DISPLAY", display));
        }
        if !named(&session, "XAUTHORITY") {
            session.push(("XAUTHORITY", auth));
        }
    }
    session
}

/// The lowest X display of this user in `x11_dir` that still accepts connections and the newest
/// Mutter authority file in `runtime`: the first client that connects to that display starts
/// Mutter's Xwayland. Mutter takes its public display first, scanning up from `:0`, and its
/// private setup display next (one higher, created a moment later, where an ordinary client
/// hangs); a socket a gone server left behind refuses connections and is skipped.
pub fn on_demand_xwayland(x11_dir: &Path, runtime: &Path) -> Option<(String, String)> {
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixStream;
    let uid = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(real_uid)?;
    let display = fs::read_dir(x11_dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let display: u32 = entry
                .file_name()
                .to_str()?
                .strip_prefix('X')?
                .parse()
                .ok()?;
            let own = entry.metadata().ok()?.uid() == uid;
            (own && UnixStream::connect(entry.path()).is_ok()).then_some(display)
        })
        .min()?;
    let auth = fs::read_dir(runtime)
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.to_string_lossy().starts_with(".mutter-Xwaylandauth.")
        })
        .filter_map(|entry| Some((entry.metadata().ok()?, entry)))
        .filter(|(meta, _)| meta.uid() == uid)
        .max_by_key(|(meta, _)| meta.modified().ok())?
        .1
        .path();
    Some((format!(":{display}"), auth.to_str()?.to_owned()))
}

fn running_xwayland() -> Option<(String, String)> {
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        if !is_own_process(&entry.path()) {
            return None;
        }
        let raw = fs::read(entry.path().join("cmdline")).ok()?;
        let args: Vec<&str> = raw
            .split(|b| *b == 0)
            .filter_map(|a| std::str::from_utf8(a).ok())
            .collect();
        let program = args.first()?.rsplit('/').next()?;
        (program == "Xwayland").then(|| xwayland_session(&args))?
    })
}
