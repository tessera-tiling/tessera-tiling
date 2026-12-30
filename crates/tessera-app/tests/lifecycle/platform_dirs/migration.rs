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

/// The configuration file is the commit point: it goes after the layouts. An entry both
/// folders have stays in both, and the current one is the one used.
#[test]
fn only_the_configuration_and_the_layouts_move_and_nothing_is_replaced() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&former.join("tessera.yml"), "layouts: [tall]");
    write(&former.join("layouts/a.js"), "// former a");
    write(&former.join("layouts/b.js"), "// b");
    write(&former.join("instance.lock"), "7");
    write(&current.join("layouts/a.js"), "// current a");

    assert_eq!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(vec![current.join("layouts"), current.join("tessera.yml")])
    );
    for (file, text) in [
        (current.join("tessera.yml"), "layouts: [tall]"),
        (current.join("layouts/a.js"), "// current a"),
        (current.join("layouts/b.js"), "// b"),
        (former.join("layouts/a.js"), "// former a"),
        (former.join("instance.lock"), "7"),
    ] {
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "{file:?}");
    }
    assert!(!current.join("instance.lock").exists());
}

#[test]
fn a_configuration_in_both_folders_keeps_the_current_one_and_touches_nothing() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&former.join("tessera.yml"), "old");
    write(&former.join("layouts/a.js"), "// a");
    write(&current.join("tessera.yml"), "new");
    assert_eq!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::KeptCurrent
    );
    assert_eq!(
        std::fs::read_to_string(former.join("tessera.yml")).unwrap(),
        "old"
    );
    assert!(former.join("layouts/a.js").exists());
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "new"
    );
    assert!(!current.join("layouts").exists());
}

/// A run that stopped before the configuration file moved is finished by the next one.
#[test]
fn an_interrupted_run_resumes() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&former.join("tessera.yml"), "kept");
    write(&former.join("layouts/a.js"), "// a");
    write(&current.join("layouts/b.js"), "moved before the stop");

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "kept"
    );
    assert!(current.join("layouts/a.js").exists());
    assert!(
        current.join("layouts/b.js").exists(),
        "what the stopped run moved stays"
    );
}

#[test]
fn without_a_former_file_nothing_is_created() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    assert_eq!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::NotNeeded
    );
    assert!(!current.exists());
}

/// A dotfiles setup links the file with a relative target: the link keeps pointing at it.
#[cfg(unix)]
#[test]
fn a_relative_link_still_reaches_its_target_after_the_move() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&root.path().join("old/dotfiles/tessera.yml"), "linked");
    std::fs::create_dir_all(&former).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera.yml", former.join("tessera.yml")).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "linked"
    );
    assert!(current.join("tessera.yml").is_symlink());
}

/// The current folder already has a configuration file that is a link.
#[cfg(unix)]
mod linked_current_configuration {
    use super::*;

    /// It is not a linked migration when only layouts move.
    #[test]
    fn an_existing_linked_configuration_does_not_label_a_layout_move_as_linked() {
        let root = tempdir();
        let (former, current) = (
            root.path().join("old/tessera"),
            root.path().join("new/tessera"),
        );
        let target = root.path().join("dotfiles/tessera.yml");
        write(&target, "existing");
        write(&former.join("layouts/a.js"), "move");
        std::fs::create_dir_all(&current).unwrap();
        std::os::unix::fs::symlink(&target, current.join("tessera.yml")).unwrap();

        assert_eq!(
            migrate_config_dir(&former, &current).unwrap(),
            ConfigMigration::Moved(vec![current.join("layouts")])
        );
    }

    /// A dangling link in the new folder is still "there": the current configuration wins.
    #[test]
    fn a_dangling_current_configuration_link_counts_as_present() {
        let root = tempdir();
        let (former, current) = (
            root.path().join("old/tessera"),
            root.path().join("new/tessera"),
        );
        write(&former.join("tessera.yml"), "old");
        std::fs::create_dir_all(&current).unwrap();
        std::os::unix::fs::symlink("missing.yml", current.join("tessera.yml")).unwrap();

        assert_eq!(
            migrate_config_dir(&former, &current).unwrap(),
            ConfigMigration::KeptCurrent
        );
        assert!(former.join("tessera.yml").exists());
    }
}

