// SPDX-License-Identifier: GPL-3.0-or-later
//! Stages the pinned self-contained Windows App Runtime (WinUI 3) beside the
//! built `tessera.exe` / `tessera-gui.exe` binaries on Windows.
//!
//! `crates/tessera-app/data/tessera.manifest` declares
//! `<description>windows-reactor-self-contained</description>`, which tells
//! `tessera-ui-windows` and `windows-reactor` to load the runtime from the
//! executable's directory. Release packaging (`package.sh`) copies the same
//! `runtime.lock` entries into the distributable archive; staging them into
//! Cargo's profile output directory keeps direct `cargo build` / `cargo test`
//! runs working identically.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Relative path from `crates/tessera-app` (`CARGO_MANIFEST_DIR`) to the pinned
/// runtime manifest shared with `.github/workflows/packages/windows/package.sh`.
pub const RUNTIME_LOCK_RELATIVE: &str = "../../.github/workflows/packages/windows/runtime.lock";

const STAMP_FILE: &str = ".winui-runtime.stamp";
const LOCK_FILE: &str = ".winui-runtime.lock";

/// Parsed contents of `.github/workflows/packages/windows/runtime.lock`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeLock {
    pub package: String,
    pub version: String,
    pub url: String,
    pub nupkg_sha256: String,
    pub license_sha256: String,
    pub msix: String,
    pub files: Vec<String>,
}

impl RuntimeLock {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut package = None;
        let mut version = None;
        let mut url = None;
        let mut nupkg_sha256 = None;
        let mut license_sha256 = None;
        let mut msix = None;
        let mut files = Vec::new();

        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once(' ') else {
                return Err(format!(
                    "runtime.lock:{}: missing space separator",
                    index + 1
                ));
            };
            let value = value.trim();
            match key {
                "package" => package = Some(value.to_owned()),
                "version" => version = Some(value.to_owned()),
                "url" => url = Some(value.to_owned()),
                "nupkg_sha256" => nupkg_sha256 = Some(value.to_owned()),
                "license_sha256" => license_sha256 = Some(value.to_owned()),
                // The NOTICE.txt pin is verified where the notice ships (the packaging script).
                "notice_sha256" => {}
                "msix" => msix = Some(value.to_owned()),
                "file" => files.push(value.to_owned()),
                other => return Err(format!("runtime.lock:{}: unknown key {other}", index + 1)),
            }
        }

        if files.is_empty() {
            return Err("runtime.lock: no `file` entries".to_owned());
        }

        Ok(Self {
            package: package.ok_or("runtime.lock: missing `package`")?,
            version: version.ok_or("runtime.lock: missing `version`")?,
            url: url.ok_or("runtime.lock: missing `url`")?,
            nupkg_sha256: nupkg_sha256.ok_or("runtime.lock: missing `nupkg_sha256`")?,
            license_sha256: license_sha256.ok_or("runtime.lock: missing `license_sha256`")?,
            msix: msix.ok_or("runtime.lock: missing `msix`")?,
            files,
        })
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn nupkg_filename(&self) -> String {
        format!("{}.{}.nupkg", self.package, self.version)
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn msix_entry(&self, wix_arch: &str) -> String {
        self.msix.replace("{arch}", wix_arch)
    }

    pub fn stamp(&self, wix_arch: &str) -> String {
        format!(
            "{wix_arch}\n{}\n{}\n{}\n",
            self.nupkg_sha256,
            self.license_sha256,
            self.files.len()
        )
    }
}

/// Maps `CARGO_CFG_TARGET_ARCH` to the architecture token used in `runtime.lock`.
pub fn wix_arch(cargo_arch: &str) -> Result<&'static str, String> {
    match cargo_arch {
        "x86_64" => Ok("x64"),
        "aarch64" => Ok("arm64"),
        other => Err(format!("unsupported Windows target architecture: {other}")),
    }
}

/// Resolves Cargo's profile output directory (`<target>[/<triple>]/<profile>`)
/// from `OUT_DIR` for both classic (`<profile>/build/<pkg>-<hash>/out`) and
/// build-dir (`<profile>/build/<pkg>/<hash>/out`) layouts.
pub fn profile_dir(out_dir: &Path) -> Result<PathBuf, String> {
    out_dir
        .ancestors()
        .find(|ancestor| ancestor.file_name() == Some(OsStr::new("build")))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("unexpected OUT_DIR layout: {}", out_dir.display()))
}

