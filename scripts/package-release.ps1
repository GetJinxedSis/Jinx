param(
    [string]$Version = "v0.4.0",
    [string]$RuntimeExe = "C:\Games\GTA6-Workspace\Jinx\target\release\jinx.exe",
    [string]$LauncherExe = "C:\Games\GTA6-Workspace\Jinx\launcher\src-tauri\target\release\jinx-launcher.exe",
    [string]$BinDir = "C:\Games\Jinx\runtime\bin",
    [string]$OutDir = "C:\Games\GTA6-Workspace\Jinx\builds\release"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $RuntimeExe)) { throw "Missing runtime exe: $RuntimeExe" }
if (-not (Test-Path -LiteralPath $LauncherExe)) { throw "Missing launcher exe: $LauncherExe" }

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$stage = Join-Path $env:TEMP ("jinx-pkg-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $stage -Force | Out-Null

try {
    Copy-Item -LiteralPath $RuntimeExe -Destination (Join-Path $stage "jinx.exe") -Force
    Copy-Item -LiteralPath $LauncherExe -Destination (Join-Path $stage "jinx-launcher.exe") -Force

    foreach ($extra in @("shader_tune_table.json", "settings-template.ini")) {
        $src = Join-Path $BinDir $extra
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $stage $extra) -Force
        }
    }

    $rtHash = (Get-FileHash -LiteralPath $RuntimeExe -Algorithm SHA256).Hash.ToLower()
    $lnHash = (Get-FileHash -LiteralPath $LauncherExe -Algorithm SHA256).Hash.ToLower()
    @{
        version = $Version
        runtime_sha256 = $rtHash
        launcher_sha256 = $lnHash
        packaged_at = (Get-Date).ToUniversalTime().ToString("o")
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage "version.json") -Encoding UTF8

    $zipPath = Join-Path $OutDir "jinx-win64.zip"
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zipPath -CompressionLevel Optimal

    $zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLower()
    "$zipHash  jinx-win64.zip" | Set-Content -LiteralPath (Join-Path $OutDir "SHA256SUMS.txt") -Encoding ASCII

    Write-Output "PACKAGED:"
    Write-Output "  ZIP     : $zipPath ($([math]::Round((Get-Item $zipPath).Length / 1MB, 2)) MB)"
    Write-Output "  SHA-256 : $zipHash"
    Write-Output "  jinx.exe: $rtHash"
    Write-Output "  launcher: $lnHash"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
