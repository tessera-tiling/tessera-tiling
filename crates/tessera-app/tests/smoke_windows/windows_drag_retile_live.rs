// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "windows")]
use crate::common;

use std::process::Command;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn drag_returns_to_cell_and_drop_over_window_swaps_cells() {
    run("windows_drag_retile_live", "drag");
}

#[test]
#[ignore = "private Windows desktop"]
fn put_windows_back_live() {
    run("put_windows_back_live", "restore");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_right() {
    run("mouse_resize_right", "resize-right");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_left() {
    run("mouse_resize_left", "resize-left");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_title_bar_snap_keeps_split() {
    run("mouse_resize_title_bar_snap_keeps_split", "resize-snap");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_off() {
    run("mouse_resize_off", "resize-off");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_open() {
    run("mouse_resize_open", "resize-open");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_minimum() {
    run("mouse_resize_minimum", "resize-minimum");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_escape() {
    run("mouse_resize_escape", "resize-escape");
}

#[test]
#[ignore = "private Windows desktop"]
fn mouse_resize_failure_includes_log_tail() {
    if !common::test_env::require_profile("mouse_resize_failure_includes_log_tail", &["windows"]) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("failure.ps1");
    std::fs::write(
        &script,
        concat!(
            "$Dir = $PSScriptRoot\n$cellA = @(0,0,100,100)\n$cellB = @(20,0,120,100)\n",
            include_str!("resize.ps1")
        ),
    )
    .unwrap();
    let log = format!("old entry\n{}last entry\n", "detail\n".repeat(79));
    std::fs::write(dir.path().join("app.err"), log).unwrap();
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .output()
        .expect("PowerShell");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(error.contains("expected side-by-side tiles"), "{error}");
    assert!(error.contains("last entry"), "{error}");
    assert!(!error.contains("old entry"), "{error}");
}

pub(super) fn run(test: &'static str, mode: &str) {
    if !common::test_env::require_profile(test, &["windows"]) {
        return;
    }
    crate::windows_live::wait_for_clear_desktop();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("drag.ps1");
    std::fs::write(
        &script,
        SCRIPT
            .replace("# FIRST_START_SCENARIO", include_str!("first_start.ps1"))
            .replace("# RESIZE_SCENARIO", include_str!("resize.ps1")),
    )
    .unwrap();
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        )
        .arg(dir.path())
        .arg(mode)
        .output()
        .expect("PowerShell");
    println!("{}", String::from_utf8_lossy(&output.stdout));
    eprintln!("{}", String::from_utf8_lossy(&output.stderr));
    assert!(
        output.status.success(),
        "Windows drag test failed: {}",
        output.status
    );
    let hit = match mode {
        "resize-left" => 10,
        "resize-right" | "resize-off" | "resize-open" | "resize-minimum" | "resize-escape" => 11,
        _ => return,
    };
    let expected = format!("resize press owner=True hit={hit} loop=True");
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == expected),
        "missing {expected}"
    );
}

const SCRIPT: &str = r#"
param($App, $Dir, $Fixture, [switch]$NoActivate, [int]$MinimumWidth)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
if ($Fixture -notlike "resize-*" -and $Fixture -notin @("drag","restore","welcome")) {
    if ($NoActivate) {
        Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System.Windows.Forms;
public sealed class BackgroundResizeFixture : Form {
    protected override bool ShowWithoutActivation { get { return true; } }
}
'@
        $form = New-Object BackgroundResizeFixture
    } else {
        $form = New-Object System.Windows.Forms.Form
    }
    $form.Text = $Fixture
    $form.Width = 500; $form.Height = 400
    if ($MinimumWidth) { $form.MinimumSize = New-Object System.Drawing.Size($MinimumWidth, 0) }
    if ($env:TESSERA_SNAP_DIR) {
        # The shell can snap and Tessera can retile between two parent observations.
        $form.Add_ResizeBegin({ $script:dragHeight = $form.Height })
        $form.Add_SizeChanged({
            if ($script:dragHeight -and $form.Height -lt 0.75 * $script:dragHeight -and
                [System.Windows.Forms.Control]::MouseButtons -eq [System.Windows.Forms.MouseButtons]::None) {
                Set-Content (Join-Path $env:TESSERA_SNAP_DIR "$Fixture.snap") $form.Height
            }
        })
    }
    [System.Windows.Forms.Application]::Run($form)
    exit
}
if (-not [Environment]::UserInteractive) { throw 'interactive desktop required' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class MouseTest {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] struct GUITHREADINFO {
        public uint cbSize, flags;
        public IntPtr active, focus, capture, menuOwner, moveSize, caret;
        public RECT caretRect;
    }
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT point);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint msg, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr processId);
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref GUITHREADINFO info);

    public static int? HitTest(IntPtr h, POINT point) {
        const uint WM_NCHITTEST = 0x84, SMTO_ABORTIFHUNG = 2;
        IntPtr coords = new IntPtr((point.x & 0xffff) | (point.y << 16));
        UIntPtr hit;
        if (h == IntPtr.Zero || SendMessageTimeoutW(h, WM_NCHITTEST, UIntPtr.Zero, coords, SMTO_ABORTIFHUNG, 200, out hit) == IntPtr.Zero)
            return null;
        return unchecked((int)hit.ToUInt64());
    }

    public static IntPtr? MoveSizeWindow(IntPtr h) {
        const uint GUI_INMOVESIZE = 2;
        uint thread = GetWindowThreadProcessId(h, IntPtr.Zero);
        GUITHREADINFO info = new GUITHREADINFO();
        info.cbSize = (uint)Marshal.SizeOf(typeof(GUITHREADINFO));
        if (thread == 0 || !GetGUIThreadInfo(thread, ref info)) return null;
        return (info.flags & GUI_INMOVESIZE) != 0 ? info.moveSize : IntPtr.Zero;
    }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public MOUSEINPUT mouse; [FieldOffset(8)] public KEYBDINPUT key; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int width, int height, uint flags);
    public static bool Raise(IntPtr h) {
        const uint SWP_NOSIZE = 1, SWP_NOMOVE = 2, SWP_NOACTIVATE = 16;
        const uint flags = SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE;
        IntPtr topmost = new IntPtr(-1), notTopmost = new IntPtr(-2);
        return SetWindowPos(h, topmost, 0, 0, 0, 0, flags) && SetWindowPos(h, notTopmost, 0, 0, 0, 0, flags);
    }
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern uint SendInput(uint count, INPUT[] input, int size);
    public static void Button(uint flags) { var i = new INPUT { type=0, mouse=new MOUSEINPUT { flags=flags } }; if (SendInput(1, new[]{i}, Marshal.SizeOf(typeof(INPUT))) != 1) throw new Exception("SendInput failed"); }
    public static void Escape() {
        const ushort VK_ESCAPE = 0x1b;
        const uint KEYEVENTF_KEYUP = 2;
        var input = new[] { new INPUT { type=1, key=new KEYBDINPUT { vk=VK_ESCAPE } }, new INPUT { type=1, key=new KEYBDINPUT { vk=VK_ESCAPE, flags=KEYEVENTF_KEYUP } } };
        if (SendInput(2, input, Marshal.SizeOf(typeof(INPUT))) != 2) throw new Exception("SendInput Escape failed");
    }
}
'@
function Frame($handle) {
    $r = New-Object MouseTest+RECT
    if (-not [MouseTest]::GetWindowRect($handle, [ref]$r)) { throw 'GetWindowRect failed' }
    return ,@($r.left,$r.top,$r.right,$r.bottom)
}
function Near($a, $b) {
    for ($i=0; $i -lt 4; $i++) { if ([Math]::Abs($a[$i] - $b[$i]) -gt 10) { return $false } }
    return $true
}
function Drag($handle, $from, $to, $cell) {
    [void][MouseTest]::BringWindowToTop($handle); [void][MouseTest]::SetForegroundWindow($handle); Start-Sleep -Milliseconds 300
    [void][MouseTest]::SetCursorPos($from[0], $from[1]); Start-Sleep -Milliseconds 300
    [MouseTest]::Button(2)
    $logStart = (Get-Item (Join-Path $Dir 'app.err')).Length
    try {
        for ($i=1; $i -le 20; $i++) {
            [void][MouseTest]::SetCursorPos([int]($from[0]+($to[0]-$from[0])*$i/20), [int]($from[1]+($to[1]-$from[1])*$i/20))
            Start-Sleep -Milliseconds 30
        }
        if (Near (Frame $handle) $cell) { throw 'window did not move during held pointer drag' }
        $logStream = [IO.File]::Open((Join-Path $Dir 'app.err'), 'Open', 'Read', 'ReadWrite')
        try { [void]$logStream.Seek($logStart, 'Begin'); $reader = [IO.StreamReader]::new($logStream); $dragLog = $reader.ReadToEnd() } finally { $logStream.Dispose() }
        Write-Host "held drag: $(([regex]::Matches($dragLog, 'relayout="window-topology"')).Count) topology relayouts, $(([regex]::Matches($dragLog, 'WindowDragged')).Count) dragged events"
    } finally {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        [MouseTest]::Button(4)
    }
    return $clock
}
$children = @(); $daemon = $null
try {
    $titles = @("putback-$PID-a","putback-$PID-b")
    if ($Fixture -eq 'resize-snap') { $env:TESSERA_SNAP_DIR = $Dir }
    $limitWidth = 500
    foreach ($title in $titles) {
        $childArgs = @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$PSCommandPath+'"'),'unused','unused',$title)
        if ($Fixture -eq 'resize-minimum') { $childArgs += @('-MinimumWidth', $limitWidth) }
        $children += Start-Process powershell.exe -PassThru -ArgumentList $childArgs -RedirectStandardOutput (Join-Path $Dir "$title.out") -RedirectStandardError (Join-Path $Dir "$title.err")
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        $children[0].Refresh(); $children[1].Refresh()
        $a = $children[0].MainWindowHandle; $b = $children[1].MainWindowHandle
        if ($a -ne [IntPtr]::Zero -and $b -ne [IntPtr]::Zero) { break }
        if ([DateTime]::UtcNow -gt $deadline) { throw "fixture windows not mapped: $(($children | ForEach-Object { $_.Refresh(); 'pid='+$_.Id+' exited='+$_.HasExited+' title='+$_.MainWindowTitle+' handle='+$_.MainWindowHandle }) -join '; '); stderr=$(Get-Content (Join-Path $Dir 'tessera-retile-a.err') -Raw) / $(Get-Content (Join-Path $Dir 'tessera-retile-b.err') -Raw); stdout=$(Get-Content (Join-Path $Dir 'tessera-retile-a.out') -Raw)" }
        Start-Sleep -Milliseconds 100
    } while ($true)
    $env:APPDATA = Join-Path $Dir 'config'; $env:LOCALAPPDATA = Join-Path $Dir 'local'
    # Tessera reads its settings below XDG_CONFIG_HOME, not below APPDATA.
    $env:XDG_CONFIG_HOME = $env:APPDATA
    New-Item -ItemType Directory -Force -Path (Join-Path $env:APPDATA 'tessera') | Out-Null
    if ($Fixture -eq 'welcome') {
        # FIRST_START_SCENARIO
        return
    }
    Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') "tiling-enabled: true`nlayout-suggestions: false`nmouse-swaps-windows: true`nfloat-small-windows: false"
    if ($Fixture -like 'resize-*') {
        $enabled = if ($Fixture -eq 'resize-off') { 'false' } else { 'true' }
        $yaml = "tiling-enabled: true`nlayout-suggestions: false`nmouse-resizes-windows: $enabled`nfloat-small-windows: false`nfloating-is-blacklist: false`nfloating:`n  - id: '*'`n    window-titles:`n      - '^putback-$PID-[abc]$'"
        Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') $yaml
    }
    if ($Fixture -eq 'restore') {
        $yaml = "tiling-enabled: true`nlayout-suggestions: false`nfloat-small-windows: false`nfloating-is-blacklist: false`nfloating:`n  - id: '*'`n    window-titles:`n      - '^putback-$PID-[ab]$'"
        Set-Content (Join-Path $env:APPDATA 'tessera\tessera.yml') $yaml
        $firstA = Frame $a
        $firstB = Frame $b
        function Wait-Position($back) {
            $limit = [DateTime]::UtcNow.AddSeconds(25)
            while ((((Frame $a) -join ',') -eq ($firstA -join ',')) -ne $back -or (((Frame $b) -join ',') -eq ($firstB -join ',')) -ne $back) {
                if ([DateTime]::UtcNow -gt $limit) { throw "Window position timeout: $back" }
                Start-Sleep -Milliseconds 100
            }
        }
        foreach ($round in 1,2) {
            $daemon = Start-Process $App -ArgumentList '--autostart','--tiling-enabled' -PassThru
            Wait-Position $false
            Start-Sleep -Seconds 2
            if ($daemon.HasExited) { throw 'controller exited' }
            & $App do restore-window-positions
            Wait-Position $true
            if ($round -eq 1) {
                & $App do enable-tiling
                Wait-Position $false
                Start-Sleep -Seconds 2
                $daemon.Kill()
                $daemon.WaitForExit()
                $daemon = $null
            }
        }
        exit
    }
    $daemon = Start-Process $App -ArgumentList '--autostart','--tiling-enabled','--log' -PassThru -RedirectStandardOutput (Join-Path $Dir 'app.out') -RedirectStandardError (Join-Path $Dir 'app.err')
    $deadline = [DateTime]::UtcNow.AddSeconds(30); $stable = 0; $previousA = $null; $previousB = $null
    do {
        $cellA = Frame $a; $cellB = Frame $b
        if ($previousA -and $previousB -and (Near $cellA $previousA) -and (Near $cellB $previousB) -and ($cellA[2] -le $cellB[0]+16 -or $cellB[2] -le $cellA[0]+16 -or $cellA[3] -le $cellB[1]+16 -or $cellB[3] -le $cellA[1]+16)) { $stable++ } else { $stable = 0 }
        if ($stable -ge 10 -and (Get-Content (Join-Path $Dir 'app.err') -Raw) -match 'frame plan given to output') { break }
        $previousA = $cellA; $previousB = $cellB
        if ([DateTime]::UtcNow -gt $deadline) { throw "tiling did not settle: $cellA / $cellB; $(Get-Content (Join-Path $Dir 'app.err') -Raw)" }
        Start-Sleep -Milliseconds 100
    } while ($true)
    if ($Fixture -like 'resize-*') {
        # RESIZE_SCENARIO
        return
    }
    $from = @([int](($cellA[0]+$cellA[2])/2),($cellA[1]+15))
    $empty = @([int](($cellA[0]*3+$cellA[2])/4),[int](($cellA[1]+$cellA[3])/2))
    $clock = Drag $a $from $empty $cellA
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        if ((Near (Frame $a) $cellA) -and (Near (Frame $b) $cellB)) {
            Write-Output "return after $($clock.ElapsedMilliseconds) ms"
            if ($clock.ElapsedMilliseconds -gt 1000) { throw 'retile exceeded one second' }
            break
        }
        if ([DateTime]::UtcNow -gt $deadline) { throw "retile failed: $(Frame $a) / $(Frame $b)" }
        Start-Sleep -Milliseconds 20
    } while ($true)
    $target = @([int](($cellB[0]+$cellB[2])/2),[int](($cellB[1]+$cellB[3])/2))
    $null = Drag $a $from $target $cellA
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        if ((Near (Frame $a) $cellB) -and (Near (Frame $b) $cellA)) { Write-Output 'swap observed'; break }
        if ([DateTime]::UtcNow -gt $deadline) { throw "swap failed: $(Frame $a) / $(Frame $b); $(Get-Content (Join-Path $Dir 'app.err') -Raw)" }
        Start-Sleep -Milliseconds 20
    } while ($true)
} finally {
    if ($daemon) { Stop-Process -Id $daemon.Id -Force -ErrorAction SilentlyContinue }
    $children | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
}
"#;
