// SPDX-License-Identifier: GPL-3.0-or-later
//! Live accessibility check: the real iced daemon opens Preferences on About, and a client of
//! the OS accessibility API (AT-SPI on Linux, UI Automation on Windows, NSAccessibility on
//! macOS) drives it the way a screen reader does: it presses the recovery fold and the
//! reset-layouts button, finds the question by its dialog role and title, presses cancel and
//! sees the question go, then opens the advanced fold, toggles its switch and presses Undo and
//! checks the inverse reached the session. No harness: winit wants the main thread. Exit 0 PASS, 1 FAIL,
//! 3 UNRUN (no display, bus or accessibility service); UNRUN is never a pass.

use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, NativeWindow};
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, WorkspaceLayoutRow};
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, PreferencesModel, Timers};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;

static REPORT: std::sync::Mutex<Option<(tessera_ui_test_support::report::Report, Instant)>> =
    std::sync::Mutex::new(None);

/// The name this run reports under: each mode proves something else.
fn scenario() -> &'static str {
    std::env::args()
        .find_map(|arg| match arg.as_str() {
            "--tab-walk" => Some("tab_walk"),
            "--scale-geometry" => Some("scale_geometry"),
            "--scale-change" => Some("scale_change"),
            _ => None,
        })
        .unwrap_or("a11y_live")
}

fn finish_report(outcome: tessera_ui_test_support::report::Outcome<'_>) {
    if let Some((mut report, started)) = REPORT.lock().expect("test report lock").take() {
        report
            .case(scenario(), outcome, started.elapsed())
            .expect("write test report");
    }
}

/// The two geometry proofs, kept apart: the place at 200 % (`--scale-geometry`) and a real
/// change of scale under an open window (`--scale-change`). Neither grants the other.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Geometry {
    At200,
    Change,
}

/// The output to move to (`None`: measure where the window is), or why nothing is proven.
/// A DPI of 192 is 200 %, a backing scale of 2.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn geometry_plan(mode: Geometry, dpi: u32, outputs: &[u32]) -> Result<Option<usize>, String> {
    match mode {
        Geometry::At200 if dpi == 192 => Ok(None),
        Geometry::At200 => Err(format!("the window is at DPI {dpi}, not 192")),
        Geometry::Change => outputs
            .iter()
            .position(|other| *other != dpi)
            .map(Some)
            .ok_or_else(|| format!("every output reports DPI {dpi}")),
    }
}

/// Whether a size in device pixels changed in the ratio of the two DPIs: paint and tree
/// that both stayed at the old scale agree with each other and fail here.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn follows_scale(before: [i32; 2], from: u32, after: [i32; 2], to: u32) -> bool {
    before
        .iter()
        .zip(after)
        .all(|(a, b)| (f64::from(b) - f64::from(*a) * f64::from(to) / f64::from(from)).abs() <= 3.)
}

/// Deterministic checks of the judgements above: no window, and no native proof.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn check_geometry() {
    use Geometry::{At200, Change};
    assert_eq!(geometry_plan(At200, 192, &[192, 192]), Ok(None));
    assert!(geometry_plan(At200, 96, &[96, 192]).is_err());
    assert!(geometry_plan(At200, 144, &[144]).is_err());
    assert_eq!(geometry_plan(Change, 96, &[96, 144]), Ok(Some(1)));
    assert_eq!(geometry_plan(Change, 96, &[96, 192]), Ok(Some(1)));
    assert!(geometry_plan(Change, 96, &[96, 96]).is_err());
    assert!(follows_scale([153, 36], 96, [230, 54], 144));
    assert!(follows_scale([153, 36], 96, [306, 72], 192));
    assert!(!follows_scale([153, 36], 96, [153, 36], 144));
    assert!(!follows_scale([153, 36], 96, [153, 36], 192));
}

/// Whether the arguments ask for one route on a desktop in use (`--own-windows`): a scale
/// probe, or the screen reader walk (`--walk`). The route opens, reads, presses and moves only
/// the windows of this process: it sends no input, captures nothing, asks for no permission and
/// every change the walk makes ends in the test's own callback. It does take the keyboard while
/// its window is open. Every other use keeps the disposable-desktop guard.
#[cfg(target_os = "macos")]
fn own_windows(args: &[impl AsRef<str>]) -> Result<bool, &'static str> {
    let args: Vec<_> = args.iter().map(AsRef::as_ref).collect();
    if !args.contains(&"--own-windows") {
        return Ok(false);
    }
    match args[..] {
        [
            "--own-windows",
            "--scale-geometry" | "--scale-change" | "--walk",
        ]
        | [
            "--scale-geometry" | "--scale-change" | "--walk",
            "--own-windows",
        ] => Ok(true),
        _ => Err("--own-windows takes exactly one of --scale-geometry, --scale-change and --walk"),
    }
}

/// Deterministic cases of [`own_windows`].
#[cfg(target_os = "macos")]
fn check_own_windows() {
    assert_eq!(own_windows(&["--own-windows", "--scale-change"]), Ok(true));
    assert_eq!(own_windows(&["--own-windows", "--walk"]), Ok(true));
    assert_eq!(own_windows(&["--walk", "--own-windows"]), Ok(true));
    assert_eq!(
        own_windows(&["--scale-geometry", "--own-windows"]),
        Ok(true)
    );
    for guarded in [&[][..], &["--scale-change"], &["--walk"], &["--self-check"]] {
        assert_eq!(own_windows(guarded), Ok(false));
    }
    for refused in [
        &["--own-windows"][..],
        &["--own-windows", "--tab-walk"],
        &["--own-windows", "--self-check"],
        &["--own-windows", "--scale-geometry", "--scale-change"],
        &["--own-windows", "--scale-change", "--tab-walk"],
        &["--own-windows", "--walk", "--scale-change"],
        &["--own-windows", "--walk", "--tab-walk"],
        &["--own-windows", "--walk=all"],
        &["--own-windows", "--own-windows"],
    ] {
        assert!(own_windows(refused).is_err(), "{refused:?}");
    }
}

/// Ends a geometry run: exit 0 PASS, 1 FAIL, 3 UNRUN.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn end_geometry(code: i32, message: &str) -> ! {
    use tessera_ui_test_support::report::Outcome;
    finish_report(match code {
        0 => Outcome::Passed,
        3 => Outcome::Unrun(message),
        _ => Outcome::Failed(message),
    });
    println!("{message}");
    std::process::exit(code)
}
/// How long one step may wait for the tree to answer.
const STEP: Duration = Duration::from_secs(20);
/// How often a waiting step reads the tree again.
const POLL: Duration = Duration::from_millis(250);

/// The roles the check tells apart; every other node is `Other`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Dialog,
    Status,
    Other,
}

/// One node the client read: its name, its role, and the handle it presses it through.
struct Found<H> {
    name: String,
    role: Role,
    handle: H,
}

/// What a platform client does: read every node of this process, press one.
trait Client {
    type Handle;
    fn nodes(&self) -> Vec<Found<Self::Handle>>;
    /// Presses the node; false when the node has no press (a label of the same name).
    fn press(&self, handle: &Self::Handle) -> bool;
    /// Gives the session back what the client changed in it.
    fn finish(&self) {}
}

enum Step {
    Press(String),
    Shown(Role, String),
    Restored,
    Gone(Role, String),
}

impl Step {
    /// Runs the step once against the current tree; true when it is done.
    fn attempt<C: Client>(&self, client: &C) -> bool {
        let nodes = client.nodes();
        match self {
            Self::Restored => CHANGES.load(std::sync::atomic::Ordering::SeqCst) == 2,
            Self::Press(name) => nodes
                .iter()
                .filter(|node| node.name == *name)
                .any(|node| client.press(&node.handle)),
            Self::Shown(role, name) => nodes
                .iter()
                .any(|node| node.role == *role && node.name == *name),
            Self::Gone(role, name) => !nodes
                .iter()
                .any(|node| node.role == *role && node.name == *name),
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Restored => "debug setting restored".to_owned(),
            Self::Press(name) => format!("press {name:?}"),
            Self::Shown(role, name) => format!("{role:?} {name:?} shown"),
            Self::Gone(role, name) => format!("{role:?} {name:?} gone"),
        }
    }
}

static CHANGES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn steps(localizer: &Localizer) -> Vec<Step> {
    let text = |id: &str| localizer.text(id);
    vec![
        Step::Press(text("ui-section-debug-recovery")),
        // Bracket the required dialog with negative checks on the same AppKit tree.
        #[cfg(target_os = "macos")]
        Step::Gone(Role::Dialog, text("ui-reset-layouts-confirm-title")),
        Step::Press(text("ui-button-reset-layouts")),
        Step::Shown(Role::Dialog, text("ui-reset-layouts-confirm-title")),
        Step::Press(text("ui-reset-layouts-cancel")),
        Step::Gone(Role::Dialog, text("ui-reset-layouts-confirm-title")),
        Step::Press(text("ui-section-debug-advanced")),
        Step::Press(text("ui-label-show-debug-info")),
        Step::Press(text("ui-toast-undo")),
        Step::Restored,
    ]
}

