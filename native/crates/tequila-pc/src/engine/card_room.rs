//! How near the card's memory is to what Windows gives the game, in levels. What may be drawn farther than the engine has it takes the level into
//! account: trees from 2 on, small plants' early textures from 3, grass and lone objects from 4.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// From which part of the budget on a level holds.
const FROM: [f32; 4] = [0.86, 0.91, 0.95, 0.985];
/// So much under it the level must be to end, and for so long: what goes up and down with the memory is seen to change.
const BACK: f32 = 0.04;
const CALM: Duration = Duration::from_secs(8);
const EVERY: Duration = Duration::from_millis(500);

static LEVEL: AtomicU32 = AtomicU32::new(0);
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

struct Watch {
    asked: Instant,
    /// Since when the memory asks for less than the level.
    calm: Option<Instant>,
}

fn of(part: f32) -> u32 {
    FROM.iter().take_while(|&&from| part >= from).count() as u32
}

/// The level after `was` for the `part` in use: up at once, down by one after a while.
fn step(was: u32, part: f32, calm: &mut Option<Instant>, now: Instant) -> u32 {
    let up = of(part);
    if up >= was {
        *calm = None;
        return up;
    }
    if of(part + BACK) >= was {
        *calm = None;
        return was;
    }
    if now.duration_since(*calm.get_or_insert(now)) < CALM {
        return was;
    }
    *calm = None;
    was - 1
}

/// 0 (enough) to 4 (none left).
pub(super) fn level() -> u32 {
    LEVEL.load(Relaxed)
}

/// Once a frame of the engine's.
pub(super) fn frame() {
    let Ok(mut watch) = WATCH.try_lock() else { return };
    let now = Instant::now();
    if watch.as_ref().is_some_and(|w| now.duration_since(w.asked) < EVERY) {
        return;
    }
    let mut calm = watch.as_ref().and_then(|w| w.calm);
    if let Some([[used, budget], _]) = crate::render::figures::memory()
        && budget != 0
    {
        let was = level();
        let to = step(was, used as f32 / budget as f32, &mut calm, now);
        if to != was {
            LEVEL.store(to, Relaxed);
            tracing::debug!("card memory: level {to} of 4, {} of {} MiB", used >> 20, budget >> 20);
        }
    }
    *watch = Some(Watch { asked: now, calm });
}

#[test]
fn a_level_comes_at_once_and_goes_slowly() {
    let start = Instant::now();
    let at = |s: u64| start + Duration::from_secs(s);
    let mut calm = None;
    assert_eq!(step(0, 0.80, &mut calm, at(0)), 0);
    assert_eq!(step(0, 0.96, &mut calm, at(1)), 3);
    assert_eq!(step(3, 0.93, &mut calm, at(2)), 3, "only a little under it");
    assert_eq!(step(3, 0.80, &mut calm, at(3)), 3);
    assert_eq!(step(3, 0.80, &mut calm, at(10)), 3);
    assert_eq!(step(3, 0.80, &mut calm, at(12)), 2);
    assert_eq!(step(2, 0.80, &mut calm, at(13)), 2, "one at a time");
    assert_eq!(step(2, 1.02, &mut calm, at(14)), 4);
}
