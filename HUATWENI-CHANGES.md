# What Huatweni Launcher changes in Tequila 0.7.1

Licence: GPL-3.0-or-later, as Tequila. Build: `scripts/build-huatweni.ps1 -TargetDir <folder>`.

**Since 3.0.0 (27 December 2026)** distances, plants, the sun's shadows and all shader programs are Tequila 0.7.1's own. What we had changed there
(marked *extra* below) comes only with `HUATWENI_EXTRAS=1`, or one part of it where one of its own variables is set (`LARP_CSM_*`, `LARP_OBJECT_*`,
`LARP_GRASS_DISTANCE`, `LARP_PLANT_*`; 0 counts as not set). Going from one to the other makes only the seven programs concerned again. Also new: one short
line under the percentage while shaders are made, the counter and the menu in the launcher's new colours and lettering, and the icon and the title of
the game's window from `HUATWENI_GAME_ICON` and `HUATWENI_GAME_TITLE` when the program is built (neither is in this source). Screenshots set to Pictures
go to the folder "Huatweni Launcher".

- **Start:** it works in the folder `HUATWENI_NATIVE_DIR` names, runs on NVIDIA RTX cards only, and ends with code 221 where the classic version is to start.
  `HUATWENI_PREPARE_ONLY=1` prepares everything and does not start the game.
- **Shorter first start:** before play only the pipelines that are really drawn with are made (`HUATWENI_PREPARE=drawn`; `all` as in Tequila). The rest is made
  after the game is closed, on half of the processor at idle priority. `apps/larp/often.pipelines` and `native/crates/tequila-pc/src/often.bin` hold hashes and states
  of pipelines our own drives used, nothing of the game's programs.
- **Fixed:** the two programs that share a page of memory while pipelines are made disagreed about its layout (five numbers and seven), so a request to stop and the
  word that everything was made were never heard.
- **The classic version's list of pipelines** is taken along (`HUATWENI_CLASSIC_PIPELINES`).
- **Look:** the menu, overlay, notices and windows are those of Huatweni Launcher and follow its theme.
- **Settings:** the choices of the launcher (upscaler, frame generation, motion blur, picture effects and more) are the beginning; what is changed over the game afterwards stays.
- **Sound, mods, keys:** startup and loading sound, the mods folder with its loader, and the launcher's key settings.
- **Plants and distance (extra):** trees, bushes and grass keep their real models further out and change to simpler ones later and softly (`engine/plants.rs`, `plant_models.rs`,
  `far_objects.rs`). When the card's memory runs low they step back a little at a time (`card_room.rs`).
- **Shadows (extra, but for a preset's shadow settings):** the sun's shadow maps reach further and are laid out as in the classic version (`engine/sun_shadows.rs`), and the shadow settings of a preset now arrive.
  Lamps and headlights look in more directions around each pixel, and the road's normals no longer flash on single pixels (`larp-shader`, marks `digest:scoped`).
  A pack of programs made before stays: only the seven programs concerned are made again.
- **Fixed:** a crash when the first person view was turned on and off within half a second (`engine/empty_buffer.rs`).
- **Keys:** the launcher's `truekeys.ini` rules the keyboard and the mouse (`tequila-input/src/truekeys_map.rs`, `launcher_keys.rs`): every action of the
  file gets a source of its own in the title's control system (`native_actions.rs`), so a key does that one thing and not all that its pad button does. The key
  pictures and the Controls page follow it. Without the file `bindings.ini` counts. F4 opens the mod menu.
