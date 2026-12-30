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
}
'@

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
$script:toggledAt = [DateTime]::MinValue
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
        if (& $Wanted $body $actions) { return @{ body = $body; actions = $actions } }
    }
}
function Within-Item($Item) {
    @($Item) + @($Item.FindAll($tree::Descendants, $all) | Where-Object { -not $_.Current.IsOffscreen })
}
function Named($Root, [string]$Name) {
    $condition = New-Object System.Windows.Automation.PropertyCondition($auto::NameProperty, $Name)
    @($Root.FindAll($tree::Descendants, $condition) | Where-Object { -not $_.Current.IsOffscreen })
}
# The element that draws $Notice, as a banner or in Notification Center: the smallest one around
# its first line that holds its first button, or the list item of a notice without buttons. Of the
# other elements only the name is compared; none is kept or printed.
function Drawn($Notice) {
    if (-not $Notice) { return }
    $line = ($Notice.body -split "`n")[0].Trim()
    foreach ($element in Surface) {
        if (-not $element.Current.Name.Contains($line)) { continue }
        $item = $element
        for ($depth = 0; $depth -lt 6 -and $item; $depth++) {
            if ($Notice.actions.Count) { if (@(Named $item $Notice.actions[0]).Count) { return $item } }
            elseif ($item.Current.ControlType -eq [System.Windows.Automation.ControlType]::ListItem) { return $item }
            $item = $walker.GetParent($item)
        }
        if (-not $Notice.actions.Count) { return $element }
    }
}
# Win+N opens Notification Center and Escape closes it while it is in front. The guest is in English.
function Test-Center { [Native]::Title([Native]::GetForegroundWindow()) -eq 'Notification Center' }
function Open-Center {
    if (Test-Center) { return }
    if (([DateTime]::UtcNow - $script:toggledAt).TotalSeconds -lt 2) { return }
    [Native]::Chord([uint16[]](0x5B, 0x4E))
    $script:toggledAt = [DateTime]::UtcNow
    Start-Sleep -Milliseconds 500
}
function Close-Center {
    if (Test-Center) { [Native]::Chord([uint16[]](0x1B)); Start-Sleep -Milliseconds 500 }
    $script:toggledAt = [DateTime]::MinValue
}
# The element of the notice in the history that satisfies $Wanted, in Notification Center when no
# banner draws it: the notice expires there too, so its real deadline stays. Nothing when the
# history holds no such notice.
function Show-Notice([double]$Seconds, [scriptblock]$Wanted) {
    Within $Seconds {
        if ($Request.text) { Watch-Notices $Request.text }
        $notice = Held $Wanted
        if (-not $notice) { return }
        $item = Drawn $notice
        if ($item) { return $item }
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
function StopAll {
    Close-Center
    foreach ($process in @($script:daemon) + $script:windows) {
        if ($process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
    }
    $script:daemon = $null; $script:windows = @(); $script:handles = @()
    Remove-Item (Join-Path $Dir 'window-*.ready') -ErrorAction SilentlyContinue
    foreach ($id in ToastIds) { $history.Clear($id) }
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
            if ($script:daemon.HasExited) { throw "Tessera exited: $(Get-Content $log -Raw)" }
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
            $script:before = @(Toasts).Count; $script:seen.Clear(); $script:chordAt = [DateTime]::UtcNow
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
            if (-not $button) { throw "no visible button $($Request.label)" }
            $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            return $true
        }
        'body' {
            $item = Show-Notice 6 { param($body, $actions) $body -like "*$($Request.text)*" }
            $text = if ($item) { @(Within-Item $item | Where-Object { $_.Current.Name -like "*$($Request.text)*" -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text })[0] }
            if (-not $text) { throw 'no visible notice text' }
            $at = Bounds $text
            [Native]::Click($at[0] + [int]($at[2] / 2), $at[1] + [int]($at[3] / 2))
            return $true
        }
        'image' {
            # The offer is the notice with buttons. The application icon is an image too; the hero
            # is the wide one.
            $item = Show-Notice 6 { param($body, $actions) $actions.Count -gt 0 }
            $image = if ($item) { @(Within-Item $item | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Image -and $_.Current.BoundingRectangle.Width -ge 200 })[0] }
            if (-not $image) { throw "no hero; the offer shows: $(if ($item) { (Within-Item $item | ForEach-Object { $_.Current.ControlType.ProgrammaticName + '@' + (Bounds $_) }) -join ' | ' } else { 'nothing' })" }
            return @{ name = $image.Current.Name; bounds = @(Bounds $image) }
        }
        'quit' {
            # Without a farewell, so the notice stays.
            $script:daemon.Kill(); $script:daemon.WaitForExit(); $script:daemon = $null
            return $true
        }
        'restarted' {
            $started = Within 10 { Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $App } }
            if ($started) { $script:daemon = $started }
            return [bool]$started
        }
        'close' { Close-Center; return $true }
        'shot' {
            # Only the notice itself: the rest of the screen can name other applications.
            $item = Drawn (Held { $true })
            if (-not $item) { return $false }
            $at = Bounds $item
            $bitmap = New-Object System.Drawing.Bitmap $at[2], $at[3]
            $canvas = [System.Drawing.Graphics]::FromImage($bitmap)
            $canvas.CopyFromScreen($at[0], $at[1], 0, 0, $bitmap.Size)
            $bitmap.Save($Request.path); $canvas.Dispose(); $bitmap.Dispose()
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
