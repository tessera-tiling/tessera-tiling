// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! An elevated process resolves the default libadwaita soname only in the fixed
//! system directories, never through a hostile directory the caller can name
//!. An unprivileged process keeps the plain soname.

use std::ffi::OsStr;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[path = "../support/child.rs"]
mod child;
#[path = "../support/env_tools.rs"]
mod test_env;

use tessera_ui::trust::{ProcessTrust, TrustError};
use tessera_ui_adwaita::platform::DEFAULT_LIBRARY;
use tessera_ui_adwaita::platform::loader::{
    Adw, LibraryTarget, LoadError, plan_library, system_library_dirs,
};

/// `sudo`: an elevated process whose files are judged against `user`; the dynamic loader of
/// the exec'd child would honour `LD_LIBRARY_PATH`.
fn elevated(user: u32) -> ProcessTrust<'static> {
    ProcessTrust {
        elevated: true,
        user,
        home: None,
    }
}

/// A directory an attacker could name through `LD_LIBRARY_PATH`, holding a file
/// with the default soname that is not a library.
fn hostile_dir() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let file = dir.path().join(DEFAULT_LIBRARY);
    std::fs::write(&file, b"not a library").expect("write");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    (dir, file)
}

/// A real shared object from this machine, copied into a directory the test owns.
fn real_library() -> Option<PathBuf> {
    system_library_dirs()
        .into_iter()
        .map(|dir| dir.join("libz.so.1"))
        .find(|path| path.is_file())
}

/// Copies the real library to `dir/name`, mode 0755 and owned by the test user.
fn install_real(dir: &Path, name: &str, source: &Path) -> PathBuf {
    let target = dir.join(name);
    std::fs::copy(source, &target).expect("copy real library");
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    target
}

fn owner_of(dir: &Path) -> u32 {
    std::fs::metadata(dir).expect("metadata").uid()
}

#[test]
fn unprivileged_default_keeps_the_soname_for_the_dynamic_loader() {
    let (hostile, _) = hostile_dir();
    // Even with candidates listed, an unprivileged process is left to `dlopen`.
    assert_eq!(
        plan_library(DEFAULT_LIBRARY, false, &[hostile.path().to_path_buf()]),
        LibraryTarget::Soname
    );
}

#[test]
fn elevated_default_plans_only_the_listed_system_directories() {
    let first = PathBuf::from("/usr/lib64");
    let second = PathBuf::from("/lib64");
    assert_eq!(
        plan_library(DEFAULT_LIBRARY, true, &[first.clone(), second.clone()]),
        LibraryTarget::SystemDirs(vec![
            first.join(DEFAULT_LIBRARY),
            second.join(DEFAULT_LIBRARY),
        ])
    );
}

#[test]
fn an_override_path_is_a_file_even_when_elevated() {
    assert_eq!(
        plan_library("/opt/custom/libadwaita-1.so.0", true, &[]),
        LibraryTarget::File(PathBuf::from("/opt/custom/libadwaita-1.so.0"))
    );
}

#[test]
fn elevated_default_without_system_directories_is_refused_by_type() {
    let (hostile, file) = hostile_dir();
    let user = owner_of(hostile.path());
    match Adw::open_checked(DEFAULT_LIBRARY, &elevated(user), &[]) {
        Ok(_) => panic!("an elevated open loaded a library with no system directory"),
        Err(LoadError::NotInSystemDirs { soname }) => assert_eq!(soname, DEFAULT_LIBRARY),
        Err(other) => panic!("expected NotInSystemDirs, got {other:?}"),
    }
    // The hostile file is never a candidate, so it is not even read.
    assert_eq!(std::fs::read(&file).expect("read"), b"not a library");
}

/// Set in the child process of the `LD_LIBRARY_PATH` test below.
const HOSTILE_CHILD: &str = "TESSERA_TEST_HOSTILE_LD_LIBRARY_PATH_CHILD";

