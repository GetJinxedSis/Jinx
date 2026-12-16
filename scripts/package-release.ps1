<#
.SYNOPSIS
    Packages a clean, open-source playable Jinx ZIP release (jinx-launcher.exe + bin\jinx.exe + shader-replace + tune table).
.DESCRIPTION
    Creates a lightweight, GPL-3.0-or-later-clean playable ZIP in `builds\`:
      - jinx-launcher.exe (includes built-in 1-click downloader for D3D12 Agility SDK, SDL3, DLSS, Streamline & FSR)
      - bin\jinx.exe
      - bin\shader-replace\*
      - bin\shader_tune_table.json
      - README.md & LICENSE
    Optionally pass -IncludeThirdPartyBin <path> to also create a private `-FULL.zip` bundling D3D12/SDL3/DLSS/FSR/Streamline.
.EXAMPLE
    .\scripts\package-release.ps1 -Version "0.2.0"
#>
[CmdletBinding()]
param(
    [string]$Version = "0.2.0",
    [string]$IncludeThirdPartyBin = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
$jinxExe = Join-Path $repo "target\release\jinx.exe"
$launcherExe = Join-Path $repo "launcher\src-tauri\target\release\jinx-launcher.exe"
$shaderReplace = Join-Path $repo "target\shader-replace"
$tuneJson = Join-Path $repo "packaging\shader_tune_table.json"
$buildsDir = Join-Path $repo "builds"

foreach ($req in @($jinxExe, $launcherExe, $shaderReplace, $tuneJson)) {
    if (-not (Test-Path $req)) {
        throw "Required build artifact missing: $req"
    }
}

New-Item -ItemType Directory -Path $buildsDir -Force | Out-Null
$stage = Join-Path $env:TEMP ("jinx-pkg-" + [guid]::NewGuid().ToString("N"))
$stageBin = Join-Path $stage "bin"
New-Item -ItemType Directory -Path $stageBin -Force | Out-Null

try {
    Copy-Item $launcherExe (Join-Path $stage "jinx-launcher.exe") -Force
    Copy-Item $jinxExe (Join-Path $stageBin "jinx.exe") -Force
    Copy-Item $shaderReplace (Join-Path $stageBin "shader-replace") -Recurse -Force
    Copy-Item $tuneJson (Join-Path $stageBin "shader_tune_table.json") -Force
    Copy-Item (Join-Path $repo "README.md") (Join-Path $stage "README.md") -Force
    Copy-Item (Join-Path $repo "LICENSE") (Join-Path $stage "LICENSE") -Force

    $zipName = "jinx-v$Version-windows-x64.zip"
    $zipPath = Join-Path $buildsDir $zipName
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zipPath -CompressionLevel Optimal

    $sha = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
    $size = (Get-Item $zipPath).Length
    $sumsPath = Join-Path $buildsDir "SHA256SUMS-v$Version.txt"
    "$sha  $zipName" | Set-Content -Path $sumsPath -Encoding ASCII

    Write-Host "Packaged: $zipPath ($size bytes)" -ForegroundColor Green
    Write-Host "SHA-256 : $sha" -ForegroundColor Cyan

    if ($IncludeThirdPartyBin -and (Test-Path $IncludeThirdPartyBin)) {
        foreach ($d in @("D3D12", "dlss", "fsr", "streamline")) {
            $s = Join-Path $IncludeThirdPartyBin $d
            if (Test-Path $s) { Copy-Item $s (Join-Path $stageBin $d) -Recurse -Force }
        }
        foreach ($f in @("SDL3.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")) {
            $s = Join-Path $IncludeThirdPartyBin $f
            if (Test-Path $s) { Copy-Item $s (Join-Path $stageBin $f) -Force }
        }
        $fullZipName = "jinx-v$Version-windows-x64-FULL.zip"
        $fullZipPath = Join-Path $buildsDir $fullZipName
        if (Test-Path $fullZipPath) { Remove-Item $fullZipPath -Force }
        Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $fullZipPath -CompressionLevel Optimal
        $fullSha = (Get-FileHash $fullZipPath -Algorithm SHA256).Hash.ToLower()
        $fullSize = (Get-Item $fullZipPath).Length
        Add-Content -Path $sumsPath -Value "$fullSha  $fullZipName" -Encoding ASCII
        Write-Host "Packaged FULL: $fullZipPath ($fullSize bytes)" -ForegroundColor Green
        Write-Host "SHA-256 FULL : $fullSha" -ForegroundColor Cyan
    }
}
finally {
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
}
