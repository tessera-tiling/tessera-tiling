// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

use tessera_app::platform::{ConfigMigration, migrate_config_dir};

use super::tempdir;

fn write(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

#[test]
fn the_legacy_folder_moves_whole_and_deletes_nothing_the_new_one_has() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&legacy.join("tessera.yml"), "layouts: [tall]");
    write(&legacy.join("layouts/a.js"), "// a");
    write(&legacy.join("instance.lock"), "7");
    write(&native.join("instance.lock"), "42");
    write(&native.join("layouts/a.js"), "// native a");
    write(&native.join("layouts/a.js.before-move"), "// older");
    write(&native.join("layouts/only-here.js"), "// only here");

    let moved = migrate_config_dir(&legacy, &native).unwrap();
    assert_eq!(
        moved,
        ConfigMigration::Moved(vec![
            native.join("instance.lock"),
            native.join("layouts"),
            native.join("tessera.yml"),
        ])
    );
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "layouts: [tall]"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/a.js")).unwrap(),
        "// a"
    );
    for (kept, text) in [
        ("layouts/only-here.js", "// only here"),
        ("layouts/a.js.before-move", "// older"),
        ("layouts/a.js.before-move-2", "// native a"),
        ("instance.lock", "7"),
        ("instance.lock.before-move", "42"),
    ] {
        assert_eq!(
            std::fs::read_to_string(native.join(kept)).unwrap_or_default(),
            text,
            "{kept}"
        );
    }
    assert!(!legacy.exists(), "the emptied legacy folder is removed");

    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::NotNeeded
    );
}

#[test]
fn a_configuration_in_both_folders_keeps_the_native_one_and_touches_nothing() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&legacy.join("tessera.yml"), "old");
    write(&legacy.join("layouts/a.js"), "// a");
    write(&native.join("tessera.yml"), "new");
    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::KeptNative
    );
    assert_eq!(
        std::fs::read_to_string(legacy.join("tessera.yml")).unwrap(),
        "old"
    );
    assert!(legacy.join("layouts/a.js").exists());
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "new"
    );
    assert!(!native.join("layouts").exists());
}

/// The commit point: the configuration file goes after every other entry, whatever the
/// order the folder lists them in.
#[test]
fn the_configuration_file_moves_last() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    for name in ["a.txt", "z.txt", "tessera.yml"] {
        write(&legacy.join(name), name);
    }
    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(vec![
            native.join("a.txt"),
            native.join("z.txt"),
            native.join("tessera.yml"),
        ])
    );
}

/// A run that stopped before the configuration file moved is finished by the next one.
#[test]
fn an_interrupted_run_resumes() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&legacy.join("tessera.yml"), "kept");
    write(&legacy.join("layouts/a.js"), "// a");
    write(&native.join("a.txt"), "moved before the stop");

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "kept"
    );
    assert!(native.join("layouts/a.js").exists());
    assert!(
        native.join("a.txt").exists(),
        "what the stopped run moved stays"
    );
}

#[test]
fn without_a_legacy_file_nothing_is_created() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::NotNeeded
    );
    assert!(!native.exists());
}

/// A dotfiles setup links the file with a relative target: the link keeps pointing at it.
#[cfg(unix)]
#[test]
fn a_relative_link_still_reaches_its_target_after_the_move() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&root.path().join("old/dotfiles/tessera.yml"), "linked");
    std::fs::create_dir_all(&legacy).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera.yml", legacy.join("tessera.yml")).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "linked"
    );
    assert!(native.join("tessera.yml").is_symlink());
}

/// A link to a sibling that moves too is renamed as it is: it keeps naming that sibling.
#[cfg(unix)]
#[test]
fn a_relative_link_into_a_moved_sibling_is_renamed_untouched() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&legacy.join("layouts/a.js"), "// a");
    write(&legacy.join("tessera.yml"), "x");
    std::os::unix::fs::symlink("layouts/a.js", legacy.join("current.js")).unwrap();

    migrate_config_dir(&legacy, &native).unwrap();
    assert_eq!(
        std::fs::read_link(native.join("current.js")).unwrap(),
        Path::new("layouts/a.js")
    );
    assert_eq!(
        std::fs::read_to_string(native.join("current.js")).unwrap(),
        "// a"
    );
}

