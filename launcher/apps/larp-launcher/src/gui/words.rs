//! The settings in plain words: a simple name where the engine's own is a technical one, one
//! line under every setting that says what it does, and what it costs. The full text stays in
//! the row's help, shown beside the list.
use super::rows::{Kind, Row};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Effect {
    Cost,
    Gain,
    Note,
}

/// key, simple name ("" keeps the row's own), what it does in one line, what it costs:
/// `f` costs fps, `F` gives fps, `m` uses card memory, `M` saves card memory, `r` uses RAM,
/// `d` adds input delay, `D` lowers input delay, `R` at the next game start, `n` NVIDIA only,
/// `x` experimental, `o` looks only, `c` costs processor time.
const WORDS: &[(&str, &str, &str, &str)] = &[
    ("upscaler", "", "Draws a smaller picture and makes it big again. The easiest way to more fps.", "F"),
    ("upscaler_mode", "", "Quality looks sharper, Performance runs faster.", "F"),
    ("dlss_preset", "DLSS model", "Which AI model DLSS uses. Auto picks the right one for your card.", "n"),
    ("scaling_mode", "Render scale", "The size the game draws at when no upscaler is on.", "f"),
    ("taa", "Edge smoothing (TAA)", "Smooths jagged edges when no upscaler is on.", "o"),
    ("rr_mode", "Ray Reconstruction quality", "How finely reflections and lights are cleaned up.", "fn"),
    ("rr_preset", "Ray Reconstruction model", "Which AI model cleans up ray tracing. Leave on default if unsure.", "n"),
    ("sharpening", "", "Makes the picture crisper. Too much gives hard edges.", "o"),
    ("sharpen_mode", "Sharpening filter", "Which filter sharpens. Needs sharpening above zero.", "o"),
    ("upscaler_stabilise", "Shimmer filter for DLSS", "Calms fine flicker on hair, chrome and glossy things.", "x"),
    ("texture_bias", "Texture sharpness", "How crisp textures stay with an upscaler. Auto fits it to the quality.", "o"),
    ("frame_generation", "Generated frames", "Adds extra frames between real ones for smoother motion.", "Fd"),
    ("frame_generator", "Frame generation type", "Who makes the extra frames: DLSS, FSR, XeSS or another.", ""),
    ("streamline", "DLSS frame generation path", "Two ways to run the same feature. Change it only if frames look wrong.", "nR"),
    ("fg_camera", "Camera data for generated frames", "Try Projection if generated frames look wrong while turning.", "nR"),
    ("xess_fg", "Intel XeSS frames", "Generated frames from Intel. Auto turns them on when XeSS is chosen.", ""),
    ("mfg_unlocker", "3x and more on older RTX", "Lets RTX 20, 30 and 40 cards use 3x and higher.", "nR"),
    ("fg_hudless", "Sharp HUD with generated frames", "Keeps the HUD clean while frames are generated.", "o"),
    ("reflex", "", "Makes the game react faster to your input. Boost uses more power.", "Dn"),
    ("frame_warp", "Reflex 2 Frame Warp", "Moves the picture with your last mouse movement for a quicker feel.", "Dnx"),
    ("rt_ultra", "", "How reflections and lights are cleaned up. Higher looks better.", "f"),
    ("shadow_fix", "", "Sharper shadows in daylight and after dark.", "R"),
    ("rt_gi_ultra", "Best ray-traced daylight", "Calmer indirect light with less boiling.", "fm"),
    ("view_distance", "", "How far away things keep their detail.", "fc"),
    ("extras", "", "Trees, grass, small objects and sun shadows reach further.", "fmR"),
    ("plant_distance", "Trees in 3D", "How far away trees are real models and not flat pictures.", "fR"),
    ("plant_models", "Fine tree models", "How far trees and bushes keep their best model.", "fR"),
    ("grass_distance", "", "How far away grass and small plants are drawn.", "fR"),
    ("object_alone", "Small objects distance", "How far away fountains, benches and signs are drawn.", "fmR"),
    ("shadow_reach", "", "How far away the sun still makes shadows.", "fR"),
    ("crowd_density", "People on the streets", "Fewer people give more fps.", "fc"),
    ("traffic_density", "Cars on the streets", "Fewer cars give more fps.", "fc"),
    ("texture_detail", "", "Lower saves memory on cards with 6 to 8 GB.", "M"),
    ("mip_fade", "Soft texture loading", "New texture detail fades in instead of jumping in.", "oR"),
    ("driving_detail", "", "Loads detail ahead of the car at high speed.", "mR"),
    ("vram_limit", "Card memory limit", "The most card memory the game may use. Lower it if other programs need some.", "M"),
    ("low_memory", "", "Saves 0.5 to 1 GB of RAM on 16 GB PCs. Some things may pop in.", "R"),
    ("stream_budget", "Texture streaming memory", "Leave on Default. The game then manages it by itself.", "m"),
    ("card_budget", "Card memory for the game", "Leave on Default. The game then manages it by itself.", "m"),
    ("nvapi_cvv", "Direct card memory access", "Can speed up loading on NVIDIA cards with Resizable BAR on older Windows.", "nxR"),
    ("motion_blur", "", "Blurs fast movement. Off gives the sharpest picture.", "o"),
    ("motion_blur_limit", "Longest motion blur", "How long the blur can get. 16 is the game's own.", "o"),
    ("depth_of_field", "", "Blurs what is out of focus in scenes and while aiming.", "o"),
    ("vignette", "Dark picture edges", "Darkens the corners of the screen.", "o"),
    ("aim_vignette", "", "Darkens the corners while you aim or move fast.", "o"),
    ("rain_fix", "Rain fix", "Restores falling rain in wet weather. F10 can override this setting.", "o"),
    ("weather_fix", "Weather fix", "Keeps the seasonal weather cycle moving after missions.", "o"),
    ("heatwave", "Heat haze", "The shimmering air over hot streets.", "o"),
    ("lens_flare", "", "Light spots when you look into the sun or a lamp.", "o"),
    ("cutscene_bars", "", "Off fills the screen. Now and then you see what the bars hid.", "o"),
    ("exposure", "Picture brightness", "Makes the whole picture brighter or darker.", "o"),
    ("gamma", "", "Brightens or darkens the middle tones. 15 is the game's own.", "o"),
    ("movies", "", "Skip the opening movies or play them. Videos in the game stay on.", ""),
    ("ultimate_edition", "", "Turn on if you own it. Unlocks its content in the game.", ""),
    ("vice_city_pack", "", "Turn on if you own it. Unlocks its content in the game.", ""),
    ("extra_ids", "", "Store IDs of other add-ons you own, with commas between them.", ""),
    ("monitor", "", "Which screen the game opens on.", "R"),
    ("window_mode", "", "Borderless is the easiest for switching to other windows.", "R"),
    ("resolution", "", "The size of the game picture. Smaller is faster.", "fR"),
    ("stretch", "Fill the whole window", "Stretches the picture when the window has another shape.", "o"),
    ("console", "Console version", "Which console's settings the game starts from.", "R"),
    ("frame_pacing", "", "Auto fits the fps to G-Sync and FreeSync screens.", ""),
    ("frame_rate", "Fps limit", "The most frames per second. A limit saves heat and power.", ""),
    ("vsync", "", "Stops tearing in fast movement.", "d"),
    ("no_tearing", "Never tear", "Never shows parts of two frames at once.", "d"),
    ("adaptive_pacing", "Even frames", "Evens out the time between frames when the processor is the limit.", "d"),
    ("sync_interval", "Screen refreshes per frame", "Only has an effect while the fps limit is off.", "d"),
    ("background_fps", "Fps in the background", "Limits the game while you use another window.", ""),
    ("hdr", "HDR", "Brighter lights and more colour on HDR screens.", "o"),
    ("hdr_auto", "Read brightness from Windows", "Takes your screen's peak brightness from Windows.", "o"),
    ("hdr_peak_nits", "", "The brightest your screen can get, in nits.", "o"),
    ("hdr_paper_white", "Menu brightness", "How bright menus and text are in HDR.", "o"),
    ("hdr_brightness", "", "Makes the HDR picture brighter or darker.", "o"),
    ("hdr_tonemap", "HDR style", "How very bright light is fitted to your screen.", "o"),
    ("hud_scale", "", "Makes the game's map and text larger or smaller.", "o"),
    ("hud_placement", "", "Keep the HUD near the middle or at the edges of a wide screen.", "o"),
    ("kbm_enabled", "", "Play with mouse and keyboard.", ""),
    ("preset", "Key preset", "Three ready sets of keys. Vodka: F enters cars, E interacts.", ""),
    ("mouse_sens", "", "How fast the camera turns with the mouse.", ""),
    ("ads_sens", "", "How fast it turns while you aim.", ""),
    ("mouse_invert_y", "Invert mouse up and down", "Moving the mouse up looks down.", ""),
    ("wheel_invert", "", "Turns the direction of the mouse wheel around.", ""),
    ("controls", "", "Auto notices what you use. Or fix it to one.", ""),
    ("mixed_input", "Switch devices while playing", "Change between controller and keyboard at any time.", ""),
    ("walk_key", "", "Hold this key to walk slowly.", ""),
    ("walk_scale", "", "How fast you go while the walk key is held.", ""),
    ("split_hit", "", "Empty hands: left click or K hits, R only picks up.", ""),
    ("split_pickup", "", "E takes money and things and never swaps your gun.", "R"),
    ("lmb_melee", "Left click hits", "Hit with the left mouse button when you hold no weapon.", ""),
    ("keyboard_driving", "", "Steer cars, boats and aircraft with the keyboard.", ""),
    ("vehicle_auto_center", "Camera behind the car", "Turns the camera back behind the car when the mouse rests.", ""),
    ("first_person", "", "See through your character's eyes. F7 switches it in the game.", ""),
    ("first_person_fov", "First-person view width", "How much you see at the sides in first person.", ""),
    ("prompts", "", "Which button pictures the game shows.", ""),
    ("pad_chord", "", "Opens the menu from the controller. Off makes Start and Map react at once.", ""),
    ("pad_first_person", "First person on the controller", "Buttons that switch first person on and off.", ""),
    ("ds_triggers", "", "The triggers push back, for example while you shoot.", ""),
    ("ds_trigger_strength", "", "How firmly they push back.", ""),
    ("ds_trigger_rumble", "", "The triggers shake with shots and engines.", ""),
    ("ds_haptics", "Controller feeling", "Fine vibration you can feel in your hands.", ""),
    ("ds_haptics_gain", "Strength of the feeling", "Stronger or softer vibration.", ""),
    ("ds_lightbar", "Light on the controller", "The light follows what happens in the game.", ""),
    ("ds_touchpad_map", "Map on the touchpad", "Swipe to move the map, pinch to zoom.", ""),
    ("perf_overlay", "Fps counter", "Shows fps and frame times while you play.", ""),
    ("hud_specs", "Show your PC in the counter", "Adds card, driver and resolution to the counter.", ""),
    ("panel_corner", "", "Which corner the counter sits in.", "o"),
    ("panel_scale", "Counter size", "Makes the counter larger or smaller.", "o"),
    ("panel_opacity", "Counter background strength", "0% shows only the numbers.", "o"),
    ("panel_color", "", "The colour behind the numbers.", "o"),
    ("panel_small_detail", "Details in the small counter", "Also shows frame time and the slowest 1%.", ""),
    ("menu_key", "", "Opens and closes the settings in the game.", ""),
    ("panel_key", "Counter key", "Shows, resizes and hides the counter.", ""),
    ("shot_key", "", "Saves a picture of the game.", ""),
    ("overlay_style", "", "A small panel beside the game, or the full menu.", ""),
    ("style", "", "The look of the full menu in the game.", "o"),
    ("text", "", "How large the words in the full menu are.", "o"),
    ("see", "See through the full menu", "How much of the game shows behind the menu.", "o"),
    ("reduce_motion", "", "Turns the launcher's movements off.", ""),
    ("overlay_hint", "", "Shows for a moment which key opens the menu.", ""),
    ("advisor", "Tips at start", "Shows advice about your PC and driver when the game starts.", ""),
    ("language", "", "Language of the game and its menus. Auto follows Windows.", "R"),
    ("background_prepare", "", "Closing the launcher stops preparation and keeps finished work.", "c"),
    ("skip_splash", "", "Opens the launcher without the start animation.", ""),
    ("ui_theme", "", "Colours of the launcher, the counter and the menu in the game.", "o"),
    ("intro_sound", "Start sound", "What you hear while the launcher starts.", ""),
    ("loading_song", "", "Your song while the game loads. Off plays the game's own sound.", ""),
    ("music_volume", "Start and loading volume", "How loud those two are.", ""),
    ("game_volume", "", "The whole game's sound. Over 100% makes a quiet game louder.", ""),
    ("audio_buffer", "", "Raise it if the sound crackles. Adds a little sound delay.", ""),
    ("ds_speaker", "", "Phone calls and effects come out of the controller.", ""),
    ("ds_speaker_gain", "", "Makes the controller's speaker louder or quieter.", ""),
    ("ds_police_radio", "", "You hear the police radio in the controller.", ""),
    ("prewarm_tier", "Prepare shaders before play", "Full is the smoothest, Fast starts sooner.", "R"),
    ("shader_replace", "Improved shaders", "Uses the better shaders that come with this release.", "R"),
    ("ui_half", "HUD sharpness", "Draws the HUD in full resolution.", "f"),
    ("tree_tessellation_enabled", "Finer tree shapes", "Can make trees flicker. Best left off.", "fxR"),
    ("async_compute_enabled", "Side work on the card", "Lets the card do two kinds of work at once.", "x"),
    ("transfer_queues_enabled", "Copy work on the side", "Lets the card copy data beside drawing.", "x"),
    ("directional_shadow_quality", "Sun shadows", "How fine the sun's shadows are.", "f"),
    ("global_illumination_quality", "Indirect light", "Light that bounces off walls and streets.", "f"),
    ("lighting_quality", "Lights", "How finely all lights are worked out.", "f"),
    ("local_shadow_quality", "Lamp shadows", "Shadows from street lamps and headlights.", "f"),
    ("mirror_quality", "Mirrors", "How clear mirrors are.", "f"),
    ("particle_quality", "Smoke, sparks and dust", "How many there are and how fine they look.", "f"),
    ("reflection_quality", "Reflections", "How clear reflections on cars and wet streets are.", "f"),
    ("subsurface_scatter_quality", "Skin light", "Light that shines a little through skin.", "f"),
    ("tessellation", "Surface shapes", "Rounder, finer surfaces close to you.", "f"),
    ("volumetrics_quality", "Fog and light rays", "How fine fog and sun rays look.", "f"),
    ("water_quality", "Water", "The overall look of the water.", "f"),
    ("alpha_transmission", "Light through leaves", "Light shining through leaves and cloth.", "f"),
    ("bvh_quality", "Ray tracing detail", "How exact the world is that ray tracing sees.", "fm"),
    ("damage_models_enabled", "Visible damage", "Dents and broken parts on cars and objects.", "m"),
    ("decal_quality", "Dirt, marks and signs", "Things painted onto streets and walls.", "f"),
    ("decoration_resolution_shift", "Small decoration detail", "How finely small decorations are drawn. Lower is sharper.", "f"),
    ("deepsurface_quality", "Deep surfaces", "Depth in windows and other layered surfaces.", "f"),
    ("directional_screen_space_shadow_quality", "Fine contact shadows", "Small shadows where things touch the ground.", "f"),
    ("fur_display_quality", "Fur", "How fine animal fur looks.", "f"),
    ("hair_gpu_memory_budget", "Memory for hair", "Card memory kept for hair.", "m"),
    ("hair_simulation_quality", "Moving hair", "How naturally hair moves.", "f"),
    ("lod_scale", "Model detail distance", "How far away models keep their detail.", "f"),
    ("tex_lod_scale_global", "Texture distance, everything", "How far away textures stay sharp.", "m"),
    ("tex_lod_scale_mat_high", "Texture distance, important", "The same for the most visible surfaces.", "m"),
    ("tex_lod_scale_mat_med", "Texture distance, medium", "The same for less visible surfaces.", "m"),
    ("tex_lod_scale_mat_low", "Texture distance, minor", "The same for surfaces you hardly notice.", "m"),
    ("tex_lod_scale_buildings", "Texture distance, buildings", "How far away buildings stay sharp.", "m"),
    ("tex_lod_scale_objects", "Texture distance, objects", "How far away objects stay sharp.", "m"),
    ("tex_lod_scale_hd", "Texture distance, close models", "Sharpness of the models close to you.", "m"),
    ("tex_lod_scale_orphan_hd", "Texture distance, single models", "Sharpness of close models that have no distant one.", "m"),
    ("tex_lod_scale_lod", "Texture distance, middle", "Sharpness of models in the middle distance.", "m"),
    ("tex_lod_scale_slod1", "Texture distance, far 1", "Sharpness of far models, first step.", "m"),
    ("tex_lod_scale_slod2", "Texture distance, far 2", "Sharpness of far models, second step.", "m"),
    ("tex_lod_scale_slod3", "Texture distance, far 3", "Sharpness of far models, third step.", "m"),
    ("tex_lod_scale_slod4", "Texture distance, far 4", "Sharpness of the skyline.", "m"),
    ("small_cull_threshold", "Hide tiny things", "Higher hides more tiny things and runs faster.", "F"),
    ("max_tex_upgrades_per_frame", "Texture loading speed", "How many textures may get sharper per frame. More can stutter.", "c"),
    ("texture_streaming_quality", "Texture loading quality", "How eagerly sharp textures are loaded.", "m"),
    ("lens_flares_screen_res_div_exponent", "Lens flare detail", "0 is the finest, 4 the coarsest.", "f"),
    ("ped_max_texture_quality", "Textures of people", "The sharpest that people's textures may get.", "m"),
    ("ped_prop_max_texture_quality", "Textures of what people carry", "The sharpest that bags, hats and the like may get.", "m"),
    ("pom_quality", "Depth in bricks and streets", "Makes flat surfaces look deep.", "f"),
    ("rt_directional_shadows", "Ray-traced sun shadows", "Exact shadows of the sun.", "f"),
    ("rt_local_shadows", "Ray-traced lamp shadows", "Exact shadows of lamps and headlights.", "f"),
    ("rt_lod_light_shadows", "Ray-traced distant lamps", "Exact shadows of lamps far away.", "f"),
    ("rt_dynamic_shadows", "Ray-traced moving shadows", "Exact shadows of people and cars.", "f"),
    ("shadow_alpha_shadow_quality", "Shadows of see-through things", "Shadows of fences, leaves and glass.", "f"),
    ("shadow_alpha_tinted_shadows", "Coloured glass shadows", "Coloured glass gives coloured shadows.", "f"),
    ("shadow_grass_shadows", "Grass shadows", "Grass makes shadows of its own.", "f"),
    ("shadow_long_shadows", "Long shadows", "Long shadows in the morning and evening.", "f"),
    ("shadow_particle_shadows", "Smoke shadows", "Smoke and dust make shadows.", "f"),
    ("shadow_soft_shadows", "Soft shadows", "Shadows get softer further from the thing that makes them.", "f"),
    ("ssro_sample_count", "Shading in corners", "More samples give calmer shading in corners.", "f"),
    ("tree_quality", "Trees", "How fine trees look.", "f"),
    ("imposter_quality", "Flat pictures far away", "Quality of the flat pictures that stand in for distant things.", "m"),
    ("vehicle_lod_bias", "Car detail", "Shifts how early cars get their fine model.", "f"),
    ("vehicle_max_texture_quality", "Car textures", "The sharpest that car textures may get.", "m"),
    ("vehicle_hd_count", "Cars in best detail", "How many cars at once use the finest model.", "fm"),
    ("volumetrics_lighting_quality", "Light in fog", "How finely fog is lit.", "f"),
    ("volumetrics_raymarch_resolution_unclamped", "Full-size fog", "Works fog out in full resolution.", "f"),
    ("water_lighting_quality", "Light on water", "How finely water is lit.", "f"),
    ("water_reflection_res_x", "Water mirror width", "Larger gives clearer reflections on water.", "fm"),
    ("water_reflection_res_y", "Water mirror height", "Larger gives clearer reflections on water.", "fm"),
    ("water_reflection_ssr", "Nearby reflections on water", "Mirrors what is on the screen in the water.", "f"),
    ("water_simulation_quality", "Water movement", "How finely water moves.", "f"),
    ("water_surface_wave_sim_quality", "Waves", "How fine the waves are.", "f"),
    ("water_tessellation_quality", "Water shape", "How round and fine the waves' shape is.", "f"),
    ("weapon_max_texture_quality", "Weapon textures", "The sharpest that weapon textures may get.", "m"),
    ("world_height_shadow_quality", "Distant land shadows", "Shadows of hills and land far away.", "f"),
    ("map_msaa", "Smooth map edges", "Smooths the lines on the map.", "f"),
    ("vrs_enabled", "Save work where you do not look", "Draws parts of the picture more coarsely for more fps.", "F"),
    ("timecycle_quality", "Weather and daylight", "How finely the change of light and weather is worked out.", "f"),
    ("manual_mip_bias", "Texture sharpness by hand", "Below zero is sharper but can flicker.", "o"),
    ("hdr_vignette", "Dark edges in HDR", "0 removes them, 1 is the game's own.", "o"),
    ("hdr_black_floor", "Deeper black", "Makes black really black. 0.05 to 0.2 suits OLED.", "o"),
    ("hdr_exposure", "Light amount", "Brightens or darkens everything. 1 is neutral.", "o"),
    ("hdr_highlights", "Bright parts", "Strengthens or calms bright light. 1 is neutral.", "o"),
    ("hdr_shadows", "Dark parts", "Lifts or deepens the dark parts. 1 is neutral.", "o"),
    ("hdr_contrast", "Contrast", "Difference between light and dark. 1 is neutral.", "o"),
    ("hdr_saturation", "Colour strength", "Stronger or paler colours. 1 is neutral.", "o"),
    ("hdr_highlight_saturation", "Colour in bright light", "Colour strength of the bright parts. 1 is neutral.", "o"),
    ("hdr_blowout", "White in the brightest light", "Lets the brightest light turn white. 0 is off.", "o"),
    ("hdr_hue_correction", "Keep the game's colours", "How closely colours stay to the game's own. 1 is the default.", "o"),
    ("hdr_grade_strength", "The game's colour look", "How much of the game's own colour style stays. 1 is all.", "o"),
    ("hdr_white_clip", "Where white begins", "Lower reaches full brightness sooner. Only with RenoDX.", "o"),
    ("hdr_gamma_correction", "Shadows as on a normal screen", "2.2 deepens shadows like an SDR screen. Only with RenoDX.", "o"),
    ("hdr_hue_processor", "Colour maths", "Which colour model corrects the tones. Only with RenoDX.", "o"),
    ("hdr_per_channel", "Film-like bright colours", "Bright colours fade to white as on film. Only with RenoDX.", "o"),
    ("hdr_blowout_restoration", "Bring back lost colour", "Returns colour to very bright parts. Only with RenoDX.", "o"),
    ("hdr_saturation_correction", "Keep colour strength", "How much of the original colour strength stays. Only with RenoDX.", "o"),
    ("hdr_grade_hue_correction", "Undo colour shifts", "Pulls tones back to the original. Only with RenoDX.", "o"),
    ("hdr_renodx_upgrade", "RenoDX colour upgrade", "Carries the game's colour style into HDR. Only with RenoDX.", "o"),
    ("hdr_dither", "Smooth skies", "Fine noise against stripes in skies and fog.", "o"),
];

