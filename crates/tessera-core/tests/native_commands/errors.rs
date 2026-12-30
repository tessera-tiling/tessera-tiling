// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::CoreError;
use tessera_core::layout::LayoutError;

#[test]
fn layout_error_display_preserves_underlying_context() {
    let cause = LayoutError::InvalidMainPaneRatio;
    let error = CoreError::from(cause.clone());

    assert_eq!(error.to_string(), cause.to_string());
    assert!(std::error::Error::source(&error).is_none());
}
