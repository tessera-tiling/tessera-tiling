// SPDX-License-Identifier: GPL-3.0-or-later
//! The check of what a reader hears on a recorder: it takes the words of the core and refuses a
//! library that leaves the keys out or keeps old ones.

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::realize::{Placement, resolve_tree};
use tessera_ui_test_support::conformance::{assert_recorders_are_read, recorders};
use tessera_ui_test_support::expect_refusal;

use super::behavior::Kinds;

/// The words `reader_text` gives for each recorder of `tree`.
fn read(tree: &Tree) -> Vec<(String, String)> {
    resolve_tree(
        tree,
        &DrawnValues::DEFAULT,
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
    )
    .expect("the page resolves")
    .iter()
    .filter(|node| node.kind == NodeKind::ShortcutRecorder)
    .map(|node| {
        let read = node.reader_text(false);
        (read.name, read.description.unwrap_or_default())
    })
    .collect()
}

#[rstest]
fn the_words_of_the_core_are_taken(
    #[values(Platform::Linux, Platform::MacOs, Platform::Windows)] platform: Platform,
) {
    assert_recorders_are_read::<Kinds>(platform, |_, tree| read(tree));
}

#[test]
fn a_recorder_read_as_its_command_only_is_refused() {
    let words = Localizer::with_locale("en");
    expect_refusal("with \"<Control><Alt>u\"", || {
        assert_recorders_are_read::<Kinds>(Platform::Linux, |_, tree| {
            let commands = recorders(tree).map(|node| {
                let command = node.subject.as_ref().expect("a recorder names its command");
                command.resolve(&words)
            });
            read(tree)
                .into_iter()
                .zip(commands)
                .map(|((name, _), command)| (name, command))
                .collect()
        });
    });
}

#[test]
fn a_recorder_that_keeps_old_keys_is_refused() {
    let mut first = None;
    expect_refusal("with \"\"", || {
        assert_recorders_are_read::<Kinds>(Platform::Linux, |_, tree| {
            first.get_or_insert_with(|| read(tree)).clone()
        });
    });
}
