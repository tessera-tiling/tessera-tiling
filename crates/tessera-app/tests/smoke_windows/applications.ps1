# SPDX-License-Identifier: GPL-3.0-or-later
param([string]$Desktop, [string]$Packaged)
$ErrorActionPreference = 'Stop'
$folder = (New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder')
$items = @($folder.Items())
$desktopPath = Join-Path $env:SystemRoot "System32\$Desktop"
$classic = @($items | Where-Object {
    [Environment]::ExpandEnvironmentVariables([string]$_.ExtendedProperty('System.Link.TargetParsingPath')) -eq $desktopPath
})
$modern = @($items | Where-Object { $_.ExtendedProperty('System.AppUserModel.ID') -eq $Packaged })
$paint = @(Get-AppxPackage -Name Microsoft.Paint)
if ($classic.Count -ne 1 -or $modern.Count -ne 1 -or $paint.Count -ne 1) {
    Write-Output 'Need unique Remote Desktop Connection and packaged Paint entries'
    exit 3
}
$manifest = Get-AppxPackageManifest -Package $paint[0].PackageFullName
$app = @($manifest.Package.Applications.Application | Where-Object {
    ($paint[0].PackageFamilyName + '!' + $_.Id) -eq $Packaged
})
if ($app.Count -ne 1 -or !$app[0].Executable) {
    Write-Output 'No unique executable for the saved Paint identity'
    exit 3
}
$paintPath = Join-Path $paint[0].InstallLocation $app[0].Executable
$targets = @(
    @{ Key=$Desktop; Item=$classic[0]; Name='mstsc'; Path=$desktopPath },
    @{ Key=$Packaged; Item=$modern[0]; Name=[IO.Path]::GetFileNameWithoutExtension($paintPath); Path=$paintPath }
)
foreach ($target in $targets) {
    if ((Get-Process -Name $target.Name -ErrorAction SilentlyContinue) -or !(Test-Path $target.Path)) {
        Write-Output "Need an idle installed $($target.Key)"
        exit 3
    }
}
foreach ($target in $targets) {
    $owned = $null
    $start = Get-Date
    $target.Item.InvokeVerb()
    try {
        do {
            Start-Sleep -Milliseconds 100
            $matchesFound = @(Get-Process -Name $target.Name -ErrorAction SilentlyContinue |
                Where-Object { $_.StartTime -ge $start -and $_.Path -eq $target.Path -and $_.MainWindowHandle -ne 0 })
            if ($matchesFound.Count -gt 1) { throw 'Ambiguous window ownership' }
            if ($matchesFound.Count -eq 1) { $owned = $matchesFound[0] }
        } until ($owned -or (Get-Date) -gt $start.AddSeconds(15))
        if (!$owned) { throw "No new window for $($target.Key)" }
    } finally {
        if ($owned) {
            if (!$owned.CloseMainWindow() -or !$owned.WaitForExit(5000)) { throw "Could not close $($target.Key)" }
            Write-Output "closed $($target.Key)"
        }
    }
}
