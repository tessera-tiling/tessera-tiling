// SPDX-License-Identifier: GPL-3.0-or-later
mod availability;
mod outcome;
mod page_rules;
mod text;

use super::rows::initial_of;
use crate::preferences::OpenWindowRow;

fn row_named(name: &str) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app: "app.tessera.Test".to_owned(),
        app_name: Some(name.to_owned()),
        instance: String::new(),
        title: None,
        size: None,
        placement: None,
        workspace: None,
    }
}

/// The letter the thumbnail draws is the first letter of the name the user knows the
/// application by, upper-cased — an accented one keeps its accent (`éclair` → `É`).
#[test]
fn the_initial_is_the_upper_cased_first_letter_of_the_known_name() {
    assert_eq!(initial_of(&row_named("firefox")), "F");
    assert_eq!(initial_of(&row_named("éclair")), "É");
}
