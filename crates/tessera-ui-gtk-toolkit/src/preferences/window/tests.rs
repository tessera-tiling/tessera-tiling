// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the window host: the pages of the controller in a window on screen. They need a
//! display: the live session runs them with `--ignored`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::preferences::pages::shortcuts::SEARCH_ANCHOR;
use tessera_ui::preferences::{
    ArrangementChoice, OpenWindows, PreferencesChange, PreferencesModel, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{Look, Tree};
use tessera_ui::toolkit::id::NodeId;

use super::*;
use crate::preferences::PlainLook;
use crate::preferences::test_support::{
    anchored, display_available, label_texts, page_of, pump_until, test_application,
};

type OnChange = Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>;

/// Runs `body` on the GTK thread, or says the test did not run when no display is reachable.
fn live(test: &str, body: impl FnOnce() + Send + std::panic::UnwindSafe + 'static) {
    if !display_available(test) {
        return;
    }
    gtk4::test_synced(move || {
        gtk4::init().expect("GTK display is available");
        body();
    });
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn default_model() -> PreferencesModel {
    PreferencesModel::from_config(tessera_settings::Settings::default(), &english())
}

/// `model` with Pro licensed: the pages show the Pro features (custom layouts).
fn licensed(mut model: PreferencesModel) -> PreferencesModel {
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model
}

fn accept_all() -> OnChange {
    Rc::new(|_| Ok(()))
}

fn model_of(model: PreferencesModel) -> Rc<dyn Fn() -> PreferencesModel> {
    Rc::new(move || model.clone())
}

/// A window on screen over the snapshot `model` reads, on the page of `section`. It is destroyed
/// when the handle drops.
struct Shown {
    app: Rc<App>,
    window: gtk4::ApplicationWindow,
    section: SectionId,
    _application: gtk4::Application,
}

impl Shown {
    fn new(
        section: SectionId,
        model: Rc<dyn Fn() -> PreferencesModel>,
        on_change: OnChange,
    ) -> Self {
        Self::with(PreferencesServices::new(model, on_change), section)
    }

    fn with(services: PreferencesServices, section: SectionId) -> Self {
        let application = test_application();
        let window = present_preferences_with_services(&application, &PlainLook, &services);
        let app = app_of(&window).expect("the window has its application");
        let shown = Self {
            app,
            window,
            section,
            _application: application,
        };
        shown.show(section);
        shown
    }

    /// The reader moves the window to `section`.
    fn show(&self, section: SectionId) {
        assert!(show_section(&self.window, section));
        settle();
    }

    /// The frame of the page of the section shown.
    fn page(&self) -> gtk4::Widget {
        page_of(&self.window, self.section)
    }

    /// The tree the controller's page declares now.
    fn tree(&self) -> Tree {
        self.app
            .controller
            .borrow()
            .page()
            .expect("the controller holds the page")
            .tree()
            .clone()
    }

    /// The node of the page that carries `anchor`.
    fn node(&self, anchor: &str) -> NodeId {
        self.tree()
            .nodes()
            .find(|node| node.anchor.as_deref() == Some(anchor))
            .unwrap_or_else(|| panic!("the page declares no node at {anchor}"))
            .id
            .clone()
    }

    /// The reader does `edit` to the node `node`.
    fn input(&self, node: &NodeId, edit: Edit) {
        self.app.post(WindowInput::Edit(node.clone(), edit));
        settle();
    }

    fn view(&self) -> Rc<PageView> {
        Rc::clone(
            self.app
                .ui()
                .expect("the window is built")
                .shown_view()
                .expect("a page is shown"),
        )
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.window.destroy();
        settle();
    }
}

/// The page of a section realized in a view of its own, with no window of the preferences
/// around it: the page the way the geometry tests put it in a window of their own.
struct Bare {
    app: Rc<App>,
    view: Rc<PageView>,
}

impl Bare {
    fn new(section: SectionId, model: PreferencesModel) -> Self {
        let services = PreferencesServices::new(model_of(model), accept_all());
        let app = App::new(&page_application(), &services);
        app.controller.borrow_mut().handle(
            WindowInput::Open {
                page: Some(section.id().to_owned()),
            },
            &mut Vec::new(),
        );
        let view = PageView::new(
            &PlainLook,
            &page_application(),
            &app.session,
            &app.poster(),
            section,
        );
        let controller = app.controller.borrow();
        view.render_page(
            controller.page().expect("the controller holds the page"),
            controller.finished_page().unwrap(),
        )
        .expect("the page realizes");
        drop(controller);
        Self { app, view }
    }

    /// The tree the controller's page declares now.
    fn tree(&self) -> Tree {
        self.app
            .controller
            .borrow()
            .page()
            .expect("the controller holds the page")
            .tree()
            .clone()
    }
}

/// Runs every event that is already pending, without blocking.
fn settle() {
    while gtk4::glib::MainContext::default().iteration(false) {}
}

/// Every widget under `root`, itself included.
fn widgets_under(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut widgets = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        widgets.extend(widgets_under(&widget));
        child = widget.next_sibling();
    }
    widgets
}

/// The services of a window whose session lists no open window.
fn with_no_windows(model: PreferencesModel) -> PreferencesServices {
    PreferencesServices::new(model_of(model), accept_all())
        .with_open_windows(Rc::new(|| OpenWindows::Listed(Vec::new())))
}

/// The page mounts the anchors the core declares for it: the tree of `tessera-ui` is what the
/// page draws, and the search finds each fact and button by its anchor.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_page_mounts_the_anchors_the_core_declares() {
    live(
        "the_about_page_mounts_the_anchors_the_core_declares",
        || {
            let shown = Shown::new(
                SectionId::About,
                model_of(PreferencesModel::new(&english())),
                accept_all(),
            );
            for anchor in [
                "about.copy",
                "about.version",
                "about.interface",
                "about.session",
                "about.window-manager",
                "about.language",
                "about.license",
                "about.license-view",
                tessera_ui::preferences::pages::about::DEBUG_REFRESH,
                tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
                "debug.recovery-relaunch",
                "debug.recovery-quit",
                tessera_ui::preferences::pages::about::DEBUG_COPY,
                "debug.show-info",
            ] {
                // The helper panics when the anchor is not mounted.
                let _: gtk4::Widget = anchored(&shown.page(), anchor);
            }
        },
    );
}