/// The caller names a directory through `LD_LIBRARY_PATH` that holds a loadable file
/// with the default soname. A plain `dlopen` of that soname would take it; an elevated
/// open resolves the soname in the system directories alone, so it is refused when
/// there are none and loads the system copy otherwise, and the hostile file is never
/// mapped. `LD_LIBRARY_PATH` is read when the process starts, so the test re-runs
/// itself as a child with the variable set.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn elevated_open_ignores_ld_library_path_and_never_maps_the_hostile_file() {
    let Some(real) = real_library() else {
        test_env::unrun(
            "elevated_open_ignores_ld_library_path_and_never_maps_the_hostile_file",
            "libz",
            "no libz.so.1 to copy as a valid library",
        );
        return;
    };
    let hostile = tempfile::tempdir().expect("tempdir");
    let system = tempfile::tempdir().expect("tempdir");
    for dir in [&hostile, &system] {
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755))
            .expect("chmod");
        install_real(dir.path(), DEFAULT_LIBRARY, &real);
    }
    let user = owner_of(hostile.path());

    if std::env::var_os(HOSTILE_CHILD).is_none() {
        child::run_in_child(
            "elevated_open_ignores_ld_library_path_and_never_maps_the_hostile_file",
            &[
                (HOSTILE_CHILD, OsStr::new("1")),
                ("LD_LIBRARY_PATH", hostile.path().as_os_str()),
                ("HOSTILE_DIR", hostile.path().as_os_str()),
                ("SYSTEM_DIR", system.path().as_os_str()),
            ],
        );
        return;
    }

    // Child: the dynamic loader would resolve the bare soname in the hostile directory.
    let hostile = PathBuf::from(std::env::var_os("HOSTILE_DIR").expect("hostile dir"));
    let system = PathBuf::from(std::env::var_os("SYSTEM_DIR").expect("system dir"));
    assert!(
        std::env::var_os("LD_LIBRARY_PATH").is_some_and(|value| value == hostile.as_os_str()),
        "the child runs with the hostile LD_LIBRARY_PATH"
    );
    assert!(matches!(
        Adw::open_checked(DEFAULT_LIBRARY, &elevated(user), &[]),
        Err(LoadError::NotInSystemDirs { .. })
    ));
    Adw::open_checked(
        DEFAULT_LIBRARY,
        &elevated(user),
        std::slice::from_ref(&system),
    )
    .expect("the system copy loads");
    assert_eq!(loaded_under(&system).len(), 1);
    assert!(
        loaded_under(&hostile).is_empty(),
        "the hostile copy was mapped"
    );
    let maps = std::fs::read_to_string("/proc/self/maps").expect("maps");
    assert!(
        !maps.contains(&hostile.display().to_string()),
        "the hostile directory appears in the process map"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn elevated_candidate_in_a_world_writable_directory_is_refused_before_dlopen() {
    let Some(real) = real_library() else {
        test_env::unrun(
            "elevated_candidate_in_a_world_writable_directory_is_refused_before_dlopen",
            "libz",
            "no libz.so.1 to copy as a valid library",
        );
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o777)).expect("chmod");
    install_real(dir.path(), DEFAULT_LIBRARY, &real);
    let user = owner_of(dir.path());
    match Adw::open_checked(
        DEFAULT_LIBRARY,
        &elevated(user),
        &[dir.path().to_path_buf()],
    ) {
        Ok(_) => panic!("a world-writable directory was trusted"),
        Err(LoadError::Trust(TrustError::Unsafe { path, fault })) => {
            assert_eq!(fault, tessera_ui::LocationFault::WritableByOthers, "{path}");
            assert!(
                !path.ends_with(DEFAULT_LIBRARY),
                "the directory is refused: {path}"
            );
        }
        Err(other) => panic!("expected Unsafe, got {other:?}"),
    }
}

/// The targets of the descriptors the dynamic loader holds as library names: a library
/// mapped through `/proc/self/fd/N` keeps that name in its link map, a library mapped
/// by path keeps the path. Each name is resolved back to the file the descriptor is.
fn descriptor_loaded_files() -> Vec<PathBuf> {
    unsafe extern "C" fn collect(
        info: *mut libc::dl_phdr_info,
        _size: libc::size_t,
        data: *mut libc::c_void,
    ) -> libc::c_int {
        // SAFETY: `dl_iterate_phdr` passes a valid `info` for the call, and `data` is the
        // `Vec<String>` this test hands it below, borrowed for the whole iteration.
        let (info, names) = unsafe { (&*info, &mut *data.cast::<Vec<String>>()) };
        if !info.dlpi_name.is_null() {
            // SAFETY: a non-null `dlpi_name` is a NUL-terminated string valid for the call.
            let name = unsafe { std::ffi::CStr::from_ptr(info.dlpi_name) };
            names.push(name.to_string_lossy().into_owned());
        }
        0
    }
    let mut names: Vec<String> = Vec::new();
    // SAFETY: `collect` matches the callback type and only touches `names`, which
    // outlives the call.
    unsafe {
        libc::dl_iterate_phdr(Some(collect), std::ptr::addr_of_mut!(names).cast());
    }
    names
        .into_iter()
        .filter(|name| name.starts_with("/proc/self/fd/"))
        .filter_map(|name| std::fs::read_link(name).ok())
        .collect()
}