/// Returns `(nupkg_path, allow_download)` matching `package.sh`'s `RUNTIME_NUPKG`
/// and `RUNTIME_CACHE` conventions, plus `<CARGO_TARGET_DIR>/../runtime-cache`
/// when `CARGO_TARGET_DIR` is overridden (such as CI/VM workspaces).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn resolve_nupkg(
    lock: &RuntimeLock,
    workspace_root: &Path,
    runtime_nupkg: Option<&Path>,
    runtime_cache: Option<&Path>,
    cargo_target_dir: Option<&Path>,
) -> (PathBuf, bool) {
    if let Some(explicit) = runtime_nupkg.filter(|p| !p.as_os_str().is_empty()) {
        return (explicit.to_path_buf(), false);
    }

    let filename = lock.nupkg_filename();
    let mut candidates = Vec::new();
    if let Some(cache) = runtime_cache.filter(|p| !p.as_os_str().is_empty()) {
        candidates.push(cache.to_path_buf());
    }
    if let Some(target) = cargo_target_dir.filter(|p| !p.as_os_str().is_empty())
        && let Some(parent) = target.parent()
    {
        candidates.push(parent.join("runtime-cache"));
    }
    candidates.push(workspace_root.join("target").join("runtime-cache"));

    for dir in &candidates {
        let candidate = dir.join(&filename);
        if candidate.is_file() {
            return (candidate, false);
        }
    }

    (candidates[0].join(filename), true)
}

pub fn is_staged(profile_dir: &Path, lock: &RuntimeLock, arch: &str) -> bool {
    let stamp_path = profile_dir.join(STAMP_FILE);
    let Ok(existing) = fs::read_to_string(stamp_path) else {
        return false;
    };
    if existing != lock.stamp(arch) {
        return false;
    }
    lock.files
        .iter()
        .all(|relative| profile_dir.join(relative).is_file())
}

/// Ensures the pinned WinUI 3 runtime files exist beside the built Windows
/// executables in Cargo's profile directory.
#[allow(dead_code)] // Called from build.rs on Windows targets.
pub fn stage_for_cargo(manifest_dir: &Path, out_dir: &Path) -> Result<(), String> {
    let lock_path = manifest_dir.join(RUNTIME_LOCK_RELATIVE);
    let text = fs::read_to_string(&lock_path)
        .map_err(|err| format!("read {}: {err}", lock_path.display()))?;
    let lock = RuntimeLock::parse(&text)?;
    let cargo_arch =
        env::var("CARGO_CFG_TARGET_ARCH").map_err(|_| "CARGO_CFG_TARGET_ARCH not set")?;
    let arch = wix_arch(&cargo_arch)?;
    let dest = profile_dir(out_dir)?;

    stage_once(&dest, &lock, arch, || {
        stage_on_host(&lock_path, &lock, arch, manifest_dir, &dest)
    })
}

/// Runs `stage` unless `profile_dir` already holds the staged runtime. Every package that
/// embeds the Windows resources stages into the same profile directory, and Cargo runs their
/// build scripts in parallel: an exclusive lock on a file there serializes them, so the first
/// one stages and the others find the runtime staged instead of rewriting files it holds open.
pub fn stage_once(
    profile_dir: &Path,
    lock: &RuntimeLock,
    arch: &str,
    stage: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let lock_path = profile_dir.join(LOCK_FILE);
    let guard = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|err| format!("open {}: {err}", lock_path.display()))?;
    guard
        .lock()
        .map_err(|err| format!("lock {}: {err}", lock_path.display()))?;
    if is_staged(profile_dir, lock, arch) {
        return Ok(());
    }
    stage()
}

#[cfg(not(windows))]
#[allow(dead_code)]
fn stage_on_host(
    _lock_path: &Path,
    _lock: &RuntimeLock,
    _arch: &str,
    _manifest_dir: &Path,
    _dest: &Path,
) -> Result<(), String> {
    // Cross-compiling from a non-Windows host cannot execute the built Windows
    // binaries locally; release packaging (.github/workflows/packages/windows/package.sh)
    // unpacks runtime.lock into the distributable archive.
    Ok(())
}

#[cfg(windows)]
fn stage_on_host(
    lock_path: &Path,
    lock: &RuntimeLock,
    arch: &str,
    manifest_dir: &Path,
    dest: &Path,
) -> Result<(), String> {
    use std::process::Command;

    let workspace_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| format!("unexpected manifest dir: {}", manifest_dir.display()))?;
    let runtime_nupkg = env::var_os("RUNTIME_NUPKG").map(PathBuf::from);
    let runtime_cache = env::var_os("RUNTIME_CACHE").map(PathBuf::from);
    let cargo_target_dir = env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let (nupkg_path, allow_download) = resolve_nupkg(
        lock,
        workspace_root,
        runtime_nupkg.as_deref(),
        runtime_cache.as_deref(),
        cargo_target_dir.as_deref(),
    );

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            UNPACK_PS,
        ])
        .env("TESSERA_WINUI_LOCK", lock_path)
        .env("TESSERA_WINUI_NUPKG", &nupkg_path)
        .env(
            "TESSERA_WINUI_ALLOW_DOWNLOAD",
            if allow_download { "1" } else { "0" },
        )
        .env("TESSERA_WINUI_URL", &lock.url)
        .env("TESSERA_WINUI_NUPKG_SHA256", &lock.nupkg_sha256)
        .env("TESSERA_WINUI_LICENSE_SHA256", &lock.license_sha256)
        .env("TESSERA_WINUI_MSIX", lock.msix_entry(arch))
        .env("TESSERA_WINUI_DEST", dest)
        .output()
        .map_err(|err| format!("spawn powershell.exe to stage WinUI runtime: {err}"))?;

    if !output.status.success() {
        return Err(format!(
            "staging WinUI 3 runtime into {} failed ({}):\nstdout:\n{}\nstderr:\n{}",
            dest.display(),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        ));
    }

    fs::write(dest.join(STAMP_FILE), lock.stamp(arch))
        .map_err(|err| format!("write {}: {err}", dest.join(STAMP_FILE).display()))
}

