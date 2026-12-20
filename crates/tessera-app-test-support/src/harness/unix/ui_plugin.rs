// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK UI plugin for the tests that start the real `tessera` binary.
//!
//! The binary links no toolkit: its window comes from `libtessera_ui_plugin_gtk.so`, found
//! through `TESSERA_UI_PLUGIN_DIR`. [`dir`] builds the plugin next to the running test binary
//! (a nested `cargo build`; without cargo, as in a session container, the one the host already
//! built there) and installs it where the loader trusts it; [`provide`] hands that directory to
//! a child process.
//!
//! `TESSERA_UI_PLUGIN_PREBUILT=<directory>` names a directory that already holds the library:
//! nothing is built then. A session container needs it, because there a missing `cargo` does not
//! always report `NotFound` (a wrapper answers with exit code 127 instead).

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const LIBRARY: &str = "libtessera_ui_plugin_gtk.so";
const PACKAGE: &str = "tessera-ui-plugin-gtk";

/// The directory holding the built plugin, built once per test process. `target_tmpdir` is the
/// `CARGO_TARGET_TMPDIR` of the test binary.
pub fn dir(target_tmpdir: &str) -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| install(target_tmpdir, PACKAGE, LIBRARY))
}

/// The directory holding the built iced plugin, built once per test process.
pub fn iced_dir(target_tmpdir: &str) -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        install(
            target_tmpdir,
            "tessera-ui-plugin-iced",
            "libtessera_ui_plugin_iced.so",
        )
    })
}

/// Points `command` (a `tessera` process) at the built plugin.
pub fn provide<'command>(
    command: &'command mut Command,
    target_tmpdir: &str,
) -> &'command mut Command {
    command.env("TESSERA_UI_PLUGIN_DIR", dir(target_tmpdir))
}

/// The plugin library inside the directory named by `TESSERA_UI_PLUGIN_PREBUILT`, if set.
fn prebuilt_library(library: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("TESSERA_UI_PLUGIN_PREBUILT")?;
    let library = Path::new(&dir).join(library);
    assert!(
        library.exists(),
        "TESSERA_UI_PLUGIN_PREBUILT names no plugin library: {}",
        library.display()
    );
    Some(library)
}

fn install(target_tmpdir: &str, package: &str, library_name: &str) -> PathBuf {
    if let Some(library) = prebuilt_library(library_name) {
        return install_copy(
            &library,
            library_name,
            std::env::temp_dir().join(format!("tessera-ui-plugin-{}", std::process::id())),
        );
    }
    let exe = std::env::current_exe().expect("test binary path");
    // `CARGO_TARGET_TMPDIR` is `<target-dir>/tmp` whatever the layout. The nested build shares
    // that target directory, so it reuses the dependencies the test run already built.
    // `current_exe` resolves symlinks, so the target directory is resolved too.
    let target_dir = Path::new(target_tmpdir)
        .parent()
        .and_then(|dir| dir.canonicalize().ok());
    // The test binary sits in `<target>/<profile>/deps/` or, in the build-directory layout of
    // newer cargo, in `<target>/<profile>/build/<package>/<hash>/out/`: the profile directory is
    // the ancestor directly under the target directory.
    let profile_dir = target_dir.as_ref().and_then(|target_dir| {
        exe.ancestors()
            .find(|dir| dir.parent() == Some(target_dir.as_path()))
            .map(Path::to_path_buf)
    });
    // A relocated Nextest archive replay extracts the target elsewhere, so the baked
    // directory no longer matches the running test binary: derive both directories
    // from `current_exe` instead. Untouched on every hit-path run.
    let (target_dir, profile_dir) = match (target_dir, profile_dir) {
        (Some(target_dir), Some(profile_dir)) => (target_dir, profile_dir),
        _ => replay_dirs(&exe),
    };
    // The profile directory is named after the profile: `debug` is the default, `release` has
    // its own flag, any other name is a custom profile.
    let profile = profile_dir
        .file_name()
        .and_then(|name| name.to_str())
        .expect("profile name");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // The baked manifest directory is missing in a relocated replay; the staged copy
    // beside the replayed target has the sources the nested build needs.
    let manifest = manifest_dir(&target_dir, Path::new(env!("CARGO_MANIFEST_DIR")));
    let mut build = Command::new(cargo);
    build
        .args(["build", "--locked", "-p", package])
        .arg("--target-dir")
        .arg(target_dir)
        .current_dir(manifest);
    match profile {
        "debug" => {}
        "release" => {
            build.arg("--release");
        }
        other => {
            build.args(["--profile", other]);
        }
    }
    // A session container has no cargo and mounts the target directory read-only: the plugin
    // was built on the host in that same directory, and its copy goes to the temp directory.
    let prebuilt = match build.status() {
        Ok(status) => {
            assert!(status.success(), "building the GTK plugin failed");
            false
        }
        Err(error) if error.kind() == ErrorKind::NotFound => true,
        Err(error) => panic!("run cargo build: {error}"),
    };
    let built = profile_dir.join(library_name);
    assert!(
        built.exists(),
        "no plugin library in {}",
        profile_dir.display()
    );
    // The loader refuses a file or directory others can write, whatever the developer's umask.
    let dir = if prebuilt {
        std::env::temp_dir().join(format!("tessera-ui-plugin-{}", std::process::id()))
    } else {
        profile_dir.join("ui-plugin-for-tests")
    };
    install_copy(&built, library_name, dir)
}