fn find(key: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    WORDS.iter().find(|w| w.0 == key)
}

/// The name shown for a setting.
pub(crate) fn title(row: Row) -> &'static str {
    find(row.key).map(|w| w.1).filter(|t| !t.is_empty()).unwrap_or(row.title)
}

/// What a setting does, in one line.
pub(crate) fn hint(row: Row) -> &'static str {
    find(row.key).map_or_else(|| row.help.split_once(". ").map_or(row.help, |(first, _)| first), |w| w.2)
}

/// What a setting costs or changes, as short tags.
pub(crate) fn effects(row: Row) -> Vec<(&'static str, Effect)> {
    let code = find(row.key).map_or("", |w| w.3);
    let mut out: Vec<_> = code
        .chars()
        .filter_map(|c| {
            Some(match c {
                'f' => ("Higher costs fps", Effect::Cost),
                'F' => ("More fps", Effect::Gain),
                'm' => ("Uses card memory", Effect::Cost),
                'M' => ("Saves card memory", Effect::Gain),
                'c' => ("Uses the processor", Effect::Cost),
                'd' => ("Adds input delay", Effect::Cost),
                'D' => ("Less input delay", Effect::Gain),
                'R' => ("From the next start", Effect::Note),
                'n' => ("NVIDIA only", Effect::Note),
                'x' => ("Experimental", Effect::Cost),
                'o' => ("Looks only", Effect::Note),
                _ => return None,
            })
        })
        .collect();
    if matches!(row.kind, Kind::Toggle)
        && let Some(cost) = out.iter_mut().find(|e| e.0 == "Higher costs fps")
    {
        cost.0 = "Costs fps";
    }
    if out.is_empty() {
        out.push(("No cost", Effect::Gain));
    }
    out
}

#[test]
fn every_setting_has_its_words() {
    use super::rows::ROWS;
    for row in ROWS {
        let words = find(row.key).unwrap_or_else(|| panic!("{} has no line of help", row.key));
        assert!((8..=90).contains(&words.2.chars().count()), "{}: {}", row.key, words.2);
        assert!(words.2.ends_with('.'), "{}", row.key);
        assert!(!effects(*row).is_empty());
    }
    for (i, w) in WORDS.iter().enumerate() {
        assert!(ROWS.iter().any(|r| r.key == w.0), "{} is no setting", w.0);
        assert!(WORDS[i + 1..].iter().all(|v| v.0 != w.0), "{} twice", w.0);
    }
    // No two settings may carry the same name.
    for (i, a) in ROWS.iter().enumerate() {
        for b in &ROWS[i + 1..] {
            assert_ne!(title(*a), title(*b), "{} and {}", a.key, b.key);
        }
    }
}
