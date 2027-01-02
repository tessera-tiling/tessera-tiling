// SPDX-License-Identifier: GPL-3.0-or-later
//! The one-time move of the configuration from the former folder: `tessera.yml` and the custom
//! layouts, links included, under a lock, never emptying a folder behind a link.
//! See [`migrate_config_dir`].

use std::path::{Component, Path, PathBuf};

use crate::CONFIG_FILE;

/// What [`migrate_config_dir`] did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConfigMigration {
    /// The former folder has no configuration file: there is nothing to move.
    NotNeeded,
    /// Both folders have a configuration file: the current one is used and the former
    /// folder is left as it is, for the caller to report.
    KeptCurrent,
    /// These entries now live in the current folder.
    Moved(Vec<PathBuf>),
    /// The configuration file is linked in the current folder.
    Linked(Vec<PathBuf>),
}

/// Held in the current folder while a migration runs, so two processes starting together
/// take turns instead of moving the same entries at once. It stays: removing it would let
/// a waiting process lock a file nobody else sees.
const MIGRATION_LOCK: &str = ".migration.lock";

/// The custom layouts, beside the configuration file.
const LAYOUTS_FOLDER: &str = "layouts";

/// What Tessera keeps beside the configuration about the first start: the unanswered or "Not
/// now" answer, the first arrangement notice, and the sign of an earlier installation.
const RECORDS: [&str; 3] = [
    "welcome-pending",
    "first-arrangement-notice",
    "autostart-default",
];

/// The entries that move, the configuration file last.
fn entries() -> impl Iterator<Item = &'static str> {
    [LAYOUTS_FOLDER]
        .into_iter()
        .chain(RECORDS)
        .chain([CONFIG_FILE])
}

/// Whether the entry `rest`, a path below the former folder, is one that moves.
fn travels(rest: &Path) -> bool {
    entries().any(|name| rest.starts_with(name))
}

/// Moves what a person has in the `former` folder into `current`: the custom layouts, the first
/// start records ([`RECORDS`]) and `tessera.yml`. Every other entry of `former` (state, licence,
/// locks) stays where it is. Nothing in `current` is replaced: a folder both have is joined, and
/// an entry both have stays in both. With a configuration file in both folders nothing moves. The
/// configuration file moves last: its move is the commit point, so a run that stops half way
/// resumes on the next start. A link that names a file that does not move (a relative one that
/// leaves the folder, an absolute one) is re-created pointing at the same file, and one that
/// names a moved file points at the moved copy. A run takes an exclusive lock and checks again
/// under it.
///
/// A `former` behind a link, itself or any folder above it (a dotfiles setup), or on another
/// volume than `current` (a rename cannot cross it), is never emptied: the files stay, and each
/// moved entry is linked from `current` instead. The records are Tessera's own and always move:
/// their readers take only a file. A link anywhere on the path counts, system ones such as macOS
/// `/var` included: that only makes the move a set of links, which is safe.
pub fn migrate_config_dir(former: &Path, current: &Path) -> std::io::Result<ConfigMigration> {
    if let Some(settled) = settled(former, current)? {
        return Ok(settled);
    }
    std::fs::create_dir_all(current)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(current.join(MIGRATION_LOCK))?;
    lock.lock()?;
    // The lock is released when `lock` drops, after the folder is settled.
    if let Some(settled) = settled(former, current)? {
        return Ok(settled);
    }
    let linked = behind_a_link(former) || on_another_volume(former, current)?;
    let canonical = std::fs::canonicalize(former)?;
    let root = if linked {
        canonical.clone()
    } else {
        former.to_path_buf()
    };
    let moving = Moving {
        former: canonical,
        current,
    };
    let mut moved = Vec::new();
    for name in entries() {
        let (source, target) = (root.join(name), current.join(name));
        let kind = match std::fs::symlink_metadata(&source) {
            Ok(metadata) => metadata.file_type(),
            // A second process moved it first.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if RECORDS.contains(&name) {
            if !present(&target)? {
                rename_or_copy(&source, &target)?;
                moved.push(target);
            }
            continue;
        }
        if !linked && kind.is_dir() {
            moving.pin_links(&source, 1)?;
        } else if !linked && kind.is_symlink() && !reaches_into(&source, &target) {
            let link = std::fs::read_link(&source)?;
            if let Some(pointed) = moving.pointed(&root, 0, &link) {
                pin(&source, &pointed)?;
            }
        }
        if place(&source, &target, linked)? {
            moved.push(target);
        }
    }
    // Only an emptied folder goes; one that kept an entry stays.
    if !linked {
        let _ = std::fs::remove_dir(former);
    }
    let config = current.join(CONFIG_FILE);
    Ok(if moved.is_empty() {
        ConfigMigration::NotNeeded
    } else if moved.contains(&config) && config.is_symlink() {
        ConfigMigration::Linked(moved)
    } else {
        ConfigMigration::Moved(moved)
    })
}

