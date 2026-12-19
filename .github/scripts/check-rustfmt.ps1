# SPDX-License-Identifier: GPL-3.0-or-later
$ErrorActionPreference = 'Stop'

$metadata = cargo metadata --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$workspace = ($metadata -join "`n") | ConvertFrom-Json

# Each invocation limits the file list passed to rustfmt on Windows.
foreach ($package in $workspace.packages) {
    cargo fmt -p $package.name --check
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
Write-Output "Format check passed for $($workspace.packages.Count) workspace packages."
