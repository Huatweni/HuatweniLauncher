//! Full-window companion to F9. All measurements, including the graph, come
//! from a single counter update. Keep the title strip free for moving the window.
use super::{kit::*, live_stats::wire::Sample, *};

const DASH: &str = "—";

fn label(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end])
        .ok()
        .filter(|s| !s.is_empty() && !s.contains(char::is_control))
        .unwrap_or(DASH)
}

fn rate(value: f32, unit: &str) -> String {
    if !value.is_finite() || value <= 0. {
        DASH.into()
    } else if unit.is_empty() {
        format!("{value:.0}")
    } else {
        format!("{value:.1} {unit}")
    }
}

fn load(value: f32) -> String {
    if (0.0..=100.0).contains(&value) {
        format!("{value:.0}%")
    } else {
        DASH.into()
    }
}

fn resolution([w, h]: [u32; 2]) -> String {
    if w == 0 || h == 0 {
        DASH.into()
    } else {
        format!("{w} × {h}")
    }
}

fn graph(p: &mut Painter, r: Rect, data: &[f32]) {
    let known = |v: f32| v.is_finite() && v > 0.;
    let peak = data
        .iter()
        .copied()
        .filter(|&v| known(v))
        .fold(0., f32::max);
    if peak == 0. {
        p.text_mid(DASH, r.x + r.w / 2., r.y + r.h / 2., bold(24.), TEXT_DIM);
        return;
    }
    let top = (peak / 10.).ceil().max(1.) * 10.;
    let left = r.x + 82.;
    for i in 0..=2 {
        let f = i as f32 * 0.5;
        let y = r.bottom() - f * r.h;
        let tick = format!("{:.0} ms", top * f);
        p.text_right_mid(&tick, left - 15., y, bold(13.), TEXT_DIM, false);
        p.rect(Rect::new(left, y, r.right() - left, 1.), LINE, 0.);
    }
    let dx = (r.right() - left) / 59.;
    let mut previous = None;
    for (i, &v) in data.iter().enumerate() {
        if !known(v) {
            previous = None;
            continue;
        }
        let x = r.right() - (data.len() - 1 - i) as f32 * dx;
        let y = r.bottom() - (v / top) * r.h;
        if let Some(from) = previous {
            p.segment(from, [x, y], 2.4, ACCENT);
        }
        previous = Some([x, y]);
    }
    if let Some([x, y]) = previous {
        p.rect_free(Rect::new(x - 4., y - 4., 8., 8.), ACCENT, 4.);
    }
}

pub(super) fn paint(p: &mut Painter, fw: f32, fh: f32, sample: Option<&Sample>) {
    let x = (fw - 1320.) / 2.;
    let y = (fh - 704.) / 2.;
    let right = x + 1320.;
    p.logo(Rect::new(x, y, 56., 44.), 1.);
    p.text_left_mid("Live statistics", x + 72., y + 22., bold(24.), TEXT, false);
    let Some(s) = sample.filter(|s| s.count > 0) else {
        p.text_mid(
            "Waiting for game statistics…",
            fw / 2.,
            fh / 2.,
            bold(24.),
            TEXT_DIM,
        );
        return;
    };
    let time = format!(
        "{:02}:{:02}:{:02}",
        s.seconds / 3600,
        s.seconds / 60 % 60,
        s.seconds % 60
    );
    p.text_right_mid(
        "Play time",
        right - 116.,
        y + 22.,
        bold(15.),
        TEXT_DIM,
        false,
    );
    p.text_right_mid(&time, right, y + 22., bold(20.), TEXT, false);
    let card = clip_text(p, label(&s.card), 660., bold(17.));
    p.text_mid(&card, fw / 2., y + 22., bold(17.), TEXT_DIM);

    let centre = |i: usize| x + 165. + i as f32 * 330.;
    plate(p, Rect::new(x, y + 74., 1320., 352.), 16., 5.);
    for (i, (name, value)) in [
        ("Output FPS", rate(s.fps, "")),
        ("Rendered FPS", rate(s.base, "")),
        ("1% low FPS", rate(s.low, "")),
        ("Frame time", rate(s.ms, "ms")),
    ]
    .into_iter()
    .enumerate()
    {
        let cx = centre(i);
        p.text_mid(name, cx, y + 109., bold(17.), TEXT_DIM);
        let value = clip_text(p, &value, 306., bold(48.));
        p.text_mid(
            &value,
            cx,
            y + 161.,
            bold(48.),
            if i == 0 { ACCENT } else { TEXT },
        );
    }
    let n = (s.count as usize).min(s.graph.len());
    let title = if n == 1 {
        "Frame time  ·  1 frame".into()
    } else {
        format!("Frame time  ·  Last {n} frames")
    };
    p.text_left_mid(&title, x + 30., y + 228., bold(15.), TEXT_DIM, false);
    graph(p, Rect::new(x + 14., y + 264., 1268., 125.), &s.graph[..n]);

    let video = if s.vram > 0. && s.vram.is_finite() && s.total > 0. && s.total.is_finite() {
        format!("{:.1} / {:.1} GB", s.vram, s.total)
    } else {
        rate(s.vram, "GB")
    };
    let upscaler = match (label(&s.upscaler), label(&s.quality)) {
        (name, DASH) | (name @ DASH, _) => name.into(),
        (name, quality) => format!("{name}  ·  {quality}"),
    };
    for (row, cells) in [
        [
            ("GPU load", load(s.gpu)),
            ("CPU load", load(s.cpu)),
            ("Video memory", video),
            ("Game RAM", rate(s.ram, "GB")),
        ],
        [
            ("Render resolution", resolution(s.render)),
            ("Output resolution", resolution(s.output)),
            ("Upscaler", upscaler),
            (
                "Frame generation",
                label(&s.generation).replace("Frame generation off", "Off"),
            ),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let top = y + 446. + row as f32 * 134.;
        plate(p, Rect::new(x, top, 1320., 114.), 16., 4.);
        for (i, (name, value)) in cells.into_iter().enumerate() {
            let cx = centre(i);
            if i > 0 {
                p.rect(Rect::new(cx - 165., top + 25., 1., 64.), LINE, 0.);
            }
            p.text_mid(name, cx, top + 35., bold(15.), TEXT_DIM);
            let font = if row == 0 { bold(24.) } else { bold(20.) };
            let value = clip_text(p, &value, 302., font);
            p.text_mid(&value, cx, top + 75., font, TEXT);
        }
    }
}

#[test]
fn live_unknown_values_are_not_zeroes() {
    assert_eq!(load(0.), "0%");
    assert_eq!(load(f32::NAN), DASH);
    assert_eq!(rate(0., "GB"), DASH);
    assert_eq!(rate(f32::INFINITY, "ms"), DASH);
    assert_eq!(resolution([0, 1440]), DASH);
    assert_eq!(label(&[255]), DASH);
}