/// Moves the former entry `source` to `target`, or links it from there when `linked`. A folder
/// both sides have is joined entry by entry; whatever else is at `target` stays. `true` when
/// something changed.
fn place(source: &Path, target: &Path, linked: bool) -> std::io::Result<bool> {
    let kind = source.symlink_metadata()?;
    // A former link into the current entry: the target is what it reaches.
    if kind.is_symlink() && reaches_into(source, target) {
        if linked {
            return Ok(false);
        }
        std::fs::remove_file(source)?;
        return Ok(true);
    }
    // An earlier run linked it already.
    if linked && same_file(source, target) {
        return Ok(false);
    }
    if kind.is_dir() && target.symlink_metadata().is_ok_and(|found| found.is_dir()) {
        let names = std::fs::read_dir(source)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<std::io::Result<Vec<_>>>()?;
        let mut changed = false;
        for name in names {
            changed |= place(&source.join(&name), &target.join(&name), linked)?;
        }
        if !linked {
            // One that kept an entry stays.
            let _ = std::fs::remove_dir(source);
        }
        return Ok(changed);
    }
    // What the current folder holds wins; the former one stays where it is.
    if present(target)? {
        return Ok(false);
    }
    if !linked {
        std::fs::rename(source, target)?;
    } else if let Err(error) = relink(source, target) {
        // Windows links only with a privilege: the file is copied there and stays behind.
        if !cfg!(windows) {
            return Err(error);
        }
        if source.is_dir() {
            std::fs::create_dir(target)?;
            return place(source, target, linked);
        }
        copy_in(source, target)?;
    }
    Ok(true)
}

/// Writes the content of `source` to `target`, whole or not at all, replacing nothing.
fn copy_in(source: &Path, target: &Path) -> std::io::Result<()> {
    let mut copy = tempfile::NamedTempFile::new_in(target.parent().unwrap_or(Path::new(".")))?;
    std::io::copy(&mut std::fs::File::open(source)?, &mut copy)?;
    copy.as_file().sync_all()?;
    copy.persist_noclobber(target)
        .map(drop)
        .map_err(|error| error.error)
}

/// Moves the record `source`, across volumes too. The copy keeps its bytes.
fn rename_or_copy(source: &Path, target: &Path) -> std::io::Result<()> {
    if std::fs::rename(source, target).is_ok() {
        return Ok(());
    }
    std::fs::copy(source, target)?;
    std::fs::remove_file(source)
}

/// Whether both paths reach the same file or folder.
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Whether `path` or any folder above it is a link.
fn behind_a_link(path: &Path) -> bool {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .ancestors()
        .any(|folder| {
            folder
                .symlink_metadata()
                .is_ok_and(|metadata| metadata.file_type().is_symlink())
        })
}