/// Target and profile directories derived from the running test binary for a
/// relocated Nextest archive replay: the ancestor above the `deps` (or
/// `build`) segment is the profile directory, whose parent is the target.
fn replay_dirs(exe: &Path) -> (PathBuf, PathBuf) {
    let segment = exe
        .ancestors()
        .find(|dir| {
            matches!(
                dir.file_name().and_then(|name| name.to_str()),
                Some("deps" | "build")
            )
        })
        .expect("relocated test binary layout");
    let profile_dir = segment.parent().expect("relocated profile directory");
    let target_dir = profile_dir.parent().expect("relocated target directory");
    (target_dir.to_path_buf(), profile_dir.to_path_buf())
}

/// Workspace root for the nested plugin build.
///
/// The build host bakes `CARGO_MANIFEST_DIR` into the test binary, but a
/// relocated Nextest archive replay extracts the target where that path no
/// longer exists: without sources the nested build cannot even spawn, and
/// the missing library is then misreported by the `built.exists()`
/// assertion. Prefer the baked directory, then the workspace beside the
/// target directory: the staged copy of a replay, else the target's own
/// parent. Falls back to the baked directory so a truly missing workspace
/// fails exactly as before.
fn manifest_dir(target_dir: &Path, baked: &Path) -> PathBuf {
    if baked.join("Cargo.toml").exists() {
        return baked.to_path_buf();
    }
    if let Some(parent) = target_dir.parent() {
        for candidate in [parent.to_path_buf(), parent.join("src")] {
            if candidate.join("Cargo.toml").exists() {
                return candidate;
            }
        }
    }
    baked.to_path_buf()
}

/// Target and profile directories derived from the running test binary for a
/// relocated Nextest archive replay: the ancestor above the `deps` (or
/// `build`) segment is the profile directory, whose parent is the target.
fn replay_dirs(exe: &Path) -> (PathBuf, PathBuf) {
    let segment = exe
        .ancestors()
        .find(|dir| {
            matches!(
                dir.file_name().and_then(|name| name.to_str()),
                Some("deps" | "build")
            )
        })
        .expect("relocated test binary layout");
    let profile_dir = segment.parent().expect("relocated profile directory");
    let target_dir = profile_dir.parent().expect("relocated target directory");
    (target_dir.to_path_buf(), profile_dir.to_path_buf())
}

/// Copies `built` into `dir` where the loader trusts it, and returns `dir`.
fn install_copy(built: &Path, name: &str, dir: PathBuf) -> PathBuf {
    std::fs::create_dir_all(&dir).expect("plugin directory");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    // Copied under a private name and renamed in one step: test binaries may run in parallel.
    let staging = dir.join(format!(".{name}.{}", std::process::id()));
    std::fs::copy(built, &staging).expect("copy the plugin");
    std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    std::fs::rename(&staging, dir.join(name)).expect("install the plugin");
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace_with_manifest(parent: &Path, name: &str) -> PathBuf {
        let root = parent.join(name);
        std::fs::create_dir_all(&root).expect("workspace dir");
        std::fs::write(root.join("Cargo.toml"), "[workspace]").expect("manifest");
        root
    }

    #[test]
    fn manifest_dir_prefers_the_baked_directory() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let baked = workspace_with_manifest(tmp.path(), "ws");
        let target = tmp.path().join("elsewhere").join("target");
        assert_eq!(manifest_dir(&target, &baked), baked);
    }

    #[test]
    fn manifest_dir_falls_back_to_the_target_parent() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = workspace_with_manifest(tmp.path(), "ws");
        let target = root.join("target");
        let baked = tmp.path().join("missing");
        assert_eq!(manifest_dir(&target, &baked), root);
    }

    #[test]
    fn manifest_dir_falls_back_to_the_staged_replay_copy() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let staged = workspace_with_manifest(&tmp.path().join("qt-1"), "src");
        let target = tmp.path().join("qt-1").join("target");
        let baked = tmp.path().join("missing");
        assert_eq!(manifest_dir(&target, &baked), staged);
    }

    #[test]
    fn manifest_dir_keeps_the_baked_directory_when_nothing_is_staged() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let target = tmp.path().join("qt-1").join("target");
        let baked = tmp.path().join("missing");
        assert_eq!(manifest_dir(&target, &baked), baked);
    }
}
