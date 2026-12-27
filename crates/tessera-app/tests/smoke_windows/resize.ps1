# SPDX-License-Identifier: GPL-3.0-or-later
function Fail-Resize($message) {
    $tail = Get-Content -LiteralPath (Join-Path $Dir 'app.err') -Tail 80 -ErrorAction SilentlyContinue
    if (!$tail) { $tail = '(empty or unavailable)' }
    [Console]::Error.WriteLine("app.err (last 80 lines)`n$($tail -join [Environment]::NewLine)")
    throw $message
}

# Use the inner edge of either window. Keep the original non-client border overlap.
if ($cellA[0] -gt $cellB[0]) {
    $a,$b = $b,$a
    $cellA,$cellB = $cellB,$cellA
}
if ($cellA[2] -gt $cellB[0]+16) { Fail-Resize 'expected side-by-side tiles' }
if ($Fixture -eq 'resize-snap') {
    # Move the left tile by its caption to the upper left corner for a quarter snap.
    # A drop on the taskbar, at the lower corners, is outside the work area and floats the window.
    $screen = [System.Windows.Forms.Screen]::FromHandle($a).Bounds
    $from = @([int](($cellA[0]+$cellA[2])/2), ($cellA[1]+15))
    $to = @($screen.Left, $screen.Top)
    $clock = Drag $a $from $to $cellA
    if ($daemon.WaitForExit([Math]::Max(0, 1000 - [int]$clock.ElapsedMilliseconds))) {
        Fail-Resize 'controller exited'
    }
    $title = if ($a -eq $children[0].MainWindowHandle) { $titles[0] } else { $titles[1] }
    if (!(Test-Path (Join-Path $Dir "$title.snap"))) { Fail-Resize 'no quarter snap observed on release' }
    if (!(Near (Frame $a) $cellA) -or !(Near (Frame $b) $cellB)) {
        Fail-Resize "snap changed the split: $(Frame $a) / $(Frame $b), wanted $cellA / $cellB"
    }
    return
}
function Assert-ResizeLoop($phase) {
    $moving = [MouseTest]::MoveSizeWindow($held)
    if ($null -eq $moving) {
        Fail-Resize "GetGUIThreadInfo failed $phase, $press, frames $(Frame $a) / $(Frame $b)"
    }
    $inLoop = $moving -eq $held
    if (!$inLoop) {
        Fail-Resize "target not in GUI_INMOVESIZE $phase, hwndMoveSize=$moving, $press, frames $(Frame $a) / $(Frame $b)"
    }
    return $inLoop
}

