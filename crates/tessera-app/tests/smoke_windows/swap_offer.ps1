# SPDX-License-Identifier: GPL-3.0-or-later
# The hands and eyes of swap_offer_live.rs: one request per line on stdin, one JSON answer per line on
# stdout. With -Window it is one of the fixture windows instead.
param($App, $Dir, [int]$Window, [int]$MinimumWidth, [int]$MinimumHeight)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Native {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public MOUSEINPUT mouse; [FieldOffset(8)] public KEYBDINPUT key; }
    [DllImport("user32.dll")] static extern uint SendInput(uint count, INPUT[] input, int size);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT rect);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attribute, out RECT value, int size);

    // The frame a person sees: Windows adds an invisible border to the window rectangle.
    public static int[] Frame(IntPtr h) {
        const int DWMWA_EXTENDED_FRAME_BOUNDS = 9;
        RECT r;
        if (DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, out r, Marshal.SizeOf(typeof(RECT))) != 0) throw new Exception("no frame bounds");
        return new[] { r.left, r.top, r.right - r.left, r.bottom - r.top };
    }
    public static int[] InvisibleBorder(IntPtr h) {
        RECT r;
        if (!GetWindowRect(h, out r)) throw new Exception("no window rectangle");
        int[] seen = Frame(h);
        return new[] { r.right - r.left - seen[2], r.bottom - r.top - seen[3] };
    }
    static void Send(INPUT[] input) {
        if (SendInput((uint)input.Length, input, Marshal.SizeOf(typeof(INPUT))) != input.Length) throw new Exception("SendInput failed");
    }
    public static void Click(int x, int y) {
        if (!SetCursorPos(x, y)) throw new Exception("SetCursorPos failed");
        System.Threading.Thread.Sleep(100);
        Send(new[] { new INPUT { type = 0, mouse = new MOUSEINPUT { flags = 2 } }, new INPUT { type = 0, mouse = new MOUSEINPUT { flags = 4 } } });
    }
    public static void Chord(ushort[] keys) {
        var input = new INPUT[keys.Length * 2];
        for (int i = 0; i < keys.Length; i++) {
            input[i] = new INPUT { type = 1, key = new KEYBDINPUT { vk = keys[i] } };
            input[input.Length - 1 - i] = new INPUT { type = 1, key = new KEYBDINPUT { vk = keys[i], flags = 2 } };
        }
        Send(input);
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string className, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int size);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);

    // The windows of the shell's notices and of Notification Center. UI Automation does not list
    // them under its root, so they are found by their class, and the one in front by its handle.
    public static IntPtr[] CoreWindows() {
        var found = new System.Collections.Generic.List<IntPtr>();
        for (IntPtr h = IntPtr.Zero; (h = FindWindowEx(IntPtr.Zero, h, "Windows.UI.Core.CoreWindow", null)) != IntPtr.Zero; )
            if (IsWindowVisible(h)) found.Add(h);
        IntPtr front = GetForegroundWindow();
        if (front != IntPtr.Zero && !found.Contains(front)) found.Add(front);
        return found.ToArray();
    }
    public static string Title(IntPtr h) {
        var text = new System.Text.StringBuilder(200);
        GetWindowText(h, text, text.Capacity);
        return text.ToString();
    }
    public static uint ProcessOf(IntPtr h) {
        uint process;
        GetWindowThreadProcessId(h, out process);
        return process;
    }
    // The visible windows of command-line programs: a start that opens one more has one more window
    // to arrange.
    public static int Consoles() {
        int count = 0;
        foreach (string name in new[] { "ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS" })
            for (IntPtr h = IntPtr.Zero; (h = FindWindowEx(IntPtr.Zero, h, name, null)) != IntPtr.Zero; )
                if (IsWindowVisible(h)) count++;
        return count;
    }
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(long point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint kind);
    public static IntPtr Top(IntPtr h) { return GetAncestor(h, 2); }
    // Whether the top window `h` is in front all over the rectangle, looked at every 8 pixels and at
    // the last row and column.
    public static bool Uncovered(IntPtr h, int x, int y, int width, int height) {
        if (h == IntPtr.Zero || width <= 0 || height <= 0) return false;
        for (int top = 0; top < height + 7; top += 8)
            for (int left = 0; left < width + 7; left += 8)
                if (Top(WindowFromPoint(((long)(y + Math.Min(top, height - 1)) << 32) | (uint)(x + Math.Min(left, width - 1)))) != h) return false;
        return true;
    }
}
'@
# Before any window: the rectangles, clicks and captures are then real pixels at every scale.
$null = [Native]::SetProcessDPIAware()

