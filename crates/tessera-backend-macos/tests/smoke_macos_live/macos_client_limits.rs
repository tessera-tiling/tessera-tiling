// SPDX-License-Identifier: GPL-3.0-or-later
//! Measurement run (not a test): the smallest and largest window size that a real client takes.
//! Runs only in the signed Smoke bundle with `TESSERA_DISPOSABLE_DESKTOP=1` and
//! `TESSERA_CLIENT_LIMITS=spotify` or `whatsapp`. It
//! starts an instance of the client of its own, with private directories, and resizes the window
//! of that instance alone. With `TESSERA_CLIENT_LIMITS_MOVE=1` it also moves the window to the
//! corner of the work area, which leaves room for larger sizes. Whatever is missing ends the run
//! as not run, with the reason, and the instance always ends with the run.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace,
    NSWorkspaceOpenConfiguration,
};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
use tessera_backend::WindowId;
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_macos::{AxError, AxWindowKind, AxWindowSnapshot, accessibility_trusted};
use tessera_backend_test_support::live_session;
use tessera_core::geometry::{Point, Rect};

use crate::client_limits::{self as limits, Bound, Client, Side, Step};

const NAME: &str = "macos_client_limits";
const BUNDLE: &str = "app.tesseratiling.Smoke";
/// Applications that place the windows of other applications by themselves.
const TILERS: [&str; 2] = ["com.amethyst.Amethyst", "bobko.aerospace"];
/// No size is asked for after this. A runner kills a case after 180 seconds, and then nothing would
/// end the instance of the client.
const RUN: Duration = Duration::from_secs(150);
/// The longest wait for the instance, and then for its window.
const START: Duration = Duration::from_secs(40);
/// How long a client that did not open in time is still awaited, only to end it.
const LATE: Duration = Duration::from_secs(90);
const POLL: Duration = Duration::from_millis(50);
/// A frame that stays the same for this long is at rest.
const REST: Duration = Duration::from_millis(500);
const OPENING_REST: Duration = Duration::from_secs(2);
const SETTLE: Duration = Duration::from_secs(3);

/// What the run needs, and why it did not get it.
type Unrun = (&'static str, String);

/// Turns the main run loop: `NSWorkspace` learns of started and ended applications only there.
fn pump(long: Duration) {
    // SAFETY: reading an immutable CF constant.
    let mode = unsafe { kCFRunLoopDefaultMode };
    CFRunLoop::run_in_mode(mode, long.as_secs_f64(), false);
}

fn wait(long: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + long;
    while !done() {
        if Instant::now() >= end {
            return false;
        }
        pump(POLL);
    }
    true
}

fn bundle_id(app: &NSRunningApplication) -> String {
    app.bundleIdentifier()
        .map_or_else(String::new, |id| id.to_string())
}

/// What `codesign` prints about the code at `path`, on both of its outputs.
fn codesign(args: &[&str], path: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/codesign")
        .args(args)
        .arg(path)
        .output()
        .ok()?;
    let text = [out.stdout, out.stderr].concat();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&text).into_owned())
}

/// This process is the signed Smoke bundle, the only one the permission was given to.
fn check_own_identity() -> Result<(), Unrun> {
    let needs = "the app.tesseratiling.Smoke bundle signed by Tessera Local Signing";
    let own = bundle_id(&NSRunningApplication::currentApplication());
    if own != BUNDLE {
        return Err((needs, format!("this process has the bundle id {own:?}")));
    }
    let exe = std::env::current_exe().expect("own path");
    let bundle = exe.ancestors().nth(3).expect("inside Contents/MacOS");
    if codesign(&["--verify", "--strict"], bundle).is_none() {
        return Err((
            needs,
            "the signature of this bundle is not valid".to_owned(),
        ));
    }
    let signed = codesign(&["-d", "--verbose=4"], bundle).unwrap_or_default();
    let has = |line: &str| signed.lines().any(|found| found == line);
    if has(&format!("Identifier={BUNDLE}")) && has("Authority=Tessera Local Signing") {
        Ok(())
    } else {
        Err((
            needs,
            "this bundle was signed by another identity".to_owned(),
        ))
    }
}