$held = $a
$expectedHit = 11 # HTRIGHT
$x = $cellA[2]-3
$delta = -200
if ($Fixture -eq 'resize-minimum') { $delta = $cellA[0] + $limitWidth - 120 - $cellA[2] }
if ($Fixture -eq 'resize-left') {
    $held = $b
    $expectedHit = 10 # HTLEFT
    $x = $cellB[0]+3
    $delta = 200
}
$y = [int](($cellA[1]+$cellA[3])/2)
$wantA = @($cellA[0], $cellA[1], ($cellA[2]+$delta), $cellA[3])
$wantB = @(($cellB[0]+$delta), $cellB[1], $cellB[2], $cellB[3])
# The shared border belongs to the upper window. Without the foreground right,
# only a pass through the topmost band puts the held window there.
$raised = [MouseTest]::Raise($held)
$foreground = [MouseTest]::SetForegroundWindow($held)
Start-Sleep -Milliseconds 300
[void][MouseTest]::SetCursorPos($x,$y)
Start-Sleep -Milliseconds 200
$point = New-Object MouseTest+POINT
$located = [MouseTest]::GetCursorPos([ref]$point)
$owner = if ($located) { [MouseTest]::WindowFromPoint($point) } else { [IntPtr]::Zero }
$hit = [MouseTest]::HitTest($owner, $point)
if ($null -eq $hit) { $hit = 'unavailable' }
$press = "point=($($point.x),$($point.y)) wanted=($x,$y) WindowFromPoint=$owner target=$held WM_NCHITTEST=$hit expected=$expectedHit raised=$raised foreground=$foreground"
$ownsPoint = $owner -eq $held
if (!$located -or $point.x -ne $x -or $point.y -ne $y) {
    Fail-Resize "cursor missed resize point, $press, frames $(Frame $a) / $(Frame $b)"
}
if (!$ownsPoint) {
    Fail-Resize "wrong resize window, $press, frames $(Frame $a) / $(Frame $b)"
}
if ($hit -ne $expectedHit) {
    Fail-Resize "wrong resize border, $press, frames $(Frame $a) / $(Frame $b)"
}
[MouseTest]::Button(2)
try {
    for ($i=1; $i -le 20; $i++) {
        [void][MouseTest]::SetCursorPos([int]($x+$delta*$i/20),$y)
        Start-Sleep -Milliseconds 40
        if ($i -eq 1) {
            $inLoop = Assert-ResizeLoop 'after first move'
            Write-Output "resize press owner=$ownsPoint hit=$hit loop=$inLoop"
            Write-Output $press
        }
    }
    Start-Sleep -Milliseconds 500
    $null = Assert-ResizeLoop 'after pull'
    if ($Fixture -eq 'resize-minimum') {
        $edge = (Frame $a)[2]
        $width = $edge - $cellA[0]
        if ($width -lt $limitWidth -or $width -gt $limitWidth + 10) {
            Fail-Resize "held width $width did not stop at $limitWidth"
        }
        $wantB[0] += $edge - $wantA[2]
        $wantA[2] = $edge
    }
    if ($Fixture -eq 'resize-open') {
        if (!(Near (Frame $a) $wantA)) {
            Fail-Resize "held window missed target before open: $(Frame $a) / $(Frame $b), wanted $wantA"
        }
        # Starting a new console or activating the form cancels the native resize.
        $childArgs = @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$PSCommandPath+'"'),'unused','unused',"putback-$PID-c",'-NoActivate')
        $children += Start-Process powershell.exe -NoNewWindow -PassThru -ArgumentList $childArgs -RedirectStandardOutput (Join-Path $Dir "putback-$PID-c.out") -RedirectStandardError (Join-Path $Dir "putback-$PID-c.err")
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        do {
            Start-Sleep -Milliseconds 100
            $children[2].Refresh()
            $c = $children[2].MainWindowHandle
            if ([DateTime]::UtcNow -gt $deadline) { Fail-Resize 'third window did not open' }
        } while ($c -eq [IntPtr]::Zero)
        Start-Sleep -Milliseconds 500
        if ([MouseTest]::GetForegroundWindow() -ne $held) { Fail-Resize 'the third window took focus from the held tile' }
        $null = Assert-ResizeLoop 'after open'
        if (!(Near (Frame $a) $wantA)) { Fail-Resize "held window moved on open: $(Frame $a) / $(Frame $b), wanted $wantA" }
        [void][MouseTest]::SetCursorPos(($x+$delta+40),$y)
        Start-Sleep -Milliseconds 300
        $null = Assert-ResizeLoop 'after follow-up move'
        $wantA[2] += 40
        if (!(Near (Frame $a) $wantA)) { Fail-Resize "held edge stopped following the pointer: $(Frame $a) / $(Frame $b), wanted $wantA" }
    } else {
        if ($Fixture -eq 'resize-off') { $wantB = $cellB }
        if (!(Near (Frame $a) $wantA) -or !(Near (Frame $b) $wantB)) {
            Fail-Resize "held split: $(Frame $a) / $(Frame $b), wanted $wantA / $wantB"
        }
        if ($Fixture -eq 'resize-escape') {
            [MouseTest]::Escape()
            $deadline = [DateTime]::UtcNow.AddSeconds(2)
            while ([MouseTest]::MoveSizeWindow($held) -ne [IntPtr]::Zero) {
                if ([DateTime]::UtcNow -ge $deadline) { Fail-Resize 'Escape did not end the resize loop' }
                Start-Sleep -Milliseconds 50
            }
            $wantA,$wantB = $cellA,$cellB
        }
    }
} finally {
    [MouseTest]::Button(4)
}
Start-Sleep -Seconds 1
if ($daemon.HasExited) { Fail-Resize 'controller exited' }
if ($Fixture -eq 'resize-open') {
    $tiles = @($a,$b,$c)
    foreach ($first in $tiles) {
        foreach ($second in $tiles) {
            if ($first -eq $second) { continue }
            $u = Frame $first
            $v = Frame $second
            if ($u[2] -gt $v[0]+16 -and $v[2] -gt $u[0]+16 -and $u[3] -gt $v[1]+16 -and $v[3] -gt $u[1]+16) {
                Fail-Resize "overlapping tiles after release: $u / $v"
            }
        }
    }
} else {
    if ($Fixture -eq 'resize-off') { $wantA = $cellA }
    if (!(Near (Frame $a) $wantA) -or !(Near (Frame $b) $wantB)) {
        Fail-Resize "released split: $(Frame $a) / $(Frame $b), wanted $wantA / $wantB"
    }
}
if ($Fixture -eq 'resize-right') {
    $area = [System.Windows.Forms.Screen]::FromHandle($a).WorkingArea
    $expectedRatio = 0.5 + $delta / $area.Width
    $config = Join-Path $env:APPDATA 'tessera\tessera.yml'
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        $match = Select-String -Path $config -Pattern 'main-pane-ratio:\s*(\d+(?:\.\d+)?)' | Select-Object -First 1
        if ($match) {
            $ratio = [double]::Parse($match.Matches[0].Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture)
            if ([Math]::Abs($ratio - $expectedRatio) -le 0.005) { break }
        }
        if ([DateTime]::UtcNow -ge $deadline) { Fail-Resize "saved ratio $ratio did not describe the split $expectedRatio" }
        Start-Sleep -Milliseconds 100
    } while ($true)
}