/// A dangling link in the new folder is still "there": the native configuration wins.
#[cfg(unix)]
#[test]
fn a_dangling_native_configuration_link_counts_as_present() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&legacy.join("tessera.yml"), "old");
    std::fs::create_dir_all(&native).unwrap();
    std::os::unix::fs::symlink("missing.yml", native.join("tessera.yml")).unwrap();

    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::KeptNative
    );
    assert!(legacy.join("tessera.yml").exists());
}

/// A relative link below the top level that leaves the legacy folder is re-created too.
#[cfg(unix)]
#[test]
fn a_relative_link_in_a_subfolder_that_leaves_the_folder_still_resolves() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&root.path().join("old/dotfiles/spiral.js"), "// spiral");
    write(&legacy.join("tessera.yml"), "x");
    write(&legacy.join("layouts/a.js"), "// a");
    std::os::unix::fs::symlink("../../dotfiles/spiral.js", legacy.join("layouts/spiral.js"))
        .unwrap();
    std::os::unix::fs::symlink("a.js", legacy.join("layouts/inside.js")).unwrap();

    migrate_config_dir(&legacy, &native).unwrap();
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/spiral.js")).unwrap(),
        "// spiral"
    );
    assert_eq!(
        std::fs::read_link(native.join("layouts/inside.js")).unwrap(),
        Path::new("a.js"),
        "a link that stays inside the folder is not touched"
    );
}

/// `~/.config/tessera` linked into a dotfiles repository: the repository is never
/// modified, the link stays, and the native folder reaches the same files.
#[cfg(unix)]
#[test]
fn a_legacy_folder_that_is_a_link_is_never_emptied() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/tessera");
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&dotfiles.join("tessera.yml"), "dotfiles");
    write(&dotfiles.join("layouts/a.js"), "// a");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera", &legacy).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(dotfiles.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert!(dotfiles.join("layouts/a.js").is_file());
    assert!(legacy.is_symlink(), "the link stays");
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::NotNeeded,
        "the same file reached twice is not a duplicate"
    );
}

/// `~/.config` itself linked into a dotfiles repository: the legacy folder is a real
/// folder inside that repository, and it must stay there with its files.
#[cfg(unix)]
#[test]
fn a_legacy_folder_behind_a_linked_ancestor_is_never_emptied() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/config/tessera");
    let (legacy, native) = (
        root.path().join("home/.config/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&dotfiles.join("tessera.yml"), "dotfiles");
    write(&dotfiles.join("layouts/a.js"), "// a");
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    std::os::unix::fs::symlink("../dotfiles/config", root.path().join("home/.config")).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(dotfiles.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert!(dotfiles.join("layouts/a.js").is_file());
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/a.js")).unwrap(),
        "// a"
    );
}

/// A file or folder the user keeps under the name the re-linking would stage at is not
/// touched, and does not stop the move.
#[cfg(unix)]
#[test]
fn the_staging_name_of_a_relink_never_replaces_a_user_entry() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&root.path().join("old/dotfiles/spiral.js"), "// spiral");
    write(&root.path().join("old/dotfiles/dark.js"), "// dark");
    write(&legacy.join("tessera.yml"), "x");
    write(&legacy.join("layouts/.spiral.js.relink"), "mine");
    write(&legacy.join("layouts/.dark.js.relink/keep.txt"), "mine too");
    std::os::unix::fs::symlink("../../dotfiles/spiral.js", legacy.join("layouts/spiral.js"))
        .unwrap();
    std::os::unix::fs::symlink("../../dotfiles/dark.js", legacy.join("layouts/dark.js")).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/.spiral.js.relink")).unwrap(),
        "mine"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/.dark.js.relink/keep.txt")).unwrap(),
        "mine too"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/spiral.js")).unwrap(),
        "// spiral"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/dark.js")).unwrap(),
        "// dark"
    );
}