/// The descriptor-loaded files that live under `dir`.
fn loaded_under(dir: &Path) -> Vec<PathBuf> {
    descriptor_loaded_files()
        .into_iter()
        .filter(|file| file.starts_with(dir))
        .collect()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn elevated_candidates_are_tried_in_order_and_the_first_that_loads_wins() {
    let Some(real) = real_library() else {
        test_env::unrun(
            "elevated_candidates_are_tried_in_order_and_the_first_that_loads_wins",
            "libz",
            "no libz.so.1 to copy as a valid library",
        );
        return;
    };
    let missing = tempfile::tempdir().expect("tempdir");
    let not_a_library = hostile_dir();
    let first = tempfile::tempdir().expect("tempdir");
    let second = tempfile::tempdir().expect("tempdir");
    for dir in [&first, &second] {
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755))
            .expect("chmod");
        install_real(dir.path(), DEFAULT_LIBRARY, &real);
    }

    let user = owner_of(first.path());
    let candidates = [
        missing.path().to_path_buf(),
        not_a_library.0.path().to_path_buf(),
        first.path().to_path_buf(),
        second.path().to_path_buf(),
    ];
    match Adw::open_checked(DEFAULT_LIBRARY, &elevated(user), &candidates) {
        Ok(_) => {}
        Err(other) => panic!("the first loadable candidate loads, got {other:?}"),
    }
    // Both copies would load; the first in the order is the one the loader mapped, and
    // it was mapped through its descriptor (a path load would leave no `/proc/self/fd`
    // name behind), so the file judged is the file loaded.
    assert_eq!(
        loaded_under(first.path()).len(),
        1,
        "the first loadable candidate is mapped through its descriptor"
    );
    assert!(
        loaded_under(second.path()).is_empty(),
        "the later copy must never be mapped"
    );
    assert!(
        loaded_under(not_a_library.0.path()).is_empty(),
        "a file that is not a library is never mapped"
    );
}

#[test]
fn system_library_dirs_put_the_multiarch_directory_first_and_lib64_before_lib() {
    let dirs = system_library_dirs();
    let fixed: Vec<PathBuf> = ["/usr/lib64", "/usr/lib", "/lib64", "/lib"]
        .map(PathBuf::from)
        .to_vec();
    // A 32-bit `/usr/lib` must never shadow the 64-bit `/usr/lib64`.
    assert!(
        dirs.ends_with(&fixed),
        "lib64 comes before lib, usr before the root: {dirs:?}"
    );
    let multiarch = &dirs[..dirs.len() - fixed.len()];
    let triplet = if cfg!(target_arch = "x86_64") {
        Some("x86_64-linux-gnu")
    } else if cfg!(target_arch = "aarch64") {
        Some("aarch64-linux-gnu")
    } else {
        None
    };
    match triplet {
        Some(triplet) => assert_eq!(
            multiarch,
            [
                PathBuf::from("/usr/lib").join(triplet),
                PathBuf::from("/lib").join(triplet),
            ],
            "the host's multiarch directories come first"
        ),
        None => assert!(multiarch.len() <= 2, "{dirs:?}"),
    }
    assert!(dirs.iter().all(|dir| dir.is_absolute()), "{dirs:?}");
}

#[test]
fn elevated_candidates_that_all_fail_report_the_dynamic_loader_refusal() {
    let (bad, file) = hostile_dir();
    let user = owner_of(bad.path());
    let candidate = bad.path().join(DEFAULT_LIBRARY);
    match Adw::open_checked(
        DEFAULT_LIBRARY,
        &elevated(user),
        &[bad.path().to_path_buf()],
    ) {
        Ok(_) => panic!("a non-library loaded"),
        Err(LoadError::Dlopen { path, .. }) => {
            assert_eq!(path, candidate.display().to_string());
        }
        Err(other) => panic!("expected Dlopen, got {other:?}"),
    }
    assert!(file.exists());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn elevated_symlinked_soname_resolves_to_its_versioned_target() {
    let Some(real) = real_library() else {
        test_env::unrun(
            "elevated_symlinked_soname_resolves_to_its_versioned_target",
            "libz",
            "no libz.so.1 to copy as a valid library",
        );
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");
    install_real(dir.path(), "libadwaita-1.so.0.9.0", &real);
    symlink("libadwaita-1.so.0.9.0", dir.path().join(DEFAULT_LIBRARY)).expect("symlink");

    let user = owner_of(dir.path());
    match Adw::open_checked(
        DEFAULT_LIBRARY,
        &elevated(user),
        &[dir.path().to_path_buf()],
    ) {
        Ok(_) => {}
        Err(other) => panic!("a trusted symlink to a trusted library must load, got {other:?}"),
    }
}
