// SPDX-License-Identifier: GPL-3.0-or-later
//! Real macOS Accessibility client over `AXUIElement` (public ApplicationServices API only).
#![allow(unsafe_code)]
mod observer;
mod pick;

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::DropGuard;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSScreen, NSWorkspace};
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFPreferencesGetAppBooleanValue, CFRetained,
    CFString, CFType, CFUUID, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayIsBuiltin, CGDisplayMirrorsDisplay, CGDisplayModelNumber,
    CGDisplayRotation, CGDisplayScreenSize, CGDisplaySerialNumber, CGDisplayVendorNumber, CGError,
    CGEvent, CGEventSource, CGEventSourceStateID, CGGetActiveDisplayList, CGMainDisplayID,
    CGMouseButton, CGRectMakeWithDictionaryRepresentation, CGWarpMouseCursorPosition,
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds, kCGWindowLayer,
    kCGWindowOwnerPID,
};
use objc2_foundation::{NSNumber, NSString};
use tessera_backend::WindowId;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_core::backoff::{Backoff, BackoffPolicy};
use tessera_core::geometry::{Rect, bottom_left_frame_to_top_left};
use tessera_core::window::{counts_as_minimized, holds_focus};

use super::rational_scale_from_factor;
use super::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxObservation, AxSink, AxWindowKind,
    AxWindowSnapshot, ScreenInfo, ScreenWindow, output_id_of, rotation_of, screen_info_of,
    without_mirrors,
};
use crate::error::lock;
use crate::error::{AxError, DisplayReadError};
use crate::hotkeys::{HotkeyError, HotkeyRegistration, HotkeySink};
use crate::registry::{Entry, TrackedWindows};
use tessera_core::rules::{AppWindowVerdict, is_app_window};
use tracking::{LastKnown, Settled};

mod attributes;
mod ax;
mod reads;
mod snapshot;
mod tracking;
use attributes::*;
use reads::per_app;
pub use snapshot::*;
/// Attributes whose settability is reported on every snapshot.
const WRITABLE: [AxAttribute; 4] = [
    AxAttribute::Position,
    AxAttribute::Size,
    AxAttribute::Focused,
    AxAttribute::Minimized,
];
/// Default budget for writes and child-window reads, including apps under load.
const AX_MESSAGING_TIMEOUT_SECONDS: f32 = 1.0;
/// Only the application root's inventory reads of an app already listed once use the shorter
/// scan budget; the first read has the default one, since a launching or loaded app answers
/// slowly.
const AX_APP_SCAN_TIMEOUT_SECONDS: f32 = 0.25;
/// A busy app must not consume the scan budget again on every event-driven scan: the first
/// timeout skips it for this long, and each further one doubles that, up to the cap.
pub const AX_APP_READ_POLICY: BackoffPolicy = BackoffPolicy {
    threshold: 1,
    base: Duration::from_secs(5),
    max: Duration::from_secs(60),
};

/// The system clock unless a test injects one.
struct AxClock(Arc<dyn Clock>);

impl Default for AxClock {
    fn default() -> Self {
        Self(Arc::new(SystemClock))
    }
}

/// `AXUIElementRef` is an immutable CF token; AX calls are Mach IPC to the target process.
struct Element(CFRetained<AXUIElement>);

// A clone retains the same CF token; `reconcile` reads it with the registry unlocked.
impl Clone for Element {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
// SAFETY: `AXUIElementRef` is an immutable CF token; every AX call through it is Mach IPC to
// the target process. Apple documents no thread affinity and `objc2-application-services`
// does not vouch for one; this backend already calls AX from the observer thread, and the
// registry mutex only serialises the `Vec`, not the AX calls.
unsafe impl Send for Element {}

// CF identity is the identity of a window element, and the merge keeps one
// element under one id.
impl PartialEq for Element {
    fn eq(&self, other: &Self) -> bool {
        let a: &CFType = self.0.as_ref();
        let b: &CFType = other.0.as_ref();
        a == b
    }
}

/// Rounds a CoreGraphics coordinate to the integer pixel grid (saturating; NaN is 0).
#[allow(clippy::cast_possible_truncation)]
fn px(v: f64) -> i32 {
    v.round() as i32
}

/// Rounds a CoreGraphics length to pixels, never negative (saturating; NaN is 0).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn extent(v: f64) -> u32 {
    v.round().max(0.0) as u32
}

