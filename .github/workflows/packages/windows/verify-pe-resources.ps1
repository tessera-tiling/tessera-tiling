# SPDX-License-Identifier: GPL-3.0-or-later
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Executable,

    [Parameter(Mandatory = $true)]
    [string]$ExpectedVersion,

    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

function Find-ToolPath {
    param(
        [Parameter(Mandatory = $true)]
        [string]$ToolName,
        [string[]]$CandidatePaths = @()
    )

    $cmd = Get-Command $ToolName -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }

    foreach ($cand in $CandidatePaths) {
        if (Test-Path $cand) {
            return $cand
        }
    }

    if ($ToolName -eq "mt.exe" -or $ToolName -eq "mt") {
        $kits = "C:\Program Files (x86)\Windows Kits\10\bin"
        if (Test-Path $kits) {
            $found = Get-ChildItem -Path $kits -Filter "mt.exe" -Recurse -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -like "*\x64\mt.exe" } | Select-Object -First 1
            if ($found) { return $found.FullName }
            $found = Get-ChildItem -Path $kits -Filter "mt.exe" -Recurse -ErrorAction SilentlyContinue |
                Select-Object -First 1
            if ($found) { return $found.FullName }
        }
    }

    throw "Required tool '$ToolName' not found on PATH or candidate locations"
}

function Test-PeResources {
    param(
        [Parameter(Mandatory = $true)]
        [string]$CoffDump,

        [Parameter(Mandatory = $true)]
        [string]$ManifestContent,

        [Parameter(Mandatory = $true)]
        [string]$ActualFileVersion,

        [Parameter(Mandatory = $true)]
        [string]$ExpectedVersionString
    )

    # 1. Parse Type blocks from llvm-readobj --coff-resources
    $typeMatches = [regex]::Matches($CoffDump, "(?m)^\s*Type:\s*(?:([A-Za-z0-9_]+)\s+)?\(ID\s+(\d+)\)\s*\[")
    $typeBlocks = @{}
    for ($i = 0; $i -lt $typeMatches.Count; $i++) {
        $typeId = [int]$typeMatches[$i].Groups[2].Value
        $startIndex = $typeMatches[$i].Index
        $endIndex = if ($i + 1 -lt $typeMatches.Count) { $typeMatches[$i + 1].Index } else { $CoffDump.Length }
        $typeBlocks[$typeId] = $CoffDump.Substring($startIndex, $endIndex - $startIndex)
    }

    # Verify GROUP_ICON (ID 14)
    if (-not $typeBlocks.ContainsKey(14)) {
        throw "Missing GROUP_ICON (ID 14) resource type in COFF resources dump"
    }
    $groupIconBlock = $typeBlocks[14]
    $groupIconLeaves = [regex]::Matches($groupIconBlock, "(?m)^\s*Data\s*\[").Count
    if ($groupIconLeaves -eq 0) {
        throw "GROUP_ICON (ID 14) has no data entries"
    }

    # Verify VERSIONINFO (ID 16)
    if (-not $typeBlocks.ContainsKey(16)) {
        throw "Missing VERSIONINFO (ID 16) resource type in COFF resources dump"
    }
    $versionBlock = $typeBlocks[16]
    $versionLeaves = [regex]::Matches($versionBlock, "(?m)^\s*Data\s*\[").Count
    if ($versionLeaves -eq 0) {
        throw "VERSIONINFO (ID 16) has no data entries"
    }

    # Verify MANIFEST (ID 24)
    if (-not $typeBlocks.ContainsKey(24)) {
        throw "Missing MANIFEST (ID 24) resource type in COFF resources dump (found 0 manifest resource leaves)"
    }
    $manifestBlock = $typeBlocks[24]
    $manifestLeaves = [regex]::Matches($manifestBlock, "(?m)^\s*Language:\s*\(ID\s+\d+\)").Count
    if ($manifestLeaves -eq 0) {
        $manifestLeaves = [regex]::Matches($manifestBlock, "(?m)^\s*Data\s*\[").Count
    }
    if ($manifestLeaves -ne 1) {
        throw "Found $manifestLeaves manifest resource leaves under type 24 (expected exactly 1)"
    }

    # 2. Verify Manifest Content
    [xml]$xml = $ManifestContent
    $ns = New-Object System.Xml.XmlNamespaceManager($xml.NameTable)
    $ns.AddNamespace("asm", "urn:schemas-microsoft-com:asm.v1")
    $ns.AddNamespace("asmv3", "urn:schemas-microsoft-com:asm.v3")
    $ns.AddNamespace("ws2", "http://schemas.microsoft.com/SMI/2016/WindowsSettings")
    $ns.AddNamespace("winrt", "urn:schemas-microsoft-com:winrt.v1")

    $descNode = $xml.SelectSingleNode("//asm:description", $ns)
    if (-not $descNode) {
        $descNode = $xml.SelectSingleNode("//*[local-name()='description']")
    }
    $description = if ($descNode) { $descNode.InnerText.Trim() } else { "" }
    if ($description -ne "windows-reactor-self-contained") {
        throw "Manifest description '$description' does not match expected self-contained description 'windows-reactor-self-contained'"
    }

    $dpiNode = $xml.SelectSingleNode("//ws2:dpiAwareness", $ns)
    if (-not $dpiNode) {
        $dpiNode = $xml.SelectSingleNode("//*[local-name()='dpiAwareness']")
    }
    $dpiAwareness = if ($dpiNode) { $dpiNode.InnerText.Trim() } else { "" }
    if ($dpiAwareness -ne "PerMonitorV2") {
        throw "Manifest dpiAwareness is not PerMonitorV2 (found '$dpiAwareness')"
    }
    $runtimeClasses = @($xml.SelectNodes("//winrt:activatableClass", $ns) | ForEach-Object { $_.GetAttribute("name") })
    foreach ($requiredClass in @("Microsoft.UI.Xaml.Application", "Microsoft.UI.Xaml.Window")) {
        if ($runtimeClasses -notcontains $requiredClass) {
            throw "Manifest is missing expected runtime class '$requiredClass'"
        }
    }

    $activatable = $xml.SelectNodes("//winrt:activatableClass", $ns)
    if (-not $activatable -or $activatable.Count -eq 0) {
        $activatable = $xml.SelectNodes("//*[local-name()='activatableClass' or local-name()='file']")
    }
    if (-not $activatable -or $activatable.Count -eq 0) {
        throw "Manifest is missing expected runtime class declarations"
    }

    # 3. Verify FileVersion
    if ($ActualFileVersion -ne $ExpectedVersionString) {
        throw "FileVersion mismatch: expected FileVersion '$ExpectedVersionString', observed FileVersion '$ActualFileVersion'"
    }
}

