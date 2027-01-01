# Package an installed build for GitHub Releases. No network operations.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$InstallDir,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+(-(TEST|rc\.)\d+)?$')][string]$Version,
    [string]$OutputRoot = "$HOME\Huatweni-Releases",
    # Staged menu payload, with paths relative to this directory. Defaults to InstallDir.
    [string]$MenuRoot,
    # Optional: installer built by tools/installer (Setup.exe). Copied as Huatweni-Launcher-Setup-<Version>.exe.
    [string]$SetupExe,
    # Assemble Setup from the exact full archive before writing SHA256SUMS.
    [switch]$BuildSetup,
    # Public Discord Application ID for the shipped presence ini (not a secret). Default: read from the
    # installed mods/HuatweniPresence.ini. The ID is never stored in git.
    [ValidatePattern('^(\d{17,20})?$')][string]$DiscordClientId
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
if ($BuildSetup -and $SetupExe) { throw 'Use -BuildSetup or -SetupExe individually.' }
$Version = $Version.ToUpperInvariant().Replace('-RC.', '-rc.')
$root = (Get-Item -LiteralPath $InstallDir).FullName
$entries = 'huatweni-launcher.exe','bin/version.json'
foreach ($name in $entries) {
    $file = Get-Item -LiteralPath (Join-Path $root $name)
    if ($file.PSIsContainer -or !$file.Length -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a nonempty regular file for $name"
    }
}
# Runtime support files bundled into the FULL zip so a first-time user needs no separate upstream download.
# Explicit allow-list (no wildcards over logs/settings). Licence notices in bin/legal and bin/streamline ship with the DLLs.
$runtimeFiles = @(
    'bin/msvcp140.dll','bin/vcruntime140.dll','bin/vcruntime140_1.dll','bin/SDL3.dll',
    'bin/shader_tune_table.json','bin/D3D12/D3D12Core.dll','bin/dlss/nvngx_dlssd.dll',
    'bin/fsr/amd_fidelityfx_framegeneration_dx12.dll','bin/fsr/amd_fidelityfx_loader_dx12.dll','bin/fsr/amd_fidelityfx_upscaler_dx12.dll',
    'bin/legal/LICENSE.txt','bin/legal/THIRD-PARTY.txt',
    'bin/presets/classic.ini','bin/presets/default.ini','bin/presets/vodka.ini','bin/shader-replace/MANIFEST.json',
    'bin/streamline/license.txt','bin/streamline/nis.license.txt','bin/streamline/nvngx_dlss.dll','bin/streamline/nvngx_dlss.license.txt',
    'bin/streamline/nvngx_dlssg.dll','bin/streamline/reflex.license.txt','bin/streamline/sl.common.dll','bin/streamline/sl.dlss.dll',
    'bin/streamline/sl.dlss_g.dll','bin/streamline/sl.interposer.dll','bin/streamline/sl.pcl.dll','bin/streamline/sl.reflex.dll'
)
# Stage the unmodified Intel XeSS SDK 3.0.2 binaries and notice under bin/xess.
# https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip
$xessHashes = [ordered]@{
    'bin/xess/libxess.dll' = '251659DD84A3E84DE67C886A4186E01F3ECA49B00641906FE38BB6B807E5D5B7'
    'bin/xess/libxess_fg.dll' = 'EC5E0C65E075570C6EDE72618BB666D0BE0C2E10B2EA9762C0FE8CB8E375AB27'
    'bin/xess/libxell.dll' = 'D2030DCD694FDA8F2EC7E044B13E6DB8F0B56D4BA9113A5EFAD334E3F3DED8C7'
    'bin/xess/LICENSE.txt' = '784BE42C39A4A4D03CF85D88E15E59D75828FCA773CE45B8DBFFFBD7EAF208DF'
}
foreach ($name in $xessHashes.Keys) {
    $hash = (Get-FileHash -LiteralPath (Join-Path $root $name) -Algorithm SHA256).Hash
    if ($hash -ne $xessHashes[$name]) { throw "Intel XeSS SDK 3.0.2 hash mismatch for $name" }
    $runtimeFiles += $name
}
# The two songs the launcher copies to sfx when they are missing there (gui/music.rs). They are not in
# git. Exactly these files: personal songs are never packaged.
$musicHashes = [ordered]@{
    'bin/music/bootup.mp3' = '946BFE399ED3EE1397811F28372DCE9E851C528A4E52396C6A83958F9CA51F76'
    'bin/music/loadingscreen.mp3' = '464CF56988D37ABB56C21A7A4C854E8146B6A5A94D2F718032B61D2DFE95D3B6'
}
foreach ($name in $musicHashes.Keys) {
    $hash = (Get-FileHash -LiteralPath (Join-Path $root $name) -Algorithm SHA256).Hash
    if ($hash -ne $musicHashes[$name]) { throw "Song hash mismatch for $name" }
    $entries += $name
}
foreach ($name in ($entries + $runtimeFiles)) {
    if ($name -match '\.(mp3|wav|ogg|flac|m4a)$' -and !$musicHashes.Contains($name)) { throw "Unexpected audio file: $name" }
}
# Hard exclusions: never ship user data, game files, logs, settings or private config.
$forbidden = '(^|/)(data|game|logs|sfx|personal-presets|settings-backup|saves|screenshots|bug_pictures|research|keybinds)/|\.log$|\.lock$|(^|/)lmb\.toml$|\.(pak|rpf|xvd|xcrd)$|HANDOFF'
foreach ($name in $runtimeFiles) {
    if ($name -match $forbidden) { throw "Forbidden path in runtime list: $name" }
    $file = Get-Item -LiteralPath (Join-Path $root $name)
    if ($file.PSIsContainer -or !$file.Length -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a nonempty regular file for $name"
    }
}
# Freeze the verified bytes for both archives. Never enumerate an installed mods directory.
if (!$MenuRoot) { $MenuRoot = $root }
$menu = [ordered]@{}
$manifestPath = Join-Path $PSScriptRoot 'huatweni-menu.json'
foreach ($item in (Get-Content -Raw -LiteralPath $manifestPath -Encoding UTF8 | ConvertFrom-Json)) {
    $name = [string]$item.path
    if ($name -match $forbidden -or $name -match '(^|/)\.{1,2}(/|$)|[\\:]|//|[. ](/|$)' -or
        $name -cnotmatch '^mods/(HuatweniMenu\.asi|ViceHook\.dll|HuatweniMenu/.+)$' -or $menu.Contains($name)) {
        throw "Forbidden or duplicate menu path: $name"
    }
    # Our own look of the menu (theme, header, English texts) is in git beside this script.
    $path = Join-Path $MenuRoot $name
    if ($name.StartsWith('mods/HuatweniMenu/')) {
        $own = Join-Path $PSScriptRoot ('menu/' + $name.Substring(18))
        if (Test-Path -LiteralPath $own -PathType Leaf) { $path = $own }
    }
    $file = Get-Item -LiteralPath $path
    if ($file.PSIsContainer -or !$file.Length -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a nonempty regular file for $name"
    }
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $stream = [IO.MemoryStream]::new($bytes, $false)
    try { $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
    finally { $stream.Dispose() }
    if ($hash -ne [string]$item.sha256) { throw "Menu SHA-256 mismatch: $name" }
    $menu[$name] = $bytes
}
foreach ($name in 'mods/HuatweniMenu.asi','mods/ViceHook.dll') {
    if (!$menu.Contains($name)) { throw "Menu manifest missing $name" }
}
foreach ($notice in 'Kerosene-LICENSE.txt','Kerosene-THIRD-PARTY.txt','ViceHook-LICENSE.txt','ViceHook-NOTICE.md') {
    $menu["bin/legal/$notice"] = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot "legal/$notice"))
}
function Add-MenuFiles($Archive, [switch]$Update) {
    foreach ($name in $menu.Keys) {
        # The 2.1.2 updater overwrites existing files, including customized themes.
        $dest = $name
        if ($Update -and $name -eq 'mods/HuatweniMenu/themes/huatweni.ini') { $dest += '.stock' }
        $stream = $Archive.CreateEntry($dest).Open()
        try { $stream.Write($menu[$name], 0, $menu[$name].Length) }
        finally { $stream.Dispose() }
    }
}
# Full install ZIP also carries the Discord presence plugin and a clean settings file.
$plugin = 'mods/HuatweniPresence.asi'
$iniSrc = Join-Path $root 'mods/HuatweniPresence.ini'
$hasPlugin = (Test-Path -LiteralPath (Join-Path $root $plugin)) -and (Test-Path -LiteralPath $iniSrc)
$iniText = $null
if ($hasPlugin) {
    # Generate a fixed-default ini that carries only the public Application ID (owner-approved to ship).
    if (!$DiscordClientId) {
        $m = Select-String -LiteralPath $iniSrc -Pattern '^\s*client_id\s*=\s*(\S*)\s*$' | Select-Object -First 1
        if ($m) { $DiscordClientId = $m.Matches[0].Groups[1].Value }
    }
    if ($DiscordClientId -notmatch '^\d{17,20}$') {
        throw "No valid Discord client_id found in $iniSrc; pass -DiscordClientId <public Application ID>"
    }
    $iniText = @(
        '; Huatweni Presence: Discord Rich Presence for Huatweni Launcher.'
        '; Turn Discord presence off in Settings > Tools > Discord status. Never put a token or secret here.'
        '[presence]'
        "client_id=$DiscordClientId"
        'large_image=logo'
        'large_text=Huatweni Launcher'
        'show_location=1'
        'mode=full'
    ) -join "`r`n"
    $iniText += "`r`n"
}
# The engine uses "version" for its compatibility checks. Keep the launcher version separate.
function Add-ReleaseEntry($Archive, $Name) {
    $source = Join-Path $root $Name
    if ($Name -ne 'bin/version.json') {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($Archive, $source, $Name)
        return
    }
    $manifest = Get-Content -Raw -LiteralPath $source | ConvertFrom-Json
    $manifest | Add-Member -NotePropertyName launcher_version -NotePropertyValue $Version -Force
    $entry = $Archive.CreateEntry($Name)
    $writer = [IO.StreamWriter]::new($entry.Open(), [Text.UTF8Encoding]::new($false))
    try { $writer.Write(($manifest | ConvertTo-Json -Depth 16).Replace("`r`n", "`n") + "`n") }
    finally { $writer.Dispose() }
}
# A fresh directory keeps the checksum paired with exactly one archive.
$dir = (New-Item -ItemType Directory -Path (Join-Path $OutputRoot $Version)).FullName
$base = "Huatweni-Launcher-$Version.zip"
$zip = Join-Path $dir $base
$archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
try {
    Add-MenuFiles $archive -Update
    foreach ($name in $entries) {
        Add-ReleaseEntry $archive $name
    }
    # Without its ini (never in the update) the plug-in stays off, so nobody gets Discord status by updating.
    if ($hasPlugin) { Add-ReleaseEntry $archive $plugin }
} finally {
    $archive.Dispose()
}
$sumLines = "$((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant())  $base`n"
$fullBase = "Huatweni-Launcher-$Version-full.zip"
if ($hasPlugin) {
    $fullZip = Join-Path $dir $fullBase
    $archive = [IO.Compression.ZipFile]::Open($fullZip, 'Create')
    try {
        foreach ($name in ($entries + $runtimeFiles + $plugin)) {
            Add-ReleaseEntry $archive $name
        }
        Add-MenuFiles $archive
        $nt = @(
            'Huatweni Launcher - bundled runtime notice'
            '=========================================='
            'This full ZIP bundles the runtime support files so no separate download is needed.'
            'It is built on larp-more-better (GPL-3.0-or-later): https://github.com/larp-more-better/larp-more-better'
            'and VODKA: https://github.com/skuza-oss/vodka'
            'Our corresponding source (launcher, packaging, dated changes): https://github.com/Huatweni/HuatweniLauncher'
            'Each release also attaches its source ZIP.'
            ''
            'Bundled third-party files keep their makers'' licences; see bin\legal\THIRD-PARTY.txt and bin\streamline\*license*.txt.'
            'Huatweni''s Menu and ViceHook are included. See bin/legal/Kerosene-* and bin/legal/ViceHook-* for credits and terms.'
            'Intel XeSS SDK 3.0.2 binaries and Intel Simplified Software License are in bin\xess (LICENSE.txt).'
            'CORRECTION to THIRD-PARTY.txt: the AMD FidelityFX DLLs in bin\fsr are signed binaries under the AMD FidelityFX binary terms, not plain MIT:'
            'https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/main/docs/license.md'
            ''
            'Frame generation on RTX 20/30: Setup offers a separate download of MFG Unlocker 1.7.3 by dashdogy.'
            'The ZIP contains no unlocker. Setup verifies the file before installing it in bin\mfg.'
            'Project notice: https://github.com/dashdogy/MFG-Unlocker/blob/v1.7.3/NOTICE.md'
            '  Check its SHA256: AE31D1D40AD47C017E7A61C94B40EE828475EBC544BF4A84711C70B7FA46DB7C'
            '  The upstream larp-more-better launcher installs this file separately (it is not in its release ZIP); its v0.8.1 source, launcher/apps/larp-launcher/src/mfg_unlocker.rs, uses the same hash.'
            '  Use it at your own risk and follow its own terms.'
            'Without it: the launcher and game still run; frame generation through the unlocker stays off.'
        ) -join "`r`n"
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $archive, (Join-Path $PSScriptRoot 'legal/AMD-FidelityFX.txt'), 'bin/legal/AMD-FidelityFX.txt')
        $e = $archive.CreateEntry('bin/legal/HUATWENI-BUNDLE-NOTICE.txt')
        $w = New-Object IO.StreamWriter($e.Open(), (New-Object Text.UTF8Encoding($false)))
        $w.Write($nt + "`r`n"); $w.Dispose()
        $e = $archive.CreateEntry('mods/HuatweniPresence.ini')
        $w = New-Object IO.StreamWriter($e.Open(), (New-Object Text.UTF8Encoding($false)))
        $w.Write($iniText); $w.Dispose()
    } finally {
        $archive.Dispose()
    }
    $sumLines += "$((Get-FileHash -LiteralPath $fullZip -Algorithm SHA256).Hash.ToLowerInvariant())  $fullBase`n"
}
if ($BuildSetup) {
    if (!$hasPlugin) { throw 'Building Setup requires the full runtime bundle and Discord plugin.' }
    $builder = Join-Path $PSScriptRoot '..\installer\build-setup.ps1'
    $built = & $builder -Payload $fullZip -Version $Version -Out $dir
    $SetupExe = (Join-Path $dir "Huatweni-Launcher-Setup-$Version.exe")
}
if ($SetupExe) {
    $setupItem = Get-Item -LiteralPath $SetupExe
    if ($setupItem.PSIsContainer -or !$setupItem.Length) { throw "Expected a nonempty setup file: $SetupExe" }
    $setupBase = "Huatweni-Launcher-Setup-$Version.exe"
    if (!$BuildSetup) { Copy-Item -LiteralPath $setupItem.FullName -Destination (Join-Path $dir $setupBase) -Force }
    $sumLines += "$((Get-FileHash -LiteralPath (Join-Path $dir $setupBase) -Algorithm SHA256).Hash.ToLowerInvariant())  $setupBase`n"
}
$sums = Join-Path $dir SHA256SUMS
[IO.File]::WriteAllText($sums, $sumLines, [Text.Encoding]::ASCII)
$notes = Join-Path $dir release-notes.md
$channel = if ($Version.Contains('-')) { 'Experimental prerelease' } else { 'Stable release' }
if ($hasPlugin) {
    $dl = "Use $fullBase for a complete portable install or $base to update an existing full install."
    $dp = "The launcher can show its own Discord status. Turn it off in Settings > Tools > Discord status."
    $setup = "First-time setup (full ZIP): 1) Extract the -full ZIP to a new folder. 2) Run huatweni-launcher.exe. 3) Point it at your own legally obtained game files. No separate runtime download is needed. Updating an existing complete install: extract the small ZIP over it, then check with: huatweni-launcher.exe --inventory (should report Verified)."
    if ($SetupExe) {
        $setup = "Run $setupBase and select the folder for your launcher. Point the launcher at your own game files. To update an existing installation, choose its current folder."
    }
    $fgText = "On RTX 20 and 30 series cards, Setup offers a separate SHA-256 verified download of MFG Unlocker. Both ZIPs exclude it. RTX 40 and 50 series cards use built-in support."
} else {
    $dl = "Downloads: $base is an update package (launcher, Huatweni's Menu and ViceHook). It does not include the runtime support files; use a full install ZIP for a first-time setup."
    $dp = "This package does not include the Discord presence plugin."
    $setup = "Setup: this ZIP is an update package only. It needs an existing complete install. Extract it over that install, then check with: huatweni-launcher.exe --inventory (should report Verified)."
    $fgText = ""
}
@(
    "## Huatweni Launcher $Version"
    ""
    "$channel."
    ""
    # Short public notes of this version. Older ones are on the release page and in the history of this file.
    if ($Version -eq '3.2.9') {
        "## Changes since 3.2.8"
        ""
        "- More frames a second: about 10 percent more on an RTX 3080, and about 12 percent more with its memory limited like an 8 GB card."
        "- The glow around street lamps is much calmer at night."
        "- Fewer flashes in the dark: ground tiles, small lights, glass, reflections and far trees are calmer."
        "- Street lamps light the road from far away."
        "- Invite your partner to a mission from the map: hold the key shown on the card."
        "- Space works when you choose a car, and sets in the gym work with both mouse buttons held."
        "- Cleaning up memory fails far less in long sessions, and there are five more guards against rare crashes."
        "- Selected improvements come from Tequila 1.1.0 and Suspect 3.3.0."
        ""
        "## Also new since 3.2.7"
        ""
        "- Fast driving no longer makes the game stop for short moments while textures load, and they arrive in time again."
        "- Trees keep their detailed leaves when something passes in front of them, and close trees get their full shape earlier."
        "- Hold Tab in a car or on foot for the weapon wheel and point with the mouse."
        "- You can walk in every direction while you are on the phone."
        "- More actions have their own key in the launcher: the buttons of the map's cards, walking, steering, pool and weapon slots."
        "- Materials that are likely to come next are loaded ahead of time."
        "- Two rare crashes with vehicles and one after clearing the wanted level are fixed."
        "- Selected improvements come from Tequila 1.0.1."
        ""
        "## Also new since 3.2.6"
        ""
        "- Tab opens the weapon wheel again when a weapon lies on the ground. Picking it up or swapping it stays on its own key."
        "- Textures get sharper softly instead of from one moment to the next, and quick camera turns load them in small portions."
        "- Trees, plants and objects change over in finer steps, and objects that load nearby fade in."
        "- Fifteen heavy parts of the picture are drawn with less work for the graphics card."
        "- Graphics memory is watched more closely, for fewer short stops when it gets full."
        "- Changing the resolution or the upscaler takes less time and gives its memory back."
        "- Controllers through Steam are recognised as what they are, and an idle controller costs less processor work."
        "- Selected improvements come from Tequila 1.0.0."
        ""
        "## Also new since 3.2.5"
        ""
        "- The cinematic camera in cars and on bikes can be left again with Z or Escape."
        "- Bushes and trees at the roadside no longer appear out of nowhere: they are there from afar."
        "- Trees change over from far to near softly instead of from one moment to the next."
        ""
        "## Also new since 3.2.4"
        ""
        "- The sea and other water mirror the sky again instead of looking black and green."
        "- The thin bright lines in the shadow under a moving car are gone with DLSS."
        "- Falling rain is visible again with DLSS, and easier to see with FSR and XeSS."
        "- The filter menu on the map answers short presses of the arrow keys."
        "- Keys chosen in the launcher now all work in the game, also those on the number pad."
        "- Key hints and menus show a small mouse with the left, right or middle button lit."
        "- The city and car logo mods repair missing files, and the launcher says why a mod could not be set up."
        ""
        "## Also new since 3.2.3"
        ""
        "- You can steer your car again while the phone is open or ringing. In a vehicle the Left and Right arrow keys move through the phone, on foot A and D do."
        "- The rain fix no longer brings rain into weather that is meant to be dry."
        "- Rain fix and Weather fix are back as switches, under Graphics, Effects."
        "- Less ghosting on the road under and behind your car in the shade: ground the car has just uncovered gets smooth light instead of dark specks that smear."
        ""
        "## Also new since 3.2.2"
        ""
        "- The left and right mouse buttons no longer make a car drive forward or backward. W and S drive, the mouse aims and shoots."
        "- Metallic and chrome car paint shows clear reflections instead of a foggy film."
        "- New textures are loaded in small portions while you play, for fewer short stops."
        "- On PCs without Resizable BAR, the game no longer keeps a second copy of part of each frame's data in memory."
        "- DLSS Frame Generation stays on when the camera cuts."
        ""
        "## Also new since 3.2.1"
        ""
        "- The game starts again. Version 3.2.1 stopped at Play with the message: Native manifest mismatch. Update needed."
        ""
        "## Also new since 3.2.0"
        ""
        "- Huatweni's Menu (F4) no longer says that your game version is wrong when you add money. Cash and BuckMe work again."
        "- The same wrong message is gone from the menu's pages for car parts, body shape, looks, carrying and first person."
        ""
        "The file huatweni-native.exe below is the renderer. The launcher downloads and checks it for you."
        ""
        "[Launcher source](https://github.com/Huatweni/HuatweniLauncher/tree/v$Version) | [Renderer source](https://github.com/Huatweni/HuatweniLauncher/tree/native-3.2.9)"
        ""
        "## Installation"
        ""
    }
    $setup
    ""
    $dl
    ""
    $dp
    ""
    $fgText
) | Set-Content -LiteralPath $notes -Encoding ASCII
Get-ChildItem -LiteralPath $dir