/// The pointer in global top-left coordinates like AX; a null event carries the current one.
fn current_pointer() -> Option<(i32, i32)> {
    let event = CGEvent::new(None)?;
    let point = CGEvent::location(Some(&event));
    Some((px(point.x), px(point.y)))
}

/// [`AxClient`] backed by the system Accessibility API.
#[derive(Default)]
pub struct SystemAxClient {
    registry: Arc<Mutex<TrackedWindows<Element>>>,
    /// Raised after every inventory read, never consumed here: it only asks the observer
    /// thread to subscribe the windows the read registered. The thread, not `windows`, does
    /// the AX registration and announces, so no event sink runs under the session's lock.
    inventory_ready: Arc<AtomicBool>,
    /// The last snapshot read of each window; see [`LastKnown`].
    last_known: Mutex<LastKnown<AxWindowSnapshot>>,
    /// The apps whose window list failed in the previous scan, so a failure is logged once.
    failed_apps: Mutex<HashSet<u32>>,
    /// Apps that timed out, each with its backoff circuit. A relaunched app has a new pid,
    /// so it starts without an entry.
    retry_after: Mutex<HashMap<u32, Backoff>>,
    /// Apps a notification came from, or that the observer attached to, since their last
    /// read: such an app answers again, so its next read does not wait for the backoff.
    heard: Arc<Mutex<HashSet<u32>>>,
    /// Time source of the per-pid backoff.
    clock: AxClock,
    /// Apps whose window list was read at least once; only these get the short scan budget.
    listed_apps: Mutex<HashSet<u32>>,
    /// Whether the last scan failed to list every app other than Tessera (and saw one).
    foreign_unreadable: AtomicBool,
    /// Start no observer, so the session falls back to the inventory poll (smoke hook).
    force_poll: bool,
    /// Read only the other processes of this bundle; `None`, the only value of a shipped
    /// build, reads every regular app.
    only_app: Option<&'static str>,
    #[cfg(feature = "test-doubles")]
    probe_target: Mutex<Option<ProbeTarget>>,
}

#[cfg(feature = "test-doubles")]
#[derive(Clone, Copy)]
struct ProbeTarget {
    number: u32,
    point: (i32, i32),
}

/// What one scan of the running apps found, before it is merged with the registry.
#[derive(Default)]
struct ScanOutcome {
    fresh: Vec<(u32, String, Element)>,
    /// Parallel to `fresh`: the window came only from `off_list_windows`, not `AXWindows`.
    off_list: Vec<bool>,
    /// Apps whose window list could not be read, or one of whose windows had an unreadable
    /// subrole (the replay and the warning cover both).
    failed: HashSet<u32>,
    /// Apps whose `AXWindows` list itself could not be read.
    unlisted: HashSet<u32>,
    reasons: HashMap<u32, (String, UnreadableReason)>,
    /// The apps other than Tessera that the scan tried.
    foreign: HashSet<u32>,
}

/// What the scan of one app read; each window with whether only `off_list_windows` named it.
struct AppScan {
    windows: Vec<(Element, bool)>,
    subrole_unreadable: bool,
}

/// Why an app's windows are left out of a scan; only the log reads it.
#[derive(Debug, PartialEq)]
enum UnreadableReason {
    /// The `AXWindows` list answered with this error.
    WindowList(AxError),
    /// The list was read, but one window's subrole was not.
    SubroleUnreadable,
}

impl ScanOutcome {
    fn list_unreadable(&mut self, pid: u32, app_id: String, error: &AxError) {
        self.failed.insert(pid);
        self.unlisted.insert(pid);
        self.reasons
            .insert(pid, (app_id, UnreadableReason::WindowList(*error)));
    }

