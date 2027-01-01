//! What is changed in the engine itself, apart from the functions that reached for the console (those are [`crate::render`]'s, [`crate::system`]'s
//! and the sound's): mistakes of its own that a PC brings out, sizes it has for one screen only, and what the player's settings ask of it.
//!
//! Every change checks the bytes it replaces in the verified retail image. Optional fixes
//! warn and leave the original code in place on mismatch. A failed rollback stops startup.
use std::sync::atomic::AtomicUsize;

use larp_game::hooks::{Function, Hooks};

mod audio_cmd_ring;
mod beside;
pub mod budget;
mod cutscene_question;
mod card_room;
mod buffer_deadline;
mod bvh_pool;
pub mod color_filter;
mod crashguard;
mod drawn_steps;
mod junctionguard;
pub mod crowds;
mod csm_tuning;
pub mod cutscene_bars;
pub mod draw_distance;
mod early;
pub mod effects;
mod empty_buffer;
mod fade_in;
mod far_objects;
pub(crate) mod finer;
mod first_move;
pub mod first_person;
mod first_range;
mod futex;
mod gradient;
mod guards;
mod hair;
mod hotspots;
mod image;
mod instance_room;
pub(crate) mod job_room;
mod jobpool;
mod joinwake;
mod lock_retry;
mod node_lock;
mod node_wait;
pub(crate) mod jobs;
mod live;
mod lone_objects;
mod object_room;
pub(crate) mod order;
mod patch_pair;
mod streamed_geom_eh;
mod phone_exposure;
pub mod placement;
mod plant_models;
mod plants;
mod poolfull;
#[cfg(test)]
pub(crate) mod program_tests;
pub(crate) mod pt;
pub mod rain;
mod rain_range;
mod ranges;
mod raw_reflections;
mod ray_scene;
mod record32;
mod record_guard;
mod record_room;
mod repairguard;
mod requests;
pub mod shapes;
mod shared_pages;
mod shared_shader;
mod small;
mod spins;
mod split;
mod stale_job;
mod steady_areas;
mod steady_reflections;
mod street_lamps;
#[cfg(test)]
mod real;
mod sun_shadows;
mod tables;
mod texture_room;
mod textures;
pub mod threads;
mod title_code;
mod tree_keys;
mod tree_fade;
mod tree_quality;
pub(crate) mod ultra;
mod uploads;
mod vehcontacts;
mod vehfree;
mod vehicle_lod;
mod vehlock;
pub mod view_angle;
pub(crate) mod view_log;
mod view_guard;
mod water_step;
mod wheelguard;
mod wide_clear;
mod entity_components;
mod interior_bounds;
mod release_lists;
mod vehicleguard;
// (Of its two parts we use the one for slow frames; the draws' search stays with `view_guard`.)
#[allow(dead_code)]
mod title_perf_eh;
mod view_watch;
mod wait_events;
mod watchdog_table;
mod water_order;
mod weather;
mod weathers;
pub mod wide;

pub use small::leave_out_levels;

/// Optional retail fixes apply by default. Explicit switch values use the same
/// vocabulary and diagnostics as the rest of Native.
fn enabled(name: &str) -> bool {
    std::env::var_os(name).is_none() || larp_core::switch::on(name)
}

/// Where the engine has its functions and data.
pub fn places() -> Result<&'static Hooks, String> {
    larp_game::hooks::hooks(crate::title::BUILD).ok_or_else(|| "the engine: no table for this build of the game".into())
}

/// What a table must have for this build.
fn known<T>(entry: Option<T>, what: &str) -> Result<T, String> {
    entry.ok_or_else(|| format!("the engine: {what} is not in the table for this build"))
}

/// Puts `ours` before a function of the engine's, which can be called through `original` from then on.
///
/// # Safety
/// `f` is of the program mapped at `base`, of which nothing runs yet, and `ours` has the function's signature.
unsafe fn before(base: usize, f: &Function, ours: usize, original: &AtomicUsize, what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { larp_loader::detour(base + f.rva, f.entry, f.rip_relative, ours, original) }.map_err(|e| format!("the engine: {what} at +{:#x}: {e}", f.rva))
}

/// Changes some bytes of the engine's code.
///
/// # Safety
/// `rva` is in the program mapped at `base`, and nobody runs that code now.
unsafe fn change(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { larp_loader::patch(base + rva, old, new) }.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}"))
}

/// Like `change`, but leave an optional guard out if another component owns the code.
///
/// # Safety
/// The verified image is idle and the site is within it.
unsafe fn mend(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract. The loader verifies all bytes before writing.
    match unsafe { larp_loader::patch(base + rva, old, new) } {
        Err(larp_loader::DetourError::OtherCode(_)) => {
            tracing::warn!("the engine: {what} at +{rva:#x} already changed, leaving it alone");
            Ok(())
        }
        result => result.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}")),
    }
}

