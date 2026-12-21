<#
.SYNOPSIS
    Builds Jinx (jinx.exe) with Thin LTO (--release) and optionally deploys or archives the binary.
.DESCRIPTION
    Enforces Jinx build guardrails:
      - Always builds `cargo build --release -p larp` (Thin LTO; never `--profile dist`).
      - Auto-locates Windows SDK `dxc.exe` (preferring 10.0.26100.0).
      - Prints binary size and SHA-256 checksum.
.EXAMPLE
    .\scripts\build-deploy.ps1
.EXAMPLE
    .\scripts\build-deploy.ps1 -Deploy -DeployPath "C:\path\to\Jinx\bin\jinx.exe"
.EXAMPLE
    .\scripts\build-deploy.ps1 -Deploy -DeployPath "C:\path\to\Jinx\bin\jinx.exe" -ArchiveTag "v0.1.0"
#>
[CmdletBinding()]
param(
    [switch]$Deploy,
    [string]$DeployPath = "",
    [string]$ArchiveTag = "",
    [switch]$RunTests
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    # Locate DXC (prefer 10.0.26100.0, fallback to newest installed Windows SDK)
    if (-not $env:DXC -or -not (Test-Path $env:DXC)) {
        $preferredDxc = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
        if (Test-Path $preferredDxc) {
            $env:DXC = $preferredDxc
        } else {
            $found = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\dxc.exe" -ErrorAction SilentlyContinue |
                Sort-Object FullName | Select-Object -Last 1
            if ($found) {
                $env:DXC = $found.FullName
            } else {
                throw "dxc.exe not found. Install the Windows 10/11 SDK or set `$env:DXC."
            }
        }
    }

    Write-Host "Using DXC: $env:DXC" -ForegroundColor Cyan

    if ($RunTests) {
        Write-Host "Running blobs invariant test..." -ForegroundColor Cyan
        cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    Write-Host "Building Jinx (--release, Thin LTO)..." -ForegroundColor Cyan
    cargo build --release -p larp
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $exe = Join-Path $repoRoot "target\release\jinx.exe"
    if (-not (Test-Path $exe)) {
        throw "Expected binary not found at $exe"
    }

    $info = Get-Item $exe
    $sha  = (Get-FileHash $exe -Algorithm SHA256).Hash
    Write-Host ""
    Write-Host "Build succeeded:" -ForegroundColor Green
    Write-Host "  Binary : $($info.FullName)"
    Write-Host "  Size   : $($info.Length) bytes"
    Write-Host "  SHA-256: $sha"

    if ($Deploy) {
        if (-not $DeployPath) {
            throw "Specify -DeployPath when using -Deploy (e.g. -DeployPath 'C:\path\to\Jinx\bin\jinx.exe')."
        }
        $destDir = Split-Path -Parent $DeployPath
        if (-not (Test-Path $destDir)) {
            throw "Deploy directory does not exist: $destDir"
        }
        Copy-Item $exe $DeployPath -Force
        Write-Host "  Deployed -> $DeployPath" -ForegroundColor Green
    }

    if ($ArchiveTag) {
        $buildsDir = Join-Path $repoRoot "builds"
        New-Item -ItemType Directory -Path $buildsDir -Force | Out-Null
        $archivePath = Join-Path $buildsDir "jinx-$ArchiveTag.exe"
        Copy-Item $exe $archivePath -Force
        Write-Host "  Archived -> $archivePath" -ForegroundColor Green
    }
}
finally {
    Pop-Location
}