if (-not (Test-Path $Executable)) {
    throw "Executable '$Executable' not found"
}

$llvmReadobj = Find-ToolPath -ToolName "llvm-readobj" -CandidatePaths @(
    "C:\Program Files\LLVM\bin\llvm-readobj.exe"
)

$mt = Find-ToolPath -ToolName "mt.exe"

# Extract COFF resources dump
$resolvedExe = (Resolve-Path $Executable).Path
$coffDump = & $llvmReadobj --coff-resources $resolvedExe
if ($LASTEXITCODE -ne 0) {
    throw "llvm-readobj --coff-resources failed with exit code $LASTEXITCODE"
}
$coffDumpStr = $coffDump -join "`r`n"

# Extract Manifest resource #1
$tempManifest = [System.IO.Path]::GetTempFileName()
try {
    & $mt "-inputresource:$resolvedExe;#1" "-out:$tempManifest" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "mt.exe extraction of manifest #1 failed with exit code $LASTEXITCODE"
    }
    $manifestContent = Get-Content $tempManifest -Raw
} finally {
    if (Test-Path $tempManifest) {
        Remove-Item $tempManifest -Force -ErrorAction SilentlyContinue
    }
}

# Read FileVersion
$fileVersionInfo = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($resolvedExe)
$fileVersion = $fileVersionInfo.FileVersion

