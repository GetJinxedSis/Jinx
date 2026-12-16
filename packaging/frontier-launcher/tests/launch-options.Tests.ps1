using namespace System.Management.Automation.Language

param([string]$LauncherRoot = (Split-Path -Parent $PSScriptRoot))

$ErrorActionPreference = 'Stop'

function Read-ScriptAst([string]$Name) {
    $tokens = $null
    $errors = $null
    $ast = [Parser]::ParseFile((Join-Path (Join-Path $LauncherRoot 'bin') $Name), [ref]$tokens, [ref]$errors)
    if ($errors.Count) { throw ($errors -join [Environment]::NewLine) }
    $ast
}

function Get-TestFunction($Ast, [string]$Name) {
    $definition = $Ast.Find({ param($node) $node -is [FunctionDefinitionAst] -and $node.Name -eq $Name }, $false)
    if (-not $definition) { throw "Missing launcher function $Name" }
    [scriptblock]::Create($definition.Extent.Text)
}

function Assert-Equal($Expected, $Actual) {
    if ($null -eq $Expected -and $Actual -eq '') { return }  # .NET may expose an unset variable as an empty string.
    if ($Expected -cne $Actual) { throw "Expected [$Expected], got [$Actual]" }
}

function Test-Case([string]$Name, [scriptblock]$Body) {
    & $Body
    Write-Host "PASS $Name"
    $script:passed++
}

function Get-TestStatement($Ast, [string]$Pattern) {
    $found = @($Ast.EndBlock.Statements | Where-Object { $_.Extent.Text -cmatch $Pattern })
    if ($found.Count -ne 1) { throw "Expected one statement matching [$Pattern], found $($found.Count)" }
    [scriptblock]::Create($found[0].Extent.Text)
}

$launch = Read-ScriptAst 'launch.ps1'
$launcher = Read-ScriptAst 'launcher.ps1'
$setup = Read-ScriptAst 'setup.ps1'
$Bin = Join-Path $LauncherRoot 'bin'
. (Join-Path $Bin 'gamesettings.ps1')
. (Get-TestFunction $setup 'Get-SystemStatus')
. (Get-TestFunction $setup 'Get-PagefileStatus')
. (Get-TestFunction $setup 'Start-MemoryRead')
. (Get-TestFunction $setup 'Receive-MemoryRead')
. (Get-TestFunction $launch 'Set-ControllerAndMfgEnvironment')
. (Get-TestFunction $launch 'Set-EnvIni')
. (Get-TestFunction $launcher 'Get-EnvLines')
. (Get-TestFunction $launcher 'Test-MfgUnlockerAvailable')

# Evaluate the launcher's option schema and parsing statements without starting the game.
$script:readOptions = [scriptblock]::Create(($launch.Extent.Text -creplace '(?s)^.*?(\$opt = @\{\}.*?)(?=\r?\nfunction Read-PresetSnapshot).*$', '$1'))
$script:schema = $launch.FindAll({
    param($node)
    $node -is [AssignmentStatementAst] -and $node.Left -is [VariableExpressionAst] -and
    $node.Left.VariablePath.UserPath -in 'spec', 'gone'
}, $false) | ForEach-Object { [scriptblock]::Create($_.Extent.Text) }

function Read-TestOptions([string]$ini) {
    foreach ($define in $script:schema) { . $define }
    . $script:readOptions
    @{ Values = $opt; Explicit = $fromIni }
}

$script:passed = 0
$runtimeOn = @('LARP_RT_OWN_COMPACTION', 'LARP_TABLE_MEMO', 'LARP_BUDGET_ZERO_AT_CLOSE',
    'LARP_PLANE_MAIN_HEAP', 'LARP_W4_GUEST_READ_FAST', 'LARP_W4_STAGE_ELIDE', 'LARP_W4_PLACED_SRV_CACHE')
