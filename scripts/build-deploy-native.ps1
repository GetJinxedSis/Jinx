<#
.SYNOPSIS
    Builds, tests, deploys, and generates shader packs for the Jinx Native PC Engine.
.DESCRIPTION
    Operates strictly inside `native/` (workspace) and `-DeployDir` (default: `C:\Games\Jinx\runtime\native`).
    Never modifies the Classic runtime (`bin\jinx.exe`), ReShade/OptiScaler/relimiter/vise, user `.ini` files,
    or existing `cache\` files.

    Sequential release build order is enforced to avoid Thin LTO object collisions (`LNK1104`) between
    `jinx-native --lib` and `jinx-native --bin jinx-native`.
.EXAMPLE
    .\scripts\build-deploy-native.ps1 -RunTests -Deploy -BuildPacks
.EXAMPLE
    .\scripts\build-deploy-native.ps1 -Deploy -BuildPacks -SkipRaw
#>
[CmdletBinding()]
param(
    [switch]$RunTests,
    [switch]$Deploy,
    [switch]$BuildPacks,
    [string]$DeployDir = "C:\Games\Jinx\runtime\native",
    [string]$GameDir = "C:\Games\the_title\the_title",
    [string]$BuildName = "Jinx-Native-0.8.1",
    [string]$Card = "nvidia-32",
    [string]$ClassicBinDir = "C:\Games\Jinx\runtime\bin",
    [switch]$StageVise,
    [switch]$SkipRaw
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot   = Split-Path -Parent $PSScriptRoot
$nativeRoot = Join-Path $repoRoot "native"
$releaseDir = Join-Path $nativeRoot "target\release"

function Resolve-Dxc {
    if ($env:DXC -and (Test-Path -LiteralPath $env:DXC)) {
        return $env:DXC
    }
    $preferredDxc = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
    if (Test-Path -LiteralPath $preferredDxc) {
        return $preferredDxc
    }
    $found = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\dxc.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName | Select-Object -Last 1
    if ($found) {
        return $found.FullName
    }
    throw "dxc.exe not found. Install the Windows 10/11 SDK or set `$env:DXC."
}

function Test-FileMagic {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$ExpectedAscii
    )
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $expected = [System.Text.Encoding]::ASCII.GetBytes($ExpectedAscii)
    $fs = [System.IO.File]::OpenRead($Path)
    try {
        if ($fs.Length -lt $expected.Length) {
            return $false
        }
        $buf = New-Object byte[] $expected.Length
        $read = $fs.Read($buf, 0, $buf.Length)
        if ($read -ne $expected.Length) {
            return $false
        }
        for ($i = 0; $i -lt $expected.Length; $i++) {
            if ($buf[$i] -ne $expected[$i]) {
                return $false
            }
        }
        return $true
    }
    finally {
        $fs.Dispose()
    }
}

function Assert-NotRunningFromDir {
    param(
        [Parameter(Mandatory)][string]$TargetDir
    )
    $normDir = [System.IO.Path]::GetFullPath($TargetDir).TrimEnd('\') + '\'
    $procs = Get-Process -Name "jinx" -ErrorAction SilentlyContinue
    foreach ($p in $procs) {
        $procPath = $null
        try {
            $procPath = $p.Path
        }
        catch {
            $procPath = $null
        }
        if ($procPath -and ([System.IO.Path]::GetFullPath($procPath)).StartsWith($normDir, [System.StringComparison]::OrdinalIgnoreCase)) {
            throw "Refusing to overwrite binaries while jinx.exe (PID $($p.Id)) is running from $procPath. Close the game first."
        }
    }
}

function Copy-FileIfMissingOrNewer {
    param(
        [Parameter(Mandatory)][string]$Source,
        [Parameter(Mandatory)][string]$Destination
    )
    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        return $false
    }
    $destParent = Split-Path -Parent $Destination
    if (-not (Test-Path -LiteralPath $destParent)) {
        New-Item -ItemType Directory -Path $destParent -Force | Out-Null
    }
    if (Test-Path -LiteralPath $Destination -PathType Leaf) {
        $srcItem = Get-Item -LiteralPath $Source
        $dstItem = Get-Item -LiteralPath $Destination
        if ($srcItem.LastWriteTimeUtc -le $dstItem.LastWriteTimeUtc -and $srcItem.Length -eq $dstItem.Length) {
            return $false
        }
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
    return $true
}

function Copy-DirIfMissingOrNewer {
    param(
        [Parameter(Mandatory)][string]$SourceDir,
        [Parameter(Mandatory)][string]$DestDir
    )
    if (-not (Test-Path -LiteralPath $SourceDir -PathType Container)) {
        return 0
    }
    $copied = 0
    $normSrc = [System.IO.Path]::GetFullPath($SourceDir).TrimEnd('\') + '\'
    $files = Get-ChildItem -LiteralPath $SourceDir -Recurse -File
    foreach ($file in $files) {
        $rel = $file.FullName.Substring($normSrc.Length)
        $dst = Join-Path $DestDir $rel
        if (Copy-FileIfMissingOrNewer -Source $file.FullName -Destination $dst) {
            $copied++
        }
    }
    return $copied
}

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$Text
    )
    [System.IO.File]::WriteAllText($Path, $Text, [System.Text.UTF8Encoding]::new($false))
}

