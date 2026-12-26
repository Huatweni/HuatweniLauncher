//! How far lone objects, grass and small plants are drawn, and that nothing in the world comes closer because of the place or the hour.
//!
//! - The distances at which objects change their model do not shrink on the way ([`Objects`]). The engine has a factor on all of them for the place
//!   and the hour: 0.77 to 1.00 along one 75 s flight over the city. Where it falls everything in view changes closer to the player, and back where
//!   it rises. Beside it the place has a value of its own for each kind of object; the one of small objects that stand alone fell from 0.80 to 0.32
//!   in the same flight. None goes below the engine's default for it.
//! - Small objects that stand alone (fountains, benches, signs: what has no coarse model of its own for the distance) are drawn [`Alone`] times as far:
//!   they are the ones that are not there at all and then appear. With them the other kinds of things a Series S shows later than a Series X
//!   ([`at::OBJECTS_X`]) come as early as there.
//! - Grass, small plants and litter on the ground stand in groups with a factor of their own ([`at::GRASS`], 0.5 on a Series S, 0.8 on a Series X). It
//!   is brought to what [`Alone::GRASS`] times that of a Series S is, on either. The setting `grass_lod` has no reader.
//! - From 100 km/h on the engine holds finer textures back until the car slows down. Not here, unless the card's memory is short ([`rising`]).
//!
//! The same as the other way to run the game has it (`apps/larp` `hooks/stream_speed.rs`), without what goes through its own streaming of textures.
use std::sync::OnceLock;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

use super::{card_room, live};

/// Offsets in the engine's image, all of one exact build.
mod at {
    /// The factor on the distances at which objects change their model, written every frame by
    /// title+0x3E571F0: the place's and the hour's value, the view distance and the zoom.
    pub(super) const OBJECTS: usize = 0xA15_E100;
    /// The place's and the hour's part of it (f32), its writer's one direct
    /// call and that writer (no arguments, nothing answered).
    pub(super) const OBJECTS_PLACE: usize = 0xAB4_A20C;
    pub(super) const OBJECTS_CALL: usize = 0x80_D263;
    pub(super) const OBJECTS_CALL_CODE: [u8; 5] = [0xE8, 0x88, 0x9F, 0x64, 0x03];
    pub(super) const OBJECTS_STEP: usize = 0x3E5_71F0;
    /// The place's values for the kinds of objects (f32), and the title's
    /// default that stands for each where the place has exactly 1. The first
    /// set is the distances', the other two scale it further. Kinds in the
    /// place's order: near model, alone, then the five coarser ones.
    pub(super) const OBJECTS_KINDS: [(usize, usize); 21] = [
        (0xAB4_A210, 0xA15_E0AC),
        (0xAB4_A214, 0xA15_E0C0),
        (0xAB4_A218, 0xA15_E0B0),
        (0xAB4_A21C, 0xA15_E0B4),
        (0xAB4_A220, 0xA15_E0B8),
        (0xAB4_A224, 0xA15_E0BC),
        (0xAB4_A228, 0xA15_E0C4),
        (0xAB4_A22C, 0xA15_E0C8),
        (0xAB4_A230, 0xA15_E0DC),
        (0xAB4_A234, 0xA15_E0CC),
        (0xAB4_A238, 0xA15_E0D0),
        (0xAB4_A23C, 0xA15_E0D4),
        (0xAB4_A240, 0xA15_E0D8),
        (0xAB4_A244, 0xA15_E0E0),
        (0xAB4_A248, 0xA15_E0E4),
        (0xAB4_A24C, 0xA15_E0F8),
        (0xAB4_A250, 0xA15_E0E8),
        (0xAB4_A254, 0xA15_E0EC),
        (0xAB4_A258, 0xA15_E0F0),
        (0xAB4_A25C, 0xA15_E0F4),
        (0xAB4_A260, 0xA15_E0FC),
    ];
    /// The defaults a Series X has for the kinds from the eighth on, in the
    /// same order (title+0x5EFEEE0; a Series S has 0.3 to 0.8 of the first six,
    /// 0.4 to 0.7 of most others).
    pub(super) const OBJECTS_X: [f32; 14] = [0.5, 0.9, 0.8, 0.8, 0.8, 0.8, 1.0, 0.8, 0.8, 0.6, 0.5, 0.5, 0.85, 1.0];
    /// Of those the distances of objects that stand alone.
    pub(super) const OBJECTS_ALONE: usize = 0xAB4_A214;
    /// The title's default factor (f32) for groups of grass and small plants,
    /// put there once and read by [`OBJECTS_STEP`] only.
    pub(super) const GRASS: usize = 0xA15_E090;
    pub(super) const DEMOTE: usize = 0x4FC_AB50;
    pub(super) const DEMOTE_ENTRY: &[u8] = &[0x38, 0xD1, 0x77, 0x03, 0x89, 0xC8, 0xC3, 0x80, 0x3D, 0xBF, 0xCC, 0x90, 0x04, 0x01];
}

