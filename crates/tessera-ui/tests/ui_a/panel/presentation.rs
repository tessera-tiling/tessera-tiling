// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Localizer, Panel, PreferencesModel, panel};

#[test]
fn sessions_without_workspace_moves_show_only_monitors_even_with_rows() {
    let l = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&l);
    model.general.workspace_assignments_unsupported = Some("unavailable".into());
    let guide = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    assert_eq!(guide.heads[2], "Monitors");
    let commands: Vec<_> = guide
        .bands
        .iter()
        .flat_map(|b| &b.columns[2])
        .flat_map(|item| &item.commands)
        .collect();
    assert!(commands.iter().any(|id| id.as_str() == "focus-screen-cw"));
    assert!(!commands.iter().any(|id| id.starts_with("throw-space-")));
}

#[test]
fn modifiers_start_accented_and_only_the_other_band_dims() {
    let mut guide = panel("en");
    let idle = guide.scene(&[]);
    guide.held = guide.bands[0].chord;
    let lit = guide.scene(&[]);
    let modifiers: Vec<_> = idle
        .cells
        .iter()
        .zip(&lit.cells)
        .filter(|(c, _)| c.x == 18 && c.radius == 8)
        .collect();
    let (first, down) = modifiers[0];
    assert_eq!((first.fill, first.ink), (Some(guide.accent), guide.ink));
    assert_eq!((down.fill, down.ink), (Some(guide.ink), guide.accent));
    let second = guide.bands[1].columns.iter().flatten().next().unwrap();
    let index = idle
        .cells
        .iter()
        .position(|c| c.name == second.accessible)
        .unwrap();
    assert_eq!(lit.cells[index].ink, [99, 99, 102]);
    assert_eq!(lit, panel("en").scene(&guide.bands[0].modifiers));
    let press = idle
        .cells
        .iter()
        .find(|c| c.x >= 174 && c.y > 50 && c.radius == 8)
        .unwrap();
    assert_eq!(press.fill, Some([66, 66, 72]));
}

#[test]
fn cards_span_the_columns_and_stack_the_mark_under_the_name() {
    let guide = panel("en");
    let scene = guide.scene(&[]);
    let cards: Vec<_> = scene.cells.iter().filter(|c| c.radius == 12).collect();
    assert_eq!(cards[0].x, 174);
    let last = cards.last().unwrap();
    assert_eq!(last.x + last.width, scene.width - 24);
    let active = guide
        .bands
        .iter()
        .flat_map(|b| &b.cards)
        .find(|c| c.active)
        .unwrap();
    let index = scene
        .cells
        .iter()
        .position(|c| c.name == active.accessible)
        .unwrap();
    let (cap, name, mark) = (
        &scene.cells[index - 1],
        &scene.cells[index],
        &scene.cells[index + 1],
    );
    assert_eq!(cap.y + cap.height / 2, name.y + name.height / 2);
    assert_eq!(mark.text, guide.active);
    assert_eq!((mark.x, mark.y), (name.x, name.y + name.height));
    assert!(mark.y + mark.height < cards[0].y + cards[0].height);
}

#[test]
fn secondary_tiles_take_a_quarter_tint_from_the_accent() {
    let mut guide = panel("en");
    guide.accent = [249, 149, 154];
    let scene = guide.scene(&[]);
    assert!(
        scene
            .cells
            .iter()
            .any(|c| c.radius == 4 && c.fill == Some([97, 73, 78]))
    );
}

#[test]
fn edit_action_has_room_for_button_chrome_and_descenders() {
    let scene = panel("en").scene(&[]);
    let edit = scene.cells.iter().find(|c| c.edit).unwrap();
    let esc = scene.cells.iter().find(|c| c.text == "Esc").unwrap();
    assert_eq!(edit.height, 36);
    assert_eq!(edit.y + edit.height / 2, esc.y + esc.height / 2);
}