/// A relative link below the top level that leaves the former folder is re-created too.
#[cfg(unix)]
#[test]
fn a_relative_link_in_a_subfolder_that_leaves_the_folder_still_resolves() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&root.path().join("old/dotfiles/spiral.js"), "// spiral");
    write(&former.join("tessera.yml"), "x");
    write(&former.join("layouts/a.js"), "// a");
    std::os::unix::fs::symlink("../../dotfiles/spiral.js", former.join("layouts/spiral.js"))
        .unwrap();
    std::os::unix::fs::symlink("a.js", former.join("layouts/inside.js")).unwrap();

    migrate_config_dir(&former, &current).unwrap();
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/spiral.js")).unwrap(),
        "// spiral"
    );
    assert_eq!(
        std::fs::read_link(current.join("layouts/inside.js")).unwrap(),
        Path::new("a.js"),
        "a link that stays inside the folder is not touched"
    );
}

/// `~/.config/tessera` linked into a dotfiles repository: the repository is never
/// modified, the link stays, and the current folder reaches the same files.
#[cfg(unix)]
#[test]
fn a_former_folder_that_is_a_link_is_never_emptied() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/tessera");
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&dotfiles.join("tessera.yml"), "dotfiles");
    write(&dotfiles.join("layouts/a.js"), "// a");
    std::fs::create_dir_all(former.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera", &former).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert_eq!(
        std::fs::read_to_string(dotfiles.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert!(dotfiles.join("layouts/a.js").is_file());
    assert!(former.is_symlink(), "the link stays");
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::NotNeeded,
        "the same file reached twice is not a duplicate"
    );
}

/// `~/.config` itself linked into a dotfiles repository: the former folder is a real
/// folder inside that repository, and it must stay there with its files.
#[cfg(unix)]
#[test]
fn a_former_folder_behind_a_linked_ancestor_is_never_emptied() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/config/tessera");
    let (former, current) = (
        root.path().join("home/.config/tessera"),
        root.path().join("new/tessera"),
    );
    write(&dotfiles.join("tessera.yml"), "dotfiles");
    write(&dotfiles.join("layouts/a.js"), "// a");
    std::fs::create_dir_all(root.path().join("home")).unwrap();
    std::os::unix::fs::symlink("../dotfiles/config", root.path().join("home/.config")).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert_eq!(
        std::fs::read_to_string(dotfiles.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert!(dotfiles.join("layouts/a.js").is_file());
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "dotfiles"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/a.js")).unwrap(),
        "// a"
    );
}

/// A file or folder the user keeps under the name the re-linking would stage at is not
/// touched, and does not stop the move.
#[cfg(unix)]
#[test]
fn the_staging_name_of_a_relink_never_replaces_a_user_entry() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&root.path().join("old/dotfiles/spiral.js"), "// spiral");
    write(&root.path().join("old/dotfiles/dark.js"), "// dark");
    write(&former.join("tessera.yml"), "x");
    write(&former.join("layouts/.spiral.js.relink"), "mine");
    write(&former.join("layouts/.dark.js.relink/keep.txt"), "mine too");
    std::os::unix::fs::symlink("../../dotfiles/spiral.js", former.join("layouts/spiral.js"))
        .unwrap();
    std::os::unix::fs::symlink("../../dotfiles/dark.js", former.join("layouts/dark.js")).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/.spiral.js.relink")).unwrap(),
        "mine"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/.dark.js.relink/keep.txt")).unwrap(),
        "mine too"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/spiral.js")).unwrap(),
        "// spiral"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/dark.js")).unwrap(),
        "// dark"
    );
}

/// A hand-made compatibility link: the former entry already names the current one. The
/// current entry is the user's data; the migration must not delete what the link reaches.
#[cfg(unix)]
#[test]
fn a_former_link_into_the_current_entry_never_deletes_it() {
    for relative in [false, true] {
        let root = tempdir();
        let (former, current) = (
            root.path().join("old/tessera"),
            root.path().join("new/tessera"),
        );
        write(&current.join("layouts/a.js"), "// a");
        write(&current.join("instance.lock"), "7");
        write(&former.join("tessera.yml"), "config");
        let target = if relative {
            PathBuf::from("../../new/tessera/layouts")
        } else {
            current.join("layouts")
        };
        std::os::unix::fs::symlink(&target, former.join("layouts")).unwrap();

        assert!(matches!(
            migrate_config_dir(&former, &current).unwrap(),
            ConfigMigration::Moved(_)
        ));
        let layouts = current.join("layouts");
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
            std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
            "config",
            "relative={relative}"
        );
    }
}

