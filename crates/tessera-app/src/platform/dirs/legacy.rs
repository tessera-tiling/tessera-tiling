// SPDX-License-Identifier: GPL-3.0-or-later
//! Migration of the legacy configuration folder to the native one: moves the entries,
//! links included, under a lock, and never empties a folder behind a link.
//! See [`migrate_config_dir`].

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use crate::CONFIG_FILE;

/// What [`migrate_config_dir`] did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConfigMigration {
    /// The legacy folder has no configuration file: there is nothing to move.
    NotNeeded,
    /// Both folders have a configuration file: the native one stays and the legacy
    /// folder is left as it is, for the caller to report.
    KeptNative,
    /// These entries now live in the native folder.
    Moved(Vec<PathBuf>),
}

/// Held in the native folder while a migration runs, so two processes starting together
/// take turns instead of moving the same entries at once. It stays: removing it would let
/// a waiting process lock a file nobody else sees.
const MIGRATION_LOCK: &str = ".migration.lock";

/// Moves every entry of `legacy` into `native`, once: only while `legacy` has a
/// configuration file and `native` has none. Nothing in `native` is deleted: a folder both
/// have is joined, and any other entry both have stays under a backup name while the legacy
/// one takes its name ([`place`]). The configuration file moves last: its move
/// is the commit point, so a run that stops half way resumes on the next start. A link,
/// at any depth, that names a file outside the legacy folder (a relative one that leaves
/// it, or an absolute one) is re-created pointing at the same file, and one that names a
/// file inside it points at the moved copy; every other entry, a relative link that stays
/// inside the folder included, is renamed, so it keeps its meaning. A legacy entry that
/// is a link into the native entry of its name is dropped, never the native entry; one
/// that holds such a link below it (or is a link to the native folder itself), and any
/// legacy entry that holds a link into a native entry the move replaces, a link to a
/// folder searched too, is an `InvalidInput` error before anything moves, since
/// replacing the native entry would take away what the link names. A run takes an exclusive
/// lock and checks both preconditions again under it: of
/// two racing processes the second finds nothing to do.
///
/// A `legacy` behind a link, itself or any folder above it (a dotfiles setup: `~/.config`
/// or `~/.config/tessera` linked into a repository), or on another volume than `native`
/// (a rename cannot cross it), is never emptied: it stays, the files behind it stay, and
/// each of its entries is linked from `native` instead of moved. A link anywhere on the
/// path counts, system ones such as macOS `/var` included: that only makes the move a set
/// of links, which is safe, where a narrower rule would need the home folder to tell the
/// user's links from the system's.
pub fn migrate_config_dir(legacy: &Path, native: &Path) -> std::io::Result<ConfigMigration> {
    if let Some(settled) = settled(legacy, native) {
        return Ok(settled);
    }
    std::fs::create_dir_all(native)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(native.join(MIGRATION_LOCK))?;
    lock.lock()?;
    // The lock is released when `lock` drops, after the folder is settled.
    if let Some(settled) = settled(legacy, native) {
        return Ok(settled);
    }
    let linked = behind_a_link(legacy) || on_another_volume(legacy, native)?;
    let canonical = std::fs::canonicalize(legacy)?;
    let root = if linked {
        canonical.clone()
    } else {
        legacy.to_path_buf()
    };
    let moving = Moving {
        legacy: canonical,
        native,
    };
    let mut names = std::fs::read_dir(&root)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    names.retain(|name| name != CONFIG_FILE);
    names.push(CONFIG_FILE.into());
    check_replaced_links(&root, native, &names)?;
    let mut moved = Vec::new();
    for name in names {
        let (source, target) = (root.join(&name), native.join(&name));
        let kind = match std::fs::symlink_metadata(&source) {
            Ok(metadata) => metadata.file_type(),
            // A second process moved it first.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !linked && kind.is_dir() {
            moving.pin_links(&source, 1)?;
        } else if !linked && kind.is_symlink() && !reaches_into(&source, &target) {
            let link = std::fs::read_link(&source)?;
            if let Some(pointed) = moving.pointed(&root, 0, &link) {
                pin(&source, &pointed)?;
            }
        }
        place(&source, &target, linked)?;
        moved.push(target);
    }
    // Only an emptied folder goes; one that kept an entry stays.
    if !linked {
        let _ = std::fs::remove_dir(legacy);
    }
    Ok(ConfigMigration::Moved(moved))
}

