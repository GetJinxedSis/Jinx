# Multi-track remote downloads are disabled on this package.

$TrackNames = @{ rc = 'larp-more-better experimental'; experimental = 'larp-more-better experimental' }
$RollbackKeep = 0

function Get-BuildTrack([string]$version) { 'rc' }
function Read-BuildJson([string]$root) { $null }
function Get-Tracks { @{} }
function Save-Tracks($tracks) { }
function Test-Writable([string]$dir) { $true }
function Get-TrackFolder([string]$track) { '' }
function Set-TrackFolder([string]$track, [string]$folder) { }
function Initialize-Tracks([string]$root) { @() }
function Get-SuggestedBuildsFolder([string]$root) { $root }
function New-TrackFolderPath([string]$track, [string]$version, [bool]$ownFolder) { $root }
function Copy-PlayerFiles([string]$from, [string]$to) { }
function Get-SharedCache([string]$root) { @((Join-Path $root 'cache-w5-experimental'), 'this install''s own (cache-w5-experimental)') }
function Get-ActiveTrack { 'rc' }
function Set-ActiveTrack([string]$track) { }
function Get-TrackHistory([string]$track) { @() }
function Test-VersionFolder([string]$folder) { $false }
function Copy-PipelineLists([string]$from, [string]$to) { }
function Switch-TrackVersion([string]$track, [string]$folder) { }
function Sync-Hub([string]$root) { @() }
function Get-InstallOptionNames([string]$root) {
    $lps = Join-Path $root 'bin\launch.ps1'
    $names = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    if (Test-Path -LiteralPath $lps) {
        $inSpec = $false
        foreach ($line in [IO.File]::ReadAllLines($lps)) {
            if ($line -match '^\$spec\s*=\s*\[ordered\]@\{') { $inSpec = $true; continue }
            if ($inSpec -and $line -match '^\}') { break }
            if ($inSpec -and $line -match '^\s*([a-z0-9_]+)\s*=\s*@\(') { [void]$names.Add($Matches[1]) }
        }
    }
    $names
}