    fn subrole_unreadable(&mut self, pid: u32, app_id: &str) {
        self.failed.insert(pid);
        self.reasons.insert(
            pid,
            (app_id.to_owned(), UnreadableReason::SubroleUnreadable),
        );
    }
}

impl SystemAxClient {
    /// Sets whether `observe` starts no observer. The caller reads any environment.
    #[must_use]
    pub fn with_force_poll(mut self, force_poll: bool) -> Self {
        self.force_poll = force_poll;
        self
    }

    /// Replaces the time source of the per-pid read backoff (tests move it by hand).
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = AxClock(clock);
        self
    }

    /// Supply the host's window number and a synthetic pointer without sampling the desktop.
    #[cfg(feature = "test-doubles")]
    pub fn point_at_host(&self, number: u32, point: (i32, i32)) {
        *lock(&self.probe_target) = Some(ProbeTarget { number, point });
    }

    /// Reads only the other processes of the bundle `only_app`, regular apps or not: a probe
    /// measures its own test apps and leaves the windows of the person alone.
    #[cfg(feature = "test-doubles")]
    #[must_use]
    pub fn with_only_app(mut self, only_app: &'static str) -> Self {
        self.only_app = Some(only_app);
        self
    }

    #[must_use]
    pub fn new() -> Self {
        // SAFETY: system-wide element is a process-global token; setting the messaging
        // timeout on it establishes the process-default timeout across all AXUIElements.
        // The documented failures (non-positive timeout, invalid element) cannot happen
        // with this constant and element; if one does, the system default of ~6 s stays
        // and a hung app can block the main thread that long, so say so and carry on.
        unsafe {
            let sys = AXUIElement::new_system_wide();
            if let Err(error) = check(sys.set_messaging_timeout(AX_MESSAGING_TIMEOUT_SECONDS)) {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::MACOS_SLUG,
                    &format_args!(
                        "AX messaging timeout not set; a hung app can block for the system default (~6 s) error={:?}",
                        error
                    ),
                );
            }
        }
        Self::default()
    }

    /// Writes need the TCC grant. This never prompts: the system prompt belongs to the
    /// Preferences permissions page the user clicks (`tessera-ui-macos`), never to a mutation.
    fn authorize_write(&self) -> Result<(), AxError> {
        if self.only_app.is_some() {
            return Err(AxError::ActionUnsupported);
        }
        if self.is_process_trusted() {
            Ok(())
        } else {
            Err(AxError::ApiDisabled)
        }
    }

    fn element(&self, id: WindowId) -> Result<(CFRetained<AXUIElement>, u32, String), AxError> {
        let reg = lock(&self.registry);
        let e = reg.get(id).ok_or(AxError::InvalidUiElement)?;
        Ok((e.element.0.clone(), e.pid, e.app_id.clone()))
    }

    /// Settable pre-check, then write.
    fn write(&self, id: WindowId, attr: AxAttribute, value: &CFType) -> Result<(), AxError> {
        self.authorize_write()?;
        let (el, _, _) = self.element(id)?;
        let name = CFString::from_str(attr.as_str());
        if !settable(&el, &name)? {
            return Err(AxError::AttributeUnsupported);
        }
        // SAFETY: `name` and `value` are valid CF objects for the call.
        check(unsafe { el.set_attribute_value(&name, value) })
    }

    /// Enumerates the running apps' windows from the AX server, never the registry.
    fn scan_apps(&self) -> ScanOutcome {
        let apps: Vec<(u32, String)> = read_apps(self.only_app)
            .into_iter()
            .filter_map(|(pid, app_id)| Some((u32::try_from(pid).ok()?, app_id)))
            .collect();
        let mut scan = ScanOutcome::default();
        for (pid, app_id, read) in per_app(apps, |(pid, app_id)| (pid, app_id, self.scan_app(pid)))
        {
            if pid != std::process::id() {
                scan.foreign.insert(pid);
            }
            match read {
                Ok(app) => {
                    if app.subrole_unreadable {
                        scan.subrole_unreadable(pid, &app_id);
                    }
                    for (element, off_list) in app.windows {
                        scan.fresh.push((pid, app_id.clone(), element));
                        scan.off_list.push(off_list);
                    }
                }
                Err(error) => scan.list_unreadable(pid, app_id, &error),
            }
        }
        scan
    }

    /// Reads the window list of one app. A busy app or one that denies AX contributes no
    /// windows; its tracked windows keep their last state (see `reconcile`). An app whose list
    /// was read is authoritative: `AXWindows` may omit the windows of other Spaces.
    fn scan_app(&self, pid: u32) -> Result<AppScan, AxError> {
        // SAFETY: a valid pid; the call has no other preconditions.
        let root = unsafe { AXUIElement::new_application(pid as i32) };
        let list = self.read_app_windows(pid, |seconds| {
            // SAFETY: this live application token and positive timeout are valid.
            // This setting affects only this root token, not its child windows or
            // writes; those keep the process-global one-second timeout in `new`.
            check(unsafe { root.set_messaging_timeout(seconds) })?;
            copy(&root, AxAttribute::Custom("AXWindows"))?
                .downcast::<CFArray>()
                .map_err(|_| AxError::NoValue)
        })?;
        // SAFETY: AXWindows is an array of AXUIElement, all CFType.
        let list = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(list) };
        let listed: Vec<CFRetained<AXUIElement>> = list
            .iter()
            .filter_map(|item| item.downcast::<AXUIElement>().ok())
            .collect();
        let listed_len = listed.len();
        let windows = with_extra(listed, off_list_windows(&root), |a, b| {
            let (a, b): (&CFType, &CFType) = (a.as_ref(), b.as_ref());
            a == b
        });
        let mut scan = AppScan {
            windows: Vec::with_capacity(windows.len()),
            subrole_unreadable: false,
        };
        for (index, el) in windows.into_iter().enumerate() {
            match check_managed(&el) {
                AppWindowVerdict::AppWindow => {
                    scan.windows.push((Element(el), index >= listed_len));
                }
                AppWindowVerdict::NotAppWindow => {}
                AppWindowVerdict::Unreadable => scan.subrole_unreadable = true,
            }
        }
        Ok(scan)
    }

    /// Reads the state of each scanned window, in the order of the scan, which lists the
    /// windows of one app together: the apps are read concurrently, one app's windows in turn.
    fn read_scanned(
        &self,
        scanned: Vec<Entry<Element>>,
    ) -> Vec<(Entry<Element>, Result<AxWindowSnapshot, AxError>)> {
        let mut apps: Vec<Vec<Entry<Element>>> = Vec::new();
        for entry in scanned {
            match apps.last_mut() {
                Some(app) if app[0].pid == entry.pid => app.push(entry),
                _ => apps.push(vec![entry]),
            }
        }
        let read = per_app(apps, |app| {
            app.into_iter()
                .map(|entry| {
                    let read = self.read_application(entry.pid, || snapshot(&entry));
                    (entry, read)
                })
                .collect::<Vec<_>>()
        });
        read.into_iter().flatten().collect()
    }

    /// Prunes retry state of departed apps, logs apps that just started failing, and
    /// publishes whether every foreign app was unlisted.
    fn record_scan(&self, scan: &ScanOutcome) {
        lock(&self.retry_after)
            .retain(|pid, _| scan.foreign.contains(pid) || *pid == std::process::id());
        // Log an app when it starts failing, not on every scan: a silent empty inventory
        // is otherwise indistinguishable from an app with no windows.
        let mut previous = lock(&self.failed_apps);
        for pid in newly_failed(&previous, scan.reasons.keys().copied()) {
            let (app_id, reason) = &scan.reasons[&pid];
            tessera_backend::trace::log_lost_integration(
                crate::adapter::MACOS_SLUG,
                &format_args!(
                    "window list of an app could not be read; its windows are left out until a scan reads it pid={} app={} reason={:?}",
                    pid, app_id, reason
                ),
            );
        }
        previous.clone_from(&scan.failed);
        self.foreign_unreadable.store(
            every_foreign_app_unlisted(&scan.foreign, &scan.unlisted),
            Ordering::Relaxed,
        );
    }

    /// Whether `element` is gone for good; an element of a failed app is never dropped.
    fn is_gone_unless_failed(&self, element: &Element, failed: &HashSet<u32>) -> bool {
        let mut pid = 0;
        // AXUIElementGetPid reads the token's identity, not the target's AX server.
        // SAFETY: `pid` outlives the call.
        if check(unsafe { element.0.pid(NonNull::from(&mut pid)) }).is_err()
            || failed.contains(&(pid as u32))
        {
            return false;
        }
        self.read_application(pid as u32, || Ok(is_gone(element)))
            .unwrap_or(false)
    }
}

