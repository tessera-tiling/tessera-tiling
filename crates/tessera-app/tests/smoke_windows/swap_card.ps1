# SPDX-License-Identifier: GPL-3.0-or-later
# Reads and presses the windows of Tessera itself for swap_card_live.rs: one request per line on
# stdin, one JSON answer per line on stdout. It starts no window and never looks at another process.
param($App)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class Card {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    delegate bool Visit(IntPtr h, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visit visit, IntPtr data);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT rect);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, uint flags);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int index);
    [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint flags);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attribute, out int value, int size);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint action, uint size, ref int value, uint flags);
    [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint action, uint size, IntPtr value, uint flags);

    public static IntPtr[] WindowsOf(uint wanted) {
        var found = new List<IntPtr>();
        EnumWindows((h, data) => {
            uint process;
            GetWindowThreadProcessId(h, out process);
            if (process == wanted && IsWindowVisible(h)) found.Add(h);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }
    // Whether a part of the window is on a monitor and the window manager draws it. A cloaked window
    // counts as visible and shows its elements, but nobody sees it.
    public static bool Stands(IntPtr h) {
        if (!IsWindowVisible(h)) return false;
        int cloaked;
        if (DwmGetWindowAttribute(h, 14, out cloaked, 4) != 0) {
            if (!IsWindowVisible(h)) return false;
            throw new Exception("DWMWA_CLOAKED failed");
        }
        if (cloaked != 0) return false;
        // GWL_EXSTYLE, WS_EX_LAYERED and LWA_ALPHA: the card fades through its window alpha.
        if ((GetWindowLongW(h, -20) & 0x80000) != 0) {
            uint key, flags;
            byte alpha;
            if (!GetLayeredWindowAttributes(h, out key, out alpha, out flags)) {
                if (!IsWindowVisible(h)) return false;
                throw new Exception("GetLayeredWindowAttributes failed");
            }
            if ((flags & 2) != 0 && alpha == 0) return false;
        }
        return IsWindowVisible(h) && MonitorFromWindow(h, 0) != IntPtr.Zero;
    }
    public static int[] Bounds(IntPtr h) {
        RECT r;
        if (!GetWindowRect(h, out r)) throw new Exception("no window rectangle");
        return new[] { r.left, r.top, r.right - r.left, r.bottom - r.top };
    }
    // Whether Windows animates the content of windows: the setting behind Reduce Motion.
    public static bool Animated() {
        int value = 0;
        if (!SystemParametersInfo(0x1042, 0, ref value, 0)) throw new Exception("SPI_GETCLIENTAREAANIMATION failed");
        return value != 0;
    }
    public static void Animate(bool on) {
        if (!SystemParametersInfo(0x1043, 0, new IntPtr(on ? 1 : 0), 2)) throw new Exception("SPI_SETCLIENTAREAANIMATION failed");
    }
}
'@
# The names of the elements hold more than ASCII.
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
# Before any window is read: the rectangles and captures are then real pixels at every scale.
$null = [Card]::SetProcessDPIAware()
$auto = [System.Windows.Automation.AutomationElement]
$types = [System.Windows.Automation.ControlType]
$tree = [System.Windows.Automation.TreeScope]
$all = [System.Windows.Automation.Condition]::TrueCondition
$animated = [Card]::Animated()
$script:card = [IntPtr]::Zero

# The elements of each visible window of $Process, one list for each window. A window that leaves
# during the look is not listed.
function Shown($Process) {
    foreach ($handle in [Card]::WindowsOf($Process)) {
        try {
            $root = $auto::FromHandle($handle)
            $elements = @($root) + @($root.FindAll($tree::Descendants, $all))
        } catch {
            if ([Card]::IsWindowVisible($handle)) { throw }
            continue
        }
        @{ handle = $handle; elements = $elements }
    }
}
function Name-Of($Element) {
    # An element can leave during the look.
    try { [string]$Element.Current.Name } catch { '' }
}
# The buttons of the window frame are not of Tessera.
function Test-Button($Element) {
    try {
        $Element.Current.ControlType -eq $types::Button -and
            $Element.Current.AutomationId -notin 'Close', 'Minimize', 'Maximize', 'Restore', 'Minimize-Restore', 'Maximize-Restore'
    } catch { $false }
}
function Test-Says($Window, [string]$Text) {
    foreach ($element in $Window.elements) { if ((Name-Of $element).Contains($Text)) { return $true } }
    return $false
}
function Within([double]$Seconds, [scriptblock]$Find) {
    $limit = [DateTime]::UtcNow.AddSeconds($Seconds)
    do {
        $found = @(& $Find)
        if ($found) { return $found[0] }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $limit)
}
function Answer($Request) {
    switch ($Request.op) {
        'said' {
            $said = @(foreach ($window in @(Shown $Request.pid)) {
                foreach ($element in $window.elements) {
                    $name = Name-Of $element
                    if ($name) { @{ button = [bool](Test-Button $element); name = $name } }
                }
            })
            # Windows PowerShell 5.1 can write an array that a function returns as an object with
            # `value` and `Count`. As a property it stays a plain array.
            return @{ elements = $said }
        }
        'stands' {
            foreach ($window in @(Shown $Request.pid)) {
                if ((Test-Says $window $Request.says) -and [Card]::Stands($window.handle)) { return $true }
            }
            return $false
        }
        'press' {
            $button = Within 8 {
                foreach ($window in @(Shown $Request.pid)) {
                    if (-not (Test-Says $window $Request.says)) { continue }
                    foreach ($element in $window.elements) {
                        if ((Test-Button $element) -and (Name-Of $element) -eq $Request.label) { return $element }
                    }
                }
            }
            if (-not $button) { throw "no window that says '$($Request.says)' has the button '$($Request.label)'" }
            $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            return $true
        }
        'layouts' {
            # A second start only hands the request over to the application of the case.
            $env:XDG_CONFIG_HOME = $Request.dir; $env:APPDATA = $Request.dir; $env:LOCALAPPDATA = $Request.dir; $env:TESSERA_LANG = 'en'
            $null = Start-Process $App -ArgumentList '--preferences' -PassThru -WindowStyle Hidden
            $page = Within 20 {
                foreach ($window in @(Shown $Request.pid)) {
                    foreach ($element in $window.elements) {
                        $pattern = $null
                        if ((Name-Of $element) -ne $Request.page) { continue }
                        if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) { return $pattern }
                    }
                }
            }
            if (-not $page) { throw 'Preferences shows no Layouts page to pick' }
            $page.Select()
            return $true
        }
        'pixels' {
            # The window of the card alone, as it is on the screen. Nothing while there is none.
            if ($script:card -eq [IntPtr]::Zero) {
                foreach ($window in @(Shown $Request.pid)) { if (Test-Says $window $Request.says) { $script:card = $window.handle } }
            }
            if ($script:card -eq [IntPtr]::Zero -or -not [Card]::IsWindowVisible($script:card)) { return $null }
            $at = [Card]::Bounds($script:card)
            $bitmap = New-Object System.Drawing.Bitmap $at[2], $at[3]
            $canvas = [System.Drawing.Graphics]::FromImage($bitmap)
            $stream = New-Object System.IO.MemoryStream
            try {
                $canvas.CopyFromScreen($at[0], $at[1], 0, 0, $bitmap.Size)
                $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Bmp)
                $hash = [System.Security.Cryptography.SHA256]::Create().ComputeHash($stream.ToArray())
                return [BitConverter]::ToString($hash)
            } finally { $canvas.Dispose(); $bitmap.Dispose(); $stream.Dispose() }
        }
        'animate' { [Card]::Animate([bool]$Request.on); return [Card]::Animated() }
        default { throw "unknown request $($Request.op)" }
    }
}
try {
    while ($null -ne ($line = [Console]::In.ReadLine())) {
        try { $answer = @{ ok = (Answer ($line | ConvertFrom-Json)) } } catch { $answer = @{ error = "$_" } }
        [Console]::Out.WriteLine((ConvertTo-Json -Compress -Depth 5 -InputObject $answer))
    }
} finally {
    if ([Card]::Animated() -ne $animated) { [Card]::Animate($animated) }
}
