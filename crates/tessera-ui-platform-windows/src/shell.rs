// SPDX-License-Identifier: GPL-3.0-or-later
//! The process-wide WinUI 3 shell: runtime availability probe, run-lifetime anchor, and
//! (on Windows) the `windows-reactor` application owning the notification icon, HUD window,
//! and an open window slot for provider-declared windows.

pub mod lifetime;
#[cfg(windows)]
mod native;
pub mod probe;

#[cfg(windows)]
pub(crate) use native::show_hud;
#[cfg(windows)]
pub use native::{
    TrayContent, WindowFactory, hide_hud, publish, remove, set_action_sink, set_drawn,
};

#[cfg(windows)]
use std::sync::Mutex;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
#[cfg(windows)]
use windows::Management::Deployment::PackageManager;
#[cfg(windows)]
use windows::Win32::Foundation::HANDLE;
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::{
    FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
};
#[cfg(windows)]
use windows::Win32::System::StationsAndDesktops::{
    GetProcessWindowStation, GetUserObjectInformationW, UOI_FLAGS, USEROBJECTFLAGS,
};
#[cfg(windows)]
use windows::Win32::System::Threading::GetCurrentThreadId;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{RT_MANIFEST, WSF_VISIBLE};
#[cfg(windows)]
use windows::core::{HSTRING, PCWSTR};

#[cfg(windows)]
use crate::error::WinUiBootstrapError;
pub use probe::Unavailable;

#[cfg(windows)]
const MINIMUM_FRAMEWORK_MAJOR: u16 = 2;
#[cfg(windows)]
const FRAMEWORK_PACKAGE_PREFIX: &str = "Microsoft.WindowsAppRuntime.";
#[cfg(windows)]
const FRAMEWORK_PACKAGE_SUFFIX: &str = "_8wekyb3d8bbwe";

/// The manifest text that declares the self-contained runtime.
#[cfg(windows)]
const SELF_CONTAINED_MARKER: &[u8] = b"windows-reactor-self-contained";

/// Whether WinUI 3 can run in this process, answered from the executable, its folder
/// and the package registry. Never calls the reactor, which would show a message box.
#[cfg(windows)]
pub fn runtime() -> Result<(), Unavailable> {
    let self_contained_marker = manifest_names_runtime();
    probe::decide(probe::RuntimeFacts {
        self_contained_marker,
        runtime_beside_exe: std::env::current_exe().ok().is_some_and(|exe| {
            exe.parent()
                .is_some_and(|dir| dir.join("Microsoft.WindowsAppRuntime.dll").is_file())
        }),
        framework_installed: !self_contained_marker && framework_installed(),
    })
}

/// Whether this process can host WinUI 3 content: its window station is
/// visible. A session-0 process (a service, a bare-ssh launch) has none, and
/// the reactor's first ContentIsland input object fail-fasts there
/// (`0xC0000602` in `Microsoft.UI.Input.dll`) instead of returning an error.
#[cfg(windows)]
fn interactive_session() -> bool {
    station_is_visible(process_window_station_flags())
}

/// The visibility word (`UOI_FLAGS`) of this process's window station, if readable.
#[cfg(windows)]
fn process_window_station_flags() -> Option<u32> {
    // SAFETY: the station handle belongs to this process; the flags word is read before returning.
    unsafe {
        let station = GetProcessWindowStation().ok()?;
        let mut flags = USEROBJECTFLAGS::default();
        GetUserObjectInformationW(
            HANDLE(station.0),
            UOI_FLAGS,
            Some(std::ptr::addr_of_mut!(flags).cast::<std::ffi::c_void>()),
            std::mem::size_of::<USEROBJECTFLAGS>() as u32,
            None,
        )
        .ok()?;
        Some(flags.dwFlags)
    }
}

/// The pure predicate: the `UOI_FLAGS` word names a visible station.
#[cfg(windows)]
fn station_is_visible(flags: Option<u32>) -> bool {
    flags.is_some_and(|flags| flags & WSF_VISIBLE as u32 != 0)
}

/// The current user's package registry contains a supported framework family.
#[cfg(windows)]
fn framework_installed() -> bool {
    let Ok(manager) = PackageManager::new() else {
        return false;
    };
    let Ok(packages) = manager.FindPackagesByUserSecurityId(&HSTRING::new()) else {
        return false;
    };
    packages.into_iter().any(|package| {
        let Ok(id) = package.Id() else {
            return false;
        };
        let Ok(family) = id.FamilyName() else {
            return false;
        };
        let Ok(version) = id.Version() else {
            return false;
        };
        is_supported_framework(&family, version.Major)
    })
}