/// No Tessera and no other tiler runs: it would place the window that is measured.
fn check_no_controller() -> Result<(), Unrun> {
    let own = std::process::id();
    let running = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .to_vec();
    let controls = running.iter().any(|app| {
        let id = bundle_id(app);
        let executable = app.executableURL().and_then(|url| url.path());
        app.processIdentifier().unsigned_abs() != own
            && (id.starts_with("app.tesseratiling.")
                || TILERS.contains(&id.as_str())
                || executable.is_some_and(|path| path.to_string().ends_with("/tessera")))
    });
    if controls {
        return Err((
            "no other window controller",
            "a Tessera or another tiler runs in this session".to_owned(),
        ));
    }
    Ok(())
}

/// The installed client, which must keep its data where its environment says.
fn installed(client: Client) -> Result<Retained<NSURL>, Unrun> {
    let missing = || ("the client", format!("{} is not installed", client.name));
    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(client.bundle_id))
        .ok_or_else(missing)?;
    let path = url.path().ok_or_else(missing)?.to_string();
    let entitlements = codesign(&["-d", "--entitlements", "-", "--xml"], Path::new(&path));
    match entitlements.as_deref().map(limits::is_sandboxed) {
        Some(false) => Ok(url),
        Some(true) => Err((
            "a client that takes private directories",
            format!(
                "{} is in the App Sandbox and uses the data of the user; it was not started",
                client.name
            ),
        )),
        None => Err((
            "a client with a readable signature",
            format!("the entitlements of {} could not be read", client.name),
        )),
    }
}

/// The instance this run started. It ends with this value, also when the run fails.
struct Instance {
    app: Retained<NSRunningApplication>,
    directory: PathBuf,
}

