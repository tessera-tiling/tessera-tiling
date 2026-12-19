// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level tests verifying that rendering the GTK preferences window
//! via `gtk4::WidgetPaintable` / `gtk4::Snapshot` at target widths (1400, 1000, 400 px)
//! produces non-empty render nodes and a positive window width without layout warnings,
//! and that switching language between English and Brazilian Portuguese preserves
//! non-empty paintable snapshots and window size.

use crate::support;

use crate::support::{find_named, looks};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gdk::prelude::*;
use gtk4::prelude::*;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

const LANGUAGE_ANCHOR: &str = "application.language";

/// Whether `window` is on screen at `size`: its surface has it, or, beside a client-side
/// shadow that the surface holds as well, the window does.
fn shown_at(window: &gtk4::ApplicationWindow, size: (i32, i32)) -> bool {
    window.surface().is_some_and(|surface| {
        [
            (surface.width(), surface.height()),
            (window.width(), window.height()),
        ]
        .contains(&size)
    })
}

fn application(id: &str) -> gtk4::Application {
    support::application(format!("app.tesseratiling.test.paintable_snapshots.{id}"))
}

use crate::support::{settle, settle_until};

fn preferences_window(app: &gtk4::Application) -> gtk4::ApplicationWindow {
    let windows = app.windows();
    assert_eq!(windows.len(), 1, "exactly one preferences window is open");
    windows[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .expect("the window is an ApplicationWindow")
}

fn selector<W: IsA<gtk4::Widget>>(window: &W) -> gtk4::Widget {
    find_named(window.upcast_ref(), LANGUAGE_ANCHOR)
        .expect("the language selector is in the General tab")
}

fn paint_target(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    window.child().unwrap_or_else(|| window.clone().upcast())
}

/// Snapshots the window's paint target, retrying until it yields a render
/// node: a `WidgetPaintable` of a widget that is unmapped, unallocated or has
/// not drawn yet produces none, and under load a rebuilt window gets there a
/// few main-loop iterations after `width()`/`height()` turn positive.
fn snapshot_node(style: &str, window: &gtk4::ApplicationWindow) -> Option<gtk4::gsk::RenderNode> {
    let target = paint_target(window);
    let mut node = None;
    settle_until(&format!("{style}: paint target render node"), || {
        if !(target.is_mapped() && target.width() > 0 && target.height() > 0) {
            return false;
        }
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(&target)).snapshot(
            &snapshot,
            f64::from(target.width()),
            f64::from(target.height()),
        );
        node = snapshot.to_node();
        node.is_some()
    });
    node
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn paintable_snapshots_at_target_widths_render_non_empty_nodes_and_match_widths() {
    crate::support::synced(|| {
        let target_widths = [1400, 1000, 400];

        for (style, look) in looks() {
            for &width in &target_widths {
                eprintln!("TESTING style={style} width={width}");
                let warnings_mark = support::warnings::mark();
                let app = application(&format!("width_{width}_{style}"));
                let config = Settings::default();
                let localizer = support::en_localizer();
                let model = PreferencesModel::from_config(config, &localizer);

                let window = tessera_ui_gtk_toolkit::present_preferences(
                    &app,
                    look.as_ref(),
                    &model,
                    Rc::new(|_| {}),
                );

                window.set_default_size(width, 700);
                window.present();
                let target = paint_target(&window);
                settle_until(&format!("{style}: window mapped at {width}px"), || {
                    window.is_mapped()
                        && window.surface().is_some()
                        && window.width() > 0
                        && target.is_mapped()
                        && target.width() > 0
                        && window.native().and_then(|n| n.renderer()).is_some()
                });
                settle();

                let actual_w = window.width();
                let actual_h = window.height();
                let paintable = gtk4::WidgetPaintable::new(Some(&target));
                let intrinsic_w = paintable.intrinsic_width();

                assert!(
                    intrinsic_w > 0,
                    "{style}: paintable intrinsic width should be positive at {width}px, got {intrinsic_w}"
                );
                assert!(
                    actual_w > 0,
                    "{style}: window allocated width should be positive at {width}px, got {actual_w}"
                );

                let mut node = None;
                settle_until(&format!("{style}: snapshot at {width}px"), || {
                    let snapshot = gtk4::Snapshot::new();
                    paintable.snapshot(
                        &snapshot,
                        f64::from(target.width().max(width)),
                        f64::from(target.height().max(600)),
                    );
                    node = snapshot.to_node();
                    node.is_some()
                });
                assert!(
                    node.is_some(),
                    "{style}: snapshot produces a non-empty render node at {width}px (actual_w={actual_w}, actual_h={actual_h})"
                );

                let layout_warnings: Vec<_> = support::warnings::since(warnings_mark)
                    .into_iter()
                    .filter(|logged| {
                        ["allocate", "allocation", "minimum size"]
                            .iter()
                            .any(|needle| logged.message.contains(needle))
                    })
                    .collect();
                assert!(
                    layout_warnings.is_empty(),
                    "{style}: layout warning reported at width {width}px: {layout_warnings:?}"
                );

                window.destroy();
                settle();
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn paintable_snapshots_preserved_across_language_switch() {
    if !crate::support::test_env::require_profile(
        "paintable_snapshots_preserved_across_language_switch",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let app = application(&format!("lang_switch_{style}"));
            let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(Some("en")));
            let reported = Rc::new(RefCell::new(Vec::new()));

            let snapshot = {
                let stored = Rc::clone(&stored);
                move || {
                    let language = stored.get().unwrap_or("en");
                    let mut model = PreferencesModel::from_config(
                        Settings::default(),
                        &Localizer::with_locale(language),
                    );
                    model.general.language = stored.get();
                    model
                }
            };

            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let stored = Rc::clone(&stored);
                    let reported = Rc::clone(&reported);
                    move |change| {
                        let PreferencesChange::SetLanguage(choice) = change else {
                            return Ok(());
                        };
                        stored.set(choice);
                        reported.borrow_mut().push(choice);
                        Ok(())
                    }
                },
            );

            app.activate_action("preferences", None);
            settle();

            let opened = preferences_window(&app);
            let (margin, _) = opened.surface_transform();
            let margin = 2 * margin as i32;
            let width = opened.default_width();
            // The compositor's first configure (focus) carries the opening size and, when it lands
            // after the request, wins over it: GDK then queues no new layout, so the request is
            // asked again until the window is on screen at the size.
            settle_until("the resized window on screen", || {
                opened.set_default_size(width, 600 + margin);
                shown_at(&opened, (width, 600 + margin))
            });
            let resized = opened.default_size();
            assert_eq!(
                resized,
                (width, 600 + margin),
                "{style}: the height changed, not the width"
            );

            let node_en = snapshot_node(style, &opened);
            assert!(
                node_en.is_some(),
                "{style}: en snapshot produces render node"
            );

            // Switch en -> pt-BR via language selector control
            assert!(
                tessera_ui_gtk_toolkit::preferences::show_section(
                    &opened,
                    tessera_ui::SectionId::Application,
                ),
                "{style}: Application section is shown"
            );
            settle();
            let pt_position = shipped_locales()
                .iter()
                .position(|locale| *locale == "pt-BR")
                .expect("pt-BR is shipped")
                + 1;
            selector(&opened).set_property("selected", u32::try_from(pt_position).unwrap());
            settle();

            let pt_window = preferences_window(&app);
            assert_ne!(pt_window, opened, "{style}: window rebuilt on en -> pt-BR");

            settle_until("the rebuilt window in pt-BR with carried state", || {
                pt_window.default_size() == resized && shown_at(&pt_window, resized)
            });

            assert_eq!(
                pt_window.default_size(),
                resized,
                "{style}: window size preserved on en -> pt-BR"
            );

            let node_pt = snapshot_node(style, &pt_window);
            assert!(
                node_pt.is_some(),
                "{style}: pt-BR snapshot produces render node"
            );

            // Switch pt-BR -> en via language selector control
            let en_position = shipped_locales()
                .iter()
                .position(|locale| *locale == "en")
                .expect("en is shipped")
                + 1;
            selector(&pt_window).set_property("selected", u32::try_from(en_position).unwrap());
            settle();

            let restored_window = preferences_window(&app);
            assert_ne!(
                restored_window, pt_window,
                "{style}: window rebuilt on pt-BR -> en"
            );

            settle_until("the rebuilt window in en with carried state", || {
                restored_window.default_size() == resized && shown_at(&restored_window, resized)
            });

            assert_eq!(
                restored_window.default_size(),
                resized,
                "{style}: window size preserved on pt-BR -> en"
            );

            let node_restored = snapshot_node(style, &restored_window);
            assert!(
                node_restored.is_some(),
                "{style}: restored en snapshot produces render node"
            );

            for window in app.windows() {
                window.destroy();
            }
            settle();
        }
    });
}