/// The addresses in the mapped title, and what is on.
struct Title {
    base: usize,
    /// The least object distance factor asked for ([`Objects`]).
    objects: f32,
    /// How many times as far grass and small plants are drawn ([`Alone`]).
    grass: f32,
    /// How many times as far objects that stand alone are drawn ([`Alone`]).
    alone: f32,
    motion: usize,
}

static TITLE: OnceLock<Title> = OnceLock::new();

/// Whether a vehicle is driven, at the title's speed threshold or over it.
fn at_speed(motion: usize) -> bool {
    // SAFETY: the title's motion state in its mapped image, aligned.
    unsafe { ((motion + 0x1D) as *const u8).read_volatile() == 1 && ((motion + 0x10) as *const f32).read_volatile() >= ((motion + 0x30) as *const f32).read_volatile() }
}

/// The band asked for in place of a rising `wanted` at speed while the card is short: as the title's, without undoing what is there.
fn limit(wanted: u8, current: u8, large: bool, side: bool) -> u8 {
    let title = match (large, side) {
        (false, _) => 0,
        (true, true) => 1,
        (true, false) => wanted.min(2),
    };
    title.max(current).min(wanted)
}

/// In place of `tex_stream_band_motion_demote_q(wanted, current, object)`: the band asked for of a texture that has `current` (4 none).
extern "system" fn rising(wanted: u8, current: u8, object: usize) -> u32 {
    let Some(title) = TITLE.get() else { return u32::from(wanted) };
    if wanted <= current || card_room::level() < 3 || !at_speed(title.motion) {
        return u32::from(wanted);
    }
    // SAFETY: the title's object, or null; its radius at +0xC8. Its unordered comparison takes the large arm for a NaN.
    let large = object != 0 && !unsafe { ((object + 0xC8) as *const f32).read_unaligned() }.lt(&7.0);
    // SAFETY: the motion state's flag for a view not along the way.
    let side = unsafe { ((title.motion + 0x20) as *const u8).read_volatile() != 0 };
    u32::from(limit(wanted, current, large, side))
}

/// The least the title's factor for the place and the hour counts as
/// (`LARP_OBJECT_DISTANCE_LEAST`, 1; `0` or `title`: as the title has it).
/// More than that is the title's to give. While the card is past its memory
/// budget the least goes down to [`Objects::SHORT`] of it, slowly, so that
/// nothing changes all at once.
struct Objects;

/// The least now, and the title's own factor at its last step.
static OBJECTS_LEAST: AtomicU32 = AtomicU32::new(0);
static OBJECTS_TITLE: AtomicU32 = AtomicU32::new(0);
/// The least part of its default a kind of object had from the title at the last step.
static OBJECTS_KIND: AtomicU32 = AtomicU32::new(0);

impl Objects {
    const SHORT: f32 = 0.7;
    /// A second's change of the least.
    const RATE: f32 = 0.05;

    fn parse(value: Option<&str>) -> f32 {
        match value.map(str::trim) {
            None | Some("" | "on" | "true") => 1.0,
            Some("title" | "off" | "false") => 0.0,
            Some(v) => v.parse::<f32>().ok().filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.0, 2.0)),
        }
    }

    fn step(was: f32, asked: f32, level: u32, dt: f32) -> f32 {
        let to = if level >= 4 { asked * Self::SHORT } else { asked };
        was + (to - was).clamp(-Self::RATE * dt, Self::RATE * dt)
    }

    /// What the title's `own` factor counts as. One it cannot mean (before the
    /// world, broken) is left alone.
    fn held(own: f32, least: f32) -> f32 {
        if own > 0.05 && own < 100.0 { own.max(least) } else { own }
    }

    /// The same for one kind of object, whose measure is the title's `default`.
    fn kind(own: f32, default: f32, least: f32) -> f32 {
        if default > 0.05 && default < 100.0 { Self::held(own, default * least.min(1.0)) } else { own }
    }
}

