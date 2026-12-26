// SPDX-License-Identifier: GPL-3.0-or-later
//! The XFCE look takes its window, text, line, selection and focus colours from the named
//! colours of the GTK theme (`@theme_*`, `@borders`), so a theme switch changes them with no
//! rebuild. The greys are only the example of the default theme.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{OpenPreferences, sidebar, sidebar_rows};

use crate::style_look_parity::{paint, pixel_rgb};

/// A GTK theme as far as the XFCE look reads it: the five named colours of Greybird.
fn theme_css(bg: [u8; 3], fg: [u8; 3], selected: [u8; 3]) -> String {
    let c = |n: &str, v: [u8; 3]| format!("@define-color {n} rgb({}, {}, {});\n", v[0], v[1], v[2]);
    [
        c("theme_bg_color", bg),
        c("theme_fg_color", fg),
        c("theme_base_color", [200, 200, 40]),
        c("theme_selected_bg_color", selected),
        c("borders", [0, 255, 0]),
    ]
    .concat()
}

/// What the XFCE window paints under one theme: the window ground, its text colour, the dim
/// text and the colour of the selected sidebar row.
struct Look {
    ground: [u8; 3],
    /// The sidebar colour of the look, resolved from the theme by GTK.
    sidebar: [u8; 3],
    text: gtk4::gdk::RGBA,
    selected: [u8; 3],
}

fn look_under(css: &str, id: &str, expected_text: [u8; 3]) -> Look {
    support::light_theme();
    let display = gtk4::gdk::Display::default().expect("a display");
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(css);
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_USER,
    );
    let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
        .id(id)
        .open();
    let root = open.window.upcast_ref::<gtk4::Widget>();
    support::settle_until("the XFCE window theme to apply", || {
        let color = root.color();
        root.is_mapped()
            && root.width() > 0
            && [color.red(), color.green(), color.blue()].map(|value| (value * 255.0).round() as u8)
                == expected_text
    });
    let list = sidebar(root);
    let rows = sidebar_rows(&list);
    let row = rows[1].clone();
    list.select_row(Some(&row));
    support::settle_until("the XFCE selected sidebar row to map", || {
        row.is_selected() && row.is_mapped() && row.width() > 0
    });
    // The paint reads the last rendered frame: let the frame clock show the selection first.
    support::settle_for(20, std::time::Duration::from_millis(16));
    // The content pane covers the window ground; the sidebar at the left edge is `shade(@theme_bg_color, 1.07)`.
    let (bytes, tw, th) = paint("the xfce window", &open.window, root);
    let ground = pixel_rgb(&bytes, tw, 5, th / 2);
    let bounds = row
        .compute_bounds(root)
        .expect("the selected row is inside the preferences window");
    let x =
        ((bounds.x() + bounds.width() / 2.0) * tw as f32 / root.width() as f32).floor() as usize;
    let y =
        ((bounds.y() + bounds.height() / 2.0) * th as f32 / root.height() as f32).floor() as usize;
    let selected = pixel_rgb(&bytes, tw, x.min(tw - 1), y.min(th - 1));
    let look = Look {
        ground,
        sidebar: support::theme_color(root, "shade(@theme_bg_color, 1.07)"),
        text: root.color(),
        selected,
    };
    gtk4::style_context_remove_provider_for_display(&display, &provider);
    look
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 3)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_rules_follow_gtk_theme_named_colours() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        gtk4::init().expect("GTK display is available");
        let (bg_a, fg_a) = ([40, 60, 90], [250, 240, 10]);
        let (bg_b, fg_b) = ([220, 210, 200], [5, 15, 25]);
        let a = look_under(&theme_css(bg_a, fg_a, [20, 60, 220]), "xfceTheme.a", fg_a);
        let b = look_under(&theme_css(bg_b, fg_b, [220, 40, 20]), "xfceTheme.b", fg_b);

        for look in [&a, &b] {
            assert!(
                near(look.ground, look.sidebar),
                "the sidebar follows the theme ground: {:?} vs {:?}",
                look.ground,
                look.sidebar
            );
        }
        let rgb =
            |c: &gtk4::gdk::RGBA| [c.red(), c.green(), c.blue()].map(|v| (v * 255.0).round() as u8);
        assert!(
            near(rgb(&a.text), fg_a),
            "text is @theme_fg_color: {:?}",
            a.text
        );
        assert!(
            near(rgb(&b.text), fg_b),
            "text follows the theme: {:?}",
            b.text
        );
        // The accent of theme a is blue and the one of theme b is red: each tints the selection.
        let lean = |px: [u8; 3], to: usize, from: usize| i32::from(px[to]) - i32::from(px[from]);
        assert!(
            lean(a.selected, 2, 0) > lean(a.ground, 2, 0) + 5,
            "the blue accent tints the selection: {:?} on {:?}",
            a.selected,
            a.ground
        );
        assert!(
            lean(b.selected, 0, 2) > lean(b.ground, 0, 2) + 5,
            "the red accent tints the selection: {:?} on {:?}",
            b.selected,
            b.ground
        );
    });
}