/// A worker retries only after the daemon has dispatched another timer event.
/// A rendezvous channel discards stale ticks and never blocks the UI thread.
#[cfg(not(target_os = "macos"))]
struct Dispatch(std::sync::mpsc::Receiver<()>);

#[cfg(not(target_os = "macos"))]
impl Dispatch {
    fn new(runtime: &IcedRuntime) -> Self {
        use std::sync::mpsc::{TrySendError, sync_channel};
        let (send, receive) = sync_channel(0);
        runtime.every(
            POLL,
            Box::new(move || !matches!(send.try_send(()), Err(TrySendError::Disconnected(())))),
        );
        Self(receive)
    }

    fn wait(&self, deadline: Instant) -> bool {
        let remaining = deadline.saturating_duration_since(Instant::now());
        !remaining.is_zero() && self.0.recv_timeout(remaining).is_ok()
    }
}

/// Runs the steps in order on the calling thread and returns the verdict.
#[cfg(not(target_os = "macos"))]
fn drive<C: Client>(client: &C, steps: &[Step], dispatch: &Dispatch) -> i32 {
    for step in steps {
        let deadline = Instant::now() + STEP;
        while !step.attempt(client) {
            if !dispatch.wait(deadline) {
                return fail(client, step);
            }
        }
        println!("PASS a11y_live: {}", step.describe());
    }
    pass(client)
}

fn pass<C: Client>(client: &C) -> i32 {
    client.finish();
    #[cfg(not(target_os = "linux"))]
    finish_report(tessera_ui_test_support::report::Outcome::Passed);
    println!("PASS a11y_live: dialog and toast reached through the accessibility API");
    0
}

fn fail<C: Client>(client: &C, step: &Step) -> i32 {
    finish_report(tessera_ui_test_support::report::Outcome::Failed(&format!(
        "{} not reached",
        step.describe()
    )));
    let seen: Vec<_> = client
        .nodes()
        .into_iter()
        .map(|node| format!("{:?} {:?}", node.role, node.name))
        .collect();
    client.finish();
    println!(
        "FAIL a11y_live: {} not reached in {STEP:?}; tree: {seen:?}",
        step.describe()
    );
    1
}

fn main() -> ExitCode {
    // Headless and deterministic: opens no window and is not a native proof.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if std::env::args().any(|arg| arg == "--self-check") {
        check_geometry();
        platform::self_check();
        println!("PASS a11y_live: geometry self-check (deterministic, not a native proof)");
        return ExitCode::SUCCESS;
    }
    *REPORT.lock().expect("test report lock") = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::a11y_live",
        &[scenario()],
    )
    .expect("open test report")
    .map(|report| (report, Instant::now()));
    // Before anything that could open a window: a wrong combination runs nothing.
    #[cfg(target_os = "macos")]
    let own = match own_windows(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(own) => own,
        Err(why) => {
            finish_report(tessera_ui_test_support::report::Outcome::Unrun(why));
            println!("UNRUN a11y_live: {why}");
            return ExitCode::from(3);
        }
    };
    #[cfg(target_os = "macos")]
    if !own {
        if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
            finish_report(tessera_ui_test_support::report::Outcome::Unrun(
                "needs TESSERA_DISPOSABLE_DESKTOP=1",
            ));
        }
        tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("a11y_live");
    }
    let (_running, done) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if !matches!(
            done.recv_timeout(Duration::from_secs(240)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ) {
            return;
        }
        finish_report(tessera_ui_test_support::report::Outcome::Failed(
            "the check did not finish in time",
        ));
        println!("FAIL a11y_live: the check did not finish in time");
        std::process::exit(1);
    });
    let client = match platform::connect() {
        Ok(client) => client,
        Err(reason) => {
            finish_report(tessera_ui_test_support::report::Outcome::Unrun(&reason));
            println!("UNRUN a11y_live: {reason}");
            return ExitCode::from(3);
        }
    };
    #[cfg(target_os = "linux")]
    if std::env::args().any(|arg| arg == "--scale-geometry") {
        return platform::geometry_run(client);
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(mode) = std::env::args().find_map(|arg| match arg.as_str() {
        "--scale-geometry" => Some(Geometry::At200),
        "--scale-change" => Some(Geometry::Change),
        _ => None,
    }) {
        use tessera_ui::HudHost;
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let panel =
            tessera_ui::panel::Panel::build(&model, &localizer, 2, 3, "tall", [10, 132, 255]);
        let button = panel
            .scene(&[])
            .cells
            .into_iter()
            .find(|cell| cell.edit)
            .expect("edit control");
        let runtime = Rc::new(IcedRuntime::new(
            IcedRenderer::Wgpu,
            HudPlacement::WindowManager(NativeWindow {
                id: 0,
                width: 0,
                height: 0,
            }),
        ));
        let mut surface = runtime.create_panel().expect("guide surface");
        surface.show(&panel);
        platform::start_geometry(&runtime, client, button, mode);
        let code = runtime.run(&[]);
        end_geometry(1, &format!("FAIL scale_geometry: daemon exited ({code})"));
    }
    // In use by its owner: the walk must not reach the menu bar or anything beside the windows.
    #[cfg(target_os = "macos")]
    let client = if own { client.windows_only() } else { client };
    let localizer = Localizer::with_locale("en");
    let steps = steps(&localizer);
    let mut model = PreferencesModel::new(&localizer);
    model.workspace_layout_rows = vec![WorkspaceLayoutRow {
        workspace: 0,
        name: "Main".into(),
        layout: LayoutId::Floating,
    }];
    let runtime = Rc::new(IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    ));
    model.debug.debug_layout_info = false;
    #[cfg(target_os = "linux")]
    let walk = std::env::args().any(|arg| arg == "--tab-walk").then(|| {
        let sections = tessera_ui_test_support::test_support::extension::register_fake_extension();
        runtime.set_sections(sections.clone());
        platform::pages(model.clone(), sections)
    });
    let snapshot = std::cell::RefCell::new(model.clone());
    let snapshot = Rc::new(snapshot);
    let read = snapshot.clone();
    runtime.configure_preferences(
        model,
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change| {
            if let tessera_ui::PreferencesChange::SetDebugLayoutInfo(value) = change {
                let mut current = snapshot.borrow_mut();
                assert_ne!(current.debug.debug_layout_info, value);
                current.debug.debug_layout_info = value;
                CHANGES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            Ok(())
        }),
    );
    let action = preferences_page_action(SectionId::About);
    {
        let opener = Rc::clone(&runtime);
        runtime.once_after(
            Duration::from_secs(1),
            Box::new(move || opener.activate_action(&action)),
        );
    }
    #[cfg(target_os = "linux")]
    {
        let dispatch = Dispatch::new(&runtime);
        let worker = std::thread::spawn(move || match walk {
            Some(pages) => client.drive_walk(&pages, &dispatch),
            None => drive(&client, &steps, &dispatch),
        });
        platform::run(&runtime, worker)
    }
    #[cfg(not(target_os = "linux"))]
    {
        platform::start(&runtime, client, steps);
        let code = runtime.run(&[]);
        finish_report(tessera_ui_test_support::report::Outcome::Failed(
            "daemon exited before the check",
        ));
        println!("FAIL a11y_live: the daemon exited ({code})");
        ExitCode::FAILURE
    }
}

/// AT-SPI over the accessibility bus. The client turns `org.a11y.Status.IsEnabled` on, as a
/// screen reader does, and gives the old value back when it ends.
#[cfg(target_os = "linux")]
mod platform {
    use std::rc::Rc;

