// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::ColorScheme;

/// Light and Dark force their scheme; System takes the resolved system nick.
#[test]
fn scheme_nick_forces_a_choice_and_leaves_system_to_the_resolved_nick() {
    assert_eq!(scheme_nick(SchemeChoice::Light, "default"), "force-light");
    assert_eq!(scheme_nick(SchemeChoice::Dark, "default"), "force-dark");
    assert_eq!(scheme_nick(SchemeChoice::System, "default"), "default");
    assert_eq!(
        scheme_nick(SchemeChoice::System, "force-dark"),
        "force-dark"
    );
}

/// Portal values stay under libadwaita control; absent preference falls
/// back to the GTK theme before forcing a local scheme.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_portal_preference_is_left_to_libadwaita() {
    struct Fixed {
        portal: Option<ColorScheme>,
        name: &'static str,
        background: Option<[f32; 3]>,
    }
    impl ColorSchemeSource for Fixed {
        fn portal(&self) -> Option<ColorScheme> {
            self.portal
        }
        fn theme_name(&self) -> String {
            self.name.to_owned()
        }
        fn background(&self) -> Option<[f32; 3]> {
            self.background
        }
    }

    gtk4::test_synced(move || {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = crate::test_support::widget_suite_look_or_unrun(
            "a_portal_preference_is_left_to_libadwaita",
        )
        .map(|look| look.adw()) else {
            return;
        };
        adw.init().expect("libadwaita initializes");
        let manager = adw.style_manager().expect("a style manager");
        for portal in [ColorScheme::Dark, ColorScheme::Light] {
            let before = glib::EnumValue::from_value(&manager.property_value("color-scheme"))
                .map(|(_, value)| value.nick().to_owned());
            start(
                &adw,
                tessera_ui::color_scheme::SchemeChoice::System,
                &Fixed {
                    portal: Some(portal),
                    name: "Neutral",
                    background: None,
                },
            )
            .expect("libadwaita starts");
            let after = glib::EnumValue::from_value(&manager.property_value("color-scheme"))
                .map(|(_, value)| value.nick().to_owned());
            assert_eq!(after, before);
        }

        for (name, background, nick) in [
            ("Greybird-dark", None, "force-dark"),
            ("Neutral", Some([0.5, 0.5, 0.5]), "force-dark"),
            ("Adwaita", None, "default"),
        ] {
            start(
                &adw,
                tessera_ui::color_scheme::SchemeChoice::System,
                &Fixed {
                    portal: None,
                    name,
                    background,
                },
            )
            .expect("libadwaita starts");
            let value = manager.property_value("color-scheme");
            let applied =
                glib::EnumValue::from_value(&value).map(|(_, value)| value.nick().to_owned());
            assert_eq!(applied.as_deref(), Some(nick), "{name}");
        }
    });
}

/// A forced scheme overrides the portal, and a later change reaches libadwaita
/// without a restart; `System` hands the portal back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_forced_scheme_overrides_the_portal_and_follows_changes() {
    struct Portal;
    impl ColorSchemeSource for Portal {
        fn portal(&self) -> Option<ColorScheme> {
            Some(ColorScheme::Dark)
        }
        fn theme_name(&self) -> String {
            String::new()
        }
        fn background(&self) -> Option<[f32; 3]> {
            None
        }
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = crate::test_support::widget_suite_look_or_unrun(
            "a_forced_scheme_overrides_the_portal_and_follows_changes",
        )
        .map(|look| look.adw()) else {
            return;
        };
        let applied = || {
            let manager = adw.style_manager().expect("a style manager");
            glib::EnumValue::from_value(&manager.property_value("color-scheme"))
                .map(|(_, value)| value.nick().to_owned())
        };

        start(&adw, SchemeChoice::Light, &Portal).expect("libadwaita starts");
        assert_eq!(applied().as_deref(), Some("force-light"));

        tessera_ui::plugin::notify_scheme(SchemeChoice::Dark);
        assert_eq!(applied().as_deref(), Some("force-dark"));

        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        assert_eq!(applied().as_deref(), Some("default"));
    });
}
