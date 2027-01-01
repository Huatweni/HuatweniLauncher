# Credits and Build Lineage

## In memory of VODKA

VODKA has been discontinued. May it rest in peace.

[VODKA](https://git.gtahub.st/skuza/vodka) by skuza and its contributors was one of the two projects this launcher grew from. Its work is still in here: frame pacing, tire and footprint trails, rain that matches the sky, clean water history, Ultra ray-traced lighting, textures that arrive in the right order, steadier starts on PCs with little memory, and many crash fixes. Other ports carry its fixes too, and we keep finding them there.

To skuza and everyone who wrote code, tested builds or sent a log: thank you. You shared your work openly, and that is why it lives on. We will look after our part of it, and we shall go on.

The exact changes and their authors are listed under [VODKA](#vodka) below.

## Driving and rendering fixes

Thanks to the GPL contributors listed below. The 2.1.9 test series adapts the speed rule, rain and sky matching, water history isolation and Ultra GI restoration (#5188 and #5189) from VODKA 0.9.2. The full-resolution water dispatch follows Nerr f73e22b through aqu1nex #533. Rain builds on Enlil and @kGierek (#1652 and #2326) and [KetcappDev's MIT-licensed work](https://github.com/KetcappDev/Larp-Universal-Rain-Fix).

LarpCity v1.4-rc.3 contributed the empty viewport and scissor fix (#354), HUD transition handling (#152) and idle texture recovery (#576 and #640). Pina Colada v36 informed sun shadow controls and the road material correction. Crash guards and title fixes draw on GimzzyLarp #154, Palmline and PengVIn 0.3.1. The optional tiled strand buffer adapts Pina Colada v32 and VODKA #4261. The road and tiled hair changes are separate from test1.

## Darner

Thanks to [Darner](https://git.gtahub.st/TrustNo1/Darner) by TrustNo1 and its contributors (GPL-3.0-or-later). Version 2.1.9 adapts from its releases up to v2026.12.24.02:

- The guard that keeps the list of visible objects within its room, by grosterr (Darner #1183, VODKA #96), on the first guard by sanleesam (VODKA #3217).
- Frame generation waits for compute work on the picture it shows (`9f0b999b`).
- Large reflection passes run in parts (`299129fc` and `8a09eb4d`).
- The faster sun shadow program, by jstBRA (LarpCity #5603) and ly05010419 (VODKA #939), in the form Darner carries (`285f460c`). Its source is in `shaders/builtin`.

Version 2.2.1 adds the switches for the dark edges while aiming, the lens flare and the black bars in cutscenes from v2026.12.24.03. The first two go back to ZiZc3's VI-Patch.

The light of far street lamps in the standard engines is PandaChanMan's fix (#1221), which VODKA, Darner and our Beer RR engine carry too.

## Tequila, tequila-faster, Suspect and Darner in version 3.2.9

Version 3.2.9 adapts from [Tequila](https://github.com/recompdev/tequila) 1.1.0 by its contributors (GPL-3.0-or-later): many lighter shading programs, lamp shadows and gathered light that run beside other work, buffers that stay on cards of 8 GB, street lamps that light the road from afar, places that stay loaded, longer dot patterns, reflections without rays that were not traced, frames without decals that skip their picture, ground tiles that wait for each other, and four guards against crashes. Parts of these come, as Tequila names them, from **tequila-faster** by duck912, **EngineHook**, **LarpSandwich Native**, **Rum**, **PengVIn**, **crsN**, **manupa14**, **YourDevil54** and [Darner](https://git.gtahub.st/TrustNo1/Darner) (all GPL-3.0-or-later). The calmer reflections and the sun's shadows in rooms come from [Suspect](https://github.com/DKSus17/Suspect) 3.3.0 (GPL-3.0-or-later).

## Tequila in version 3.2.8

Version 3.2.8 adapts from [Tequila](https://github.com/Ememas07/tequila) 1.0.1 (rc1 and rc2) by its contributors (GPL-3.0-or-later): the time limit for texture uploads that are held back, the calmer rules of the graphics memory watch, the shaders that are loaded ahead beside new ones, the guards for vehicles, road junctions and slow frames, the light around goods on shelves, and the water steps that go by the clock. Parts of these come, as Tequila names them, from **LarpSandwich Native**, **EngineHook** and [Darner](https://git.gtahub.st/TrustNo1/Darner) (all GPL-3.0-or-later).

## Tequila in version 3.2.7

Version 3.2.7 adapts from [Tequila](https://github.com/recompdev/tequila) 1.0.0 by recompdev, Xmarc and its contributors (GPL-3.0-or-later): cheaper versions of 15 heavy shaders, texture levels that fade in, the shared limits for texture uploads while the camera turns, the watch over graphics memory, the pacing of frames by the limit's own clock, DLSS memory given back at a change, the finer change between near and far models, objects that fade in, and the controller improvements. Parts of these come, as Tequila names them, from **LarpSandwich Native** by MochaMishu and from [Darner](https://git.gtahub.st/TrustNo1/Darner) by TrustNo1 and its contributors (both GPL-3.0-or-later).

## Tequila in version 3.2.3

Version 3.2.3 adapts from [Tequila](https://github.com/recompdev/tequila) 0.8.3-rc2 by recompdev, Xmarc and its contributors (GPL-3.0-or-later): the shared end of the frame memory on PCs without Resizable BAR, the pacing of first texture uploads during play, and DLSS Frame Generation that stays on over camera cuts (with jorjanion, #18).

## Tequila, Vodka Continued, Suspect and Darner in version 3.2.0

Thanks to these GPL-3.0-or-later projects and their contributors. Version 3.2.0 adapts for the native renderer:

- From [Vodka Continued](https://codefloe.com/ClemEsBot1/vodka-continued) 1.1.3: the limit for heavy particle work by samblian (#25, found by firewaterburn12345), more DLSS sample positions by Logan, finn and sanjxz54 (#48), frame generation history by ERROR890 (#54), and the lock around the first use of a shader on NVIDIA cards (#132, reported by DistaNn).
- From Darner, carried by Vodka Continued: the wait for the frame memory at the start (`94172d25ee`) and the guard for a missing list in missions (`e9f9f3601c`), by trustno1-coder, brought there by Sanjxz.
- From [Suspect](https://github.com/DKSus17/Suspect) 3.0.1 by DKSus17: the Xbox vibration fix by trustno1-coder (Darner `adf0e7cc`), the guard for vehicle detail after long pauses by PengVIn (`789ee140`), and the second check for missing pack entries by Clancy and ka1qux.
- From Darner Native v2026.12.27.01: reflection tiles after a change of quality (man4red, VODKA), the guards for requests, uploads, shared shaders and world objects, and the placement of frame memory.
- From Darner Native v2026.12.28.01 by TrustNo1 and its contributors: the guard for early cutscene questions while the world loads, the release of ray tracing memory in the background, and the camera blur that mods choose (#1315).
- From [Suspect](https://github.com/DKSus17/Suspect) 3.1.1 by DKSus17: the ray-traced shadows of lamps (`f4a069e3`, `356524d6`).
- From [Tequila](https://github.com/recompdev/tequila) 0.8.2 by recompdev, Xmarc and its contributors: finer filtering of surfaces (after VK v0.9.2), road normals, fog columns, the change between far and near trees, bloom without broken values, work on mixed Intel cores, shorter waits for textures and smaller memory blocks (after Vodka Continued `0c36716`), and the quick check of raw buffers by Invis1ble-2 (`24f0cb42`).

## Pina Colada

Thanks to [Pina Colada](https://github.com/tobias77jo-pixel/pinacolada) and its upstream contributors (GPL-3.0). Version 2.1.5 adapts mesh pipeline work, video memory reservation and streaming priority from v2.PINA.32 (GimzzyLarp #164 and #155, larp-more-better #623).

Graphics fixes from v2.PINA.26 through v2.PINA.29 draw on larp-more-better #571, #552, #459 and #578. Frame generation, upscaling and sharpening changes through v2.PINA.32 draw on Darner (850db4ef), GimzzyLarp #118, mothercore (a6c4bc1) and Omega-VI (4bc5b51).

The material fix for distant windows and lights follows skuza-oss/VODKA #5124 (larp-ultimate v0.7, GPL-3.0) and extends it to two additional shaders.

Version 2.1.7 adapts further fixes from v2.PINA.33 through v2.PINA.36: distant windows by crsN, cables under an upscaler (larp-more-better #682), lane masks (larp-more-better #683 and #710), the first bind lock (Omega-VI 963bcdf), the check for a lost graphics card (Mothercore 2ed3694), the light meter guard (vicustom a05f503) and geometry upload checks.

Version 2.1.9 adapts from v2.PINA.42 and v2.PINA.43: table copies told apart by their views (from larp-more-better #779) and waiting for memory to commit (from VODKA #342).

## Tequila

### The native PC renderer

The native PC renderer **is Tequila's**, and since version 3.1.0 it is our only one. We thank [Tequila](https://github.com/recompdev/tequila) by **recompdev**, **Xmarc** and its contributors (GPL-3.0-or-later) for building it and sharing it openly. Our download is a changed build of [Tequila 0.8.0](https://github.com/recompdev/tequila/releases/tag/v0.8.0); the complete source is on our branch [native-3.2.9](https://github.com/Huatweni/HuatweniLauncher/tree/native-3.2.9), with Tequila's licence and its full list of credits (`ATTRIBUTION.md`).

It grew from these projects, all GPL-3.0-or-later, as Tequila names them:

- **Hustler** by CoinTosser: the game as a Windows program with its own Direct3D 12 renderer, input, sound and system parts, and the binding planner of its converter.
- **Darner** by TrustNo1 and C-GDev: the tools that make the program, the shader pack and the pipeline list from the player's own files, the return to the classic version, and most of the settings, DLSS, Ray Reconstruction, frame generation, Reflex, HDR and Frame Warp parts.
- **LarpSandwich Native** by MochaMishu: the idea of a list of often drawn pipelines, driver compile threads on one core, even steps between generated pictures, XeSS frame generation (by way of MrEikka's jaxe) and ordinary memory for cards without Resizable BAR.
- **VI-Ultrawide** by outcome: ultrawide support. **PadLights** by WaterFB: controller light colours. **VIrage**: the benchmark harness.
- **Ememas07**, **CubanLegend**, **Katkat95**, **moistman7**, **SPIN0ZAi** and the others Tequila lists for controller, launcher, frame rate and ultrawide work.
- [Opus](https://opus-codec.org/) 1.5.2 (BSD-3-Clause).

What we added: our menu, overlay, windows, sounds and theme, our mod menu, Discord status and key layout, the install button, and a shorter first start that makes the pipelines the game really draws with first and the rest after you close it.

### Ported parts

This part and the sections below also describe our older engines, Classic and Beer RR, which ended with version 3.0.1. We keep the thanks.

Version 3.0.0 brings Tequila's first person view (view angle, camera watch and the guard for quick changes) and its screenshot system to Classic, and takes its processor profiles for Intel's mixed cores and AMD's X3D. On NVIDIA cards, 74 of Classic's heaviest passes (lighting, reflections, fog, sharpening and the final picture) run Tequila's hand-made shaders; their sources are in `shaders/tequila`, unchanged, and `tools/tequila-shaders.py` builds them for this engine. Classic also holds the game's ticks the way Tequila does (`tickhold.rs`), which gives more frames than the driver's Reflex sleep with nearly the same input delay. The Runtimes page was checked against what Tequila's launcher shows.

Tequila also inspired the frame generation camera control and extra frame rate choices.

Thanks to [Tequila](https://github.com/recompdev/tequila) by recompdev and its contributors (GPL-3.0-or-later). Version 2.2.1 adapts from v0.6.0 the patience of the game's save while another program has its files open. The idea of the settings window with tabs in the game is theirs too; ours is our own code. The engine takes from it leaving out Reflex's sleep while unlocked DLSS frame generation runs, the steady edge of the sun's shadow, the guard for scripts that read a missing object (first in LinkoArts' fork and in VODKA v0.9.1) and the guard for the parachute mission. The places where the game chooses a tree's 3D model are from larp-more-better v0.8.1 as Tequila carries them; how far trees stay 3D models is our own work.

## LarpCity

Thanks to the [LarpCity larp contributors](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.4-rc.3) for v1.4-rc.3 (5b93652c714aeb6d8fda39e1b26be3501d85e054, GPL-3.0-or-later). See [LICENSE](LICENSE) for the license text.

On 22 December 2026 we adapted #537, #239 and the Streamline token cache from #374 for both standard engines and Beer RR. The standard engines also include #375, #675, #690 and Logan's texture recovery change #708.

Version 2.2.1 also takes from [v1.4-rc.4](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.4-rc.4) (GPL-3.0-or-later) the idea of leaving the lamps' screen shadows out behind an upscaler (#716).

## VODKA

Thanks to [VODKA](https://git.gtahub.st/skuza/vodka) and its contributors (GPL-3.0-or-later). Version 2.1.7 adapts from v0.9.1 (`b97d1a94`) and v0.9.2 (`330ec304`): realtime texture requests in submission order by @nvdw1 (#3791), the shared frame deadline and wait for buffer copies, the low memory fallback by @twinsticks (#19) and the reuse of decompression buffers by eyyun (LarpCity #1544).

The steady road surface under headlights in version 2.2.1 follows VODKA #1566.

The choice of the menu and the counter key in version 2.2.1 follows VODKA's. The wait for a free batch of jobs is from VODKA v0.9.0 (`d0f2baa81`) by @switchboy and @BigBungus1234.

## Included picture mods

**Welcome to Miami** 1.2 and **Vrais Logos Voitures** 2.2 are free fan-made mods by their own author. We do not distribute them: the launcher uses the author's original ZIP that you add, and runs the author's installer. Names and logos belong to their owners. Their archive reading comes from [vicerpf](https://github.com/0x000NULL/vicerpf) by Ethan Aldrich (MIT).

## Music

The startup sound and the loading song are taken from **Inner Light** by **Elderbrook and Bob Moses**. The startup sound is a three second cut from the instrumental version. Thank you for the music.

The two files, `bin/music/bootup.mp3` and `bin/music/loadingscreen.mp3`, are only in the downloads and not in this source code. The recordings and the song belong to their owners. They are not covered by the GPL, and nobody receives a licence to them through this project.

## Huatweni's Menu

Huatweni's Menu ships with the launcher. It is a renamed and themed build of [Kerosene](https://github.com/ACDevkit/Kerosene) 0.13.5 by ACDevkit and the Kerosene contributors (MIT), with one small change of ours (tools/release/menu/size_check_fix.py). It is loaded with ViceHook by Ethan Aldrich. Its Body Shape feature builds on work by KLVS and Z-ROX. License and third-party notices are included with the download.

## Launcher 2.2 integrations

- Adaptive frame pacing is adapted from VODKA v0.9.0, contribution #2566 by @MiB119 and LarpedChimera.
- The bounded archive read retry follows VODKA #4657 by @VGLALALA (@ddxsuperman), building on #2619 by Elijah-J.
- Raw mouse recovery after an overlay takes input follows VODKA #4069 by @Gaetarra.

## Launcher 2.0 integrations

- [VIrage](https://github.com/VIrage-bench/VIrage) by VIrage-bench provides repeatable benchmark routes and measurements.
- [VISE](https://github.com/letilav0/VISE) by letilav0 and contributors provides the optional script loader, Luau runtime integration and a separately selectable menu.
- [No Filter](https://github.com/keiranross/nofilter) and [Sorry Officer](https://github.com/keiranross/SorryOfficer) are optional VISE scripts by keiranross.

The launcher retrieves these components on demand from their release pages. Their respective licenses apply.

## Upstream foundation

This project is a branch from [larp-frontier](https://git.gtahub.st/cuddlyblanket/larp-frontier) from CuddlyBlanket on Forgejo (not on github, but it is GPL-3.0-or-later). It is specifically on the 0.6 branch and is trying to be compatible with the 0.6 launcher specifically from larp-frontier (`3355eda`). It includes the Xbox Series GDK loader, some host modules, a d3d12 translation layer and a shader compiler.

## Release chain from `larp-frontier` (`3355eda`) to `v0.6.3`

The larp-more-better repository is a set of larp-frontier changes recorded in a series of commits from the base 3355eda commit.

Every tagged release, the full engine source is committed at the root of the repository and the launcher source is at launcher/

The BUILD.txt file is a text file that is included in Windows archived files that details the engine commit and SHA256SUMS.txt is another text file that has checksums of binaries.

| Release | Engine / tag commit | Crates and paths | Recorded changes on top of `larp-frontier` (`3355eda`) |
|---|---|---|---|
| `v0.6.0` | `fe98c7b` | `crates/larp-gpu/`, `crates/larp-shader/`, `crates/larp-hle/`, `launcher/` | Parallel four-packfile `cache-v06` precompilation, 8 to 10 GB VRAM streaming cap with WDDM spill guard, planar and interior mirror constant-binding recovery (`#22`), free core placement on Intel hybrid CPUs (`f10205c`), DLAA mip-bias cap (`#46`, `ea948d4`), submerged-volume column-partition fix (`#90`, `moistman7`), native `5120x2160` ultrawide (`#124`, `33b5dfc`), and standalone Rust Desktop Launcher (`launcher/`) |
| `v0.6.1` | `5d9aea1` | `crates/larp-gpu/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Dedicated present-queue and 10-bit HDR10 Quick Side Panel and HUD rendering, wrapping menu navigation, `tree_tessellation_enabled` defaulting to `off` (`030a9dd`), and live presented FPS with active frame generator in the compact HUD (`04952d1`) |
| `v0.6.2` | `47542cc` (`a712fff`) | `crates/larp-shader/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Opt-in controller `Start+Select` chord (`a88b126`), live-lane gating and 32-bit tile-flag reads in the four tiled shadow classifiers (`490c1c5`), single-wave shared-memory merge barriers (`4d2ba45`), `LARP_TILED_SHADOWS=stripped` dispatch order (`cfdb762`), and `shader_replace = auto` (`406c3b8`) |
| `v0.6.3` | `5c6340c` (`e605cbd`) | `crates/larp-shader/src/emit/`, `crates/larp-gpu/src/perf_flags.rs`, `launcher/compat/v0.6/` | Zero bundled replacement shaders (`bin\shader-replace\` removed), native `CS_SortRayTiles` (`a1bf269d5b19f025`) and `b1317a69b11072be` radix-sort translation (`c4b86a9`, `64b80db`, verified with `zecadinha` and `skodar`), and conservative default-off `LARP_HEAP_PASS_CLAIM`, `LARP_DEEP_BARRIERS` and `LARP_COPY_BATCH_BARRIERS` across engine and launchers (`e605cbd`) |

## Reproducing a release from source

Building from source is possible but it does require some specific things:
windows 10 or 11 64 bit
Visual studio 2022 build tools with c++ support
The windows sdk
rust 1.98.1. You can pin this version in rust-toolchain.toml file.

It seems that the bin/larp.exe binary is built for x86-64-v3 with the dist Cargo profile and the bin/larp-znver5.exe is built with znver5 and the release-znver5 profile.

This file is used to ensure parity between launcher/compat/v0.6/ and Desktop Launcher settings as well as pinning engine shas.

```powershell
# 1. Verify workspace tests
cargo test --workspace --locked

# 2. Build bin\larp.exe (x86-64-v3 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --profile dist --locked --target x86_64-pc-windows-msvc -p larp

# 3. Build bin\larp-znver5.exe (AMD Zen 5 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=znver5"
cargo build --profile release-znver5 --locked --target x86_64-pc-windows-msvc -p larp

# 4. Test and build larp-launcher.exe
Set-Location launcher
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
cargo test --locked --release
cargo build --locked --release --target x86_64-pc-windows-msvc -p larp-launcher
```

## Third-party notices

See [`LICENSE`](LICENSE) for the `GPL-3.0-or-later` license text and [`packaging/frontier-launcher/THIRD-PARTY.txt`](packaging/frontier-launcher/THIRD-PARTY.txt) for unmodified redistributable runtime libraries, statically linked open-source libraries (`libdeflate` 1.27 under `MIT`, `libopus` 1.5.2 under `BSD-3-Clause`) and `RenoDX` (`MIT`, Carlos Lopez / `clshortfuse` and contributors).
