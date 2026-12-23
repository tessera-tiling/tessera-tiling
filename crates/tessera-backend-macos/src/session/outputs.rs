// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_backend::facets::WorkAreaSource;
use tessera_backend::facets::normalize::physical_size_from_report;
use tessera_backend::{EdidIdentity, Redacted};
use tessera_core::{PhysicalSize, PhysicalUnknown};

/// Center of a frame, in screen coordinates.
pub(super) fn frame_center(frame: Rect) -> (i32, i32) {
    (
        frame.x().saturating_add_unsigned(frame.width() / 2),
        frame.y().saturating_add_unsigned(frame.height() / 2),
    )
}

/// The output of a window in native full screen: the display its Space shows on, the one
/// under the centre of its frame. `None` when no display holds that centre, never the first
/// display by fallback, so the app keeps the output it last knew.
pub(super) fn full_screen_output_of(frame: Rect, outputs: &[OutputInfo]) -> Option<OutputId> {
    let (x, y) = frame_center(frame);
    let center = tessera_core::geometry::Point::new(x, y);
    outputs
        .iter()
        .find(|output| output.frame.is_some_and(|area| area.contains_point(center)))
        .map(|output| output.output)
}

pub(super) fn output_info(d: AxDisplaySnapshot) -> OutputInfo {
    let Redacted([maker, product, serial]) = d.edid_numbers;
    OutputInfo {
        identity: EdidIdentity::from_numbers(maker, product, serial),
        physical_size: match d.scale {
            Ok(scale) => physical_size_from_report(d.full_area, scale, d.size_mm.0, d.size_mm.1),
            // Without the backing scale the density cannot be checked.
            Err(_) => PhysicalSize::Unknown(PhysicalUnknown::NotProvided),
        },
        output: d.output_id,
        // The macOS display API exposes no physical connector.
        connector: None,
        name: d.name,
        frame: Some(d.full_area),
        primary: d.primary,
        connected: true,
    }
}

impl<C: AxClient> OutputEnumeration for MacOsAxSession<C> {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        let displays = self.cached_or_query_displays()?;
        Ok(displays.into_iter().map(output_info).collect())
    }
}

impl<C: AxClient> OutputGeometry for MacOsAxSession<C> {
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        self.display_of(output)?
            .work_area
            .map_err(|e| map_display_error(e, BackendOperation::OutputGeometryRead, "work area"))
    }

    fn scale(
        &self,
        output: OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, BackendError> {
        let display = self.display_of(output)?;
        display
            .scale
            .map_err(|e| map_display_error(e, BackendOperation::OutputGeometryRead, "scale"))
    }

    /// The window server keeps a window below the menu bar and out of the notch, and the Dock
    /// is the work area's own edge: a frame planned over them would only come back clamped.
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::PlatformEnforcedReservation
    }

    fn rotation(&self, output: OutputId) -> Result<tessera_core::geometry::Rotation, BackendError> {
        let display = self.display_of(output)?;
        display
            .rotation
            .map_err(|e| map_display_error(e, BackendOperation::OutputGeometryRead, "rotation"))
    }
}

// ── PickerFacet ─────────────────────────────────────────────────────────────

impl<C: AxClient> MacOsAxSession<C> {
    /// Returns cached displays snapshot or queries `client.displays()` on cache miss.
    pub(super) fn cached_or_query_displays(&self) -> Result<Vec<AxDisplaySnapshot>, BackendError> {
        if let Some(cached) = read(&self.displays_cache).as_ref() {
            return Ok(cached.clone());
        }
        let displays = self
            .client
            .displays()
            .map_err(|e| map_display_error(e, BackendOperation::OutputGeometryRead, "displays"))?;
        self.remember_displays(&displays);
        Ok(displays)
    }

    /// Keeps the read for later calls, unless a display has no usable area yet: AppKit may not
    /// have caught up with a display reconfiguration, and remembering that would keep the
    /// output without tiling until the next event.
    pub(super) fn remember_displays(&self, displays: &[AxDisplaySnapshot]) {
        *write(&self.displays_cache) = displays
            .iter()
            .all(|d| d.work_area.is_ok())
            .then(|| displays.to_vec());
    }

    pub(super) fn read_displays(&self) -> Result<Vec<AxDisplaySnapshot>, BackendError> {
        let displays = self
            .client
            .displays()
            .map_err(|e| map_display_error(e, BackendOperation::OutputEnumerate, "displays"))?;
        self.remember_displays(&displays);
        Ok(displays)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: u64, x: i32) -> OutputInfo {
        OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: OutputId::new(id),
            name: format!("cg-{id}"),
            frame: Rect::new(x, 0, 1920, 1080),
            primary: id == 1,
            connected: true,
            connector: None,
        }
    }

    #[test]
    fn a_full_screen_window_belongs_to_the_display_of_its_space_or_to_none() {
        let outputs = [info(1, 0), info(2, 1920)];
        let covering_second = Rect::new(1920, 0, 1920, 1080).expect("rect");
        assert_eq!(
            full_screen_output_of(covering_second, &outputs),
            Some(OutputId::new(2))
        );
        let far = Rect::new(9000, 9000, 100, 100).expect("rect");
        assert_eq!(full_screen_output_of(far, &outputs), None);
    }

    #[test]
    fn a_frame_center_rounds_down_and_saturates() {
        let frame = Rect::new(-10, 5, 101, 40).expect("rect");
        assert_eq!(frame_center(frame), (40, 25));
        let edge = Rect::new(i32::MAX - 1, 0, 100, 2).expect("rect");
        assert_eq!(frame_center(edge).0, i32::MAX);
    }
}