/// The monitor scope chips are one row of monitor boxes, each at the size the core gives its
/// monitor (`.mon-node`): the Greybird button style neither grows nor shrinks them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_monitor_scope_chips_are_one_compact_row() {
    use tessera_ui::preferences::{
        OpenWindowRow, OpenWindows, PreferenceTab, WindowPlacement, WorkspaceLayoutRow,
    };
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        gtk4::init().expect("GTK display is available");
        let on = |app: &str, window: u64, output: u32| OpenWindowRow {
            identity: Default::default(),
            app_name: None,
            size: None,
            app: app.to_owned(),
            instance: app.to_lowercase(),
            title: None,
            placement: Some(WindowPlacement {
                output: Some(output),
                state: tessera_ui::preferences::PlacementState::Tiled,
                ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), 0)
            }),
            workspace: Some(0),
        };
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("xfceTheme.tabs")
            .model(|model| {
                model.active_tab = PreferenceTab::Session;
                model.workspace_layout_rows = vec![WorkspaceLayoutRow {
                    workspace: 0,
                    name: "Workspace 1".to_owned(),
                    layout: tessera_core::layout::LayoutId::Tall,
                }];
                model.monitor_move_targets = vec![(1, "DP-2".to_owned()), (2, "DP-0".to_owned())];
            })
            .open_windows(OpenWindows::Listed(vec![
                on("Firefox", 1, 1),
                on("Mail", 2, 2),
            ]))
            .open();
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let sections = support::find_stack_with(root, "session")
            .expect("the preferences section stack has a Session page");
        assert_eq!(sections.visible_child_name().as_deref(), Some("session"));
        let session = sections
            .child_by_name("session")
            .expect("the Session page is in the section stack");
        let mut chips = Vec::new();
        for name in ["DP-2", "DP-0"] {
            let chip = support::descendants(&session)
                .into_iter()
                .filter_map(|w| w.downcast::<gtk4::Button>().ok())
                .find(|b| support::button_label(b).as_deref() == Some(name))
                .unwrap_or_else(|| panic!("the Session page has the {name} monitor chip"));
            chips.push(chip);
        }
        support::settle_until("the monitor chips to be allocated", || {
            chips
                .iter()
                .all(|chip| chip.is_mapped() && chip.height() > 0)
        });
        // The model reports no monitor size, so each box is the node of an unreported monitor.
        let unreported = tessera_ui::toolkit::component::MonitorRect {
            id: 1,
            name: String::new(),
            connector: None,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            active: false,
            focused: false,
        };
        let (_, node_height) = unreported.node_size();
        let row = chips[0].compute_bounds(root).expect("bounds").y();
        for chip in &chips {
            let bounds = chip.compute_bounds(root).expect("bounds");
            assert_eq!(bounds.y(), row, "the monitor chips sit in one row");
            assert!(
                (f64::from(bounds.height()) - node_height).abs() <= 1.0,
                "a monitor chip is the core's monitor node ({node_height} px) high, not {}",
                bounds.height()
            );
        }
    });
}
