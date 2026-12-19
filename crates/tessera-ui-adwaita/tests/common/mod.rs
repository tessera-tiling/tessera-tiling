// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared fixtures for Adwaita integration-test binaries.

/// The core's built-in layout cycle.
pub(super) fn default_layout_cycle() -> &'static [tessera_core::layout::LayoutId] {
    &tessera_core::layout::LayoutId::DEFAULT_CYCLE
}
