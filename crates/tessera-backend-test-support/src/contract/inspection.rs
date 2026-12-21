// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspection cases: windows, apps, environment and window-state rules.

use super::{ContractFixture, ContractSubject};
use tessera_backend::WindowId;
use tessera_backend::inspection::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionFacet, InspectionRequest, InspectionScope,
    MonitorDebugInfo, REDACTED_TITLE, TitleVisibility, UNKNOWN_APP, WindowDebugInfo,
};
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_core::rules::{WindowKind, WindowRuleSet, WindowTraits, managed_verdict};

use super::fakes::FacetDriver;

pub(super) fn inspection_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(facet) = subject.inspection else {
        return vec!["inspection.operation-missing".to_owned()];
    };
    let mut found = inspection_violations(facet, fixture);
    // The dump may list unmanaged windows the inventory does not: the managed population is
    // what both APIs guarantee, and it is read back from the session, never from the answer.
    let Some(driver) = subject.driver else {
        found.push("inspection.not-observed: no session to read back".to_owned());
        return found;
    };
    let rules = WindowRuleSet::default();
    let dump = match facet.windows(
        InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Visible,
        },
        &rules,
    ) {
        Ok(dump) => dump,
        Err(error) => {
            found.push(format!("inspection.windows-failed: {error}"));
            return found;
        }
    };
    let inventory = match driver.snapshot() {
        Ok(inventory) => inventory,
        Err(error) => {
            found.push(format!("inspection.snapshot-failed: {error}"));
            return found;
        }
    };
    for window in dump.iter().filter(|window| window.is_managed) {
        if inventory.window(WindowId::new(window.id)).is_none() {
            found.push(format!(
                "inspection.managed-window-not-in-inventory: {}",
                window.id
            ));
        }
    }
    // The inventory lists every observed window, managed or not (a modal the dump
    // shows unmanaged is still listed); only a window the dump lacks entirely is missing.
    for info in &inventory.windows {
        if !dump.iter().any(|window| window.id == info.window.raw()) {
            found.push(format!(
                "inspection.inventory-window-missing: {}",
                info.window.raw()
            ));
        }
    }
    found
}

/// The dumps describe one consistent session: the managed window is listed
/// and the vanished one is not, ids are unique, a managed window has no
/// unmanaged reason, redaction hides every title, the managed-only dump is a
/// subset of the full one, the applications group exactly the listed windows,
/// and the environment names a desktop it counts.
pub fn inspection_violations(
    facet: &dyn InspectionFacet,
    fixture: &ContractFixture,
) -> Vec<String> {
    let rules = tessera_core::rules::WindowRuleSet::default();
    let mut found = Vec::new();
    let all = match facet.windows(
        InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Visible,
        },
        &rules,
    ) {
        Ok(all) => all,
        Err(error) => return vec![format!("inspection.windows-failed: {error}")],
    };
    let ids: Vec<u64> = all.iter().map(|window| window.id).collect();
    if !ids.contains(&fixture.window.raw()) {
        found.push("inspection.window-missing".to_owned());
    }
    if ids.contains(&fixture.gone_window.raw()) {
        found.push("inspection.gone-window-listed".to_owned());
    }
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != ids.len() {
        found.push("inspection.duplicate-windows".to_owned());
    }
    if all
        .iter()
        .any(|window| window.is_managed == window.unmanaged_reason.is_some())
    {
        found.push("inspection.managed-reason-mismatch".to_owned());
    }
    match facet.windows(
        InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Redacted,
        },
        &rules,
    ) {
        Ok(redacted) if redacted.iter().all(|window| window.title == REDACTED_TITLE) => {}
        Ok(_) => found.push("inspection.title-not-redacted".to_owned()),
        Err(error) => found.push(format!("inspection.windows-failed: {error}")),
    }
    match facet.windows(
        InspectionRequest {
            scope: InspectionScope::ManagedOnly,
            titles: TitleVisibility::Visible,
        },
        &rules,
    ) {
        Ok(managed)
            if managed
                .iter()
                .all(|window| window.is_managed && ids.contains(&window.id)) => {}
        Ok(_) => found.push("inspection.unmanaged-listed".to_owned()),
        Err(error) => found.push(format!("inspection.windows-failed: {error}")),
    }
    match facet.apps(InspectionScope::All, &rules) {
        Ok(apps) => {
            let mut grouped: Vec<u64> = apps
                .iter()
                .flat_map(|app| app.windows.iter().copied())
                .collect();
            grouped.sort_unstable();
            if apps.iter().any(|app| app.window_count != app.windows.len()) || grouped != unique {
                found.push("inspection.apps-mismatch".to_owned());
            }
            // An application with no window is a placeholder, not an observation.
            if apps.iter().any(|app| app.windows.is_empty()) {
                found.push("inspection.app-without-windows".to_owned());
            }
        }
        Err(error) => found.push(format!("inspection.apps-failed: {error}")),
    }
    match facet.environment() {
        Ok(environment) => {
            // A system may expose no desktops by reporting no count and no current desktop.
            let none_exposed =
                environment.desktop_count == 0 && environment.current_desktop.is_none();
            if !none_exposed
                && (environment.desktop_count == 0
                    || environment
                        .current_desktop
                        .is_some_and(|desktop| desktop >= environment.desktop_count))
            {
                found.push(format!(
                    "inspection.environment-desktops: {:?} of {}",
                    environment.current_desktop, environment.desktop_count
                ));
            }
        }
        Err(error) => found.push(format!("inspection.environment-failed: {error}")),
    }
    found
}

