# SPDX-License-Identifier: GPL-3.0-or-later
# Starts Tessera as at a login with a broken settings file, so that it sends a notice instead of
# opening Preferences, and looks for that notice in the notification centre of Windows.
param($App, $Dir)
$ErrorActionPreference = 'Stop'
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$history = [Windows.UI.Notifications.ToastNotificationManager]::History
# Windows files the notices of a program without a package under an id that it makes at the first one.
function Notices {
    $count = @{}
    Get-ChildItem 'HKCU:\Software\Classes\AppUserModelId' -ErrorAction SilentlyContinue |
        Where-Object { $_.GetValue('DisplayName') -like 'Tessera*' } |
        ForEach-Object { $count[$_.PSChildName] = @($history.GetHistory($_.PSChildName)).Count }
    $count
}
$env:XDG_CONFIG_HOME = $Dir; $env:TESSERA_LANG = 'en'
New-Item -ItemType Directory -Force -Path (Join-Path $Dir 'tessera') | Out-Null
Set-Content -Encoding ascii (Join-Path $Dir 'tessera\tessera.yml') 'layouts: ]'
# Windows keeps only so many notices of one program: with a full list the count could not grow.
foreach ($id in (Notices).Keys) { $history.Clear($id) }
$log = Join-Path $Dir 'app.err'
$daemon = Start-Process $App -ArgumentList '--autostart', '--log' -PassThru -RedirectStandardError $log -RedirectStandardOutput (Join-Path $Dir 'app.out')
try {
    $limit = [DateTime]::UtcNow.AddSeconds(30)
    do {
        Start-Sleep -Milliseconds 250
        $now = Notices
        $new = $now.Keys | Where-Object { $now[$_] -gt 0 } | Select-Object -First 1
        if (!$new -and ($daemon.HasExited -or [DateTime]::UtcNow -gt $limit)) {
            throw "Windows keeps no notice of Tessera; its log: $(Get-Content $log -Raw)"
        }
    } until ($new)
    Write-Output "notice kept: $new"
} finally {
    Stop-Process -Id $daemon.Id -Force -ErrorAction SilentlyContinue
    if ($new) { $history.Clear($new) }
}
