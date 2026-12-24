# SPDX-License-Identifier: GPL-3.0-or-later
# Use the inner edge of either window. Keep the original non-client border overlap.
if ($cellA[0] -gt $cellB[0]) {
    $a,$b = $b,$a
    $cellA,$cellB = $cellB,$cellA
}
if ($cellA[2] -gt $cellB[0]+16) { throw 'expected side-by-side tiles' }
if ($Fixture -eq 'resize-snap') {
    # Move the left tile by its caption to the lower left corner for a quarter snap.
    $screen = [System.Windows.Forms.Screen]::FromHandle($a).Bounds
    $from = @([int](($cellA[0]+$cellA[2])/2), ($cellA[1]+15))
    $to = @($screen.Left, ($screen.Bottom-1))
    $clock = Drag $a $from $to $cellA
    if ($daemon.WaitForExit([Math]::Max(0, 1000 - [int]$clock.ElapsedMilliseconds))) {
        throw 'controller exited'
    }
    $title = if ($a -eq $children[0].MainWindowHandle) { $titles[0] } else { $titles[1] }
    if (!(Test-Path (Join-Path $Dir "$title.snap"))) { throw 'no quarter snap observed on release' }
    if (!(Near (Frame $a) $cellA) -or !(Near (Frame $b) $cellB)) {
        throw "snap changed the split: $(Frame $a) / $(Frame $b), wanted $cellA / $cellB"
    }
    return
}
$held = $a
$x = $cellA[2]-3
$delta = -200
if ($Fixture -eq 'resize-left') {
    $held = $b
    $x = $cellB[0]+3
    $delta = 200
}
$y = [int](($cellA[1]+$cellA[3])/2)
$wantA = @($cellA[0], $cellA[1], ($cellA[2]+$delta), $cellA[3])
$wantB = @(($cellB[0]+$delta), $cellB[1], $cellB[2], $cellB[3])
[void][MouseTest]::SetForegroundWindow($held)
Start-Sleep -Milliseconds 300
[void][MouseTest]::SetCursorPos($x,$y)
Start-Sleep -Milliseconds 200
[MouseTest]::Button(2)
try {
    for ($i=1; $i -le 20; $i++) {
        [void][MouseTest]::SetCursorPos([int]($x+$delta*$i/20),$y)
        Start-Sleep -Milliseconds 40
    }
    Start-Sleep -Milliseconds 500
    if ($Fixture -eq 'resize-open') {
        $children += Start-Process powershell.exe -PassThru -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"'+$PSCommandPath+'"'),'unused','unused',"putback-$PID-c")
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        do {
            Start-Sleep -Milliseconds 100
            $children[2].Refresh()
            $c = $children[2].MainWindowHandle
            if ([DateTime]::UtcNow -gt $deadline) { throw 'third window did not open' }
        } while ($c -eq [IntPtr]::Zero)
        Start-Sleep -Milliseconds 500
        if (!(Near (Frame $a) $wantA)) { throw "held window moved on open: $(Frame $a); $(Get-Content (Join-Path $Dir 'app.err') -Tail 80 | Out-String)" }
        [void][MouseTest]::SetCursorPos(($x+$delta+40),$y)
        Start-Sleep -Milliseconds 300
        $wantA[2] += 40
        if (!(Near (Frame $a) $wantA)) { throw 'held edge stopped following the pointer' }
    } else {
        if ($Fixture -eq 'resize-off') { $wantB = $cellB }
        if (!(Near (Frame $a) $wantA) -or !(Near (Frame $b) $wantB)) {
            throw "held split: $(Frame $a) / $(Frame $b), wanted $wantA / $wantB"
        }
    }
} finally {
    [MouseTest]::Button(4)
}
Start-Sleep -Seconds 1
if ($daemon.HasExited) { throw 'controller exited' }
if ($Fixture -eq 'resize-open') {
    $tiles = @($a,$b,$c)
    foreach ($first in $tiles) {
        foreach ($second in $tiles) {
            if ($first -eq $second) { continue }
            $u = Frame $first
            $v = Frame $second
            if ($u[2] -gt $v[0]+16 -and $v[2] -gt $u[0]+16 -and $u[3] -gt $v[1]+16 -and $v[3] -gt $u[1]+16) {
                throw "overlapping tiles after release: $u / $v"
            }
        }
    }
} else {
    if ($Fixture -eq 'resize-off') { $wantA = $cellA }
    if (!(Near (Frame $a) $wantA) -or !(Near (Frame $b) $wantB)) {
        throw "released split: $(Frame $a) / $(Frame $b), wanted $wantA / $wantB"
    }
}
