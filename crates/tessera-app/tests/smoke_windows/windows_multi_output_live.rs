// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "windows")]
//! Tier 4: with two displays, the layout command acts on the display under the pointer, not on the
//! display of the focused window.
use crate::common;

use std::process::Command;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn multi_output_layout_command_acts_on_the_pointer_output() {
    if !common::test_env::require_profile("windows_multi_output_live", &["windows"]) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("multi_output.ps1");
    std::fs::write(&script, SCRIPT).unwrap();
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_tessera"))
        .arg(dir.path())
        .output()
        .expect("PowerShell");
    println!("{}", String::from_utf8_lossy(&output.stdout));
    eprintln!("{}", String::from_utf8_lossy(&output.stderr));
    assert!(
        output.status.success(),
        "Windows multi-output test failed: {}",
        output.status
    );
}

const SCRIPT: &str = r#"
param($App, $Dir, $Fixture, $X, $Y)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
if ($Fixture) {
    $form = New-Object System.Windows.Forms.Form
    $form.Text = $Fixture
    $form.StartPosition = 'Manual'
    $form.Location = New-Object System.Drawing.Point([int]$X, [int]$Y)
    $form.Width = 500; $form.Height = 400
    [System.Windows.Forms.Application]::Run($form)
    exit
}
if (-not [Environment]::UserInteractive) { throw 'interactive desktop required' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class MultiOutput {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
}
'@
function Frame($handle) {
    $r = New-Object MultiOutput+RECT
    if (-not [MultiOutput]::GetWindowRect($handle, [ref]$r)) { throw 'GetWindowRect failed' }
    return ,@($r.left,$r.top,$r.right,$r.bottom)
}
function SideBySide($a, $b) { [Math]::Abs($a[1] - $b[1]) -le 10 -and [Math]::Abs($a[0] - $b[0]) -gt 10 }
function Stacked($a, $b) { [Math]::Abs($a[0] - $b[0]) -le 10 -and [Math]::Abs($a[1] - $b[1]) -gt 10 }
function Inside($f, $area) { $f[0] -ge $area.Left - 16 -and $f[2] -le $area.Right + 16 }
function TesseraDo($action) {
    # The daemon refuses until its control socket is up; that stderr must not stop the retry.
    $ErrorActionPreference = 'Continue'
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        & $App do $action 2>$null | Out-Null
        if ($LASTEXITCODE -eq 0) { return }
        if ([DateTime]::UtcNow -gt $deadline) { throw "tessera do $action failed; $(Get-Content (Join-Path $Dir 'app.err') -Raw)" }
        Start-Sleep -Milliseconds 500
    } while ($true)
}
$screens = [System.Windows.Forms.Screen]::AllScreens
if ($screens.Count -lt 2) { throw "two displays required, found $($screens.Count)" }
$first = ($screens | Where-Object Primary)[0].WorkingArea
$second = ($screens | Where-Object { -not $_.Primary })[0].WorkingArea
$children = @(); $daemon = $null
try {
    # Second display first, so the last window opened is on the first display.
    $fixtures = @(@('tessera-mo-2a',$second), @('tessera-mo-2b',$second), @('tessera-mo-1a',$first), @('tessera-mo-1b',$first))
    foreach ($w in $fixtures) {
        $children += Start-Process powershell.exe -PassThru -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$PSCommandPath+'"'),'unused','unused',$w[0],($w[1].Left+40),($w[1].Top+40))
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        $handles = $children | ForEach-Object { $_.Refresh(); $_.MainWindowHandle }
        if (-not ($handles | Where-Object { $_ -eq [IntPtr]::Zero })) { break }
        if ([DateTime]::UtcNow -gt $deadline) { throw 'fixture windows not mapped' }
        Start-Sleep -Milliseconds 100
    } while ($true)
    # Windows pulls a new window above the primary display down onto it; moving the mapped window keeps it there.
    for ($i = 0; $i -lt 4; $i++) {
        $area = $fixtures[$i][1]
        if (-not [MultiOutput]::SetWindowPos($handles[$i], [IntPtr]::Zero, $area.Left + 40, $area.Top + 40, 0, 0, 0x15)) { throw "SetWindowPos failed for $($fixtures[$i][0])" }
    }
    [void][MultiOutput]::SetForegroundWindow($handles[3])
    [void][MultiOutput]::SetCursorPos($first.Left + 100, $first.Top + 100)
    $env:APPDATA = Join-Path $Dir 'config'; $env:LOCALAPPDATA = Join-Path $Dir 'local'
    New-Item -ItemType Directory -Force -Path (Join-Path $env:APPDATA 'tessera') | Out-Null
    # The console that runs this test sits on the first display; floating it leaves that display to the fixture pair.
    Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') "tiling-enabled: true`nfloat-small-windows: false`nfocus-follows-mouse: true`nfloating:`n  - process_name: WindowsTerminal.exe`n  - process_name: conhost.exe`nlayouts:`n  - tall`n  - wide"
    $daemon = Start-Process $App -ArgumentList '--autostart','--tiling-enabled','--log' -PassThru -RedirectStandardOutput (Join-Path $Dir 'app.out') -RedirectStandardError (Join-Path $Dir 'app.err')
    TesseraDo 'arrangement-independent-per-output'
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        $f = $handles | ForEach-Object { ,(Frame $_) }
        $ready = (SideBySide $f[0] $f[1]) -and (SideBySide $f[2] $f[3]) -and (Inside $f[0] $second) -and (Inside $f[1] $second) -and (Inside $f[2] $first) -and (Inside $f[3] $first)
        if ($ready) { break }
        if ([DateTime]::UtcNow -gt $deadline) { throw "displays did not tile side by side: $($f | ForEach-Object { $_ -join ',' }) on first $first, second $second; $(Get-Content (Join-Path $Dir 'app.err') | Select-String -NotMatch 'i18n_embed|keyring' | Select-Object -Last 60 | Out-String)" }
        Start-Sleep -Milliseconds 200
    } while ($true)
    $tiled = $f
    Write-Output "tiled: $($tiled | ForEach-Object { $_ -join ',' })"
    [void][MultiOutput]::SetCursorPos([int](($second.Left+$second.Right)/2), [int](($second.Top+$second.Bottom)/2))
    TesseraDo 'cycle-layout'
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $f = $handles | ForEach-Object { ,(Frame $_) }
        if (Stacked $f[0] $f[1]) { break }
        if ([DateTime]::UtcNow -gt $deadline) { throw "the second display did not stack: $($f | ForEach-Object { $_ -join ',' }); $(Get-Content (Join-Path $Dir 'app.err') -Raw)" }
        Start-Sleep -Milliseconds 200
    } while ($true)
    Start-Sleep -Seconds 1
    $f = $handles | ForEach-Object { ,(Frame $_) }
    Write-Output "after: $($f | ForEach-Object { $_ -join ',' })"
    if (($f[2] -join ',') -ne ($tiled[2] -join ',') -or ($f[3] -join ',') -ne ($tiled[3] -join ',')) { throw 'the layout command changed the display of the focused window' }
} finally {
    if ($daemon) { Stop-Process -Id $daemon.Id -Force -ErrorAction SilentlyContinue }
    $children | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
}
"#;