/// How many times as far as the title has it an object that stands alone is
/// drawn (`LARP_OBJECT_ALONE`, 1 to 4; `1`, `0` or `title`: as the title has it),
/// and the same for grass and small plants (`LARP_GRASS_DISTANCE`).
/// While the card stays past its memory budget both go back to half of what is
/// more than 1, slowly.
struct Alone;

static ALONE: AtomicU32 = AtomicU32::new(0x3F80_0000);
static GRASS: AtomicU32 = AtomicU32::new(0x3F80_0000);

impl Alone {
    const FARTHER: f32 = 2.0;
    /// Of grass: a Series S so has the distance of a Series X. On two lawns
    /// (RTX 3080, 1440p) twice took 2.5 and 3 ms a frame more than once, four
    /// times 8 and 9.
    const GRASS: f32 = 1.6;
    /// What a Series S has.
    const GRASS_S: f32 = 0.5;
    const MOST: f32 = 4.0;

    fn parse(value: Option<&str>, farther: f32) -> f32 {
        match value.map(str::trim) {
            None | Some("" | "on" | "true") => farther,
            Some("title" | "off" | "false") => 1.0,
            Some(v) => v.parse::<f32>().ok().filter(|v| v.is_finite()).map_or(farther, |v| v.clamp(1.0, Self::MOST)),
        }
    }

    fn step(was: f32, asked: f32, level: u32, dt: f32) -> f32 {
        let to = if level >= 4 { 1.0 + (asked - 1.0) * 0.5 } else { asked };
        was + (to - was).clamp(-Objects::RATE * dt, Objects::RATE * dt)
    }

    /// What stands in the place's stead: `held` is the value [`Objects::kind`]
    /// gives it, where exactly 1 is the title's word for its `default`.
    fn held(held: f32, default: f32, farther: f32) -> f32 {
        let own = if held == 1.0 { default } else { held };
        if farther > 1.0 && own > 0.05 && own < 100.0 { own * farther } else { held }
    }

    /// The factor of grass for the title's `own`: `farther` times that of a Series S, never less than its own.
    fn grass(own: f32, farther: f32) -> f32 {
        if farther > 1.0 && own > 0.05 && own < 100.0 { own.max(Self::GRASS_S * farther) } else { own }
    }

    /// How many times its `default` a Series X has for the kind at `index` of
    /// [`at::OBJECTS_KINDS`], never less than once; in full from twice as far on.
    fn like_series_x(index: usize, default: f32, farther: f32) -> f32 {
        let Some(&x) = index.checked_sub(7).and_then(|i| at::OBJECTS_X.get(i)) else { return 1.0 };
        if !(default > 0.05 && default < x) {
            return 1.0;
        }
        1.0 + (x / default - 1.0) * (farther - 1.0).clamp(0.0, 1.0)
    }
}