if ($Window) {
    $form = New-Object System.Windows.Forms.Form
    $form.Text = "tessera-swap-$Window"
    $form.Add_Shown({
        if ($MinimumWidth -or $MinimumHeight) {
            $border = [Native]::InvisibleBorder($form.Handle)
            $width = if ($MinimumWidth) { $MinimumWidth + $border[0] } else { 0 }
            $height = if ($MinimumHeight) { $MinimumHeight + $border[1] } else { 0 }
            $form.MinimumSize = New-Object System.Drawing.Size($width, $height)
        }
        Set-Content (Join-Path $Dir "window-$Window.ready") $form.Handle
    })
    [System.Windows.Forms.Application]::Run($form)
    exit
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$history = [Windows.UI.Notifications.ToastNotificationManager]::History
$auto = [System.Windows.Automation.AutomationElement]
$tree = [System.Windows.Automation.TreeScope]
$all = [System.Windows.Automation.Condition]::TrueCondition
$log = Join-Path $Dir 'app.err'
$script:daemon = $null; $script:windows = @(); $script:handles = @()
$script:seen = [ordered]@{}; $script:chordAt = [DateTime]::UtcNow; $script:before = 0
$script:toggledAt = [DateTime]::MinValue; $script:quitAt = $null; $script:undrawn = $null
$script:shown = $null; $script:notice = $null; $script:actedAt = [DateTime]::UtcNow
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker

function ToastIds {
    @(Get-ChildItem 'HKCU:\Software\Classes\AppUserModelId' -ErrorAction SilentlyContinue |
        Where-Object { $_.GetValue('DisplayName') -like 'Tessera*' } | ForEach-Object { $_.PSChildName })
}
function Toasts {
    # GetHistory answers newest first.
    @(foreach ($id in ToastIds) { foreach ($toast in $history.GetHistory($id)) { $toast.Content.GetXml() } })
}
# Follows Tessera's own notices in the center since the chord: an offer expires there before a
# wait for its banner ends. It keeps identifiers, button counts and times, never their words.
function Watch-Notices($Title) {
    $held = @(Toasts); [array]::Reverse($held); $plain = 0
    foreach ($xml in $held) {
        $id = [regex]::Match($xml, '(?:arguments|launch)="(\d{15,}-\d+):').Groups[1].Value
        if (-not $id) { $plain++; $id = "no-id$plain" }
        $at = [int]([DateTime]::UtcNow - $script:chordAt).TotalMilliseconds
        if ($script:seen.Contains($id)) { $script:seen[$id].last = $at; continue }
        $script:seen[$id] = @{ first = $at; last = $at; actions = [regex]::Matches($xml, '<action ').Count; hero = $xml.Contains('placement="hero"'); titled = $xml.Contains($Title) }
    }
}
# Every visible element of the notification surfaces of Windows: the banner and Notification Center.
function Surface {
    foreach ($handle in [Native]::CoreWindows()) {
        # Newer builds of Windows 11 draw Notification Center from ShellHost.
        $owner = Get-Process -Id ([Native]::ProcessOf($handle)) -ErrorAction SilentlyContinue
        if ($owner.ProcessName -notin 'ShellExperienceHost', 'ShellHost') { continue }
        $root = $auto::FromHandle($handle)
        if ($root.Current.IsOffscreen) { continue }
        foreach ($element in $root.FindAll($tree::Descendants, $all)) {
            if (-not $element.Current.IsOffscreen) { $element }
        }
    }
}
function Within([double]$Seconds, [scriptblock]$Find) {
    $limit = [DateTime]::UtcNow.AddSeconds($Seconds)
    do {
        $found = @(& $Find)
        if ($found) { return $found[0] }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $limit)
}
# Tessera's newest notice in the history that satisfies $Wanted: its words and its buttons, read
# from its own XML. The history holds only the notices of this application.
function Held([scriptblock]$Wanted) {
    foreach ($xml in @(Toasts)) {
        $document = [xml]$xml
        $body = [string]@($document.SelectNodes('//binding/text') | ForEach-Object { $_.InnerText })[-1]
        $actions = @($document.SelectNodes('//action') | ForEach-Object { $_.content })
        if (& $Wanted $body $actions $xml) { return @{ body = $body; actions = $actions; xml = $xml } }
    }
}
function Within-Item($Item) {
    @($Item) + @($Item.FindAll($tree::Descendants, $all) | Where-Object { -not $_.Current.IsOffscreen })
}
function Named($Root, [string]$Name) {
    $condition = New-Object System.Windows.Automation.PropertyCondition($auto::NameProperty, $Name)
    @($Root.FindAll($tree::Descendants, $condition) | Where-Object { -not $_.Current.IsOffscreen })
}
function First-Line($Notice) { ($Notice.body -split "`n")[0].Trim() }
# The element that draws $Notice, as a banner or in Notification Center: the smallest one around
# its first line that holds its first button, or the list item of a notice without buttons. It never
# goes past the list item or the window of the notice, so it holds no notice of another application.
# Of the other elements only the name is compared; none is kept or printed.
function Drawn($Notice) {
    if (-not $Notice) { return }
    $types = [System.Windows.Automation.ControlType]
    $line = First-Line $Notice
    foreach ($element in Surface) {
        if (-not $element.Current.Name.Contains($line)) { continue }
        $item = $element
        for ($depth = 0; $depth -lt 6 -and $item; $depth++) {
            $type = $item.Current.ControlType
            if ($Notice.actions.Count) { if (@(Named $item $Notice.actions[0]).Count -and (Test-Single $item)) { return $item } }
            elseif ($type -eq $types::ListItem) { return $item }
            if ($type -eq $types::ListItem -or $type -eq $types::Window) { break }
            $item = $walker.GetParent($item)
        }
        if (-not $Notice.actions.Count -and (Test-Single $element)) { return $element }
    }
}
# Whether $Item is at most one notice: the whole Notification Center lists several.
function Test-Single($Item) {
    $condition = New-Object System.Windows.Automation.PropertyCondition($auto::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)
    @($Item.FindAll($tree::Descendants, $condition)).Count -le 1
}
# The list item of Notification Center that holds the first line of $Notice and no other notice, also
# while it is collapsed and hides the buttons.
function Own-Item($Notice) {
    $line = First-Line $Notice
    foreach ($element in Surface) {
        if (-not $element.Current.Name.Contains($line)) { continue }
        for ($item = $element; $item; $item = $walker.GetParent($item)) {
            if ($item.Current.ControlType -ne [System.Windows.Automation.ControlType]::ListItem) { continue }
            if (Test-Single $item) { return $item }
            break
        }
    }
}
# Opens $Item, a notice of Tessera, by a control inside it. Whether there was one to open.
function Expand-Item($Item) {
    foreach ($element in @($Item) + @($Item.FindAll($tree::Descendants, $all))) {
        $pattern = $null
        if (-not $element.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) { continue }
        if ($pattern.Current.ExpandCollapseState -ne [System.Windows.Automation.ExpandCollapseState]::Collapsed) { continue }
        $pattern.Expand()
        return $true
    }
    return $false
}
# Win+N opens Notification Center and Escape closes it while it is in front. The first time after the
# shell started, its window still has the name of the shell; a banner has its own name.
function Test-Center {
    $front = [Native]::GetForegroundWindow()
    $owner = Get-Process -Id ([Native]::ProcessOf($front)) -ErrorAction SilentlyContinue
    $owner.ProcessName -in 'ShellExperienceHost', 'ShellHost' -and [Native]::Title($front) -ne 'New notification'
}
function Open-Center {
    if (Test-Center) { return }
    if (([DateTime]::UtcNow - $script:toggledAt).TotalSeconds -lt 2) { return }
    [Native]::Chord([uint16[]](0x5B, 0x4E))
    $script:toggledAt = [DateTime]::UtcNow
    Start-Sleep -Milliseconds 500
}
function Close-Center {
    for ($try = 0; $try -lt 3 -and (Test-Center); $try++) { [Native]::Chord([uint16[]](0x1B)); Start-Sleep -Milliseconds 500 }
    $script:toggledAt = [DateTime]::MinValue
}
# The element of the notice in the history that satisfies $Wanted, in Notification Center when no
# banner draws it: the notice expires there too, so its real deadline stays. Nothing when the
# history holds no such notice.
function Show-Notice([double]$Seconds, [scriptblock]$Wanted) {
    $script:undrawn = $null
    Within $Seconds {
        if ($Request.text) { Watch-Notices $Request.text }
        $notice = Held $Wanted
        if (-not $notice) { return }
        $item = Drawn $notice
        if ($item) { $script:shown = $notice; return $item }
        # The history holds a notice before its banner is on the screen, and the center hides banners.
        if (-not $script:undrawn) { $script:undrawn = [DateTime]::UtcNow }
        if (([DateTime]::UtcNow - $script:undrawn).TotalSeconds -lt 2) { return }
        if (-not (Test-Center)) {
            [Console]::Error.WriteLine('notice: no banner draws it; opening Notification Center')
            Open-Center
        }
    }
}
function Button($Label) {
    # The close button of Windows can have the same name as the Dismiss button of Tessera.
    $item = Drawn (Held { param($body, $actions) $actions -contains $Label })
    if (-not $item) { return }
    Named $item $Label | Where-Object {
        $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
            $_.Current.AutomationId -notin 'CloseButton', 'DismissButton'
    }
}
function Bounds($Element) {
    $r = $Element.Current.BoundingRectangle
    @([int]$r.X, [int]$r.Y, [int]$r.Width, [int]$r.Height)
}
# The top window that draws $Element.
function Window-Of($Element) {
    while ($Element -and -not $Element.Current.NativeWindowHandle) { $Element = $walker.GetParent($Element) }
    if ($Element) { [Native]::Top([IntPtr]$Element.Current.NativeWindowHandle) } else { [IntPtr]::Zero }
}
# Whether $Item still draws the notice that the last `text` found, at $At and in $Window. What cannot
# be read any more is not the same.
function Test-Same($Item, $At, $Window) {
    try {
        $now = Drawn (Held { param($body, $actions, $xml) $xml -eq $script:notice })
        if (-not $now) { return $false }
        if (-not [System.Windows.Automation.Automation]::Compare($Item, $now)) { return $false }
        if (((Bounds $now) -join ',') -ne ($At -join ',')) { return $false }
        return (Window-Of $now) -eq $Window
    } catch { return $false }
}
# The picture of a swap offer in $Own, the wide image: the application icon is an image too.
function Hero($Own) {
    @(Within-Item $Own | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Image -and $_.Current.BoundingRectangle.Width -ge 200 })[0]
}
# A copy of the screen at $At, inside $Item that draws the notice of the last `text`. Nothing while
# another window covers it.
function Copy-Notice($Item, $At) {
    $whole = Bounds $Item
    $window = Window-Of $Item
    if (-not [Native]::Uncovered($window, $At[0], $At[1], $At[2], $At[3])) { return }
    $bitmap = New-Object System.Drawing.Bitmap $At[2], $At[3]
    $canvas = [System.Drawing.Graphics]::FromImage($bitmap)
    try { $canvas.CopyFromScreen($At[0], $At[1], 0, 0, $bitmap.Size) } finally { $canvas.Dispose() }
    # A window that came in between is in the copy, so the copy is dropped. Notification Center is one
    # window for every application: its list can have moved.
    if ([Native]::Uncovered($window, $At[0], $At[1], $At[2], $At[3]) -and (Test-Same $Item $whole $window)) { return $bitmap }
    $bitmap.Dispose()
}
# The size of $Bitmap and its pixels in rows, four bytes each with the alpha last.
function Pixels($Bitmap) {
    $all = New-Object System.Drawing.Rectangle 0, 0, $Bitmap.Width, $Bitmap.Height
    $data = $Bitmap.LockBits($all, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $bytes = New-Object byte[] ($data.Stride * $data.Height)
        [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
    } finally { $Bitmap.UnlockBits($data) }
    @{ size = @($Bitmap.Width, $Bitmap.Height); base64 = [Convert]::ToBase64String($bytes) }
}
# The Tessera that a button of an old notice or the shell started, after the case quit its own.
function Started {
    if (-not $script:quitAt) { return }
    Get-Process tessera, tessera-gui -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -ge $script:quitAt }
}
# Every step runs, also after one that fails; what is left is an error.
function StopAll {
    $left = @()
    try { Close-Center } catch { $left += "center: $_" }
    $owned = @($script:daemon) + $script:windows
    try { $owned += @(Started) } catch { $left += "search: $_" }
    foreach ($process in $owned) {
        if (-not $process) { continue }
        # A process can end before the kill: only one that still runs is left.
        $reason = ''; $ended = $false
        try { if (-not $process.HasExited) { $process.Kill() } } catch { $reason = "$_" }
        try { $ended = $process.WaitForExit(5000) } catch { $reason = "$_" }
        if (-not $ended) { $left += "process $($process.Id) still runs $reason" }
    }
    $script:quitAt = $null
    $script:daemon = $null; $script:windows = @(); $script:handles = @()
    Remove-Item (Join-Path $Dir 'window-*.ready') -ErrorAction SilentlyContinue
    $ids = @()
    try { $ids = @(ToastIds) } catch { $left += "history: $_" }
    foreach ($id in $ids) { try { $history.Clear($id) } catch { $left += "history: $_" } }
    try { if (Test-Center) { $left += 'Notification Center is still open' } } catch { $left += "center: $_" }
    if ($left) { throw "cleanup: $($left -join '; ')" }
}
function Answer($Request) {
    switch ($Request.op) {
        'area' {
            $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
            return @($area.X, $area.Y, $area.Width, $area.Height)
        }
        'start' {
            foreach ($id in ToastIds) { $history.Clear($id) }
            $env:XDG_CONFIG_HOME = $Dir; $env:APPDATA = $Dir; $env:LOCALAPPDATA = $Dir; $env:TESSERA_LANG = 'en'
            New-Item -ItemType Directory -Force (Join-Path $Dir 'tessera') | Out-Null
            Set-Content -Encoding ascii (Join-Path $Dir 'tessera\tessera.yml') $Request.config
            $script:daemon = Start-Process $App -ArgumentList '--autostart', '--tiling-enabled', '--log' -PassThru -RedirectStandardOutput (Join-Path $Dir 'app.out') -RedirectStandardError $log
            Start-Sleep -Seconds 3
            if ($script:daemon.HasExited) {
                $others = @(Get-Process tessera, tessera-gui -ErrorAction SilentlyContinue | ForEach-Object { "$($_.ProcessName) pid=$($_.Id) started=$($_.StartTime.ToUniversalTime().ToString('HH:mm:ss.fff'))Z same-folder=$((Split-Path $_.Path) -eq (Split-Path ([IO.Path]::GetFullPath($App))))" })
                throw "Tessera exited: code=$($script:daemon.ExitCode) others=[$($others -join '; ')] $(Get-Content $log -Raw)"
            }
            return $true
        }
        'open' {
            # One after the other: the order of the windows is the order in which Tessera sees them.
            for ($i = 1; $i -le $Request.sizes.Count; $i++) {
                $size = $Request.sizes[$i - 1]
                $arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Dir', "`"$Dir`"", '-Window', $i, '-MinimumWidth', $size[0], '-MinimumHeight', $size[1])
                # Not hidden: the start state of a process also hides the first window it shows.
                $script:windows += Start-Process powershell.exe -PassThru -ArgumentList $arguments
                $ready = Join-Path $Dir "window-$i.ready"
                if (-not (Within 20 { (Get-Item $ready -ErrorAction SilentlyContinue).Length -gt 0 })) { throw "fixture window $i did not open" }
                $script:handles += [IntPtr][long](Get-Content $ready)
                Start-Sleep -Milliseconds 500
            }
            return @($script:handles | Where-Object { [Native]::IsWindowVisible($_) }).Count
        }
        'pid' { return $script:daemon.Id }
        'take' {
            # Ends one fixture window and forgets it.
            $process = $script:windows[$Request.index]; $handle = $script:handles[$Request.index]
            $process.Kill(); $process.WaitForExit()
            $script:windows = @($script:windows | Where-Object { $_ -ne $process })
            $script:handles = @($script:handles | Where-Object { $_ -ne $handle })
            return $true
        }
        'frames' { return @($script:handles | ForEach-Object { , [Native]::Frame($_) }) }
        'focus' {
            # Notification Center can cover a fixture.
            Close-Center
            $frame = [Native]::Frame($script:handles[$Request.index])
            [Native]::Click($frame[0] + [int]($frame[2] / 2), $frame[1] + [int]($frame[3] / 2))
            return $true
        }
        'focused' {
            $front = [Native]::GetForegroundWindow()
            return @([array]::IndexOf([IntPtr[]]$script:handles, $front), [long]$front)
        }
        'swap' {
            $script:before = @(Toasts).Count; $script:seen.Clear(); $script:chordAt = [DateTime]::UtcNow; $script:actedAt = $script:chordAt
            [Native]::Chord([uint16[]](0x12, 0x10, 0x0D)); return $true
        }
        'center' { Open-Center; return $true }
        'toasts' { return @(Toasts) }
        'text' {
            $item = Show-Notice 10 { param($body, $actions) $body -like "*$($Request.text)*" }
            if (-not $item) {
                $timeline = @($script:seen.Keys | ForEach-Object { $n = $script:seen[$_]; "$_ actions=$($n.actions) hero=$($n.hero) titled=$($n.titled) ms=$($n.first)..$($n.last)" })
                $settings = @(ToastIds | ForEach-Object { try { [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($_).Setting } catch { 'unreadable' } } | Select-Object -Unique)
                throw "no visible notice says $($Request.text); chord=$($script:chordAt.ToString('HH:mm:ss.fff'))Z history before=$script:before after=$(@(Toasts).Count) seen=[$($timeline -join '; ')] setting=$($settings -join ',') surface=$(@(Surface).Count) center=$(Test-Center)"
            }
            $script:notice = $script:shown.xml
            return (@(Within-Item $item | ForEach-Object { $_.Current.Name } | Where-Object { $_ } | Select-Object -Unique) -join "`n")
        }
        'visible' {
            $offers = { param($body, $actions) $actions -contains $Request.label }
            if (Held $offers) { $null = Show-Notice 3 $offers }
            return [bool]@(Button $Request.label)
        }
        'press' {
            $null = Show-Notice 6 { param($body, $actions) $actions -contains $Request.label }
            $button = Within 6 { Button $Request.label }
            if (-not $button) {
                $notice = Held { param($body, $actions) $actions -contains $Request.label }
                $line = if ($notice) { First-Line $notice }
                $names = @(Surface | ForEach-Object { $_.Current.Name })
                $lines = if ($line) { @($names | Where-Object { $_.Contains($line) }).Count } else { 0 }
                throw "no visible button $($Request.label): held=$([bool]$notice) center=$(Test-Center) surface=$($names.Count) lines=$lines labels=$(@($names | Where-Object { $_ -eq $Request.label }).Count)"
            }
            # The notice is not older than the act that made Tessera show it.
            $facts = @{ enabled = $button.Current.IsEnabled; age = [int]([DateTime]::UtcNow - $script:actedAt).TotalMilliseconds }
            $script:actedAt = [DateTime]::UtcNow
            $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            return $facts
        }
        'holds' { return [bool](Held { param($body, $actions) $actions -contains $Request.label }) }
        'body' {
            $item = Show-Notice 6 { param($body, $actions) $body -like "*$($Request.text)*" }
            $text = if ($item) { @(Within-Item $item | Where-Object { $_.Current.Name -like "*$($Request.text)*" -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text })[0] }
            if (-not $text) { throw 'no visible notice text' }
            $at = Bounds $text
            [Native]::Click($at[0] + [int]($at[2] / 2), $at[1] + [int]($at[3] / 2))
            return $true
        }
        'image' {
            # Looks in Notification Center at the notice that the last `text` found. `seen` says how
            # far it got, and never a word of a notice. `looks`
            # counts the looks at the open notice that found no picture.
            $seen = @{ held = $false; center = $false; line = $false; own = $false; buttons = $false; expanded = $false; looks = 0; parts = '' }
            $hero = Within 6 {
                # The notice can leave during a look: that look does not count.
                try {
                    $notice = Held { param($body, $actions, $xml) $xml -eq $script:notice }
                    if (-not $notice) { return }
                    $seen.held = $true
                    if (-not (Test-Center)) { Open-Center; return }
                    $seen.center = $true
                    $line = First-Line $notice
                    if (@(Surface | Where-Object { $_.Current.Name.Contains($line) }).Count) { $seen.line = $true }
                    $own = Own-Item $notice
                    if (-not $own) { return }
                    $seen.own = $true
                    $seen.parts = @(Within-Item $own | ForEach-Object { $_.Current.ControlType.ProgrammaticName + '#' + $_.Current.AutomationId }) -join ' '
                    if (@(Named $own $notice.actions[0]).Count) {
                        $seen.buttons = $true
                        $image = Hero $own
                        if ($image) { return @{ name = $image.Current.Name; bounds = @(Bounds $image) } }
                        $seen.looks++
                    }
                    if (-not $seen.expanded) { $seen.expanded = Expand-Item $own }
                } catch { [Console]::Error.WriteLine("image: $_") }
            }
            return @{ seen = $seen; hero = $hero }
        }
        'pixels' {
            # The picture that Tessera sent and the screen in its place, when two looks are equal:
            # Notification Center moves while it opens a notice. The pixels go to files of the test.
            $notice = Held { param($body, $actions, $xml) $xml -eq $script:notice }
            if (-not $notice) { return $null }
            $file = ([Uri]([xml]$notice.xml).SelectSingleNode('//image[@placement="hero"]').src).LocalPath
            $bitmap = New-Object System.Drawing.Bitmap -ArgumentList $file
            try { $sent = Pixels $bitmap } finally { $bitmap.Dispose() }
            $before = @{ base64 = '' }
            $drawn = Within 3 {
                # The notice can leave during a look: that look saw nothing.
                try {
                    $item = Drawn $notice
                    $own = Own-Item $notice
                    if (-not $item -or -not $own) { return }
                    $image = Hero $own
                    if (-not $image) { return }
                    $copy = Copy-Notice $item (Bounds $image)
                    if (-not $copy) { return }
                    try { $now = Pixels $copy } finally { $copy.Dispose() }
                    if ($now.base64 -ceq $before.base64) { return $now }
                    $before.base64 = $now.base64
                } catch { [Console]::Error.WriteLine("pixels: $_") }
            }
            if (-not $drawn) { return $null }
            [IO.File]::WriteAllBytes((Join-Path $Dir 'sent.raw'), [Convert]::FromBase64String($sent.base64))
            [IO.File]::WriteAllBytes((Join-Path $Dir 'drawn.raw'), [Convert]::FromBase64String($drawn.base64))
            return @{ sent = $sent.size; drawn = $drawn.size }
        }
        'quit' {
            # Without a farewell, so the notice stays.
            $script:quitAt = Get-Date
            $script:daemon.Kill(); $script:daemon.WaitForExit(); $script:daemon = $null
            return $true
        }
        'normal' {
            # As a person starts it: the shell gives it no words and the environment of the account,
            # not the one of this driver.
            Start-Process explorer.exe -ArgumentList "`"$([IO.Path]::GetFullPath($App))`""
            return $true
        }
        'started' {
            $started = Within 10 { Started }
            if (-not $started) { return $null }
            $script:daemon = $started
            # The path of the test program can mix both slashes.
            if ((Split-Path $started.Path) -ne (Split-Path ([IO.Path]::GetFullPath($App)))) { throw "another Tessera started: $($started.Path)" }
            $command = [string](Get-CimInstance Win32_Process -Filter "ProcessId=$($started.Id)").CommandLine
            return @{ file = (Split-Path -Leaf $started.Path); words = ($command -replace '^\s*("[^"]*"|\S+)\s*', '') }
        }
        'consoles' { return [Native]::Consoles() }
        'close' { Close-Center; return $true }
        'shot' {
            # Only the notice that the last `text` found, and only while no other window covers it.
            $bitmap = $null
            try {
                $item = Drawn (Held { param($body, $actions, $xml) $xml -eq $script:notice })
                if ($item) { $bitmap = Copy-Notice $item (Bounds $item) }
            } catch { [Console]::Error.WriteLine("shot: $_") }
            if (-not $bitmap) { return $false }
            try { $bitmap.Save($Request.path) } finally { $bitmap.Dispose() }
            return $true
        }
        'log' { return [string](Get-Content $log -Tail 80 -ErrorAction SilentlyContinue | Out-String) }
        'stop' { StopAll; return $true }
        default { throw "unknown request $($Request.op)" }
    }
}
try {
    while ($null -ne ($line = [Console]::In.ReadLine())) {
        try { $answer = @{ ok = (Answer ($line | ConvertFrom-Json)) } } catch { $answer = @{ error = "$_" } }
        [Console]::Out.WriteLine((ConvertTo-Json -Compress -Depth 5 -InputObject $answer))
    }
} finally {
    StopAll
}