/// The outcome when there is nothing to move: the former folder holds nothing of the person, or
/// both folders have a configuration file. The same file reached through both is not a duplicate.
fn settled(former: &Path, current: &Path) -> std::io::Result<Option<ConfigMigration>> {
    let (old, new) = (former.join(CONFIG_FILE), current.join(CONFIG_FILE));
    if present(&old)? && present(&new)? {
        return Ok(Some(if same(&old, &new) {
            ConfigMigration::NotNeeded
        } else {
            ConfigMigration::KeptCurrent
        }));
    }
    for name in entries() {
        if present(&former.join(name))? {
            return Ok(None);
        }
    }
    Ok(Some(ConfigMigration::NotNeeded))
}

/// Whether both paths hold one thing: the same file, or a copy of it.
fn same(a: &Path, b: &Path) -> bool {
    same_file(a, b) || matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// Whether a custom layout stayed behind because the current folder has another of its name.
pub fn layout_kept_in_both(former: &Path, current: &Path) -> bool {
    let (former, current) = (former.join(LAYOUTS_FOLDER), current.join(LAYOUTS_FOLDER));
    std::fs::read_dir(&former).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let ours = current.join(entry.file_name());
            ours.is_file() && !same(&entry.path(), &ours)
        })
    })
}

/// Replaces the link at `path` by one naming `pointed`, an absolute path. The new link is
/// staged under a name nothing holds and renamed over the old one, so a stop never leaves
/// the name without a link and no entry of the user is replaced. A stop between the two
/// leaves the staged link: it names the same file, so the next run moves it as one more
/// link and loses nothing.
fn pin(path: &Path, pointed: &Path) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let staged = tempfile::Builder::new()
        .prefix(&format!(".{name}.relink."))
        .disable_cleanup(true)
        .make_in(dir, |staged| relink(pointed, staged))?
        .into_temp_path();
    staged.persist(path).map_err(|error| error.error)
}

/// A move of the former folder `former`, given by its canonical path, into `current`.
struct Moving<'a> {
    former: PathBuf,
    current: &'a Path,
}

impl Moving<'_> {
    /// What the link `link`, read from a folder `dir` that is `depth` folders below the
    /// folder that moves, must name once the former folder is gone; `None` when it keeps
    /// its meaning as it is (a relative link that stays inside the folder, an absolute one
    /// that names a file outside it).
    fn pointed(&self, dir: &Path, depth: i32, link: &Path) -> Option<PathBuf> {
        let leaves = !link.is_absolute() && escapes(depth, link);
        if !leaves && !link.is_absolute() {
            // It keeps its meaning only when what it names moves too.
            let named = fold(&std::fs::canonicalize(dir).ok()?.join(link));
            let rest = self.inside(&named)?;
            return (!travels(rest)).then(|| self.former.join(rest));
        }
        // A link into the former folder is judged on the text, through the real folder: the
        // chain behind an entry that links out of it (a dotfiles setup) must not hide that.
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let raw = real.join(link);
        let lexical = fold(&raw);
        let moved = |path: &Path| {
            self.inside(path).map(|rest| {
                if travels(rest) {
                    self.current.join(rest)
                } else {
                    self.former.join(rest)
                }
            })
        };
        if let Some(pointed) = moved(&lexical) {
            return Some(pointed);
        }
        // An alias of a folder below the former folder names no ancestor of the text.
        let resolved = std::fs::canonicalize(&lexical);
        if let Ok(resolved) = &resolved
            && let Some(pointed) = moved(resolved)
        {
            return Some(pointed);
        }
        // An absolute link outside the former folder keeps its text, unless the text goes
        // through it (`former/link/..`): that part is gone after the move.
        if !leaves && self.inside(&raw).is_none() {
            return None;
        }
        Some(resolved.unwrap_or(lexical))
    }

    /// The part of `lexical` below the former folder, whatever alias of it names the path
    /// (macOS `/var` for `/private/var`, a link to the folder).
    fn inside<'p>(&self, lexical: &'p Path) -> Option<&'p Path> {
        lexical.ancestors().find_map(|ancestor| {
            let named = ancestor == self.former
                || std::fs::canonicalize(ancestor).is_ok_and(|real| real == self.former);
            named.then(|| lexical.strip_prefix(ancestor).ok()).flatten()
        })
    }

    /// Re-creates, below `dir` (`depth` folders under the folder that moves), every link
    /// that [`Self::pointed`] says must change. A link to a folder is never followed.
    fn pin_links(&self, dir: &Path, depth: i32) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let (path, kind) = (entry.path(), entry.file_type()?);
            if kind.is_dir() {
                self.pin_links(&path, depth + 1)?;
            } else if kind.is_symlink() {
                let link = std::fs::read_link(&path)?;
                if let Some(pointed) = self.pointed(dir, depth, &link) {
                    pin(&path, &pointed)?;
                }
            }
        }
        Ok(())
    }
}

