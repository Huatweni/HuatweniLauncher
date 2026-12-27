//! The small performance panel: one line in the style of the others, the frame rate (and with frame
//! generation the rate shown), then unless hidden the frame time and the 1 % low.

use super::super::panels::{self, Part};
use super::super::letters;
use super::canvas::Canvas;
use super::paint::Snapshot;

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small panel: one line in the medium panel's style, the frame rate (and with frame
/// generation the rate shown), then unless hidden the frame time and the 1 % low.
#[inline(never)]
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    // Light on the ground the player chose (`panels::background`), whatever the theme; the rate
    // shown is in the theme's accent where that is light enough to read there.
    const O_WHITE: [u8; 3] = [255, 255, 255];
    const O_LABEL: [u8; 3] = [189, 180, 204];
    let accent = letters::colors().accent;
    let light = (2 * u32::from(accent[0]) + 7 * u32::from(accent[1]) + u32::from(accent[2])) / 10;
    let accent = if light >= 125 { accent } else { accent.map(|v| v + (255 - v) / 2) };
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        (format!("{:.0}", s.fps), 600, O_WHITE),
        ("FPS".into(), 400, O_LABEL),
    ];
    if s.generation.0 > 1 {
        parts.push(("FG".into(), 400, O_LABEL));
        parts.push((format!("{:.0}", s.screen_fps), 600, accent));
    }
    if panels::shows(Part::SmallDetail) {
        parts.push((format!("{:.1}", s.frame_ms), 600, O_WHITE));
        parts.push(("ms".into(), 400, O_LABEL));
        if s.counted {
            parts.push(("1%".into(), 400, O_LABEL));
            parts.push((format!("{:.0}", s.low1_fps), 600, O_WHITE));
        }
    }
    let size = 15.0;
    let pad = 14.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if p.1 == 600
                && parts[i - 1].1 == 400
                && parts[i - 1].0 != "FG"
                && parts[i - 1].0 != "1%"
            {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        // Every text's capitals stand in the middle of the box.
        let (px, strong) = (size * k, *weight >= 600);
        let baseline = (h as f32 * 0.5 + letters::drop(px, true)).round();
        x += c.text(x * k, baseline, px, strong, *colour, t) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}
