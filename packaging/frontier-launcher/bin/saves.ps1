# Game saves from other builds (the launcher's Setup tab: Import saves...).
# Every larp build keeps the game's saves the same way: <data>\7952987A\saves\0009000000000001\<config>\
# <container>~<hash>\v<N>\..., with the game's persistent local storage beside it (<data>\7952987A\storage).
# Only where <data> is differs, so a save from one build works in another as it is. Known places:
#   %LOCALAPPDATA%\larp\data           larp's default (larp, LarpCity, larp-amd, GIMZZY run without a launcher)
#   %LOCALAPPDATA%\darner\data          Darner (or %USERPROFILE%\AppData\LocalLow\darner\data)
#   %LOCALAPPDATA%\<other>\data         any other fork that keeps larp's layout under its own name
#   <install>\data                      packages that keep data beside themselves (larp frontier, LarpCity's
#                                       launchers), looked for near this install, on the Desktop, in
#                                       Downloads and Documents, and beside the game's folder
#   <this install>\data\7952987A\save-backups\<time>   the saves an earlier import here replaced
# An import replaces this install's saves (and storage, when the source has it); what it replaces goes to
# save-backups first. The game's own settings (picture, controls, sound: the SettingsProfileSettings
# container) stay this install's, as Darner learnt (an import there overwrote a player's settings).

$SaveTitle = '7952987A'
$SaveUser = '0009000000000001'
$SaveScid = '00000000-0000-0000-0000-00007952987a'

function Test-SaveContainerName([string]$name) { $name -match '^[^~]+~[0-9A-Fa-f]{16}$' }
function Test-SettingsContainer([string]$name) { $name -like 'SettingsProfileSettings*' }

# A save folder's save containers (the game's settings not counted) and when the newest was written.
function Get-SaveSummary([string]$saves) {
    $user = Join-Path $saves $SaveUser
    if (-not (Test-Path -LiteralPath $user)) { return $null }
    $containers = @(Get-ChildItem -LiteralPath $user -Directory -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue } |
        Where-Object { (Test-SaveContainerName $_.Name) -and -not (Test-SettingsContainer $_.Name) })
    if (-not $containers.Count) { return $null }
    # Save slots (SARCnnnn) are what a player calls saves; the profile container (Player~) is not one.
    $slots = @($containers | Where-Object { $_.Name -like 'SARC*' })
    if ($slots.Count) { $containers = $slots }
    $newest = Get-ChildItem -LiteralPath $user -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    [pscustomobject]@{ Count = $containers.Count; Modified = $(if ($newest) { $newest.LastWriteTime } else { $null }) }
}

# The save slots of a saves folder, newest first: Slot (its number), Container (its folder), Mission (the name the
# game shows, "(Autosave) ..." for the autosave), Saved (when the game wrote it). The newest version (v<N>) of
# each slot holds a header (file 1): u32 version, u32 size, u64 hash, u32 Unix time saved, ..., the mission's
# name in UTF-16 from byte 36.
function Get-SaveSlots([string]$saves) {
    $user = Join-Path $saves $SaveUser
    if (-not (Test-Path -LiteralPath $user)) { return @() }
    $out = foreach ($c in @(Get-ChildItem -LiteralPath $user -Directory -ErrorAction SilentlyContinue |
            ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue } |
            Where-Object { (Test-SaveContainerName $_.Name) -and $_.Name -like 'SARC*' })) {
        $v = Get-ChildItem -LiteralPath $c.FullName -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^v(\d+)$' } |
            Sort-Object { [int]($_.Name.Substring(1)) } -Descending | Select-Object -First 1
        $mission = ''; $saved = $null
        if ($v) {
            $h = Join-Path $v.FullName '1'
            try {
                $b = [IO.File]::ReadAllBytes($h)
                if ($b.Length -ge 38) {
                    $t = [BitConverter]::ToUInt32($b, 16)
                    if ($t -gt 1500000000) { $saved = [DateTimeOffset]::FromUnixTimeSeconds($t).LocalDateTime }
                    $mission = [Text.Encoding]::Unicode.GetString($b, 36, [Math]::Min(256, $b.Length - 36)).Split([char]0)[0].Trim()
                }
            } catch { }
            if (-not $saved) {
                $f = Get-ChildItem -LiteralPath $v.FullName -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
                if ($f) { $saved = $f.LastWriteTime }
            }
        }
        $num = -1; if ($c.Name -match '^SARC(\d+)~') { $num = [int]$Matches[1] }
        [pscustomobject]@{
            Slot = $num; Container = $c.Name; Path = $c.FullName
            Mission = $(if ($mission) { $mission } else { '(no name)' }); Saved = $saved
            Autosave = $mission -like '(Autosave)*'
        }
    }
    @($out | Sort-Object { if ($_.Saved) { $_.Saved } else { [datetime]::MinValue } } -Descending)
}