/// The same layout behind a linked former folder (the dotfiles mode): the entry is
/// neither deleted nor replaced by a link to itself.
#[cfg(unix)]
#[test]
fn a_link_into_the_current_entry_inside_a_linked_former_folder_never_deletes_it() {
    let root = tempdir();
    let dotfiles = root.path().join("dotfiles/tessera");
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&current.join("layouts/a.js"), "// a");
    write(&dotfiles.join("tessera.yml"), "config");
    std::os::unix::fs::symlink(current.join("layouts"), dotfiles.join("layouts")).unwrap();
    std::fs::create_dir_all(former.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("../dotfiles/tessera", &former).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert!(!current.join("layouts").is_symlink());
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "config"
    );
}

/// An absolute link that names a file in the former folder through another link to a
/// folder inside it (not through the former folder's own name) still names the moved file.
#[cfg(unix)]
#[test]
fn a_link_into_the_former_folder_through_an_alias_of_a_subfolder_is_remapped() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    let alias = root.path().join("alias-layouts");
    write(&former.join("tessera.yml"), "config");
    write(&former.join("layouts/work.yml"), "work");
    std::os::unix::fs::symlink(former.join("layouts"), &alias).unwrap();
    std::os::unix::fs::symlink(alias.join("work.yml"), former.join("layouts/active.yml")).unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/active.yml")).unwrap(),
        "work"
    );
}

/// `..` after a link component goes to the parent of what the link names, as the kernel
/// resolves it, not to the parent of the link.
#[cfg(unix)]
#[test]
fn dot_dot_after_a_link_component_resolves_like_the_kernel() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    let elsewhere = root.path().join("elsewhere");
    write(&former.join("tessera.yml"), "config");
    write(&former.join("layouts/work.yml"), "former");
    write(&elsewhere.join("work.yml"), "outside");
    std::fs::create_dir_all(elsewhere.join("deep")).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("deep"), former.join("layouts/linkdir")).unwrap();
    std::os::unix::fs::symlink(
        former.join("layouts/linkdir/../work.yml"),
        former.join("layouts/active.yml"),
    )
    .unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/active.yml")).unwrap(),
        "outside"
    );
}

/// An absolute link into the former folder that goes through a former entry linking out
/// of it (a dotfiles setup) still names the moved path, not the file behind the entry.
#[cfg(unix)]
#[test]
fn a_link_into_the_former_folder_through_an_entry_that_links_out_is_remapped() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    let dotfiles = root.path().join("dotfiles/profiles");
    write(&dotfiles.join("work.yml"), "work");
    write(&former.join("tessera.yml"), "config");
    std::fs::create_dir_all(former.join("layouts")).unwrap();
    std::os::unix::fs::symlink(&dotfiles, former.join("layouts/zprofiles")).unwrap();
    std::os::unix::fs::symlink(
        former.join("layouts/zprofiles/work.yml"),
        former.join("layouts/active.yml"),
    )
    .unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Moved(_)
    ));
    assert!(!former.exists(), "the emptied folder is removed");
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/active.yml")).unwrap(),
        "work",
        "the link still reaches the file"
    );
    assert!(current.join("layouts/zprofiles").is_symlink());
}