/// A hand-made compatibility link: the legacy entry already names the native one. The
/// native entry is the user's data; the migration must not delete what the link reaches.
#[cfg(unix)]
#[test]
fn a_legacy_link_into_the_native_entry_never_deletes_it() {
    for relative in [false, true] {
        let root = tempdir();
        let (legacy, native) = (
            root.path().join("old/tessera"),
            root.path().join("new/Tessera"),
        );
        write(&native.join("layouts/a.js"), "// a");
        write(&native.join("instance.lock"), "7");
        write(&legacy.join("tessera.yml"), "config");
        let target = if relative {
            PathBuf::from("../../new/Tessera/layouts")
        } else {
            native.join("layouts")
        };
        std::os::unix::fs::symlink(&target, legacy.join("layouts")).unwrap();

        assert!(matches!(
            migrate_config_dir(&legacy, &native).unwrap(),
            ConfigMigration::Moved(_)
        ));
        let layouts = native.join("layouts");
        assert!(
            !layouts.is_symlink(),
            "relative={relative}: the real folder stays a folder"
        );
        assert_eq!(
            std::fs::read_to_string(layouts.join("a.js")).unwrap(),
            "// a",
            "relative={relative}"
        );
        assert_eq!(
            std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
            "config",
            "relative={relative}"
        );
    }
}

/// The same layout behind a linked legacy folder (the dotfiles mode): the entry is
/// neither deleted nor replaced by a link to itself.
#[cfg(unix)]
#[test]
fn a_link_into_the_native_entry_inside_a_linked_legacy_folder_never_deletes_it() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/tessera");
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&native.join("layouts/a.js"), "// a");
    write(&dotfiles.join("tessera.yml"), "config");
    std::os::unix::fs::symlink(native.join("layouts"), dotfiles.join("layouts")).unwrap();
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera", &legacy).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert!(!native.join("layouts").is_symlink());
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "config"
    );
}

/// A legacy folder holding a link into the native entry of its name, or a link to the
/// native folder itself, would replace that entry and leave the link naming a deleted file
/// or itself: the move stops with an error and deletes nothing.
#[cfg(unix)]
#[test]
fn a_legacy_entry_holding_a_link_into_the_native_entry_never_deletes_it() {
    for case in ["link-in-a-folder", "folder-link-to-the-native-folder"] {
        let root = tempdir();
        let (legacy, native) = (
            root.path().join("old/tessera"),
            root.path().join("new/Tessera"),
        );
        write(&native.join("layouts/work.yml"), "copy");
        write(&legacy.join("tessera.yml"), "config");
        if case == "link-in-a-folder" {
            std::fs::create_dir_all(legacy.join("layouts")).unwrap();
            std::os::unix::fs::symlink(
                native.join("layouts/work.yml"),
                legacy.join("layouts/work.yml"),
            )
            .unwrap();
        } else {
            std::os::unix::fs::symlink(&native, legacy.join("layouts")).unwrap();
        }

        let error = migrate_config_dir(&legacy, &native).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{case}");
        assert_eq!(
            std::fs::read_to_string(native.join("layouts/work.yml")).unwrap(),
            "copy",
            "{case}: the native file stays"
        );
        assert!(legacy.join("layouts").exists(), "{case}: nothing is lost");
        assert!(legacy.join("tessera.yml").exists(), "{case}");
    }
}

/// A link in one legacy entry into a native entry that another legacy entry replaces
/// would dangle once that entry is gone: the move stops before it removes anything.
#[cfg(unix)]
#[test]
fn a_link_in_a_sibling_entry_into_a_replaced_native_entry_never_deletes_it() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    write(&native.join("layouts/work.yml"), "native layout");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("layouts/other.yml"), "other");
    std::os::unix::fs::symlink(native.join("layouts/work.yml"), legacy.join("active.yml")).unwrap();

    let error = migrate_config_dir(&legacy, &native).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/work.yml")).unwrap(),
        "native layout"
    );
    assert!(legacy.join("active.yml").is_symlink(), "nothing is moved");
    assert!(legacy.join("layouts/other.yml").exists());
    assert!(!native.join("tessera.yml").exists());
}