function Get-NativeTitleBuildHash {
    $titleRs = Join-Path $nativeRoot "crates\jinx-native-pc\src\title.rs"
    if (Test-Path -LiteralPath $titleRs -PathType Leaf) {
        $match = Select-String -LiteralPath $titleRs -Pattern 'pub const BUILD:\s*&str\s*=\s*"([0-9a-f]{64})"' | Select-Object -First 1
        if ($match) {
            return $match.Matches[0].Groups[1].Value
        }
    }
    return "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93"
}

function Get-PackVersion {
    param(
        [Parameter(Mandatory)][string]$PackName,
        [Parameter(Mandatory)][string]$CardKind
    )
    if ($PackName -eq "render.raw.pack") {
        return 3
    }
    if ($CardKind.StartsWith("nvidia-", [System.StringComparison]::OrdinalIgnoreCase)) {
        return 7
    }
    return 6
}

function Show-FileHash {
    param(
        [Parameter(Mandatory)][string]$Label,
        [Parameter(Mandatory)][string]$Path
    )
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $item = Get-Item -LiteralPath $Path
        $sha = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
        Write-Host ("  {0,-18} {1,14:N0} bytes  SHA-256: {2}" -f $Label, $item.Length, $sha)
    }
}

$env:DXC = Resolve-Dxc
Write-Host "Using DXC: $env:DXC" -ForegroundColor Cyan

if (-not (Test-Path -LiteralPath $nativeRoot -PathType Container)) {
    throw "Native workspace not found at $nativeRoot"
}