impl Instance {
    fn start(client: Client, url: &NSURL) -> Result<Self, Unrun> {
        // Short names: the client makes sockets below its temporary directory, and the path of a
        // socket has a limit.
        let directory = std::env::temp_dir().join("c");
        let (home, tmp) = (directory.join("h"), directory.join("t"));
        std::fs::create_dir(&directory).expect("a private directory");
        std::fs::create_dir(&home).expect("a private home");
        std::fs::create_dir(&tmp).expect("a private temporary directory");
        let environment = [
            ("HOME", home.clone()),
            ("CFFIXED_USER_HOME", home.clone()),
            ("XDG_CONFIG_HOME", home.join(".config")),
            ("XDG_DATA_HOME", home.join(".local/share")),
            ("XDG_STATE_HOME", home.join(".local/state")),
            ("XDG_CACHE_HOME", home.join(".cache")),
            ("TMPDIR", tmp),
        ]
        .map(|(name, path)| {
            (
                NSString::from_str(name),
                NSString::from_str(&path.to_string_lossy()),
            )
        });
        let names: Vec<&NSString> = environment.iter().map(|(name, _)| &**name).collect();
        let values: Vec<&NSString> = environment.iter().map(|(_, value)| &**value).collect();

        let open = NSWorkspaceOpenConfiguration::configuration();
        open.setCreatesNewApplicationInstance(true);
        open.setAllowsRunningApplicationSubstitution(false);
        open.setActivates(false);
        open.setAddsToRecentItems(false);
        open.setPromptsUserIfNeeded(false);
        open.setEnvironment(&NSDictionary::from_slices(&names, &values));

        // A client may hand a second start over to the instance that runs, which is the user's.
        let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(client.bundle_id),
        );
        if !running.is_empty() {
            let _ = std::fs::remove_dir_all(&directory);
            return Err((
                "no running instance of the client",
                format!("{} already runs; it was left alone", client.name),
            ));
        }
        let (answer, started) = channel();
        let block = RcBlock::new(move |app: *mut NSRunningApplication, _: *mut NSError| {
            // SAFETY: the system passes a valid application, or null when it started none.
            let _ = answer.send(unsafe { Retained::retain(app) });
        });
        NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
            url,
            &open,
            Some(&*block),
        );
        let mut app = None;
        let mut opened = |long| {
            wait(long, || {
                app = started.try_recv().ok();
                app.is_some()
            })
        };
        let in_time = opened(START);
        if !in_time && !opened(LATE) {
            eprintln!(
                "{NAME}: the system never answered for {}; look whether it runs",
                client.name
            );
        }
        let Some(app) = app.flatten() else {
            let _ = std::fs::remove_dir_all(&directory);
            return Err((
                "a separate instance of the client",
                format!("the system started no instance of {}", client.name),
            ));
        };
        let instance = Self { app, directory };
        if !in_time {
            return Err((
                "a client that opens in time",
                format!("{} opened too late and was ended", client.name),
            ));
        }
        Ok(instance)
    }

    fn pid(&self) -> u32 {
        self.app.processIdentifier().unsigned_abs()
    }

    /// The instance wrote its data below its private home and has none of the user's open.
    fn check_private(&self, client: Client) -> Result<(), Unrun> {
        let needs = "a client that takes private directories";
        if !names_client(&self.directory.join("h"), client, 4) {
            return Err((
                needs,
                format!("{} wrote nothing in its private home", client.name),
            ));
        }
        let library =
            user_library().ok_or((needs, "the home of the user is unknown".to_owned()))?;
        let listed = Command::new("/usr/sbin/lsof")
            .args(["-nP", "-Fn", "-p", &self.pid().to_string()])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        let open = limits::open_paths(&listed)
            .ok_or((needs, "the open files of the client are unknown".to_owned()))?;
        if open
            .iter()
            .any(|path| limits::is_personal_data(path, &library, client))
        {
            return Err((needs, format!("{} uses the data of the user", client.name)));
        }
        Ok(())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let ended = |app: &NSRunningApplication| wait(SETTLE, || app.isTerminated());
        self.app.terminate();
        if !ended(&self.app) {
            self.app.forceTerminate();
            if !ended(&self.app) {
                eprintln!("{NAME}: the instance {} did not end", self.pid());
            }
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// Whether something up to `depth` directories below `directory` is named after the client.
fn names_client(directory: &Path, client: Client, depth: u8) -> bool {
    let mut entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
    entries.any(|entry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        name.contains(client.marker)
            || (depth > 0
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
                && names_client(&entry.path(), client, depth - 1))
    })
}

/// The `Library` of the user, which `HOME` does not name in this process.
fn user_library() -> Option<String> {
    // SAFETY: the record is null or valid until the next call, and only this thread asks for it.
    let home = unsafe {
        let user = libc::getpwuid(libc::getuid());
        if user.is_null() {
            return None;
        }
        CStr::from_ptr((*user).pw_dir)
    };
    Some(format!("{}/Library", home.to_str().ok()?))
}

#[derive(Clone, Copy, Debug)]
enum Axis {
    Width,
    Height,
}

impl Axis {
    fn of(self, frame: Rect) -> u32 {
        match self {
            Self::Width => frame.width(),
            Self::Height => frame.height(),
        }
    }
}

/// The first window of the instance that a layout would place, once its frame is at rest.
fn opening_window(client: &SystemAxClient, instance: &Instance) -> Result<(WindowId, Rect), Unrun> {
    let needs = "a window of the client that can be resized";
    let begin = Instant::now();
    let (mut last, mut since) = (None, begin);
    while begin.elapsed() < START {
        if instance.app.isTerminated() {
            return Err((needs, "the instance ended by itself".to_owned()));
        }
        let measurable = |window: &AxWindowSnapshot| {
            window.kind == AxWindowKind::Standard
                && window.resizable
                && !(window.modal || window.minimized || window.fullscreen || window.off_space)
        };
        let now = client
            .windows()
            .unwrap_or_default()
            .into_iter()
            .filter(measurable)
            .map(|window| (window.window_id, window.frame))
            .max_by_key(|(_, frame)| u64::from(frame.width()) * u64::from(frame.height()));
        if now != last {
            if let Some((_, frame)) = now {
                println!(
                    "OPENING at_ms={} size={}x{}",
                    begin.elapsed().as_millis(),
                    frame.width(),
                    frame.height()
                );
            }
            (last, since) = (now, Instant::now());
        } else if let Some(window) = last
            && since.elapsed() >= OPENING_REST
        {
            return Ok(window);
        }
        pump(POLL);
    }
    Err((needs, "no window came to rest in time".to_owned()))
}

/// The window that is measured, and the frame it opened with.
struct Subject<'a> {
    client: &'a SystemAxClient,
    id: WindowId,
    opening: Rect,
    end: Instant,
}

