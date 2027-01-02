// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for `tessera_app_build_support::winui_runtime` (parsing `runtime.lock`, resolving the
//! profile output directory and nupkg cache lookup, and checking the staging
//! stamp).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use tessera_app_build_support::winui_runtime::{
    self, RuntimeLock, is_staged, profile_dir, resolve_nupkg, stage_once, wix_arch,
};

fn real_lock() -> RuntimeLock {
    // The runtime directory first: a test binary replayed from an archive on another
    // host must read the guest checkout, not the build host path.
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    let path = PathBuf::from(manifest).join(winui_runtime::RUNTIME_LOCK_RELATIVE);
    let text = fs::read_to_string(&path).expect("read runtime.lock");
    RuntimeLock::parse(&text).expect("parse runtime.lock")
}

#[test]
fn parses_committed_runtime_lock() {
    let lock = real_lock();
    assert_eq!(lock.package, "Microsoft.WindowsAppSDK.Runtime");
    assert!(!lock.version.is_empty());
    // The second one: `AppNotificationManager` registers no program without it.
    for file in [
        "Microsoft.WindowsAppRuntime.dll",
        "Microsoft.WindowsAppRuntime.Insights.Resource.dll",
    ] {
        assert!(lock.files.iter().any(|f| f == file), "{file}");
    }
    assert_eq!(wix_arch("x86_64").unwrap(), "x64");
    assert_eq!(wix_arch("aarch64").unwrap(), "arm64");
    assert!(wix_arch("x86").is_err());
    assert!(lock.msix_entry("x64").contains("win10-x64"));
}

#[test]
fn resolves_profile_dir_for_default_and_target_triple_layouts() {
    let default_out = Path::new("/repo/target/debug/build/tessera-app-abc/out");
    assert_eq!(
        profile_dir(default_out).unwrap(),
        Path::new("/repo/target/debug")
    );

    let build_dir_out = Path::new("/repo/target/debug/build/tessera-app/070792b1a634132c/out");
    assert_eq!(
        profile_dir(build_dir_out).unwrap(),
        Path::new("/repo/target/debug")
    );

    let triple_out =
        Path::new("/repo/target/x86_64-pc-windows-msvc/release/build/tessera-app/abc123/out");
    assert_eq!(
        profile_dir(triple_out).unwrap(),
        Path::new("/repo/target/x86_64-pc-windows-msvc/release")
    );
}

#[test]
fn resolves_nupkg_precedence_and_reuses_sibling_ci_cache() {
    let lock = real_lock();
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().join("repo");
    let ci_root = tmp.path().join("tessera-ci");
    let target_dir = ci_root.join("tgt-branch");
    let ci_cache = ci_root.join("runtime-cache");
    fs::create_dir_all(&ci_cache).unwrap();
    let cached = ci_cache.join(lock.nupkg_filename());
    fs::write(&cached, b"cached").unwrap();

    let explicit = tmp.path().join("custom.nupkg");
    assert_eq!(
        resolve_nupkg(&lock, &workspace, Some(&explicit), None, Some(&target_dir)),
        (explicit, false)
    );
    assert_eq!(
        resolve_nupkg(&lock, &workspace, None, None, Some(&target_dir)),
        (cached, false)
    );

    let empty_target = tmp.path().join("fresh").join("tgt");
    let (download_path, allow_download) =
        resolve_nupkg(&lock, &workspace, None, None, Some(&empty_target));
    assert!(allow_download);
    assert_eq!(
        download_path,
        tmp.path()
            .join("fresh")
            .join("runtime-cache")
            .join(lock.nupkg_filename())
    );
}

#[test]
fn stamp_requires_matching_content_and_all_files() {
    let lock = RuntimeLock::parse(
        "package Test\nversion 1.0.0\nurl https://example.invalid\n\
         nupkg_sha256 aaa\nlicense_sha256 bbb\nmsix a-{arch}.msix\n\
         file Microsoft.WindowsAppRuntime.dll\nfile en-us/res.mui\n",
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    assert!(!is_staged(dir.path(), &lock, "x64"));

    fs::write(dir.path().join(".winui-runtime.stamp"), lock.stamp("x64")).unwrap();
    assert!(!is_staged(dir.path(), &lock, "x64"));

    fs::write(dir.path().join("Microsoft.WindowsAppRuntime.dll"), b"").unwrap();
    fs::create_dir_all(dir.path().join("en-us")).unwrap();
    fs::write(dir.path().join("en-us/res.mui"), b"").unwrap();
    assert!(is_staged(dir.path(), &lock, "x64"));
    assert!(!is_staged(dir.path(), &lock, "arm64"));
}

#[test]
fn concurrent_build_scripts_stage_the_runtime_once() {
    let lock = RuntimeLock::parse(
        "package Test\nversion 1.0.0\nurl https://example.invalid\n\
         nupkg_sha256 aaa\nlicense_sha256 bbb\nmsix a-{arch}.msix\n\
         file Microsoft.WindowsAppRuntime.dll\n",
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let runs = AtomicUsize::new(0);
    let stage = || {
        runs.fetch_add(1, Ordering::SeqCst);
        fs::write(dir.path().join("Microsoft.WindowsAppRuntime.dll"), b"dll").unwrap();
        fs::write(dir.path().join(".winui-runtime.stamp"), lock.stamp("x64")).unwrap();
    };
    let (first_started, first) = mpsc::channel();
    let (second_started, second) = mpsc::channel();
    let (dir, lock, stage) = (dir.path(), &lock, &stage);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            stage_once(dir, lock, "x64", || {
                first_started.send(()).unwrap();
                // A racing second stager announces itself; one held by the lock never does.
                let _ = second.recv_timeout(Duration::from_millis(500));
                stage();
                Ok(())
            })
            .unwrap();
        });
        first.recv().unwrap();
        scope.spawn(move || {
            stage_once(dir, lock, "x64", || {
                let _ = second_started.send(());
                stage();
                Ok(())
            })
            .unwrap();
        });
    });
    assert_eq!(runs.into_inner(), 1);
}