/// The calling thread's block of the program's thread-local data (nought: it has none).
pub(crate) fn thread_block() -> usize {
    let array: usize;
    // SAFETY: the thread's own pointer to its array of blocks.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) array, options(nostack, readonly, preserves_flags)) };
    match larp_loader::title_tls_index() {
        // SAFETY: the array has a place for every module with such data.
        Some(slot) if array != 0 => unsafe { ((array + slot as usize * 8) as *const usize).read() },
        _ => 0,
    }
}

/// What has to come last of all, because others compare the places it changes: right before the program runs.
///
/// # Safety
/// As [`install`], and nothing else is put in after it.
pub unsafe fn finish(base: usize, info: &larp_pe::ImageInfo) {
    // Join wake and jobs have checked the original scheduler. The scan's hash
    // includes QueuePop at +0x70, which the spin fix replaces next.
    hotspots::install_priority_scan(base, info);
    spins::install(base);
    hotspots::install(base, info);
    // (The thread this runs on is the one the program begins on.)
    placement::first();
}

/// Whether something Tequila does not have is put in: all of it with `HUATWENI_EXTRAS=1`, and one thing alone where a variable of its own is set.
fn extra(names: &[&str]) -> bool {
    std::env::var("HUATWENI_EXTRAS").is_ok_and(|v| v.trim() == "1") || std::env::vars_os().any(|(name, value)| named(&name.to_string_lossy(), names) && !value.is_empty() && value != "0")
}

fn named(name: &str, names: &[&str]) -> bool {
    names.iter().any(|n| name.get(..n.len()).is_some_and(|begin| begin.eq_ignore_ascii_case(n)))
}

#[test]
fn a_variable_of_its_own_asks_for_one_extra() {
    assert!(named("LARP_PLANT_DISTANCE", &["LARP_PLANT_"]) && named("larp_csm_reach", &["LARP_CSM_"]));
    assert!(!named("LARP_PLAN", &["LARP_PLANT_"]) && !named("LARP_GRASS_DISTANCE", &["LARP_PLANT_", "LARP_CSM_"]));
}