impl Subject<'_> {
    /// The frame of the window once it is at rest, or `None` when it does not come to rest.
    fn settle(&self) -> Option<Rect> {
        let begin = Instant::now();
        let (mut last, mut since) = (None, begin);
        while begin.elapsed() < SETTLE {
            let now = self.client.window(self.id).ok().map(|window| window.frame);
            if now.is_none() || now != last {
                (last, since) = (now, Instant::now());
            } else if since.elapsed() >= REST {
                return last;
            }
            pump(POLL);
        }
        None
    }

    /// Reads the windows of the instance again, so that the client checks the write that follows
    /// against what is there now.
    fn write(
        &self,
        write: impl FnOnce(&SystemAxClient) -> Result<(), AxError>,
    ) -> Result<(), Unrun> {
        let needs = "a window that stays with the instance of this run";
        let windows = self.client.windows().unwrap_or_default();
        if !windows.iter().any(|window| window.window_id == self.id) {
            return Err((needs, "the window is gone".to_owned()));
        }
        write(self.client).map_err(|error| (needs, format!("the write was refused: {error}")))
    }

    fn request(&self, axis: Axis, requested: u32) -> Result<Step, Unrun> {
        if Instant::now() >= self.end {
            return Err((
                "a client that answers sooner",
                "the time is over".to_owned(),
            ));
        }
        let (width, height) = match axis {
            Axis::Width => (requested, self.opening.height()),
            Axis::Height => (self.opening.width(), requested),
        };
        let begin = Instant::now();
        self.write(|client| client.set_size(self.id, width, height))?;
        let frame = self.settle();
        println!(
            "STEP axis={axis:?} requested={width}x{height} settled={} ms={}",
            frame.map_or_else(
                || "never".to_owned(),
                |frame| format!("{}x{}", frame.width(), frame.height())
            ),
            begin.elapsed().as_millis()
        );
        Ok(Step {
            requested,
            settled: frame.map(|frame| axis.of(frame)),
        })
    }

    /// Asks for each of `lengths`, and then for all of them again.
    fn bound(&self, axis: Axis, side: Side, lengths: &[u32]) -> Result<Bound, Unrun> {
        let mut steps = Vec::new();
        for &requested in lengths.iter().chain(lengths) {
            steps.push(self.request(axis, requested)?);
        }
        let bound = limits::bound(side, &steps);
        println!("BOUND axis={axis:?} side={side:?} {bound:?}");
        Ok(bound)
    }

    /// The bounds of both axes; the largest sizes stay inside `work`.
    fn measure(&self, work: Rect, moves: bool) -> Result<[Bound; 2], Unrun> {
        let mut origin = self.opening;
        if moves {
            self.write(|client| client.set_position(self.id, work.x(), work.y()))?;
            origin = self.settle().ok_or((
                "a window that comes to rest",
                "the window did not come to rest after its move".to_owned(),
            ))?;
        }
        let room = |start: i32, work_start: i32, length: u32| {
            let end = i64::from(work_start) + i64::from(length);
            u32::try_from(end - i64::from(start)).unwrap_or(0)
        };
        let room = [
            room(origin.x(), work.x(), work.width()),
            room(origin.y(), work.y(), work.height()),
        ];
        let mut smallest = [Bound::Unproven; 2];
        for (index, axis) in [Axis::Width, Axis::Height].into_iter().enumerate() {
            let opening = axis.of(self.opening);
            smallest[index] = self.bound(axis, Side::Smallest, &limits::smaller(opening))?;
            self.bound(axis, Side::Largest, &limits::larger(opening, room[index]))?;
        }
        Ok(smallest)
    }

    fn restore(&self, moves: bool) -> Result<(), Unrun> {
        let (width, height) = (self.opening.width(), self.opening.height());
        self.write(|client| client.set_size(self.id, width, height))?;
        if moves {
            self.write(|client| client.set_position(self.id, self.opening.x(), self.opening.y()))?;
        }
        if self.settle() == Some(self.opening) {
            Ok(())
        } else {
            Err((
                "a window that takes its first frame back",
                "the opening frame was not restored".to_owned(),
            ))
        }
    }
}

