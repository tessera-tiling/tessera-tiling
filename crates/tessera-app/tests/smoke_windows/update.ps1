# SPDX-License-Identifier: GPL-3.0-or-later
param(
    [Parameter(Mandatory = $true)][string]$OldMsi,
    [Parameter(Mandatory = $true)][string]$NewMsi
)
$ErrorActionPreference = 'Stop'
if ($env:TESSERA_DISPOSABLE_DESKTOP -ne '1') { throw 'Refusing to modify a non-disposable Windows installation' }
foreach ($path in @($OldMsi, $NewMsi)) {
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "MSI not found: $path" }
}
if (@(Get-Process -Name tessera-gui -ErrorAction SilentlyContinue).Count) {
    throw 'Tessera is already running before the update test'
}
function Install([string]$Path) {
    $installer = Start-Process msiexec.exe -ArgumentList @('/i', "`"$Path`"", '/qn', '/norestart') -PassThru -Wait
    if ($installer.ExitCode -ne 0) { throw "msiexec failed for $Path with exit code $($installer.ExitCode)" }
}
function Uninstall-IfPresent([string]$Path) {
    $result = Start-Process msiexec.exe -ArgumentList @('/x', "`"$Path`"", '/qn', '/norestart') -PassThru -Wait
    if ($result.ExitCode -notin 0, 1605, 1614) { throw "msiexec uninstall failed for $Path with exit code $($result.ExitCode)" }
}
function Wait-Controller([int]$OldPid) {
    $limit = [DateTime]::UtcNow.AddSeconds(30)
    do {
        $controllers = @(Get-Process -Name tessera-gui -ErrorAction SilentlyContinue)
        if ($controllers.Count -eq 1 -and $controllers[0].Id -ne $OldPid) { return $controllers[0] }
        if ([DateTime]::UtcNow -ge $limit) { throw "Expected one replacement GUI controller; found $($controllers.Count)" }
        Start-Sleep -Milliseconds 200
    } while ($true)
}
Uninstall-IfPresent $NewMsi
Uninstall-IfPresent $OldMsi
Install $OldMsi
$exe = Join-Path $env:ProgramFiles 'Tessera\tessera-gui.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Installed GUI not found: $exe" }
$old = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 65
if ($old.HasExited) { throw 'Old GUI exited before the update began' }
Install $NewMsi
$new = Wait-Controller $old.Id
if (!$old.HasExited -and (Get-Process -Id $old.Id -ErrorAction SilentlyContinue)) { throw 'The pre-update GUI process still runs' }
$version = (& (Join-Path $env:ProgramFiles 'Tessera\tessera.exe') --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or !$version.Contains('1.0.2')) { throw "Installed CLI did not report version 1.0.2: $version" }
Write-Output "PASS running update oldPid=$($old.Id) newPid=$($new.Id) $version"
Stop-Process -Id $new.Id -ErrorAction SilentlyContinue
$limit = [DateTime]::UtcNow.AddSeconds(10)
do {
    $controllers = @(Get-Process -Name tessera-gui -ErrorAction SilentlyContinue)
    if (!$controllers.Count) { break }
    if ([DateTime]::UtcNow -ge $limit) { throw 'GUI did not stop for the stopped-update case' }
    Start-Sleep -Milliseconds 200
} while ($true)
Uninstall-IfPresent $NewMsi
Uninstall-IfPresent $OldMsi
Install $OldMsi
if (@(Get-Process -Name tessera-gui -ErrorAction SilentlyContinue).Count) { throw 'Old installer started Tessera unexpectedly' }
Install $NewMsi
if (@(Get-Process -Name tessera-gui -ErrorAction SilentlyContinue).Count) { throw 'Stopped Tessera restarted after the update' }
Write-Output 'PASS stopped update'