/// The folder a legacy link names is searched too: a link inside it into the replaced
/// native entry would be left pointing at itself.
#[cfg(unix)]
#[test]
fn a_link_inside_the_folder_a_legacy_link_names_never_deletes_the_native_entry() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let dot = root.path().join("dot/layouts");
    write(&native.join("layouts/work.yml"), "native layout");
    write(&legacy.join("tessera.yml"), "config");
    std::fs::create_dir_all(&dot).unwrap();
    std::os::unix::fs::symlink(native.join("layouts/work.yml"), dot.join("work.yml")).unwrap();
    std::os::unix::fs::symlink(&dot, legacy.join("layouts")).unwrap();

    let error = migrate_config_dir(&legacy, &native).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/work.yml")).unwrap(),
        "native layout"
    );
    assert!(legacy.join("layouts").is_symlink());
}

/// A legacy link that reaches a replaced native entry through an intermediate link, and
/// ends elsewhere, would dangle once that entry is gone: the move stops before it removes
/// anything.
#[cfg(unix)]
#[test]
fn a_link_through_a_link_inside_a_replaced_native_entry_never_deletes_it() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let outside = root.path().join("outside.yml");
    write(&outside, "OUT");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("layouts/other.yml"), "other");
    std::fs::create_dir_all(native.join("layouts")).unwrap();
    std::os::unix::fs::symlink(&outside, native.join("layouts/hop")).unwrap();
    std::os::unix::fs::symlink(native.join("layouts/hop"), legacy.join("active.yml")).unwrap();

    let error = migrate_config_dir(&legacy, &native).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(native.join("layouts/hop").is_symlink(), "the hop stays");
    assert_eq!(
        std::fs::read_to_string(legacy.join("active.yml")).unwrap(),
        "OUT"
    );
    assert!(!native.join("tessera.yml").exists());
}

/// A native entry that is itself a link is replaced by removing the link: a legacy link
/// that goes through it would dangle.
#[cfg(unix)]
#[test]
fn a_link_through_a_replaced_native_entry_that_is_a_link_never_dangles() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let dot = root.path().join("dot/layouts");
    write(&dot.join("work.yml"), "DOT");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("layouts/other.yml"), "other");
    std::fs::create_dir_all(&native).unwrap();
    std::os::unix::fs::symlink(&dot, native.join("layouts")).unwrap();
    std::os::unix::fs::symlink(native.join("layouts/work.yml"), legacy.join("active.yml")).unwrap();

    let error = migrate_config_dir(&legacy, &native).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(native.join("layouts").is_symlink(), "the native link stays");
    assert_eq!(
        std::fs::read_to_string(legacy.join("active.yml")).unwrap(),
        "DOT"
    );
    assert!(!native.join("tessera.yml").exists());
}

/// A folder behind a legacy folder link that cannot be read is not the legacy folder's
/// problem: the search skips it and the move goes on.
#[cfg(unix)]
#[test]
fn an_unreadable_folder_behind_a_legacy_folder_link_does_not_stop_the_move() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let pics = root.path().join("pics");
    let locked = pics.join("locked");
    write(&native.join("instance.lock"), "42");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("instance.lock"), "7");
    std::fs::create_dir_all(&locked).unwrap();
    std::os::unix::fs::symlink(&pics, legacy.join("wallpapers")).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

    let moved = migrate_config_dir(&legacy, &native);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(moved.unwrap(), ConfigMigration::Moved(_)));
    assert_eq!(
        std::fs::read_to_string(native.join("instance.lock")).unwrap(),
        "7"
    );
    assert!(native.join("wallpapers").is_symlink());
}

/// An absolute link that names a file in the legacy folder through another link to a
/// folder inside it (not through the legacy folder's own name) still names the moved file.
#[cfg(unix)]
#[test]
fn a_link_into_the_legacy_folder_through_an_alias_of_a_subfolder_is_remapped() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let alias = root.path().join("alias-layouts");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("layouts/work.yml"), "work");
    std::os::unix::fs::symlink(legacy.join("layouts"), &alias).unwrap();
    std::os::unix::fs::symlink(alias.join("work.yml"), legacy.join("active.yml")).unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("active.yml")).unwrap(),
        "work"
    );
}