#[cfg(windows)]
fn is_supported_framework(family: &HSTRING, package_major: u16) -> bool {
    let family = &family[..];
    let prefix_len = FRAMEWORK_PACKAGE_PREFIX.len();
    let suffix_len = FRAMEWORK_PACKAGE_SUFFIX.len();
    if family.len() <= prefix_len + suffix_len
        || !matches_ascii(&family[..prefix_len], FRAMEWORK_PACKAGE_PREFIX)
        || !matches_ascii(
            &family[family.len() - suffix_len..],
            FRAMEWORK_PACKAGE_SUFFIX,
        )
    {
        return false;
    }
    let mut version_parts =
        family[prefix_len..family.len() - suffix_len].split(|unit| *unit == u16::from(b'.'));
    let Some(family_major) = version_parts.next().and_then(parse_ascii_u16) else {
        return false;
    };
    family_major >= MINIMUM_FRAMEWORK_MAJOR
        && package_major >= MINIMUM_FRAMEWORK_MAJOR
        && version_parts.all(|part| parse_ascii_u16(part).is_some())
}

#[cfg(windows)]
fn matches_ascii(value: &[u16], ascii: &str) -> bool {
    value.len() == ascii.len()
        && value
            .iter()
            .zip(ascii.bytes())
            .all(|(unit, byte)| *unit == u16::from(byte))
}

#[cfg(windows)]
fn parse_ascii_u16(value: &[u16]) -> Option<u16> {
    if value.is_empty() {
        return None;
    }
    value.iter().try_fold(0u16, |number, unit| {
        let digit = unit.checked_sub(u16::from(b'0'))?;
        if digit > 9 {
            return None;
        }
        number.checked_mul(10)?.checked_add(digit)
    })
}

/// The executable's embedded manifest (resource 1, type RT_MANIFEST) holds the marker.
#[cfg(windows)]
fn manifest_names_runtime() -> bool {
    // SAFETY: the resource handles come from this module and the locked bytes are
    // read-only for the life of the process; the slice is read before returning.
    unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            return false;
        };
        let resource = FindResourceW(
            Some(module),
            PCWSTR(std::ptr::without_provenance(1)),
            RT_MANIFEST,
        );
        if resource.is_invalid() {
            return false;
        }
        let size = SizeofResource(Some(module), resource) as usize;
        let Ok(loaded) = LoadResource(Some(module), resource) else {
            return false;
        };
        let data = LockResource(loaded).cast::<u8>();
        !data.is_null()
            && std::slice::from_raw_parts(data, size)
                .windows(SELF_CONTAINED_MARKER.len())
                .any(|window| window == SELF_CONTAINED_MARKER)
    }
}

/// Runs the shell application (notification icon, flyout, HUD and registered provider windows)
/// on this thread until it exits.
#[cfg(windows)]
fn run() -> Result<(), WinUiBootstrapError> {
    if !interactive_session() {
        // shortcut: no visible window station means no ContentIsland input; refuse
        // before the reactor runs. Upgrade if WinUI ever supports a headless start.
        return Err(WinUiBootstrapError::Run(
            "WinUI 3 needs an interactive desktop session".to_owned(),
        ));
    }
    windows_reactor::App::run_application::<native::ShellApp>(())
        .map_err(|error| WinUiBootstrapError::Run(error.to_string()))
}

/// The run is up: [`run`] is on its own thread and its window can be found by
/// the thread id. `false` while that thread is still starting.
#[cfg(windows)]
static STARTED: AtomicBool = AtomicBool::new(false);

/// The Win32 thread id of the run thread; zero until the thread names itself.
#[cfg(windows)]
static RUN_TID: AtomicU32 = AtomicU32::new(0);

/// The failure the run thread reported, if any: no later result can carry it.
#[cfg(windows)]
static FAILURES: Mutex<Vec<WinUiBootstrapError>> = Mutex::new(Vec::new());

/// Clears the run-session claims once the run thread has stopped. `RUN_TID`
/// goes first so callers never enumerate for a thread that is exiting;
/// `STARTED` goes last so a concurrent `open` either sees both flags or
/// neither and keeps its requests until the next `open` starts a fresh run.
#[cfg(windows)]
fn mark_run_stopped() {
    native::clear_remote();
    RUN_TID.store(0, Ordering::SeqCst);
    STARTED.store(false, Ordering::SeqCst);
}

/// Releases the run-session claims when the run thread ends, even by
/// unwinding: the run closure creates it first, so any panic still clears
/// the flags for the next open.
#[cfg(windows)]
struct RunSessionRelease;
#[cfg(windows)]
impl Drop for RunSessionRelease {
    fn drop(&mut self) {
        mark_run_stopped();
    }
}

/// How many times [`open_window`] waits for the shell mailbox, and how long each wait sleeps.
#[cfg(windows)]
const START_WAITS: u32 = 100;
#[cfg(windows)]
const START_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

/// Whether the shell can run in this process: the WinUI runtime is there, the session is
/// interactive and no earlier start failed.
#[cfg(windows)]
pub fn shell_available() -> bool {
    !native::FAILED.load(Ordering::SeqCst) && runtime().is_ok() && interactive_session()
}