/// Whether an app is read: a regular one, or one of the bundle `only` when that is set.
fn takes_app(
    only: Option<&str>,
    regular: bool,
    pid: u32,
    bundle_id: impl FnOnce() -> Option<String>,
) -> bool {
    match only {
        None => regular,
        Some(only) => pid != std::process::id() && bundle_id().as_deref() == Some(only),
    }
}

/// The running apps the scan and the observer take, each with its stable id.
fn read_apps(only: Option<&str>) -> Vec<(i32, String)> {
    let bundle_id = |app: &NSRunningApplication| app.bundleIdentifier().map(|s| s.to_string());
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .to_vec()
        .iter()
        .filter(|app| {
            let regular = app.activationPolicy() == NSApplicationActivationPolicy::Regular;
            takes_app(
                only,
                regular,
                app.processIdentifier().unsigned_abs(),
                || bundle_id(app),
            )
        })
        .map(|app| (app.processIdentifier(), app))
        .map(|(pid, app)| {
            let (executable, _) = app_names(app);
            let app_id = stable_app_id(bundle_id(app), &executable, pid.unsigned_abs());
            (pid, app_id)
        })
        .collect()
}

/// Whether the user granted the process Accessibility permission, without prompting.
pub fn accessibility_trusted() -> bool {
    // SAFETY: no arguments, no preconditions.
    unsafe { AXIsProcessTrusted() }
}