/// `path` without `.` and `..` components. A `..` goes to the parent of the real folder
/// before it when that folder is reached through a link, as the kernel does, and to the
/// parent on the text when that folder does not exist.
fn fold(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                folded = std::fs::canonicalize(&folded).unwrap_or(folded);
                folded.pop();
            }
            Component::CurDir => {}
            other => folded.push(other),
        }
    }
    folded
}

/// Whether the link `source` resolves to `target` or something inside it.
fn reaches_into(source: &Path, target: &Path) -> bool {
    matches!(
        (std::fs::canonicalize(source), std::fs::canonicalize(target)),
        (Ok(source), Ok(target)) if source.starts_with(&target)
    )
}

/// Whether the two folders sit on different volumes, where a rename fails.
#[cfg(unix)]
fn on_another_volume(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata(a)?.dev() != std::fs::metadata(b)?.dev())
}

#[cfg(not(unix))]
fn on_another_volume(former: &Path, current: &Path) -> std::io::Result<bool> {
    // No volume number in std: an empty file is renamed across to ask.
    let probe = tempfile::NamedTempFile::new_in(former)?.into_temp_path();
    let landed = current.join(probe.file_name().unwrap_or_default());
    match std::fs::rename(&probe, &landed) {
        Ok(()) => std::fs::remove_file(landed).map(|()| false),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => Ok(true),
        Err(error) => Err(error),
    }
}

/// A link whose relative target leaves the folder it sits in, `depth` folders below the
/// folder that moves.
fn escapes(depth: i32, link: &Path) -> bool {
    let mut depth = depth;
    for part in link.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return true;
        }
    }
    false
}

/// Whether anything is there, a dangling link included.
fn present(path: &Path) -> std::io::Result<bool> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        // Only absence is "not there": a folder that cannot be read may hold the settings.
        Err(error) if matches!(error.kind(), NotFound | NotADirectory) => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn relink(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(windows)]