/// The count of the shortcut conflicts is a line of text, not a heading: the core declares it as
/// a note of the warnings banner, and the peer draws what the core declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_count_is_a_line_of_the_warnings_banner() {
    live(
        "the_conflict_count_is_a_line_of_the_warnings_banner",
        || {
            let mut model = PreferencesModel::new(&english());
            model.shortcuts.collisions = vec![tessera_ui::preferences::ShortcutCollisionRow {
                command: "focus-main".into(),
                accelerator: "<Alt>Return".to_owned(),
                owner: "xfce4-terminal".to_owned(),
            }];
            let shown = Shown::new(SectionId::About, model_of(model), accept_all());
            let count = crate::preferences::widgets::common::find_where(&shown.page(), &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.text() == "The system refused one shortcut.")
            })
            .expect("the warnings say how many shortcuts conflict");
            assert_eq!(count.accessible_role(), gtk4::AccessibleRole::Label);
        },
    );
}

/// The page mounts the anchors the core declares for it: the tree of `tessera-ui` is what the
/// page draws, and the search finds each control by its anchor.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layouts_page_mounts_the_anchors_the_core_declares() {
    live(
        "the_layouts_page_mounts_the_anchors_the_core_declares",
        || {
            let shown = Shown::new(
                SectionId::Layouts,
                model_of(licensed(PreferencesModel::new(&english()))),
                accept_all(),
            );
            for anchor in [
                ControlId::TilingLayout.id(),
                ControlId::PerWorkspaceLayouts.id(),
                ControlId::RestoreLayouts.id(),
                "layouts.overflow-policy",
                "layouts.new-windows-to-main",
                "layouts.resize-interval",
                "layouts.min-width",
                "layouts.min-height",
                "layouts.max-count",
                "layouts.overflow-hud-warning",
                "layouts.custom-layouts-folder",
                "layouts.table",
            ] {
                // The helper panics when the anchor is not mounted.
                let _: gtk4::Widget = anchored(&shown.page(), anchor);
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn local_key_controller_passes_escape_to_window_and_drops_draft_via_the_page() {
    live(
        "local_key_controller_passes_escape_to_window_and_drops_draft_via_the_page",
        || {
            let shown = Shown::new(
                SectionId::Layouts,
                model_of(PreferencesModel::new(&english())),
                accept_all(),
            );
            let interval = shown.node("layouts.resize-interval");
            shown.input(&interval, Edit::Text("not-a-number".to_owned()));
            assert!(
                !shown
                    .view()
                    .key(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty()),
                "Escape passes through the local key handler to the window"
            );
            assert!(
                press_escape(&shown.window),
                "the window answers the neutral Escape"
            );
            settle();
            assert!(
                shown.window.is_visible(),
                "the page dropped the pending draft: the window stays"
            );
        },
    );
}

/// An Escape while a cycle row is dragged ends the drag and nothing else: the window stays.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_during_a_cycle_row_drag_ends_the_drag_and_the_window_stays() {
    live(
        "escape_during_a_cycle_row_drag_ends_the_drag_and_the_window_stays",
        || {
            let shown = Shown::new(
                SectionId::Layouts,
                model_of(PreferencesModel::new(&english())),
                accept_all(),
            );
            let controllers = |widget: &gtk4::Widget| {
                widget
                    .observe_controllers()
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
            };
            let source = widgets_under(shown.window.upcast_ref())
                .iter()
                .filter(|widget| widget.has_css_class("tessera-cycle-row"))
                .flat_map(controllers)
                .find_map(|controller| controller.downcast::<gtk4::DragSource>().ok())
                .expect("a cycle row can be dragged");
            assert!(
                source
                    .emit_by_name::<Option<gtk4::gdk::ContentProvider>>(
                        "prepare",
                        &[&0.0_f64, &0.0_f64],
                    )
                    .is_some(),
                "the row starts its drag"
            );
            let claimed = controllers(shown.window.upcast_ref())
                .into_iter()
                .filter_map(|controller| controller.downcast::<gtk4::EventControllerKey>().ok())
                .any(|controller| {
                    controller.emit_by_name::<bool>(
                        "key-pressed",
                        &[
                            &gtk4::gdk::Key::Escape,
                            &0_u32,
                            &gtk4::gdk::ModifierType::empty(),
                        ],
                    )
                });
            settle();
            assert!(claimed, "the window takes the Escape of the drag");
            assert!(
                shown.window.is_visible(),
                "the Escape ends the drag: the window stays"
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn add_to_cycle_sheet_adds_chosen_layout_and_returns_focus_to_cycle_row() {
    live(
        "add_to_cycle_sheet_adds_chosen_layout_and_returns_focus_to_cycle_row",
        || {
            let model = Rc::new(RefCell::new(PreferencesModel::new(&english())));
            model.borrow_mut().layouts.active_cycle = LayoutId::ALL[..11].to_vec();
            let services = PreferencesServices::new(
                Rc::new({
                    let model = Rc::clone(&model);
                    move || model.borrow().clone()
                }),
                Rc::new({
                    let model = Rc::clone(&model);
                    move |change| {
                        if let PreferencesChange::SetLayoutCycle(cycle) = &change {
                            model.borrow_mut().layouts.active_cycle = cycle.clone();
                        }
                        Ok(())
                    }
                }),
            );
            let shown = Shown::with(services, SectionId::Layouts);
            let window = shown.window.clone();
            // A layer sheet is limited to its owner window: give the owner the room a window
            // has, so the catalog's width is the core's and not the empty window's natural one.
            window.set_default_size(1120, 780);
            pump_until("the owner window is allocated", || {
                window.width() >= 600 && window.height() >= 440
            });

            let add = shown
                .tree()
                .nodes()
                .find(|node| node.look == Look::AddRow)
                .expect("add button")
                .id
                .clone();
            let search_key = || {
                super::starts_search(
                    window.upcast_ref(),
                    tessera_ui::Design::Gnome,
                    gtk4::gdk::Key::k,
                    0,
                    gtk4::gdk::ModifierType::CONTROL_MASK,
                )
            };
            assert!(search_key(), "Ctrl+K starts the search over the bare page");
            shown.input(&add, Edit::Press);
            assert!(shown.app.question_open.get());

            let sheet = crate::preferences::sheet::open_layer(window.upcast_ref())
                .expect("AddToCycle sheet opened");
            assert!(!search_key(), "Ctrl+K stays with the open question");
            let mut cards = Vec::new();
            fn collect_cards(root: &gtk4::Widget, out: &mut Vec<gtk4::Widget>) {
                if root.has_css_class("tessera-catalog-card") {
                    out.push(root.clone());
                }
                let mut child = root.first_child();
                while let Some(next) = child {
                    collect_cards(&next, out);
                    child = next.next_sibling();
                }
            }
            collect_cards(&sheet, &mut cards);
            assert_eq!(
                cards.len(),
                LayoutId::ALL.len() - 11,
                "AddToCycle sheet lists one catalog card per layout the core offers"
            );
            pump_until("catalog cards are allocated", || {
                cards
                    .iter()
                    .all(|card| card.width() > 0 && card.height() > 0)
            });
            let bounds: Vec<_> = cards
                .iter()
                .map(|card| card.compute_bounds(&sheet).expect("card inside sheet"))
                .collect();
            // The catalog is grouped by family: a family's cards sit side by side and the next
            // family starts below the first.
            assert!(
                bounds[0].y() == bounds[1].y() && bounds[2..].iter().all(|r| r.y() > bounds[0].y()),
                "catalog must group its cards by family in rows: {bounds:?}"
            );
            let dialog = sheet
                .root()
                .and_downcast::<gtk4::Window>()
                .expect("dialog window");
            // The core declares the gallery scrolling (`scrolls`): four families stack in it. The
            // dialog holds the scrolled form above its pinned footer.
            dialog
                .child()
                .and_downcast::<gtk4::Box>()
                .expect("dialog column")
                .first_child()
                .and_downcast::<gtk4::ScrolledWindow>()
                .expect("dialog scroll");
            let before_len = model.borrow().layouts.active_cycle.len();
            let click = cards[0]
                .observe_controllers()
                .into_iter()
                .flatten()
                .find_map(|c| c.downcast::<gtk4::GestureClick>().ok())
                .expect("catalog card has click gesture");
            click.emit_by_name::<()>("released", &[&1_i32, &0.0_f64, &0.0_f64]);
            settle();

            assert_eq!(model.borrow().layouts.active_cycle.len(), before_len + 1);
            assert!(
                crate::preferences::sheet::open_layer(window.upcast_ref()).is_none(),
                "choosing a layout closes the sheet"
            );
            let focus =
                gtk4::prelude::RootExt::focus(&window).expect("focus returned to the cycle");
            assert!(
                focus.is::<gtk4::ListBoxRow>()
                    || focus.ancestor(gtk4::ListBoxRow::static_type()).is_some(),
                "focus landed in a GtkListBoxRow, got {}",
                focus.type_().name()
            );
        },
    );
}

/// `.cycle-row` has no `min-height`: the picture and the padding set its height (about 60px),
/// whatever height the card beside the list has.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn cycle_rows_are_as_tall_as_their_picture_not_the_list() {
    live(
        "cycle_rows_are_as_tall_as_their_picture_not_the_list",
        || {
            let mut model = PreferencesModel::new(&english());
            model.layouts.active_cycle = LayoutId::ALL.to_vec();
            let bare = Bare::new(SectionId::Layouts, model);
            let window = gtk4::Window::builder()
                .default_width(1120)
                .default_height(780)
                .build();
            let tree = bare.tree();
            window.set_child(Some(&bare.view.widget()));
            window.present();
            let rows: Vec<gtk4::Widget> = tree
                .nodes()
                .filter(|node| node.look == Look::CycleRow)
                .filter_map(|node| bare.view.native(&node.id))
                .collect();
            assert!(!rows.is_empty(), "the cycle has rows");
            pump_until("the rows are allocated", || {
                rows.iter().all(|row| row.height() > 0)
            });
            for row in &rows {
                assert!(row.height() <= 72, "a cycle row is {}px tall", row.height());
            }
            window.destroy();
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn cycle_gallery_scrolls_and_matches_detail_height() {
    live("cycle_gallery_scrolls_and_matches_detail_height", || {
        let mut model = PreferencesModel::new(&english());
        model.layouts.active_cycle = LayoutId::ALL.to_vec();
        let bare = Bare::new(SectionId::Layouts, model);
        let window = gtk4::Window::builder()
            .default_width(1120)
            .default_height(780)
            .build();
        let tree = bare.tree();
        window.set_child(Some(&bare.view.widget()));
        window.present();
        let rows: Vec<gtk4::Widget> = tree
            .nodes()
            .filter(|node| node.look == Look::CycleRow)
            .filter_map(|node| bare.view.native(&node.id))
            .collect();
        let scrolled = rows[0]
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("scrollable cycle gallery");
        let detail = bare
            .view
            .native(&tessera_ui::preferences::pages::layouts::detail_id(
                &tree.root().id,
            ))
            .expect("layout detail");
        pump_until("cycle columns are allocated", || {
            scrolled.height() > 0 && detail.height() > 0
        });
        // The heading and its hint sit above the list, which fills the remaining height.
        let cycle = tessera_ui::preferences::pages::layouts::cycle_id(&tree.root().id);
        let column = bare.view.native(&cycle).expect("the column of the cycle");
        let hint = bare
            .view
            .native(&tessera_ui::preferences::pages::layouts::reorder_hint_id(
                &tree.root().id,
            ))
            .expect("the hint beside the cycle heading");
        pump_until("the cycle fills its column", || {
            let (Some(list), Some(above)) = (
                scrolled.compute_bounds(&column),
                hint.compute_bounds(&column),
            ) else {
                return false;
            };
            column.height() >= detail.height()
                && list.y() >= above.y() + above.height()
                && (list.y() + list.height()).round() as i32 == column.height()
        });
        let adjustment = scrolled.vadjustment();
        assert!(adjustment.upper() > adjustment.page_size());
        window.destroy();
    });
}

/// The resize step box beside its title in the main-pane card keeps the number-box width of
/// the table instead of stretching over the card.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_resize_step_box_keeps_the_number_box_width_of_the_table() {
    live(
        "the_resize_step_box_keeps_the_number_box_width_of_the_table",
        || {
            use tessera_ui::toolkit::component::NodeKind;
            use tessera_ui::toolkit::layout::TranslationTable;
            use tessera_ui::toolkit::names::Measure;
            use tessera_ui_tables::gtk::GnomeHig;

            let bare = Bare::new(SectionId::Layouts, PreferencesModel::new(&english()));
            let window = gtk4::Window::builder()
                .default_width(1120)
                .default_height(780)
                .build();
            let tree = bare.tree();
            window.set_child(Some(&bare.view.widget()));
            window.present();
            let row = tessera_ui::preferences::pages::layouts::main_pane_card(&tree.root().id)
                .keyed("row", ControlId::ResizeInterval.id());
            let field = tree
                .nodes()
                .find(|node| {
                    node.id.is_under(&row)
                        && matches!(node.kind, NodeKind::Number | NodeKind::Entry)
                })
                .expect("the resize step row holds its box");
            let spin = bare.view.control(&field.id).expect("the resize step box");
            let field = bare
                .view
                .native(&field.id)
                .expect("the resize step control");
            let card = bare.view.native(&row).expect("the resize step row");
            pump_until("the resize step row is allocated", || card.width() > 0);
            assert!(
                card.width() > field.width(),
                "the box does not span the card"
            );
            // The width GTK requests is the border box; `width()` leaves out the padding.
            let drawn = spin
                .compute_bounds(&spin)
                .expect("the box is drawn")
                .width();
            assert_eq!(
                drawn.round() as i32,
                GnomeHig.metric(Measure::NumberBoxWidth) as i32,
                "the box ({}) in the control {} of {} px",
                spin.type_().name(),
                field.type_().name(),
                field.width()
            );
            window.destroy();
        },
    );
}

/// In the compact window the real cycle list (inside the stacked split) shows its rows up to the
/// cap the core declares, not one row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_stacked_cycle_list_shows_more_than_one_row() {
    live("the_stacked_cycle_list_shows_more_than_one_row", || {
        let mut model = PreferencesModel::new(&english());
        model.layouts.active_cycle = LayoutId::ALL.to_vec();
        let bare = Bare::new(SectionId::Layouts, model);
        bare.view.set_compact(true);
        let window = gtk4::Window::builder()
            .default_width(430)
            .default_height(780)
            .build();
        let tree = bare.tree();
        // The page of the shell scrolls its content (`peers::factory::page`).
        let page = crate::peers::factory::page_scroller(&bare.view.widget());
        window.set_child(Some(&page));
        window.present();
        let first = tree
            .nodes()
            .find(|node| node.look == Look::CycleRow)
            .and_then(|node| bare.view.native(&node.id))
            .expect("the cycle has a row");
        let scrolled = first
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("scrollable cycle gallery");
        pump_until("the list is allocated", || {
            scrolled.height() > 0 && first.height() > 0
        });
        assert!(
            scrolled.height() > 2 * first.height(),
            "the compact cycle list is {} px tall, its row {} px",
            scrolled.height(),
            first.height()
        );
        window.destroy();
    });
}

/// A matrix whose cells do not fit side by side in the width of the page takes the compact form
/// alone: no head, each cell led by the name of its monitor. Given room, it keeps one head line
/// that names each monitor once.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_matrix_whose_cells_do_not_fit_takes_the_compact_form_alone() {
    live(
        "a_matrix_whose_cells_do_not_fit_takes_the_compact_form_alone",
        || {
            // The bare monitor names: once in the head of the wide table, before each cell of
            // the compact one.
            let monitors = ["A", "B", "C"];
            for (width, wanted) in [(420, 9), (1500, 3)] {
                let mut model = default_model();
                model.layouts.active_cycle = LayoutId::ALL.to_vec();
                model.per_workspace_layouts = true;
                model.arrangement = ArrangementChoice::IndependentPerOutput;
                model.outputs = monitors.iter().map(|name| (*name).to_owned()).collect();
                model.workspace_layout_rows = (1..=3)
                    .map(|workspace| WorkspaceLayoutRow {
                        workspace,
                        name: String::new(),
                        layout: LayoutId::Column,
                    })
                    .collect();
                let bare = Bare::new(SectionId::Layouts, model);
                let window = gtk4::Window::builder()
                    .default_width(width)
                    .default_height(780)
                    .build();
                window.set_child(Some(&crate::peers::factory::page_scroller(
                    &bare.view.widget(),
                )));
                window.present();
                let shown = || {
                    widgets_under(&bare.view.widget())
                        .into_iter()
                        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                        .filter(|label| {
                            label.is_mapped() && monitors.contains(&label.text().as_str())
                        })
                        .count()
                };
                pump_until(
                    &format!("the matrix in a {width} px window to show {wanted} monitor names"),
                    || shown() == wanted,
                );
                window.destroy();
            }
        },
    );
}

/// The three behavior groups of the Layouts page stand open in the card, directly under its
/// heading: no `Fold` (`tessera-fold`) wraps any of them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_behavior_groups_are_open_groups_without_folds() {
    live(
        "layout_behavior_groups_are_open_groups_without_folds",
        || {
            let shown = Shown::new(
                SectionId::Layouts,
                model_of(licensed(PreferencesModel::new(&english()))),
                accept_all(),
            );
            let page = shown.page();
            let folds = widgets_under(&page)
                .into_iter()
                .filter(|widget| widget.has_css_class("tessera-fold"))
                .count();
            assert_eq!(folds, 0, "no behavior group is an accordion");
            let texts = label_texts(&page);
            for title in [
                "New windows and adjustments",
                "When windows do not fit",
                "Custom layouts",
            ] {
                assert!(
                    texts.iter().any(|text| text == title),
                    "the open group `{title}` is on the page: {texts:?}"
                );
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_search_result_can_hand_the_focus_to_the_board() {
    use tessera_ui::preferences::WorkspaceLayoutRow;

    live("a_search_result_can_hand_the_focus_to_the_board", || {
        // The page draws no board without an area.
        let mut model = PreferencesModel::new(&english());
        model.workspace_layout_rows = vec![WorkspaceLayoutRow {
            workspace: 0,
            name: "Main".to_owned(),
            layout: LayoutId::Tall,
        }];
        let shown = Shown::with(with_no_windows(model), SectionId::Session);
        let board: gtk4::Widget = anchored(&shown.page(), "session.board");
        assert!(board.is_focusable(), "the board takes the focus itself");
        assert!(board.grab_focus());
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_list_of_windows_is_named_by_the_heading_over_it() {
    live(
        "the_list_of_windows_is_named_by_the_heading_over_it",
        || {
            let shown = Shown::with(
                with_no_windows(PreferencesModel::new(&english())),
                SectionId::Session,
            );
            let list: gtk4::Widget = anchored(&shown.page(), "session.windows");
            assert!(gtk4::test_accessible_has_relation(
                &list,
                gtk4::AccessibleRelation::LabelledBy
            ));
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_empties_the_areas_search_and_a_second_one_lets_the_window_close() {
    live(
        "escape_empties_the_areas_search_and_a_second_one_lets_the_window_close",
        || {
            let shown = Shown::with(
                with_no_windows(PreferencesModel::new(&english())),
                SectionId::Session,
            );
            let search: gtk4::Entry = anchored(&shown.page(), "session.window-search");
            search.set_text("term");
            settle();
            assert!(press_escape(&shown.window));
            settle();
            assert_eq!(search.text(), "", "the field shows the core's empty text");
            assert!(shown.window.is_visible(), "the window stays open");
            assert!(press_escape(&shown.window));
            settle();
            assert!(
                !shown.window.is_visible(),
                "the second goes on: the window closes"
            );
        },
    );
}

/// The accessible `Label` property GTK stores for `widget`, as a screen reader reads it.
fn stores_accessible_label(widget: &gtk4::Widget) -> bool {
    gtk4::test_accessible_has_property(widget, gtk4::AccessibleProperty::Label)
}

/// The Session page offers one monitor selector, never a second strip of tabs: the two monitors
/// are segments of a single track that names the scope it narrows, and the list heading carries
/// the monitor beside the area.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn one_monitor_selector_carries_the_scope_and_the_list_heading() {
    use tessera_ui::preferences::{PreferenceTab, WorkspaceLayoutRow};

    live(
        "one_monitor_selector_carries_the_scope_and_the_list_heading",
        || {
            let mut model = default_model();
            model.active_tab = PreferenceTab::Session;
            model.workspace_layout_rows = vec![WorkspaceLayoutRow {
                workspace: 0,
                name: "Main".to_owned(),
                layout: LayoutId::Tall,
            }];
            model.monitor_move_targets = vec![(1, "DP-1".to_owned()), (2, "HDMI-1".to_owned())];
            model.monitor_sizes = [(1, (2560, 1440)), (2, (1920, 1080))].into();
            let shown = Shown::with(with_no_windows(model), SectionId::Session);
            let page = shown.page();

            let widgets = widgets_under(&page);
            let segments: Vec<&gtk4::ToggleButton> = widgets
                .iter()
                .filter_map(|widget| widget.downcast_ref::<gtk4::ToggleButton>())
                .filter(|toggle| matches!(toggle.label().as_deref(), Some("DP-1" | "HDMI-1")))
                .collect();
            assert_eq!(segments.len(), 2, "the page offers one segment per monitor");
            let track = segments[0]
                .ancestor(gtk4::FlowBox::static_type())
                .expect("the monitor segments sit in one track");
            let second = segments[1]
                .ancestor(gtk4::FlowBox::static_type())
                .expect("the second monitor sits in the same track");
            assert!(
                second.as_ptr() == track.as_ptr(),
                "the monitors are segments of one selector, not a second strip"
            );
            assert_eq!(
                track.accessible_role(),
                gtk4::AccessibleRole::Group,
                "the selector is one named group"
            );
            assert!(
                stores_accessible_label(&track),
                "the selector answers with the scope strip the core declares"
            );
            let texts = label_texts(&page);
            assert!(
                texts.iter().any(|text| text == "Windows in Main · DP-1"),
                "the list heading carries the monitor: {texts:?}"
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_empties_the_shortcuts_search_and_a_second_one_lets_the_window_close() {
    live(
        "escape_empties_the_shortcuts_search_and_a_second_one_lets_the_window_close",
        || {
            let shown = Shown::new(
                SectionId::Shortcuts,
                model_of(PreferencesModel::new(&english())),
                accept_all(),
            );
            let search: gtk4::Entry = anchored(&shown.page(), SEARCH_ANCHOR);
            search.set_text("term");
            settle();
            assert!(press_escape(&shown.window));
            settle();
            assert_eq!(search.text(), "", "the field shows the core's empty text");
            assert!(shown.window.is_visible(), "the window stays open");
            assert!(press_escape(&shown.window));
            settle();
            assert!(
                !shown.window.is_visible(),
                "the second goes on: the window closes"
            );
        },
    );
}

/// An Escape in the question the window asks answers the question and nothing else.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn consent_escape_uses_single_factory_controller_and_cancels() {
    live(
        "consent_escape_uses_single_factory_controller_and_cancels",
        || {
            let shown = Shown::new(
                SectionId::About,
                model_of(PreferencesModel::new(&english())),
                accept_all(),
            );
            shown.app.post(WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            });
            settle();
            assert!(shown.app.question_open.get());

            let dialog = gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|top| top.downcast::<gtk4::Window>().ok())
                .find(|w| w.widget_name() == CONSENT_DIALOG_NAME && w.is_visible())
                .expect("consent window is visible");

            let controllers = dialog.observe_controllers();
            let claiming = (0..controllers.n_items())
                .filter_map(|i| {
                    controllers
                        .item(i)
                        .and_then(|item| item.downcast::<gtk4::EventControllerKey>().ok())
                })
                .filter(|controller| {
                    controller.emit_by_name::<bool>(
                        "key-pressed",
                        &[
                            &gtk4::gdk::Key::Escape,
                            &0_u32,
                            &gtk4::gdk::ModifierType::empty(),
                        ],
                    )
                })
                .count();
            settle();
            assert_eq!(
                claiming, 1,
                "exactly one key controller claims Escape: GtkFactory::behave"
            );
            assert!(
                shown.app.controller.borrow().question().is_none(),
                "Escape cancels the consent dialog"
            );
            assert!(!dialog.is_visible());
            assert!(shown.window.is_visible(), "the window stays");
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn mouse_switches_emit_their_changes_and_revert_rejections() {
    live(
        "mouse_switches_emit_their_changes_and_revert_rejections",
        || {
            let attempted = Rc::new(RefCell::new(Vec::new()));
            let shown = Shown::new(
                SectionId::Mouse,
                model_of(default_model()),
                Rc::new({
                    let attempted = Rc::clone(&attempted);
                    move |change| {
                        attempted.borrow_mut().push(change);
                        Err(ChangeFailure::Rejected("rejected".to_owned()))
                    }
                }),
            );
            let pane = shown.page();
            // Focus-follows-mouse defaults to off and resize to on: each switch is turned to the
            // other value, which is the change the rejected host has to see.
            for (anchor, target, expected) in [
                (
                    ControlId::FocusFollowsMouse.id(),
                    true,
                    PreferencesChange::SetFocusFollowsMouse(true),
                ),
                (
                    ControlId::MouseResizesWindows.id(),
                    false,
                    PreferencesChange::SetMouseResizesWindows(false),
                ),
            ] {
                let switch = anchored::<gtk4::Switch>(&pane, anchor);
                assert_eq!(switch.is_active(), !target, "the page shows the default");
                switch.set_active(target);
                settle();
                assert_eq!(
                    anchored::<gtk4::Switch>(&pane, anchor).is_active(),
                    !target,
                    "rejected value must be reverted"
                );
                assert!(attempted.borrow().contains(&expected));
            }
        },
    );
}

/// A change made outside the window (the focus-follows-mouse shortcut) reaches the open page
/// without writing the configuration, and the next edit is judged against it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_page_follows_external_changes_and_keeps_the_cycle_consistent() {
    live(
        "an_open_page_follows_external_changes_and_keeps_the_cycle_consistent",
        || {
            let external = Rc::new(Cell::new(false));
            let provider = {
                let external = Rc::clone(&external);
                Rc::new(move || {
                    let mut model = default_model();
                    model.mouse.focus_follows_mouse = external.get();
                    model
                })
            };
            let emitted = Rc::new(RefCell::new(Vec::new()));
            let shown = Shown::new(
                SectionId::Mouse,
                provider,
                Rc::new({
                    let sink = Rc::clone(&emitted);
                    move |change| {
                        sink.borrow_mut().push(change);
                        Ok(())
                    }
                }),
            );
            let pane = shown.page();
            let anchor = ControlId::FocusFollowsMouse.id();

            pump_until("the Mouse page to map", || pane.is_mapped());
            external.set(true);
            pump_until("the switch to follow the session", || {
                anchored::<gtk4::Switch>(&pane, anchor).is_active()
            });
            assert!(
                emitted.borrow().is_empty(),
                "following the session must not write the configuration"
            );

            anchored::<gtk4::Switch>(&pane, anchor).set_active(false);
            settle();
            assert_eq!(
                emitted.borrow().as_slice(),
                [PreferencesChange::SetFocusFollowsMouse(false)],
                "the next edit is offered against the synced confirmed value"
            );
        },
    );
}

/// A hidden preferences window is not rebuilding the whole model every second: after a
/// mapped-to-unmapped cycle the snapshot provider stops being called, and showing the window
/// reads it again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_hidden_window_does_not_poll_the_snapshot() {
    live("a_hidden_window_does_not_poll_the_snapshot", || {
        let snapshots = Rc::new(Cell::new(0_u32));
        let provider = {
            let snapshots = Rc::clone(&snapshots);
            Rc::new(move || {
                snapshots.set(snapshots.get() + 1);
                PreferencesModel::new(&english())
            })
        };
        let shown = Shown::new(SectionId::Mouse, provider, accept_all());
        let pane = shown.page();
        // The window reads the session once a second while a page that follows it is on screen;
        // a hidden wait of that period plus a margin sees a tick that still fired.
        let period = std::time::Duration::from_millis(1000);

        pump_until("the Mouse page to map", || pane.is_mapped());
        let before = snapshots.get();
        pump_until("the first tick of the visible page", || {
            snapshots.get() > before
        });

        shown.window.set_visible(false);
        pump_until("the page to unmap", || !pane.is_mapped());
        let hidden = snapshots.get();
        let start = std::time::Instant::now();
        pump_until("one hidden period to pass", || {
            start.elapsed() >= period + std::time::Duration::from_millis(200)
        });
        assert_eq!(
            snapshots.get(),
            hidden,
            "a hidden window must not rebuild the model"
        );

        shown.window.present();
        pump_until("the page to read the session again", || {
            snapshots.get() > hidden
        });
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn pro_pages_follow_without_moving_the_open_page() {
    // Another application comes forward only through a window manager.
    if !tessera_ui_test_support::test_support::test_env::require_profile(
        "pro_pages_follow_without_moving_the_open_page",
        &["x11", "all", "xfce"],
    ) {
        return;
    }
    pro_pages("pro_pages_follow_without_moving_the_open_page", true);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_page_stays_open_while_pro_pages_come_and_go() {
    if !tessera_ui_test_support::test_support::test_env::require_profile(
        "every_page_stays_open_while_pro_pages_come_and_go",
        &["x11-bare", "x11", "gnome-wayland", "all"],
    ) {
        return;
    }
    pro_pages("every_page_stays_open_while_pro_pages_come_and_go", false);
}

/// Pro pages come and go: behind another application on the open Pro page, or in the compact window on
/// each page.
fn pro_pages(test: &'static str, behind_another_application: bool) {
    live(test, move || {
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{
            register, update,
        };
        let pages = register();
        let mut model = PreferencesModel::new(&english());
        let state = Rc::new(RefCell::new(model.clone()));
        let snapshot = state.clone();
        let services =
            PreferencesServices::new(Rc::new(move || snapshot.borrow().clone()), accept_all())
                .with_sections(pages);
        let app = test_application();
        let native = NativeWindow::new(&app, Rc::new(PlainLook), &services);
        use tessera_ui::preferences::window_controller::WindowInput;
        let activate = update(&mut model, false)[0].0;
        state.replace(model.clone());
        native.open(Some(activate.id()));
        settle();
        let window = native.window().unwrap();
        if behind_another_application {
            let sync = update(&mut model, true)[1].0;
            state.replace(model.clone());
            native.post(WindowInput::ModelChanged);
            native.post(WindowInput::SectionPicked(sync));
            settle();
            assert_eq!(native.section(), Some(sync));
            let other = tessera_ui_linux_test_support::gtk::OtherApplication::in_front(test);
            assert!(tessera_ui_linux_test_support::gtk::wait_until(
                || !window.is_active()
            ));
            tessera_ui_test_support::conformance::assert_pro_withdrawal_in_background(
                activate,
                sync,
                || tessera_ui_test_support::conformance::BackgroundProjection {
                    section: native.section(),
                    focused: native.focused(),
                    preferences_active: window.is_active(),
                    other_active: other.is_active(),
                },
                || {
                    update(&mut model, false);
                    state.replace(model.clone());
                    native.post(WindowInput::ModelChanged);
                    // Long enough for the window manager to answer a window that asks to come
                    // forward.
                    tessera_ui_linux_test_support::gtk::settle_layout();
                },
            );
            drop(other);
            window.close();
            return;
        }
        let spec = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES;
        let width = i32::try_from(spec.compact_width() / 2).unwrap();
        window.set_default_size(width, i32::try_from(spec.height()).unwrap());
        crate::preferences::hold_width(&window, width);
        window.present();
        pump_until("compact selector is on screen", || {
            widgets_under(window.upcast_ref())
                .iter()
                .any(|w| w.widget_name() == COMPACT_SELECTOR_NAME && w.is_mapped())
        });
        let selector = widgets_under(window.upcast_ref())
            .into_iter()
            .find(|widget| widget.widget_name() == COMPACT_SELECTOR_NAME)
            .unwrap()
            .downcast::<gtk4::DropDown>()
            .unwrap();
        for page in [
            activate,
            SectionId::Layouts,
            SectionId::Spacing,
            SectionId::Mouse,
            SectionId::About,
        ] {
            for active in [true, false] {
                native.post(WindowInput::SectionPicked(page));
                settle();
                assert_eq!(native.section(), Some(page));
                let expected = update(&mut model, active);
                state.replace(model.clone());
                native.post(WindowInput::ModelChanged);
                settle();
                assert_eq!(native.section(), Some(page));
                let order = native.sidebar_order();
                for (id, offered) in expected {
                    assert_eq!(order.contains(&id), offered);
                }
                assert_eq!(selector.model().unwrap().n_items() as usize, order.len());
                assert_eq!(order[selector.selected() as usize], page);
                for (index, id) in order.into_iter().enumerate() {
                    selector.set_selected(u32::try_from(index).unwrap());
                    settle();
                    assert_eq!(native.section(), Some(id));
                }
            }
        }
        window.close();
    });
}

#[test]
#[ignore = "live session: requires a display"]
fn a_question_whose_button_maps_late_reaches_a_screen_reader() {
    gtk4::test_synced(|| {
        let window = gtk4::Window::new();
        let host = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        window.set_child(Some(&host));
        window.present();
        crate::preferences::pump_until("the window to be active", || window.is_active());
        let cancel = gtk4::Button::with_label("Cancel");
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        content.append(&cancel);
        content.set_child_visible(false);
        super::question::present_dialog(|| host.append(&content), || {}, Some(cancel.upcast_ref()));
        assert!(!cancel.is_mapped(), "the button waits for the animation");
        content.set_child_visible(true);
        crate::preferences::pump_until("the button to be mapped", || cancel.is_mapped());
        assert!(cancel.has_focus());
        assert!(
            cancel.at_context().property::<bool>("realized"),
            "GTK dropped the focus event of the button"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: requires a display"]
fn question_gives_cancel_the_focus_after_presentation_and_mount() {
    gtk4::test_synced(|| {
        let window = gtk4::Window::new();
        let cancel = gtk4::Button::with_label("Cancel");
        window.set_child(Some(&cancel));
        let events = Rc::new(RefCell::new(Vec::new()));
        let heard = Rc::clone(&events);
        cancel.connect_has_focus_notify(move |_| heard.borrow_mut().push("focus"));
        super::question::present_dialog(
            || {
                window.present();
                events.borrow_mut().push("present");
            },
            || events.borrow_mut().push("mounted"),
            Some(cancel.upcast_ref()),
        );
        crate::preferences::pump_until("the focus on Cancel", || cancel.has_focus());
        assert_eq!(*events.borrow(), ["present", "mounted", "focus"]);
        window.destroy();
    });
}

/// The search key stays with a recording: the window asks the page whether a shortcut recorder
/// records, so Ctrl+K keeps its chord with the recorder and the search never takes the focus.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ctrl_k_while_a_shortcut_records_stays_with_the_recorder() {
    live(
        "ctrl_k_while_a_shortcut_records_stays_with_the_recorder",
        || {
            use tessera_ui::toolkit::component::NodeKind;
            let shown = Shown::new(
                SectionId::Shortcuts,
                model_of(default_model()),
                accept_all(),
            );
            let window = shown.window.clone();
            let recorder = shown
                .tree()
                .nodes()
                .find(|node| node.kind == NodeKind::ShortcutRecorder)
                .expect("the shortcuts page has a recorder")
                .id
                .clone();
            let search_key = || {
                super::starts_search(
                    window.upcast_ref(),
                    tessera_ui::Design::Gnome,
                    gtk4::gdk::Key::k,
                    0,
                    gtk4::gdk::ModifierType::CONTROL_MASK,
                )
            };
            assert!(
                search_key(),
                "Ctrl+K starts the search before the recording"
            );
            shown.input(&recorder, Edit::Toggle(true));
            assert!(!search_key(), "Ctrl+K stays with the recording");
            shown.input(&recorder, Edit::Toggle(false));
            assert!(search_key(), "Ctrl+K starts the search again after it");
        },
    );
}

/// A rule moves by the keys its page names, a layout by any arrow with Alt.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rule_takes_only_the_keys_its_page_names() {
    use gtk4::gdk::{Key, ModifierType};
    live("a_rule_takes_only_the_keys_its_page_names", || {
        let alt = ModifierType::ALT_MASK;
        for (section, look, any_arrow) in [
            (SectionId::Rules, Look::RuleRow, false),
            (SectionId::Layouts, Look::CycleRow, true),
        ] {
            let model = tessera_ui_test_support::conformance::rapid_moves::model();
            let bare = Bare::new(section, model);
            let window = gtk4::Window::new();
            window.set_child(Some(&bare.view.widget()));
            window.present();
            settle();
            let tree = bare.tree();
            let row = tree
                .nodes()
                .find(|node| node.look == look)
                .and_then(|node| bare.view.native(&node.id))
                .expect("a row to put in order");
            assert!(
                row.child_focus(gtk4::DirectionType::TabForward)
                    || row.parent().is_some_and(|around| around.grab_focus()),
                "the row takes the keyboard"
            );
            for (key, held, taken) in [
                (Key::Left, alt, any_arrow),
                (Key::Down, alt | ModifierType::CONTROL_MASK, any_arrow),
                (Key::Down, alt | ModifierType::SHIFT_MASK, any_arrow),
                (Key::Down, ModifierType::empty(), false),
                (Key::Down, alt, true),
            ] {
                assert_eq!(
                    bare.view.key(key, held),
                    taken,
                    "{section:?} {key:?} {held:?}"
                );
            }
            window.destroy();
        }
    });
}
