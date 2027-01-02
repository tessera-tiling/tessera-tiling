// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Layouts page: a gallery of the layouts in the cycle, a preview that
//! changes without touching the session, and the limits kept together.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_layouts_page`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;
use tessera_app_test_support::control_walk::layout_card::LayoutCard;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{PreferencesChange, PreferencesModel};

use support::{
    OpenPreferences, collect_labels, en, en_with, find_named, find_widget, looks,
    open_with_services, press_keys, settle, show_section, wait_until,
};

/// The preferences window on the Layouts page with the default cycle and Wide in use,
/// and the changes it emits.
struct Page {
    window: gtk4::ApplicationWindow,
    scope: gtk4::Widget,
    emitted: Rc<RefCell<Vec<PreferencesChange>>>,
    /// `"gtk"` or `"adwaita"`: the look the window is drawn with.
    style: &'static str,
    _open: OpenPreferences,
}

impl Page {
    /// The board of the cycle: a wrapping group that holds one drawn card per layout.
    fn board(&self) -> gtk4::Widget {
        find_named(&self.scope, "layouts.gallery").expect("the page has a gallery")
    }

    /// The cycle rows in order. Each row holds its grip, thumbnail, name, and optional status.
    fn cards(&self) -> Vec<gtk4::Widget> {
        support::widgets_under(&self.board())
            .into_iter()
            .filter(|widget| widget.has_css_class("tessera-cycle-row"))
            .collect()
    }

    /// The text of every label of `widget`, in tree order.
    fn labels(widget: &gtk4::Widget) -> Vec<gtk4::Label> {
        let mut labels = Vec::new();
        collect_labels(widget, &mut labels);
        labels
    }

    /// The name on each cycle row, in order: the first text it shows.
    fn card_titles(&self) -> Vec<String> {
        self.cards()
            .iter()
            .map(|card| {
                Self::labels(card)
                    .into_iter()
                    .find(|label| support::is_shown(label.upcast_ref()) && !label.text().is_empty())
                    .expect("the cycle row has a layout title")
                    .text()
                    .to_string()
            })
            .collect()
    }