fn work_area(client: &SystemAxClient, frame: Rect) -> Option<Rect> {
    let corner = Point {
        x: frame.x(),
        y: frame.y(),
    };
    let displays = client.displays().ok()?;
    let display = displays
        .into_iter()
        .find(|display| display.full_area.contains_point(corner))?;
    display.work_area.ok()
}

fn measure(client: Client, moves: bool) -> Result<(), Unrun> {
    if !accessibility_trusted() {
        return Err((
            "Accessibility permission",
            "the permission is not granted; nothing was started".to_owned(),
        ));
    }
    let end = Instant::now() + RUN;
    let mtm = MainThreadMarker::new().expect("the main thread (harness = false)");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    check_own_identity()?;
    pump(REST);
    check_no_controller()?;
    let url = installed(client)?;

    let instance = Instance::start(client, &url)?;
    let pid = instance.pid();
    println!("CLIENT pid={pid} bundle={}", client.bundle_id);
    let ax = SystemAxClient::new()
        .with_owned_apps(HashMap::from([(pid, client.bundle_id.to_owned())]), moves);
    let (id, opening) = opening_window(&ax, &instance)?;
    instance.check_private(client)?;
    check_no_controller()?;
    let work = work_area(&ax, opening).ok_or((
        "a window on a known display",
        "the work area of the window is unknown".to_owned(),
    ))?;
    println!(
        "CONTEXT work_area={}x{} opening={}x{} foreign_windows={:?}",
        work.width(),
        work.height(),
        opening.width(),
        opening.height(),
        ax.foreign_windows()
    );

    let subject = Subject {
        client: &ax,
        id,
        opening,
        end,
    };
    let smallest = subject.measure(work, moves);
    let restored = subject.restore(moves);
    let smallest = smallest?;
    restored?;
    check_no_controller()?;
    if smallest.contains(&Bound::Unproven) {
        return Err((
            "answers that repeat",
            "the smallest size did not reproduce; no limit is claimed".to_owned(),
        ));
    }
    Ok(())
}

pub fn run() {
    live_session::needs_disposable_desktop(NAME);
    let Some(name) = std::env::var_os("TESSERA_CLIENT_LIMITS") else {
        live_session::exit_unrun(
            NAME,
            "TESSERA_CLIENT_LIMITS=spotify or whatsapp",
            "the variable is not set",
        );
    };
    let moves = std::env::var("TESSERA_CLIENT_LIMITS_MOVE").as_deref() == Ok("1");
    let measured = match limits::client(&name.to_string_lossy()) {
        Some(client) => measure(client, moves),
        None => Err((
            "TESSERA_CLIENT_LIMITS=spotify or whatsapp",
            "the client is unknown".to_owned(),
        )),
    };
    match measured {
        Ok(()) => println!("{NAME}: ok"),
        // The instance of the client has ended by now: this call does not return.
        Err((needs, reason)) => live_session::exit_unrun(NAME, needs, &reason),
    }
}