/// In place of the title's one call of the function that makes the object
/// distances of the frame: the same with the held values in their place.
extern "system" fn objects_step() {
    let Some(title) = TITLE.get() else { return };
    frame(title);
    // SAFETY: the function called here before, without arguments, in the
    // mapped image.
    let step: extern "system" fn() = unsafe { std::mem::transmute(title.base + at::OBJECTS_STEP) };
    let least = f32::from_bits(OBJECTS_LEAST.load(Relaxed));
    let at = |rva: usize| (title.base + rva) as *mut f32;
    // SAFETY: the title's globals, aligned; the thread that calls this is the
    // one that writes them, and only the function called below reads them.
    let read = |rva: usize| unsafe { at(rva).read_volatile() };
    // What goes back afterwards; nothing for a value left alone.
    let mut own = [None; at::OBJECTS_KINDS.len() + 1];
    let place = read(at::OBJECTS_PLACE);
    OBJECTS_TITLE.store(place.to_bits(), Relaxed);
    let mut part = 1.0f32;
    let farther = f32::from_bits(ALONE.load(Relaxed));
    let kinds = at::OBJECTS_KINDS.iter().enumerate().map(|(index, &(rva, default))| {
        let (value, default) = (read(rva), read(default));
        let farther = if rva == at::OBJECTS_ALONE { farther } else { Alone::like_series_x(index, default, farther) };
        let alone = |held: f32| Alone::held(held, default, farther);
        // Exactly 1 is the title's word for the default.
        if value == 1.0 {
            return (rva, value, alone(value));
        }
        if value > 0.05 && default > 0.05 {
            part = part.min(value / default);
        }
        (rva, value, alone(Objects::kind(value, default, least)))
    });
    for (own, (rva, value, held)) in own.iter_mut().zip(std::iter::once((at::OBJECTS_PLACE, place, Objects::held(place, least))).chain(kinds)) {
        if held > value {
            // SAFETY: as above.
            unsafe { at(rva).write_volatile(held) };
            *own = Some((rva, value));
        }
    }
    OBJECTS_KIND.store(part.to_bits(), Relaxed);
    let grass = read(at::GRASS);
    let farther = Alone::grass(grass, f32::from_bits(GRASS.load(Relaxed)));
    if farther != grass {
        // SAFETY: as above; the step is this value's only reader.
        unsafe { at(at::GRASS).write_volatile(farther) };
    }
    step();
    if farther != grass {
        // SAFETY: as above; the title's own is back before it goes on.
        unsafe { at(at::GRASS).write_volatile(grass) };
    }
    for (rva, value) in own.into_iter().flatten() {
        // SAFETY: as above; what the title put there is back before it goes on.
        unsafe { at(rva).write_volatile(value) };
    }
}

/// What the last frames were like, for [`frame`] alone.
struct Watch {
    last: Instant,
    said: Instant,
    /// The least and the most of the title's object distance factor ([`at::OBJECTS`]), and of its own part of it for the place and the hour.
    objects: (f32, f32),
    place: (f32, f32),
    /// The least part of its default the title gave a kind of object.
    kind: f32,
    level: u32,
}

impl Watch {
    fn new(now: Instant) -> Self {
        Self { last: now, said: now, objects: (f32::INFINITY, 0.0), place: (f32::INFINITY, 0.0), kind: 1.0, level: 0 }
    }
}

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

/// Once a frame of the title's.
fn frame(title: &Title) {
    let Ok(mut watch) = WATCH.try_lock() else { return };
    let now = Instant::now();
    let w = watch.get_or_insert_with(|| Watch::new(now));
    let dt = (now - w.last).as_secs_f32().min(0.25);
    w.last = now;
    card_room::frame();
    let level = card_room::level();
    let turn = |of: &AtomicU32, to: &dyn Fn(f32) -> f32| of.store(to(f32::from_bits(of.load(Relaxed))).to_bits(), Relaxed);
    turn(&OBJECTS_LEAST, &|was| Objects::step(was, title.objects, level, dt));
    turn(&ALONE, &|was| live::value("LARP_OBJECT_ALONE").map_or_else(|| Alone::step(was, title.alone, level, dt), |v| v.max(1.0)));
    turn(&GRASS, &|was| live::value("LARP_GRASS_DISTANCE").map_or_else(|| Alone::step(was, title.grass, level, dt), |v| v.max(1.0)));
    let both = |(least, most): (f32, f32), v: f32| (least.min(v), most.max(v));
    // SAFETY: the title's global in its mapped image, aligned.
    w.objects = both(w.objects, unsafe { ((title.base + at::OBJECTS) as *const f32).read_volatile() });
    w.place = both(w.place, f32::from_bits(OBJECTS_TITLE.load(Relaxed)));
    w.kind = w.kind.min(f32::from_bits(OBJECTS_KIND.load(Relaxed)));
    w.level = w.level.max(level);
    if (now - w.said).as_secs() >= 60 {
        tracing::info!(
            "far objects: distance factor {:.2} to {:.2} (the game's own for the place {:.2} to {:.2}, for a kind of object down to {:.2} of its default); lone \
             objects {:.2} times as far, grass {:.2}; card memory level up to {} of 4",
            w.objects.0,
            w.objects.1,
            w.place.0,
            w.place.1,
            w.kind,
            f32::from_bits(ALONE.load(Relaxed)),
            f32::from_bits(GRASS.load(Relaxed)),
            w.level,
        );
        *w = Watch::new(now);
    }
}

