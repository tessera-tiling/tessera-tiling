# SPDX-License-Identifier: GPL-3.0-or-later
# Invoked in the private two-window fixture, on vm-win only.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$env:TESSERA_LANG = 'en'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$prior = (Get-ItemProperty -LiteralPath $run -ErrorAction SilentlyContinue).Tessera
function LoginValue {
    (Get-ItemProperty -LiteralPath $run -ErrorAction SilentlyContinue).Tessera
}
function Wait-Until([scriptblock]$condition, [switch]$answer) {
    $limit = [DateTime]::UtcNow.AddSeconds(30)
    while (-not (& $condition)) {
        if ($daemon.HasExited -or [DateTime]::UtcNow -gt $limit) {
            if ($answer) { Trace-Answer }
            throw "Welcome timeout $condition"
        }
        Start-Sleep -Milliseconds 100
    }
}
$reportedWindows = @{}
function Trace-Window($window, $role) {
    $info = $window.Current
    $key = "$case controller=$($daemon.Id) pid=$($info.ProcessId) hwnd=$($info.NativeWindowHandle) role=$role class=$($info.ClassName) title='$($info.Name)'"
    if ($reportedWindows.ContainsKey($key)) { return }
    $reportedWindows[$key] = $true
    $parent = 'unknown'
    try {
        $process = Get-CimInstance Win32_Process -Filter "ProcessId=$($info.ProcessId)" -ErrorAction Stop
        if ($process) { $parent = $process.ParentProcessId }
    } catch { [Console]::Error.WriteLine("Parent lookup failed: $_") }
    [Console]::Error.WriteLine("$key parent=$parent fixture=$PID")
}
# platform/window.rs marks the main HWND with 1 and the secondary HWND with 2.
function Is-PreferencesWindow($surface) {
    $surface.Role -eq 1
}
# Regression cases for the guard, independent of display topology and locale.
$notice = 'A layout suggestion for DISPLAY2 is waiting in Preferences'
if (Is-PreferencesWindow @{ Role = 0; Name = $notice }) { throw 'Notice mistaken for Preferences' }
if (Is-PreferencesWindow @{ Role = 2; Name = 'Welcome to Tessera' }) { throw 'Welcome mistaken for Preferences' }
if (!(Is-PreferencesWindow @{ Role = 1; Name = 'Einstellungen' })) { throw 'Translated Preferences missed' }