/// `listed` plus each `extra` item not already in it, in order.
fn with_extra<T>(
    mut listed: Vec<T>,
    extra: impl IntoIterator<Item = T>,
    same: impl Fn(&T, &T) -> bool,
) -> Vec<T> {
    for item in extra {
        if !listed.iter().any(|known| same(known, &item)) {
            listed.push(item);
        }
    }
    listed
}

/// Windows an app names outside `AXWindows`, which leaves out a window in another (fullscreen)
/// Space: its main and focused window and its `AXWindow` children.
fn off_list_windows(app: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let mut found: Vec<CFRetained<AXUIElement>> = ["AXMainWindow", "AXFocusedWindow"]
        .into_iter()
        .filter_map(|name| copy(app, AxAttribute::Custom(name)).ok())
        .filter_map(|value| value.downcast::<AXUIElement>().ok())
        .collect();
    if let Ok(children) = copy(app, AxAttribute::Custom("AXChildren"))
        && let Ok(children) = children.downcast::<CFArray>()
    {
        // SAFETY: AXChildren is an array of AXUIElement, all CFType.
        let children = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(children) };
        found.extend(
            children
                .iter()
                .filter_map(|child| child.downcast::<AXUIElement>().ok())
                .filter(|child| {
                    read_string(child, AxAttribute::Role).as_deref() == Some("AXWindow")
                }),
        );
    }
    found
}

/// The pids failing now that were not failing in the previous scan, sorted.
fn newly_failed(previous: &HashSet<u32>, failed: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut new: Vec<u32> = failed.filter(|pid| !previous.contains(pid)).collect();
    new.sort_unstable();
    new
}

