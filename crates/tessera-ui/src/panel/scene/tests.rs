// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_badge_sets_the_space_above_and_below_the_shortcuts() {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = crate::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let base = panel.scene(&[]);
    let changed = panel.scene_with_badge(
        &[],
        None,
        Badge {
            side: BADGE.side + 12,
            space: BADGE.space + 3,
            ..BADGE
        },
    );
    let title_y = |scene: &Scene| {
        scene
            .cells
            .iter()
            .find(|c| c.text == panel.title)
            .unwrap()
            .y
    };
    let foot = |scene: &Scene| {
        let esc = scene.cells.iter().find(|c| c.text == "Esc").unwrap();
        scene.height - esc.y - esc.height
    };
    assert_eq!(title_y(&changed) - title_y(&base), 9);
    assert_eq!(foot(&changed) - foot(&base), 6);
}