function Welcome {
    $byPid = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty, [int]$daemon.Id)
    $windows = [System.Windows.Automation.AutomationElement]::RootElement.FindAll(
        [System.Windows.Automation.TreeScope]::Children, $byPid)
    $visible = @($windows | Where-Object { !$_.Current.IsOffscreen })
    $matchesTitle = @($visible | Where-Object { $_.Current.Name -eq 'Welcome to Tessera' })
    $preferences = $false
    foreach ($window in $visible) {
        $hwnd = [IntPtr]$window.Current.NativeWindowHandle
        $role = [FirstStartFrame]::GetPropW($hwnd, 'TesseraPreferencesWindow').ToInt64()
        Trace-Window $window $role
        if (Is-PreferencesWindow @{ Role = $role; Name = $window.Current.Name }) { $preferences = $true }
    }
    if ($matchesTitle.Count -gt 1) { throw 'Duplicate welcome window' }
    if ($matchesTitle.Count -and $preferences) { throw 'Preferences opened behind welcome' }
    $matchesTitle | Select-Object -First 1
}
function Trace-Answer {
    $pending = Test-Path -LiteralPath $marker
    $open = 'unknown'
    $login = 'absent'
    try {
        $win = Welcome
        $open = [bool]$win
        if ($win) {
            $box = Control $loginLabel $win
            if ($box) {
                $login = $box.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState
            }
        }
    } catch { $login = "unavailable ($_)" }
    [Console]::Error.WriteLine("$case welcome-pending=$pending welcome-open=$open login-box=$login login-registered=$([bool](LoginValue))")
}
function Control([string]$label, $win = (Welcome)) {
    if (!$win) { return }
    $byName = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $label)
    $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $byName)
}
$loginLabel = 'Open Tessera when I log in'
function Set-LoginBox([bool]$value) {
    $pattern = [System.Windows.Automation.TogglePattern]::Pattern
    Wait-Until { Control $loginLabel }
    $toggle = (Control $loginLabel).GetCurrentPattern($pattern)
    if (($toggle.Current.ToggleState -eq 'On') -ne $value) { $toggle.Toggle() }
    Wait-Until { ((Control $loginLabel).GetCurrentPattern($pattern).Current.ToggleState -eq 'On') -eq $value }
}
function Stop-TestController {
    if ($daemon -and !$daemon.HasExited) {
        Stop-Process -Id $daemon.Id
        if (!$daemon.WaitForExit(5000)) { throw 'Controller did not exit' }
    }
}
function Frames-Still {
    ((Frame $a) -join ',') -eq $firstA -and ((Frame $b) -join ',') -eq $firstB
}
function Wait-Arranged {
    Wait-Until {
        $nowA = (Frame $a) -join ','
        $nowB = (Frame $b) -join ','
        $nowA -ne $firstA -and $nowB -ne $firstB -and $nowA -ne $nowB
    }
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class FirstStartFrame {
    [DllImport("user32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    public static extern IntPtr GetPropW(IntPtr hwnd, string name);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int height, bool repaint);
}
'@
try {
    foreach ($case in 'close','later','arrange','command','override') {
        $env:XDG_CONFIG_HOME = Join-Path $Dir $case
        New-Item -ItemType Directory -Path $env:XDG_CONFIG_HOME | Out-Null
        $marker = Join-Path $env:XDG_CONFIG_HOME 'tessera\welcome-pending'
        $settings = Join-Path $env:XDG_CONFIG_HOME 'tessera\tessera.yml'
        # A window under 500 pixels floats by default, so no answer would arrange it.
        [void][FirstStartFrame]::MoveWindow($a,64,60,760,570,$true)
        [void][FirstStartFrame]::MoveWindow($b,98,94,750,560,$true)
        Start-Sleep -Milliseconds 500
        $firstA = (Frame $a) -join ','
        $firstB = (Frame $b) -join ','
        $loginBefore = LoginValue
        if ($case -eq 'override') {
            $daemon = Start-Process $App -ArgumentList '--tiling-enabled' -PassThru
            Wait-Arranged
            if ((Welcome) -or !(Test-Path $marker)) { throw 'Override consumed the question' }
            Stop-TestController
            $firstA = (Frame $a) -join ','
            $firstB = (Frame $b) -join ','
        }
        $daemon = Start-Process $App -PassThru
        Wait-Until { (Test-Path $marker) -and (Welcome) }
        foreach ($sample in 1..50) {
            if (!(Frames-Still)) { throw 'Moved while waiting' }
            Start-Sleep -Milliseconds 100
        }
        if ((LoginValue) -ne $loginBefore) { throw 'Login changed before answer' }
        if ($case -eq 'override') { Stop-TestController; continue }
        if ($case -eq 'later') {
            Stop-TestController
            $daemon = Start-Process $App -PassThru
            Wait-Until { Welcome }
            $second = Start-Process $App -PassThru
            if (!$second.WaitForExit(10000)) { Stop-Process -Id $second.Id; throw 'Second instance did not forward' }
            Wait-Until { Welcome }
            $names = (Welcome).FindAll([System.Windows.Automation.TreeScope]::Descendants,
                [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
            foreach ($row in 'Cycle layout forward','Focus next window','Swap with main window','Float or organize the window','Enable or disable window organization') {
                if (!($names -match "^$row\s+\S")) { throw "Missing shortcut $row" }
            }
        }
        $wantLogin = $case -eq 'arrange'
        if ($case -eq 'close') {
            Set-LoginBox (!$loginBefore)
            $wantLogin = [bool]$loginBefore
            (Welcome).GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
        } else {
            Set-LoginBox $wantLogin
        }
        if ($case -eq 'command') {
            $command = Start-Process $App -ArgumentList 'do','enable-tiling' -PassThru -Wait
            if ($command.ExitCode -ne 0) { throw 'Enable failed' }
        } elseif ($case -ne 'close') {
            $label = if ($case -eq 'later') { 'Not now' } else { 'Arrange my windows' }
            (Control $label).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        }
        Wait-Until { !(Test-Path $marker) -and !(Welcome) } -answer
        $expected = if ($case -in 'later','close') { 'false' } else { 'true' }
        if ((Get-Content $settings -Raw) -notmatch "tiling-enabled: $expected") { throw 'Decision missing' }
        if ([bool](LoginValue) -ne $wantLogin) { throw 'Wrong login state' }
        if ($expected -eq 'false') {
            if (!(Frames-Still)) { throw 'Declining moved windows' }
            Stop-TestController
            $daemon = Start-Process $App -PassThru
            Start-Sleep -Seconds 5
            if ($daemon.HasExited -or (Welcome) -or !(Frames-Still)) { throw 'Restart lost the answer' }
        } else { Wait-Arranged }
        Stop-TestController
    }
} finally {
    if ($null -eq $prior) { Remove-ItemProperty -LiteralPath $run -Name Tessera -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -LiteralPath $run -Name Tessera -Value $prior }
    if ((LoginValue) -ne $prior) { throw 'Login state was not restored' }
}