/// A window that is maximized but not fullscreen is not reported fullscreen.
///
/// `WindowState::fullscreen` means a true fullscreen and nothing else: an
/// adapter reports a maximized window through `WindowState::maximized` (or an
/// unknown when it cannot read it), never as fullscreen.
/// `window` is a window the caller maximized without making it fullscreen; the
/// inventory and the state events must both agree.
pub fn window_state_violations(driver: &dyn SessionDriver, window: WindowId) -> Vec<String> {
    let mut found = Vec::new();
    match driver.snapshot() {
        Ok(snapshot) => match snapshot.window(window) {
            Some(info) => {
                if info.state.fullscreen.is_known_true() {
                    found.push("state.maximized-reported-fullscreen: snapshot".to_owned());
                }
            }
            None => found.push("state.window-missing".to_owned()),
        },
        Err(error) => found.push(format!("state.snapshot-failed: {error}")),
    }
    match driver.events() {
        Ok(events) => {
            for event in events {
                if let BackendEvent::WindowStateChanged {
                    window: changed,
                    state,
                } = event
                    && changed == window
                    && state.fullscreen.is_known_true()
                {
                    found.push("state.maximized-reported-fullscreen: event".to_owned());
                }
            }
        }
        Err(error) => found.push(format!("state.events-failed: {error}")),
    }
    found
}

/// A window whose frame cannot be read is left out, never given a placeholder.
///
/// Neither the inventory nor the inspection may list `window` (one the caller
/// arranged so that its frame is unreadable): a `1x1` or screen-sized stand-in
/// reads like a measurement. `inspection` is absent when the adapter exposes
/// no inspection facet.
pub fn unreadable_frame_violations(
    driver: &dyn SessionDriver,
    inspection: Option<&dyn InspectionFacet>,
    window: WindowId,
) -> Vec<String> {
    let mut found = Vec::new();
    match driver.snapshot() {
        Ok(snapshot) => {
            if let Some(info) = snapshot.window(window) {
                found.push(format!(
                    "frame.fabricated-in-snapshot: {}x{}",
                    info.frame.width(),
                    info.frame.height()
                ));
            }
        }
        Err(error) => found.push(format!("frame.snapshot-failed: {error}")),
    }
    if let Some(facet) = inspection {
        match facet.windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &tessera_core::rules::WindowRuleSet::default(),
        ) {
            Ok(listed) => {
                if let Some(info) = listed.iter().find(|info| info.id == window.raw()) {
                    found.push(format!(
                        "frame.fabricated-in-inspection: {}x{}",
                        info.frame.width(),
                        info.frame.height()
                    ));
                }
            }
            Err(error) => found.push(format!("frame.inspection-failed: {error}")),
        }
    }
    found
}

/// A session with no display is an error, never a stand-in screen.
///
/// `driver` has no usable display: the inventory must fail instead of
/// reporting an invented desktop (the `1920x1080` that reads like a monitor),
/// and the inspection's environment must not list a monitor either.
pub fn no_display_violations(
    driver: &dyn SessionDriver,
    inspection: Option<&dyn InspectionFacet>,
) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(snapshot) = driver.snapshot() {
        found.push(format!(
            "screen.fabricated-without-display: {}x{}, {} outputs",
            snapshot.screen.width(),
            snapshot.screen.height(),
            snapshot.outputs.len()
        ));
    }
    if let Some(facet) = inspection
        && let Ok(environment) = facet.environment()
        && !environment.monitors.is_empty()
    {
        found.push(format!(
            "screen.fabricated-monitor-in-environment: {}",
            environment.monitors.len()
        ));
    }
    found
}

/// The snapshot's windows, every one managed and none floating: the double
/// has no window rules of its own.
impl InspectionFacet for FacetDriver {
    fn windows(
        &self,
        request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Ok(self
            .snapshot
            .windows
            .iter()
            .map(|info| {
                // The double's windows are ordinary ones, so the core verdict is the one
                // for a standard window on screen: managed, and tiled.
                let verdict = managed_verdict(WindowKind::Standard, WindowTraits::default());
                let mut window = WindowDebugInfo {
                    id: info.window.raw(),
                    title: String::new(),
                    app_name: String::new(),
                    application_instance: String::new(),
                    frame: info.frame,
                    frame_extents: None,
                    is_managed: verdict.is_managed(),
                    unmanaged_reason: verdict.unmanaged_reason(),
                    placement: tessera_core::rules::WindowPlacementClass::Tiled,
                    fullscreen: info.state.fullscreen,
                    pid: None,
                };
                window.apply_redaction(request.titles.is_redacted());
                window
            })
            .collect())
    }

    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        let windows: Vec<u64> = self
            .windows(
                InspectionRequest {
                    scope,
                    titles: TitleVisibility::Visible,
                },
                rules,
            )?
            .iter()
            .map(|window| window.id)
            .collect();
        Ok(vec![AppDebugInfo {
            id: String::new(),
            name: UNKNOWN_APP.to_owned(),
            window_count: windows.len(),
            windows,
        }])
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Ok(EnvironmentDebugInfo {
            window_manager: None,
            current_desktop: Some(self.snapshot.workspace.raw()),
            desktop_count: u32::try_from(self.snapshot.workspaces.len()).expect("few desktops"),
            desktop_names: self.snapshot.workspace_names.clone(),
            details: Vec::new(),
            active_window: self.snapshot.active_window.map(|window| window.raw()),
            monitors: self
                .snapshot
                .outputs
                .iter()
                .filter_map(|output| {
                    Some(MonitorDebugInfo {
                        name: output.name.clone(),
                        primary: output.primary,
                        frame: output.frame?,
                    })
                })
                .collect(),
        })
    }
}