/// Puts all of them in place.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base` and nothing of it runs yet; the settings are loaded.
pub unsafe fn install(base: usize, info: &larp_pe::ImageInfo) -> Result<(), String> {
    let hooks = places()?;
    // SAFETY: by contract.
    unsafe {
        early::install(crate::title::BUILD, base)?;
        threads::activate(base)?;
        audio_cmd_ring::start(crate::title::BUILD, base)?;
        buffer_deadline::install(crate::title::BUILD, base)?;
        shared_pages::install(crate::title::BUILD, base);
        bvh_pool::install(crate::title::BUILD, base, crate::render::card_memory());
        ray_scene::install(crate::title::BUILD, base);
        far_objects::install(crate::title::BUILD, base);
        steady_reflections::install(crate::title::BUILD, base);
        phone_exposure::install(crate::title::BUILD, base)?;
        ranges::install(base, hooks)?;
        tables::install(base, hooks)?;
        textures::install(base)?;
        small::install(base, hooks)?;
        // (It compares the places the next one changes.)
        joinwake::install(crate::title::BUILD, base);
        jobs::install(base)?;
        draw_distance::install(base, hooks)?;
        view_watch::install(base);
        order::install(base, hooks)?;
        effects::install(base)?;
        empty_buffer::install(base)?;
        finer::install(base)?;
        streamed_geom_eh::install(crate::title::BUILD, base)?;
        first_person::install(base, hooks)?;
        view_angle::install(base)?;
        crowds::install(base, hooks)?;
        steady_areas::install(crate::title::BUILD, base);
        color_filter::install(crate::title::BUILD, base);
        rain_range::install(base, hooks)?;
        weathers::install(base)?;
    }
    // SAFETY: the title is mapped and has not started yet.
    unsafe { cutscene_question::install(base) };
    cutscene_bars::install(base);
    csm_tuning::install(crate::title::BUILD, base);
    ultra::install(base);
    hair::install(base, image::BYTES);
    // SAFETY: the title image is mapped and its threads have not started yet.
    unsafe { tree_fade::install(crate::title::BUILD, base) };
    // (The globe lamps of the streets light the road from afar as well, on unless `LARP_STREET_LAMPS=0`.)
    let clock = larp_game::hooks::hooks(crate::title::BUILD).and_then(|h| h.weather).map_or(0, |w| base + w.globals.clock);
    // SAFETY: by contract.
    unsafe { street_lamps::install(base, clock) };
    // (Without `HUATWENI_EXTRAS=1` distances and the sun's shadows are Tequila 0.7.1's.)
    if extra(&["LARP_CSM_"]) {
        sun_shadows::install(crate::title::BUILD, base);
    }
    if extra(&["LARP_OBJECT_", "LARP_GRASS_DISTANCE"]) {
        lone_objects::install(crate::title::BUILD, base);
    }
    // (Both ways to have finer trees change the same calls: ours, or the one that goes by `tree_quality` alone.)
    let far = extra(&["LARP_PLANT_"]);
    plants::install(crate::title::BUILD, base, far);
    // Zero plant overrides are sent by the launcher even on an untouched profile.
    let detail = !far && enabled("LARP_DRIVING_DETAIL") && enabled("LARP_TREE_DETAIL");
    if !((far || detail) && plant_models::install(crate::title::BUILD, base, detail)) && !plants::reaches() {
        // SAFETY: by contract.
        unsafe { tree_quality::install(crate::title::BUILD, base) }?;
    }
    // SAFETY: the title is idle. Install after the active tree path has set up its mesh selectors.
    unsafe {
        gradient::install(crate::title::BUILD, base)?;
        fade_in::install(crate::title::BUILD, base)?;
    }
    // (Two ends of the game Darner's players met, kept from happening.)
    record_guard::install(crate::title::BUILD, base);
    record_room::install(crate::title::BUILD, base);
    // (And those Tequila's met: pools that run empty, lists that run in a circle, an object that is gone, a repair asked for without end.)
    guards::install(base);
    // SAFETY: by contract.
    unsafe {
        record32::install(base)?;
        requests::install(base)?;
        uploads::install(base)?;
        shared_shader::install(base)?;
        object_room::install(base)?;
        job_room::install(base)?;
        crashguard::install(crate::title::BUILD, base);
        repairguard::install(crate::title::BUILD, base);
        // (Tequila 1.1.0, LarpSandwich Native, PengVIn, Suspect and Rum: lists without an end that is looked at, parts that are gone.)
        vehicleguard::install(crate::title::BUILD, base);
        release_lists::install(base);
    }
    interior_bounds::install(base);
    entity_components::install(base);
    // (And those larp 1.4.0 found: events and table locks that run out, texture records that run out, a job whose object is gone, the first
    // level of a texture asked for whole; and the shadow of a thing just made, which counts as standing still.)
    // SAFETY: by contract.
    unsafe {
        wait_events::install(crate::title::BUILD, base);
        texture_room::install(crate::title::BUILD, base);
        stale_job::install(crate::title::BUILD, base, stale_job::constant_data(info.sections.iter().map(|s| (s.name.as_str(), s.rva, s.virtual_size))));
        instance_room::install(crate::title::BUILD, base, info.size_of_image as usize);
        first_range::install(crate::title::BUILD, base);
        first_move::install(crate::title::BUILD, base);
    }
    jobpool::install(crate::title::BUILD, base);
    poolfull::install(crate::title::BUILD, base);
    vehfree::install(crate::title::BUILD, base, image::BYTES);
    if enabled("LARP_VEHICLE_LOD_GUARD") {
        // SAFETY: the verified image is idle until all engine changes are installed.
        unsafe { vehicle_lod::install(base) };
    }
    vehlock::install();
    node_lock::install(crate::title::BUILD, base);
    node_wait::install(crate::title::BUILD, base);
    lock_retry::install(crate::title::BUILD, base);
    watchdog_table::install(crate::title::BUILD, base);
    // SAFETY: by contract.
    unsafe { view_guard::install(crate::title::BUILD, base) };
    // (Tequila 1.0.1: a stop of the title's own on slow frames. `LARP_SLOW_FRAMES=0`: as it was.)
    title_perf_eh::slow_frames(base);
    // (Tequila 1.0.1: a vehicle's contacts are let go once, a junction that is gone is not read, things on shelves do not count as moving for the light
    // that is reflected, and shallow water goes by the clock.)
    // SAFETY: by contract.
    unsafe {
        vehcontacts::install(crate::title::BUILD, base);
        junctionguard::install(crate::title::BUILD, base);
        drawn_steps::install(base);
        water_step::install(base);
    }
    // (Foam and ripples of small waters, on unless `LARP_WATER_DISTURBER_ORDER=0`. It compares the lock `spins` replaces in `finish`.)
    // SAFETY: by contract.
    unsafe { water_order::install(crate::title::BUILD, base) };
    // SAFETY: the same.
    unsafe { wheelguard::install(crate::title::BUILD, base) };
    wide_clear::install(base);
    // (On unless `LARP_WEATHER_FIX=0`, `LARP_RAIN_FIX=0`.)
    weather::install(base);
    rain::install(base, image::BYTES, weather::installed());
    tracing::info!("the engine: every change is in place");
    Ok(())
}
