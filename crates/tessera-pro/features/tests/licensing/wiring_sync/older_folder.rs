// SPDX-License-Identifier: Elastic-2.0
//! A synced folder that a program changed, not the user: a backup that is older than a script, a
//! folder that is filled file by file, and several files that change at once.
use super::*;
use tessera_app_test_support::assert_eq;

const THREE: [&str; 3] = ["layouts/a.js", "layouts/b.js", "layouts/c.js"];

/// The laptop and the desk with three scripts; the first one had the text `a1` before.
fn three_scripts(folder: &Path) -> (Machine, Machine) {
    let (mut desk, mut laptop) = pair(folder);
    for (name, text) in THREE.iter().zip(["a1", "b", "c1"]) {
        laptop.write(name, text);
    }
    rounds(&mut [&mut laptop, &mut desk]);
    laptop.write(THREE[0], "a2");
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(
        texts(&desk),
        ["a2", "b", "c1"].map(|text| Some(text.into()))
    );
    (desk, laptop)
}

fn texts(machine: &Machine) -> [Option<String>; 3] {
    THREE.map(|name| machine.text(name))
}

fn asked(machine: &Machine) -> Vec<String> {
    let listed = machine.conflicts();
    let keys = listed.as_array().unwrap().iter();
    keys.map(|conflict| conflict["key"].as_str().unwrap().to_owned())
        .collect()
}

/// Puts a folder with `files` in the place of the scripts folder.
fn replace_folder(machine: &Machine, files: &[(&str, &str)]) {
    let folder = machine.file("layouts");
    std::fs::rename(&folder, machine.file("away")).unwrap();
    for (name, text) in files {
        machine.write(name, text);
    }
    std::fs::remove_dir_all(machine.file("away")).unwrap();
}

/// The backup does not have the second script and has the older text of the first one. The script
/// comes back, and the user chooses the text.
#[rstest::rstest]
fn an_older_scripts_folder_replaces_and_removes_nothing(
    #[values(false, true)] desk_answers: bool,
    #[values(false, true)] older_wins: bool,
    #[values(false, true)] restarted: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = three_scripts(dir.path());
    replace_folder(&laptop, &[(THREE[0], "a1"), (THREE[2], "c1")]);
    if restarted {
        restart(&mut laptop);
    }
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(
        texts(&desk),
        ["a2", "b", "c1"].map(|text| Some(text.into()))
    );
    assert_eq!(
        texts(&laptop),
        ["a1", "b", "c1"].map(|text| Some(text.into()))
    );
    assert_eq!([asked(&desk), asked(&laptop)], [[THREE[0]], [THREE[0]]]);
    let folder = laptop.file("layouts").display().to_string();
    assert_eq!(laptop.restored(), [folder], "the page says what came back");

    let answers = if desk_answers { &mut desk } else { &mut laptop };
    super::losses::resolve(answers, THREE[0], older_wins == desk_answers);
    rounds(&mut [&mut laptop, &mut desk]);
    let text = if older_wins { "a1" } else { "a2" };
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(THREE[0]).as_deref(), Some(text));
        assert_eq!(asked(machine), [""; 0]);
    }
}

/// The new folder has one script when a poll comes in between: the others come back at once, and
/// the program that fills it writes the same texts later.
#[rstest::rstest]
fn an_older_scripts_folder_filled_file_by_file_asks_nothing(#[values(false, true)] polled: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = three_scripts(dir.path());
    replace_folder(&laptop, &[(THREE[0], "a2")]);
    restart(&mut laptop);
    laptop.after(60);
    if polled {
        desk.after(60);
    }
    laptop.write(THREE[1], "b");
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(
            texts(machine),
            ["a2", "b", "c1"].map(|text| Some(text.into()))
        );
        assert_eq!(asked(machine), [""; 0]);
    }

    // The folder is a known one again: a script that the user deletes is deleted.
    std::fs::remove_file(laptop.file(THREE[1])).unwrap();
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(desk.text(THREE[1]), None);
    assert_eq!([asked(&desk), asked(&laptop)], [[""; 0], [""; 0]]);
}

/// Two of three scripts are gone from the same folder: each one is asked about.
#[rstest::rstest]
fn several_files_that_are_gone_at_once_are_asked_about(
    #[values(false, true)] desk_answers: bool,
    #[values(false, true)] keep: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = three_scripts(dir.path());
    for name in &THREE[1..] {
        std::fs::remove_file(laptop.file(name)).unwrap();
    }
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(
        texts(&desk),
        ["a2", "b", "c1"].map(|text| Some(text.into()))
    );
    assert_eq!(texts(&laptop), [Some("a2".into()), None, None]);
    assert_eq!([asked(&desk), asked(&laptop)], [&THREE[1..], &THREE[1..]]);

    for name in &THREE[1..] {
        let answers = if desk_answers { &mut desk } else { &mut laptop };
        super::losses::resolve(answers, name, keep != desk_answers);
    }
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(
            THREE.map(|name| machine.text(name).is_some()),
            [true, keep, keep]
        );
        assert_eq!(asked(machine), [""; 0]);
    }
}

/// They come back with the same text: nothing is left to ask. With an older text the desk keeps
/// its own, also when it did not see that the file was gone.
#[rstest::rstest]
fn several_files_that_come_back_later_lose_no_text(
    #[values("a1", "a2")] text: &str,
    #[values(false, true)] seen: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = three_scripts(dir.path());
    for name in &THREE[..2] {
        std::fs::remove_file(laptop.file(name)).unwrap();
    }
    laptop.after(60);
    if seen {
        rounds(&mut [&mut desk, &mut laptop]);
    }
    laptop.write(THREE[0], text);
    laptop.write(THREE[1], "b");
    laptop.after(60);
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(
        texts(&desk),
        ["a2", "b", "c1"].map(|text| Some(text.into()))
    );
    assert_eq!(laptop.text(THREE[0]).as_deref(), Some(text));
    let left: &[&str] = if text == "a1" { &THREE[..1] } else { &[] };
    assert_eq!([asked(&desk), asked(&laptop)], [left, left]);
}

/// One script with an older text is an undo of the user. Two of them, or one and a script that is
/// gone, are asked about.
#[rstest::rstest]
#[case::one(&[(0, Some("a1"))], &[])]
#[case::two(&[(0, Some("a1")), (2, Some("c0"))], &[0, 2])]
#[case::one_and_a_script_that_is_gone(&[(0, Some("a1")), (1, None)], &[0, 1])]
fn several_files_with_an_older_text_are_asked_about(
    #[case] changes: &[(usize, Option<&str>)],
    #[case] asks: &[usize],
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = three_scripts(dir.path());
    // The desk changes a script too: the laptop remembers a text that came from there.
    for text in ["c0", "c1"] {
        desk.write(THREE[2], text);
        rounds(&mut [&mut desk, &mut laptop]);
    }
    for (at, text) in changes {
        match text {
            Some(text) => laptop.write(THREE[*at], text),
            None => std::fs::remove_file(laptop.file(THREE[*at])).unwrap(),
        }
    }
    rounds(&mut [&mut laptop, &mut desk]);
    let first = if asks.is_empty() { "a1" } else { "a2" };
    assert_eq!(
        texts(&desk),
        [first, "b", "c1"].map(|text| Some(text.into()))
    );
    let asks: Vec<_> = asks.iter().map(|at| THREE[*at]).collect();
    assert_eq!([asked(&desk), asked(&laptop)], [asks.clone(), asks]);
}