#[cfg(windows)]
const UNPACK_PS: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Get-StreamSha256([System.IO.Stream]$Stream) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($Stream)) -replace '-', '').ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

$lockPath = $env:TESSERA_WINUI_LOCK
$nupkgPath = $env:TESSERA_WINUI_NUPKG
$allowDownload = $env:TESSERA_WINUI_ALLOW_DOWNLOAD -eq '1'
$url = $env:TESSERA_WINUI_URL
$expectedNupkgSha = $env:TESSERA_WINUI_NUPKG_SHA256.ToLowerInvariant()
$expectedLicenseSha = $env:TESSERA_WINUI_LICENSE_SHA256.ToLowerInvariant()
$msixEntryName = $env:TESSERA_WINUI_MSIX
$destDir = $env:TESSERA_WINUI_DEST

if (-not (Test-Path -LiteralPath $nupkgPath)) {
    if (-not $allowDownload) {
        throw "RUNTIME_NUPKG does not exist: $nupkgPath"
    }
    $cacheDir = Split-Path -Parent $nupkgPath
    New-Item -ItemType Directory -Force -Path $cacheDir | Out-Null
    $part = "$nupkgPath.$PID.part"
    try {
        & curl.exe -fsSL --retry 3 -o $part $url
        if ($LASTEXITCODE -ne 0) {
            throw "curl.exe failed ($LASTEXITCODE) downloading $url"
        }
        if (Test-Path -LiteralPath $nupkgPath) {
            Remove-Item -LiteralPath $part -Force -ErrorAction SilentlyContinue
        } else {
            Move-Item -LiteralPath $part -Destination $nupkgPath
        }
    } finally {
        if (Test-Path -LiteralPath $part) {
            Remove-Item -LiteralPath $part -Force -ErrorAction SilentlyContinue
        }
    }
}

$fs = [System.IO.File]::OpenRead($nupkgPath)
try {
    $actualNupkgSha = Get-StreamSha256 $fs
} finally {
    $fs.Dispose()
}
if ($actualNupkgSha -ne $expectedNupkgSha) {
    throw "$nupkgPath`: sha256 $actualNupkgSha is not the pinned $expectedNupkgSha"
}

$files = @()
foreach ($raw in [System.IO.File]::ReadLines($lockPath)) {
    $line = $raw.Trim()
    if ($line.StartsWith('file ')) {
        $files += $line.Substring(5).Trim()
    }
}

$nupkg = [System.IO.Compression.ZipFile]::OpenRead($nupkgPath)
try {
    $licenseEntry = $nupkg.GetEntry('license.txt')
    if ($null -eq $licenseEntry) {
        throw "$nupkgPath`: missing license.txt"
    }
    $licStream = $licenseEntry.Open()
    try {
        $actualLicSha = Get-StreamSha256 $licStream
    } finally {
        $licStream.Dispose()
    }
    if ($actualLicSha -ne $expectedLicenseSha) {
        throw "license.txt sha256 $actualLicSha is not the accepted $expectedLicenseSha"
    }

    $msixEntry = $nupkg.GetEntry($msixEntryName)
    if ($null -eq $msixEntry) {
        throw "$nupkgPath`: missing $msixEntryName"
    }
    $msixBytes = New-Object System.IO.MemoryStream
    try {
        $msixStream = $msixEntry.Open()
        try {
            $msixStream.CopyTo($msixBytes)
        } finally {
            $msixStream.Dispose()
        }
        $msixBytes.Position = 0
        $msix = New-Object System.IO.Compression.ZipArchive($msixBytes, [System.IO.Compression.ZipArchiveMode]::Read)
        try {
            foreach ($rel in $files) {
                $entry = $msix.GetEntry($rel)
                if ($null -eq $entry) {
                    throw "$msixEntryName`: missing $rel"
                }
                $target = Join-Path $destDir ($rel -replace '/', '\')
                $parent = Split-Path -Parent $target
                if (-not (Test-Path -LiteralPath $parent)) {
                    New-Item -ItemType Directory -Force -Path $parent | Out-Null
                }
                $inStream = $entry.Open()
                try {
                    $outStream = [System.IO.File]::Create($target)
                    try {
                        $inStream.CopyTo($outStream)
                    } finally {
                        $outStream.Dispose()
                    }
                } finally {
                    $inStream.Dispose()
                }
            }
        } finally {
            $msix.Dispose()
        }
    } finally {
        $msixBytes.Dispose()
    }
} finally {
    $nupkg.Dispose()
}
"#;