Push-Location $nativeRoot
try {
    if ($RunTests) {
        Write-Host "Running native workspace tests..." -ForegroundColor Cyan
        cargo test --workspace
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    Write-Host "Building jinx-native (--lib, --release, Thin LTO)..." -ForegroundColor Cyan
    cargo build --release -p jinx-native --lib
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "Building jinx-native (--bin jinx-native, --release, Thin LTO)..." -ForegroundColor Cyan
    cargo build --release -p jinx-native --bin jinx-native
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "Building jinx-pack (--release, Thin LTO)..." -ForegroundColor Cyan
    cargo build --release -p jinx-pack
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
finally {
    Pop-Location
}

$builtDll    = Join-Path $releaseDir "jinx_native.dll"
$builtPatch  = Join-Path $releaseDir "jinx-native.exe"
$builtPacker = Join-Path $releaseDir "jinx-pack.exe"

foreach ($artifact in @($builtDll, $builtPatch, $builtPacker)) {
    if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) {
        throw "Expected native build artifact not found: $artifact"
    }
}

Write-Host ""
Write-Host "Native build succeeded:" -ForegroundColor Green
Show-FileHash -Label "jinx_native.dll" -Path $builtDll
Show-FileHash -Label "jinx-native.exe" -Path $builtPatch
Show-FileHash -Label "jinx-pack.exe"   -Path $builtPacker

$backupDir = $null
$runtimeRoot = Split-Path -Parent $DeployDir

if ($Deploy) {
    Write-Host ""
    Write-Host "Deploying native runtime to $DeployDir..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Path $DeployDir -Force | Out-Null

    Assert-NotRunningFromDir -TargetDir $DeployDir

    # Back up any existing native binaries before overwriting.
    $existingToBackup = @(@("jinx_native.dll", "jinx-native.exe", "jinx-pack.exe", "jinx.exe") |
        ForEach-Object { Join-Path $DeployDir $_ } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf })

    if ($existingToBackup.Count -gt 0) {
        $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
        $backupDir = Join-Path $runtimeRoot "backups\native-$stamp"
        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
        foreach ($src in $existingToBackup) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $backupDir (Split-Path -Leaf $src)) -Force
        }
        Write-Host "  Backed up $($existingToBackup.Count) existing file(s) -> $backupDir" -ForegroundColor Yellow
    }

    foreach ($src in @($builtDll, $builtPatch, $builtPacker)) {
        $dst = Join-Path $DeployDir (Split-Path -Leaf $src)
        Copy-Item -LiteralPath $src -Destination $dst -Force
    }

    # Stage redistributable SDK sidecars read-only from Classic bin dir.
    # Intentionally excludes: *.original, OptiScaler.asi, relimiter.addon64, dxgi.dll, ReShade.ini, vise/.
    if (Test-Path -LiteralPath $ClassicBinDir -PathType Container) {
        $sidecarCopied = 0
        $sidecarFiles = @(
            "D3D12\D3D12Core.dll",
            "D3D12\d3d12SDKLayers.dll",
            "SDL3.dll",
            "msvcp140.dll",
            "vcruntime140.dll",
            "vcruntime140_1.dll",
            "dxcompiler.dll",
            "dxil.dll",
            "nvngx_dlss.dll",
            "nvngx_dlssd.dll",
            "nvngx_dlssg.dll",
            "nvngx_dlssnr.dll"
        )
        foreach ($rel in $sidecarFiles) {
            $src = Join-Path $ClassicBinDir $rel
            $dst = Join-Path $DeployDir $rel
            if (Copy-FileIfMissingOrNewer -Source $src -Destination $dst) {
                $sidecarCopied++
            }
        }

        $sidecarDirs = @("dlss", "fsr", "streamline", "xess", "reflex2")
        foreach ($dirName in $sidecarDirs) {
            $srcDir = Join-Path $ClassicBinDir $dirName
            $dstDir = Join-Path $DeployDir $dirName
            $sidecarCopied += Copy-DirIfMissingOrNewer -SourceDir $srcDir -DestDir $dstDir
        }

        Write-Host "  Staged $sidecarCopied SDK sidecar file(s) from $ClassicBinDir (read-only)" -ForegroundColor Green
    }
    else {
        Write-Warning "Classic bin dir not found ($ClassicBinDir); skipping SDK sidecar staging."
    }

    # Ensure native mods folder exists without clearing user-installed mods.
    $modsDir = Join-Path $DeployDir "mods"
    New-Item -ItemType Directory -Path $modsDir -Force | Out-Null

    if ($StageVise) {
        $classicLoader = Join-Path $ClassicBinDir "mods\vise_loader.dll"
        $classicVise   = Join-Path $ClassicBinDir "vise"
        $nativeLoader  = Join-Path $modsDir "vise_loader.dll"
        $nativeVise    = Join-Path $DeployDir "vise"

        if (Test-Path -LiteralPath $classicLoader -PathType Leaf) {
            if (Copy-FileIfMissingOrNewer -Source $classicLoader -Destination $nativeLoader) {
                Write-Host "  Staged vise_loader.dll -> $nativeLoader" -ForegroundColor Green
            }
            else {
                Write-Host "  vise_loader.dll already up to date in $modsDir" -ForegroundColor DarkGray
            }
        }
        else {
            Write-Warning "vise_loader.dll not found at $classicLoader; skipping."
        }

        if (Test-Path -LiteralPath $classicVise -PathType Container) {
            New-Item -ItemType Directory -Path $nativeVise -Force | Out-Null
            $normSrc = [System.IO.Path]::GetFullPath($classicVise).TrimEnd('\') + '\'
            $preserveConfigs = @("vise.ini", "modmee.ini", "vi-emotes-pose.ini", "vise-menu-settings.json", "vi_radio_state.json")
            $viseCopied = 0
            $files = Get-ChildItem -LiteralPath $classicVise -Recurse -File | Where-Object {
                $rel = $_.FullName.Substring($normSrc.Length)
                $rel -notmatch '(?i)(^|\\)(Modmee-backups|\.jinx-mods)(\\|$)' -and
                $rel -notmatch '(?i)\.log$'
            }
            foreach ($file in $files) {
                $rel = $file.FullName.Substring($normSrc.Length)
                $dst = Join-Path $nativeVise $rel
                $leaf = Split-Path -Leaf $rel
                if ((Test-Path -LiteralPath $dst -PathType Leaf) -and ($preserveConfigs -contains $leaf.ToLowerInvariant())) {
                    continue
                }
                if (Copy-FileIfMissingOrNewer -Source $file.FullName -Destination $dst) {
                    $viseCopied++
                }
            }
            Write-Host "  Staged $viseCopied VISE/Modmee file(s) -> $nativeVise (Classic bin\vise untouched)" -ForegroundColor Green
        }
        else {
            Write-Warning "Classic vise dir not found at $classicVise; skipping."
        }
    }

    Write-Host "Deployed native binaries:" -ForegroundColor Green
    Show-FileHash -Label "jinx_native.dll" -Path (Join-Path $DeployDir "jinx_native.dll")
    Show-FileHash -Label "jinx-native.exe" -Path (Join-Path $DeployDir "jinx-native.exe")
    Show-FileHash -Label "jinx-pack.exe"   -Path (Join-Path $DeployDir "jinx-pack.exe")
}

