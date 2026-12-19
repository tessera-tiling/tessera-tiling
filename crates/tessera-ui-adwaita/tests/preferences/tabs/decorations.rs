// SPDX-License-Identifier: GPL-3.0-or-later
use super::support::find_named;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::{Settings, WindowDecorations};
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::DecorationsSupport;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_unsupported_backend_hides_the_preference_and_reports_why() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = crate::support::application("app.tesseratiling.test.window_decorations");
        let localizer = crate::support::en_localizer();

        // The adapter cannot hide decorations: the whole section is left out.
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        model.active_tab = tessera_ui::SectionId::Spacing;
        assert_eq!(
            model.general.decorations_support,
            DecorationsSupport::Unsupported
        );
        let window = tessera_ui_gtk_toolkit::present_preferences(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &model,
            Rc::new(|_| {}),
        );
        assert!(
            find_named(window.upcast_ref(), "spacing.look").is_none(),
            "the choice is hidden without the facet"
        );
        assert!(
            find_named(
                window.upcast_ref(),
                "spacing.window-decorations-unsupported",
            )
            .is_none(),
            "no explanation either: the whole section is left out"
        );
        let mut texts = Vec::new();
        super::support::texts_under(window.upcast_ref(), &mut texts);
        assert!(
            !texts.contains(&localizer.text("ui-section-spacing-title-bars")),
            "the title-bars heading is not shown"
        );
        window.destroy();

        // The adapter can: the choice, and why some tiled windows keep
        // their decorations.
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        model.active_tab = tessera_ui::SectionId::Spacing;
        model.general.window_decorations = WindowDecorations::HideTiled;
        model.general.decorations_support = DecorationsSupport::Supported {
            refusals: vec!["two windows draw their own title bar".into()],
        };
        let window = tessera_ui_gtk_toolkit::present_preferences(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &model,
            Rc::new(|_| {}),
        );
        find_named(window.upcast_ref(), "spacing.look")
            .expect("the choice is offered with the facet");
        let radio_labelled = |id: &str| {
            let text = localizer.text(id);
            super::support::widgets_under(window.upcast_ref())
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::CheckButton>().ok())
                .find(|radio| radio.label().as_deref() == Some(text.as_str()))
        };
        let keep = radio_labelled("ui-window-decorations-keep").expect("the first radio");
        assert!(!keep.is_active(), "hide-tiled is the saved value");
        let hide = radio_labelled("ui-window-decorations-hide-tiled").expect("the second radio");
        assert!(hide.is_active(), "the second radio shows the saved value");
        assert!(
            find_named(
                window.upcast_ref(),
                "spacing.window-decorations-unsupported"
            )
            .is_none()
        );
        let mut texts = Vec::new();
        super::support::texts_under(window.upcast_ref(), &mut texts);
        assert!(
            texts.contains(&"two windows draw their own title bar".to_string()),
            "the reason tiled windows keep their decorations"
        );
        window.destroy();
    })
}