# Every place on this PC that holds saves, but this install's own: Path (the <data>\7952987A folder),
# Build (what it is), Count, Modified; newest first.
function Find-LarpSaves([string]$root, [string]$gameDir) {
    $mine = [IO.Path]::GetFullPath((Join-Path $root "data\$SaveTitle")).TrimEnd('\')
    $found = [ordered]@{}
    $add = {
        param([string]$dir, [string]$build)
        try { $full = [IO.Path]::GetFullPath($dir).TrimEnd('\') } catch { return }
        if ($full -ieq $mine -or $found.Contains($full.ToLowerInvariant())) { return }
        $s = Get-SaveSummary (Join-Path $full 'saves')
        if ($s) { $found[$full.ToLowerInvariant()] = [pscustomobject]@{ Path = $full; Build = $build; Count = $s.Count; Modified = $s.Modified } }
    }
    $local = $env:LOCALAPPDATA
    if ($local) {
        & $add (Join-Path $local "larp\data\$SaveTitle") 'larp default folder (larp, LarpCity, larp-amd, GIMZZY)'
        & $add (Join-Path $local "darner\data\$SaveTitle") 'Darner'
        foreach ($d in Get-ChildItem -LiteralPath $local -Directory -ErrorAction SilentlyContinue) {
            & $add (Join-Path $d.FullName "data\$SaveTitle") "$($d.Name) (in %LOCALAPPDATA%)"
        }
    }
    if ($env:USERPROFILE) { & $add (Join-Path $env:USERPROFILE "AppData\LocalLow\darner\data\$SaveTitle") 'Darner' }
    # Packages that keep data beside themselves: a folder up to three down from these that has data\7952987A.
    $near = @((Split-Path -Parent $root), [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('MyDocuments'))
    if ($env:USERPROFILE) { $near += Join-Path $env:USERPROFILE 'Downloads' }
    if ($gameDir) { $near += $gameDir; $near += (Split-Path -Parent $gameDir) }
    foreach ($top in ($near | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique)) {
        $dirs = @(Get-Item -LiteralPath $top) + @(Get-ChildItem -LiteralPath $top -Directory -Recurse -Depth 2 -ErrorAction SilentlyContinue)
        foreach ($d in $dirs) {
            $t = Join-Path $d.FullName "data\$SaveTitle"
            if (Test-Path -LiteralPath (Join-Path $t 'saves')) {
                $what = "larp package: $($d.Name)"
                if (Test-Path -LiteralPath (Join-Path $d.FullName 'bin\launcher.ps1')) { $what = "larp frontier package: $($d.Name)" }
                & $add $t $what
            }
            # A shared folder of saves with the game's own layout at its top (saves\0009000000000001, and
            # storage beside it), as players pass them around ("Chapter 1 Missions 1-19").
            elseif ($d.Name -ine $SaveTitle -and (Test-Path -LiteralPath (Join-Path $d.FullName "saves\$SaveUser"))) {
                & $add $d.FullName "saves folder: $($d.Name)"
            }
        }
    }
    # The saves earlier imports here replaced.
    $backups = Join-Path $mine 'save-backups'
    foreach ($b in Get-ChildItem -LiteralPath $backups -Directory -ErrorAction SilentlyContinue) { & $add $b.FullName "this install, before an import ($($b.Name))" }
    @($found.Values | Sort-Object { if ($_.Modified) { $_.Modified } else { [datetime]::MinValue } } -Descending)
}

# A folder or zip shared by hand, as a <data>\7952987A folder: the one it holds, or one made in `stage` from a
# zip or folder that starts lower down (at saves, at 0009000000000001, at the title's folder, or at the
# save containers themselves).
function Resolve-SaveSource([string]$path, [string]$stage) {
    $from = $path
    if ((Get-Item -LiteralPath $path) -is [IO.FileInfo]) {
        if ([IO.Path]::GetExtension($path) -ine '.zip') { throw "$([IO.Path]::GetFileName($path)): choose a save folder or a .zip" }
        $from = Join-Path $stage 'unzipped'
        Expand-Archive -LiteralPath $path -DestinationPath $from -Force
    }
    $dirs = @(Get-Item -LiteralPath $from) + @(Get-ChildItem -LiteralPath $from -Directory -Recurse -Depth 5 -ErrorAction SilentlyContinue) |
        Sort-Object { $_.FullName.Length }
    foreach ($d in $dirs) {
        if (Test-Path -LiteralPath (Join-Path $d.FullName "saves\$SaveUser")) { return $d.FullName }
        $title = Join-Path $stage 'title'
        $into = $null; $what = $null
        if ($d.Name -ieq 'saves' -and (Test-Path -LiteralPath (Join-Path $d.FullName $SaveUser))) { $into = 'saves'; $what = @(Get-ChildItem -LiteralPath $d.FullName -Force) }
        elseif ($d.Name -ieq $SaveUser) { $into = 'saves'; $what = @($d) }
        elseif ($d.Name -ieq $SaveScid) { $into = "saves\$SaveUser"; $what = @($d) }
        else {
            $c = @(Get-ChildItem -LiteralPath $d.FullName -Directory -ErrorAction SilentlyContinue | Where-Object { Test-SaveContainerName $_.Name })
            if ($c.Count) { $into = "saves\$SaveUser\$SaveScid"; $what = $c }
        }
        if ($into) {
            $to = Join-Path $title $into
            New-Item -ItemType Directory -Force $to | Out-Null
            foreach ($w in $what) { Copy-Item -LiteralPath $w.FullName $to -Recurse -Force }
            return $title
        }
    }
    throw "no game saves in $([IO.Path]::GetFileName($path)) (looked for saves\$SaveUser, or save containers named <name>~<16 hex digits>)"
}

# Makes `source` (a <data>\7952987A folder) this install's saves; returns what it did, a line each.
function Import-LarpSaves([string]$root, [string]$source) {
    if (@(Get-CimInstance Win32_Process -Filter "Name='larp.exe' OR Name='larp-znver5.exe' OR Name='larp-alderlake.exe' OR Name='larp-diag.exe' OR Name='larp-bench.exe'" -ErrorAction SilentlyContinue | Where-Object { [string]$_.CommandLine -notmatch '\bhdr-view\b' }).Count) { throw 'the game is running: close it, then import' }
    if (-not (Get-SaveSummary (Join-Path $source 'saves'))) { throw "no game saves in $source" }
    $mine = Join-Path $root "data\$SaveTitle"
    New-Item -ItemType Directory -Force $mine | Out-Null
    $stamp = Get-Date -Format 'yyyy-MM-dd HH-mm-ss'
    $backup = Join-Path $mine "save-backups\$stamp"
    $lines = @()
    $parts = @('saves')
    if (Test-Path -LiteralPath (Join-Path $source 'storage')) { $parts += 'storage' }
    # What is replaced goes to save-backups first (copied, so this install is whole if a step fails).
    foreach ($p in $parts) {
        $have = Join-Path $mine $p
        if (Test-Path -LiteralPath $have) {
            New-Item -ItemType Directory -Force $backup | Out-Null
            Copy-Item -LiteralPath $have (Join-Path $backup $p) -Recurse -Force
        }
    }
    if (Test-Path -LiteralPath $backup) { $lines += "Saves: this install's own kept in data\$SaveTitle\save-backups\$stamp" }
    foreach ($p in $parts) {
        $to = Join-Path $mine $p
        if (Test-Path -LiteralPath $to) { Remove-Item -LiteralPath $to -Recurse -Force }
        Copy-Item -LiteralPath (Join-Path $source $p) $to -Recurse -Force
    }
    # The game's settings stay this install's: the imported ones out, ours (from the backup) back.
    $saves = Join-Path $mine 'saves'
    foreach ($s in @(Get-ChildItem -LiteralPath $saves -Directory -Recurse -ErrorAction SilentlyContinue | Where-Object { Test-SettingsContainer $_.Name })) {
        Remove-Item -LiteralPath $s.FullName -Recurse -Force
    }
    $old = Join-Path $backup 'saves'
    if (Test-Path -LiteralPath $old) {
        foreach ($s in @(Get-ChildItem -LiteralPath $old -Directory -Recurse | Where-Object { Test-SettingsContainer $_.Name })) {
            $rel = $s.FullName.Substring($old.Length).TrimStart('\')
            $dest = Join-Path $saves $rel
            New-Item -ItemType Directory -Force (Split-Path -Parent $dest) | Out-Null
            Copy-Item -LiteralPath $s.FullName $dest -Recurse -Force
        }
        $lines += 'Saves: the game''s settings (picture, controls, sound) kept as they were here'
    }
    $sum = Get-SaveSummary $saves
    $lines += "Saves: $($sum.Count) save(s) imported from $source$(if ('storage' -in $parts) { ', with its local storage' })"
    $lines
}

# Adds the chosen save slots (`paths`: containers inside `source`'s saves) to this install's saves, each in
# place of the same slot here, the rest of this install's saves kept. This install's saves go to save-backups
# first. Returns what it did, a line each.
function Import-LarpSaveSlots([string]$root, [string]$source, [string[]]$paths) {
    if (@(Get-CimInstance Win32_Process -Filter "Name='larp.exe' OR Name='larp-znver5.exe' OR Name='larp-alderlake.exe' OR Name='larp-diag.exe' OR Name='larp-bench.exe'" -ErrorAction SilentlyContinue | Where-Object { [string]$_.CommandLine -notmatch '\bhdr-view\b' }).Count) { throw 'the game is running: close it, then import' }
    $from = Join-Path $source 'saves'
    $mine = Join-Path $root "data\$SaveTitle"
    $saves = Join-Path $mine 'saves'
    $lines = @()
    if (Test-Path -LiteralPath $saves) {
        $stamp = Get-Date -Format 'yyyy-MM-dd HH-mm-ss'
        $backup = Join-Path $mine "save-backups\$stamp"
        New-Item -ItemType Directory -Force $backup | Out-Null
        Copy-Item -LiteralPath $saves (Join-Path $backup 'saves') -Recurse -Force
        $lines += "Saves: this install's own kept in data\$SaveTitle\save-backups\$stamp"
    }
    $fromFull = [IO.Path]::GetFullPath($from).TrimEnd('\')
    $n = 0
    foreach ($p in $paths) {
        $full = [IO.Path]::GetFullPath($p).TrimEnd('\')
        if (-not $full.StartsWith($fromFull + '\', [StringComparison]::OrdinalIgnoreCase)) { continue }
        $rel = $full.Substring($fromFull.Length + 1)
        $dest = Join-Path $saves $rel
        $parent = Split-Path -Parent $dest
        New-Item -ItemType Directory -Force $parent | Out-Null
        # The same slot here (its name before ~) goes, whatever its hash.
        $slot = ([IO.Path]::GetFileName($full) -split '~', 2)[0]
        foreach ($old in @(Get-ChildItem -LiteralPath $parent -Directory -ErrorAction SilentlyContinue | Where-Object { ($_.Name -split '~', 2)[0] -ieq $slot })) {
            Remove-Item -LiteralPath $old.FullName -Recurse -Force
        }
        Copy-Item -LiteralPath $full $dest -Recurse -Force
        $n++
    }
    $lines += "Saves: $n save(s) added from $source, the rest of this install's saves kept"
    $lines
}
