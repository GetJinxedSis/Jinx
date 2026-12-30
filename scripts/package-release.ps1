<#
.SYNOPSIS
    Packages Jinx (Classic + Native PC Engine + Desktop Launcher) into verified Windows release zips.
.DESCRIPTION
    Supports two packaging layouts:
      - Tester  (default): Dual-mode ready-to-extract zip (`jinx-<version>-win64-tester.zip`) containing
                           `jinx-launcher.exe`, `bin\jinx.exe` (Classic), `native\{jinx_native.dll,
                           jinx-native.exe, jinx-pack.exe}` + GPL-3.0-only notices, `docs\`, `START_HERE.txt`,
                           and `version.json`.
      - Updater          : Legacy auto-updater asset (`jinx-win64.zip`) matching
                           `launcher/src-tauri/src/updater.rs` expectations (flat Classic entries only).
      - Both             : Produces both zips in one run and writes combined `SHA256SUMS.txt`.

    Never includes copyrighted game executables (`game_scarlett_master.exe`, `native\jinx.exe`),
    generated shader packs (`render.pack*`, `render.pipelines`), user configs (`*.ini` except
    `settings-template.ini`), logs, screenshots, PDBs, ReShade/OptiScaler/relimiter/vise, or secrets.

    When `-IncludeCoreRuntime` or `-IncludeUpscalers` is passed, redistributable DLLs are stored
    once under `bin\` (`launcher/src-tauri/src/native_engine.rs` copies missing sidecars to `native\`
    automatically on first setup).
.EXAMPLE
    .\scripts\package-release.ps1 -Mode Tester -IncludeCoreRuntime
.EXAMPLE
    .\scripts\package-release.ps1 -Mode Both -IncludeCoreRuntime
.EXAMPLE
    .\scripts\package-release.ps1 -Mode Tester -IncludeUpscalers -Build
#>
[CmdletBinding()]
param(
    [ValidateSet("Tester", "Updater", "Both")]
    [string]$Mode = "Tester",
    [string]$Version = "",
    [string]$RuntimeExe = "C:\Games\GTA6-Workspace\Jinx\target\release\jinx.exe",
    [string]$LauncherExe = "C:\Games\GTA6-Workspace\Jinx\launcher\src-tauri\target\release\jinx-launcher.exe",
    [string]$NativeDir = "C:\Games\GTA6-Workspace\Jinx\native\target\release",
    [string]$BinDir = "C:\Games\Jinx\runtime\bin",
    [string]$OutDir = "C:\Games\GTA6-Workspace\Jinx\builds\release",
    [switch]$Build,
    [switch]$SkipNative,
    [switch]$IncludeCoreRuntime,
    [switch]$IncludeUpscalers,
    [switch]$IncludeNeural,
    [switch]$NoVerify
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$repoRoot = Split-Path -Parent $PSScriptRoot

if ($IncludeNeural) {
    $IncludeUpscalers = $true
}
if ($IncludeUpscalers) {
    $IncludeCoreRuntime = $true
}

function Resolve-PackageVersion {
    param([string]$Explicit)
    if (-not [string]::IsNullOrWhiteSpace($Explicit)) {
        return $Explicit.Trim()
    }
    $pkgJson = Join-Path $repoRoot "launcher\package.json"
    if (Test-Path -LiteralPath $pkgJson -PathType Leaf) {
        $parsed = Get-Content -LiteralPath $pkgJson -Raw | ConvertFrom-Json
        if ($parsed.version) {
            return "v$($parsed.version)"
        }
    }
    return "v0.8.1"
}

function Get-GitCommitShort {
    try {
        $sha = (git -C $repoRoot rev-parse --short=7 HEAD 2>$null | Out-String).Trim()
        if ($sha) { return $sha }
    }
    catch {}
    return "unknown"
}

function Get-Sha256Lower {
    param([Parameter(Mandatory)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Copy-RequiredFile {
    param(
        [Parameter(Mandatory)][string]$Source,
        [Parameter(Mandatory)][string]$Destination
    )
    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        throw "Required file missing: $Source"
    }
    $parent = Split-Path -Parent $Destination
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
}

function Copy-OptionalFile {
    param(
        [Parameter(Mandatory)][string]$Source,
        [Parameter(Mandatory)][string]$Destination
    )
    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        return $false
    }
    $parent = Split-Path -Parent $Destination
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
    return $true
}

function Copy-FilteredSidecarDir {
    param(
        [Parameter(Mandatory)][string]$SourceDir,
        [Parameter(Mandatory)][string]$DestDir
    )
    if (-not (Test-Path -LiteralPath $SourceDir -PathType Container)) {
        Write-Warning "Sidecar folder not found (skipping): $SourceDir"
        return 0
    }
    $normSrc = [System.IO.Path]::GetFullPath($SourceDir).TrimEnd('\') + '\'
    $count = 0
    foreach ($file in (Get-ChildItem -LiteralPath $SourceDir -Recurse -File)) {
        $nameLc = $file.Name.ToLowerInvariant()
        if ($nameLc.EndsWith(".original") -or $nameLc.EndsWith(".pdb") -or $nameLc.EndsWith(".log") -or $nameLc.EndsWith(".ini")) {
            continue
        }
        $rel = $file.FullName.Substring($normSrc.Length)
        $dst = Join-Path $DestDir $rel
        $parent = Split-Path -Parent $dst
        if (-not (Test-Path -LiteralPath $parent)) {
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
        }
        Copy-Item -LiteralPath $file.FullName -Destination $dst -Force
        $count++
    }
    return $count
}

function New-CleanZipFromDir {
    param(
        [Parameter(Mandatory)][string]$SourceDir,
        [Parameter(Mandatory)][string]$ZipPath
    )
    if (Test-Path -LiteralPath $ZipPath) {
        Remove-Item -LiteralPath $ZipPath -Force
    }
    $normSrc = [System.IO.Path]::GetFullPath($SourceDir).TrimEnd('\') + '\'
    $files = Get-ChildItem -LiteralPath $SourceDir -Recurse -File | Sort-Object FullName
    $fs = [System.IO.File]::Open($ZipPath, [System.IO.FileMode]::Create)
    $zip = $null
    try {
        $zip = New-Object System.IO.Compression.ZipArchive($fs, [System.IO.Compression.ZipArchiveMode]::Create, $false)
        foreach ($file in $files) {
            # Normalize to POSIX forward slashes for universal unzip compatibility.
            $entryName = $file.FullName.Substring($normSrc.Length).Replace('\', '/')
            [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $zip,
                $file.FullName,
                $entryName,
                [System.IO.Compression.CompressionLevel]::Optimal
            )
        }
    }
    finally {
        if ($zip) { $zip.Dispose() }
        $fs.Dispose()
    }
    return $files.Count
}

function Test-ZipSafety {
    param(
        [Parameter(Mandatory)][string]$ZipPath,
        [Parameter(Mandatory)][string[]]$RequiredEntries
    )
    $forbiddenPatterns = @(
        '(?i)game_scarlett_master',
        '(?i)^native/jinx\.exe$',
        '(?i)render\.pack',
        '(?i)render\.raw\.pack',
        '(?i)render\.pipelines',
        '(?i)\.original$',
        '(?i)\.pdb$',
        '(?i)\.log$',
        '(?i)\.dmp$',
        '(?i)\.png$',
        '(?i)(^|/)(settings|options|bindings|env)\.ini$',
        '(?i)(^|/)launch\.ps1$',
        '(?i)(^|/)dxgi\.dll$',
        '(?i)optiscaler',
        '(?i)relimiter',
        '(?i)reshade',
        '(?i)rtx\d*mfg',
        '(?i)rtx-encore',
        '(?i)(^|/)vise/',
        '(?i)(^|/)\.env$',
        '(?i)\.(key|pem|pfx)$'
    )

    $zip = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $entryMap = @{}
        $violations = New-Object System.Collections.Generic.List[string]
        foreach ($entry in $zip.Entries) {
            if ($entry.FullName.EndsWith('/')) { continue }
            $entryMap[$entry.FullName] = $entry.Length
            foreach ($pat in $forbiddenPatterns) {
                if ($entry.FullName -match $pat) {
                    $violations.Add("$($entry.FullName) (matched $pat)")
                    break
                }
            }
        }
        if ($violations.Count -gt 0) {
            throw "Zip safety check FAILED for ${ZipPath}:`n  - " + ($violations -join "`n  - ")
        }

        $missing = New-Object System.Collections.Generic.List[string]
        foreach ($req in $RequiredEntries) {
            if (-not $entryMap.ContainsKey($req) -or $entryMap[$req] -le 0) {
                $missing.Add($req)
            }
        }
        if ($missing.Count -gt 0) {
            throw "Zip integrity check FAILED for $ZipPath; missing or empty entries:`n  - " + ($missing -join "`n  - ")
        }

        return $entryMap.Count
    }
    finally {
        $zip.Dispose()
    }
}

function Write-TesterStartHere {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$PkgVersion,
        [Parameter(Mandatory)][string]$GitSha,
        [Parameter(Mandatory)][bool]$HasNative,
        [Parameter(Mandatory)][bool]$HasCoreRuntime,
        [Parameter(Mandatory)][bool]$HasUpscalers,
        [Parameter(Mandatory)][bool]$HasNeural
    )
    $sidecarNote = if ($HasUpscalers) {
        if ($HasNeural) {
            "Core runtime + upscaler SDKs (DLSS / DLSS-RR / DLSS-FG / DLSS 5 NR / FSR / XeSS / Reflex 2) are included under bin\."
        }
        else {
            "Core runtime + upscaler SDKs (DLSS / DLSS-RR / DLSS-FG / FSR / XeSS / Reflex 2) are included under bin\. (nvngx_dlssnr.dll omitted; optional.)"
        }
    }
    elseif ($HasCoreRuntime) {
        "Core runtime DLLs (SDL3, DXC dxcompiler/dxil, D3D12 Agility SDK, VC++ runtime) are included under bin\.`r`nUpscaler SDKs (DLSS / FSR / XeSS / Streamline) are NOT bundled — copy your own into bin\ if you want them."
    }
    else {
        "This is a LEAN package without third-party DLLs. Copy SDL3.dll, dxcompiler.dll, dxil.dll, D3D12\, and VC++ runtime DLLs into bin\ (the launcher auto-copies missing sidecars to native\)."
    }

    $nativeSection = if ($HasNative) {
        @"
2. Choose Your Engine (Classic or Native):
   - Classic (Larp): Runs directly from bin\jinx.exe after you select your game folder.
   - Native (Hustler): Isolated D3D12 PC engine under native\. On first use, click Prepare Native
     in the launcher — it patches YOUR own game_scarlett_master.exe into native\jinx.exe and
     builds render.pack + render.raw.pack locally (takes a few minutes once).
   - Combined Native binaries link TrueKeys and are licensed under GPL-3.0-only (see native\LICENSE & native\NOTICE.md).
"@
    }
    else {
        "2. Classic-only build: select your game folder in the launcher and press Play."
    }

    $text = @"
JINX $PkgVersion ($GitSha) — Windows Tester Quickstart
=====================================================

IMPORTANT: No game files, keys, shaders, saves, or user configs are included in this archive.
You must supply your own legal copy containing game_scarlett_master.exe.

1. Extract this ENTIRE zip to a writable folder with no spaces if possible, e.g. C:\Games\Jinx\
   Do NOT extract into Program Files or run directly from inside the zip.

$nativeSection

3. Runtime DLLs Status:
   $sidecarNote

4. Launch & In-Game Controls:
   - Run jinx-launcher.exe.
   - Point "Game Folder" to the directory containing game_scarlett_master.exe.
   - Runtime folder auto-detects the extracted folder containing bin\jinx.exe.
   - In-game shortcuts:
       F10 / F1 : Open/close Jinx Carbon Settings Drawer (P = Peek mode, Esc = Close)
       F9       : Cycle 5-tier Carbon Telemetry HUD (Off -> Pill -> Bar -> Deck -> Pro)
       F3       : Quick-toggle Pro telemetry HUD

5. Reporting Issues / Sharing Logs:
   If you hit a crash, graphical bug, or VRAM spill, please send:
     - logs\native.log (Native mode) or logs\play.log (Classic mode)
     - Your GPU model + VRAM size, CPU model, RAM size, and Windows build
     - A brief note on whether you used Classic or Native and what preset/upscaler was active

Full documentation is under docs\ (setup-and-quickstart.md, controls-and-input.md,
troubleshooting-and-crashes.md, CHANGELOG.md).
"@
    [System.IO.File]::WriteAllText($Path, $text, [System.Text.UTF8Encoding]::new($false))
}

$Version = Resolve-PackageVersion -Explicit $Version
$gitSha = Get-GitCommitShort
$includeNativeInTester = ($Mode -ne "Updater") -and (-not $SkipNative)

if ($Build) {
    Write-Host "Building release binaries (Thin LTO --release)..." -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot "build-deploy.ps1")
    if ($LASTEXITCODE -ne 0) { throw "Classic build failed ($LASTEXITCODE)" }

    if ($includeNativeInTester) {
        & (Join-Path $PSScriptRoot "build-deploy-native.ps1")
        if ($LASTEXITCODE -ne 0) { throw "Native build failed ($LASTEXITCODE)" }
    }

    $launcherRoot = Join-Path $repoRoot "launcher"
    Push-Location $launcherRoot
    try {
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Launcher frontend build failed ($LASTEXITCODE)" }
        Push-Location (Join-Path $launcherRoot "src-tauri")
        try {
            cargo build --release
            if ($LASTEXITCODE -ne 0) { throw "Launcher Rust build failed ($LASTEXITCODE)" }
        }
        finally {
            Pop-Location
        }
    }
    finally {
        Pop-Location
    }
}

# Validate required artifacts before staging anything.
if (-not (Test-Path -LiteralPath $RuntimeExe -PathType Leaf)) { throw "Missing Classic runtime exe: $RuntimeExe" }
if (-not (Test-Path -LiteralPath $LauncherExe -PathType Leaf)) { throw "Missing Launcher exe: $LauncherExe" }

$nativeDll = Join-Path $NativeDir "jinx_native.dll"
$nativePatch = Join-Path $NativeDir "jinx-native.exe"
$nativePack = Join-Path $NativeDir "jinx-pack.exe"
if ($includeNativeInTester) {
    foreach ($p in @($nativeDll, $nativePatch, $nativePack)) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
            throw "Missing Native release artifact: $p (run scripts\build-deploy-native.ps1 or pass -Build)"
        }
    }
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$rtHash = Get-Sha256Lower $RuntimeExe
$lnHash = Get-Sha256Lower $LauncherExe
$packagedAt = (Get-Date).ToUniversalTime().ToString("o")

$sumLines = New-Object System.Collections.Generic.List[string]
$builtZips = New-Object System.Collections.Generic.List[hashtable]

# ---------------------------------------------------------------------------
# 1. Updater zip (strictly compatible with launcher/src-tauri/src/updater.rs)
# ---------------------------------------------------------------------------
if ($Mode -eq "Updater" -or $Mode -eq "Both") {
    $stage = Join-Path $env:TEMP ("jinx-pkg-updater-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    try {
        Copy-RequiredFile -Source $RuntimeExe -Destination (Join-Path $stage "jinx.exe")
        Copy-RequiredFile -Source $LauncherExe -Destination (Join-Path $stage "jinx-launcher.exe")
        foreach ($extra in @("shader_tune_table.json", "settings-template.ini")) {
            [void](Copy-OptionalFile -Source (Join-Path $BinDir $extra) -Destination (Join-Path $stage $extra))
        }

        [ordered]@{
            version         = $Version
            git_commit      = $gitSha
            mode            = "updater"
            runtime_sha256  = $rtHash
            launcher_sha256 = $lnHash
            packaged_at     = $packagedAt
        } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $stage "version.json") -Encoding UTF8

        $zipName = "jinx-win64.zip"
        $zipPath = Join-Path $OutDir $zipName
        $entryCount = New-CleanZipFromDir -SourceDir $stage -ZipPath $zipPath

        if (-not $NoVerify) {
            $entryCount = Test-ZipSafety -ZipPath $zipPath -RequiredEntries @(
                "jinx.exe",
                "jinx-launcher.exe",
                "version.json"
            )
        }

        $zipHash = Get-Sha256Lower $zipPath
        $zipSizeMb = [math]::Round((Get-Item -LiteralPath $zipPath).Length / 1MB, 2)
        $sumLines.Add("$zipHash  $zipName")
        $builtZips.Add(@{ Name = $zipName; Path = $zipPath; SizeMB = $zipSizeMb; Entries = $entryCount; Sha256 = $zipHash })
    }
    finally {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# ---------------------------------------------------------------------------
# 2. Tester zip (dual-mode Classic + Native, ready to extract & test)
# ---------------------------------------------------------------------------
if ($Mode -eq "Tester" -or $Mode -eq "Both") {
    $stage = Join-Path $env:TEMP ("jinx-pkg-tester-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    try {
        # Root launcher + license + quickstart
        Copy-RequiredFile -Source $LauncherExe -Destination (Join-Path $stage "jinx-launcher.exe")
        [void](Copy-OptionalFile -Source (Join-Path $repoRoot "LICENSE") -Destination (Join-Path $stage "LICENSE"))

        # Classic runtime under bin\ (so launcher detect_default_runtime_dir() resolves automatically)
        $stageBin = Join-Path $stage "bin"
        New-Item -ItemType Directory -Path $stageBin -Force | Out-Null
        Copy-RequiredFile -Source $RuntimeExe -Destination (Join-Path $stageBin "jinx.exe")
        foreach ($extra in @("shader_tune_table.json", "settings-template.ini")) {
            [void](Copy-OptionalFile -Source (Join-Path $BinDir $extra) -Destination (Join-Path $stageBin $extra))
        }

        $sidecarCount = 0
        if ($IncludeCoreRuntime) {
            foreach ($dll in @("SDL3.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "dxcompiler.dll", "dxil.dll")) {
                if (Copy-OptionalFile -Source (Join-Path $BinDir $dll) -Destination (Join-Path $stageBin $dll)) {
                    $sidecarCount++
                }
                else {
                    Write-Warning "Core runtime DLL missing from ${BinDir}: $dll"
                }
            }
            $sidecarCount += Copy-FilteredSidecarDir -SourceDir (Join-Path $BinDir "D3D12") -DestDir (Join-Path $stageBin "D3D12")
        }
        if ($IncludeUpscalers) {
            Write-Warning "Bundling vendor upscaler SDKs (NVIDIA DLSS/Streamline, AMD FSR, Intel XeSS). Verify redistribution terms before sharing publicly."
            foreach ($dll in @("nvngx_dlss.dll", "nvngx_dlssd.dll", "nvngx_dlssg.dll")) {
                if (Copy-OptionalFile -Source (Join-Path $BinDir $dll) -Destination (Join-Path $stageBin $dll)) {
                    $sidecarCount++
                }
            }
            if ($IncludeNeural) {
                if (Copy-OptionalFile -Source (Join-Path $BinDir "nvngx_dlssnr.dll") -Destination (Join-Path $stageBin "nvngx_dlssnr.dll")) {
                    $sidecarCount++
                }
            }
            foreach ($dirName in @("dlss", "fsr", "streamline", "xess", "reflex2")) {
                $sidecarCount += Copy-FilteredSidecarDir -SourceDir (Join-Path $BinDir $dirName) -DestDir (Join-Path $stageBin $dirName)
            }
        }

        # Native PC Engine under native\ (no game exe / no packs; user builds locally via launcher)
        $nativeManifest = $null
        if ($includeNativeInTester) {
            $stageNative = Join-Path $stage "native"
            New-Item -ItemType Directory -Path $stageNative -Force | Out-Null
            Copy-RequiredFile -Source $nativeDll -Destination (Join-Path $stageNative "jinx_native.dll")
            Copy-RequiredFile -Source $nativePatch -Destination (Join-Path $stageNative "jinx-native.exe")
            Copy-RequiredFile -Source $nativePack -Destination (Join-Path $stageNative "jinx-pack.exe")
            foreach ($doc in @("LICENSE", "NOTICE.md", "THIRD-PARTY-NOTICES.md")) {
                Copy-RequiredFile -Source (Join-Path $repoRoot "native\$doc") -Destination (Join-Path $stageNative $doc)
            }
            [void](Copy-OptionalFile -Source (Join-Path $repoRoot "native\truekeys\THIRD-PARTY.md") -Destination (Join-Path $stageNative "truekeys\THIRD-PARTY.md"))

            $nativeManifest = [ordered]@{
                license           = "GPL-3.0-only"
                jinx_native_dll   = (Get-Sha256Lower $nativeDll)
                jinx_native_exe   = (Get-Sha256Lower $nativePatch)
                jinx_pack_exe     = (Get-Sha256Lower $nativePack)
            }
        }

        # Documentation
        $stageDocs = Join-Path $stage "docs"
        New-Item -ItemType Directory -Path $stageDocs -Force | Out-Null
        foreach ($doc in @("setup-and-quickstart.md", "controls-and-input.md", "troubleshooting-and-crashes.md", "CHANGELOG.md")) {
            [void](Copy-OptionalFile -Source (Join-Path $repoRoot "docs\$doc") -Destination (Join-Path $stageDocs $doc))
        }

        # Tester quickstart guide
        Write-TesterStartHere `
            -Path (Join-Path $stage "START_HERE.txt") `
            -PkgVersion $Version `
            -GitSha $gitSha `
            -HasNative $includeNativeInTester `
            -HasCoreRuntime ([bool]$IncludeCoreRuntime) `
            -HasUpscalers ([bool]$IncludeUpscalers) `
            -HasNeural ([bool]$IncludeNeural)

        # Manifests (root version.json + bin\version.json for launcher installed-version readout)
        $manifest = [ordered]@{
            version              = $Version
            git_commit           = $gitSha
            mode                 = "tester"
            profile              = "release (Thin LTO)"
            engines              = if ($includeNativeInTester) { @("classic", "native") } else { @("classic") }
            includes_core_dlls   = [bool]$IncludeCoreRuntime
            includes_upscalers   = [bool]$IncludeUpscalers
            includes_neural_dlss = [bool]$IncludeNeural
            sidecar_files        = $sidecarCount
            launcher_sha256      = $lnHash
            runtime_sha256       = $rtHash
            native               = $nativeManifest
            packaged_at          = $packagedAt
        } | ConvertTo-Json -Depth 5
        Set-Content -LiteralPath (Join-Path $stage "version.json") -Encoding UTF8 -Value $manifest
        Set-Content -LiteralPath (Join-Path $stageBin "version.json") -Encoding UTF8 -Value $manifest

        $safeVersion = ($Version -replace '[^a-zA-Z0-9._-]', '_')
        $zipSuffix = if ($IncludeNeural) { "full-nr" } elseif ($IncludeUpscalers) { "full" } elseif ($IncludeCoreRuntime) { "tester-runtime" } else { "tester" }
        $zipName = "jinx-$safeVersion-win64-$zipSuffix.zip"
        $zipPath = Join-Path $OutDir $zipName
        $entryCount = New-CleanZipFromDir -SourceDir $stage -ZipPath $zipPath

        if (-not $NoVerify) {
            $required = [System.Collections.Generic.List[string]]@(
                "jinx-launcher.exe",
                "bin/jinx.exe",
                "bin/version.json",
                "version.json",
                "START_HERE.txt"
            )
            if ($includeNativeInTester) {
                $required.Add("native/jinx_native.dll")
                $required.Add("native/jinx-native.exe")
                $required.Add("native/jinx-pack.exe")
                $required.Add("native/LICENSE")
                $required.Add("native/NOTICE.md")
            }
            if ($IncludeCoreRuntime) {
                $required.Add("bin/SDL3.dll")
                $required.Add("bin/dxcompiler.dll")
                $required.Add("bin/dxil.dll")
                $required.Add("bin/D3D12/D3D12Core.dll")
            }
            $entryCount = Test-ZipSafety -ZipPath $zipPath -RequiredEntries $required.ToArray()
        }

        $zipHash = Get-Sha256Lower $zipPath
        $zipSizeMb = [math]::Round((Get-Item -LiteralPath $zipPath).Length / 1MB, 2)
        $sumLines.Add("$zipHash  $zipName")
        $builtZips.Add(@{ Name = $zipName; Path = $zipPath; SizeMB = $zipSizeMb; Entries = $entryCount; Sha256 = $zipHash })
    }
    finally {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$sumsPath = Join-Path $OutDir "SHA256SUMS.txt"
$sumLines | Set-Content -LiteralPath $sumsPath -Encoding ASCII

Write-Host ""
Write-Host "PACKAGED ($Version @ $gitSha):" -ForegroundColor Green
foreach ($z in $builtZips) {
    Write-Host ("  ZIP      : {0} ({1} MB, {2} files)" -f $z.Path, $z.SizeMB, $z.Entries) -ForegroundColor Cyan
    Write-Host ("  SHA-256  : {0}" -f $z.Sha256)
}
Write-Host "  CHECKSUMS: $sumsPath"
Write-Host "  jinx.exe : $rtHash"
Write-Host "  launcher : $lnHash"
if ($includeNativeInTester) {
    Write-Host ("  native   : {0} (jinx_native.dll)" -f (Get-Sha256Lower $nativeDll))
    Write-Host ("  patcher  : {0} (jinx-native.exe)" -f (Get-Sha256Lower $nativePatch))
    Write-Host ("  packer   : {0} (jinx-pack.exe)" -f (Get-Sha256Lower $nativePack))
}
Write-Host ("  VERIFY   : {0}" -f $(if ($NoVerify) { "SKIPPED (-NoVerify)" } else { "PASSED (zero forbidden files, all required entries present)" })) -ForegroundColor Green