    /// The cycle rows that say their layout is in use, and show it.
    fn cards_in_use(&self) -> Vec<usize> {
        let prefix = en_with("ui-layouts-in-use-in", &[("areas", "")]);
        self.cards()
            .iter()
            .enumerate()
            .filter(|(_, card)| {
                Self::labels(card).iter().any(|label| {
                    label.text().starts_with(&prefix) && support::is_shown(label.upcast_ref())
                })
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Selects the card at `index` as a click does.
    fn select(&self, index: usize) {
        support::press_card(&self.cards()[index]);
        settle();
    }

    /// The detail card of the layout the preview shows. The gallery may sit in a scroller,
    /// so the card is the first `tessera-detail` on the way up, not the gallery's parent.
    fn shown_card(&self) -> gtk4::Widget {
        detail_card(&self.board())
    }

    /// The name of the layout the preview shows.
    fn preview_title(&self) -> String {
        let sample = en("ui-layouts-sample-windows");
        Self::labels(&self.shown_card())
            .into_iter()
            .find(|label| {
                support::is_shown(label.upcast_ref())
                    && label.text() != sample
                    && !label.text().is_empty()
                    && !label.text().chars().all(|c| c.is_ascii_digit())
                    && !std::iter::successors(Some(label.clone().upcast::<gtk4::Widget>()), |w| {
                        w.parent()
                    })
                    .any(|w| w.is::<gtk4::SpinButton>() || w.is::<gtk4::Button>())
            })
            .expect("the detail card has a layout title")
            .text()
            .to_string()
    }

    /// The button that puts the shown layout in use: "Use on {area}". The card of the layout in
    /// use has none.
    fn use_button(&self) -> Option<gtk4::Button> {
        let prefix = en_with("ui-layouts-use-in", &[("place", "")]);
        support::find_by(&self.shown_card(), |button: &gtk4::Button| {
            button
                .label()
                .is_some_and(|label| label.starts_with(&prefix))
        })
    }

    /// The Move menu and the remove button on the detail card for the cycle row at `index`.
    fn card_controls(&self, index: usize) -> (gtk4::MenuButton, gtk4::Button) {
        self.select(index);
        let card = self.shown_card();
        let menu = find_widget(&card, &|widget| widget.is::<gtk4::MenuButton>())
            .and_downcast()
            .expect("the card has its Move menu");
        (
            menu,
            support::button_labelled(&card, &en("ui-integration-confirm-remove")),
        )
    }
}

/// The detail card beside `gallery`: walk up until a `tessera-detail` card is in scope.
fn detail_card(gallery: &gtk4::Widget) -> gtk4::Widget {
    let mut at = Some(gallery.clone());
    while let Some(widget) = at {
        if let Some(card) = support::cards(&widget)
            .into_iter()
            .find(|card| card.has_css_class("tessera-detail"))
        {
            return card;
        }
        at = widget.parent();
    }
    panic!("the detail card is shown");
}

/// The window of `look` with the model the page starts from, over a session that confirms what
/// the page asks for: the layout in use and the cycle follow the changes the way the
/// application's store makes them, so the page shows what the session now holds.
fn open_page(
    look: &dyn tessera_ui_gtk_toolkit::preferences::GtkLook,
    id: &str,
    card: Option<LayoutCard>,
    edit: impl Fn(&mut PreferencesModel),
) -> OpenPreferences {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &crate::support::en_localizer(),
    );
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    edit(&mut model);
    if let Some(card) = &card {
        model = card.model();
    }
    let opened_with = model.clone();
    let session = Rc::new(RefCell::new(model));
    let held = Rc::clone(&session);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let services = tessera_ui_gtk_toolkit::PreferencesServices::new(
        Rc::new({
            let session = Rc::clone(&session);
            move || session.borrow().clone()
        }),
        Rc::new({
            let changes = Rc::clone(&changes);
            move |change| {
                if let Some(card) = &card {
                    *session.borrow_mut() = card.apply(&change);
                    changes.borrow_mut().push(change);
                    return Ok(());
                }
                // With a layout per monitor the page names the monitor it shows.
                let asked = match &change {
                    PreferencesChange::OnOutput { change, .. } => change,
                    other => other,
                };
                match asked {
                    PreferencesChange::SelectLayout(layout) => {
                        session.borrow_mut().selected_layout = *layout;
                    }
                    PreferencesChange::SetMainPaneCount(count) => {
                        session.borrow_mut().main_pane_count = *count;
                    }
                    PreferencesChange::SetMainPaneRatio(ratio) => {
                        session.borrow_mut().main_pane_ratio_percent = *ratio;
                    }
                    PreferencesChange::SetWindowResizeStep(step) => {
                        session.borrow_mut().layouts.window_resize_step = *step;
                    }
                    PreferencesChange::SetLayoutCycle(cycle) => {
                        session.borrow_mut().layouts.active_cycle.clone_from(cycle);
                    }
                    _ => {}
                }
                changes.borrow_mut().push(change);
                Ok(())
            }
        }),
    );
    let (app, window) = open_with_services(id, look, &services);
    OpenPreferences {
        app,
        window,
        changes,
        model: opened_with,
        session: held,
    }
}

fn each_page(
    body: impl Fn(&Page) + Send + std::panic::UnwindSafe + std::panic::RefUnwindSafe + 'static,
) {
    each_page_with(|_| {}, body);
}

/// [`each_page`] for a model `tweak` has changed.
fn each_page_with(
    tweak: impl Fn(&mut PreferencesModel)
    + Send
    + std::panic::UnwindSafe
    + std::panic::RefUnwindSafe
    + 'static,
    body: impl Fn(&Page) + Send + std::panic::UnwindSafe + std::panic::RefUnwindSafe + 'static,
) {
    each_session(false, tweak, move |page, _| body(page));
}

fn each_session(
    persisted: bool,
    tweak: impl Fn(&mut PreferencesModel)
    + Send
    + std::panic::UnwindSafe
    + std::panic::RefUnwindSafe
    + 'static,
    body: impl Fn(&Page, Option<&LayoutCard>)
    + Send
    + std::panic::UnwindSafe
    + std::panic::RefUnwindSafe
    + 'static,
) {
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        let tweak = Rc::new(tweak);
        for (style, look) in looks() {
            let tweak = Rc::clone(&tweak);
            let card = persisted.then(|| LayoutCard::open(tessera_ui::Platform::Linux));
            let open = open_page(
                look.as_ref(),
                &format!("layouts_page.{style}"),
                card.clone(),
                move |model| {
                    model.layouts.active_cycle = crate::common::default_layout_cycle().to_vec();
                    model.selected_layout = LayoutId::Wide;
                    // No areas: one row of the table, "every workspace".
                    model.per_workspace_layouts = false;
                    tweak(model);
                },
            );
            let scope = show_section(&open.window, SectionId::Layouts, style);
            let page = Page {
                window: open.window.clone(),
                scope,
                emitted: Rc::clone(&open.changes),
                _open: open,
                style,
            };
            body(&page, card.as_ref());
            page.window.destroy();
        }
    });
}