/// `..` after a link component goes to the parent of what the link names, as the kernel
/// resolves it, not to the parent of the link.
#[cfg(unix)]
#[test]
fn dot_dot_after_a_link_component_resolves_like_the_kernel() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let elsewhere = root.path().join("elsewhere");
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("work.yml"), "legacy");
    write(&elsewhere.join("work.yml"), "outside");
    std::fs::create_dir_all(elsewhere.join("deep")).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("deep"), legacy.join("linkdir")).unwrap();
    std::os::unix::fs::symlink(
        legacy.join("linkdir/../work.yml"),
        legacy.join("active.yml"),
    )
    .unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("active.yml")).unwrap(),
        "outside"
    );
}

/// An absolute link into the legacy folder that goes through a legacy entry linking out
/// of it (a dotfiles setup) still names the moved path, not the file behind the entry.
#[cfg(unix)]
#[test]
fn a_link_into_the_legacy_folder_through_an_entry_that_links_out_is_remapped() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("old/tessera"),
        root.path().join("new/Tessera"),
    );
    let dotfiles = root.path().join("dotfiles/profiles");
    write(&dotfiles.join("work.yml"), "work");
    write(&legacy.join("tessera.yml"), "config");
    std::os::unix::fs::symlink(&dotfiles, legacy.join("zprofiles")).unwrap();
    std::os::unix::fs::symlink(legacy.join("zprofiles/work.yml"), legacy.join("active.yml"))
        .unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert!(!legacy.exists(), "the emptied folder is removed");
    assert_eq!(
        std::fs::read_to_string(native.join("active.yml")).unwrap(),
        "work",
        "the link still reaches the file"
    );
    assert!(native.join("zprofiles").is_symlink());
}

/// A link that names a file inside the legacy folder, absolutely or by leaving the folder
/// and coming back, must name the moved file: the legacy folder is removed afterwards.
#[cfg(unix)]
#[test]
fn a_link_into_the_legacy_folder_names_the_moved_file() {
    for target in [
        "absolute",
        "relative-out-and-back",
        "absolute-in-a-subfolder",
    ] {
        let root = tempdir();
        let (legacy, native) = (
            root.path().join("old/tessera"),
            root.path().join("new/Tessera"),
        );
        write(&legacy.join("profiles/mac.yml"), "mac");
        let (link, name) = match target {
            "absolute" => (
                legacy.join("profiles/mac.yml"),
                PathBuf::from("tessera.yml"),
            ),
            "relative-out-and-back" => (
                PathBuf::from("../tessera/profiles/mac.yml"),
                PathBuf::from("tessera.yml"),
            ),
            _ => {
                write(&legacy.join("tessera.yml"), "x");
                (
                    legacy.join("profiles/mac.yml"),
                    PathBuf::from("layouts/current.yml"),
                )
            }
        };
        std::fs::create_dir_all(legacy.join(&name).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&link, legacy.join(&name)).unwrap();

        assert!(matches!(
            migrate_config_dir(&legacy, &native).unwrap(),
            ConfigMigration::Moved(_)
        ));
        assert!(!legacy.exists(), "{target}: the emptied folder is removed");
        assert_eq!(
            std::fs::read_to_string(native.join(&name)).unwrap(),
            "mac",
            "{target}: the link still reaches its file"
        );
    }
}

/// A relative link whose target does not exist yet is resolved without walking `..`
/// through the legacy folder, which no longer exists after the move.
#[cfg(unix)]
#[test]
fn a_link_to_a_missing_target_survives_the_removal_of_the_legacy_folder() {
    let root = tempdir();
    let (legacy, native) = (
        root.path().join("home/.config/tessera"),
        root.path().join("new/Tessera"),
    );
    std::fs::create_dir_all(&legacy).unwrap();
    std::os::unix::fs::symlink(
        "../../dotfiles/tessera/tessera.yml",
        legacy.join("tessera.yml"),
    )
    .unwrap();

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert!(!legacy.exists());
    write(
        &root.path().join("home/dotfiles/tessera/tessera.yml"),
        "later",
    );
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "later",
        "the link reaches the file once it exists"
    );
}

