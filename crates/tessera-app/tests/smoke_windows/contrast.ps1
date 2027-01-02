# SPDX-License-Identifier: GPL-3.0-or-later
# Opens Preferences in the program and turns the contrast theme on and off under it. The supervisor
# that starts this test puts the setting back.
param($App, $Dir)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
public static class ContrastSwitch {
    delegate bool Visit(IntPtr window, IntPtr data);
    [StructLayout(LayoutKind.Sequential)]
    struct HighContrast { public uint size; public uint flags; public IntPtr scheme; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SystemParametersInfoW(uint action, uint size, ref HighContrast value, uint flags);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visit visit, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr window, string name);
    [DllImport("user32.dll")]
    static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, IntPtr w, IntPtr l, uint flags, uint wait, out IntPtr result);
    public static bool On {
        get { return (Read().flags & 1) != 0; }
        set {
            var setting = Read();
            setting.flags = value ? setting.flags | 1u : setting.flags & ~1u;
            if (!SystemParametersInfoW(0x43, setting.size, ref setting, 2)) throw new Win32Exception();
        }
    }
    static HighContrast Read() {
        var setting = new HighContrast { size = (uint)Marshal.SizeOf(typeof(HighContrast)) };
        if (!SystemParametersInfoW(0x42, setting.size, ref setting, 0)) throw new Win32Exception();
        return setting;
    }
    // platform/window.rs marks the Preferences window with 1.
    public static IntPtr Preferences() {
        var found = IntPtr.Zero;
        EnumWindows((window, data) => {
            if (!IsWindowVisible(window) || GetPropW(window, "TesseraPreferencesWindow") != (IntPtr)1) return true;
            found = window;
            return false;
        }, IntPtr.Zero);
        return found;
    }
    public static int Owner(IntPtr window) { uint process; GetWindowThreadProcessId(window, out process); return (int)process; }
    public static bool Answers(IntPtr window) {
        IntPtr result;
        return SendMessageTimeoutW(window, 0, IntPtr.Zero, IntPtr.Zero, 2, 5000, out result) != IntPtr.Zero;
    }
}
'@
function Wait-Until([scriptblock]$condition) {
    $limit = [DateTime]::UtcNow.AddSeconds(60)
    while (-not (& $condition)) {
        if ($daemon.HasExited) { throw "Tessera ended with $($daemon.ExitCode) at $step" }
        if ([DateTime]::UtcNow -gt $limit) { throw "Timeout at ${step}: $condition" }
        Start-Sleep -Milliseconds 100
    }
}
$env:TESSERA_LANG = 'en'
if ([ContrastSwitch]::Preferences() -ne [IntPtr]::Zero) { throw 'A Preferences window is already open' }
foreach ($theme in 'auto', 'light', 'dark') {
    $env:XDG_CONFIG_HOME = Join-Path $Dir $theme
    $settings = Join-Path $env:XDG_CONFIG_HOME 'tessera'
    New-Item -ItemType Directory -Path $settings | Out-Null
    # An explicit answer keeps the welcome window away, and off leaves every other window in place.
    Set-Content -Encoding ascii (Join-Path $settings 'tessera.yml') "layouts: [tall]`ntiling-enabled: false`nlayout-suggestions: false`ntheme: $theme"
    $step = "$theme start"
    $daemon = Start-Process $App -PassThru
    $null = $daemon.Handle
    $shown = $null
    try {
        Wait-Until { [ContrastSwitch]::Preferences() -ne [IntPtr]::Zero }
        $window = [ContrastSwitch]::Preferences()
        $shown = Get-Process -Id ([ContrastSwitch]::Owner($window))
        $null = $shown.Handle
        foreach ($transition in 1..40) {
            $on = $transition % 2 -eq 1
            $step = "$theme transition $transition on=$on"
            Write-Output $step
            [ContrastSwitch]::On = $on
            Wait-Until { [ContrastSwitch]::On -eq $on }
            # The colours arrive on a worker thread after the setting.
            Start-Sleep -Milliseconds 700
            if ($shown.HasExited) { throw "Preferences ended with $($shown.ExitCode) at $step" }
            Wait-Until { [ContrastSwitch]::Preferences() -eq $window -and [ContrastSwitch]::Answers($window) }
        }
    } finally {
        foreach ($process in $shown, $daemon) {
            if ($process -and !$process.HasExited) {
                Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
                $null = $process.WaitForExit(5000)
            }
        }
    }
}
Write-Output 'survived auto light dark'
