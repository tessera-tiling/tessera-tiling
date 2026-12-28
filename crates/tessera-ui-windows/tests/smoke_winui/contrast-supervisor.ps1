# SPDX-License-Identifier: GPL-3.0-or-later
# Run in an isolated interactive desktop, from the workspace root.
param([switch]$CrashProbe)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
public static class ContrastSupervisor {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct HighContrast { public uint size; public uint flags; public IntPtr scheme; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SystemParametersInfoW(uint action, uint size, ref HighContrast value, uint flags);
    static HighContrast Read() {
        var value = new HighContrast { size = (uint)Marshal.SizeOf(typeof(HighContrast)) };
        if (!SystemParametersInfoW(0x42, value.size, ref value, 0)) throw new Win32Exception();
        return value;
    }
    public static uint Flags() { return Read().flags; }
    public static string Scheme() { return Marshal.PtrToStringUni(Read().scheme); }
    public static void Restore(uint flags, string scheme) {
        IntPtr name = scheme == null ? IntPtr.Zero : Marshal.StringToHGlobalUni(scheme);
        try {
            var value = new HighContrast { size = (uint)Marshal.SizeOf(typeof(HighContrast)), flags = flags, scheme = name };
            if (!SystemParametersInfoW(0x43, value.size, ref value, 2)) throw new Win32Exception();
        } finally { Marshal.FreeHGlobal(name); }
    }
}
'@
$flags = [ContrastSupervisor]::Flags()
$scheme = [ContrastSupervisor]::Scheme()
if (($flags -band 1) -ne 0) { throw 'This regression requires contrast to be off at startup.' }
$exitCode = 1
try {
    $env:TESSERA_CONTRAST_SUPERVISED = '1'
    if ($CrashProbe) { $env:TESSERA_CONTRAST_CRASH_PROBE = '1' }
    & cargo nextest run --locked --run-ignored only -p tessera-ui-windows --test smoke_winui preferences_failure_caption_survives_contrast_switches --no-capture
    $exitCode = $LASTEXITCODE
} finally {
    Remove-Item Env:TESSERA_CONTRAST_SUPERVISED -ErrorAction SilentlyContinue
    Remove-Item Env:TESSERA_CONTRAST_CRASH_PROBE -ErrorAction SilentlyContinue
    [ContrastSupervisor]::Restore($flags, $scheme)
    $restored = [ContrastSupervisor]::Flags()
    $restoredScheme = [ContrastSupervisor]::Scheme()
    if (($restored -band 1) -ne ($flags -band 1) -or $restoredScheme -ne $scheme) { throw "Contrast restore failed: before=$flags/$scheme after=$restored/$restoredScheme" }
    Write-Host "Contrast restored: before=$flags after=$restored"
}
exit $exitCode
