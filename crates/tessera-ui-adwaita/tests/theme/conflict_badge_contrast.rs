// SPDX-License-Identifier: GPL-3.0-or-later
//! The count of the conflict badge of the libadwaita sidebar holds 4.5:1 (WCAG AA) on the fill
//! painted under it, on a row that is selected and on one that is not, in light, in dark and
//! after a switch while the window is open.

use crate::support;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::wcag::AA_NORMAL_TEXT_RATIO;
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
use tessera_ui_adwaita::platform::color_scheme::ColorScheme;
use tessera_ui_adwaita::platform::loader::Adw;
use tessera_ui_linux_test_support::gtk::badge_contrast::{
    assert_unfocused_badge, drawn_badge, painted_badge_contrast, painted_outline_contrast,
};
use tessera_ui_test_support::conformance::assert_badge_is_core;

use crate::support::session::{apply_and_check, style_session};
use crate::support::{settle_for, wait_until};

/// The Preferences window of the libadwaita look with one shortcut conflict, in light.
struct Conflict {
    adw: Adw,
    _app: gtk4::Application,
    model: tessera_ui::PreferencesModel,
    window: gtk4::ApplicationWindow,
    list: gtk4::ListBox,
    row: gtk4::ListBoxRow,
    badge: gtk4::Label,
}

impl Conflict {
    fn open(name: &str) -> Self {
        let (adw, look, app) = style_session("AdwContrast", name);
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let mut model =
            tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command: ShortcutAction::CycleLayoutForward.action_id().into(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        model.drawn =
            tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Gnome);
        let window = support::open_preferences(&app, look)
            .model(model.clone())
            .open();
        window.set_default_size(1000, 600);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));
        let list = support::sections_list(window.upcast_ref()).expect("the sidebar list exists");
        let row = (0..)
            .map_while(|index| list.row_at_index(index))
            .find(|row| row.widget_name() == SectionId::Shortcuts.id())
            .expect("the sidebar lists the Shortcuts section");
        let badge = row
            .child()
            .and_then(|content| content.last_child())
            .and_downcast::<gtk4::Label>()
            .expect("the row ends in its badge");
        Self {
            adw,
            _app: app,
            model,
            window,
            list,
            row,
            badge,
        }
    }

    /// What a screen reader hears for the badge.
    fn spoken(&self) -> String {
        tessera_ui::preferences::pages::shell::section_badges(&self.model)[&SectionId::Shortcuts]
            .spoken
            .resolve(&tessera_i18n::Localizer::with_locale("en"))
    }
}

#[test]
#[ignore = "needs x11-bare: the badge is painted on a GTK display"]
fn the_conflict_badge_text_holds_aa_contrast_in_light_and_dark() {
    const TEST: &str = "the_conflict_badge_text_holds_aa_contrast_in_light_and_dark";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all", "gnome-wayland"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }

    support::synced(|| {
        let open = Conflict::open("Badge");
        let Conflict {
            adw,
            window,
            list,
            row,
            badge,
            ..
        } = &open;
        let first = list.row_at_index(0).expect("the sidebar has rows");
        let mut low = Vec::new();
        // The names only pick the scheme libadwaita is forced to: neither theme is loaded.
        for (theme, scheme) in [
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird", ColorScheme::Light),
        ] {
            apply_and_check(adw, theme, scheme);
            for (state, selected) in [("plain", &first), ("selected", row)] {
                list.select_row(Some(selected));
                settle_for(20, std::time::Duration::from_millis(10));
                let ratio = painted_badge_contrast(window.upcast_ref(), badge);
                eprintln!("{scheme:?}, {state} row: {ratio:.2}:1");
                if ratio < AA_NORMAL_TEXT_RATIO {
                    low.push(format!("{scheme:?}, {state} row: {ratio:.2}:1"));
                }
                if state == "selected" {
                    let outline = painted_outline_contrast(window.upcast_ref(), badge);
                    if outline < 3.0 {
                        low.push(format!("{scheme:?}, outline: {outline:.2}:1"));
                    }
                }
            }
        }
        list.select_row(Some(row));
        settle_for(20, std::time::Duration::from_millis(10));
        let scheme_is_dark =
            |window: &gtk4::Widget| window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS);
        let values = &open.model.drawn;
        let dark = scheme_is_dark(window.upcast_ref());
        assert_badge_is_core(
            values,
            dark,
            &open.spoken(),
            &drawn_badge(window.upcast_ref(), row, badge, values),
        );
        window.close();
        assert!(low.is_empty(), "the count is under 4.5:1: {low:?}");
    });
}

/// The badge of the selected row keeps the values of the core and its contrast while another
/// window has the focus, in both schemes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_badge_of_the_selected_row_holds_in_a_window_without_focus() {
    const TEST: &str = "the_conflict_badge_of_the_selected_row_holds_in_a_window_without_focus";
    if !support::test_env::require_profile(TEST, &["x11", "all", "gnome-wayland"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }

    support::synced(|| {
        let open = Conflict::open("BadgeUnfocused");
        let window = open.window.upcast_ref::<gtk4::Window>();
        open.list.select_row(Some(&open.row));
        let other = gtk4::Window::new();
        other.present();
        assert!(
            wait_until(|| other.is_active() && !window.is_active()),
            "the other window takes the focus"
        );
        for (theme, scheme) in [
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird", ColorScheme::Light),
        ] {
            apply_and_check(&open.adw, theme, scheme);
            assert_unfocused_badge(
                window,
                &open.row,
                &open.badge,
                &open.model.drawn,
                &open.spoken(),
                scheme == ColorScheme::Dark,
            );
        }
        window.close();
    });
}