    use tessera_ui_iced::IcedRuntime;
    use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, block_on};

    use super::{AppLifecycle, Client, ExitCode, Found, POLL, Role, Timers};

    const REGISTRY: &str = "org.a11y.atspi.Registry";
    const ROOT: &str = "/org/a11y/atspi/accessible/root";
    const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
    /// `AtspiRole` numbers as `GetRole` answers them.
    const ATSPI_DIALOG: u32 = 16;
    const ATSPI_STATUS_BAR: u32 = 54;

    pub struct Atspi {
        session: Connection,
        bus: Connection,
        was_enabled: bool,
    }

    #[derive(PartialEq, Eq)]
    pub struct Node {
        dest: String,
        path: OwnedObjectPath,
    }

    pub fn connect() -> Result<Atspi, String> {
        let shown = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        if !shown("DISPLAY") && !shown("WAYLAND_DISPLAY") {
            return Err("no display session".into());
        }
        block_on(async {
            let session = Connection::session()
                .await
                .map_err(|error| format!("no session bus: {error}"))?;
            let was_enabled = status(&session, None)
                .await
                .map_err(|error| format!("no accessibility bus service: {error}"))?;
            status(&session, Some(true))
                .await
                .map_err(|error| format!("IsEnabled not writable: {error}"))?;
            let address: String = session
                .call_method(
                    Some("org.a11y.Bus"),
                    "/org/a11y/bus",
                    Some("org.a11y.Bus"),
                    "GetAddress",
                    &(),
                )
                .await
                .and_then(|reply| reply.body().deserialize())
                .map_err(|error| format!("no accessibility bus address: {error}"))?;
            let bus = zbus::connection::Builder::address(address.as_str())
                .build()
                .await
                .map_err(|error| format!("accessibility bus refused: {error}"))?;
            Ok(Atspi {
                session,
                bus,
                was_enabled,
            })
        })
    }

    /// Reads `org.a11y.Status.IsEnabled`, or writes it when `set` holds a value.
    async fn status(session: &Connection, set: Option<bool>) -> zbus::Result<bool> {
        let properties = Some("org.freedesktop.DBus.Properties");
        let (dest, path) = (Some("org.a11y.Bus"), "/org/a11y/bus");
        if let Some(value) = set {
            let body = ("org.a11y.Status", "IsEnabled", Variant::from(value));
            session
                .call_method(dest, path, properties, "Set", &body)
                .await?;
            return Ok(value);
        }
        let reply = session
            .call_method(
                dest,
                path,
                properties,
                "Get",
                &("org.a11y.Status", "IsEnabled"),
            )
            .await?;
        let value: OwnedVariant = reply.body().deserialize()?;
        bool::try_from(value)
    }

    impl Atspi {
        async fn call<B, R>(&self, node: &Node, iface: &str, method: &str, body: &B) -> Option<R>
        where
            B: zbus::export::serde::Serialize + zbus::DynamicType,
            R: for<'d> zbus::export::serde::Deserialize<'d> + zbus::Type,
        {
            let reply = self
                .bus
                .call_method(
                    Some(node.dest.as_str()),
                    &node.path,
                    Some(iface),
                    method,
                    body,
                )
                .await
                .ok()?;
            reply.body().deserialize().ok()
        }

        /// The applications on the bus that belong to this process.
        async fn own_applications(&self) -> Vec<Node> {
            let root = Node {
                dest: REGISTRY.into(),
                path: OwnedObjectPath::try_from(ROOT).expect("registry root path"),
            };
            let apps: Vec<(String, OwnedObjectPath)> = self
                .call(&root, ACCESSIBLE, "GetChildren", &())
                .await
                .unwrap_or_default();
            let mut own = Vec::new();
            for (dest, path) in apps {
                let pid: Option<u32> = self
                    .bus
                    .call_method(
                        Some("org.freedesktop.DBus"),
                        "/org/freedesktop/DBus",
                        Some("org.freedesktop.DBus"),
                        "GetConnectionUnixProcessID",
                        &(dest.as_str(),),
                    )
                    .await
                    .ok()
                    .and_then(|reply| reply.body().deserialize().ok());
                if pid == Some(std::process::id()) {
                    own.push(Node { dest, path });
                }
            }
            own
        }

        async fn walk(&self, node: Node, out: &mut Vec<Found<Node>>) {
            let mut stack = vec![node];
            while let Some(node) = stack.pop() {
                let role: u32 = self
                    .call(&node, ACCESSIBLE, "GetRole", &())
                    .await
                    .unwrap_or_default();
                let name: Option<OwnedVariant> = self
                    .call(
                        &node,
                        "org.freedesktop.DBus.Properties",
                        "Get",
                        &(ACCESSIBLE, "Name"),
                    )
                    .await;
                let children: Vec<(String, OwnedObjectPath)> = self
                    .call(&node, ACCESSIBLE, "GetChildren", &())
                    .await
                    .unwrap_or_default();
                stack.extend(children.into_iter().map(|(dest, path)| Node { dest, path }));
                out.push(Found {
                    name: name
                        .and_then(|value| String::try_from(value).ok())
                        .unwrap_or_default(),
                    role: match role {
                        ATSPI_DIALOG => Role::Dialog,
                        ATSPI_STATUS_BAR => Role::Status,
                        _ => Role::Other,
                    },
                    handle: node,
                });
            }
        }
    }

    pub fn geometry_run(client: Atspi) -> ExitCode {
        use tessera_ui::HudHost;
        use tessera_ui::hud::{HudPlacement, NativeWindow};
        use tessera_ui_iced::runtime::IcedRenderer;

        if !std::env::var("TESSERA_TEST_ENV")
            .is_ok_and(|profile| profile.starts_with("wayland-scale2:"))
        {
            super::finish_report(tessera_ui_test_support::report::Outcome::Unrun(
                "requires the private wayland-scale2 session",
            ));
            eprintln!("UNRUN scale_geometry: requires the private wayland-scale2 session");
            client.finish();
            return ExitCode::from(3);
        }
        let localizer = super::Localizer::with_locale("en");
        let model = super::PreferencesModel::new(&localizer);
        let mut panel =
            tessera_ui::panel::Panel::build(&model, &localizer, 2, 3, "tall", [10, 132, 255]);
        panel.change = "Geometry before".into();
        let before = panel
            .scene(&[])
            .cells
            .into_iter()
            .find(|cell| cell.edit)
            .expect("edit control");
        let mut after_panel = panel.clone();
        after_panel.change = "Geometry after".into();
        let after = after_panel
            .scene(&[])
            .cells
            .into_iter()
            .find(|cell| cell.edit)
            .expect("edit control");
        let runtime = Rc::new(IcedRuntime::new(
            IcedRenderer::Wgpu,
            HudPlacement::WindowManager(NativeWindow {
                id: 0,
                width: 0,
                height: 0,
            }),
        ));
        let mut surface = runtime.create_panel().expect("guide surface");
        surface.show(&panel);
        let (send, receive) = std::sync::mpsc::channel();
        runtime.every(
            POLL,
            Box::new(move || {
                if receive.try_recv().is_ok() {
                    surface.show(&after_panel);
                    false
                } else {
                    true
                }
            }),
        );
        let dispatch = super::Dispatch::new(&runtime);
        let worker = std::thread::spawn(move || {
            let result = (|| {
                let first = client.wait_geometry(&before, &dispatch)?;
                println!("PASS scale_geometry: initial button has logical bounds");
                send.send(())
                    .map_err(|_| "guide update channel closed".to_owned())?;
                let second = client.wait_geometry(&after, &dispatch)?;
                if first != second {
                    return Err("the guide button was replaced rather than updated".to_owned());
                }
                println!("PASS scale_geometry: active reader sees the updated button");
                Ok::<(), String>(())
            })();
            client.finish();
            if let Err(error) = result {
                super::finish_report(tessera_ui_test_support::report::Outcome::Failed(&format!(
                    "scale_geometry: {error}"
                )));
                eprintln!("FAIL scale_geometry: {error}");
                1
            } else {
                0
            }
        });
        run(&runtime, worker)
    }

    impl Atspi {
        fn wait_geometry(
            &self,
            expected: &tessera_ui::panel::Cell,
            dispatch: &super::Dispatch,
        ) -> Result<Node, String> {
            let deadline = std::time::Instant::now() + super::STEP;
            loop {
                if let Some(found) = self
                    .nodes()
                    .into_iter()
                    .find(|found| found.name == expected.name)
                {
                    let rect: Option<((i32, i32, i32, i32),)> = block_on(self.call(
                        &found.handle,
                        "org.a11y.atspi.Component",
                        "GetExtents",
                        &(1_u32,),
                    ));
                    if rect == Some(((expected.x, expected.y, expected.width, expected.height),)) {
                        return Ok(found.handle);
                    }
                }
                if !dispatch.wait(deadline) {
                    return Err(format!(
                        "button {:?} did not report its logical rectangle",
                        expected.name
                    ));
                }
            }
        }
    }

    // AccessKit exposes the controls as window siblings. Recover actual page
    // membership from the same core tree the renderer grafts into the shell.
    pub struct Page {
        slug: &'static str,
        navigation: String,
        descendants: std::collections::HashSet<String>,
    }

    pub fn pages(
        model: tessera_ui::PreferencesModel,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) -> Vec<Page> {
        use tessera_ui::preferences::WindowSession;
        use tessera_ui::preferences::pages::notices::state::NoticesState;
        use tessera_ui::preferences::pages::page_set::PageSet;
        use tessera_ui::preferences::pages::shell::nav_item_id;
        use tessera_ui::toolkit::id::{NodeId, Surface};

        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let snapshot = model.clone();
        let session = WindowSession::new(
            Rc::new(super::Localizer::with_locale("en")),
            Rc::new(|_| Ok(())),
            Rc::new(move || snapshot.clone()),
            NoticesState::new(window.clone(), content.clone(), false, false),
        )
        .with_sections(sections);
        let pages = PageSet::<tessera_ui_iced::IcedProfile>::new(session, window, content);
        super::SectionId::all()
            .iter()
            .copied()
            .filter(|id| id.offered(&model))
            .map(|id| {
                let page = pages.open(id).expect("offered page");
                let tree = page.tree();
                Page {
                    slug: id.id(),
                    navigation: nav_item_id(id).to_string(),
                    descendants: tree
                        .nodes()
                        .filter(|node| node.id != tree.root().id)
                        .map(|node| node.id.to_string())
                        .collect(),
                }
            })
            .collect()
    }

    impl Atspi {
        fn state(&self, node: &Node, bit: u32) -> bool {
            let state: Option<Vec<u32>> = block_on(self.call(node, ACCESSIBLE, "GetState", &()));
            state
                .and_then(|words| words.first().copied())
                .is_some_and(|word| word & (1 << bit) != 0)
        }

        fn accessible_id(&self, node: &Node) -> Option<String> {
            let value: OwnedVariant = block_on(self.call(
                node,
                "org.freedesktop.DBus.Properties",
                "Get",
                &(ACCESSIBLE, "AccessibleId"),
            ))?;
            String::try_from(value).ok()
        }

        fn tabs(&self) -> Vec<Node> {
            self.nodes()
                .into_iter()
                .filter_map(|item| {
                    let role: Option<u32> =
                        block_on(self.call(&item.handle, ACCESSIBLE, "GetRole", &()));
                    (role == Some(37)).then_some(item.handle) // ATSPI_ROLE_PAGE_TAB
                })
                .collect()
        }

        fn walk_tabs(&self, pages: &[Page], dispatch: &super::Dispatch) -> Result<(), String> {
            use std::process::Command;
            use std::time::Instant;
            let deadline = Instant::now() + super::STEP;
            let tabs = loop {
                let tabs = self.tabs();
                if !pages.is_empty() && tabs.len() == pages.len() {
                    break tabs;
                }
                if !dispatch.wait(deadline) {
                    return Err(format!("expected {} tabs, got {}", pages.len(), tabs.len()));
                }
            };
            for page in pages {
                let slug = page.slug;
                let tab = tabs
                    .iter()
                    .find(|tab| self.accessible_id(tab).as_ref() == Some(&page.navigation))
                    .ok_or_else(|| format!("{slug}: missing navigation item"))?;
                if !self.press(tab) {
                    return Err(format!("{slug}: section did not open"));
                }
                let deadline = Instant::now() + super::STEP;
                while !self.state(tab, 23) {
                    // ATSPI_STATE_SELECTED
                    if !dispatch.wait(deadline) {
                        return Err(format!("{slug}: section not selected"));
                    }
                }
                // First reach navigation from wherever opening left focus.
                for (key, initial) in [("Tab", true), ("Tab", false), ("shift+Tab", false)] {
                    let mut visit = tessera_ui_test_support::test_support::PageVisit::default();
                    let mut seen = std::collections::HashSet::new();
                    loop {
                        let owner = Command::new("xdotool")
                            .args(["getactivewindow", "getwindowpid"])
                            .output()
                            .map_err(|e| e.to_string())?;
                        if String::from_utf8_lossy(&owner.stdout).trim()
                            != std::process::id().to_string()
                        {
                            return Err(format!("{slug}: focus left the test window"));
                        }
                        let focused = || {
                            self.nodes().into_iter().find(|item| {
                                self.state(&item.handle, 12) // ATSPI_STATE_FOCUSED
                            })
                        };
                        let before = focused().map(|item| item.handle);
                        if !Command::new("xdotool")
                            .args(["key", "--clearmodifiers", key])
                            .status()
                            .is_ok_and(|s| s.success())
                        {
                            return Err(format!("{slug}: failed to send {key}"));
                        }
                        let deadline = Instant::now() + super::STEP;
                        let focus = loop {
                            if let Some(item) = focused()
                                && Some(&item.handle) != before.as_ref()
                            {
                                break item;
                            }
                            if !dispatch.wait(deadline) {
                                return Err(format!("{slug}: focus did not move after {key}"));
                            }
                        };
                        if tabs
                            .iter()
                            .any(|t| t.dest == focus.handle.dest && t.path == focus.handle.path)
                        {
                            if !initial && !visit.entered() {
                                return Err(format!("{slug}: {key} skipped page"));
                            }
                            println!("{slug}: {key} presses={}", seen.len() + 1);
                            break;
                        }
                        visit.observe(
                            self.accessible_id(&focus.handle)
                                .is_some_and(|id| page.descendants.contains(&id)),
                        );
                        if !seen.insert((focus.handle.dest, focus.handle.path.to_string())) {
                            return Err(format!("{slug}: {key} repeated {}", focus.name));
                        }
                    }
                }
            }
            Ok(())
        }
    }

    impl Atspi {
        pub fn drive_walk(&self, pages: &[Page], dispatch: &super::Dispatch) -> i32 {
            let result = self.walk_tabs(pages, dispatch);
            self.finish();
            if let Err(error) = result {
                super::finish_report(tessera_ui_test_support::report::Outcome::Failed(&format!(
                    "tab walk: {error}"
                )));
                eprintln!("FAIL tab walk: {error}");
                return 1;
            }
            0
        }
    }

    impl Client for Atspi {
        type Handle = Node;

        fn nodes(&self) -> Vec<Found<Node>> {
            block_on(async {
                let mut out = Vec::new();
                for app in self.own_applications().await {
                    self.walk(app, &mut out).await;
                }
                out
            })
        }

        fn press(&self, node: &Node) -> bool {
            block_on(self.call(node, "org.a11y.atspi.Action", "DoAction", &(0_i32,)))
                .unwrap_or(false)
        }

        fn finish(&self) {
            if !self.was_enabled {
                let _ = block_on(status(&self.session, Some(false)));
            }
        }
    }

    /// Keep dispatching AT-SPI requests until the client has restored the bus setting.
    pub fn run(runtime: &Rc<IcedRuntime>, worker: std::thread::JoinHandle<i32>) -> ExitCode {
        let worker = Rc::new(worker);
        let pending = Rc::downgrade(&worker);
        let daemon = Rc::downgrade(runtime);
        runtime.every(
            POLL,
            Box::new(move || {
                if pending
                    .upgrade()
                    .is_some_and(|worker| !worker.is_finished())
                {
                    return true;
                }
                if let Some(runtime) = daemon.upgrade() {
                    runtime.quit();
                }
                false
            }),
        );
        let code = runtime.run(&[]);
        if code != 0 || !worker.is_finished() {
            super::finish_report(tessera_ui_test_support::report::Outcome::Failed(
                "unexpected daemon exit",
            ));
            eprintln!("FAIL a11y_live: unexpected daemon exit ({code})");
            return ExitCode::FAILURE;
        }
        if matches!(
            Rc::into_inner(worker).map(|worker| worker.join()),
            Some(Ok(0))
        ) {
            super::finish_report(tessera_ui_test_support::report::Outcome::Passed);
            println!("PASS a11y_live: daemon returned after client finished");
            ExitCode::SUCCESS
        } else {
            super::finish_report(tessera_ui_test_support::report::Outcome::Failed(
                "accessibility worker failed",
            ));
            ExitCode::FAILURE
        }
    }
}

