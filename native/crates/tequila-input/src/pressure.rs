//! Keyboard trigger pressure. Applied to the keyboard sample before merging a controller.
use crate::native_actions::{Active, joaat};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

static NOTE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Taken once by the panel thread when the world has loaded.
pub fn pressure_note() -> Option<String> {
    let k = NOTE.swap(0, Relaxed);
    (k != 0).then(|| format!("Press {} to adjust trigger pressure", crate::mnk::vk_name(k)))
}

pub(crate) fn announce(key: Option<u8>) {
    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if let Some(key) = key && !TOLD.swap(true, Relaxed) {
        NOTE.store(key, Relaxed);
    }
}

static DISPLAY: AtomicU32 = AtomicU32::new(0);

/// Visible left and right percentages and whether they are independently adjustable.
pub fn pressure_meter() -> Option<([u8; 2], bool)> {
    let v = DISPLAY.load(Relaxed);
    (v != 0).then_some(([v as u8, (v >> 8) as u8], v & (1 << 16) != 0))
}

pub(crate) fn hide() {
    DISPLAY.store(0, Relaxed);
}

pub(crate) struct Meter {
    pub open: bool,
    pub level: [f32; 2],
    split: bool,
    pressed: Option<u64>,
    previous: [bool; 2],
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            open: false,
            level: [1.0; 2],
            split: false,
            pressed: None,
            previous: [false; 2],
        }
    }
}

impl Meter {
    pub fn step(
        &mut self,
        now: u64,
        key: Option<bool>,
        held: impl Fn(u8) -> bool,
        counts: f32,
        drill: bool,
        delta: [i32; 2],
    ) {
        match (key, self.pressed) {
            (None, _) => {
                self.open = false;
                self.pressed = None;
            }
            (Some(true), None) => {
                self.open = !self.open;
                self.pressed = Some(now);
            }
            (Some(false), Some(start)) => {
                self.pressed = None;
                if now.saturating_sub(start) >= 300 {
                    self.open = false;
                }
            }
            _ => {}
        }
        let arrows = [held(0x26), held(0x28)];
        let edge = |i: usize| i32::from(arrows[i] && !self.previous[i]);
        let ticks = edge(0) - edge(1) + i32::from(held(14)) - i32::from(held(15));
        self.previous = arrows;
        if !self.open {
            if !held(1) && !held(2) && !drill {
                self.split = false;
                self.level[1] = self.level[0];
            }
            hide();
            return;
        }
        let [dx, dy] = delta;
        self.split |= drill || (held(1) && held(2) && dx.unsigned_abs() >= 2);
        self.level[0] = (self.level[0] - dy as f32 / counts + ticks as f32 * 0.05).clamp(0., 1.);
        self.level[1] = if self.split {
            (self.level[1] + dx as f32 / counts).clamp(0., 1.)
        } else {
            self.level[0]
        };
        let [l, r] = self.level.map(|n| (n * 100.).round() as u32);
        DISPLAY.store(1 << 17 | (self.split as u32) << 16 | r << 8 | l, Relaxed);
    }
}

const POOL: [u32; 3] = [
    joaat("INPUT_MINIGAME_POOL_ADJUST_AIM_LR"),
    joaat("INPUT_MINIGAME_POOL_REPOSITION_CUE_BALL_LR"),
    joaat("INPUT_MINIGAME_POOL_REPOSITION_CUE_BALL_UD"),
];

pub(crate) fn pool_axis(control: u16) -> Option<u32> {
    match control {
        0x302 => Some(POOL[0]),
        0x2ff => Some(POOL[1]),
        0x2fe => Some(POOL[2]),
        _ => None,
    }
}

/// A pure horizontal or vertical push also needs a small value on the other axis.
pub(crate) fn cue([dx, dy]: [i32; 2], sensitivity: f32) -> [f32; 2] {
    let push = |v: i32| (v as f32 * sensitivity / 24.).clamp(-1., 1.);
    match (dx, dy) {
        (0, 0) => [0., 0.],
        (0, y) => [0.01, -push(y)],
        (x, 0) => [push(x), -0.01],
        (x, y) => [push(x), -push(y)],
    }
}

pub(crate) fn activity(
    active: &Active,
    held: impl Fn(u8) -> bool,
    lock: bool,
) -> Option<&'static str> {
    let [aim, x, y] = POOL.map(|a| active.get(a).is_some());
    if x && y && (!aim || held(32)) {
        Some("pool_ball")
    } else if aim && held(b'E') {
        Some("pool_cue")
    } else if aim {
        Some("pool_aim")
    } else if lock {
        Some("minigame")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_hold_split_and_close() {
        let mut m = Meter::default();
        m.step(0, Some(true), |_| false, 500., false, [0, 0]);
        m.step(40, Some(false), |_| false, 500., false, [0, 250]);
        assert!(m.open);
        assert_eq!(m.level, [0.5; 2]);
        m.step(50, Some(false), |k| k == 14, 500., true, [250, 0]);
        assert_eq!(m.level, [0.55, 1.]);
        m.step(60, None, |_| false, 500., false, [0, 0]);
        assert!(!m.open);
        m.step(100, Some(true), |_| false, 500., false, [0, 600]);
        assert_eq!(m.level, [0.; 2]);
        m.step(500, Some(false), |_| false, 500., false, [0, 0]);
        assert!(!m.open);
    }

    #[test]
    fn pool_and_minigame_leave_with_their_context() {
        let active = Active::of(&[
            ("MINIGAME_POOL_ADJUST_AIM_LR", 1, 0),
            ("MINIGAME_POOL_REPOSITION_CUE_BALL_LR", 1, 0),
            ("MINIGAME_POOL_REPOSITION_CUE_BALL_UD", 1, 0),
        ]);
        assert_eq!(activity(&active, |k| k == 32, false), Some("pool_ball"));
        assert_eq!(activity(&active, |k| k == b'E', false), Some("pool_cue"));
        let none = Active::of(&[]);
        assert_eq!(activity(&none, |_| false, true), Some("minigame"));
        assert_eq!(activity(&none, |_| true, false), None);
        assert_eq!(cue([24, 0], 1.), [1., -0.01]);
        assert_eq!(cue([0, -24], 1.), [0.01, 1.]);
        assert_eq!(cue([0, 0], 1.), [0., 0.]);
    }
}