if ($BuildPacks) {
    Write-Host ""
    Write-Host "Building native executable and shader packs..." -ForegroundColor Cyan

    $gameExe = Join-Path $GameDir "game_scarlett_master.exe"
    if (-not (Test-Path -LiteralPath $gameExe -PathType Leaf)) {
        throw "Game executable not found: $gameExe"
    }

    $patchExe = Join-Path $DeployDir "jinx-native.exe"
    $packExe  = Join-Path $DeployDir "jinx-pack.exe"
    if (-not (Test-Path -LiteralPath $patchExe -PathType Leaf)) {
        throw "jinx-native.exe not found in $DeployDir (run with -Deploy first)."
    }
    if (-not (Test-Path -LiteralPath $packExe -PathType Leaf)) {
        throw "jinx-pack.exe not found in $DeployDir (run with -Deploy first)."
    }

    Assert-NotRunningFromDir -TargetDir $DeployDir

    # 1. Patch game_scarlett_master.exe -> native\jinx.exe (also verifies BLAKE3 == title::BUILD).
    $nativeGameExe = Join-Path $DeployDir "jinx.exe"
    Write-Host "  Running jinx-native pc-program..." -ForegroundColor Cyan
    & $patchExe pc-program $gameExe $nativeGameExe $BuildName
    if ($LASTEXITCODE -ne 0) {
        throw "jinx-native pc-program failed with exit code $LASTEXITCODE"
    }
    if (-not (Test-Path -LiteralPath $nativeGameExe -PathType Leaf) -or (Get-Item -LiteralPath $nativeGameExe).Length -eq 0) {
        throw "Expected non-empty patched executable at $nativeGameExe"
    }

    $gameHash = Get-NativeTitleBuildHash
    $makingDir = Join-Path $DeployDir "making"

    # 2. Build main render.pack.
    $mainPack = Join-Path $DeployDir "render.pack"
    $mainPart = Join-Path $DeployDir "render.pack.part"
    $mainWork = Join-Path $makingDir "main"
    New-Item -ItemType Directory -Path $mainWork -Force | Out-Null

    $mainArgs = @($GameDir, $mainPart, "--card", $Card, "--work", $mainWork, "--progress")
    if (Test-FileMagic -Path $mainPack -ExpectedAscii "HUSTLER2") {
        $mainArgs += @("--before", $mainPack)
    }

    Write-Host "  Building render.pack (card=$Card)..." -ForegroundColor Cyan
    $mainWatch = [System.Diagnostics.Stopwatch]::StartNew()
    & $packExe @mainArgs
    $mainExit = $LASTEXITCODE
    $mainWatch.Stop()
    if ($mainExit -ne 0) {
        throw "jinx-pack (render.pack) failed with exit code $mainExit"
    }
    if (-not (Test-FileMagic -Path $mainPart -ExpectedAscii "HUSTLER2")) {
        throw "Generated render.pack.part does not begin with HUSTLER2 magic"
    }
    Move-Item -LiteralPath $mainPart -Destination $mainPack -Force
    $mainBytes = (Get-Item -LiteralPath $mainPack).Length
    $mainVer   = Get-PackVersion -PackName "render.pack" -CardKind $Card
    Write-Utf8NoBom -Path "$mainPack.from" -Text "$gameHash $Card $mainVer $mainBytes"
    Write-Host ("  render.pack ready: {0:N0} bytes in {1:N1} s (provenance: {2})" -f $mainBytes, $mainWatch.Elapsed.TotalSeconds, "$gameHash $Card $mainVer $mainBytes") -ForegroundColor Green

    # 3. Build Beer RR render.raw.pack unless -SkipRaw is set.
    $rawPack = Join-Path $DeployDir "render.raw.pack"
    if (-not $SkipRaw) {
        $rawPart = Join-Path $DeployDir "render.raw.pack.part"
        $rawWork = Join-Path $makingDir "raw"
        New-Item -ItemType Directory -Path $rawWork -Force | Out-Null

        Write-Host "  Building render.raw.pack (card=$Card, --raw)..." -ForegroundColor Cyan
        $rawWatch = [System.Diagnostics.Stopwatch]::StartNew()
        & $packExe $GameDir $rawPart --raw --card $Card --work $rawWork --progress
        $rawExit = $LASTEXITCODE
        $rawWatch.Stop()
        if ($rawExit -ne 0) {
            throw "jinx-pack (render.raw.pack) failed with exit code $rawExit"
        }
        if (-not (Test-FileMagic -Path $rawPart -ExpectedAscii "HUSTLER2")) {
            throw "Generated render.raw.pack.part does not begin with HUSTLER2 magic"
        }
        Move-Item -LiteralPath $rawPart -Destination $rawPack -Force
        $rawBytes = (Get-Item -LiteralPath $rawPack).Length
        $rawVer   = Get-PackVersion -PackName "render.raw.pack" -CardKind $Card
        Write-Utf8NoBom -Path "$rawPack.from" -Text "$gameHash $Card $rawVer $rawBytes"
        Write-Host ("  render.raw.pack ready: {0:N0} bytes in {1:N1} s (provenance: {2})" -f $rawBytes, $rawWatch.Elapsed.TotalSeconds, "$gameHash $Card $rawVer $rawBytes") -ForegroundColor Green
    }
    else {
        Write-Host "  Skipping render.raw.pack (-SkipRaw)." -ForegroundColor Yellow
    }

    # 4. Seed render.pipelines from Classic created-pipelines.bin if compatible VICPSOS1 magic (read-only copy).
    $classicPipelines = Join-Path $runtimeRoot "cache\pipelines\created-pipelines.bin"
    $nativePipelines  = Join-Path $DeployDir "render.pipelines"
    if (Test-Path -LiteralPath $classicPipelines -PathType Leaf) {
        if (Test-FileMagic -Path $classicPipelines -ExpectedAscii "VICPSOS1") {
            $copiedSeed = Copy-FileIfMissingOrNewer -Source $classicPipelines -Destination $nativePipelines
            if ($copiedSeed) {
                $seedBytes = (Get-Item -LiteralPath $nativePipelines).Length
                Write-Host ("  Seeded render.pipelines from Classic created-pipelines.bin (VICPSOS1, {0:N0} bytes)" -f $seedBytes) -ForegroundColor Green
            }
            else {
                Write-Host "  render.pipelines is already up to date with Classic created-pipelines.bin (VICPSOS1)." -ForegroundColor DarkGray
            }
        }
        else {
            Write-Warning "Classic created-pipelines.bin does not have VICPSOS1 magic; not seeding render.pipelines."
        }
    }
    else {
        Write-Host "  No Classic created-pipelines.bin found at $classicPipelines; skipping render.pipelines seed." -ForegroundColor DarkGray
    }

    # 5. Clean up temporary making\ work directory after successful pack generation.
    if (Test-Path -LiteralPath $makingDir) {
        Remove-Item -LiteralPath $makingDir -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "  Cleaned up temporary work folder: $makingDir" -ForegroundColor DarkGray
    }

    Write-Host ""
    Write-Host "Pack build artifacts:" -ForegroundColor Green
    Show-FileHash -Label "jinx.exe"        -Path $nativeGameExe
    Show-FileHash -Label "render.pack"     -Path $mainPack
    if (-not $SkipRaw) {
        Show-FileHash -Label "render.raw.pack" -Path $rawPack
    }
}

Write-Host ""
Write-Host "Done." -ForegroundColor Green
