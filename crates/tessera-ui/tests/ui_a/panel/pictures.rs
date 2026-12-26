// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture on a layout card is the one of the layout list in Preferences.
use super::{Localizer, PreferencesModel, panel};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::CycleState;
use tessera_ui::preferences::pages::{
    layouts::{self, Refusals},
    previews::picture_plan_settled,
};
use tessera_ui::toolkit::component::{PreviewFrame, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

fn previews(node: &TreeNode, found: &mut Vec<PreviewFrame>) {
    found.extend(node.preview);
    for child in &node.children {
        previews(child, found);
    }
}

#[test]
fn each_card_has_the_shapes_of_the_layout_list_in_preferences() {
    let l = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&l);
    model.layouts.active_cycle = LayoutId::ALL.to_vec();
    let page = layouts::page(
        &NodeId::root(Surface::Preferences).child("content"),
        &CycleState::new(&model, &l),
        &model,
        &Refusals::default(),
        Vec::new(),
    );
    let mut shown = Vec::new();
    previews(&page, &mut shown);
    let width = f64::from(model.drawn.layouts.row_thumbnail_width);

    let mut guide = panel("en");
    guide.bands.retain(|band| !band.cards.is_empty());
    let card = guide.bands[0].cards[0].clone();
    guide.bands.truncate(1);
    for layout in LayoutId::ALL {
        let mut card = card.clone();
        card.commands = vec![format!("select-{}-layout", layout.key())];
        guide.bands[0].cards = vec![card];
        let scene = guide.scene(&[]);
        let pictures: Vec<_> = scene.cells.iter().filter(|c| c.picture.is_some()).collect();
        let [cell] = pictures[..] else {
            panic!("{layout:?}: one picture, found {}", pictures.len());
        };
        let listed = shown
            .iter()
            .find(|frame| frame.layout == Some(layout) && frame.cap_width == Some(width))
            .unwrap_or_else(|| panic!("{layout:?} is not in the list"));
        let size = (f64::from(cell.width), f64::from(cell.height));
        let wanted = picture_plan_settled(listed, &model.drawn, size.0, size.1);
        assert!(wanted.as_ref().is_some_and(|plan| !plan.windows.is_empty()));
        assert_eq!(cell.plan(), wanted.as_ref(), "{layout:?}");

        let ground = scene.cells.iter().find(|c| c.radius == 12).unwrap();
        let (left, right) = (
            cell.x - ground.x,
            ground.x + ground.width - cell.x - cell.width,
        );
        assert!(
            left > 0 && (left - right).abs() <= 1,
            "{layout:?}: {left}, {right}"
        );
        assert_eq!((cell.text.as_str(), cell.name.as_str()), ("", ""));
    }
}