/// UI Automation from a worker thread (a UIA client must not run on the thread that owns the
/// windows it reads).
#[cfg(target_os = "windows")]
mod platform {
    use std::rc::Rc;

    use tessera_ui_iced::IcedRuntime;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromWindow,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
        IUIAutomationTogglePattern, TreeScope_Children, TreeScope_Descendants, UIA_InvokePatternId,
        UIA_StatusBarControlTypeId, UIA_TogglePatternId, UIA_WindowControlTypeId,
    };
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_TAB;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, PostMessageW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
        SetWindowPos, WM_KEYDOWN, WM_KEYUP,
    };
    use windows::core::BOOL;

    use super::{
        Client, Found, Geometry, Role, Step, check_geometry, drive, follows_scale, geometry_plan,
    };

    pub struct Uia(IUIAutomation);

    /// Checked on the worker thread, which is where the COM objects live.
    pub struct Pending;

    fn uia() -> Result<Uia, String> {
        // SAFETY: COM is initialized once on this thread before any COM call; no pointer is
        // passed.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|error| format!("COM refused: {error}"))?;
        // SAFETY: a plain in-process COM activation of the UI Automation client.
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map(Uia)
            .map_err(|error| format!("no UI Automation: {error}"))
    }

    pub fn connect() -> Result<Pending, String> {
        // Checked on a throwaway thread so the main thread keeps its own COM apartment.
        std::thread::spawn(|| uia().map(|_| Pending))
            .join()
            .map_err(|_| "UI Automation check panicked".to_owned())?
    }

    impl Uia {
        fn all(&self) -> windows::core::Result<Vec<IUIAutomationElement>> {
            // SAFETY: COM calls on the thread that created `self.0`; the returned interfaces
            // are owned references.
            unsafe {
                let condition = self.0.CreateTrueCondition()?;
                let tops = self
                    .0
                    .GetRootElement()?
                    .FindAll(TreeScope_Children, &condition)?;
                let mut out = Vec::new();
                for at in 0..tops.Length()? {
                    let top = tops.GetElement(at)?;
                    if top.CurrentProcessId()? as u32 != std::process::id() {
                        continue;
                    }
                    let below = top.FindAll(TreeScope_Descendants, &condition)?;
                    out.push(top);
                    for at in 0..below.Length()? {
                        out.push(below.GetElement(at)?);
                    }
                }
                Ok(out)
            }
        }
    }

    impl Client for Uia {
        type Handle = IUIAutomationElement;

        fn nodes(&self) -> Vec<Found<IUIAutomationElement>> {
            self.all()
                .unwrap_or_default()
                .into_iter()
                .map(|element| {
                    // SAFETY: property reads of an element owned by this thread.
                    let (name, kind) = unsafe {
                        (
                            element.CurrentName().map(|name| name.display().to_string()),
                            element.CurrentControlType(),
                        )
                    };
                    Found {
                        name: name.unwrap_or_default(),
                        role: match kind {
                            Ok(kind) if kind == UIA_WindowControlTypeId => Role::Dialog,
                            Ok(kind) if kind == UIA_StatusBarControlTypeId => Role::Status,
                            _ => Role::Other,
                        },
                        handle: element,
                    }
                })
                .collect()
        }

        fn press(&self, element: &IUIAutomationElement) -> bool {
            // SAFETY: pattern calls on an element owned by this thread.
            unsafe {
                if let Ok(invoke) =
                    element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                {
                    return invoke.Invoke().is_ok();
                }
                element
                    .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                    .and_then(|toggle| toggle.Toggle())
                    .is_ok()
            }
        }
    }

    /// Window-relative `[x, y, width, height]` of the pixels that differ between two captures
    /// of one window: what the change painted, taken from the screen and from nothing else.
    fn changed(before: &[u32], after: &[u32], width: usize) -> Option<[i32; 4]> {
        let mut found: Option<[usize; 4]> = None;
        for (at, _) in before
            .iter()
            .zip(after)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
        {
            let (x, y) = (at % width, at / width);
            let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
            found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
        }
        found.map(|[left, top, right, bottom]| {
            [left, top, right - left + 1, bottom - top + 1].map(|value| value as i32)
        })
    }

    fn close(painted: [i32; 4], reported: [i32; 4]) -> bool {
        painted
            .iter()
            .zip(reported)
            .all(|(a, b)| (*a - b).abs() <= 2)
    }

    /// The outline that focusing the control painted. Refuses focus that is elsewhere, pixels
    /// that still change, and a change that is not an outline.
    fn focus_paint(
        focused: bool,
        before: &[u32],
        after: [&[u32]; 2],
        width: usize,
    ) -> Result<[i32; 4], &'static str> {
        /// Device pixels: the widest outline at 200 %, with its soft edge.
        const OUTLINE: i32 = 8;
        if !focused {
            return Err("the focus is not on the control");
        }
        if after[0] != after[1] {
            return Err("the pixels are still changing");
        }
        let painted = changed(before, after[0], width).ok_or("nothing was painted")?;
        let [left, top, wide, high] = painted;
        let inside = before.iter().zip(after[0]).enumerate().any(|(at, (a, b))| {
            let (x, y) = ((at % width) as i32 - left, (at / width) as i32 - top);
            a != b && x.min(y).min(wide - 1 - x).min(high - 1 - y) >= OUTLINE
        });
        if inside {
            return Err("the change is not an outline");
        }
        let differs = |x: i32, y: i32| {
            let at = (top + y) as usize * width + (left + x) as usize;
            before[at] != after[0][at]
        };
        // Three quarters of each side: rounded and soft corners may leave gaps.
        let side = |length: i32, thick: i32, pixel: &dyn Fn(i32, i32) -> bool| {
            let covered = (0..length)
                .filter(|&along| (0..OUTLINE.min(thick)).any(|depth| pixel(along, depth)))
                .count();
            covered * 4 >= length as usize * 3
        };
        let whole = side(wide, high, &|along, depth| differs(along, depth))
            && side(wide, high, &|along, depth| differs(along, high - 1 - depth))
            && side(high, wide, &|along, depth| differs(depth, along))
            && side(high, wide, &|along, depth| differs(wide - 1 - depth, along));
        if !whole {
            return Err("a side of the outline is missing");
        }
        Ok(painted)
    }

    /// The judgement must accept a rounded outline and refuse paint that moved, focus
    /// elsewhere, pixels that change inside the same box, a filled block, corners alone and a
    /// missing side.
    fn check_measure() {
        const WIDTH: usize = 40;
        let before = vec![0_u32; WIDTH * 40];
        let mut outline = before.clone();
        for y in 4..34 {
            for x in 2..32 {
                if y == 4 || y == 33 || x == 2 || x == 31 {
                    outline[y * WIDTH + x] = 1;
                }
            }
        }
        let good = [outline.as_slice(); 2];
        let painted = focus_paint(true, &before, good, WIDTH).expect("outline");
        assert_eq!(painted, [2, 4, 30, 30]);
        assert!(!close(painted, [2, 1, 30, 30]));
        assert!(focus_paint(false, &before, good, WIDTH).is_err());
        let mut moving = outline.clone();
        moving[4 * WIDTH + 10] = 2;
        assert_eq!(changed(&before, &moving, WIDTH), Some(painted));
        assert!(focus_paint(true, &before, [&outline, &moving], WIDTH).is_err());
        let mut filled = outline.clone();
        filled[18 * WIDTH + 16] = 1;
        assert!(focus_paint(true, &before, [&filled, &filled], WIDTH).is_err());
        let mut rounded = outline.clone();
        for at in [
            4 * WIDTH + 2,
            4 * WIDTH + 31,
            33 * WIDTH + 2,
            33 * WIDTH + 31,
        ] {
            rounded[at] = 0;
        }
        assert_eq!(
            focus_paint(true, &before, [&rounded, &rounded], WIDTH),
            Ok(painted)
        );
        let mut corners = before.clone();
        for at in [
            4 * WIDTH + 2,
            4 * WIDTH + 31,
            33 * WIDTH + 2,
            33 * WIDTH + 31,
        ] {
            corners[at] = 1;
        }
        assert_eq!(changed(&before, &corners, WIDTH), Some(painted));
        assert!(focus_paint(true, &before, [&corners, &corners], WIDTH).is_err());
        let mut open = outline.clone();
        open[33 * WIDTH + 3..33 * WIDTH + 31].fill(0);
        assert_eq!(changed(&before, &open, WIDTH), Some(painted));
        assert!(focus_paint(true, &before, [&open, &open], WIDTH).is_err());
        let narrow = rect([640, -1818, 1694, 0]);
        let window = rect([14, -1786, 1694, -763]);
        let control = rect([1444, -829, 1674, -775]);
        assert_eq!(on_output(window, control, narrow), Ok(62));
        // Aligned to the left edge the control is off the screen.
        let left = rect([672, -1786, 2352, -763]);
        assert!(on_output(left, rect([2102, -829, 2332, -775]), narrow).is_err());
        // The control is there, but most of the window is not.
        let most = rect([-400, -1786, 1280, -763]);
        assert!(on_output(most, rect([1030, -829, 1260, -775]), narrow).is_err());
    }

    fn rect([left, top, right, bottom]: [i32; 4]) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The percentage of the window on `output`: more than half of it, and the whole control.
    fn on_output(window: RECT, control: RECT, output: RECT) -> Result<i64, String> {
        let size = |area: RECT| {
            i64::from((area.right - area.left).max(0)) * i64::from((area.bottom - area.top).max(0))
        };
        let shared = |area: RECT| {
            size(rect([
                area.left.max(output.left),
                area.top.max(output.top),
                area.right.min(output.right),
                area.bottom.min(output.bottom),
            ]))
        };
        if size(control) == 0 || shared(control) != size(control) {
            return Err(format!(
                "the control {control:?} is not whole on {output:?}"
            ));
        }
        if shared(window) * 2 <= size(window) {
            return Err(format!(
                "most of the window {window:?} is not on {output:?}"
            ));
        }
        Ok(shared(window) * 100 / size(window))
    }

    /// The pixels the screen shows inside `area`.
    fn capture(area: RECT) -> Result<Vec<u32>, String> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let mut pixels = vec![0_u32; usize::try_from(width * height).map_err(|e| e.to_string())?];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the GDI objects live and die here; `pixels` holds `height` rows of `width`.
        let lines = unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old = SelectObject(memory, bitmap.into());
            let copied = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                area.left,
                area.top,
                SRCCOPY,
            );
            SelectObject(memory, old);
            let lines = copied.map(|()| {
                GetDIBits(
                    memory,
                    bitmap,
                    0,
                    height as u32,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            });
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            lines
        };
        match lines {
            Ok(lines) if lines == height => Ok(pixels),
            other => Err(format!("screen capture failed: {other:?}")),
        }
    }

    /// The window rectangle and its pixels after one dispatch of the daemon.
    fn frame(
        hwnd: HWND,
        dispatch: &super::Dispatch,
        deadline: super::Instant,
    ) -> Result<(RECT, Vec<u32>), String> {
        if !dispatch.wait(deadline) {
            return Err("the daemon stopped answering".to_owned());
        }
        let mut area = RECT::default();
        // SAFETY: a live window of this process.
        unsafe { GetWindowRect(hwnd, &mut area) }.map_err(|error| error.to_string())?;
        Ok((area, capture(area)?))
    }

    /// Two equal whole frames in a row: a resized window repaints late.
    fn settle(
        hwnd: HWND,
        dispatch: &super::Dispatch,
        deadline: super::Instant,
    ) -> Result<(RECT, Vec<u32>), String> {
        let mut last = frame(hwnd, dispatch, deadline)?;
        loop {
            let next = frame(hwnd, dispatch, deadline)?;
            if next == last {
                return Ok(next);
            }
            if super::Instant::now() >= deadline {
                return Err("the window did not stop repainting".to_owned());
            }
            last = next;
        }
    }

    /// Whether the element UI Automation says has the keyboard is this one.
    fn has_focus(client: &Uia, element: &IUIAutomationElement) -> bool {
        // SAFETY: COM calls on the thread that created the client.
        unsafe {
            client
                .0
                .GetFocusedElement()
                .and_then(|focused| client.0.CompareElements(&focused, element))
                .is_ok_and(|same| same.as_bool())
        }
    }

    fn press_tab(hwnd: HWND) -> Result<(), String> {
        for (message, state) in [(WM_KEYDOWN, 0x000F_0001), (WM_KEYUP, 0xC00F_0001_u32)] {
            // SAFETY: a posted key message carries no pointer.
            unsafe {
                PostMessageW(
                    Some(hwnd),
                    message,
                    WPARAM(VK_TAB.0.into()),
                    LPARAM(state as isize),
                )
            }
            .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Gives the control the focus with Tab, compares the outline that appears with the
    /// rectangle UI Automation reports for it, and takes the focus away again.
    fn painted_matches(
        client: &Uia,
        hwnd: HWND,
        button: &IUIAutomationElement,
        dispatch: &super::Dispatch,
    ) -> Result<(String, [i32; 2]), String> {
        let deadline = super::Instant::now() + super::STEP;
        // SAFETY: a live window of this process; a refusal shows as a missing focus below.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        let before = settle(hwnd, dispatch, deadline)?;
        if has_focus(client, button) {
            return Err("the control had the focus before Tab".to_owned());
        }
        let width = (before.0.right - before.0.left) as usize;
        press_tab(hwnd)?;
        let mut seen = "no frame after Tab";
        let painted = loop {
            let (first, second) = match (
                frame(hwnd, dispatch, deadline),
                frame(hwnd, dispatch, deadline),
            ) {
                (Ok(first), Ok(second)) if super::Instant::now() < deadline => (first, second),
                _ => return Err(seen.to_owned()),
            };
            if first.0 != before.0 || second.0 != before.0 {
                return Err("the window moved while focusing".to_owned());
            }
            let focused = has_focus(client, button);
            match focus_paint(focused, &before.1, [&first.1, &second.1], width) {
                // The focus must still be there after the frames were taken.
                Ok(painted) if has_focus(client, button) => break painted,
                Ok(_) => seen = "the focus left during the capture",
                Err(error) => seen = error,
            }
        };
        // SAFETY: a property read of an element owned by this thread.
        let rect =
            unsafe { button.CurrentBoundingRectangle() }.map_err(|error| error.to_string())?;
        // Both in screen pixels: the capture starts at the window rectangle it was taken from.
        let painted = [
            painted[0] + before.0.left,
            painted[1] + before.0.top,
            painted[2],
            painted[3],
        ];
        let reported = [
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        ];
        let measured = format!("painted {painted:?}, reported {reported:?}");
        if !close(painted, reported) {
            return Err(measured);
        }
        press_tab(hwnd)?;
        while settle(hwnd, dispatch, deadline)? != before || has_focus(client, button) {
            if super::Instant::now() >= deadline {
                return Err("the outline stayed after the focus left".to_owned());
            }
        }
        Ok((measured, [painted[2], painted[3]]))
    }

    /// Every output with its effective DPI, as this per-monitor aware process sees it.
    fn outputs() -> Vec<(RECT, u32)> {
        unsafe extern "system" fn output(
            monitor: HMONITOR,
            _: HDC,
            area: *mut RECT,
            found: LPARAM,
        ) -> BOOL {
            let (mut x, mut y) = (0, 0);
            // SAFETY: the handle and rectangle are the ones the enumeration just gave, and
            // `found` is the vector `outputs` lends for the length of the call.
            unsafe {
                if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() {
                    (*(found.0 as *mut Vec<(RECT, u32)>)).push((*area, x));
                }
            }
            true.into()
        }
        let mut found = Vec::<(RECT, u32)>::new();
        let lend = LPARAM(&raw mut found as isize);
        // SAFETY: a synchronous enumeration; the callback keeps nothing.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(output), lend) };
        for (area, dpi) in &found {
            println!("scale_geometry: output {area:?} effective DPI {dpi}");
        }
        found
    }

    /// Moves the open window to `area`; Windows itself tells it the new DPI. The right edges
    /// meet: the control is at the right of the panel, and the output may be narrower than it.
    fn move_to(hwnd: HWND, area: RECT, dpi: u32, dispatch: &super::Dispatch) -> Result<(), String> {
        let deadline = super::Instant::now() + super::STEP;
        loop {
            let mut window = RECT::default();
            // SAFETY: reads of a live window of this process.
            let now = unsafe {
                GetWindowRect(hwnd, &mut window).map_err(|error| error.to_string())?;
                GetDpiForWindow(hwnd)
            };
            // The window gets its new size after its new DPI, so the edge is checked again.
            if now == dpi && window.right == area.right && window.top == area.top + 32 {
                return Ok(());
            }
            // SAFETY: a live window of this process; no pointer is passed.
            unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    area.right - (window.right - window.left),
                    area.top + 32,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .map_err(|error| error.to_string())?;
            if !dispatch.wait(deadline) {
                return Err(format!("the window did not reach DPI {dpi} at {area:?}"));
            }
        }
    }

    /// Where Windows says the window is: on the output `area`, at its DPI, with the whole
    /// control on it.
    fn placed(
        hwnd: HWND,
        element: &IUIAutomationElement,
        area: RECT,
        dpi: u32,
    ) -> Result<String, String> {
        let mut window = RECT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut x, mut y) = (0, 0);
        // SAFETY: reads of a live window, of the monitor Windows names for it and of an
        // element owned by this thread; the out pointers live for each call.
        let (now, control) = unsafe {
            GetWindowRect(hwnd, &mut window).map_err(|error| error.to_string())?;
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
            GetMonitorInfoW(monitor, &mut info)
                .ok()
                .map_err(|error| error.to_string())?;
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y)
                .map_err(|error| error.to_string())?;
            let control = element
                .CurrentBoundingRectangle()
                .map_err(|error| error.to_string())?;
            (GetDpiForWindow(hwnd), control)
        };
        if info.rcMonitor != area || now != dpi || x != dpi {
            return Err(format!(
                "the window is at DPI {now} on {:?} of DPI {x}, not at {dpi} on {area:?}",
                info.rcMonitor
            ));
        }
        let share = on_output(window, control, area)?;
        Ok(format!(
            "window DPI {now}, monitor DPI {x}, {share} % of the window and the whole control on it"
        ))
    }

    /// Measures the control; a change run then moves the same window to an output of another
    /// DPI and measures the same element again, with nothing reopened.
    fn measure(
        client: &Uia,
        element: &IUIAutomationElement,
        dispatch: &super::Dispatch,
        mode: Geometry,
    ) -> Option<(i32, String)> {
        // SAFETY: all UIA and DPI calls run on this COM thread against owned interfaces.
        let (hwnd, dpi) = unsafe {
            let walker = client.0.RawViewWalker().ok()?;
            let mut window = element.clone();
            loop {
                if let Ok(hwnd) = window.CurrentNativeWindowHandle()
                    && !hwnd.0.is_null()
                {
                    break (hwnd, GetDpiForWindow(hwnd));
                }
                window = walker.GetParentElement(&window).ok()?;
            }
        };
        let outputs = outputs();
        let dpis: Vec<_> = outputs.iter().map(|(_, dpi)| *dpi).collect();
        let target = match geometry_plan(mode, dpi, &dpis) {
            Ok(target) => target.map(|at| outputs[at]),
            Err(why) => return Some((3, format!("UNRUN {mode:?}: {why}"))),
        };
        let run = || -> Result<String, String> {
            let (first, size) = painted_matches(client, hwnd, element, dispatch)?;
            println!("PASS {mode:?}: Windows DPI {dpi}, {first}");
            let Some((area, next)) = target else {
                return Ok(format!("PASS {mode:?}: Windows place at 200 %"));
            };
            move_to(hwnd, area, next, dispatch)?;
            placed(hwnd, element, area, next)?;
            let (second, moved) = painted_matches(client, hwnd, element, dispatch)?;
            // Read again: the measurement counts only if the window stayed there.
            let place = placed(hwnd, element, area, next)?;
            println!("scale_change: {place}");
            if !follows_scale(size, dpi, moved, next) {
                return Err(format!(
                    "size {moved:?} at DPI {next} does not follow {size:?} at DPI {dpi}"
                ));
            }
            println!("PASS {mode:?}: Windows DPI {next}, same window and element, {second}");
            Ok(format!(
                "PASS {mode:?}: real change from DPI {dpi} to {next}"
            ))
        };
        Some(match run() {
            Ok(passed) => (0, passed),
            Err(error) => (1, format!("FAIL {mode:?}: {error}")),
        })
    }

    pub fn self_check() {
        check_measure();
    }

    pub fn start_geometry(
        runtime: &Rc<IcedRuntime>,
        _: Pending,
        expected: tessera_ui::panel::Cell,
        mode: Geometry,
    ) {
        self_check();
        check_geometry();
        let dispatch = super::Dispatch::new(runtime);
        std::thread::spawn(move || {
            let client = match uia() {
                Ok(client) => client,
                Err(reason) => super::end_geometry(3, &format!("UNRUN scale_geometry: {reason}")),
            };
            let deadline = super::Instant::now() + super::STEP;
            loop {
                let button = client
                    .nodes()
                    .into_iter()
                    .find(|node| node.name == expected.name);
                if let Some((code, message)) =
                    button.and_then(|found| measure(&client, &found.handle, &dispatch, mode))
                {
                    super::end_geometry(code, &message);
                }
                if !dispatch.wait(deadline) {
                    super::end_geometry(
                        1,
                        "FAIL scale_geometry: the panel button was not available to UI Automation",
                    );
                }
            }
        });
    }

    pub fn start(runtime: &Rc<IcedRuntime>, _: Pending, steps: Vec<Step>) {
        let dispatch = super::Dispatch::new(runtime);
        std::thread::spawn(move || match uia() {
            Ok(client) => std::process::exit(drive(&client, &steps, &dispatch)),
            Err(reason) => {
                super::finish_report(tessera_ui_test_support::report::Outcome::Unrun(&reason));
                println!("UNRUN a11y_live: {reason}");
                std::process::exit(3);
            }
        });
    }
}