$runtimeOff = @('LARP_DEEP_BARRIERS', 'LARP_COPY_MEMO', 'LARP_DESC_WAIT_ON_ADDR', 'LARP_SENDPREP')
$runtimeKeys = $runtimeOn + $runtimeOff + @('LARP_DISCARD_ZERO')
$envNames = @(
    'LARP_W6_INPUT', 'LARP_W6_lower', 'LARP_W6_REMOVE', 'LARP_HAPTICS_GAIN_DB',
    'LARP_DS_TRIGGER_STRENGTH', 'LARP_DS_TRIGGERS', 'LARP_DS_HAPTICS',
    'LARP_DS_TRIGGER_RUMBLE', 'LARP_DS_LIGHTBAR', 'LARP_MFG_UNLOCKER',
    'LARP_FLM3', 'LARP_SL_BUFFERS', 'LARP_FG_BACKEND', 'LARP_FRAME_WARP', 'LARP_FRAME_WARP_BACKEND', 'LARP_FRAME_GENERATOR',
    'LARP_DISPLAY_MODE', 'LARP_RESOLUTION',
    'LARP_RR_RT_BLEND', 'LARP_RR_HIT_DISTANCE', 'LARP_AUDIO_DEVICE_MS',
    'LARP_AUDIO_PRIORITY', 'LARP_SUBRENDER_WORKERS', 'LARP_SKIP_PIPELINES',
    'LARP_VIGNETTE', 'LARP_HDR_VIGNETTE',
    'LARP_CONTROLS', 'LARP_VSYNC', 'LARP_NO_TEARING', 'LARP_UNFOCUSED_FPS', 'LARP_OWNED'
) + $runtimeKeys
$saved = @{}
$temp = Join-Path ([IO.Path]::GetTempPath()) ('larp-launch-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $temp
try {
    foreach ($name in $envNames) {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name)
        [Environment]::SetEnvironmentVariable($name, $null)
    }
    $envIni = Join-Path $temp 'env.ini'
    $optsIni = Join-Path $temp 'options.ini'
    $bundled = Join-Path $LauncherRoot 'options.ini'

    Test-Case 'env.ini accepts ASCII I under tr-TR and rejects non-ASCII names' {
        $thread = [Threading.Thread]::CurrentThread
        $culture = $thread.CurrentCulture
        $uiCulture = $thread.CurrentUICulture
        try {
            $thread.CurrentCulture = [Globalization.CultureInfo]::GetCultureInfo('tr-TR')
            $thread.CurrentUICulture = $thread.CurrentCulture
            $env:LARP_W6_REMOVE = 'old'
            $nonAscii = 'LARP_W6_' + [char]0x0131
            [IO.File]::WriteAllLines($envIni, @(
                'LARP_W6_INPUT = on # comment', 'LARP_W6_lower = kept',
                'LARP_W6_REMOVE =', "$nonAscii = rejected"
            ))
            Set-EnvIni $envIni
            Assert-Equal 'on' $env:LARP_W6_INPUT
            Assert-Equal 'kept' $env:LARP_W6_lower
            Assert-Equal $null $env:LARP_W6_REMOVE
            Assert-Equal $null ([Environment]::GetEnvironmentVariable($nonAscii))
            $envBox = @{ Text = 'LARP_W6_INPUT = on # comment' }
            $preview = Get-EnvLines
            Assert-Equal 'LARP_W6_INPUT' $preview[0][0]
            Assert-Equal 'on' $preview[0][1]
        } finally {
            $thread.CurrentCulture = $culture
            $thread.CurrentUICulture = $uiCulture
        }
    }

    Test-Case 'system checks default on, off keeps the logged speed without warnings' {
        Assert-Equal 'on' (Read-TestOptions $bundled).Values.system_checks
        [IO.File]::WriteAllText($optsIni, '')
        Assert-Equal 'on' (Read-TestOptions $optsIni).Values.system_checks
        [IO.File]::WriteAllText($optsIni, 'system_checks = off')
        $checks = (Read-TestOptions $optsIni).Values.system_checks
        Assert-Equal 'off' $checks
        $card = @{ Name = 'NVIDIA GeForce'; DriverVersion = '31.0.15.5186' }
        $dimm = @{ FormFactor = 8; SMBIOSMemoryType = 34; ConfiguredClockSpeed = 4800; Speed = 6000 }
        $result = Get-SystemStatus $card $dimm $checks
        Assert-Equal 0 $result.Warnings.Count
        Assert-Equal 4800 $result.Speed
        Assert-Equal 2 (Get-SystemStatus $card $dimm 'on').Warnings.Count
        Assert-Equal $true ($launcher.Extent.Text.Contains("Add-Choice 'system_checks' 'Driver & XMP/EXPO check'"))
    }

    Test-Case 'NVIDIA driver branch uses the last five WDDM digits' {
        $card = @{ Name = 'NVIDIA GeForce'; DriverDate = [datetime]::Today }
        foreach ($v in '551.86', '31.0.15.5186') {
            $card.DriverVersion = $v
            $result = Get-SystemStatus $card @() 'on'
            Assert-Equal 1 $result.Warnings.Count
            Assert-Equal $true $result.Warnings[0].Contains('551.86')
        }
        foreach ($v in '572.00', '576.52', '621.47', '32.0.15.7216', '32.0.15.7652', '32.0.16.2147') {
            $card.DriverVersion = $v
            Assert-Equal 0 (Get-SystemStatus $card @() 'on').Warnings.Count
        }
    }

    Test-Case 'driver age applies to discrete adapters only after 180 days' {
        foreach ($name in 'NVIDIA GeForce', 'AMD Radeon RX 7900 XT', 'Intel(R) Arc(TM) A770 Graphics') {
            $card = @{ Name = $name; DriverVersion = '621.47'; DriverDate = [datetime]::Today.AddDays(-180) }
            Assert-Equal 0 (Get-SystemStatus $card @() 'on').Warnings.Count
            $card.DriverDate = [datetime]::Today.AddDays(-181)
            Assert-Equal 1 (Get-SystemStatus $card @() 'on').Warnings.Count
            $card.DriverDate = $card.DriverDate.ToString('yyyyMMddHHmmss') + '.000000+000'
            Assert-Equal 1 (Get-SystemStatus $card @() 'on').Warnings.Count
            $card.DriverDate = 'unknown'
            Assert-Equal 0 (Get-SystemStatus $card @() 'on').Warnings.Count
        }
        foreach ($name in 'Intel(R) UHD Graphics', 'Intel(R) Arc(TM) Graphics', 'AMD Radeon 780M Graphics') {
            $card = @{ Name = $name; DriverDate = [datetime]::Today.AddDays(-500) }
            Assert-Equal 0 (Get-SystemStatus $card @() 'on').Warnings.Count
        }
    }

    Test-Case 'desktop DDR thresholds, rated SODIMM and soldered or unknown memory' {
        foreach ($row in @(
            @(8,34,4800,4800,1), @(8,34,6000,6000,0), @(8,26,2400,2400,1), @(8,26,3600,3600,0),
            @(8,0,4800,4800,1), @(8,0,2133,2133,1), @(8,34,5200,6000,1), @(8,34,0,6000,0),
            @(12,34,4800,6000,1), @(12,34,4800,4800,0), @(8,35,4800,6400,0), @(12,30,2133,3200,0),
            @(13,34,4800,6000,0), @(0,0,4800,6000,0)
        )) {
            $dimm = @{ FormFactor = $row[0]; SMBIOSMemoryType = $row[1]; ConfiguredClockSpeed = $row[2]; Speed = $row[3] }
            $result = Get-SystemStatus @() @($dimm, $dimm) 'on'
            Assert-Equal $row[4] $result.Warnings.Count
            if ($row[4]) { Assert-Equal $true $result.Warnings[0].Contains('XMP/EXPO/DOCP') }
        }
    }

    Test-Case 'startup console and system.log warn together, speed logged even with checks off' {
        $logBlock = Get-TestStatement $launch '(?s)^if \(\$onLinux\).*?Receive-MemoryRead'
        $onLinux = $false
        $logs = $temp
        $exe = Join-Path $temp 'larp.exe'
        function Get-Gpus { [pscustomobject]@{ Name = 'NVIDIA GeForce'; DriverVersion = '31.0.15.5186' } }
        function Get-CimInstance($ClassName) {
            if ($ClassName -eq 'Win32_Processor') { return @{ Name = 'CPU' } }
            @{ TotalVisibleMemorySize = 32MB; TotalVirtualMemorySize = 48MB }
        }
        function Receive-MemoryRead { @{ ConfiguredClockSpeed = 4800; Speed = 6000; FormFactor = 8; SMBIOSMemoryType = 34 } }
        foreach ($checks in 'on','off') {
            $opt = @{ system_checks = $checks }
            $console = @(& $logBlock 6>&1 | ForEach-Object { "$_" })
            $lines = Get-Content (Join-Path $temp 'system.log')
            $count = if ($checks -eq 'on') { 2 } else { 0 }
            Assert-Equal $count @($console -match '^WARNING:').Count
            Assert-Equal $count @($lines -match '^WARNING:').Count
            Assert-Equal 1 @($lines -match '^ram:.*GB \(4800 MT/s\)').Count
        }
    }

    Test-Case 'Diagnostics starts disabled without a query, toggles warnings and clears the Setup notice' {
        . (Get-TestFunction $launcher 'Update-SystemNotice')
        function Get-Choice { $selected }
        function Start-MemoryRead { $script:reads++ }
        $script:reads = 0
        $script:setupText = 'Setup'
        $systemAdapters = @(@{ Name = 'NVIDIA GeForce'; DriverVersion = '31.0.15.5186' })
        $systemNotice = @{}
        $setupHint = @{}
        $selected = 'off'
        Update-SystemNotice
        Assert-Equal 0 $script:reads
        Assert-Equal '' $systemNotice.Text
        $selected = 'on'
        Update-SystemNotice
        Assert-Equal 1 $script:reads
        Assert-Equal $true $systemNotice.Text.Contains('551.86')
        Assert-Equal $systemNotice.Text $setupHint.Text
        $selected = 'off'
        Update-SystemNotice
        Assert-Equal '' $systemNotice.Text
        Assert-Equal 'Setup' $setupHint.Text
    }

    Test-Case 'missing memory provider cannot stop launch' {
        $result = Get-SystemStatus @() @() 'on'
        Assert-Equal 0 $result.Warnings.Count
        Assert-Equal $null $result.Speed
        if (-not (Get-Command Get-CimInstance -ErrorAction SilentlyContinue)) {
            $read = Start-MemoryRead
            Assert-Equal $true ([bool]$read)
            Assert-Equal 0 @(Receive-MemoryRead $read 2000).Count
        }
    }

    Test-Case 'haptics defaults and packaged options both launch at +20 dB' {
        foreach ($file in @($optsIni, $bundled)) {
            $options = Read-TestOptions $file
            Set-ControllerAndMfgEnvironment $options.Values $options.Explicit
            Assert-Equal '20' $env:LARP_HAPTICS_GAIN_DB
        }
    }

    Test-Case 'explicit controller options reach the engine' {
        [IO.File]::WriteAllLines($optsIni, @(
            'ds_haptics_gain = 8', 'ds_trigger_strength = WEAK', 'ds_triggers = off',
            'ds_haptics = off', 'ds_lightbar = red', 'ds_trigger_rumble = wall'
        ))
        $options = Read-TestOptions $optsIni
        Set-ControllerAndMfgEnvironment $options.Values $options.Explicit
        Assert-Equal '8' $env:LARP_HAPTICS_GAIN_DB
        Assert-Equal 'weak' $env:LARP_DS_TRIGGER_STRENGTH
        Assert-Equal '0' $env:LARP_DS_TRIGGERS
        Assert-Equal '0' $env:LARP_DS_HAPTICS
        Assert-Equal 'red' $env:LARP_DS_LIGHTBAR
        Assert-Equal 'wall' $env:LARP_DS_TRIGGER_RUMBLE
    }

    Test-Case 'MFG on and explicit off set the child environment' {
        foreach ($setting in @(@('on', '1'), @('off', '0'))) {
            [IO.File]::WriteAllText($optsIni, ('mfg_unlocker = ' + $setting[0]))
            $options = Read-TestOptions $optsIni
            Set-ControllerAndMfgEnvironment $options.Values $options.Explicit
            Assert-Equal $setting[1] $env:LARP_MFG_UNLOCKER
        }
        $env:LARP_MFG_UNLOCKER = '1'
        $options = Read-TestOptions $bundled
        Set-ControllerAndMfgEnvironment $options.Values $options.Explicit
        Assert-Equal '1' $env:LARP_MFG_UNLOCKER
    }

    Test-Case 'env.ini has final precedence over launcher choices' {
        [IO.File]::WriteAllLines($envIni, @('LARP_HAPTICS_GAIN_DB = 12', 'LARP_DS_TRIGGER_STRENGTH =', 'LARP_MFG_UNLOCKER = 0'))
        Set-EnvIni $envIni
        Assert-Equal '12' $env:LARP_HAPTICS_GAIN_DB
        Assert-Equal $null $env:LARP_DS_TRIGGER_STRENGTH
        Assert-Equal '0' $env:LARP_MFG_UNLOCKER
    }

    Test-Case 'depth of field defaults to on and only off skips the two pipelines' {
        $applyDof = Get-TestStatement $launch '^if \(\$opt\[''depth_of_field''\]'
        foreach ($line in @('', 'depth_of_field = on', 'depth_of_field = off')) {
            [IO.File]::WriteAllText($optsIni, $line)
            $opt = (Read-TestOptions $optsIni).Values
            . $applyDof
            if ($line -like '*off') {
                Assert-Equal '456f02b52910aabc,03c01507703d7449' $env:LARP_SKIP_PIPELINES
            } else {
                Assert-Equal 'on' $opt.depth_of_field
                Assert-Equal $null $env:LARP_SKIP_PIPELINES
            }
        }
        Assert-Equal $true ($launch.Extent.Text.IndexOf($applyDof.ToString()) -lt $launch.Extent.Text.IndexOf('Set-EnvIni (Join-Path'))
        [IO.File]::WriteAllText($envIni, 'LARP_SKIP_PIPELINES = 0123456789abcdef')
        Set-EnvIni $envIni
        Assert-Equal '0123456789abcdef' $env:LARP_SKIP_PIPELINES
        [IO.File]::WriteAllText($envIni, 'LARP_SKIP_PIPELINES =')
        Set-EnvIni $envIni
        Assert-Equal $null $env:LARP_SKIP_PIPELINES
    }

    Test-Case 'only depth of field moves out of the hidden Game controls' {
        $text = $launcher.Extent.Text
        $game = $text.IndexOf("New-Page 'Game'")
        $start = $text.IndexOf('Start-Group', $game)
        $stop = $text.IndexOf('Set-GroupVisible (Stop-Group) $false', $start)
        $reset = $text.IndexOf('$script:y = $script:deadY', $stop)
        $effects = $text.IndexOf("Add-Heading 'Effects'", $reset)
        $rt = $text.IndexOf("Add-Heading 'Ray tracing'", $game)
        Assert-Equal $true ($effects -gt $reset -and $effects -lt $rt)
        $hidden = @('lumasharpen','vibrance','aim_vignette','lens_flare','letterbox','dark_edges','screen_overlay')
        foreach ($key in $hidden + @('depth_of_field', 'vignette')) {
            $choice = "Add-Choice '$key'"
            $at = $text.IndexOf($choice)
            Assert-Equal $at $text.LastIndexOf($choice)
            if ($key -in 'depth_of_field', 'vignette') {
                Assert-Equal $true ($at -gt $effects -and $at -lt $rt)
                if ($key -eq 'vignette') {
                    Assert-Equal $true ($at -gt $text.IndexOf("Add-Choice 'depth_of_field'"))
                } else {
                    Assert-Equal $true ($text.Substring($at, $rt - $at).Contains("'on' 'Off skips"))
                }
            } else {
                Assert-Equal $true ($at -gt $start -and $at -lt $stop)
            }
        }
    }

    Test-Case 'screen vignette defaults on and exports both overrides only when off' {
        $apply = Get-TestStatement $launch '(?s)^if \(\$opt\[.vignette.\]'
        try {
            foreach ($line in @('', 'vignette = on', 'vignette = off')) {
                [IO.File]::WriteAllText($optsIni, $line)
                $opt = (Read-TestOptions $optsIni).Values
                . $apply
                $expected = if ($line -eq 'vignette = off') { '0' } else { $null }
                Assert-Equal $expected $env:LARP_VIGNETTE
                Assert-Equal $expected $env:LARP_HDR_VIGNETTE
            }
            $env:LARP_HDR_VIGNETTE = '0.25'
            . $apply
            Assert-Equal '0.25' $env:LARP_HDR_VIGNETTE
        } finally {
            Remove-Item Env:LARP_VIGNETTE, Env:LARP_HDR_VIGNETTE -ErrorAction SilentlyContinue
        }
    }

    Test-Case 'launcher keeps the UTF-8 BOM' {
        $bytes = [IO.File]::ReadAllBytes((Join-Path $Bin 'launcher.ps1'))
        Assert-Equal 'EF-BB-BF' ([BitConverter]::ToString($bytes, 0, 3))
        $strictUtf8 = [Text.UTF8Encoding]::new($true, $true)
        $null = $strictUtf8.GetString($bytes)
    }

    Test-Case 'RTX 40 wizard accepts the built-in MFG unlock without a proxy' {
        Assert-Equal $true (Test-MfgUnlockerAvailable 'NVIDIA GeForce RTX 4070 SUPER' $temp)
        Assert-Equal $false (Test-MfgUnlockerAvailable 'NVIDIA GeForce RTX 3080' $temp)
        $mfg = Join-Path $temp 'mfg'
        $null = New-Item -ItemType Directory -Path $mfg
        $null = New-Item -ItemType File -Path (Join-Path $mfg 'MFGUnlocker.dll')
        Assert-Equal $true (Test-MfgUnlockerAvailable 'NVIDIA GeForce RTX 3080' $temp)
        Assert-Equal $false (Test-MfgUnlockerAvailable 'NVIDIA GeForce RTX 5090' $temp)
    }

    Test-Case 'controller UI exposes trigger strength and omits unavailable speaker controls' {
        $choices = $launcher.FindAll({
            param($node)
            $node -is [CommandAst] -and $node.GetCommandName() -eq 'Add-Choice'
        }, $true) | ForEach-Object { $_.CommandElements[1].Value }
        Assert-Equal $true ($choices -contains 'ds_trigger_strength')
        foreach ($name in @('ds_speaker', 'ds_speaker_gain', 'ds_police_radio')) {
            Assert-Equal $false ($choices -contains $name)
        }
    }

    Test-Case 'every $dsLabels key has a matching Add-Choice control and no dead mod calls remain' {
        $choices = $launcher.FindAll({
            param($node)
            $node -is [CommandAst] -and $node.GetCommandName() -eq 'Add-Choice'
        }, $true) | ForEach-Object { $_.CommandElements[1].Value }
        $dsHash = $launcher.Find({
            param($node)
            $node -is [AssignmentStatementAst] -and $node.Left -is [VariableExpressionAst] -and $node.Left.VariablePath.UserPath -eq 'dsLabels'
        }, $true)
        Assert-Equal $true ($null -ne $dsHash)
        $dsKeys = [regex]::Matches($dsHash.Extent.Text, '(?m)^\s*([a-z0-9_]+)\s*=') | ForEach-Object { $_.Groups[1].Value }
        Assert-Equal $true ($dsKeys.Count -gt 0)
        foreach ($k in $dsKeys) {
            Assert-Equal $true ($choices -contains $k)
        }
        foreach ($dead in @('Sync-BbcBoxes', 'New-BuiltinModCard', 'New-ModCard', 'Get-ViseMods')) {
            Assert-Equal $false ($launcher.Extent.Text.Contains($dead))
        }
    }

    Test-Case 'Default and XSX disable extra sharpening, Experimental RT, and live rt_ultra overrides' {
        . (Get-TestFunction $launch 'Read-PresetSnapshot')
        foreach ($profile in @('Default', 'XSX')) {
            $preset = Read-PresetSnapshot (Join-Path $LauncherRoot "bin/presets/launcher/$profile.ini")
            Assert-Equal $true ($preset.Lines -ccontains 'upscaler_sharpening = off')
            Assert-Equal $true ($preset.Lines -ccontains 'launcher.rt_experimental = off')
            Assert-Equal $true ($preset.Lines -ccontains 'launcher.rt_ultra = off')
            Assert-Equal $true ($preset.Lines -ccontains 'launcher.dlss_preset = k')
            Assert-Equal $true ($preset.Lines -ccontains 'upscaler_mode = quality')
        }
        $seriesS = Read-PresetSnapshot (Join-Path $LauncherRoot 'bin/presets/launcher/Series S.ini')
        Assert-Equal $true ($seriesS.Lines -ccontains 'launcher.rt_ultra = off')
        Assert-Equal $true ($seriesS.Lines -ccontains 'launcher.rt_experimental = off')
        Assert-Equal $true ($seriesS.Lines -ccontains 'launcher.dlss_preset = k')
        Assert-Equal $true ($seriesS.Lines -ccontains 'upscaler_mode = balanced')
        $highEnd = Read-PresetSnapshot (Join-Path $LauncherRoot 'bin/presets/launcher/High End PC.ini')
        foreach ($expected in @(
            'launcher.rt_ultra = off',
            'launcher.rt_experimental = off',
            'launcher.rr_rt_blend = off',
            'sync_interval = 2',
            'rr_preset = default',
            'world_height_shadow_quality = default',
            'taa = default',
            'gamma = default'
        )) {
            Assert-Equal $true ($highEnd.Lines -ccontains $expected)
        }
        $ps5Pro = Read-PresetSnapshot (Join-Path $LauncherRoot 'bin/presets/launcher/PS5 Pro.ini')
        foreach ($expected in @(
            'launcher._console = x',
            'launcher.resolution = 2560x1440',
            'launcher.streamline = on',
            'launcher.dlss_preset = k',
            'launcher.rt_ultra = off',
            'launcher.rt_experimental = off',
            'launcher.rr_rt_blend = off',
            'launcher.weather_fix = on',
            'launcher.hair_tile_shadows = on',
            'launcher.aniso_16 = on',
            'resolution = 2560x1440',
            'frame_rate = 60',
            'desired_fps = 30',
            'sync_interval = default',
            'upscaler = dlss-rr',
            'upscaler_mode = quality',
            'rr_mode = balanced',
            'rr_preset = default',
            'bvh_quality = ultra',
            'global_illumination_quality = high',
            'reflection_quality = high',
            'directional_shadow_quality = medium',
            'shadow_soft_shadows = low',
            'rt_directional_shadows = low',
            'vrs_enabled = off',
            'async_compute_enabled = off',
            'taa = default',
            'gamma = default',
            'world_height_shadow_quality = default'
        )) {
            Assert-Equal $true ($ps5Pro.Lines -ccontains $expected)
        }
        $ps5Cmd = [IO.File]::ReadAllText((Join-Path $LauncherRoot 'ps5-pro.cmd'))
        Assert-Equal $true ($ps5Cmd.Contains('-Profile "PS5 Pro"'))
        $defaults = Read-TestOptions $optsIni
        Assert-Equal 'off' $defaults.Values['rt_ultra']
        Assert-Equal 'off' $defaults.Values['rt_experimental']
        $packaged = Read-TestOptions $bundled
        Assert-Equal 'off' $packaged.Values['rt_ultra']
        Assert-Equal 'off' $packaged.Values['rt_experimental']
        Assert-Equal 'k' $packaged.Values['dlss_preset']
    }

    Test-Case 'Skodar backend remains selectable separately from the Streamline toggle' {
        $frameGenerator = (Get-TestStatement $launcher "^Add-MakerPick 'frame_generator'.*'skodar'").ToString()
        $streamlineRow = (Get-TestStatement $launcher "^Add-Choice 'streamline'").ToString()
        Assert-Equal $true ($frameGenerator -cmatch "'skodar'")
        Assert-Equal $true ($streamlineRow -cmatch "'on'" -and $streamlineRow -cmatch "'off'")
        . (Get-TestFunction $launcher 'Update-StreamlineRow')
        $choices = [ordered]@{ streamline = @{ Enabled = $true } }
        $gameChoices = [ordered]@{ frame_generator = $null }
        function Get-GameChoice($Name) { $generator }
        $generator = 'skodar'
        Update-StreamlineRow
        Assert-Equal $false $choices.streamline.Enabled
        $generator = 'dlss'
        Update-StreamlineRow
        Assert-Equal $true $choices.streamline.Enabled
    }

    Test-Case 'launcher leaves CPU compatibility to the executable and handles 0x4E4F4350 and Zen 5 SIGILL backstop' {
        Assert-Equal $false ($launch.Extent.Text.Contains('Test-Znver5BuildCompatibility'))
        Assert-Equal $false ($launch.Extent.Text.Contains('LARP_SKIP_CPU_CHECK'))
        $cpuExit = Get-TestStatement $launch 'if \(\$p\.ExitCode -eq 0x4E4F4350'
        $exe = 'C:\larp\bin\larp-znver5.exe'
        $p = @{ ExitCode = 0 }
        Assert-Equal 0 (@(& $cpuExit 6>&1).Count)
        $p.ExitCode = 0x4E4F4350
        $message = (& $cpuExit 6>&1 | Out-String -Width 4096)
        Assert-Equal $true ($message.Contains('x86-64-v3') -and $message.Contains('bin\larp.exe'))
        $p.ExitCode = -1073741795
        $sigillMsg = (& $cpuExit 6>&1 | Out-String -Width 4096)
        Assert-Equal $true ($sigillMsg.Contains('larp-znver5.exe') -and $sigillMsg.Contains('LARP_CPU_VARIANT') -and $sigillMsg.Contains('bin\larp.exe') -and $sigillMsg.Contains('If this happened after launch') -and $sigillMsg.Contains('crashes.log'))
        $exe = 'C:\larp\bin\larp.exe'
        $p.ExitCode = 0x4E4F4350
        $v3Msg = (& $cpuExit 6>&1 | Out-String -Width 4096)
        Assert-Equal $true ($v3Msg.Contains('AVX2') -and -not $v3Msg.Contains('bin\larp.exe'))
        $p.ExitCode = -1073741795
        $v3SigillMsg = (& $cpuExit 6>&1 | Out-String -Width 4096)
        Assert-Equal $true ($v3SigillMsg.Contains('0xC000001D') -and $v3SigillMsg.Contains('in larp.exe:') -and $v3SigillMsg.Contains('AVX2') -and $v3SigillMsg.Contains('illegal-instruction trap') -and $v3SigillMsg.Contains('logs\play.log') -and $v3SigillMsg.Contains('crashes.log'))
        $exe = 'C:\larp\bin\larp-diag.exe'
        $diagSigillMsg = (& $cpuExit 6>&1 | Out-String -Width 4096)
        Assert-Equal $true ($diagSigillMsg.Contains('in larp-diag.exe:'))
        $exit = Get-TestStatement $launch '^exit \$p\.ExitCode$'
        Assert-Equal 'exit $p.ExitCode' $exit.ToString()
    }

    Test-Case 'launcher scripts carry a UTF-8 BOM' {
        foreach ($name in 'launcher.ps1', 'launch.ps1', 'gamesettings.ps1', 'setup.ps1') {
            $bytes = [IO.File]::ReadAllBytes((Join-Path $Bin $name))
            Assert-Equal 'EF-BB-BF' ([BitConverter]::ToString($bytes, 0, 3))
        }
    }

    Test-Case 'an upgrade backs up player files and keeps the live versions' {
        . (Get-TestFunction $launcher 'Backup-UpdatedSettings')
        . (Get-TestFunction $launcher 'Merge-NewBindings')
        $root = Join-Path $temp 'upgrade'
        $sourceBin = $Bin
        $Bin = Join-Path $root 'bin'
        New-Item -ItemType Directory -Force $Bin | Out-Null
        Copy-Item (Join-Path $sourceBin 'presets') $Bin -Recurse
        [IO.File]::WriteAllText((Join-Path $Bin 'version.json'), '{"version":"v0.5.0-experimental"}')
        $lastBuildFile = Join-Path $root 'last-build.txt'
        [IO.File]::WriteAllText($lastBuildFile, 'v0.4.1')
        $guideDone = Join-Path $root 'guide.done'
        $ini = Join-Path $root 'options.ini'; $envFile = Join-Path $root 'env.ini'
        $state = Join-Path $root 'launcher.ini'; $bindFile = Join-Path $root 'bindings.ini'
        $gameIni = Get-GameSettingsPath $root
        New-Item -ItemType Directory -Force (Split-Path -Parent $gameIni) | Out-Null
        $live = @($ini, $envFile, $state, $gameIni, (Join-Path $root 'mods.ini'), (Join-Path $root 'hdr-calibration.ini'))
        foreach ($file in $live) { [IO.File]::WriteAllText($file, "user value for $([IO.Path]::GetFileName($file))") }
        Backup-UpdatedSettings
        Backup-UpdatedSettings
        Assert-Equal 'v0.5.0-experimental' (Get-Content -LiteralPath $lastBuildFile)
        $backups = @(Get-ChildItem -Directory (Join-Path $root 'settings-backup'))
        Assert-Equal 1 $backups.Count
        foreach ($file in $live) {
            $name = [IO.Path]::GetFileName($file)
            $backupName = if ($file -eq $gameIni) { 'game-settings.ini' } else { $name }
            Assert-Equal "user value for $name" ([IO.File]::ReadAllText($file))
            Assert-Equal "user value for $name" ([IO.File]::ReadAllText((Join-Path $backups[0].FullName $backupName)))
        }
        Assert-Equal $false ($launcher.Extent.Text.Contains('Invoke-UpdateReset'))
        Assert-Equal $true ($launcher.Extent.Text.Contains("Set-GameChoice 'frame_rate' '60'"))
        Assert-Equal $true ($launcher.Extent.Text.Contains("Set-GameChoice 'desired_fps' '30'"))
    }

    Test-Case 'shortcut profiles apply to the template once per profile and hash' {
        $gameIni = Join-Path $temp 'profile-settings.ini'
        Copy-Item -LiteralPath (Get-GameSettingsTemplate) -Destination $gameIni
        [IO.File]::AppendAllLines($gameIni, [string[]]@('; my note', 'resolution = 1920x1080', 'borderless = off'))
        $settings = [ordered]@{ resolution = '3840x2160'; borderless = 'on'; upscaler = 'dlss-rr'; upscaler_mode = 'quality' }
        Apply-ProfileGameSettings $gameIni $settings 'High End PC hash1'
        $readValues = { (Read-GameSettingsFile $gameIni) | Where-Object Key -in $settings.Keys | Select-Object -Last 4 }
        $actual = & $readValues
        Assert-Equal 'dlss-rr' ($actual | Where-Object Key -eq 'upscaler').Value
        Assert-Equal '1920x1080' ($actual | Where-Object Key -eq 'resolution').Value
        Assert-Equal 'off' ($actual | Where-Object Key -eq 'borderless').Value
        Write-GameSettings $gameIni ([ordered]@{ upscaler_mode = 'balanced'; frame_rate = '240' })
        $edited = [IO.File]::ReadAllText($gameIni)
        Apply-ProfileGameSettings $gameIni $settings 'High End PC hash1'
        Assert-Equal $edited ([IO.File]::ReadAllText($gameIni))
        Apply-ProfileGameSettings $gameIni $settings 'High End PC hash2'
        Assert-Equal 'quality' ((& $readValues) | Where-Object Key -eq 'upscaler_mode').Value
        $settings['upscaler'] = 'dlss'
        Apply-ProfileGameSettings $gameIni $settings 'XSX hash3'
        Assert-Equal 'dlss' ((& $readValues) | Where-Object Key -eq 'upscaler').Value
        Assert-Equal 'XSX hash3' (Get-ProfileMarker $gameIni)
        Assert-Equal $true ([IO.File]::ReadAllLines($gameIni) -ccontains '; my note')
        $profile = Get-TestStatement $launch '^if \(\$Profile\)'
        Assert-Equal $true ($profile.ToString().Contains('Apply-ProfileGameSettings $gameIniPath $profGame'))
    }

    Test-Case 'a plain launch seeds missing keys and preserves explicit defaults' {
        $gameIniPath = Join-Path $temp 'plain-launch.ini'
        [IO.File]::WriteAllLines($gameIniPath, @('[picture]', 'borderless = off'))
        $tool = $false
        $Profile = ''
        $plainLaunch = Get-TestStatement $launch '^if \(-not \$tool -and -not \$Profile\)'
        . $plainLaunch
        $actual = [IO.File]::ReadAllLines($gameIniPath)
        foreach ($line in 'frame_rate = 60', 'desired_fps = 30', 'upscaler_mode = balanced', 'borderless = off') {
            Assert-Equal $true ($actual -ccontains $line)
        }
        [IO.File]::WriteAllLines($gameIniPath, @('[picture]', 'frame_rate = default # comment', 'desired_fps = default', 'upscaler_mode = default'))
        $explicitDefaults = [IO.File]::ReadAllText($gameIniPath)
        . $plainLaunch
        Assert-Equal $explicitDefaults ([IO.File]::ReadAllText($gameIniPath))
        Write-GameSettings $gameIniPath ([ordered]@{ frame_rate = 'unlimited'; desired_fps = '60'; upscaler_mode = 'native' })
        $changed = [IO.File]::ReadAllText($gameIniPath)
        . $plainLaunch
        Assert-Equal $changed ([IO.File]::ReadAllText($gameIniPath))
    }

    Test-Case 'bundled presets cap the game at 60 and High End PC + PS5 Pro keep sun shadows and VRS safe' {
        foreach ($name in 'High End PC', 'PS5 Pro', 'XSX', 'Series S', 'Default') {
            $rows = [IO.File]::ReadAllLines((Join-Path (Join-Path $Bin 'presets/launcher') "$name.ini"))
            Assert-Equal $true ($rows -ccontains 'frame_rate = 60')
            Assert-Equal $true ($rows -ccontains 'desired_fps = 30')
            if ($name -in @('High End PC', 'PS5 Pro')) {
                Assert-Equal $true ($rows -ccontains 'directional_shadow_quality = medium')
                Assert-Equal $true ($rows -ccontains 'vrs_enabled = off')
                Assert-Equal $true ($rows -ccontains 'async_compute_enabled = off')
            }
        }
    }

    Test-Case 'shader heap elevation follows the selected executable' {
        . (Get-TestFunction $setup 'Set-ShaderHeap')
        function Test-Nvidia { $true }
        function Get-WantedShaderHeapMb { 2048 }
        function Get-ShaderHeapMb([string]$ExePath) { 0 }
        function Start-Process($FilePath, $ArgumentList, $Verb, [switch]$Wait, [switch]$PassThru) {
            $script:shaderHeapArgs = $ArgumentList -join ' '
            @{ ExitCode = 0 }
        }
        $SetupBin = Join-Path $temp 'heap-bin'
        New-Item -ItemType Directory -Force $SetupBin | Out-Null
        New-Item -ItemType File (Join-Path $SetupBin 'larp-znver5.exe') | Out-Null
        [void](Set-ShaderHeap -Yes -ExePath (Join-Path $SetupBin 'larp.exe'))
        Assert-Equal 'nv-profile --mb 2048' $script:shaderHeapArgs
        [void](Set-ShaderHeap -Yes -ExePath (Join-Path $SetupBin 'larp-znver5.exe'))
        Assert-Equal 'nv-profile --mb 2048 --exe larp-znver5.exe' $script:shaderHeapArgs
    }

    Test-Case 'shader heap query keeps string[] for larp.exe and variants, and UI passes active ExePath (#42)' {
        . (Get-TestFunction $setup 'Get-ShaderHeapQueryArgs')
        . (Get-TestFunction $setup 'Parse-ShaderHeapMb')
        . (Get-TestFunction $setup 'Get-ActiveLarpExe')

        # Single-element larp.exe query MUST remain [string[]] (never unwrapped to scalar [string] on PS 5.1).
        $argsDefault = Get-ShaderHeapQueryArgs ''
        Assert-Equal $true ($argsDefault -is [string[]])
        Assert-Equal 1 $argsDefault.Count
        Assert-Equal 'nv-profile' $argsDefault[0]

        $argsV3 = Get-ShaderHeapQueryArgs 'C:\larp\bin\larp.exe'
        Assert-Equal $true ($argsV3 -is [string[]])
        Assert-Equal 1 $argsV3.Count
        Assert-Equal 'nv-profile' $argsV3[0]

        $argsZ5 = Get-ShaderHeapQueryArgs 'C:\larp\bin\larp-znver5.exe'
        Assert-Equal $true ($argsZ5 -is [string[]])
        Assert-Equal 3 $argsZ5.Count
        Assert-Equal 'nv-profile --exe larp-znver5.exe' ($argsZ5 -join ' ')

        $argsAdl = Get-ShaderHeapQueryArgs 'C:\larp\bin\larp-alderlake.exe'
        Assert-Equal $true ($argsAdl -is [string[]])
        Assert-Equal 3 $argsAdl.Count
        Assert-Equal 'nv-profile --exe larp-alderlake.exe' ($argsAdl -join ' ')

        # Verify Get-ShaderHeapMb explicitly types [string[]]$nvArgs and matches both larp.exe and larp-znver5.exe output.
        Assert-Equal $true ($setup.Extent.Text.Contains('[string[]]$nvArgs = Get-ShaderHeapQueryArgs $ExePath'))
        Assert-Equal 2048 (Parse-ShaderHeapMb 'larp.exe: profile "Larp (shader heap)", shader heap 2048 MiB (0x80000000)' 'C:\larp\bin\larp.exe')
        Assert-Equal 2048 (Parse-ShaderHeapMb 'larp-znver5.exe: profile "Larp (shader heap)", shader heap 2048 MiB (0x80000000)' 'C:\larp\bin\larp-znver5.exe')
        Assert-Equal 0 (Parse-ShaderHeapMb 'larp.exe: profile "Larp (shader heap)", shader heap 2048 MiB (0x80000000)' 'C:\larp\bin\larp-znver5.exe')

        # Verify Get-ActiveLarpExe matches CPU variant and env.ini overrides cleanly.
        $activeRoot = Join-Path $temp 'active-exe-test'
        $activeBin = Join-Path $activeRoot 'bin'
        New-Item -ItemType Directory -Force $activeBin | Out-Null
        New-Item -ItemType File (Join-Path $activeBin 'larp.exe') | Out-Null
        New-Item -ItemType File (Join-Path $activeBin 'larp-znver5.exe') | Out-Null
        New-Item -ItemType File (Join-Path $activeBin 'larp-alderlake.exe') | Out-Null
        Assert-Equal (Join-Path $activeBin 'larp-znver5.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -IsZen5Override $true -IsAlderLakeOverride $false)
        Assert-Equal (Join-Path $activeBin 'larp-alderlake.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -IsZen5Override $false -IsAlderLakeOverride $true)
        Assert-Equal (Join-Path $activeBin 'larp.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -IsZen5Override $false -IsAlderLakeOverride $false)
        . (Get-TestFunction $setup 'Parse-CpuVariantOutput')
        Assert-Equal (Join-Path $activeBin 'larp-znver5.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -DetectedVariantOverride 'znver5')
        Assert-Equal (Join-Path $activeBin 'larp-alderlake.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -DetectedVariantOverride 'alderlake')
        Assert-Equal (Join-Path $activeBin 'larp.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -DetectedVariantOverride 'x86-64-v3')
        Assert-Equal (Join-Path $activeBin 'larp.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -DetectedVariantOverride 'bogus')
        [IO.File]::WriteAllText((Join-Path $activeRoot 'env.ini'), 'LARP_CPU_VARIANT = x86-64-v3')
        Assert-Equal (Join-Path $activeBin 'larp.exe') (Get-ActiveLarpExe -BinDir $activeBin -RootDir $activeRoot -IsZen5Override $true -IsAlderLakeOverride $false)

        # Verify launcher.ps1 never queries or sets shader heap without passing -ExePath.
        Assert-Equal $false ([regex]::IsMatch($launcher.Extent.Text, 'Get-ShaderHeapMb(?!\s+-ExePath)'))
        Assert-Equal $false ([regex]::IsMatch($launcher.Extent.Text, 'Set-ShaderHeap\s+-Yes(?!\s+-ExePath)'))
    }

    Test-Case 'monitor resolution is passed to the child without writing settings' {
        $gameIniPath = Join-Path $temp 'monitor-settings.ini'
        [IO.File]::WriteAllText($gameIniPath, 'resolution = 1920x1080')
        $resolution = '3840x2160'
        . (Get-TestStatement $launch '^if \(\$resolution -ne ''default''\)')
        Assert-Equal '3840x2160' $env:LARP_RESOLUTION
        Assert-Equal 'resolution = 1920x1080' ([IO.File]::ReadAllText($gameIniPath))
    }

    Test-Case 'borderless from legacy options or the launcher reaches the child' {
        $gameIniPath = Join-Path $temp 'display-settings.ini'
        [IO.File]::WriteAllLines($gameIniPath, @('[picture]', 'borderless = default', 'frame_rate = 120'))
        [IO.File]::WriteAllLines($optsIni, @('borderless = off', 'borderless = borderless # keep this note', 'frame_rate = 60'))
        Assert-Equal 3 @(Move-OptionsToGame $optsIni $gameIniPath).Count
        Assert-Equal 0 @(Move-OptionsToGame $optsIni $gameIniPath).Count
        $opt = (Read-TestOptions $optsIni).Values
        . (Get-TestStatement $launch '^\$displayMode =')
        . (Get-TestStatement $launch '^if \(\$displayMode\)')
        Assert-Equal 'borderless' $env:LARP_DISPLAY_MODE
        Assert-Equal $true (([IO.File]::ReadAllLines($gameIniPath)) -ccontains 'frame_rate = 120')
        Assert-Equal $true (([IO.File]::ReadAllLines($optsIni)) -ccontains 'borderless = menu # keep this note')
        Write-GameSettings $gameIniPath ([ordered]@{ borderless = 'off' })
        Assert-Equal 'windowed' (Get-LaunchDisplayMode $gameIniPath $opt)
        Assert-Equal 'borderless' (Get-LaunchDisplayMode (Join-Path $temp 'absent-settings.ini') @{ display_mode = 'borderless' })
    }

    Test-Case 'Streamline discovery looks for the packaged runtime and checks the FG plugins' {
        . (Get-TestFunction $setup 'Test-Streamline')
        $SetupBin = Join-Path $temp 'runtime'
        $runtime = Join-Path $SetupBin 'streamline'
        New-Item -ItemType Directory -Force $runtime | Out-Null
        foreach ($file in 'sl.interposer.dll', 'sl.common.dll', 'sl.dlss_g.dll', 'sl.reflex.dll', 'sl.pcl.dll') {
            [IO.File]::WriteAllText((Join-Path $runtime $file), '')
        }
        Assert-Equal $true (Test-Streamline)
        Remove-Item -LiteralPath (Join-Path $runtime 'sl.dlss_g.dll')
        Assert-Equal $false (Test-Streamline)
    }

    Test-Case 'frame warp defaults off and selects native multi frame generation only when enabled' {
        $resolve = Get-TestStatement $launch '^\$warp ='
        $apply = Get-TestStatement $launch '^if \(\$warp -ne'
        $route = Get-TestStatement $launch '^if \(\$env:LARP_FRAME_WARP -in'
        $xess = $false
        $gameFg = 'dlss'
        foreach ($value in 'off', 'on') {
            [IO.File]::WriteAllText($optsIni, "frame_warp = $value")
            $options = Read-TestOptions $optsIni
            $opt = $options.Values; $fromIni = $options.Explicit
            . $resolve; . $apply; . $route
            if ($value -eq 'on') {
                Assert-Equal 'on' $env:LARP_FRAME_WARP
                Assert-Equal 'native' $env:LARP_FRAME_WARP_BACKEND
                Assert-Equal 'native' $env:LARP_FG_BACKEND
            } else {
                Assert-Equal $null $env:LARP_FRAME_WARP
                Assert-Equal 'streamline' $env:LARP_FG_BACKEND
            }
        }
        Remove-Item Env:LARP_FRAME_WARP, Env:LARP_FG_BACKEND
        $gameFg = 'skodar'
        . $route
        Assert-Equal $null $env:LARP_FG_BACKEND
        Assert-Equal 'off' (Read-TestOptions $bundled).Values.frame_warp
        Assert-Equal $true ($launcher.Extent.Text.Contains("Add-Choice 'frame_warp' 'Reflex 2 Frame Warp (experimental)' `$onOff 'off' 'VERY EXPERIMENTAL."))
    }

    Test-Case 'frame warp switches a Skodar frame generator to DLSS and leaves every other generator alone' {
        . (Get-TestFunction $launch 'Resolve-FrameWarpGenerator')
        foreach ($warp in 'on', 'native', 'ngx', '1', 'true', ' ON ') {
            Assert-Equal 'dlss' (Resolve-FrameWarpGenerator $warp 'skodar')
            Assert-Equal 'dlss' (Resolve-FrameWarpGenerator $warp ' Skodar ')
            foreach ($gen in 'dlss', 'fsr', 'mvfg', 'ditto', 'default', '') {
                Assert-Equal '' (Resolve-FrameWarpGenerator $warp $gen)
            }
        }
        foreach ($warp in 'off', '0', '', $null) {
            Assert-Equal '' (Resolve-FrameWarpGenerator $warp 'skodar')
        }

        $pick = Get-TestStatement $launch '^\$activeFrameGenerator ='
        $resolveWarp = Get-TestStatement $launch '^\$warpFrameGenerator ='
        $applyWarp = Get-TestStatement $launch '^if \(\$warpFrameGenerator\)'
        Remove-Item Env:LARP_FRAME_GENERATOR -ErrorAction SilentlyContinue
        $env:LARP_FRAME_WARP = 'on'
        $gameFg = 'skodar'
        . $pick; . $resolveWarp; . $applyWarp 6>$null
        Assert-Equal 'dlss' $env:LARP_FRAME_GENERATOR

        $env:LARP_FRAME_GENERATOR = 'skodar'
        $gameFg = 'fsr'
        . $pick; . $resolveWarp; . $applyWarp 6>$null
        Assert-Equal 'dlss' $env:LARP_FRAME_GENERATOR

        $env:LARP_FRAME_GENERATOR = 'mvfg'
        $gameFg = 'skodar'
        . $pick; . $resolveWarp; . $applyWarp 6>$null
        Assert-Equal 'mvfg' $env:LARP_FRAME_GENERATOR

        Remove-Item Env:LARP_FRAME_GENERATOR, Env:LARP_FRAME_WARP -ErrorAction SilentlyContinue
        $gameFg = 'skodar'
        . $pick; . $resolveWarp; . $applyWarp 6>$null
        Assert-Equal $null $env:LARP_FRAME_GENERATOR

        $guardCall = Get-TestStatement $launch '^if \(-not \$env:LARP_FRAME_GENERATOR\)'
        Assert-Equal $true ($guardCall.ToString().Contains("([string]`$env:LARP_FRAME_GENERATOR) ([string]`$opt['mfg_unlocker'])"))
        $text = $launch.Extent.Text
        Assert-Equal $true ($text.IndexOf('$guardedFg = Resolve-FrameGeneratorGuard') -lt $text.IndexOf('$warpFrameGenerator = Resolve-FrameWarpGenerator'))
        Assert-Equal $true ($text.IndexOf('$gameFg = if ($fgRow)') -lt $text.IndexOf('$activeFrameGenerator ='))
    }

    Test-Case 'runtime switches use the shipping defaults and allow shell and env.ini overrides' {
        . (Get-TestStatement $launch '^\$runtimeDefaults =')
        Assert-Equal $runtimeKeys.Count $runtimeDefaults.Count
        $reset = Get-TestStatement $launch '^Get-ChildItem env:LARP_\*'
        $apply = Get-TestStatement $launch '^foreach \(\$key in \$runtimeDefaults\.Keys\)'
        # Limit the reset to the variables saved by this test.
        function Get-ChildItem { $runtimeKeys | ForEach-Object { Get-Item "env:$_" } }
        . $apply
        Assert-Equal 'auto' $env:LARP_DISCARD_ZERO
        $env:LARP_DISCARD_ZERO = 'off'
        foreach ($name in $runtimeOn) {
            Assert-Equal '1' ([Environment]::GetEnvironmentVariable($name))
            [Environment]::SetEnvironmentVariable($name, '0')
        }
        foreach ($name in $runtimeOff) {
            Assert-Equal '0' ([Environment]::GetEnvironmentVariable($name))
            [Environment]::SetEnvironmentVariable($name, '1')
        }
        . $reset
        . $apply
        Assert-Equal 'off' $env:LARP_DISCARD_ZERO
        foreach ($name in $runtimeOn) { Assert-Equal '0' ([Environment]::GetEnvironmentVariable($name)) }
        foreach ($name in $runtimeOff) { Assert-Equal '1' ([Environment]::GetEnvironmentVariable($name)) }
        [IO.File]::WriteAllLines($envIni, @('LARP_W4_STAGE_ELIDE = 1', 'LARP_DISCARD_ZERO = pooled'))
        Set-EnvIni $envIni
        Assert-Equal '1' $env:LARP_W4_STAGE_ELIDE
        Assert-Equal 'pooled' $env:LARP_DISCARD_ZERO
    }

    Test-Case 'AMD adapters default LARP_RT_OWN_COMPACTION to 0 while keeping NVIDIA on 1 and respecting env.ini' {
        . (Get-TestFunction $launch 'Test-AmdAdapter')
        . (Get-TestFunction $launch 'Apply-AdapterRuntimeDefaults')
        Assert-Equal $true (Test-AmdAdapter 'AMD Radeon RX 9070 XT' 'PCI\VEN_1002&DEV_7550')
        Assert-Equal $true (Test-AmdAdapter 'Radeon RX 7900 XT' '')
        Assert-Equal $true (Test-AmdAdapter 'Display Adapter' 'pci\ven_1002&dev_744c')
        Assert-Equal $false (Test-AmdAdapter 'NVIDIA GeForce RTX 5090' 'PCI\VEN_10DE&DEV_2B85')
        Assert-Equal $false (Test-AmdAdapter 'Intel(R) Arc(TM) B580 Graphics' 'PCI\VEN_8086&DEV_E20B')
        Assert-Equal $false (Test-AmdAdapter '' '')

        $apply = Get-TestStatement $launch '^foreach \(\$key in \$runtimeDefaults\.Keys\)'
        foreach ($case in @(
            @{ Name = 'AMD Radeon RX 9070 XT'; DeviceId = 'PCI\VEN_1002&DEV_7550'; Expected = '0' },
            @{ Name = 'NVIDIA GeForce RTX 5090'; DeviceId = 'PCI\VEN_10DE&DEV_2B85'; Expected = '1' },
            @{ Name = ''; DeviceId = ''; Expected = '1' }
        )) {
            . (Get-TestStatement $launch '^\$runtimeDefaults =')
            [Environment]::SetEnvironmentVariable('LARP_RT_OWN_COMPACTION', $null)
            Apply-AdapterRuntimeDefaults $runtimeDefaults ([pscustomobject]@{ Name = $case.Name; DeviceId = $case.DeviceId })
            . $apply
            Assert-Equal $case.Expected $env:LARP_RT_OWN_COMPACTION
        }
        # Explicit env.ini override wins over the AMD default.
        [Environment]::SetEnvironmentVariable('LARP_RT_OWN_COMPACTION', $null)
        . (Get-TestStatement $launch '^\$runtimeDefaults =')
        Apply-AdapterRuntimeDefaults $runtimeDefaults ([pscustomobject]@{ Name = 'AMD Radeon RX 9070 XT'; DeviceId = 'PCI\VEN_1002&DEV_7550' })
        . $apply
        Assert-Equal '0' $env:LARP_RT_OWN_COMPACTION
        [IO.File]::WriteAllText($envIni, 'LARP_RT_OWN_COMPACTION = 1')
        Set-EnvIni $envIni
        Assert-Equal '1' $env:LARP_RT_OWN_COMPACTION
        Assert-Equal $true ($launch.Extent.Text.IndexOf('Apply-AdapterRuntimeDefaults $runtimeDefaults $primaryAdapter') -lt $launch.Extent.Text.IndexOf('Set-EnvIni (Join-Path'))

        # M1 multi-adapter check: Ryzen iGPU (512 MiB VEN_1002) + RTX 5090 (32 GiB VEN_10DE) picks RTX 5090 -> compaction stays 1.
        . (Get-TestFunction $launch 'Get-PrimaryRenderAdapter')
        $multiAdapterResult = & {
            $onLinux = $false
            $mockProps = @{
                'mock://0000' = [pscustomobject]@{ DriverDesc = 'AMD Radeon(TM) Graphics'; 'HardwareInformation.qwMemorySize' = [int64](512MB); MatchingDeviceId = 'pci\ven_1002&dev_164e' }
                'mock://0001' = [pscustomobject]@{ DriverDesc = 'NVIDIA GeForce RTX 5090'; 'HardwareInformation.qwMemorySize' = [int64](32GB); MatchingDeviceId = 'pci\ven_10de&dev_2b85' }
            }
            function Get-ChildItem($Path, $ErrorAction) {
                @([pscustomobject]@{ PSPath = 'mock://0000' }, [pscustomobject]@{ PSPath = 'mock://0001' })
            }
            function Get-ItemProperty($LiteralPath, $ErrorAction) { $mockProps[$LiteralPath] }
            Get-PrimaryRenderAdapter -1
        }
        Assert-Equal 'NVIDIA GeForce RTX 5090' $multiAdapterResult.Name
        Assert-Equal 'pci\ven_10de&dev_2b85' $multiAdapterResult.DeviceId
        Assert-Equal 32768 $multiAdapterResult.VramMb
        [Environment]::SetEnvironmentVariable('LARP_RT_OWN_COMPACTION', $null)
        . (Get-TestStatement $launch '^\$runtimeDefaults =')
        Apply-AdapterRuntimeDefaults $runtimeDefaults $multiAdapterResult
        . $apply
        Assert-Equal '1' $env:LARP_RT_OWN_COMPACTION
    }

    Test-Case 'updater and both save imports recognize Zen 5 and standard builds' {
        . (Get-TestFunction (Read-ScriptAst 'updater.ps1') 'Get-GameProcesses')
        $saves = Read-ScriptAst 'saves.ps1'
        function Get-CimInstance($ClassName, $Filter) {
            if ($ClassName -eq 'Win32_Process' -and $Filter.Contains("Name='$($process.Name)'")) { $process }
        }
        foreach ($exe in 'larp.exe', 'larp-znver5.exe', 'larp-alderlake.exe', 'larp-diag.exe', 'larp-bench.exe') {
            $process = [pscustomobject]@{ Name = $exe; CommandLine = "$exe run" }
            Assert-Equal $exe (Get-GameProcesses).Name
            foreach ($import in 'Import-LarpSaves', 'Import-LarpSaveSlots') {
                # Evaluate just the running-game check, before any save I/O.
                $fn = $saves.Find({ param($n) $n -is [FunctionDefinitionAst] -and $n.Name -eq $import }, $false)
                $guard = [scriptblock]::Create($fn.Body.EndBlock.Statements[0].Extent.Text)
                $process.CommandLine = "$exe run"
                $message = try { & $guard } catch { $_.Exception.Message }
                Assert-Equal 'the game is running: close it, then import' $message
                $process.CommandLine = "$exe hdr-view"
                & $guard
            }
        }
    }

    Test-Case 'all 12 packaged launcher scripts parse cleanly' {
        $scripts = @(Get-ChildItem (Join-Path $LauncherRoot 'bin') -Filter '*.ps1' -File)
        Assert-Equal 12 $scripts.Count
        foreach ($file in $scripts) { $null = Read-ScriptAst $file.Name }
    }

    Test-Case 'Resolve-SubrenderWorkers protects 6-core CPUs and keeps 8 workers on 16T+' {
        . (Get-TestFunction $launch 'Resolve-SubrenderWorkers')
        foreach ($pair in @(@(0, '5'), @(6, '5'), @(8, '5'), @(12, '5'), @(13, '6'), @(15, '6'), @(16, '8'), @(24, '8'), @(32, '8'))) {
            Assert-Equal $pair[1] (Resolve-SubrenderWorkers $pair[0] 'on')
        }
        Assert-Equal '8' (Resolve-SubrenderWorkers 12 'off')
    }

    Test-Case 'Resolve-AudioDeviceMs parses aliases, numeric values, and clamps at 200 ms' {
        . (Get-TestFunction $launch 'Resolve-AudioDeviceMs')
        foreach ($pair in @(@('default', ''), @('off', ''), @('0', ''), @('low', '40'), @('medium', '80'), @('high', '120'), @('40', '40'), @('80', '80'), @('120', '120'), @('500', '200'))) {
            Assert-Equal $pair[1] (Resolve-AudioDeviceMs $pair[0])
        }
        [IO.File]::WriteAllLines($optsIni, @('audio_buffer = medium'))
        $o = Read-TestOptions $optsIni
        Assert-Equal 'medium' $o.Values['audio_buffer']
    }

    Test-Case 'rr_rt_blend = auto defaults to filtered denoiser (does not export LARP_RR_RT_BLEND=0)' {
        $rrBlock = Get-TestStatement $launch 'if \(\$curUpscaler -eq ''dlss-rr''\)'
        $curUpscaler = 'dlss-rr'
        foreach ($val in @('auto', 'off')) {
            [Environment]::SetEnvironmentVariable('LARP_RR_RT_BLEND', $null)
            [Environment]::SetEnvironmentVariable('LARP_RR_HIT_DISTANCE', $null)
            $opt = @{ rr_rt_blend = $val }
            . $rrBlock
            Assert-Equal '1' $env:LARP_RR_HIT_DISTANCE
            Assert-Equal $null $env:LARP_RR_RT_BLEND
        }
        foreach ($val in @('0', '0.5')) {
            [Environment]::SetEnvironmentVariable('LARP_RR_RT_BLEND', $null)
            $opt = @{ rr_rt_blend = $val }
            . $rrBlock
            Assert-Equal $val $env:LARP_RR_RT_BLEND
        }
    }

    Test-Case 'Experimental shader cache is isolated to cache-w5-experimental in launch.ps1 and tracks.ps1' {
        $cacheStmt = Get-TestStatement $launch '^\$env:LARP_CACHE_DIR = Join-Path \$here'
        Assert-Equal $true ($cacheStmt.ToString().Contains('cache-w5-experimental'))
        $tracks = Read-ScriptAst 'tracks.ps1'
        . (Get-TestFunction $tracks 'Get-SharedCache')
        $dir, $why = Get-SharedCache $temp
        Assert-Equal (Join-Path $temp 'cache-w5-experimental') $dir
        Assert-Equal $true ($why.Contains('cache-w5-experimental'))
    }

    Test-Case 'Series S and Low-End (6 GB) presets avoid kept_textures bloat and configure 6 GB cleanly' {
        . (Get-TestFunction $launch 'Read-PresetSnapshot')
        $seriesS = Read-PresetSnapshot (Join-Path $LauncherRoot 'bin/presets/launcher/Series S.ini')
        Assert-Equal $true ($seriesS.Lines -ccontains 'launcher.kept_textures = default')
        Assert-Equal $false ($seriesS.Lines -ccontains 'launcher.kept_textures = 2048')
        Assert-Equal $true ($seriesS.Lines -ccontains 'vram_limit = off')
        Assert-Equal $false ($seriesS.Lines -ccontains 'vram_limit = 85%')

        $lowEnd = Read-PresetSnapshot (Join-Path $LauncherRoot 'bin/presets/launcher/Low-End (6 GB).ini')
        foreach ($expected in @(
            'launcher._console = s',
            'launcher.resolution = 1920x1080',
            'launcher.stream_budget = default',
            'launcher.kept_textures = default',
            'launcher.stream_pool_12g = off',
            'launcher.ui_half = off',
            'resolution = 1920x1080',
            'frame_rate = 30',
            'frame_generation = off',
            'upscaler_mode = performance',
            'vram_limit = off'
        )) {
            Assert-Equal $true ($lowEnd.Lines -ccontains $expected)
        }
        [IO.File]::WriteAllLines($optsIni, @('ui_half = on'))
        $o = Read-TestOptions $optsIni
        Assert-Equal 'on' $o.Values['ui_half']
    }

    Test-Case 'T-LAUNCH: full VRAM x RAM x cores grid preserves >16 GB high-end defaults and engine-owned preload caps' {
        . (Get-TestFunction $launch 'Resolve-AutoPreset')
        . (Get-TestFunction $launch 'Resolve-StreamPool12G')
        . (Get-TestFunction $launch 'Resolve-SubrenderWorkers')
        . (Get-TestFunction $launch 'Resolve-MimallocPurgeDelay')
        . (Get-TestFunction $launch 'Resolve-DstorageCacheGb')
        . (Get-TestFunction $launch 'Resolve-FrameGeneratorGuard')

        $vramPoints = @(4096, 6144, 6656, 8192, 8704, 12288, 16384, 24576)
        $ramPoints = @(8192, 12288, 16384, 32768)
        $corePoints = @(4, 8, 12, 16, 32)
        foreach ($vram in $vramPoints) {
            $expectedPreset = if ($vram -le 6656) { 'Low-End (6 GB)' } elseif ($vram -le 8704) { 'Series S' } else { '' }
            Assert-Equal $expectedPreset (Resolve-AutoPreset $vram '')
            # Saved user preset is NEVER overwritten regardless of VRAM.
            Assert-Equal 'High End PC' (Resolve-AutoPreset $vram 'High End PC')
            $isSeriesS = ($expectedPreset -in @('Low-End (6 GB)', 'Series S'))
            $expectedPool12g = if (-not $isSeriesS -and $vram -ge 11000) { '1' } else { '0' }
            Assert-Equal $expectedPool12g (Resolve-StreamPool12G $isSeriesS 'default' $vram)
            foreach ($ram in $ramPoints) {
                $expectedMi = if ($ram -le 16384) { '10' } else { '' }
                Assert-Equal $expectedMi (Resolve-MimallocPurgeDelay $ram '')
                Assert-Equal '50' (Resolve-MimallocPurgeDelay $ram '50')
                foreach ($cores in $corePoints) {
                    $expectedWorkers = if ($cores -le 12) { '5' } elseif ($cores -lt 16) { '6' } else { '8' }
                    Assert-Equal $expectedWorkers (Resolve-SubrenderWorkers $cores 'on')
                }
            }
        }
        # High-end >16 GB RAM / >8.5 GB VRAM cell: zero auto-preset, 12G pool ON, 8 workers, no forced mimalloc override.
        Assert-Equal '' (Resolve-AutoPreset 24576 '')
        Assert-Equal '1' (Resolve-StreamPool12G $false 'default' 24576)
        Assert-Equal '' (Resolve-MimallocPurgeDelay 32768 '')
        Assert-Equal '8' (Resolve-SubrenderWorkers 32 'on')
        # Engine owns RAM preload caps: launcher must NOT set LARP_PRELOAD_THREADS when compile_threads = default.
        $preloadStmt = Get-TestStatement $launch 'if \(\$opt\[''compile_threads''\] -ne ''default''\)'
        Assert-Equal $true ($preloadStmt.ToString().Contains('LARP_PRELOAD_THREADS'))

        # Hybrid Intel P-core scaling leaves homogeneous CPUs identical.
        Assert-Equal '5' (Resolve-SubrenderWorkers 22 'on' 6)   # Core Ultra 9 185H (6P)
        Assert-Equal '7' (Resolve-SubrenderWorkers 24 'on' 8)   # Core Ultra 9 285K (8P)
        Assert-Equal '5' (Resolve-SubrenderWorkers 16 'on' 6)   # i5-13400 (6P)
        Assert-Equal '8' (Resolve-SubrenderWorkers 22 'off' 6)  # threads_auto=off still yields 8

        # Disk-aware DirectStorage cache cap stays unset at >=64 GiB free (high-end parity) and caps only when tight.
        Assert-Equal '' (Resolve-DstorageCacheGb 500 '')
        Assert-Equal '' (Resolve-DstorageCacheGb 120 '')
        Assert-Equal '' (Resolve-DstorageCacheGb 64 '')
        Assert-Equal '' (Resolve-DstorageCacheGb -1 '')
        Assert-Equal '40' (Resolve-DstorageCacheGb 50 '')
        Assert-Equal '15' (Resolve-DstorageCacheGb 25 '')
        Assert-Equal '0' (Resolve-DstorageCacheGb 8 '')
        Assert-Equal '32' (Resolve-DstorageCacheGb 15 '32')

        # RTX 20/30 3x+ FG guard routes cleanly to mvfg while leaving RTX 40/50 & 2x untouched.
        Assert-Equal 'mvfg' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '3x' 'dlss' '')
        Assert-Equal 'mvfg' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 2060' '4x' 'default' '')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '2x' 'dlss' '')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 4090' '3x' 'dlss' '')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 5090' '4x' 'skodar' '')
        Assert-Equal 'fsr' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '3x' 'dlss' 'fsr')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '3x' 'dlss' '' 'on')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 2060' '4x' 'default' '' ' ON ')
        Assert-Equal 'mvfg' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '3x' 'dlss' '' 'off')
        Assert-Equal 'mvfg' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3080' '6x' 'skodar' '' '')
        Assert-Equal 'fsr' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3070' '3x' 'dlss' 'fsr' 'on')
    }

    Test-Case 'T-PAGEFILE: pagefile and commit warnings fire on missing/low commit and nowhere else' {
        . (Get-TestFunction $setup 'Get-PagefileStatus')
        # none (16 GB RAM, 0 pagefile)
        $rNone = Get-PagefileStatus -RamMb 16384 -CommitMb 16384 -PagefileMb 0 -HasExistingPagefile $false
        Assert-Equal $true $rNone.Missing
        Assert-Equal $false $rNone.LowCommit
        Assert-Equal $true ($rNone.Warning.Length -gt 0)

        # 512 MB pagefile (< 1024 MB)
        $r512 = Get-PagefileStatus -RamMb 16384 -CommitMb 16896 -PagefileMb 512 -HasExistingPagefile $true
        Assert-Equal $true $r512.Missing
        Assert-Equal $true ($r512.Warning.Length -gt 0)

        # 16 GB RAM + 8 GB pagefile (24 GB commit < 28 GB threshold for <= 17 GB RAM)
        $r16_8 = Get-PagefileStatus -RamMb 16384 -CommitMb 24576 -PagefileMb 8192 -HasExistingPagefile $true
        Assert-Equal $false $r16_8.Missing
        Assert-Equal $true $r16_8.LowCommit
        Assert-Equal $true ($r16_8.Warning.Length -gt 0)

        # 16 GB RAM + 16 GB pagefile (32 GB commit >= 28 GB -> healthy)
        $r16_16 = Get-PagefileStatus -RamMb 16384 -CommitMb 32768 -PagefileMb 16384 -HasExistingPagefile $true
        Assert-Equal $false $r16_16.Missing
        Assert-Equal $false $r16_16.LowCommit
        Assert-Equal '' $r16_16.Warning

        # 32 GB RAM + 0 pagefile (missing)
        $r32_0 = Get-PagefileStatus -RamMb 32768 -CommitMb 32768 -PagefileMb 0 -HasExistingPagefile $false
        Assert-Equal $true $r32_0.Missing
        Assert-Equal $true ($r32_0.Warning.Length -gt 0)

        # 32 GB RAM + system-managed pagefile (healthy, zero warning)
        $r32_ok = Get-PagefileStatus -RamMb 32768 -CommitMb 37888 -PagefileMb 5120 -HasExistingPagefile $true
        Assert-Equal $false $r32_ok.Missing
        Assert-Equal $false $r32_ok.LowCommit
        Assert-Equal '' $r32_ok.Warning
    }

    Test-Case 'T-PAGEFILE unknown state: WMI/CIM failure returns Unknown instead of false Missing warning' {
        . (Get-TestFunction $setup 'Get-PagefileStatus')
        function Get-CimInstance { throw 'simulated WMI failure' }
        $rErr = Get-PagefileStatus
        Assert-Equal $true $rErr.Unknown
        Assert-Equal $false $rErr.Missing
        Assert-Equal $false $rErr.LowCommit
        Assert-Equal '' $rErr.Warning

        # Verify threshold alignment: 16384 MiB (16 GiB) RAM with 24576 MiB commit -> LowCommit;
        # 16385 MiB (>16 GiB) RAM with 24576 MiB commit (>=24 GiB overall) -> healthy.
        $r16 = Get-PagefileStatus -RamMb 16384 -CommitMb 24576 -PagefileMb 8192 -HasExistingPagefile $true
        Assert-Equal $false $r16.Unknown
        Assert-Equal $true $r16.LowCommit
        $rOver16 = Get-PagefileStatus -RamMb 16385 -CommitMb 24576 -PagefileMb 8192 -HasExistingPagefile $true
        Assert-Equal $false $rOver16.LowCommit
        Assert-Equal '' $rOver16.Warning
    }

    Test-Case 'GUI launcher.ps1 built-in preset list preserves Low-End (6 GB) and launch.ps1 resolves migrated copies' {
        $guiAst = Read-ScriptAst 'launcher.ps1'
        $guiText = $guiAst.Extent.Text
        Assert-Equal $true ($guiText.Contains("`$builtInLauncherPresets = @('High End PC', 'PS5 Pro', 'XSX', 'Series S', 'Low-End (6 GB)', 'Default')"))
        Assert-Equal $true ($guiText.Contains("`$hero = @('High End PC', 'PS5 Pro', 'XSX', 'Series S', 'Low-End (6 GB)', 'Default')"))
        Assert-Equal $true ($guiText.Contains("Add-Choice 'ui_half'"))
        Assert-Equal $true ($guiText.Contains('~50 MB VRAM'))
        Assert-Equal $false ($guiText.Contains('~200 MB VRAM'))

        . (Get-TestFunction $launch 'Resolve-PresetFile')
        $fakeRoot = Join-Path $temp 'gui-preset-check'
        $fakeBin = Join-Path $fakeRoot 'bin'
        $fakePackagedDir = Join-Path (Join-Path $fakeBin 'presets') 'launcher'
        $fakeUserDir = Join-Path $fakeRoot 'presets'
        New-Item -ItemType Directory -Force $fakePackagedDir, $fakeUserDir | Out-Null

        # Packaged copy stays in bin\presets\launcher when built-in list includes Low-End (6 GB).
        $packagedIni = Join-Path $fakePackagedDir 'Low-End (6 GB).ini'
        Copy-Item -LiteralPath (Join-Path $LauncherRoot 'bin/presets/launcher/Low-End (6 GB).ini') -Destination $packagedIni
        $builtIn = @('High End PC', 'PS5 Pro', 'XSX', 'Series S', 'Low-End (6 GB)', 'Default')
        $toMove = @(Get-ChildItem -LiteralPath $fakePackagedDir -Filter *.ini | Where-Object { $_.BaseName -notin $builtIn })
        Assert-Equal 0 $toMove.Count
        Assert-Equal $packagedIni (Resolve-PresetFile $fakeBin $fakeRoot 'Low-End (6 GB)')

        # Even if an earlier build already migrated Low-End (6 GB).ini into presets\, launch.ps1 still resolves it!
        $migratedIni = Join-Path $fakeUserDir 'Low-End (6 GB).ini'
        Move-Item -LiteralPath $packagedIni -Destination $migratedIni
        Assert-Equal $migratedIni (Resolve-PresetFile $fakeBin $fakeRoot 'Low-End (6 GB)')

        # Verify Apply-LaunchProfileOptions on PS5 Pro preserves unanimous user overrides and resets game keys when switching back to XSX.
        . (Get-TestFunction $launch 'Read-PresetSnapshot')
        . (Get-TestFunction $launch 'Apply-LaunchProfileOptions')
        $specBlockPs5 = Get-TestStatement $launch '^\$spec = \[ordered\]@\{'
        $spec = $null
        . $specBlockPs5
        [IO.File]::WriteAllLines($optsIni, @('aniso_16 = off', 'hair_tile_shadows = off'))
        $parsedPs5 = Read-TestOptions $optsIni
        $appliedPs5 = Apply-LaunchProfileOptions 'PS5 Pro' $Bin $LauncherRoot $false 'explicit' $parsedPs5.Values $spec $parsedPs5.Explicit $false
        Assert-Equal $false $appliedPs5.SeriesS
        Assert-Equal 'off' $parsedPs5.Values['aniso_16']
        Assert-Equal 'off' $parsedPs5.Values['hair_tile_shadows']
        Assert-Equal 'off' $parsedPs5.Values['rt_experimental']
        Assert-Equal 'ultra' $appliedPs5.ProfileGame['bvh_quality']
        Assert-Equal 'high' $appliedPs5.ProfileGame['global_illumination_quality']
        Assert-Equal 'off' $appliedPs5.ProfileGame['vrs_enabled']
        Assert-Equal 'off' $appliedPs5.ProfileGame['async_compute_enabled']
        Assert-Equal 'default' $appliedPs5.ProfileGame['sync_interval']
        # Switching back to XSX resets PS5 Pro-specific game keys back to template defaults.
        $parsedXsx = Read-TestOptions $optsIni
        $appliedXsx = Apply-LaunchProfileOptions 'XSX' $Bin $LauncherRoot $false 'explicit' $parsedXsx.Values $spec $parsedXsx.Explicit $false
        Assert-Equal 'default' $appliedXsx.ProfileGame['bvh_quality']
        Assert-Equal 'default' $appliedXsx.ProfileGame['global_illumination_quality']
    }

    Test-Case 'First-run auto-pick never overwrites existing customized settings and persists across consecutive starts' {
        . (Get-TestFunction $launch 'Resolve-AutoPreset')
        . (Get-TestFunction $launch 'Resolve-StartupProfile')

        # 1. Fresh install on 6 GB GPU -> auto-picks Low-End (6 GB) and asks to persist auto-profile.txt.
        $r1 = Resolve-StartupProfile '' $false $false $true '' '' 6144
        Assert-Equal 'Low-End (6 GB)' $r1.Profile
        Assert-Equal 'first-run-auto' $r1.Source
        Assert-Equal $true $r1.PersistAuto

        # 2. Second identical no-flag launch -> restores persisted Low-End (6 GB) so --console series-s & ui_half stay active!
        $r2 = Resolve-StartupProfile '' $false $false $false 'Low-End (6 GB)' 'Low-End (6 GB)' 6144
        Assert-Equal 'Low-End (6 GB)' $r2.Profile
        Assert-Equal 'persisted-auto' $r2.Source
        Assert-Equal $false $r2.PersistAuto

        # 3. Pre-existing customized install (settings.ini/options.ini present, NO profile-applied.txt) -> NEVER overwrites!
        $rExisting = Resolve-StartupProfile '' $false $false $false '' '' 6144
        Assert-Equal '' $rExisting.Profile
        Assert-Equal 'existing-user' $rExisting.Source
        Assert-Equal $false $rExisting.PersistAuto

        # 4. Explicit -Profile clears stale auto-profile.txt; explicit -SeriesS respects explicit console.
        $rExplicit = Resolve-StartupProfile 'XSX' $false $false $false 'Low-End (6 GB)' '' 6144
        Assert-Equal 'XSX' $rExplicit.Profile
        Assert-Equal $true $rExplicit.ClearAuto
        $rSeriesS = Resolve-StartupProfile '' $true $false $true '' '' 6144
        Assert-Equal '' $rSeriesS.Profile

        # 5. High-end 32 GB GPU fresh install stays completely untouched.
        $rHigh = Resolve-StartupProfile '' $false $false $true '' '' 32768
        Assert-Equal '' $rHigh.Profile
        Assert-Equal 'default' $rHigh.Source

        # 6. Explicit GUI supersede (-NoAutoPreset / SuppressAuto) clears persisted auto-profile.
        $rSup = Resolve-StartupProfile '' $false $false $false 'Low-End (6 GB)' '' 6144 $true
        Assert-Equal '' $rSup.Profile
        Assert-Equal $true $rSup.ClearAuto
    }

    Test-Case 'Untouched packaged tree: wizard Auto -> recommended display -> Play, migrated overrides, and F10 edits' {
        . (Join-Path $LauncherRoot 'bin/gamesettings.ps1')
        . (Get-TestFunction $launch 'Test-GameSettingsPristine')
        . (Get-TestFunction $launch 'Test-ProfileOptionsPristine')
        . (Get-TestFunction $launch 'Read-PresetSnapshot')
        . (Get-TestFunction $launch 'Resolve-AutoPreset')
        . (Get-TestFunction $launch 'Resolve-StartupProfile')
        . (Get-TestFunction $launch 'Resolve-PresetFile')
        . (Get-TestFunction $launch 'Apply-LaunchProfileOptions')

        $specBlock = Get-TestStatement $launch '^\$spec = \[ordered\]@\{'
        $spec = $null
        . $specBlock

        # Helper executing launch.ps1's real pristine checks, startup resolver, and Apply-LaunchProfileOptions
        # against an isolated bundle copy under ErrorActionPreference = 'Stop'.
        function Invoke-SimulatedLaunch([string]$PkgRoot, [int64]$VramMb, [bool]$SuppressAuto = $false) {
            $pkgBin = Join-Path $PkgRoot 'bin'
            $pkgIni = Join-Path $PkgRoot 'options.ini'
            $gameIni = Get-GameSettingsPath $PkgRoot
            $savedStamp = Join-Path (Split-Path -Parent $gameIni) 'profile-applied.txt'
            $autoStamp = Join-Path (Split-Path -Parent $gameIni) 'auto-profile.txt'
            $gamePristine = Test-GameSettingsPristine $gameIni
            $hadStamp = [bool](Test-Path -LiteralPath $savedStamp)

            $parsedOpts = Read-TestOptions $pkgIni
            $opt = $parsedOpts.Values
            $fromIni = $parsedOpts.Explicit
            $pristine = Test-ProfileOptionsPristine $opt $spec
            $fresh = $gamePristine -and (-not $hadStamp) -and $pristine
            $savedName = if (Test-Path -LiteralPath $savedStamp) { (([string](Get-Content -LiteralPath $savedStamp -TotalCount 1)).Trim() -split "`t", 2)[0].Trim() } else { '' }
            $autoName = if (Test-Path -LiteralPath $autoStamp) { ([string](Get-Content -LiteralPath $autoStamp -TotalCount 1)).Trim() } else { '' }
            $res = Resolve-StartupProfile '' $false $false $fresh $autoName $savedName $VramMb $SuppressAuto
            if ($res.ClearAuto -and (Test-Path -LiteralPath $autoStamp)) { Remove-Item -LiteralPath $autoStamp -Force }
            $seriesS = $false
            $profName = $res.Profile
            $keptMsgs = @()
            if ($profName) {
                $applied = Apply-LaunchProfileOptions $profName $pkgBin $PkgRoot $false $res.Source $opt $spec $fromIni $false
                if ($applied) {
                    $seriesS = $applied.SeriesS
                    $snap = $applied.ProfileSnap
                    $profGame = $applied.ProfileGame
                    $keptMsgs = $applied.KeptMessages
                    $mark = "$profName`t$($snap.Hash)"
                    $fileMark = "$profName $($snap.Hash)"
                    $kept = (Test-Path -LiteralPath $gameIni) -and (Test-Path -LiteralPath $savedStamp) -and (([string](Get-Content -LiteralPath $savedStamp -TotalCount 1)).Trim() -eq $mark) -and ((Get-ProfileMarker $gameIni) -eq $fileMark)
                    if (-not $kept -and $profGame.Count -gt 0) {
                        Write-GameSettings $gameIni $profGame -ProfileMarker $fileMark
                        New-Item -ItemType Directory -Force (Split-Path -Parent $savedStamp) | Out-Null
                        Set-Content -LiteralPath $savedStamp -Value $mark -Encoding ascii
                    }
                    if ($res.PersistAuto) {
                        New-Item -ItemType Directory -Force (Split-Path -Parent $autoStamp) | Out-Null
                        Set-Content -LiteralPath $autoStamp -Value $profName -Encoding ascii
                    }
                }
            }
            [pscustomobject]@{
                Source       = $res.Source
                Profile      = $profName
                SeriesS      = $seriesS
                UiHalf       = $opt['ui_half']
                KeptTextures = $opt['kept_textures']
                Resolution   = $opt['resolution']
                KeptMessages = $keptMsgs
                GameIni      = $gameIni
                AutoFile     = $autoStamp
            }
        }

        function New-UntouchedPackageCopy([string]$Name) {
            $dst = Join-Path $temp $Name
            $dstBin = Join-Path $dst 'bin'
            $dstPresets = Join-Path (Join-Path $dstBin 'presets') 'launcher'
            New-Item -ItemType Directory -Force $dstPresets | Out-Null
            # Copy the REAL checked-in shipped options.ini, settings-template.ini, and packaged presets!
            Copy-Item -LiteralPath (Join-Path $LauncherRoot 'options.ini') -Destination (Join-Path $dst 'options.ini')
            Copy-Item -LiteralPath (Join-Path $LauncherRoot 'bin/settings-template.ini') -Destination (Join-Path $dstBin 'settings-template.ini')
            Get-ChildItem -LiteralPath (Join-Path $LauncherRoot 'bin/presets/launcher') -Filter '*.ini' | Copy-Item -Destination $dstPresets
            $dst
        }

        # --- Scenario A: Two consecutive no-flag starts from untouched packaged tree (6 GB VRAM) ---
        $cliPkg = New-UntouchedPackageCopy 'pkg-cli-6gb'
        Assert-Equal $true (Test-Path -LiteralPath (Join-Path $cliPkg 'options.ini'))
        $c1 = Invoke-SimulatedLaunch $cliPkg 6144
        Assert-Equal 'first-run-auto' $c1.Source
        Assert-Equal 'Low-End (6 GB)' $c1.Profile
        Assert-Equal $true $c1.SeriesS
        Assert-Equal 'off' $c1.UiHalf
        Assert-Equal $true (Test-Path -LiteralPath $c1.AutoFile)
        # Simulate user editing frame_rate = 40 in F10 (leaves profile marker intact).
        Write-GameSettings $c1.GameIni ([ordered]@{ frame_rate = '40' })
        $c2 = Invoke-SimulatedLaunch $cliPkg 6144
        Assert-Equal 'persisted-auto' $c2.Source
        Assert-Equal 'Low-End (6 GB)' $c2.Profile
        Assert-Equal $true $c2.SeriesS
        Assert-Equal 'off' $c2.UiHalf
        $frAfter = ((Read-GameSettings $c2.GameIni) | Where-Object { $_.Key -eq 'frame_rate' } | Select-Object -First 1).Value
        Assert-Equal '40' $frAfter

        # --- Scenario B: Real wizard Auto -> Borderless fullscreen (recommended) -> Play sequence ---
        $guiAst = Read-ScriptAst 'launcher.ps1'
        . (Get-TestFunction $guiAst 'Build-LaunchArguments')
        . (Get-TestFunction $guiAst 'Test-SupersedingGameEdit')
        . (Get-TestFunction $guiAst 'Get-GameSettingsToWrite')
        . (Get-TestFunction $guiAst 'Set-WizardConsole')
        . (Get-TestFunction $guiAst 'Set-WizardDisplay')
        Assert-Equal $true ($guiAst.Extent.Text.Contains('if ($script:userSupersededPreset) {'))
        Assert-Equal $true ($guiAst.Extent.Text.Contains('$wzAuto = New-WizardButton'))
        Assert-Equal $true ($guiAst.Extent.Text.Contains('$script:profileOwnedLauncherKeys'))

        # Verify Build-LaunchArguments NEVER emits null or empty elements (Windows PowerShell 5.1 Start-Process safety!).
        $argvAuto = Build-LaunchArguments (Join-Path $temp 'bin') (Join-Path $temp 'prog.txt') 'x' $false
        Assert-Equal 7 $argvAuto.Count
        foreach ($arg in $argvAuto) { Assert-Equal $true ($null -ne $arg -and $arg.Length -gt 0) }
        Assert-Equal $false ($argvAuto -contains '-SeriesS')
        Assert-Equal $false ($argvAuto -contains '-NoAutoPreset')

        $argvSeriesS = Build-LaunchArguments (Join-Path $temp 'bin') (Join-Path $temp 'prog.txt') 's' $false
        Assert-Equal 8 $argvSeriesS.Count
        foreach ($arg in $argvSeriesS) { Assert-Equal $true ($null -ne $arg -and $arg.Length -gt 0) }
        Assert-Equal $true ($argvSeriesS -contains '-SeriesS')

        $argvSuperseded = Build-LaunchArguments (Join-Path $temp 'bin') (Join-Path $temp 'prog.txt') 'x' $true
        Assert-Equal 8 $argvSuperseded.Count
        foreach ($arg in $argvSuperseded) { Assert-Equal $true ($null -ne $arg -and $arg.Length -gt 0) }
        Assert-Equal $true ($argvSuperseded -contains '-NoAutoPreset')

        # Exercise the REAL Set-WizardConsole + Set-WizardDisplay + Save-Choices supersession logic!
        $script:nonSupersedingGameKeys = @('borderless', 'language', 'vehicle_camera')
        $script:profileOwnedLauncherKeys = @('_console', 'resolution', 'stream_budget', 'kept_textures', 'ui_half', 'rt_experimental', 'rr_rt_blend', 'stream_pool_12g')
        $script:wzAutoConsole = $true
        $script:wzDisplaySetResolution = $false
        $script:userSupersededPreset = $false
        $script:loading = $false
        $simChoices = [ordered]@{
            _console        = 'x'
            resolution      = 'default'
            stream_budget   = 'default'
            kept_textures   = 'default'
            ui_half         = 'default'
            rt_experimental = 'off'
            rr_rt_blend     = 'auto'
            stream_pool_12g = 'default'
        }
        $gameChoices = [ordered]@{ borderless = 'default' }
        $simInitialGame = [ordered]@{ borderless = 'default' }
        function Set-ChoiceValue([string]$key, [string]$val) {
            $changed = ($simChoices[$key] -ne $val)
            $simChoices[$key] = $val
            if ($changed -and -not $script:loading -and $key -in $script:profileOwnedLauncherKeys) {
                $script:userSupersededPreset = $true
                if ($key -eq '_console') { $script:wzAutoConsole = $false }
            }
        }
        function Set-GameChoice([string]$key, [string]$val) { $gameChoices[$key] = $val }
        function Get-WizardNext { 'done' }
        function Show-WizardStep([string]$step) { $null = $step }

        # Step 1: Click Auto on console page, then click Borderless fullscreen (recommended) on display page!
        Set-WizardConsole 'auto'
        Set-WizardDisplay 'on'
        Assert-Equal 'default' $simChoices['resolution']
        Assert-Equal 'on' $gameChoices['borderless']
        Assert-Equal $true $script:wzAutoConsole
        Assert-Equal $false $script:userSupersededPreset

        # Step 2: Simulate Save-Choices writing options.ini and settings.ini (only borderless changed -> non-superseding!).
        $guiPkg = New-UntouchedPackageCopy 'pkg-gui-6gb'
        $changedGame = [ordered]@{}
        foreach ($gk in $gameChoices.Keys) { if ($gameChoices[$gk] -ne $simInitialGame[$gk]) { $changedGame[$gk] = $gameChoices[$gk] } }
        if ($changedGame.Count -gt 0) {
            $supersedingGameEdit = Test-SupersedingGameEdit $changedGame.Keys
            if ($supersedingGameEdit) { $script:userSupersededPreset = $true }
            $guiGameIni = Get-GameSettingsPath $guiPkg
            $toWrite = Get-GameSettingsToWrite $guiGameIni $changedGame $supersedingGameEdit
            Write-GameSettings $guiGameIni $toWrite
        }
        Assert-Equal $false $script:userSupersededPreset
        $guiSavedLines = @()
        foreach ($ck in $simChoices.Keys) { if ($ck -ne '_console') { $guiSavedLines += "$ck = $($simChoices[$ck])" } }
        [IO.File]::WriteAllLines((Join-Path $guiPkg 'options.ini'), $guiSavedLines)

        # Step 3: Click Play -> Build-LaunchArguments emits 7 args (NO -NoAutoPreset) -> launch.ps1 auto-picks Low-End (6 GB) AND preserves borderless = on!
        $argvWizardPlay = Build-LaunchArguments (Join-Path $guiPkg 'bin') (Join-Path $temp 'prog.txt') $simChoices['_console'] ([bool]$script:userSupersededPreset)
        Assert-Equal 7 $argvWizardPlay.Count
        Assert-Equal $false ($argvWizardPlay -contains '-NoAutoPreset')
        $g1 = Invoke-SimulatedLaunch $guiPkg 6144 ($argvWizardPlay -contains '-NoAutoPreset')
        Assert-Equal 'first-run-auto' $g1.Source
        Assert-Equal 'Low-End (6 GB)' $g1.Profile
        Assert-Equal $true $g1.SeriesS
        Assert-Equal 'off' $g1.UiHalf
        $g1Rows = Read-GameSettings $g1.GameIni
        Assert-Equal 'on' (($g1Rows | Where-Object { $_.Key -eq 'borderless' } | Select-Object -First 1).Value)
        Assert-Equal '30' (($g1Rows | Where-Object { $_.Key -eq 'frame_rate' } | Select-Object -First 1).Value)
        Assert-Equal 'off' (($g1Rows | Where-Object { $_.Key -eq 'frame_generation' } | Select-Object -First 1).Value)

        # Step 4: GUI Start #2 via Home Play (untouched -> still no -NoAutoPreset, persisted-auto active).
        $g2 = Invoke-SimulatedLaunch $guiPkg 6144 ($argvWizardPlay -contains '-NoAutoPreset')
        Assert-Equal 'persisted-auto' $g2.Source
        Assert-Equal 'Low-End (6 GB)' $g2.Profile
        Assert-Equal $true $g2.SeriesS
        Assert-Equal 'off' $g2.UiHalf

        # Step 5: Explicit Series X in wizard -> Borderless fullscreen sets resolution=monitor & supersedes Auto (-NoAutoPreset).
        Set-WizardConsole 'x'
        Set-WizardDisplay 'on'
        Assert-Equal 'monitor' $simChoices['resolution']
        Assert-Equal $false $script:wzAutoConsole
        Assert-Equal $true $script:userSupersededPreset
        $argvExplicitX = Build-LaunchArguments (Join-Path $guiPkg 'bin') (Join-Path $temp 'prog.txt') $simChoices['_console'] ([bool]$script:userSupersededPreset)
        Assert-Equal $true ($argvExplicitX -contains '-NoAutoPreset')
        $g3 = Invoke-SimulatedLaunch $guiPkg 6144 ($argvExplicitX -contains '-NoAutoPreset')
        Assert-Equal 'explicit-console' $g3.Source
        Assert-Equal '' $g3.Profile
        Assert-Equal $false $g3.SeriesS
        Assert-Equal $false (Test-Path -LiteralPath $g3.AutoFile)

        # --- Scenario C: Pre-existing customized options.ini OR settings.ini is NEVER overwritten ---
        $custPkg = New-UntouchedPackageCopy 'pkg-custom-6gb'
        [IO.File]::WriteAllLines((Join-Path $custPkg 'options.ini'), @('kept_textures = 512', 'resolution = default'))
        $cu = Invoke-SimulatedLaunch $custPkg 6144 $false
        Assert-Equal 'existing-user' $cu.Source
        Assert-Equal '' $cu.Profile
        Assert-Equal $false $cu.SeriesS

        $custGamePkg = New-UntouchedPackageCopy 'pkg-custom-gameini-6gb'
        Write-GameSettings (Get-GameSettingsPath $custGamePkg) ([ordered]@{ frame_rate = '60' })
        Assert-Equal $false (Test-GameSettingsPristine (Get-GameSettingsPath $custGamePkg))
        $cug = Invoke-SimulatedLaunch $custGamePkg 6144 $false
        Assert-Equal 'existing-user' $cug.Source
        Assert-Equal '' $cug.Profile
        Assert-Equal $false $cug.SeriesS

        # --- Scenario D: Migrated-only Low-End (6 GB) in presets\ + persisted auto + options.ini overrides ---
        # Must NOT throw null-array indexing error under ErrorActionPreference = 'Stop' and MUST preserve opt-in ui_half = on & kept_textures = 512!
        $migPkg = New-UntouchedPackageCopy 'pkg-migrated-lowend-6gb'
        $migUserDir = Join-Path $migPkg 'presets'
        New-Item -ItemType Directory -Force $migUserDir | Out-Null
        Move-Item -LiteralPath (Join-Path $migPkg 'bin/presets/launcher/Low-End (6 GB).ini') -Destination (Join-Path $migUserDir 'Low-End (6 GB).ini')
        Assert-Equal $false (Test-Path -LiteralPath (Join-Path $migPkg 'bin/presets/launcher/Low-End (6 GB).ini'))
        Assert-Equal $true (Test-Path -LiteralPath (Join-Path $migUserDir 'Low-End (6 GB).ini'))
        $mig1 = Invoke-SimulatedLaunch $migPkg 6144 $false
        Assert-Equal 'first-run-auto' $mig1.Source
        Assert-Equal 'Low-End (6 GB)' $mig1.Profile
        Assert-Equal $true $mig1.SeriesS
        Assert-Equal 'off' $mig1.UiHalf
        # User manually opts into ui_half = on and kept_textures = 512 in options.ini after persisted auto-pick.
        [IO.File]::WriteAllLines((Join-Path $migPkg 'options.ini'), @('ui_half = on', 'kept_textures = 512'))
        $mig2 = Invoke-SimulatedLaunch $migPkg 6144 $false
        Assert-Equal 'persisted-auto' $mig2.Source
        Assert-Equal 'Low-End (6 GB)' $mig2.Profile
        Assert-Equal $true $mig2.SeriesS
        Assert-Equal 'on' $mig2.UiHalf
        Assert-Equal '512' $mig2.KeptTextures
        Assert-Equal $true (@($mig2.KeptMessages | Where-Object { $_ -like '*ui_half = on*' }).Count -ge 1)
        Assert-Equal $true (@($mig2.KeptMessages | Where-Object { $_ -like '*kept_textures = 512*' }).Count -ge 1)
        # Even if the migrated preset itself omits launcher.ui_half (absent from all presets), guard never indexes null!
        $migIniPath = Join-Path $migUserDir 'Low-End (6 GB).ini'
        $strippedLines = @([IO.File]::ReadAllLines($migIniPath) | Where-Object { $_ -notmatch '^\s*launcher\.ui_half\s*=' })
        [IO.File]::WriteAllLines($migIniPath, $strippedLines)
        $mig3 = Invoke-SimulatedLaunch $migPkg 6144 $false
        Assert-Equal 'persisted-auto' $mig3.Source
        Assert-Equal 'on' $mig3.UiHalf
        Assert-Equal $true (@($mig3.KeptMessages | Where-Object { $_ -like '*ui_half = on*default*' }).Count -ge 1)
    }

    Test-Case 'RTX 20/30 FG guard reads individual rows from real Read-GameSettings collection' {
        . (Join-Path $LauncherRoot 'bin/gamesettings.ps1')
        . (Get-TestFunction $launch 'Get-GameFrameGenSettings')
        . (Get-TestFunction $launch 'Resolve-FrameGeneratorGuard')
        $fgIni = Join-Path $temp 'fg-guard-settings.ini'
        Write-GameSettings $fgIni ([ordered]@{ frame_generation = '3x'; frame_generator = 'dlss' })
        $parsed = Get-GameFrameGenSettings $fgIni
        Assert-Equal '3x' $parsed.FrameGeneration
        Assert-Equal 'dlss' $parsed.FrameGenerator
        Assert-Equal 'mvfg' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 3080' $parsed.FrameGeneration $parsed.FrameGenerator '')
        Assert-Equal '' (Resolve-FrameGeneratorGuard 'NVIDIA GeForce RTX 5090' $parsed.FrameGeneration $parsed.FrameGenerator '')
    }

    Test-Case 'Intel alderlake CPUID auto-select uses PS 5.1 constants, guards x64, and falls back safely' {
        . (Get-TestFunction $launch 'Test-IntelAlderLakeFeatures')
        . (Get-TestFunction $launch 'Resolve-CpuBinary')
        $allAdlEcx = [uint32](0x100 -bor 0x200 -bor 0x400)
        $allAdlEax1 = [uint32]0x10
        Assert-Equal $true (Test-IntelAlderLakeFeatures 'GenuineIntel' $allAdlEcx $allAdlEax1)
        Assert-Equal $false (Test-IntelAlderLakeFeatures 'AuthenticAMD' $allAdlEcx $allAdlEax1)
        Assert-Equal $false (Test-IntelAlderLakeFeatures 'GenuineIntel' $allAdlEcx ([uint32]0))
        # M2: zero RWX VirtualAlloc shellcode in PowerShell; probe delegates to `& $v3Exe cpu-variant`.
        Assert-Equal $false ($launch.Extent.Text.Contains('VirtualAlloc'))
        Assert-Equal $false ($setup.Extent.Text.Contains('VirtualAlloc'))
        Assert-Equal $true ($launch.Extent.Text.Contains("'cpu-variant'"))
        Assert-Equal $true ($setup.Extent.Text.Contains("'cpu-variant'"))
        . (Get-TestFunction $launch 'Parse-CpuVariantOutput')
        Assert-Equal 'znver5' (Parse-CpuVariantOutput "znver5`r`n" 0)
        Assert-Equal 'alderlake' (Parse-CpuVariantOutput 'alderlake' 0)
        Assert-Equal 'x86-64-v3' (Parse-CpuVariantOutput 'x86-64-v3' 0)
        Assert-Equal 'x86-64-v3' (Parse-CpuVariantOutput 'znver5' 1)
        Assert-Equal 'x86-64-v3' (Parse-CpuVariantOutput 'unknown-arch' 0)
        Assert-Equal 'x86-64-v3' (Parse-CpuVariantOutput '' 0)

        $pickPresent = Resolve-CpuBinary $temp '' $false $true $false $true
        Assert-Equal (Join-Path $temp 'larp-alderlake.exe') $pickPresent.Exe
        $pickAbsent = Resolve-CpuBinary $temp '' $false $false $false $true
        Assert-Equal (Join-Path $temp 'larp.exe') $pickAbsent.Exe
        $pickForcedAbsent = Resolve-CpuBinary $temp 'alderlake' $false $false $false $true
        Assert-Equal (Join-Path $temp 'larp.exe') $pickForcedAbsent.Exe
        $pickZen5 = Resolve-CpuBinary $temp '' $true $true $true $false
        Assert-Equal (Join-Path $temp 'larp-znver5.exe') $pickZen5.Exe
        # Unrecognized variant falls through to auto-probe (Zen 5 high-end parity).
        $pickUnrec = Resolve-CpuBinary $temp 'bogus-variant' $true $false $true $false
        Assert-Equal (Join-Path $temp 'larp-znver5.exe') $pickUnrec.Exe
    }

    Test-Case 'Zen 5 hardware CPUID/XCR0 auto-select rejects Zen 4 7800X3D and unknown CPUs, selects 9800X3D' {
        . (Get-TestFunction $launch 'Test-AmdZen5Features')
        . (Get-TestFunction $launch 'Resolve-CpuBinary')
        $l1 = (1L -shl 12) -bor (1L -shl 22) -bor (1L -shl 23) -bor (1L -shl 27) -bor (1L -shl 28) -bor (1L -shl 29)
        $l7b = (1L -shl 3) -bor (1L -shl 5) -bor (1L -shl 8) -bor (1L -shl 16) -bor (1L -shl 17) -bor (1L -shl 30) -bor (1L -shl 31)
        $l7c = (1L -shl 10) -bor (1L -shl 11)
        $l7dZen5 = 1L -shl 8
        $l71aZen5 = 1L -shl 4
        $ext1c = 1L -shl 5

        # Zen 4 (Ryzen 7 7800X3D): Family 25, lacks AVX-VNNI and AVX-512 VP2INTERSECT -> MUST fall back to larp.exe.
        $is7800x3d = Test-AmdZen5Features 'AuthenticAMD' 25 0xE7L $true $l1 $l7b $l7c 0L 0L $ext1c
        Assert-Equal $false $is7800x3d
        Assert-Equal (Join-Path $temp 'larp.exe') (Resolve-CpuBinary $temp '' $true $false $is7800x3d $false).Exe

        # Zen 5 (Ryzen 7 9800X3D): Family 26 + OS AVX-512 + XCR0 0xE7 + full ISA -> selects larp-znver5.exe.
        $is9800x3d = Test-AmdZen5Features 'AuthenticAMD' 26 0xE7L $true $l1 $l7b $l7c $l7dZen5 $l71aZen5 $ext1c
        Assert-Equal $true $is9800x3d
        Assert-Equal (Join-Path $temp 'larp-znver5.exe') (Resolve-CpuBinary $temp '' $true $false $is9800x3d $false).Exe

        # Zen 5 with OS XCR0 lacking AVX-512 (0x07) or OsAvx512=$false -> safe fallback to larp.exe.
        Assert-Equal $false (Test-AmdZen5Features 'AuthenticAMD' 26 0x07L $true $l1 $l7b $l7c $l7dZen5 $l71aZen5 $ext1c)
        Assert-Equal $false (Test-AmdZen5Features 'AuthenticAMD' 26 0xE7L $false $l1 $l7b $l7c $l7dZen5 $l71aZen5 $ext1c)
        # Missing AVX-VNNI or VP2INTERSECT even on Family 26 -> safe fallback to larp.exe.
        Assert-Equal $false (Test-AmdZen5Features 'AuthenticAMD' 26 0xE7L $true $l1 $l7b $l7c 0L $l71aZen5 $ext1c)
        Assert-Equal $false (Test-AmdZen5Features 'AuthenticAMD' 26 0xE7L $true $l1 $l7b $l7c $l7dZen5 0L $ext1c)
        # Unknown / Intel vendor -> safe fallback to larp.exe.
        $isUnknown = Test-AmdZen5Features '' 0 0L $false 0L 0L 0L 0L 0L 0L
        Assert-Equal $false $isUnknown
        Assert-Equal (Join-Path $temp 'larp.exe') (Resolve-CpuBinary $temp '' $true $false $isUnknown $false).Exe
        Assert-Equal $false (Test-AmdZen5Features 'GenuineIntel' 26 0xE7L $true $l1 $l7b $l7c $l7dZen5 $l71aZen5 $ext1c)
        # WMI string regex must no longer be used for Zen 5 CPU binary selection.
        Assert-Equal $false ($launch.Extent.Text.Contains('Family 26\b'))
    }

    Test-Case 'darner_mouse, vsync, no_tearing, and background_fps validate cleanly and respect env.ini (#48, #73, #31)' {
        . (Get-TestFunction $launch 'Set-DisplayAndInputEnvironment')
        foreach ($v in 'LARP_CONTROLS', 'LARP_VSYNC', 'LARP_NO_TEARING', 'LARP_UNFOCUSED_FPS') {
            [Environment]::SetEnvironmentVariable($v, $null)
        }
        # Packaged defaults leave all four env vars unset (zero impact on existing presets & automated benches).
        $def = Read-TestOptions $bundled
        Assert-Equal 'off' $def.Values['darner_mouse']
        Assert-Equal 'default' $def.Values['vsync']
        Assert-Equal 'default' $def.Values['no_tearing']
        Assert-Equal 'default' $def.Values['background_fps']
        Set-DisplayAndInputEnvironment $def.Values
        Assert-Equal $null $env:LARP_CONTROLS
        Assert-Equal $null $env:LARP_VSYNC
        Assert-Equal $null $env:LARP_NO_TEARING
        Assert-Equal $null $env:LARP_UNFOCUSED_FPS

        # Explicit options export LARP_CONTROLS=mnk, LARP_VSYNC, LARP_NO_TEARING, LARP_UNFOCUSED_FPS.
        [IO.File]::WriteAllLines($optsIni, @(
            'darner_mouse = on',
            'vsync = on',
            'no_tearing = on',
            'background_fps = 15'
        ))
        $onOpts = Read-TestOptions $optsIni
        Set-DisplayAndInputEnvironment $onOpts.Values
        Assert-Equal 'mnk' $env:LARP_CONTROLS
        Assert-Equal '1' $env:LARP_VSYNC
        Assert-Equal '1' $env:LARP_NO_TEARING
        Assert-Equal '15' $env:LARP_UNFOCUSED_FPS

        # Explicit off values export '0' (and darner_mouse = off leaves LARP_CONTROLS unset).
        foreach ($v in 'LARP_CONTROLS', 'LARP_VSYNC', 'LARP_NO_TEARING', 'LARP_UNFOCUSED_FPS') {
            [Environment]::SetEnvironmentVariable($v, $null)
        }
        [IO.File]::WriteAllLines($optsIni, @(
            'darner_mouse = off',
            'vsync = off',
            'no_tearing = off',
            'background_fps = off'
        ))
        $offOpts = Read-TestOptions $optsIni
        Set-DisplayAndInputEnvironment $offOpts.Values
        Assert-Equal $null $env:LARP_CONTROLS
        Assert-Equal '0' $env:LARP_VSYNC
        Assert-Equal '0' $env:LARP_NO_TEARING
        Assert-Equal '0' $env:LARP_UNFOCUSED_FPS

        # M5: shell LARP_CONTROLS override is preserved and not clobbered by darner_mouse = on.
        $env:LARP_CONTROLS = 'auto'
        Set-DisplayAndInputEnvironment $onOpts.Values
        Assert-Equal 'auto' $env:LARP_CONTROLS
        Assert-Equal $true ($launch.Extent.Text.Contains("'LARP_CONTROLS'"))

        # env.ini takes final precedence over options.ini and shell.
        Assert-Equal $true ($launch.Extent.Text.IndexOf('Set-DisplayAndInputEnvironment $opt') -lt $launch.Extent.Text.IndexOf('Set-EnvIni (Join-Path'))
        [IO.File]::WriteAllLines($envIni, @(
            'LARP_CONTROLS = pad',
            'LARP_VSYNC = 1',
            'LARP_NO_TEARING = 1',
            'LARP_UNFOCUSED_FPS = 30'
        ))
        Set-EnvIni $envIni
        Assert-Equal 'pad' $env:LARP_CONTROLS
        Assert-Equal '1' $env:LARP_VSYNC
        Assert-Equal '1' $env:LARP_NO_TEARING
        Assert-Equal '30' $env:LARP_UNFOCUSED_FPS
    }

    Test-Case 'launcher hides dead frame_pacing, strips unwired $dsLabels keys, fixes #66 copy, and exposes VRR/background options' {
        $text = $launcher.Extent.Text
        # Display tab exposes vsync, no_tearing, background_fps and hides frame_pacing / pacing_fps inside Start-Group.
        Assert-Equal $true ($text.Contains("Add-Choice 'vsync'"))
        Assert-Equal $true ($text.Contains("Add-Choice 'no_tearing'"))
        Assert-Equal $true ($text.Contains("Add-Choice 'background_fps'"))
        $dispStart = $text.IndexOf("Add-Choice 'background_fps'")
        $hiddenStart = $text.IndexOf('Start-Group', $dispStart)
        $hiddenStop = $text.IndexOf('Set-GroupVisible (Stop-Group) $false', $hiddenStart)
        $fpAt = $text.IndexOf("Add-Choice 'frame_pacing'", $dispStart)
        $pfAt = $text.IndexOf("Add-Choice 'pacing_fps'", $dispStart)
        Assert-Equal $true ($fpAt -gt $hiddenStart -and $fpAt -lt $hiddenStop)
        Assert-Equal $true ($pfAt -gt $hiddenStart -and $pfAt -lt $hiddenStop)
        # Wizard skips dead 'pacing' step.
        $wzOrderStmt = Get-TestStatement $launcher '^\$wzOrder ='
        Assert-Equal $false ($wzOrderStmt.ToString().Contains("'pacing'"))

        # $dsLabels keeps only the 6 wired DualSense keys and omits all 9 unwired keys (#19).
        $dsHash = $launcher.Find({
            param($node)
            $node -is [AssignmentStatementAst] -and $node.Left -is [VariableExpressionAst] -and $node.Left.VariablePath.UserPath -eq 'dsLabels'
        }, $true)
        $dsKeys = @([regex]::Matches($dsHash.Extent.Text, '(?m)^\s*([a-z0-9_]+)\s*=') | ForEach-Object { $_.Groups[1].Value })
        Assert-Equal 6 $dsKeys.Count
        foreach ($dead in @('ds_speed_limiter', 'ds_full_power', 'ds_touchpad', 'ds_pad', 'ds_ps5_drive', 'ds_haptics_layers', 'ds_haptics_band', 'ds_lightbar_idle', 'ds_create')) {
            Assert-Equal $false ($dsKeys -contains $dead)
        }
        Assert-Equal $false ($text.Contains('pad speaker'))

        # Misleading auto-switching button prompt copy (#66) is removed.
        Assert-Equal $false ($text.Contains('the button prompts follow the one you used last'))
        Assert-Equal $true ($text.Contains('Button prompt icons are chosen at startup'))
    }

    Test-Case 'opt-in default-OFF DLC toggles and owned_addons export LARP_OWNED only when set (#23)' {
        . (Get-TestFunction $launch 'Resolve-OwnedAddons')
        . (Get-TestFunction $launch 'Set-OwnedAddonsEnvironment')
        [Environment]::SetEnvironmentVariable('LARP_OWNED', $null)

        # Default packaged options never enable any DLC and leave LARP_OWNED unset.
        $def = Read-TestOptions $bundled
        Assert-Equal 'off' $def.Values['dlc_ultimate_edition']
        Assert-Equal 'off' $def.Values['dlc_vice_city_pack']
        Assert-Equal 'none' $def.Values['owned_addons']
        Set-OwnedAddonsEnvironment $def.Values
        Assert-Equal $null $env:LARP_OWNED

        # Individual toggles map to exact store product IDs.
        [IO.File]::WriteAllLines($optsIni, @('dlc_ultimate_edition = on'))
        Set-OwnedAddonsEnvironment (Read-TestOptions $optsIni).Values
        Assert-Equal '9PN4LLBR8RCH' $env:LARP_OWNED

        [Environment]::SetEnvironmentVariable('LARP_OWNED', $null)
        [IO.File]::WriteAllLines($optsIni, @('dlc_vice_city_pack = on'))
        Set-OwnedAddonsEnvironment (Read-TestOptions $optsIni).Values
        Assert-Equal '9PLVSSH8849X' $env:LARP_OWNED

        # Both toggles + lowercase/duplicate owned_addons deduplicate and uppercase cleanly.
        [Environment]::SetEnvironmentVariable('LARP_OWNED', $null)
        [IO.File]::WriteAllLines($optsIni, @(
            'dlc_ultimate_edition = on',
            'dlc_vice_city_pack = on',
            'owned_addons = 9pn4llbr8rch,9custom12345'
        ))
        Set-OwnedAddonsEnvironment (Read-TestOptions $optsIni).Values
        Assert-Equal '9PN4LLBR8RCH,9PLVSSH8849X,9CUSTOM12345' $env:LARP_OWNED

        # Shell LARP_OWNED is preserved and not overwritten by options.ini; env.ini still takes final precedence.
        $env:LARP_OWNED = '9SHELL000001'
        Set-OwnedAddonsEnvironment (Read-TestOptions $optsIni).Values
        Assert-Equal '9SHELL000001' $env:LARP_OWNED
        Assert-Equal $true ($launch.Extent.Text.IndexOf('Set-OwnedAddonsEnvironment $opt') -lt $launch.Extent.Text.IndexOf('Set-EnvIni (Join-Path'))
        [IO.File]::WriteAllText($envIni, 'LARP_OWNED = 9ENVINI00001')
        Set-EnvIni $envIni
        Assert-Equal '9ENVINI00001' $env:LARP_OWNED
        [IO.File]::WriteAllText($envIni, 'LARP_OWNED =')
        Set-EnvIni $envIni
        Assert-Equal $null $env:LARP_OWNED

        # UI controls default off/none and explain content must already exist in game files.
        $text = $launcher.Extent.Text
        Assert-Equal $true ($text.Contains("Add-Choice 'dlc_ultimate_edition'"))
        Assert-Equal $true ($text.Contains("Add-Choice 'dlc_vice_city_pack'"))
        Assert-Equal $true ($text.Contains("Add-Choice 'owned_addons'"))
        Assert-Equal $true ($text.Contains('Only activates content already in your game files'))
    }
} finally {
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
    Remove-Item -LiteralPath $temp -Recurse -Force
}

Write-Host "$passed launcher tests passed"
