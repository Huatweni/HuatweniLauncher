<p align="center"><img src="launcher/apps/larp-launcher/assets/huatweni-full.png" alt="Huatweni Launcher" width="320"></p>

Huatweni Launcher is a native port launcher that combines the top popular Windows ports in one: **Tequila**, **Darner**, **Hustler**, **LarpSandwich Native**, **LarpCity**, **larp-more-better** and **VODKA**. Pick a quality preset, check your system and launch from one window. The installer includes the launcher and runtime support files, plus Huatweni's Menu. Bring your own legally obtained Xbox Series GDK game files.

[Download the Windows installer](https://github.com/Huatweni/HuatweniLauncher/releases/tag/v3.2.9) | [Release history](https://github.com/Huatweni/HuatweniLauncher/releases) | [Credits](CREDITS.md)

## Updating from 3.1.1 or older

Close the game, open the version menu at the bottom left and choose **Check for updates**. If your update feed is disabled, run the installer over your existing folder. Back up your settings and mods first.

Settings, saves, logs and shader caches now live together in **%APPDATA%\HuatweniLauncher**. When you update from 2.2.1 or older, the launcher copies your files on first start and leaves the originals in place. To keep everything beside the launcher instead, put an empty file called **portable.txt** next to it.

Version 3.2.9 brings more frames a second, calm street lamps at night, map invitations, gym sets and car choices that work with mouse and keyboard, and selected improvements from Tequila 1.1.0 and Suspect 3.3.0. Version 3.2.8 brought fast drives without short stops, a weapon wheel that works in cars, more keys to choose, and selected improvements from Tequila 1.0.1. Version 3.2.7 brought a Tab key that always opens the weapon wheel, textures and trees that change softly, and selected improvements from Tequila 1.0.0. Version 3.2.6 brought trees and bushes that no longer appear out of nowhere and a cinematic camera you can leave again. Version 3.2.5 brought natural water, visible falling rain, no more lines under moving cars, working map filters and mouse button pictures. Version 3.2.4 brought steering with the phone open, less ghosting behind cars and dry weather that stays dry. Version 3.2.3 brought clear reflections on metallic and chrome car paint, and the mouse buttons no longer drive the car. Version 3.2.2 repaired starting the game, which 3.2.1 refused. Version 3.2.1 repaired adding money and the car parts page in the F4 menu. Version 3.2.0 brought live statistics in the launcher, visible shader work after the game closes, clearer reflections on moving cars, sharper surfaces and more stability fixes. The game now runs as `huatweni.exe`. Since version 3.1.0 there is one renderer: the native one. Classic and Beer RR are gone, and their settings and presets move over by themselves. Coming from 3.0.1 or older, the first start prepares the shaders again. Older versions stay on the release page.

## Install and play

1. On 64-bit Windows with an NVIDIA RTX card, download **Huatweni-Launcher-Setup-3.2.9.exe** and **SHA256SUMS**. Run the command below in PowerShell in your download folder. Check that the hash matches the installer entry before opening it.
2. Run setup. Choose a writable folder separate from your game files. If setup misses your game, browse to the folder containing `MicrosoftGame.config`.
3. Open **Huatweni Launcher** and click **Play**. The launcher downloads and checks the renderer when it is missing. The first start takes several minutes while your PC prepares the shaders from your own game files; two cats walk along the bar. To do that without starting the game, use the arrow beside Play.

~~~powershell
Get-FileHash .\Huatweni-Launcher-Setup-3.2.9.exe -Algorithm SHA256
~~~

For an upgrade, close the game and launcher, back up your installation and select the existing launcher folder in setup. Setup keeps your configuration and creates a backup under **settings-backup**. Click the version at the bottom left for updates, release notes and older versions. Keep your backup if you plan to downgrade.

## Home

Start with the preset recommended for your hardware. If busy scenes stutter, try one level lower before changing individual settings.

| Preset | Starting point |
| --- | --- |
| Low End PC | Lower memory use on 6-8 GB graphics cards |
| Xbox Series S | A conservative 30 fps target |
| Xbox Series X | More detail at a 30 fps target |
| PS5 Pro | Highest detail with DLSS ray reconstruction on supported hardware |

Save settings under your own name, switch between profiles or delete old ones. Export writes a TOML file to **presets\exported**. To transfer a preset, put the file in **presets\import** on the other PC and use **Import**. Hardware recommendations and frame rates are estimates.

## Settings

Every setting has a short line that says what it does, and the panel beside the list says what it costs. **Upscaling** holds DLSS, FSR, XeSS and frame generation, **Graphics** the picture and distances, **Display** the window, frame rate and HDR. **Controls** covers key bindings and controllers, **Interface** themes and the counter, **Sound** the sound, **Expert** rarely needed switches, and **Tools** the Steam entry, shader cache, earlier settings and bug reports. **Find a setting** searches all of them.

## Frame generation

Start with frame generation off and choose a preset that keeps normal gameplay smooth. Generated frames can make motion look smoother, but input still depends on the real frame rate.

- **RTX 20 and 30 series** select the optional MFG Unlocker download during setup for DLSS frame generation. Setup checks the download against a pinned SHA-256 hash. The ZIPs omit this component.
- **RTX 40 and 50 series** use the built-in DLSS frame generation path. No separate unlocker download is needed.

Check **System > Runtimes** and **Overview**, then restart the game after changing the upscaler or frame generation. If motion looks unstable, compare the same scene with frame generation off.

## The renderer

The native renderer makes a Windows program from your own copy of the game and runs that. It combines work from several popular Windows ports: the base is [Tequila](https://github.com/recompdev/tequila), which itself grew from Hustler, Darner and LarpSandwich Native. On top come more fixes and features from Darner and LarpCity, and our own menu, overlay and settings.

- **For NVIDIA RTX cards.** Other cards are not tested.
- It needs about 11 GB of free space for the prepared shaders.
- It is a separate download, `huatweni-native.exe`, which the launcher fetches for you and checks against a pinned SHA-256 hash.
- If it cannot start, the launcher tells you why and keeps the log.

Thank you to everyone behind these ports: **recompdev**, **Xmarc** and all Tequila contributors, **CoinTosser** (Hustler), **TrustNo1** and **C-GDev** (Darner), **MochaMishu** (LarpSandwich Native) and the **LarpCity** contributors. See the [credits](CREDITS.md).

## Huatweni's Menu

Huatweni's Menu ships with the launcher: Setup, the full ZIP and the update ZIP all include it, and it is on by default. In the game, press **F4**, or hold **RB** and press **D-pad left** on a controller. It is built on [Kerosene](CREDITS.md) and follows your launcher theme.

To turn it off, close the game, open **MODS** and switch off **Huatweni's Menu**. Your choice is kept through updates. If you prefer VISE's menu, install VISE from **Catalog** and switch on **VISE menu**. Both use F4, so only one is on at a time: switching one on switches the other off.

| Category | What you can do |
| --- | --- |
| Player | God mode, invisibility, noclip, health and armour, wanted level, training stats and cash |
| Character | Model changer, wardrobe, saved outfits and looks, face and body appearance |
| Weapons | Give and customize weapons, loadouts, infinite ammo, no reload or recoil, special gun modes |
| Vehicles | Spawn and save vehicles, paint, parts and upgrades, repair, handling and auto drive |
| Teleport | Waypoint and place lists, saved positions and undo |
| World | Weather, time, game speed, gravity, traffic and pedestrians, effects such as meteor showers |
| Peds | Spawn people and animals, bodyguards, animations and scenarios |
| Objects | Object browser and spawner, placing and attaching objects |
| Camera and overlays | Freecam, first person, ped and vehicle markers, radar |
| Settings | Hotkeys and controller combos, favorites, themes, size and position, language |

The menu is available in English, German, Spanish (Mexico), French, Polish, Portuguese (Brazil), Russian, Turkish and Simplified Chinese. Some options depend on your game build. Mods change how the game behaves, so back up your save before experimenting.

## Mods

**Catalog** offers VISE and two Luau scripts, No Filter and Sorry Officer. Install VISE before the scripts. VISE's own menu is optional and defaults to off for new installations. Install only software you trust. Mods run with your account's permissions when you play.

Downloads use HTTPS and a pinned SHA-256 digest. The launcher stages each file in quarantine and checks it before installation. This verifies the release bytes. It cannot guarantee that third-party code is safe or compatible with your build.

**Included** holds Huatweni's Menu and two picture mods, **Welcome to Miami** and **Vrais Logos Voitures**, which show real brands in the city and on cars. They are on by default, and each has its own switch. Their files are not part of our download: put the author's original ZIP (Welcome-to-Miami-1.2.zip, Vrais-Logos-Voitures-2.2.zip) into a folder called **mod-packages** beside the launcher. The launcher checks the file and prepares the mod from your own game in a few minutes. This needs up to 15 GB of free space for both, and your game files stay unchanged.

**Installed** lists managed mods and local files. Use the switch to disable a managed mod or select **Uninstall** and confirm. Disable scripts before removing VISE. Close the game before changing mods. The launcher keeps verified packages in **mods\.managed** and installs VISE beside the engine in **bin**. Hand-installed plugins remain under your control. Back up any existing loader before switching.

## System

- **Overview** shows hardware, driver and Windows details alongside readiness checks.
- **Runtimes** lists every component with its version and what it is for, and offers downloads for missing ones. **Recheck** looks again.
- **Benchmarking** downloads VIrage on first use. Choose a track and compare runs with the same route, time of day and resolution. Results go to **logs\benchmarks**.
- **Logs** exports up to 200 recent session summaries as text. Review paths and personal details before sharing a report.

## Known bugs

- Changing graphics options during play can cause a large, lasting frame rate drop. Quick changes are now applied one reset at a time. If it still happens, restart the game. Upscaler changes apply at the next start.
- Frame generation can show artifacts or briefly stop after a long hitch.
- Dense areas can stutter when video memory runs low. Reusable texture space is now counted, which should reduce repeated reloading. The cause of texture pop-in is still unknown.
- Some 8 GB cards have reported GPU timeouts. The cause is not confirmed.
- A mod menu may not open. Check under **MODS** that the one you want is switched on. A different VISE version copied in by hand can still block another loader, so back up hand-installed plugins before changing them.

## Troubleshooting

If the launcher opens read-only, run `.\huatweni-launcher.exe --inventory` from its folder in PowerShell. Look for **Verified**. If verification fails, rerun the installer. For missing VCRUNTIME140 or MSVCP140 files, repair the [Visual C++ x64 Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe).

The launcher can show its own Discord status. Turn it off in **Settings > Tools > Discord status**.

## License and credits

Huatweni Launcher combines several open-source Windows ports. The renderer is a changed build of [Tequila](https://github.com/recompdev/tequila) with fixes and features from other ports. The launcher is built on [larp-more-better](https://github.com/larp-more-better/larp-more-better) and VODKA. VODKA has been discontinued: thank you to skuza and everyone who worked on it. Read [our tribute](CREDITS.md#in-memory-of-vodka). See the [license](LICENSE), [credits and third-party notices](CREDITS.md) and corresponding release tag for source. Third-party components have their own terms.

This unofficial project is independent of the game developer, publisher, Microsoft and Xbox. All trademarks belong to their owners.
