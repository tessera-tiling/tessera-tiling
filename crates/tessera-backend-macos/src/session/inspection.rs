// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::inspection::{
    RawInspectedWindow, RawInspectionSource, evaluate_inspected_window,
};

use super::*;

impl<C: AxClient> RawInspectionSource for MacOsAxSession<C> {
    fn raw_windows(&self) -> Result<Vec<RawInspectedWindow>, BackendError> {
        Ok(self
            .raw_windows_with_app_names()?
            .into_iter()
            .map(|(raw, _)| raw)
            .collect())
    }

    fn raw_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        let displays = self.cached_or_query_displays()?;
        let monitors = displays
            .into_iter()
            .map(|d| MonitorDebugInfo {
                name: d.name,
                primary: d.primary,
                frame: d.full_area,
            })
            .collect();

        Ok(EnvironmentDebugInfo {
            window_manager: Some("WindowServer".to_owned()),
            // No public Spaces API: report no desktops rather than an invented one.
            current_desktop: None,
            desktop_count: 0,
            desktop_names: Vec::new(),
            active_window: self
                .client
                .windows()
                .map_err(|e| {
                    map_ax_error_to_backend_error(e, BackendOperation::WindowInspect, "windows")
                })?
                .into_iter()
                .find(|w| w.focused)
                .map(|w| w.window_id.raw()),
            details: self
                .client
                .stage_manager_enabled()
                .then(|| ("stage-manager".to_owned(), "enabled".to_owned()))
                .into_iter()
                .collect(),
            monitors,
        })
    }
}

impl<C: AxClient> InspectionFacet for MacOsAxSession<C> {
    fn windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        self.evaluate_windows(request, rules)
    }

    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        let windows = self.inspect(
            InspectionRequest {
                scope,
                titles: TitleVisibility::Visible,
            },
            rules,
        )?;
        Ok(tessera_core::inspection::group_apps(windows.iter().map(
            |(w, name)| (w.id, w.app_name.as_str(), name.as_str()),
        )))
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        self.raw_environment()
    }
}

impl<C: AxClient> MacOsAxSession<C> {
    fn raw_windows_with_app_names(
        &self,
    ) -> Result<Vec<(RawInspectedWindow, String)>, BackendError> {
        // Untrusted, every app answers `AXWindows` with "API disabled": an empty list here
        // would read as a desktop with no windows (the Areas page, `debug windows`).
        self.revalidate_tcc_trust();
        if !self.tcc_trusted() {
            return Err(BackendError::PermissionRequired {
                operation: BackendOperation::WindowInspect,
            });
        }
        let windows = self.read_windows(
            BackendOperation::WindowInspect,
            InventoryReuse::ReuseObserved,
        )?;
        let mut list = Vec::with_capacity(windows.len());
        for w in windows.iter() {
            // The rules the app applies to the window the session reports: the same metadata
            // and flags as `build_snapshot`, at the latest observed frame size (the controller
            // judges `float-small-windows` by the size the window has on its own; see
            // `WindowDebugInfo::placement`).
            let metadata = window_metadata_of(w, &windows);
            let mut snapshot = tessera_core::observed::Window::new(
                w.window_id,
                tessera_core::model::OutputId::new(0),
                tessera_core::model::WorkspaceId::SINGLE,
            );
            snapshot.observed.frame = Some(w.frame);
            snapshot.observed.client = Some(w.frame);
            snapshot.observed.identity.instance = metadata.instance.as_str().into();
            snapshot.observed.identity.class = metadata.class.as_str().into();
            snapshot.observed.identity.app_names = std::sync::Arc::from(
                metadata
                    .app_names
                    .iter()
                    .map(|s| std::sync::Arc::<str>::from(s.as_str()))
                    .collect::<Vec<_>>(),
            );
            snapshot.observed.identity.class_field = tessera_core::IdentityField::BundleId;
            snapshot.observed.minimized = Observed::Known(w.minimized);
            snapshot.observed.off_space = Observed::Known(w.off_space);
            snapshot.observed.fullscreen = Observed::Known(w.fullscreen);
            snapshot.observed.parent = metadata.parent;
            snapshot.observed.modal = Observed::Known(w.modal);
            snapshot.observed.fixed_size = Observed::Known(!w.resizable);
            let kind = w.kind.judged_kind(w.minimized);
            let traits = w.traits();
            let raw = RawInspectedWindow {
                id: w.window_id.raw(),
                title: w.title.clone(),
                application_class: metadata.class,
                application_instance: metadata.instance,
                frame: w.frame,
                frame_extents: None,
                pid: w.pid,
                snapshot,
                kind: Some(kind),
                traits,
            };
            list.push((raw, w.app_name.clone()));
        }
        Ok(list)
    }

    /// The inspection of every window, each with the localized name of its app.
    pub(super) fn inspect(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<(WindowDebugInfo, String)>, BackendError> {
        Ok(self
            .raw_windows_with_app_names()?
            .into_iter()
            .filter_map(|(raw, app_name)| {
                evaluate_inspected_window(raw, request, rules).map(|info| (info, app_name))
            })
            .collect())
    }
}
