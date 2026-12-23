// SPDX-License-Identifier: GPL-3.0-or-later
//! A Preferences window can miss any number of intermediate session models.
use super::*;
use std::{cell::RefCell, rc::Rc};
use tessera_app::wiring::preferences_model;
use tessera_core::{WorkspaceId, layout::LayoutId};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    PreferencesChange as C, PreferencesModel, SessionTerms,
    pages::{driver::PreferencesPage, notices::state::NoticesState, rows::RowsError},
    window_controller::{PageOpener, WindowCommand, WindowController, WindowInput},
};
use tessera_ui::toolkit::id::{NodeId, Surface};

struct Pages(Rc<RefCell<PreferencesModel>>);

impl PageOpener for Pages {
    fn snapshot(&self) -> Option<PreferencesModel> {
        Some(self.0.borrow().clone())
    }

    fn open(&self, _: tessera_ui::SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
        unreachable!("undo stays on the same page")
    }

    fn set_localizer(&self, _: Rc<Localizer>) {}
}

fn delivered(f: &Fixture) -> PreferencesModel {
    let bytes = serde_json::to_vec(&preferences_model(&f.session)).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn inventory(s: &mut Snapshot, keys: &[&str], active: u32) {
    s.workspaces = (0..keys.len() as u32).map(WorkspaceId::new).collect();
    s.workspace_keys = keys.iter().map(ToString::to_string).collect();
    s.workspace = WorkspaceId::new(active);
    s.windows.clear();
    s.active_window = None;
}

fn undo_after_removal(removed: bool) {
    let mut first = snapshot();
    inventory(&mut first, &["a", "b", "c"], 1);
    let (mut f, clock) = live("layouts: [tall, wide, maximized]\n", first);
    let model = Rc::new(RefCell::new(delivered(&f)));
    let root = NodeId::root(Surface::Preferences).child("window");
    let mut window = WindowController::new(
        NoticesState::new(root.clone(), root.child("content"), true, false),
        SessionTerms::default(),
        Rc::new(Localizer::with_locale("en")),
    );
    window.handle(WindowInput::Open { page: None }, &mut vec![]);
    let mut window = window.with_pages(Box::new(Pages(model.clone())));
    for area in [1, 2] {
        change(&mut f, |s| inventory(s, &["a", "b", "c"], area));
        run(&mut f, &clock, 6);
        // Different inverses expose an accidental pop of the older step. The third workspace
        // would start with the layout of the second one, and its change would be none.
        let start = if area == 1 {
            LayoutId::Maximized
        } else {
            LayoutId::Tall
        };
        apply_change(&mut f.session, C::SelectLayout(start)).unwrap();
        *model.borrow_mut() = delivered(&f);
        assert_eq!(model.borrow().active_workspace, area);
        let edit = C::SelectLayout(LayoutId::Wide);
        if !removed || area == 1 {
            window.handle(WindowInput::Submit(edit.clone()), &mut vec![]);
        }
        apply_change(&mut f.session, edit.clone()).unwrap();
        *model.borrow_mut() = delivered(&f);
        if !removed || area == 1 {
            window.handle(WindowInput::ChangeAnswered(edit, Ok(())), &mut vec![]);
        }
    }
    let remaining = if removed { ["a", "c"] } else { ["b", "c"] };
    change(&mut f, |s| inventory(s, &remaining, 1));
    run(&mut f, &clock, 6);
    *model.borrow_mut() = delivered(&f);
    assert_eq!(model.borrow().active_workspace, 1);
    assert_eq!(model.borrow().selected_layout, LayoutId::Wide);
    let mut host = vec![];
    window.handle(WindowInput::Undo, &mut host);
    let writes: Vec<_> = host
        .into_iter()
        .filter_map(|command| match command {
            WindowCommand::Submit(c) => Some(c),
            _ => None,
        })
        .collect();
    if removed {
        assert!(writes.is_empty());
        assert!(!window.can_undo());
    } else {
        assert_eq!(writes, [C::SelectLayout(LayoutId::Tall)]);
        apply_change(&mut f.session, writes[0].clone()).unwrap();
        let rows = delivered(&f).workspace_layout_rows;
        assert_eq!(rows[0].layout, LayoutId::Wide);
        assert_eq!(rows[1].layout, LayoutId::Tall);
    }
}

#[test]
fn undo_follows_the_third_workspace_to_second_place() {
    undo_after_removal(false);
}

#[test]
fn identical_layout_on_the_replacement_is_untouched() {
    undo_after_removal(true);
}