if ($SelfTest) {
    Write-Host "Running SelfTest suite for PE resource verification..."

    # Case 1: accepts_tessera_pe_resources
    try {
        Test-PeResources -CoffDump $coffDumpStr -ManifestContent $manifestContent -ActualFileVersion $fileVersion -ExpectedVersionString $ExpectedVersion
        Write-Host "  PASS: accepts_tessera_pe_resources"
    } catch {
        throw "accepts_tessera_pe_resources failed: $($_.Exception.Message)"
    }

    # Case 2: rejects_missing_group_icon
    # Remove Type 14 block from the dump
    $badDumpGroupIcon = [regex]::Replace($coffDumpStr, "(?ms)^\s*Type:\s*(?:GROUP_ICON\s+)?\(ID\s+14\)\s*\[.*?(?=^\s*Type:|\Z)", "")
    $rejected = $false
    try {
        Test-PeResources -CoffDump $badDumpGroupIcon -ManifestContent $manifestContent -ActualFileVersion $fileVersion -ExpectedVersionString $ExpectedVersion
    } catch {
        if ($_.Exception.Message -like "*GROUP_ICON*") {
            $rejected = $true
            Write-Host "  PASS: rejects_missing_group_icon ($($_.Exception.Message))"
        } else {
            throw "rejects_missing_group_icon failed to name GROUP_ICON: $($_.Exception.Message)"
        }
    }
    if (-not $rejected) {
        throw "rejects_missing_group_icon failed: accepted dump missing GROUP_ICON"
    }

    # Case 3: rejects_second_manifest_resource
    $manifestTypeMatch = [regex]::Match($coffDumpStr, "(?m)^\s*Type:\s*(?:MANIFEST\s+)?\(ID\s+24\)\s*\[")
    # Add a second Language leaf under Type 24
    $secondLeaf = "`r`n      Language: (ID 1034) [`r`n        Entry Offset: 0x999`r`n        Data [`r`n          DataRVA: 0x21E8850`r`n        ]`r`n      ]"
    $nextTypeMatch = [regex]::Match($coffDumpStr.Substring($manifestTypeMatch.Index + $manifestTypeMatch.Length), "(?m)^\s*Type:\s*(?:[A-Za-z0-9_]+\s+)?\(ID\s+\d+\)\s*\[")
    $insertAt = if ($nextTypeMatch.Success) { $manifestTypeMatch.Index + $manifestTypeMatch.Length + $nextTypeMatch.Index } else { $coffDumpStr.Length }
    $badDumpSecondManifest = $coffDumpStr.Insert($insertAt, $secondLeaf)
    $rejected = $false
    try {
        Test-PeResources -CoffDump $badDumpSecondManifest -ManifestContent $manifestContent -ActualFileVersion $fileVersion -ExpectedVersionString $ExpectedVersion
    } catch {
        if ($_.Exception.Message -match "manifest.*2" -or $_.Exception.Message -match "Found 2 manifest") {
            $rejected = $true
            Write-Host "  PASS: rejects_second_manifest_resource ($($_.Exception.Message))"
        } else {
            throw "rejects_second_manifest_resource failed to report manifest count: $($_.Exception.Message)"
        }
    }
    if (-not $rejected) {
        throw "rejects_second_manifest_resource failed: accepted dump with second manifest leaf"
    }

    # Case 4: rejects_manifest_without_per_monitor_v2
    $badManifestXml = $manifestContent -replace "PerMonitorV2", "System"
    $rejected = $false
    try {
        Test-PeResources -CoffDump $coffDumpStr -ManifestContent $badManifestXml -ActualFileVersion $fileVersion -ExpectedVersionString $ExpectedVersion
    } catch {
        if ($_.Exception.Message -like "*PerMonitorV2*") {
            $rejected = $true
            Write-Host "  PASS: rejects_manifest_without_per_monitor_v2 ($($_.Exception.Message))"
        } else {
            throw "rejects_manifest_without_per_monitor_v2 failed to name PerMonitorV2: $($_.Exception.Message)"
        }
    }
    if (-not $rejected) {
        throw "rejects_manifest_without_per_monitor_v2 failed: accepted manifest without PerMonitorV2"
    }

    # Case 5: rejects_mismatched_file_version
    $mismatchedVersion = "99.99.99"
    $rejected = $false
    try {
        Test-PeResources -CoffDump $coffDumpStr -ManifestContent $manifestContent -ActualFileVersion $fileVersion -ExpectedVersionString $mismatchedVersion
    } catch {
        if ($_.Exception.Message -like "*FileVersion*" -and $_.Exception.Message -like "*$fileVersion*" -and $_.Exception.Message -like "*$mismatchedVersion*") {
            $rejected = $true
            Write-Host "  PASS: rejects_mismatched_file_version ($($_.Exception.Message))"
        } else {
            throw "rejects_mismatched_file_version failed to report expected and observed FileVersion: $($_.Exception.Message)"
        }
    }
    if (-not $rejected) {
        throw "rejects_mismatched_file_version failed: accepted mismatched FileVersion"
    }

    Write-Host "SelfTest completed successfully: all cases verified."
    exit 0
}

# Normal verification mode:
# Without -SelfTest, check observed resource data and emit the original dump
Write-Output $coffDumpStr

Test-PeResources -CoffDump $coffDumpStr -ManifestContent $manifestContent -ActualFileVersion $fileVersion -ExpectedVersionString $ExpectedVersion
Write-Host "Verified PE resources successfully: GROUP_ICON, VERSIONINFO, 1 MANIFEST (PerMonitorV2), FileVersion '$fileVersion'."