/// A link that names a file inside the former folder, absolutely or by leaving the folder
/// and coming back, must name the moved file: the former folder is removed afterwards.
#[cfg(unix)]
#[test]
fn a_link_into_the_former_folder_names_the_moved_file() {
    for target in [
        "absolute",
        "relative-out-and-back",
        "absolute-in-a-subfolder",
    ] {
        let root = tempdir();
        let (former, current) = (
            root.path().join("old/tessera"),
            root.path().join("new/tessera"),
        );
        write(&former.join("layouts/mac.yml"), "mac");
        let (link, name) = match target {
            "absolute" => (former.join("layouts/mac.yml"), PathBuf::from("tessera.yml")),
            "relative-out-and-back" => (
                PathBuf::from("../tessera/layouts/mac.yml"),
                PathBuf::from("tessera.yml"),
            ),
            _ => {
                write(&former.join("tessera.yml"), "x");
                (
                    former.join("layouts/mac.yml"),
                    PathBuf::from("layouts/current.js"),
                )
            }
        };
        std::fs::create_dir_all(former.join(&name).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&link, former.join(&name)).unwrap();

        let result = migrate_config_dir(&former, &current).unwrap();
        match (target, result) {
            ("absolute" | "relative-out-and-back", ConfigMigration::Linked(_)) => {}
            ("absolute-in-a-subfolder", ConfigMigration::Moved(_)) => {}
            (target, result) => panic!("{target}: unexpected migration result {result:?}"),
        }
        assert!(!former.exists(), "{target}: the emptied folder is removed");
        assert_eq!(
            std::fs::read_to_string(current.join(&name)).unwrap(),
            "mac",
            "{target}: the link still reaches its file"
        );
    }
}

/// A relative link whose target does not exist yet is resolved without walking `..`
/// through the former folder, which no longer exists after the move.
#[cfg(unix)]
#[test]
fn a_link_to_a_missing_target_survives_the_removal_of_the_former_folder() {
    let root = tempdir();
    let (former, current) = (
        root.path().join("home/.config/tessera"),
        root.path().join("new/tessera"),
    );
    std::fs::create_dir_all(&former).unwrap();
    std::os::unix::fs::symlink(
        "../../dotfiles/tessera/tessera.yml",
        former.join("tessera.yml"),
    )
    .unwrap();

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert!(!former.exists());
    write(
        &root.path().join("home/dotfiles/tessera/tessera.yml"),
        "later",
    );
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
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

/// The former folder and the current one on different volumes: a rename would fail, so the
/// entries are linked and the former folder is left whole, as in a dotfiles setup. A
/// current entry of the same name is not deleted before a move that cannot succeed.
#[cfg(unix)]
#[test]
fn folders_on_different_volumes_are_linked_not_renamed() {
    use std::os::unix::fs::MetadataExt;
    let root = tempdir();
    let volume = SecondVolume::attach(root.path());
    let (former, current) = (root.path().join("old/tessera"), volume.root.join("Tessera"));
    write(&former.join("tessera.yml"), "config");
    write(&former.join("layouts/a.js"), "// a");
    write(&current.join("layouts/stale.js"), "// stale");
    assert_ne!(
        std::fs::metadata(&former).unwrap().dev(),
        std::fs::metadata(&current).unwrap().dev(),
        "the test needs two volumes"
    );

    assert!(matches!(
        migrate_config_dir(&former, &current).unwrap(),
        ConfigMigration::Linked(_)
    ));
    assert_eq!(
        std::fs::read_to_string(current.join("tessera.yml")).unwrap(),
        "config"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/a.js")).unwrap(),
        "// a"
    );
    assert_eq!(
        std::fs::read_to_string(current.join("layouts/stale.js")).unwrap_or_default(),
        "// stale",
        "a file only in the current folder stays"
    );
    assert!(
        former.join("layouts/a.js").is_file(),
        "the former folder stays whole"
    );
}

/// Two starts racing for each folder: neither loses a file and neither fails.
#[test]
fn two_racing_migrations_lose_nothing_and_both_succeed() {
    const WORKERS: usize = 10;
    const ROUNDS: usize = 300;

    std::thread::scope(|scope| {
        for worker in 0..WORKERS {
            scope.spawn(move || {
                for round in (worker..ROUNDS).step_by(WORKERS) {
                    check_racing_migrations(round);
                }
            });
        }
    });
}

fn check_racing_migrations(round: usize) {
    let root = tempdir();
    let (former, current) = (
        root.path().join("old/tessera"),
        root.path().join("new/tessera"),
    );
    write(&former.join("tessera.yml"), "config");
    write(&former.join("layouts/a.js"), "// a");
    write(&current.join("layouts/stale.js"), "// stale");

    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    migrate_config_dir(&former, &current)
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
        ("layouts/stale.js", "// stale"),
    ] {
        assert_eq!(
            std::fs::read_to_string(current.join(file)).unwrap_or_default(),
            text,
            "round {round}: {file}"
        );
    }
}