/// Whether this scan saw an app other than Tessera and listed no window of any of them.
/// Only a failed `AXWindows` read counts: an app whose list was read but one subrole was not
/// is readable, so the header must not tell the user to re-grant Accessibility.
fn every_foreign_app_unlisted(foreign: &HashSet<u32>, unlisted: &HashSet<u32>) -> bool {
    !foreign.is_empty() && foreign.is_subset(unlisted)
}

/// A window only `AXMainWindow`/`AXFocusedWindow`/`AXChildren` name, not `AXWindows`, is on another
/// Space (those attributes ignore Spaces): known, but not on screen, so never tiled.
fn mark_off_list(windows: &mut [AxWindowSnapshot], off_list: &HashSet<WindowId>) {
    for window in windows
        .iter_mut()
        .filter(|w| off_list.contains(&w.window_id))
    {
        window.off_space = true;
    }
}

/// A tracked window the scan did not read, as the inventory carries it: a replay cannot vouch for
/// focus. `off_space` (another Space: the window lives but is not on screen) is a fact of its
/// own; it is not minimized, and what it means for the layout is the consumer's call.
fn replayed(state: AxWindowSnapshot, off_space: bool) -> AxWindowSnapshot {
    AxWindowSnapshot {
        focused: false,
        focused_in_app: false,
        off_space,
        ..state
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quiet_probe_is_opt_in_and_excludes_the_driver_and_other_apps() {
        use super::{SystemAxClient, takes_app};
        let driver = std::process::id();
        let host = driver + 1;
        let normal = SystemAxClient::default().only_app;
        assert_eq!(normal, None);
        let bundle = || Some("app.probe".to_owned());
        assert!(takes_app(normal, true, host, bundle));
        assert!(!takes_app(normal, false, host, bundle));
        let probe = Some("app.probe");
        assert!(takes_app(probe, false, host, bundle));
        assert!(!takes_app(probe, false, driver, bundle));
        assert!(!takes_app(probe, true, host, || Some("app.other".into())));
        assert!(!takes_app(probe, false, host, || None));
    }

    #[test]
    fn quiet_probe_refuses_writes_before_checking_accessibility() {
        let client = super::SystemAxClient::default().with_only_app("app.probe");
        assert!(matches!(
            client.authorize_write(),
            Err(crate::AxError::ActionUnsupported)
        ));
    }

    #[test]
    fn quiet_probe_has_no_desktop_or_pointer_until_given_a_host_window() {
        use super::{AxClient, SystemAxClient};
        let client = SystemAxClient::default().with_only_app("app.probe");
        assert_eq!(client.pointer_location(), None);
        assert!(client.screen_windows().unwrap().is_empty());
        assert!(!client.any_button_down());
        assert!(!client.left_button_down());
        client.point_at_host(42, (15, 16));
        assert_eq!(client.pointer_location(), Some((15, 16)));
    }

    #[test]
    fn scan_outcome_records_unlisted_and_unreadable_subrole_apps() {
        let mut scan = ScanOutcome::default();
        scan.list_unreadable(7, "app.a".to_owned(), &crate::AxError::NoValue);
        scan.subrole_unreadable(9, "app.b");
        assert_eq!(scan.failed, HashSet::from([7, 9]));
        assert_eq!(scan.unlisted, HashSet::from([7]));
        assert_eq!(scan.reasons[&9].1, UnreadableReason::SubroleUnreadable);
        assert_eq!(
            scan.reasons[&7].1,
            UnreadableReason::WindowList(crate::AxError::NoValue)
        );
    }

    use std::collections::HashSet;

    use super::{
        AxWindowSnapshot, ScanOutcome, UnreadableReason, every_foreign_app_unlisted, mark_off_list,
        newly_failed, replayed, with_extra,
    };
    use tessera_backend::WindowId;
    use tessera_core::geometry::Rect;

    #[test]
    fn an_enabled_zoom_button_prevents_a_temporarily_fixed_size_from_being_unmanaged() {
        let window = AxWindowSnapshot {
            resizable: super::is_resizable(false, true),
            ..base_window()
        };
        assert!(!crate::client::AxWindowState::from(&window).fixed_size);
        assert!(!super::is_resizable(false, false));
        assert!(super::is_resizable(true, false));
    }

    // Ghostty in a fullscreen Space answers `AXWindows` empty while `AXMainWindow` names its window.
    #[test]
    fn a_window_missing_from_the_list_is_added_once() {
        assert_eq!(with_extra(vec![], [1, 1], |a, b| a == b), vec![1]);
        assert_eq!(with_extra(vec![2, 1], [1, 3], |a, b| a == b), vec![2, 1, 3]);
    }

    /// A focusable standard window; each test overrides what it exercises.
    fn base_window() -> AxWindowSnapshot {
        AxWindowSnapshot {
            window_id: WindowId::new(1),
            pid: Some(1),
            app_id: "com.example.app".to_owned(),
            executable: "app".to_owned(),
            app_name: "App".to_owned(),
            title: "w".to_owned(),
            frame: Rect::new(0, 0, 100, 100).expect("non-empty frame"),
            focused: false,
            focused_in_app: false,
            minimized: false,
            off_space: false,
            fullscreen: false,
            kind: crate::client::AxWindowKind::Standard,
            modal: false,
            resizable: true,
            movable: true,
            settable_attributes: HashSet::new(),
        }
    }

    fn tracked(minimized: bool) -> AxWindowSnapshot {
        AxWindowSnapshot {
            frame: Rect::new(0, 0, 800, 600).expect("rect"),
            focused: true,
            focused_in_app: true,
            minimized,
            settable_attributes: HashSet::new(),
            ..base_window()
        }
    }

    #[test]
    fn a_window_only_the_app_names_is_off_space_and_not_tiled() {
        let mut named = tracked(false);
        named.window_id = WindowId::new(2);
        let mut windows = vec![tracked(false), named];
        mark_off_list(&mut windows, &HashSet::from([WindowId::new(2)]));
        assert!(!windows[0].off_space);
        assert!(windows[1].off_space && !windows[1].minimized);
    }

    #[test]
    fn a_replay_off_the_space_is_a_fact_not_a_minimize() {
        let off = replayed(tracked(false), true);
        assert!(off.off_space);
        assert!(!off.minimized);
        assert!(!off.focused && !off.focused_in_app);
        let on = replayed(tracked(false), false);
        assert!(!on.off_space && !on.minimized);
        // A window the user minimized stays minimized while it is replayed off the Space.
        assert!(replayed(tracked(true), true).minimized);
    }

    fn set(pids: &[u32]) -> HashSet<u32> {
        pids.iter().copied().collect()
    }

    #[test]
    fn failure_warns_once_then_stays_silent_and_warns_again_after_recovery() {
        let mut prev = set(&[]);
        assert_eq!(newly_failed(&prev, [7].into_iter()), vec![7]);
        prev = set(&[7]);
        assert!(newly_failed(&prev, [7].into_iter()).is_empty());
        prev = set(&[]);
        assert_eq!(newly_failed(&prev, [7].into_iter()), vec![7]);
    }

    #[test]
    fn only_the_newly_failing_pid_of_two_warns() {
        assert_eq!(newly_failed(&set(&[9]), [9, 3].into_iter()), vec![3]);
        assert_eq!(newly_failed(&set(&[]), [9, 3].into_iter()), vec![3, 9]);
    }

    #[test]
    fn header_blames_accessibility_only_when_no_foreign_app_was_listed() {
        assert!(!every_foreign_app_unlisted(&set(&[]), &set(&[])));
        assert!(every_foreign_app_unlisted(&set(&[3, 4]), &set(&[3, 4])));
        assert!(!every_foreign_app_unlisted(&set(&[3, 4]), &set(&[3])));
    }

    #[test]
    fn a_subrole_miss_in_a_listed_app_is_not_an_unreadable_app() {
        // Finder's AXWindows was read (not in `unlisted`); only one window's subrole failed.
        // The old rule fed `failed` ({Finder}) here and answered true.
        assert!(!every_foreign_app_unlisted(&set(&[3]), &set(&[])));
    }
}