/// NSAccessibility read in-process on the main thread, the protocol VoiceOver reads through:
/// it needs no Accessibility permission and leaves no TCC entry. The steps run as timers of the
/// daemon, so the event loop keeps turning between them.
#[cfg(target_os = "macos")]
mod platform {
    use super::Instant;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, class, msg_send, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSArray, NSString};
    use tessera_ui::Timers;
    use tessera_ui_iced::IcedRuntime;

    use super::{
        Client, Found, Geometry, POLL, Role, STEP, Step, check_geometry, fail, geometry_plan, pass,
    };

    pub struct AppKit {
        main: MainThreadMarker,
        missing: std::cell::RefCell<std::collections::BTreeSet<String>>,
        /// Start from the visible windows of this process, not from the application.
        windows_only: bool,
    }

    impl AppKit {
        pub fn windows_only(self) -> Self {
            Self {
                windows_only: true,
                ..self
            }
        }

        fn roots(&self) -> Vec<(Retained<AnyObject>, &'static str)> {
            let app: Retained<AnyObject> = NSApplication::sharedApplication(self.main).into();
            if !self.windows_only {
                return vec![(app, "<root>")];
            }
            // SAFETY: `NSApplication.windows` takes no argument and returns an array of windows.
            let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&app, windows] };
            windows
                .to_vec()
                .into_iter()
                // SAFETY: an argument-free read of an `NSWindow`.
                .filter(|window| unsafe { msg_send![window, isVisible] })
                .map(|window| (window, "<window>"))
                .collect()
        }
    }

    pub fn connect() -> Result<AppKit, String> {
        let main = MainThreadMarker::new().ok_or_else(|| "not on the main thread".to_owned())?;
        check_selector_guard();
        Ok(AppKit {
            main,
            missing: Default::default(),
            windows_only: false,
        })
    }

    fn class_name(object: &AnyObject) -> &'static str {
        object.class().name().to_str().unwrap_or("<unknown>")
    }

    // AppKit proxies can implement only part of NSAccessibility. Bind the
    // probe to the send so a different selector cannot slip through.
    macro_rules! guarded {
        ($missing:expr, $object:expr, $parent:expr, $selector:ident) => {{
            let object: &AnyObject = $object;
            // SAFETY: AppKit objects support NSObject introspection.
            let supported: bool = unsafe { msg_send![object, respondsToSelector: sel!($selector)] };
            if supported {
                // SAFETY: Each supported selector below takes no arguments and
                // returns a value or nullable object of the indicated type.
                unsafe { msg_send![object, $selector] }
            } else {
                $missing.borrow_mut().insert(format!(
                    "{} (parent {}) lacks {}",
                    class_name(object),
                    $parent,
                    stringify!($selector)
                ));
                Default::default()
            }
        }};
    }

    // This custom harness has no libtest runner. Exercise the missing-selector
    // path before polling, even on systems that never insert an AppKit proxy.
    fn check_selector_guard() {
        let object = objc2::runtime::NSObject::new();
        let missing = std::cell::RefCell::new(std::collections::BTreeSet::new());
        for _ in 0..2 {
            let pressed: bool = guarded!(missing, &object, "Parent", tesseraMissingPress);
            assert!(!pressed);
        }
        let value: Option<Retained<NSString>> =
            guarded!(missing, &object, "Parent", tesseraMissingTitle);
        assert!(value.is_none());
        let proxy: bool = guarded!(missing, &object, "Parent", isProxy);
        assert!(!proxy);
        assert_eq!(
            missing.into_inner(),
            std::collections::BTreeSet::from([
                "NSObject (parent Parent) lacks tesseraMissingPress".to_owned(),
                "NSObject (parent Parent) lacks tesseraMissingTitle".to_owned(),
            ])
        );
    }

    fn text(value: Option<Retained<NSString>>) -> String {
        value.map(|value| value.to_string()).unwrap_or_default()
    }

    impl Client for AppKit {
        type Handle = (Retained<AnyObject>, &'static str);

        fn nodes(&self) -> Vec<Found<Self::Handle>> {
            let mut stack = self.roots();
            let mut out = Vec::new();
            while let Some((object, parent)) = stack.pop() {
                let children: Option<Retained<NSArray<AnyObject>>> =
                    guarded!(self.missing, &object, parent, accessibilityChildren);
                if let Some(children) = children {
                    let class = class_name(&object);
                    stack.extend(children.to_vec().into_iter().map(|child| (child, class)));
                }
                let title = text(guarded!(self.missing, &object, parent, accessibilityTitle));
                let subrole = text(guarded!(
                    self.missing,
                    &object,
                    parent,
                    accessibilitySubrole
                ));
                out.push(Found {
                    name: if title.is_empty() {
                        text(guarded!(self.missing, &object, parent, accessibilityLabel))
                    } else {
                        title
                    },
                    role: match (
                        text(guarded!(self.missing, &object, parent, accessibilityRole)).as_str(),
                        subrole.as_str(),
                    ) {
                        (_, "AXDialog") => Role::Dialog,
                        (_, "AXApplicationStatus") => Role::Status,
                        _ => Role::Other,
                    },
                    handle: (object, parent),
                });
            }
            out
        }

        fn press(&self, (object, parent): &Self::Handle) -> bool {
            guarded!(self.missing, object, parent, accessibilityPerformPress)
        }

        fn finish(&self) {
            for diagnostic in self.missing.borrow().iter() {
                println!("a11y_live: {diagnostic}");
            }
        }
    }

    /// Runs step `at`, then schedules itself again on the daemon's timers until every step
    /// passed or one ran out of time.
    fn poll(
        runtime: Rc<IcedRuntime>,
        client: Rc<AppKit>,
        steps: Rc<Vec<Step>>,
        at: usize,
        since: Instant,
    ) {
        let Some(step) = steps.get(at) else {
            std::process::exit(pass(&*client))
        };
        let next = if step.attempt(&*client) {
            println!("PASS a11y_live: {}", step.describe());
            (at + 1, Instant::now())
        } else if since.elapsed() > STEP {
            std::process::exit(fail(&*client, step))
        } else {
            (at, since)
        };
        let again = Rc::clone(&runtime);
        runtime.once_after(
            POLL,
            Box::new(move || poll(again, client, steps, next.0, next.1)),
        );
    }

    /// Every screen's visible frame and its backing scale as a DPI.
    fn screens() -> Vec<(objc2_foundation::NSRect, u32)> {
        // SAFETY: `NSScreen.screens` takes no argument and returns an array of screens.
        let screens: Retained<NSArray<AnyObject>> = unsafe { msg_send![class!(NSScreen), screens] };
        screens
            .to_vec()
            .into_iter()
            .map(|screen| {
                // SAFETY: both are argument-free reads of an `NSScreen`.
                let (scale, area): (f64, objc2_foundation::NSRect) = unsafe {
                    (
                        msg_send![&screen, backingScaleFactor],
                        msg_send![&screen, visibleFrame],
                    )
                };
                println!("geometry: screen {area:?} scale {scale}");
                (area, dpi(scale))
            })
            .collect()
    }

    fn dpi(scale: f64) -> u32 {
        (scale * 96.).round() as u32
    }

    /// The first reading of a change run. It keeps the element and its window alive, so
    /// that a replacement cannot take their address.
    #[derive(Clone)]
    struct First {
        element: Retained<AnyObject>,
        window: Retained<AnyObject>,
        scale: f64,
        next: u32,
    }

    fn agrees(want: [f64; 4], values: [f64; 4]) -> bool {
        values.iter().zip(want).all(|(a, b)| (*a - b).abs() <= 2.0)
    }

    /// Judges a reading at the new scale. AppKit points stay put when the tree follows: a
    /// tree not published again keeps the old device pixels and so reports other points.
    /// Nothing here looks at the paint.
    fn followed(
        first: &First,
        element: &AnyObject,
        window: &AnyObject,
        want: [f64; 4],
        values: [f64; 4],
    ) -> Result<(), &'static str> {
        if !std::ptr::eq(&*first.element, element) {
            return Err("another element answers to the name");
        }
        if !std::ptr::eq(&*first.window, window) {
            return Err("the element is in another window");
        }
        if !agrees(want, values) {
            return Err("the tree did not follow the new scale");
        }
        Ok(())
    }

    /// Deterministic negatives of [`followed`]: substitutes and a tree left stale.
    fn check_followed() {
        let object = || -> Retained<AnyObject> { objc2::runtime::NSObject::new().into() };
        let first = First {
            element: object(),
            window: object(),
            scale: 1.,
            next: 192,
        };
        let (element, window, other) = (&*first.element, &*first.window, object());
        let want = [10., 20., 100., 36.];
        assert_eq!(followed(&first, element, window, want, want), Ok(()));
        assert!(followed(&first, &other, window, want, want).is_err());
        assert!(followed(&first, element, &other, want, want).is_err());
        // From scale 1 to 2 with no new tree: the old pixels read as half the points.
        let stale = want.map(|value| value / 2.);
        assert!(followed(&first, element, window, want, stale).is_err());
    }

    fn poll_geometry(
        runtime: Rc<IcedRuntime>,
        client: Rc<AppKit>,
        expected: Rc<tessera_ui::panel::Cell>,
        since: Instant,
        mut last: Option<String>,
        mode: Geometry,
        first: Option<First>,
    ) {
        for found in client
            .nodes()
            .into_iter()
            .filter(|node| node.name == expected.name)
        {
            let (object, parent) = found.handle;
            let window: Option<Retained<AnyObject>> =
                guarded!(client.missing, &object, parent, accessibilityWindow);
            let Some(window) = window else { continue };
            let scale: f64 = guarded!(
                client.missing,
                &window,
                "accessibilityWindow",
                backingScaleFactor
            );
            let actual: objc2_foundation::NSRect =
                guarded!(client.missing, &object, parent, accessibilityFrame);
            let outer: objc2_foundation::NSRect = guarded!(
                client.missing,
                &window,
                "accessibilityWindow",
                accessibilityFrame
            );
            let values = [
                actual.origin.x - outer.origin.x,
                outer.origin.y + outer.size.height - actual.origin.y - actual.size.height,
                actual.size.width,
                actual.size.height,
            ];
            let want = [
                f64::from(expected.x),
                f64::from(expected.y),
                f64::from(expected.width),
                f64::from(expected.height),
            ];
            match &first {
                Some(first) if dpi(scale) == first.next => {
                    match followed(first, &object, &window, want, values) {
                        Ok(()) => super::end_geometry(
                            0,
                            &format!(
                                "PASS {mode:?}: macOS same window and element, scale {} to \
                                 {scale}, frame {values:?} matches the scene in the tree only; \
                                 paint not measured, not 3.3",
                                first.scale
                            ),
                        ),
                        Err(why) => println!("{mode:?}: not yet: {why}"),
                    }
                }
                // The window has not reached the other screen.
                Some(_) => {}
                None => {
                    let screens = screens();
                    let dpis: Vec<_> = screens.iter().map(|(_, dpi)| *dpi).collect();
                    let target = match geometry_plan(mode, dpi(scale), &dpis) {
                        Ok(target) => target.map(|at| screens[at]),
                        Err(why) => super::end_geometry(3, &format!("UNRUN {mode:?}: {why}")),
                    };
                    if agrees(want, values) {
                        let measured = format!(
                            "macOS tree at scale {scale}, frame {values:?} matches the scene; \
                             paint not measured, not 3.3"
                        );
                        let Some((area, next)) = target else {
                            super::end_geometry(0, &format!("PASS {mode:?}: {measured}"));
                        };
                        println!("{mode:?}: {measured}");
                        // SAFETY: `window` is the live `NSWindow` of the panel, on the main
                        // thread.
                        let () = unsafe { msg_send![&window, setFrameOrigin: area.origin] };
                        let first = First {
                            element: object,
                            window,
                            scale,
                            next,
                        };
                        let again = Rc::clone(&runtime);
                        runtime.once_after(
                            POLL,
                            Box::new(move || {
                                poll_geometry(
                                    again,
                                    client,
                                    expected,
                                    Instant::now(),
                                    None,
                                    mode,
                                    Some(first),
                                )
                            }),
                        );
                        return;
                    }
                }
            }
            last = Some(format!("macOS actual {values:?}, painted {want:?}"));
        }
        if since.elapsed() > STEP {
            let reason = last.unwrap_or_else(|| {
                "the panel button was not available to NSAccessibility".to_owned()
            });
            super::end_geometry(1, &format!("FAIL scale_geometry: {reason}"));
        }
        let again = Rc::clone(&runtime);
        runtime.once_after(
            POLL,
            Box::new(move || poll_geometry(again, client, expected, since, last, mode, first)),
        );
    }

    /// macOS compares with the scene, not with pixels.
    pub fn self_check() {
        check_selector_guard();
        check_followed();
        super::check_own_windows();
    }

    pub fn start_geometry(
        runtime: &Rc<IcedRuntime>,
        client: AppKit,
        expected: tessera_ui::panel::Cell,
        mode: Geometry,
    ) {
        check_geometry();
        check_followed();
        let again = Rc::clone(runtime);
        runtime.once_after(
            POLL,
            Box::new(move || {
                poll_geometry(
                    again,
                    Rc::new(client),
                    Rc::new(expected),
                    Instant::now(),
                    None,
                    mode,
                    None,
                )
            }),
        );
    }

    pub fn start(runtime: &Rc<IcedRuntime>, client: AppKit, steps: Vec<Step>) {
        let again = Rc::clone(runtime);
        runtime.once_after(
            std::time::Duration::from_secs(2),
            Box::new(move || poll(again, Rc::new(client), Rc::new(steps), 0, Instant::now())),
        );
    }
}