/// The choice that adds a layout: the widget and its options. Its first option is the prompt
/// "+ Add layout…" the choice rests on, in a drop-down or a combo row alike.
fn add_choice(root: &gtk4::Widget) -> Option<(gtk4::Widget, Vec<String>)> {
    let prompt = en("ui-layouts-add-row");
    support::widgets_under(root).into_iter().find_map(|widget| {
        widget.find_property("model")?;
        let model = widget.property::<Option<gtk4::gio::ListModel>>("model")?;
        let options: Vec<String> = (0..model.n_items())
            .filter_map(|at| model.item(at).and_downcast::<gtk4::StringObject>())
            .map(|item| item.string().to_string())
            .collect();
        (options.first() == Some(&prompt)).then_some((widget, options))
    })
}
/// The button that adds a layout to the cycle, at the bottom of the gallery.
fn add_button(root: &gtk4::Widget) -> Option<gtk4::Widget> {
    let expected = en("ui-layouts-add-layout");
    support::find_by(root, |button: &gtk4::Button| {
        button.label().as_deref() == Some(expected.as_str())
            || support::find_by(button.upcast_ref(), |label: &gtk4::Label| {
                label.text() == expected
            })
            .is_some()
    })
    .map(|button| button.upcast())
}

fn two_areas_on_two_monitors(model: &mut PreferencesModel) {
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = ["A", "B"]
        .into_iter()
        .enumerate()
        .map(
            |(workspace, name)| tessera_ui::preferences::WorkspaceLayoutRow {
                workspace: workspace as u32,
                name: name.to_owned(),
                layout: LayoutId::Tall,
            },
        )
        .collect();
    model.arrangement = tessera_ui::preferences::ArrangementChoice::IndependentPerOutput;
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
}

/// The first layout of the list that is not `not`, and its position in the list.
fn another_layout(not: LayoutId) -> (u32, LayoutId) {
    tessera_ui::preferences::LAYOUT_ENTRIES
        .iter()
        .enumerate()
        .find(|(_, entry)| entry.id != not)
        .map(|(index, entry)| (index as u32, entry.id))
        .expect("more than one layout")
}

/// Chooses the `index`-th option of the table cell: a `DropDown` in the plain look, an
/// `AdwComboRow` in libadwaita; both answer to `selected`.
fn choose(page: &Page, anchor: &str, index: u32) {
    let cell = find_named(&page.scope, anchor).expect("the table cell");
    cell.set_property("selected", index);
    settle();
}

mod cards;
mod cycle;
mod detail;
mod main_area_card;
mod main_pane_slider;
mod preview;
pub(crate) mod preview_thumbnail;
mod where_to_use;
