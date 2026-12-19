// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the layout cycle draw what the core declares: every row's picture is the box the
//! core gives a row thumbnail (`row_thumbnail_width` wide, the preview aspect high), the same for
//! every layout and for the selected row, and no row shows its place as a number column (the
//! grip and the row's accessible name carry the order).

use std::panic::{AssertUnwindSafe, catch_unwind};

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::previews::thumbnail_preview;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// One cycle row as a provider drew it, read back from the native widgets.
#[derive(Clone, Debug)]
pub struct RealizedCycleRow {
    /// The width and height of the row's picture, in logical pixels.
    pub picture: [f64; 2],
    /// Every text the row shows, in order.
    pub shown: Vec<String>,
}

/// The largest difference from the core's box a native layout may round to.
const TOLERANCE: f64 = 0.5;

/// Panics unless `rows`, the cycle rows of the Layouts page a provider opened on `model`, draw
/// the picture box the core declares and no number column; then checks that a picture of
/// another size and a row that shows its place both fail.
pub fn assert_cycle_rows_conform(model: &PreferencesModel, rows: &[RealizedCycleRow]) {
    cycle_rows_match(model, rows);

    let mut wider = rows.to_vec();
    wider[0].picture[0] += 4.0;
    assert!(
        catch_unwind(AssertUnwindSafe(|| cycle_rows_match(model, &wider))).is_err(),
        "the cycle row check accepted a picture of another size"
    );
    let mut numbered = rows.to_vec();
    numbered[0].shown.insert(0, "1".to_owned());
    assert!(
        catch_unwind(AssertUnwindSafe(|| cycle_rows_match(model, &numbered))).is_err(),
        "the cycle row check accepted a number column"
    );
}

fn cycle_rows_match(model: &PreferencesModel, rows: &[RealizedCycleRow]) {
    assert!(rows.len() > 1, "the page shows the cycle rows: {rows:?}");
    let width = f64::from(model.drawn.layouts.row_thumbnail_width);
    let aspect = thumbnail_preview(
        &NodeId::root(Surface::Preferences),
        "row",
        LayoutId::Tall,
        &model.drawn,
        width,
    )
    .preview
    .expect("a thumbnail is a preview")
    .aspect;
    let expected = [width, width * aspect];
    for (place, row) in rows.iter().enumerate() {
        assert!(
            row.picture
                .iter()
                .zip(expected)
                .all(|(drawn, core)| (drawn - core).abs() <= TOLERANCE),
            "row {place} draws its picture {:?}, the core declares {expected:?}",
            row.picture
        );
        assert!(
            !row.shown
                .iter()
                .any(|text| text.trim() == (place + 1).to_string()),
            "row {place} shows its place as a number: {:?}",
            row.shown
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> PreferencesModel {
        PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"))
    }

    fn rows(model: &PreferencesModel) -> Vec<RealizedCycleRow> {
        let width = f64::from(model.drawn.layouts.row_thumbnail_width);
        let aspect = thumbnail_preview(
            &NodeId::root(Surface::Preferences),
            "row",
            LayoutId::Wide,
            &model.drawn,
            width,
        )
        .preview
        .expect("a preview")
        .aspect;
        ["Tall", "Wide"]
            .into_iter()
            .map(|name| RealizedCycleRow {
                picture: [width, width * aspect],
                shown: vec![name.to_owned()],
            })
            .collect()
    }

    #[test]
    fn rows_of_the_core_box_without_a_number_conform() {
        let model = model();
        assert_cycle_rows_conform(&model, &rows(&model));
    }

    #[test]
    #[should_panic(expected = "draws its picture")]
    fn a_picture_capped_wider_fails() {
        let model = model();
        let mut rows = rows(&model);
        rows[1].picture[1] += 10.0;
        cycle_rows_match(&model, &rows);
    }

    #[test]
    #[should_panic(expected = "shows its place as a number")]
    fn a_number_column_fails() {
        let model = model();
        let mut rows = rows(&model);
        rows[1].shown.insert(0, "2".to_owned());
        cycle_rows_match(&model, &rows);
    }
}
