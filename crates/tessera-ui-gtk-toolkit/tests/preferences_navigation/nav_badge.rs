// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts row of the sidebar carries the count of the conflicts the Shortcuts page shows,
//! from the core's `section_badges`; the other rows carry none, and the pill hides with the last
//! conflict.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_navigation nav_badge`.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::wcag::AA_NORMAL_TEXT_RATIO;
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
use tessera_ui_gtk_toolkit::preferences::{NavigationShell, PlainLook};
use tessera_ui_linux_test_support::gtk::badge_contrast::{
    assert_unfocused_badge, drawn_badge, painted_badge_contrast, painted_outline_contrast,
};
use tessera_ui_test_support::conformance::assert_badge_is_core;

use crate::support::{self, OpenPreferences, sidebar, sidebar_rows};

/// The visible pill texts of the sidebar, by row.
fn pills(shell: &NavigationShell) -> Vec<(String, String)> {
    let mut pills = Vec::new();
    let mut child = shell.list.first_child();
    while let Some(row) = child {
        child = row.next_sibling();
        let Some(pill) = row
            .downcast_ref::<gtk4::ListBoxRow>()
            .and_then(|row| row.child())
            .and_then(|content| content.last_child())
            .and_downcast::<gtk4::Label>()
            .filter(|pill| pill.is_visible())
        else {
            continue;
        };
        pills.push((row.widget_name().to_string(), pill.text().to_string()));
    }
    pills
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_row_shows_the_conflict_count_and_hides_without_one() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let index = build_search_index(&localizer);
        let shell = NavigationShell::build(
            Rc::clone(&localizer),
            index,
            SectionId::Application,
            |_| {},
            |_| {},
        );
        let mut model = PreferencesModel::new(&localizer);

        shell.set_badges(&localizer, &section_badges(&model));
        assert!(pills(&shell).is_empty(), "no conflict, no pill");

        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command: ShortcutAction::CycleLayoutForward.action_id().into(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        shell.set_badges(&localizer, &section_badges(&model));
        assert_eq!(
            pills(&shell),
            vec![(SectionId::Shortcuts.id().to_owned(), "! 1".to_owned())]
        );

        model.shortcuts.collisions.clear();
        shell.set_badges(&localizer, &section_badges(&model));
        assert!(pills(&shell).is_empty(), "the last conflict takes the pill");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_badge_is_the_solid_error_pill_at_the_end_of_its_row() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let open = OpenPreferences::builder(std::rc::Rc::new(PlainLook))
            .id("nav_badge_pill")
            .model(|model| {
                model.shortcuts.collisions.push(ShortcutCollisionRow {
                    command: ShortcutAction::CycleLayoutForward.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            })
            .open();
        let row = sidebar_rows(&sidebar(open.window.upcast_ref()))
            .into_iter()
            .find(|row| row.widget_name() == SectionId::Shortcuts.id())
            .expect("the sidebar lists the Shortcuts section");
        let content = row.child().expect("the row holds its content");
        let pill = content
            .last_child()
            .and_downcast::<gtk4::Label>()
            .expect("the row ends in its badge pill");
        assert!(
            support::wait_until(|| pill.is_mapped() && pill.width() > 0),
            "the conflict shows its pill"
        );
        let values = DrawnValues::DEFAULT.nav_badge;

        #[allow(deprecated)]
        let (padding, border) = (
            pill.style_context().padding(),
            pill.style_context().border(),
        );
        assert_eq!(
            (
                padding.top(),
                padding.bottom(),
                padding.left(),
                padding.right()
            ),
            (
                values.pill.padding_block as i16,
                values.pill.padding_block as i16,
                values.pill.padding_inline as i16,
                values.pill.padding_inline as i16,
            ),
            "the padding of the pill"
        );
        assert_eq!(
            (border.top(), border.bottom(), border.left(), border.right()),
            (0, 0, 0, 0),
            "the pill draws no border"
        );

        let bounds = pill
            .compute_bounds(&content)
            .expect("the pill is inside its row");
        assert_eq!(
            (bounds.x() + bounds.width()).round() as i32,
            content.width(),
            "the pill ends the row"
        );

        // The sidebar paints the error fill, independent of row selection.
        let dark = open
            .window
            .has_css_class(tessera_ui_tables::gtk::DARK_CLASS);
        let (fill_rgb, _) = values.colors(Level::Failure, dark);
        let expected = fill_rgb.map(i32::from);
        // The pill alone, padding and fill included, at one device pixel per logical pixel.
        // The texture is premultiplied (B, G, R, A). The opaque fill retains its full RGB.
        let paintable = gtk4::WidgetPaintable::new(Some(&pill));
        let (width, height) = (paintable.intrinsic_width(), paintable.intrinsic_height());
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
        let node = snapshot.to_node().expect("the pill paints");
        let texture = pill
            .native()
            .and_then(|native| native.renderer())
            .expect("the window has a renderer")
            .render_texture(
                node,
                Some(&gtk4::graphene::Rect::new(
                    0.0,
                    0.0,
                    width as f32,
                    height as f32,
                )),
            );
        let width = usize::try_from(texture.width()).expect("positive width");
        let height = usize::try_from(texture.height()).expect("positive height");
        let mut pixels = vec![0; width * height * 4];
        texture.download(&mut pixels, width * 4);
        let at = |x: usize, y: usize| {
            let i = (y * width + x) * 4;
            [pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]].map(i32::from)
        };
        // Inside the padding, at mid height: no glyph and no antialiased edge.
        let fill = at(
            usize::try_from(values.pill.padding_inline / 2).expect("small padding"),
            height / 2,
        );
        assert!(
            fill[3] == 255
                && fill[..3]
                    .iter()
                    .zip(expected)
                    .all(|(got, want)| (got - want).abs() <= 2),
            "opaque error pill (dark={dark}): {fill:?}, expected {expected:?}"
        );
        assert_eq!(at(0, 0)[3], 0, "the corner of the pill is round");

        let list = sidebar(open.window.upcast_ref());
        list.select_row(Some(&row));
        support::settle_layout();
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command: ShortcutAction::CycleLayoutForward.action_id().into(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        let spoken = section_badges(&model)[&SectionId::Shortcuts]
            .spoken
            .resolve(&Localizer::with_locale("en"));
        assert_badge_is_core(
            &DrawnValues::DEFAULT,
            dark,
            &spoken,
            &drawn_badge(open.window.upcast_ref(), &row, &pill, &DrawnValues::DEFAULT),
        );
    });
}

/// The count is small text, so it holds 4.5:1 on the fill painted under it, on a row that is
/// selected and on one that is not, and after the theme changes while the window is open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_badge_text_holds_aa_contrast_on_its_painted_fill() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        support::light_theme_named("Greybird");
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("nav_badge_contrast")
            .model(|model| {
                model.shortcuts.collisions.push(ShortcutCollisionRow {
                    command: ShortcutAction::CycleLayoutForward.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            })
            .open();
        let list = sidebar(open.window.upcast_ref());
        let row = sidebar_rows(&list)
            .into_iter()
            .find(|row| row.widget_name() == SectionId::Shortcuts.id())
            .expect("the sidebar lists the Shortcuts section");
        let pill = row
            .child()
            .and_then(|content| content.last_child())
            .and_downcast::<gtk4::Label>()
            .expect("the row ends in its badge pill");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let first = list.row_at_index(0).expect("the sidebar has rows");
        let mut low = Vec::new();
        for theme in ["Greybird", "Greybird-dark", "Greybird"] {
            settings.set_gtk_theme_name(Some(theme));
            for (state, selected) in [("plain", &first), ("selected", &row)] {
                list.select_row(Some(selected));
                support::settle_layout();
                let ratio = painted_badge_contrast(open.window.upcast_ref(), &pill);
                eprintln!("{theme}, {state} row: {ratio:.2}:1");
                if ratio < AA_NORMAL_TEXT_RATIO {
                    low.push(format!("{theme}, {state} row: {ratio:.2}:1"));
                }
                if state == "selected" {
                    let outline = painted_outline_contrast(open.window.upcast_ref(), &pill);
                    if outline < 3.0 {
                        low.push(format!("{theme}, outline: {outline:.2}:1"));
                    }
                }
            }
        }
        assert!(low.is_empty(), "the count is under 4.5:1: {low:?}");
    });
}