/// Starts the shell run on its own thread when it is not up. False when it cannot run:
/// no WinUI runtime, no interactive session, or an earlier start failed.
#[cfg(windows)]
pub fn start_shell() -> bool {
    if !shell_available() {
        return false;
    }
    if STARTED.swap(true, Ordering::SeqCst) {
        return true;
    }
    let spawned = std::thread::Builder::new()
        .name("tessera-winui".to_owned())
        .spawn(move || {
            let _release = RunSessionRelease;
            // SAFETY: plain query of the thread this closure runs on.
            RUN_TID.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
            tracing::debug!("shell run starting");
            let ended = run();
            tracing::debug!(?ended, "shell run ended");
            if let Err(error) = ended {
                native::FAILED.store(true, Ordering::SeqCst);
                FAILURES.lock().expect("winui failure store").push(error);
            }
        });
    if spawned.is_err() {
        STARTED.store(false, Ordering::SeqCst);
        native::FAILED.store(true, Ordering::SeqCst);
        return false;
    }
    true
}

/// Opens a provider-declared window under `key` inside the shared shell run, starting the shell
/// on its own thread when it is not up yet. `prepare` runs once on the shell thread and returns
/// the view declarator that registers the window on each `Application::view` pass.
#[cfg(windows)]
pub fn open_window(key: &'static str, prepare: WindowFactory) -> Result<(), WinUiBootstrapError> {
    runtime().map_err(|unavailable| WinUiBootstrapError::Run(unavailable.to_string()))?;
    let mut pending = Some(prepare);
    for _ in 0..START_WAITS {
        if !start_shell() {
            return Err(WinUiBootstrapError::Run(
                "the WinUI shell cannot start".to_owned(),
            ));
        }
        if native::has_remote() {
            let factory = pending.take().expect("open_window factory consumed once");
            if native::open_window(key, factory) {
                return Ok(());
            }
            return Err(WinUiBootstrapError::Run(
                "the WinUI shell did not come up".to_owned(),
            ));
        }
        std::thread::sleep(START_WAIT);
    }
    Err(WinUiBootstrapError::Run(
        "the WinUI shell did not come up".to_owned(),
    ))
}

/// The failures the run thread reported since the last call, if any. This is
/// what `AppLifecycle::take_failures` drains: a window that failed to open
/// inside the action callback left no result to carry it.
#[cfg(windows)]
pub fn take_failures() -> Vec<WinUiBootstrapError> {
    std::mem::take(&mut *FAILURES.lock().expect("winui failure store"))
}

/// Removes and returns the oldest failure the run thread reported, if any.
#[cfg(windows)]
pub fn take_first_failure() -> Option<WinUiBootstrapError> {
    let mut failures = FAILURES.lock().expect("winui failure store");
    if failures.is_empty() {
        None
    } else {
        Some(failures.remove(0))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{WSF_VISIBLE, is_supported_framework, station_is_visible};
    use windows::core::HSTRING;

    fn supported(family: &str, package_major: u16) -> bool {
        is_supported_framework(&HSTRING::from(family), package_major)
    }

    #[test]
    fn only_a_visible_station_word_counts_as_interactive() {
        assert!(station_is_visible(Some(WSF_VISIBLE as u32)));
        assert!(station_is_visible(Some(WSF_VISIBLE as u32 | 0x2)));
        assert!(!station_is_visible(Some(0)));
        assert!(!station_is_visible(None));
    }

    #[test]
    fn framework_match_requires_supported_version_and_publisher() {
        assert!(supported("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe", 2));
        assert!(supported("Microsoft.WindowsAppRuntime.3_8wekyb3d8bbwe", 3));
        assert!(!supported("Microsoft.WindowsAppRuntime.1_8wekyb3d8bbwe", 1));
        assert!(!supported("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe", 1));
        assert!(!supported(
            "Microsoft.WindowsAppRuntime.2_otherpublisher",
            2
        ));
        assert!(!supported(
            "Microsoft.WindowsAppRuntime.2.invalid_8wekyb3d8bbwe",
            2
        ));
    }

    #[test]
    fn a_dead_run_session_stops_claiming_the_session() {
        use std::sync::atomic::Ordering;

        super::STARTED.store(true, Ordering::SeqCst);
        super::RUN_TID.store(0x4455_6677, Ordering::SeqCst);
        super::mark_run_stopped();
        assert!(
            !super::STARTED.load(Ordering::SeqCst),
            "a dead run still claims the session"
        );
        assert_eq!(
            super::RUN_TID.load(Ordering::SeqCst),
            0,
            "a dead run keeps its thread id"
        );
    }

    #[test]
    fn an_unwinding_run_still_releases_the_run_claim() {
        use std::sync::atomic::Ordering;

        super::STARTED.store(true, Ordering::SeqCst);
        super::RUN_TID.store(0x4455_6677, Ordering::SeqCst);
        let _ = std::panic::catch_unwind(|| {
            let _release = super::RunSessionRelease;
            panic!("the run thread unwinds");
        });
        assert!(
            !super::STARTED.load(Ordering::SeqCst),
            "an unwinding run still claims the session"
        );
        assert_eq!(
            super::RUN_TID.load(Ordering::SeqCst),
            0,
            "an unwinding run keeps its thread id"
        );
    }
}