/// Moves the legacy entry `source` to `target`, or links it from there when `linked`. A folder
/// both sides have is joined entry by entry; any other entry at `target` is set aside first.
fn place(source: &Path, target: &Path, linked: bool) -> std::io::Result<()> {
    let kind = source.symlink_metadata()?;
    // A legacy link into the native entry: the target is what it reaches.
    if kind.is_symlink() && reaches_into(source, target) {
        return if linked {
            Ok(())
        } else {
            std::fs::remove_file(source)
        };
    }
    // An earlier run that stopped linked it already.
    if linked && same_file(source, target) {
        return Ok(());
    }
    if kind.is_dir() && target.symlink_metadata().is_ok_and(|found| found.is_dir()) {
        let names = std::fs::read_dir(source)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<std::io::Result<Vec<_>>>()?;
        for name in names {
            place(&source.join(&name), &target.join(&name), linked)?;
        }
        return if linked {
            Ok(())
        } else {
            std::fs::remove_dir(source)
        };
    }
    // A stop after this leaves the legacy entry in place, and the next run moves it.
    if present(target) {
        set_aside(target)?;
    }
    if linked {
        relink(source, target)
    } else {
        std::fs::rename(source, target)
    }
}

/// Renames `path` to a backup name that nothing holds. The ending keeps a layout from being
/// loaded twice.
fn set_aside(path: &Path) -> std::io::Result<()> {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".before-move");
    let mut free = PathBuf::from(&backup);
    let mut turn = 2;
    while present(&free) {
        let mut next = backup.clone();
        next.push(format!("-{turn}"));
        free = next.into();
        turn += 1;
    }
    std::fs::rename(path, free)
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

/// The outcome when there is nothing to move: no legacy configuration, or one in `native`
/// already. The same file reached through both folders is not a duplicate.
fn settled(legacy: &Path, native: &Path) -> Option<ConfigMigration> {
    let old = legacy.join(CONFIG_FILE);
    if !present(&old) {
        return Some(ConfigMigration::NotNeeded);
    }
    let new = native.join(CONFIG_FILE);
    if !present(&new) {
        return None;
    }
    Some(if same_file(&old, &new) {
        ConfigMigration::NotNeeded
    } else {
        ConfigMigration::KeptNative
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

/// A move of the legacy folder `legacy`, given by its canonical path, into `native`.
struct Moving<'a> {
    legacy: PathBuf,
    native: &'a Path,
}

impl Moving<'_> {
    /// What the link `link`, read from a folder `dir` that is `depth` folders below the
    /// folder that moves, must name once the legacy folder is gone; `None` when it keeps
    /// its meaning as it is (a relative link that stays inside the folder, an absolute one
    /// that names a file outside it).
    fn pointed(&self, dir: &Path, depth: i32, link: &Path) -> Option<PathBuf> {
        let leaves = !link.is_absolute() && escapes(depth, link);
        if !leaves && !link.is_absolute() {
            return None;
        }
        // A link into the legacy folder is judged on the text, through the real folder: the
        // chain behind an entry that links out of it (a dotfiles setup) must not hide that.
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let raw = real.join(link);
        let lexical = fold(&raw);
        let moved = |path: &Path| self.inside(path).map(|rest| self.native.join(rest));
        if let Some(pointed) = moved(&lexical) {
            return Some(pointed);
        }
        // An alias of a folder below the legacy folder names no ancestor of the text.
        let resolved = std::fs::canonicalize(&lexical);
        if let Ok(resolved) = &resolved
            && let Some(pointed) = moved(resolved)
        {
            return Some(pointed);
        }
        // An absolute link outside the legacy folder keeps its text, unless the text goes
        // through it (`legacy/link/..`): that part is gone after the move.
        if !leaves && self.inside(&raw).is_none() {
            return None;
        }
        Some(resolved.unwrap_or(lexical))
    }

    /// The part of `lexical` below the legacy folder, whatever alias of it names the path
    /// (macOS `/var` for `/private/var`, a link to the folder).
    fn inside<'p>(&self, lexical: &'p Path) -> Option<&'p Path> {
        lexical.ancestors().find_map(|ancestor| {
            let named = ancestor == self.legacy
                || std::fs::canonicalize(ancestor).is_ok_and(|real| real == self.legacy);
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

/// The move would replace the native entry `target`, and `entry`, inside a legacy entry,
/// is a link that needs it: the replacement would take the file the link names away or leave
/// the link pointing at itself.
#[derive(Debug, thiserror::Error)]
#[error("{} links into {}, which the move would replace", entry.display(), target.display())]
struct LinkIntoReplaced {
    entry: PathBuf,
    target: PathBuf,
}

/// A native entry the move replaces.
struct Replaced<'a> {
    name: &'a OsString,
    /// Its canonical path. `None` when it is itself a link, where only the link gets the
    /// backup name.
    real: Option<PathBuf>,
    /// Where a link chain that passes through the entry names it: the canonical native
    /// folder and the entry's name.
    identity: PathBuf,
    target: PathBuf,
}

/// Links followed from one legacy link before the chain counts as a loop.
const MAX_HOPS: usize = 40;

/// Fails before anything moves when a link anywhere in the legacy folder resolves into a
/// native entry that the move replaces, or passes through one on its way. `names` are
/// the entries of `root`.
fn check_replaced_links(root: &Path, native: &Path, names: &[OsString]) -> std::io::Result<()> {
    let home = std::fs::canonicalize(native)?;
    let replaced: Vec<Replaced> = names
        .iter()
        .filter_map(|name| {
            let (source, target) = (root.join(name), native.join(name));
            // A legacy link into the native entry of its name is dropped, not replacing it.
            let replacing = present(&source) && !reaches_into(&source, &target);
            if !(replacing && present(&target)) {
                return None;
            }
            let real = if target.is_symlink() {
                None
            } else {
                std::fs::canonicalize(&target).ok()
            };
            Some(Replaced {
                name,
                real,
                identity: home.join(name),
                target,
            })
        })
        .collect();
    if replaced.is_empty() {
        return Ok(());
    }
    let mut seen = HashSet::new();
    for name in names {
        let found = first_link_into(&root.join(name), &replaced, Some(name), false, &mut seen)?;
        if let Some((entry, hit)) = found {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                LinkIntoReplaced {
                    entry,
                    target: hit.target.clone(),
                },
            ));
        }
    }
    Ok(())
}