/// The badge of the selected row keeps the values of the core and its contrast while another
/// window has the focus, in both schemes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_badge_of_the_selected_row_holds_in_a_window_without_focus() {
    if !tessera_ui_test_support::test_support::test_env::require_profile(
        "the_conflict_badge_of_the_selected_row_holds_in_a_window_without_focus",
        &["x11", "all", "xfce"],
    ) {
        return;
    }
    support::synced(|| {
        let _exclusive = support::exclusive();
        support::light_theme_named("Greybird");
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("nav_badge_unfocused")
            .model(|model| {
                model.shortcuts.collisions.push(ShortcutCollisionRow {
                    command: ShortcutAction::CycleLayoutForward.action_id().into(),
                    accelerator: "<Super>space".to_owned(),
                    owner: "org.example.Owner".to_owned(),
                });
            })
            .open();
        let list = sidebar(open.window.upcast_ref());
        let row = sidebar_rows(&list)
            .into_iter()
            .find(|row| row.widget_name() == SectionId::Shortcuts.id())
            .expect("the sidebar lists the Shortcuts section");
        let pill = row
            .child()
            .and_then(|content| content.last_child())
            .and_downcast::<gtk4::Label>()
            .expect("the row ends in its badge pill");
        let spoken = section_badges(&open.model)[&SectionId::Shortcuts]
            .spoken
            .resolve(&Localizer::with_locale("en"));
        list.select_row(Some(&row));
        let other = gtk4::Window::new();
        other.present();
        assert!(
            support::wait_until(|| other.is_active() && !open.window.is_active()),
            "the other window takes the focus"
        );
        let settings = gtk4::Settings::default().expect("GTK settings");
        for (theme, dark) in [
            ("Greybird", false),
            ("Greybird-dark", true),
            ("Greybird", false),
        ] {
            settings.set_gtk_theme_name(Some(theme));
            assert_unfocused_badge(
                open.window.upcast_ref(),
                &row,
                &pill,
                &open.model.drawn,
                &spoken,
                dark,
            );
        }
    });
}