/// A second volume next to the temporary folder, detached when dropped. macOS attaches a
/// small disk image; elsewhere `/dev/shm` is a separate tmpfs.
#[cfg(unix)]
struct SecondVolume {
    root: PathBuf,
    #[cfg(target_os = "macos")]
    image: PathBuf,
    #[cfg(not(target_os = "macos"))]
    _dir: tempfile::TempDir,
}

#[cfg(unix)]
impl SecondVolume {
    #[cfg(target_os = "macos")]
    fn attach(scratch: &Path) -> Self {
        let (image, root) = (scratch.join("volume.dmg"), scratch.join("volume"));
        std::fs::create_dir_all(&root).unwrap();
        let run = |args: &[&str]| {
            let output = std::process::Command::new("hdiutil")
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "hdiutil {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run(&[
            "create",
            "-size",
            "4m",
            "-fs",
            "APFS",
            "-volname",
            "TesseraTest",
            image.to_str().unwrap(),
        ]);
        run(&[
            "attach",
            "-nobrowse",
            "-mountpoint",
            root.to_str().unwrap(),
            image.to_str().unwrap(),
        ]);
        Self { root, image }
    }

    #[cfg(not(target_os = "macos"))]
    fn attach(_scratch: &Path) -> Self {
        let dir = tempfile::tempdir_in("/dev/shm").unwrap();
        Self {
            root: dir.path().to_path_buf(),
            _dir: dir,
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for SecondVolume {
    fn drop(&mut self) {
        let _ = std::process::Command::new("hdiutil")
            .args(["detach", "-force", self.root.to_str().unwrap()])
            .output();
        let _ = std::fs::remove_file(&self.image);
    }
}

/// The legacy folder and the native one on different volumes: a rename would fail, so the
/// entries are linked and the legacy folder is left whole, as in a dotfiles setup. A
/// native entry of the same name is not deleted before a move that cannot succeed.
#[cfg(unix)]
#[test]
fn folders_on_different_volumes_are_linked_not_renamed() {
    use std::os::unix::fs::MetadataExt;
    let root = tempdir();
    let volume = SecondVolume::attach(root.path());
    let (legacy, native) = (root.path().join("old/tessera"), volume.root.join("Tessera"));
    write(&legacy.join("tessera.yml"), "config");
    write(&legacy.join("layouts/a.js"), "// a");
    write(&native.join("layouts/stale.js"), "// stale");
    assert_ne!(
        std::fs::metadata(&legacy).unwrap().dev(),
        std::fs::metadata(&native).unwrap().dev(),
        "the test needs two volumes"
    );

    assert!(matches!(
        migrate_config_dir(&legacy, &native).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(native.join("tessera.yml")).unwrap(),
        "config"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        std::fs::read_to_string(native.join("layouts/stale.js")).unwrap_or_default(),
        "// stale",
        "a file only in the native folder stays"
    );
    assert!(
        legacy.join("layouts/a.js").is_file(),
        "the legacy folder stays whole"
    );
}

/// Two processes starting together: neither loses a file and neither fails.
#[test]
fn two_racing_migrations_lose_nothing_and_both_succeed() {
    for round in 0..300 {
        let root = tempdir();
        let (legacy, native) = (
            root.path().join("old/tessera"),
            root.path().join("new/Tessera"),
        );
        write(&legacy.join("tessera.yml"), "config");
        write(&legacy.join("layouts/a.js"), "// a");
        write(&legacy.join("instance.lock"), "7");
        write(&native.join("layouts/stale.js"), "// stale");
        write(&native.join("instance.lock"), "42");

        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let runs: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        migrate_config_dir(&legacy, &native)
                    })
                })
                .collect();
            for run in runs {
                run.join()
                    .unwrap()
                    .unwrap_or_else(|e| panic!("round {round}: {e}"));
            }
        });
        for (file, text) in [
            ("tessera.yml", "config"),
            ("layouts/a.js", "// a"),
            ("instance.lock", "7"),
            ("layouts/stale.js", "// stale"),
            ("instance.lock.before-move", "42"),
        ] {
            assert_eq!(
                std::fs::read_to_string(native.join(file)).unwrap_or_default(),
                text,
                "round {round}: {file}"
            );
        }
    }
}