fn relink(to: &Path, at: &Path) -> std::io::Result<()> {
    if to.is_dir() {
        std::os::windows::fs::symlink_dir(to, at)
    } else {
        std::os::windows::fs::symlink_file(to, at)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn a_former_folder_that_cannot_be_read_is_an_error_not_an_empty_one() {
        let temp = tempdir().unwrap();
        let (former, current) = (temp.path().join("former"), temp.path().join("current"));
        // A link to itself: the package build runs as root, which reads past any mode.
        relink(&former, &former).unwrap();
        let moved = migrate_config_dir(&former, &current);
        assert!(moved.is_err(), "{moved:?}");
    }

    #[test]
    fn a_copy_replaces_nothing_and_an_equal_one_is_not_a_second_configuration() {
        let temp = tempdir().unwrap();
        let (former, current) = (temp.path().join("former"), temp.path().join("current"));
        for folder in [&former, &current] {
            std::fs::create_dir_all(folder.join(LAYOUTS_FOLDER)).unwrap();
        }
        std::fs::write(former.join(CONFIG_FILE), "mine").unwrap();
        copy_in(&former.join(CONFIG_FILE), &current.join(CONFIG_FILE)).unwrap();
        assert_eq!(
            migrate_config_dir(&former, &current).unwrap(),
            ConfigMigration::NotNeeded
        );
        std::fs::write(current.join(CONFIG_FILE), "changed").unwrap();
        assert!(copy_in(&former.join(CONFIG_FILE), &current.join(CONFIG_FILE)).is_err());
        assert!(!layout_kept_in_both(&former, &current));
        std::fs::write(former.join(LAYOUTS_FOLDER).join("a.yml"), "1").unwrap();
        std::fs::write(current.join(LAYOUTS_FOLDER).join("a.yml"), "2").unwrap();
        assert!(layout_kept_in_both(&former, &current));
    }

    #[test]
    fn pin_replaces_only_the_link_and_leaves_no_staged_entry() {
        let temp = tempdir().unwrap();
        let old = temp.path().join("old");
        let target = temp.path().join("target");
        let link = temp.path().join("link");
        std::fs::write(&old, "old").unwrap();
        std::fs::write(&target, "target").unwrap();
        relink(&old, &link).unwrap();

        pin(&link, &target).unwrap();

        assert_eq!(std::fs::read_link(&link).unwrap(), target);
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "target");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 3);
    }

    #[test]
    fn pin_keeps_staged_link_when_rename_fails() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("directory");
        let target = temp.path().join("missing");
        std::fs::create_dir(&path).unwrap();

        assert!(pin(&path, &target).is_err());

        assert!(path.is_dir());
        let staged = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|entry| entry != &path)
            .unwrap();
        assert_eq!(std::fs::read_link(staged).unwrap(), target);
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 2);
    }
}
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    /// The administrative share names the same disk as another device: a rename out of it
    /// fails as across volumes.
    fn through_the_share(path: &Path) -> PathBuf {
        let text = path.to_str().unwrap();
        let (drive, rest) = text.split_once(':').unwrap();
        PathBuf::from(format!(r"\\localhost\{drive}${rest}"))
    }

    #[test]
    fn a_former_folder_on_another_volume_or_behind_a_junction_is_kept_and_read() {
        let temp = tempfile::tempdir().unwrap();
        for case in ["volume", "junction"] {
            let real = temp.path().join(case);
            std::fs::create_dir_all(real.join(LAYOUTS_FOLDER)).unwrap();
            std::fs::write(real.join(CONFIG_FILE), case).unwrap();
            std::fs::write(real.join(LAYOUTS_FOLDER).join("a.yml"), case).unwrap();
            let former = if case == "volume" {
                through_the_share(&real)
            } else {
                let junction = temp.path().join("junction-to-former");
                let made = std::process::Command::new("cmd")
                    .args(["/c", "mklink", "/J"])
                    .args([&junction, &real])
                    .output()
                    .unwrap();
                assert!(made.status.success(), "{made:?}");
                junction
            };
            let current = temp.path().join(format!("current-{case}"));
            std::fs::create_dir_all(&current).unwrap();
            if case == "volume" {
                assert!(on_another_volume(&former, &current).unwrap());
            }
            migrate_config_dir(&former, &current).unwrap();
            for file in [
                PathBuf::from(CONFIG_FILE),
                Path::new(LAYOUTS_FOLDER).join("a.yml"),
            ] {
                assert_eq!(std::fs::read_to_string(current.join(&file)).unwrap(), case);
                assert_eq!(std::fs::read_to_string(real.join(&file)).unwrap(), case);
            }
        }
    }

    #[test]
    fn a_copy_is_whole_and_replaces_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let (source, target) = (temp.path().join("source"), temp.path().join("target"));
        std::fs::write(&source, "mine").unwrap();
        copy_in(&source, &target).unwrap();
        std::fs::write(&source, "other").unwrap();
        assert!(copy_in(&source, &target).is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 2);
    }
}
