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
    exercise(false);
}
#[test]
#[ignore = "requires a private desktop with two displays"]
fn windows_return() {
    if !common::test_env::require_profile("windows_return", &["windows"]) {
        return;
    }
    exercise(true);
}
fn exercise(returning: bool) {
    if crate::windows_live::banner_visible() {
        let duration = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "(Get-ItemProperty -Path 'HKCU:\\Control Panel\\Accessibility' -Name MessageDuration -ErrorAction SilentlyContinue).MessageDuration"])
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(5);
        let deadline =
            std::time::Instant::now() + std::time::Duration::from_secs(duration.saturating_add(5));
        while crate::windows_live::banner_visible() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if crate::windows_live::banner_visible() {
            let owner = crate::windows_live::banner_description()
                .unwrap_or_else(|| "unknown owner".to_owned());
            let case = if returning {
                "windows_return"
            } else {
                "multi_output_layout_command_acts_on_the_pointer_output"
            };
            common::test_env::unrun(case, "notification", &owner);
            return;
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("multi_output.ps1");
    std::fs::write(&script, SCRIPT).unwrap();
    let output = Command::new("powershell.exe")
        .env("TESSERA_RETURN", if returning { "1" } else { "0" })
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        )
        .arg(dir.path())
        .output()
        .expect("PowerShell");
    println!("{}", String::from_utf8_lossy(&output.stdout));
    eprintln!("{}", String::from_utf8_lossy(&output.stderr));
    if output.status.code() == Some(3) {
        common::test_env::unrun(
            "windows_return",
            "DisplaySwitch",
            String::from_utf8_lossy(&output.stdout).trim(),
        );
        return;
    }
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
    # Windows lets only the owner of a window cloak it, so the test asks with a file.
    $ask = Join-Path $Dir "cloak-$Fixture"; $script:cloaked = 0
    $timer = New-Object System.Windows.Forms.Timer
    $timer.Interval = 100
    $timer.Add_Tick({
        $cloak = [int](Test-Path $ask)
        if ($cloak -eq $script:cloaked) { return }
        $dwm = Add-Type -PassThru -Name Dwm -Namespace Fixture -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, uint attribute, ref int value, uint size);'
        $hr = $dwm::DwmSetWindowAttribute($form.Handle, 13, [ref]$cloak, 4)
        Set-Content "$ask.new" ('{0} 0x{1:X8}' -f $cloak, $hr)
        # The test can be reading the old answer: the next tick tries again.
        try { Move-Item -Force "$ask.new" "$ask.done" -ErrorAction Stop; $script:cloaked = $cloak } catch { }
    })
    $timer.Start()
    [System.Windows.Forms.Application]::Run($form)
    exit
}
if (-not [Environment]::UserInteractive) { throw 'interactive desktop required' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class MultiOutput {
    [ComImport,Guid("A5CD92FF-29BE-454C-8D04-D82879FB3F1B"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDesktop { int IsWindowOnCurrentVirtualDesktop(IntPtr h); Guid GetWindowDesktopId(IntPtr h); }
    public static Guid Desktop(IntPtr h) {
      var manager=(IDesktop)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("AA509086-5CA9-4C25-8F95-589D3C07B48A")));
      return manager.GetWindowDesktopId(h);
    }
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
        $answer = & $App do $action 2>&1 | Out-String
        if ($LASTEXITCODE -eq 0) { return }
        if ([DateTime]::UtcNow -gt $deadline) { throw "tessera do $action failed: $answer; $(Get-Content (Join-Path $Dir 'app.err') -Raw)" }
        Start-Sleep -Milliseconds 500
    } while ($true)
}
function Unrun($why) { Write-Output $why; exit 3 }
$screens = [System.Windows.Forms.Screen]::AllScreens
if ($env:TESSERA_RETURN -eq '1' -and $screens.Count -ne 2) { Unrun "two displays required, found $($screens.Count)" }
if ($screens.Count -lt 2) { throw "two displays required, found $($screens.Count)" }
$first = ($screens | Where-Object Primary)[0].WorkingArea
$second = ($screens | Where-Object { -not $_.Primary })[0].WorkingArea
$children = @(); $daemon = $null
try {
    # Second display first, so the last window opened is on the first display.
    $fixtures = @(@('tessera-mo-2a',$second), @('tessera-mo-2b',$second), @('tessera-mo-1a',$first), @('tessera-mo-1b',$first))
    foreach ($w in $fixtures) {
        $children += Start-Process powershell.exe -PassThru -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$PSCommandPath+'"'),'unused',('"'+$Dir+'"'),$w[0],($w[1].Left+40),($w[1].Top+40))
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
    # Tessera reads its settings below XDG_CONFIG_HOME, not below APPDATA.
    $env:XDG_CONFIG_HOME = $env:APPDATA
    New-Item -ItemType Directory -Force -Path (Join-Path $env:APPDATA 'tessera') | Out-Null
    # The console that runs this test sits on the first display; floating it leaves that display to the fixture pair.
    Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') "tiling-enabled: true`nlayout-suggestions: false`nfloat-small-windows: false`nfocus-follows-mouse: true`nfloating:`n  - process_name: WindowsTerminal.exe`n  - process_name: conhost.exe`nlayouts:`n  - tall`n  - wide"
    if ($env:TESSERA_RETURN -eq '1') {
        Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') "tiling-enabled: true`nlayout-suggestions: false`nfloat-small-windows: false`nfloating-is-blacklist: false`nfloating:`n  - id: '*'`n    window-titles:`n      - '^tessera-mo-'`nlayouts: [tall]"
    }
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
    if ($env:TESSERA_RETURN -eq '1') {
        function Await($step, [scriptblock]$condition) {
            $limit=[DateTime]::UtcNow.AddSeconds(25)
            do {
                if (& $condition) {return}
                [System.Windows.Forms.Application]::DoEvents()
                # An open file cannot be replaced, so leave Tessera time to save.
                Start-Sleep -Milliseconds 200
            } while ([DateTime]::UtcNow -lt $limit)
            $places = Get-ChildItem $env:LOCALAPPDATA -Filter monitor-arrangements.json -Recurse | Get-Content -Raw
            throw "timeout: $step; screens $([System.Windows.Forms.Screen]::AllScreens.Count); saved $($saved -join ','); now $($handles | ForEach-Object { (Frame $_) -join ',' }); $places; $(Get-Content (Join-Path $Dir 'app.err') -Tail 40 | Out-String)"
        }
        function Recorded($n) {
            $file=Get-ChildItem $env:LOCALAPPDATA -Filter monitor-arrangements.json -Recurse | Select-Object -First 1
            if (!$file) {return $false}
            # Tessera replaces the file at any moment: share it fully, and ask again when it is gone.
            try {
                $stream = [IO.File]::Open($file.FullName, 'Open', 'Read', 'ReadWrite, Delete')
                try { $text = (New-Object IO.StreamReader $stream).ReadToEnd() } finally { $stream.Dispose() }
            } catch { return $false }
            return (($text | ConvertFrom-Json).store[0][0].Count -eq $n)
        }
        Await 'the first record of two displays' { Recorded 2 }
        $saved = Frame $handles[0]
        $desktop = [MultiOutput]::Desktop($handles[0])
        $ask = Join-Path $Dir 'cloak-tessera-mo-2a'
        function Cloak($on) {
            if ($on) { Set-Content $ask '' } else { Remove-Item $ask }
            $answer = "$([int]$on) 0x00000000"
            Await "cloak $on" { (Test-Path "$ask.done") -and (Get-Content "$ask.done" -ErrorAction SilentlyContinue) -eq $answer }
        }
        try {
            Cloak $true
            $start=[DateTime]::UtcNow
            Await 'two seconds under the cloak' { ([DateTime]::UtcNow-$start).TotalSeconds -gt 2 -and (Recorded 2) }
            DisplaySwitch.exe /internal
            try { Await 'one display' { [System.Windows.Forms.Screen]::AllScreens.Count -eq 1 } } catch { Unrun 'DisplaySwitch did not leave one display' }
            Await 'the record of one display' { Recorded 1 }
        } finally {
            DisplaySwitch.exe /extend
            Cloak $false
        }
        Await 'the return of the window' { (Recorded 2) -and (((Frame $handles[0]) -join ',') -eq ($saved -join ',')) }
        if ([MultiOutput]::Desktop($handles[0]) -ne $desktop) {throw 'desktop changed'}
        return
    }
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