/// Puts them in place in the image at `base`, if it is the build they are known in. Call before the title runs.
pub(super) fn install(hash: &str, base: usize) {
    let var = |name: &str| std::env::var(name).ok();
    if var("LARP_DRIVING_DETAIL").is_some_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no")) {
        tracing::info!("far objects: as the game has them (LARP_DRIVING_DETAIL)");
        return;
    }
    let Some(m) = (hash == crate::title::BUILD).then(|| larp_game::hooks::hooks(hash).and_then(|h| h.mip_counts)).flatten() else {
        tracing::warn!("far objects: not known in this build, the game's own is kept");
        return;
    };
    let objects = Objects::parse(var("LARP_OBJECT_DISTANCE_LEAST").as_deref());
    let alone = Alone::parse(var("LARP_OBJECT_ALONE").as_deref(), Alone::FARTHER);
    let grass = Alone::parse(var("LARP_GRASS_DISTANCE").as_deref(), Alone::GRASS);
    OBJECTS_LEAST.store(objects.to_bits(), Relaxed);
    ALONE.store(alone.to_bits(), Relaxed);
    GRASS.store(grass.to_bits(), Relaxed);
    let _ = TITLE.set(Title { base, objects, grass, alone, motion: base + m.motion });
    // SAFETY: the exact image, mapped at `base`, no title thread yet; the call's five bytes are compared before they are changed. (Always: the card's
    // memory is looked at there too.)
    match unsafe { larp_loader::call_site(base + at::OBJECTS_CALL, &at::OBJECTS_CALL_CODE, objects_step as *const () as usize) } {
        Ok(()) => tracing::info!(
            "far objects: lone objects {alone} times as far (LARP_OBJECT_ALONE), grass {grass} times that of the small console (LARP_GRASS_DISTANCE), distances \
             do not shrink with the place under {objects} (LARP_OBJECT_DISTANCE_LEAST) (0: the game's own)"
        ),
        Err(e) => tracing::warn!("far objects: the distances stay the game's own: {e}"),
    }
    if matches!(var("LARP_STREAM_SPEED_RULE").as_deref().map(str::trim), Some("title" | "0")) {
        return;
    }
    // SAFETY: as above; CL and DL are bands, R8 the object, the band answered in EAX.
    match unsafe { larp_loader::replace(base + at::DEMOTE, at::DEMOTE_ENTRY, rising as *const () as usize) } {
        Ok(()) => tracing::info!("far objects: fine textures come at any speed (LARP_STREAM_SPEED_RULE=title: the game's own)"),
        Err(e) => tracing::warn!("far objects: the game's rule for textures at speed stays: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_is_as_far_on_either_console_and_never_closer() {
        assert_eq!([Alone::grass(0.5, 1.6), Alone::grass(0.8, 1.6), Alone::grass(0.8, 2.0), Alone::grass(0.8, 1.0)], [0.8, 0.8, 1.0, 0.8]);
        assert_eq!(Alone::grass(0.0, 2.0), 0.0);
    }

    #[test]
    fn nothing_that_is_there_is_undone_at_speed() {
        assert_eq!([limit(3, 1, false, false), limit(3, 0, false, false), limit(3, 0, true, false), limit(3, 0, true, true), limit(3, 2, true, true)], [1, 0, 2, 1, 2]);
    }

    #[test]
    fn both_go_back_slowly_when_the_memory_is_used_up() {
        assert_eq!(Alone::step(2.0, 2.0, 3, 0.25), 2.0);
        assert!((Alone::step(2.0, 2.0, 4, 0.25) - 1.9875).abs() < 1e-6);
        assert_eq!(Alone::step(1.5, 2.0, 4, 0.25), 1.5);
        assert!((Objects::step(1.0, 1.0, 4, 0.2) - 0.99).abs() < 1e-6);
        assert_eq!([Objects::held(0.7, 1.0), Objects::held(1.2, 1.0), Objects::held(0.0, 1.0)], [1.0, 1.2, 0.0]);
        assert_eq!([Alone::parse(None, 2.0), Alone::parse(Some("0"), 2.0), Alone::parse(Some("9"), 2.0), Alone::parse(Some("off"), 2.0)], [2.0, 1.0, 4.0, 1.0]);
    }
}