/// The first link at or below `path` that resolves into one of `replaced`, or passes
/// through one on its way, with the entry it needs. A link to a folder is searched too,
/// once (`seen` holds the folders already searched, across calls); a link to a folder that
/// holds a replaced entry is not. `owner`: the name of the legacy entry `path` is, so a
/// link of its own to a folder above the entry it replaces counts: it would point at
/// itself. `followed`: `path` is reached through a link to a folder; what cannot be read
/// there is not the legacy folder's, so it is skipped instead of failing the start.
fn first_link_into<'r, 'a>(
    path: &Path,
    replaced: &'r [Replaced<'a>],
    owner: Option<&OsString>,
    followed: bool,
    seen: &mut HashSet<PathBuf>,
) -> std::io::Result<Option<(PathBuf, &'r Replaced<'a>)>> {
    let kind = match path.symlink_metadata() {
        Ok(metadata) => metadata.file_type(),
        // A second process moved it first.
        Err(error) if followed || error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let followed = followed || kind.is_symlink();
    let folder = if kind.is_symlink() {
        let Ok(real) = std::fs::canonicalize(path) else {
            return Ok(None);
        };
        let into = replaced.iter().find(|replaced| {
            replaced.real.as_ref().is_some_and(|target| {
                real.starts_with(target)
                    || (owner == Some(replaced.name) && target.starts_with(&real))
            })
        });
        if let Some(hit) = into.or_else(|| chain_into(path, replaced)) {
            return Ok(Some((path.to_path_buf(), hit)));
        }
        let holds = replaced
            .iter()
            .any(|replaced| replaced.identity.starts_with(&real));
        if !real.is_dir() || holds || !seen.insert(real.clone()) {
            return Ok(None);
        }
        real
    } else if kind.is_dir() {
        path.to_path_buf()
    } else {
        return Ok(None);
    };
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(_) if followed => return Ok(None),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) if followed => continue,
            Err(error) => return Err(error),
        };
        if let Some(found) = first_link_into(&entry.path(), replaced, None, followed, seen)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// The replaced entry that the chain of links starting at `link` passes through: at each
/// hop, the path it names or any folder above it, taken as its real parent and its name,
/// is the entry. A link whose chain ends elsewhere still breaks when a hop goes.
fn chain_into<'r, 'a>(link: &Path, replaced: &'r [Replaced<'a>]) -> Option<&'r Replaced<'a>> {
    let mut at = link.to_path_buf();
    for _ in 0..MAX_HOPS {
        let Ok(text) = std::fs::read_link(&at) else {
            break;
        };
        let named = fold(&at.parent().unwrap_or(Path::new("/")).join(text));
        for part in named.ancestors() {
            let (Some(parent), Some(leaf)) = (part.parent(), part.file_name()) else {
                continue;
            };
            let Ok(parent) = std::fs::canonicalize(parent) else {
                continue;
            };
            let identity = parent.join(leaf);
            if let Some(hit) = replaced
                .iter()
                .find(|replaced| replaced.identity == identity)
            {
                return Some(hit);
            }
        }
        at = named;
    }
    None
}

/// Whether the two folders sit on different volumes, where a rename fails.
#[cfg(unix)]
fn on_another_volume(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata(a)?.dev() != std::fs::metadata(b)?.dev())
}

#[cfg(not(unix))]
fn on_another_volume(_a: &Path, _b: &Path) -> std::io::Result<bool> {
    Ok(false)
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
fn present(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

#[cfg(unix)]
fn relink(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(not(unix))]
fn relink(_to: &Path, _at: &Path) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tempfile::tempdir;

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
