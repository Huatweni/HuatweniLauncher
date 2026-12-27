//! The logo of the opening scene as a solid thing. Two lines of light leave the tip of the V and
//! draw the letters in space while the camera pulls back; the letters fill, and the sun rises
//! behind them and lights their inner edges.
//!
//! Points are in the pixels of the owner's 1254 px picture. They go through a small camera and
//! are drawn as rows one device pixel high, so slanted edges stay clean without any new shape
//! in the renderer. Nothing is decoded, loaded or kept between frames.
use super::super::kit::LIGHT;
use super::super::*;
use super::ease;
use std::f32::consts::PI;

pub(super) type P2 = [f32; 2];

/// The V and the I as one closed line: down the V, up to the I, around it, and back along the
/// inside.
const OUTLINE: [P2; 9] = [
    [314., 357.],
    [627., 803.],
    [864., 462.],
    [864., 803.],
    [934., 803.],
    [934., 357.],
    [852., 357.],
    [627., 672.],
    [399., 357.],
];
/// The two edges inside the V, where the sun shines.
const INNER: [usize; 2] = [6, 7];
const TOP: f32 = 357.;
const BOTTOM: f32 = 803.;
/// The upper edge of the sun, and with it of the whole mark.
pub(super) const MARK_TOP: f32 = 199.;
pub(super) const MARK_X: f32 = 624.;
const PIVOT: P2 = [MARK_X, 580.];
/// How far the camera stands away, and how thick the letters are.
const EYE: f32 = 2400.;
const DEPTH: f32 = 104.;

// Seconds from the first frame.
const DRAW: (f32, f32) = (0.10, 1.30);
const SOLID: (f32, f32) = (1.18, 1.92);
const SUN: (f32, f32) = (1.72, 2.66);
/// The camera moves through all of it, so nothing ever stands still before the end.
const SHOT: (f32, f32) = (0., 2.66);
/// The sun is up and the camera at rest: the name can be typed.
pub(super) const DONE_MS: u128 = 2640;

const VIOLET: Rgba = Rgba::hex(0xc810ff);
const BLUE: Rgba = Rgba::hex(0x4488ff);
const PINK: Rgba = Rgba::hex(0xff0a9c);
const GOLD: Rgba = Rgba::hex(0xffa845);
const DAWN: Rgba = Rgba::hex(0xffe9b8);
const DEEP: Rgba = Rgba::hex(0x1a0046);

fn part(t: f32, (from, to): (f32, f32)) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}
fn lerp(a: P2, b: P2, t: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn length(a: P2, b: P2) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
fn edges() -> impl Iterator<Item = (P2, P2)> {
    (0..OUTLINE.len()).map(|i| (OUTLINE[i], OUTLINE[(i + 1) % OUTLINE.len()]))
}
/// Twice the signed area: which way round the points go on the screen.
pub(super) fn area(points: &[P2]) -> f32 {
    (0..points.len())
        .map(|i| (points[i], points[(i + 1) % points.len()]))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

/// Where the mark stands on the page: `cx` its middle, `top` its upper edge, `unit` the size of
/// one picture pixel.
#[derive(Clone, Copy)]
pub(super) struct Stage {
    pub cx: f32,
    pub top: f32,
    pub unit: f32,
}

struct Camera {
    stage: Stage,
    /// The height on the page the mark turns around.
    base: f32,
    yaw: (f32, f32),
    pitch: (f32, f32),
}

impl Camera {
    fn at(stage: Stage, t: f32) -> Self {
        // From close by and far round the side to its place, slower and slower.
        let left = (1. - ease(part(t, SHOT))).powf(1.7);
        Camera {
            stage: Stage {
                unit: stage.unit * (1. + 0.22 * left),
                top: stage.top,
                cx: stage.cx,
            },
            base: stage.top + (PIVOT[1] - MARK_TOP) * stage.unit,
            yaw: (0.27 + 0.62 * left).sin_cos(),
            pitch: (0.12 + 0.16 * left).sin_cos(),
        }
    }
    /// The place on the page, how far away, and the scale there. `z` goes into the picture.
    fn see(&self, [x, y]: P2, z: f32) -> (P2, f32, f32) {
        let (x, y) = (x - PIVOT[0], y - PIVOT[1]);
        let (sin, cos) = self.yaw;
        let (x, z) = (x * cos + z * sin, z * cos - x * sin);
        let (sin, cos) = self.pitch;
        let (y, z) = (y * cos - z * sin, z * cos + y * sin);
        let k = EYE / (EYE + z) * self.stage.unit;
        ([self.stage.cx + x * k, self.base + y * k], z, k)
    }
    fn page(&self, at: P2, z: f32) -> P2 {
        self.see(at, z).0
    }
}

/// Calls `row(middle, top, height)` for every device pixel row between `y0` and `y1`.
/// Rows get two pixels high on huge screens, so the scene never nears the frame's quad limit.
fn rows(p: &mut Painter, y0: f32, y1: f32, mut row: impl FnMut(&mut Painter, f32, f32, f32)) {
    let s = p.s;
    let step = (((y1 - y0) * s / 1100.).ceil()).max(1.);
    let mut r = (y0 * s).floor();
    while r < y1 * s {
        row(p, (r + step * 0.5) / s, r / s, step / s);
        r += step;
    }
}

/// Fills a shape that no row cuts more than 16 times. `color` gives each row's colour.
pub(super) fn fill_rows(p: &mut Painter, shape: &[P2], color: impl Fn(f32) -> Rgba) {
    let low = shape.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    let high = shape.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
    rows(p, low, high, |p, y, top, h| {
        let c = color(y);
        if c.a == 0 {
            return;
        }
        let (mut cuts, mut n) = ([0f32; 16], 0);
        for i in 0..shape.len() {
            let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
            if (a[1] <= y) != (b[1] <= y) && n < cuts.len() {
                cuts[n] = a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]);
                n += 1;
            }
        }
        cuts[..n].sort_by(f32::total_cmp);
        for pair in cuts[..n].as_chunks::<2>().0 {
            p.rect_free(Rect::new(pair[0], top, pair[1] - pair[0], h), c, 0.);
        }
    });
}

/// The same, with nearly level edges smoothed: rows alone would show steps there.
fn fill(p: &mut Painter, shape: &[P2], color: impl Fn(f32) -> Rgba) {
    fill_rows(p, shape, &color);
    for i in 0..shape.len() {
        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
        let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
        if dy < dx * 0.6 && dy * p.s > 0.1 {
            p.segment(a, b, 1. / p.s, color((a[1] + b[1]) * 0.5));
        }
    }
}

/// Everything of the mark at `t` seconds. `glint` 0..1 runs a light once around its edges.
pub(super) fn paint(p: &mut Painter, stage: Stage, t: f32, glint: f32) {
    let cam = Camera::at(stage, t);
    if t > SUN.0 {
        sun(p, &cam, t);
    }
    if t > SOLID.0 {
        letters(p, &cam, t);
        rims(p, &cam, t, glint);
    }
    if t < SOLID.1 {
        lines(p, &cam, t);
    }
}

fn letters(p: &mut Painter, cam: &Camera, t: f32) {
    let (top, bottom) = (
        cam.page([MARK_X, TOP], 0.)[1],
        cam.page([MARK_X, BOTTOM], 0.)[1],
    );
    let level = |y: f32| ((y - top) / (bottom - top)).clamp(0., 1.);
    // They fill from the tip upwards, a little hot where the light still works.
    let wet = ease(part(t, SOLID)) * 1.35;
    let filled = |f: f32| ease((wet - (1. - f)) / 0.35);
    let hot = |c: Rgba, f: f32| c.mix_srgb(LIGHT, 0.12 * (1. - filled(f)));
    let warmth = ease(part(t, SUN));
    let hue = |f: f32| VIOLET.mix_srgb(BLUE, f);
    let front = OUTLINE.map(|v| cam.page(v, 0.));
    let facing = area(&front).signum();
    let mut walls: Vec<(f32, [P2; 4], f32, f32)> = edges()
        .enumerate()
        .filter_map(|(i, (a, b))| {
            // The walls inside the V stand in the light of the sun.
            let sunlit = if INNER.contains(&i) { warmth } else { 0. };
            let ((a0, z0, _), (b0, z1, _)) = (cam.see(a, 0.), cam.see(b, 0.));
            let ((a1, z2, _), (b1, z3, _)) = (cam.see(a, DEPTH), cam.see(b, DEPTH));
            let wall = [a0, b0, b1, a1];
            // Light from the upper left: the more a wall faces it, the brighter.
            let len = length(a, b);
            let normal = [(a[1] - b[1]) / len, (b[0] - a[0]) / len];
            let lit = (normal[0] * -0.45 + normal[1] * -0.89) * facing;
            (area(&wall) * facing < -0.5).then_some((z0 + z1 + z2 + z3, wall, lit, sunlit))
        })
        .collect();
    walls.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, wall, lit, sunlit) in walls {
        fill(p, &wall, |y| {
            let f = level(y);
            let c = hue(f).mix_srgb(DEEP, 0.60 - 0.24 * lit);
            c.mix_srgb(PINK, 0.34 * sunlit * (1. - f)).alpha(filled(f))
        });
    }
    fill(p, &front, |y| {
        hot(hue(level(y)), level(y)).alpha(filled(level(y)))
    });
}

/// A fine light along the front edges, and the glint that runs around them once at the end.
fn rims(p: &mut Painter, cam: &Camera, t: f32, glint: f32) {
    let on = ease(part(t, (SOLID.1 - 0.2, SHOT.1)));
    if on <= 0. {
        return;
    }
    let u = cam.stage.unit;
    let total: f32 = edges().map(|(a, b)| length(a, b)).sum();
    const REACH: f32 = 330.;
    let head = -REACH + ease(glint) * (total + REACH * 2.);
    let running = glint > 0. && glint < 1.;
    let warmth = ease(part(t, SUN));
    let mut along = 0.;
    for (i, (a, b)) in edges().enumerate() {
        let len = length(a, b);
        // Edges that look up and to the left catch the light.
        let lit = ((b[0] - a[0]) * -0.89 + (a[1] - b[1]) * 0.45) / len;
        let base = (0.10 + 0.34 * lit.max(0.)) * on;
        p.segment(cam.page(a, 0.), cam.page(b, 0.), 1.7 * u, LIGHT.alpha(base));
        if INNER.contains(&i) {
            p.segment(
                cam.page(a, 0.),
                cam.page(b, 0.),
                2.6 * u,
                DAWN.mix_srgb(PINK, 0.45).alpha(0.75 * warmth),
            );
        }
        if running {
            let n = (len / 16.).ceil();
            for i in 0..n as usize {
                let (f, g) = (i as f32 / n, (i + 1) as f32 / n);
                let near = 1. - ((along + len * (f + g) * 0.5 - head) / REACH).abs();
                if near > 0. {
                    let (a, b) = (cam.page(lerp(a, b, f), 0.), cam.page(lerp(a, b, g), 0.));
                    p.segment(a, b, 3.2 * u, LIGHT.alpha(0.7 * near * near));
                }
            }
        }
        along += len;
    }
}

fn sun(p: &mut Painter, cam: &Camera, t: f32) {
    // Quick out of the V, slow into its place.
    let up = 1. - (1. - part(t, SUN)).powi(3);
    let (mid, _, k) = cam.see([625., 362.], 60.);
    let mid = [mid[0], mid[1] + 400. * (1. - up) * k];
    // The moment it breaks the horizon a thin, wide flare opens and closes again.
    let flare = (PI * part(t, (SUN.0 + 0.10, SUN.1 - 0.10))).sin().powi(2);
    if flare > 0.01 {
        let y = cam.page([MARK_X, TOP], 0.)[1];
        let wide = (560. + 260. * flare) * k;
        for (thick, a) in [(26., 0.05), (9., 0.13), (2.2, 0.75)] {
            let r = Rect::new(mid[0] - wide, y - thick * k * 0.5, wide * 2., thick * k);
            let c = DAWN.mix_srgb(PINK, if thick > 3. { 0.6 } else { 0.1 });
            p.gradient(r, [c.alpha(0.), c.alpha(a * flare), c.alpha(0.)], 90., 0.);
        }
    }
    // One soft round light behind everything.
    glow(p, mid, 400. * k, PINK.alpha(0.22 * up));
    let inner = [[399., TOP], [627., 672.], [852., TOP]].map(|v| cam.page(v, 0.));
    let wall = |a: P2, b: P2, y: f32| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]);
    let first = mid[1] - 163. * k;
    let last = (mid[1] + 194. * k).min(inner[1][1]);
    let s = p.s;
    rows(p, first, last, |p, y, top, h| {
        // Its own upright picture coordinates, 0 at its top.
        let own = (y - mid[1]) / k + 163.;
        // How much of a row a stripe covers, so the stripes glide instead of jumping by pixels.
        let covered = |a: f32, b: f32| ((own - a).min(b - own) * k * s + 0.5).clamp(0., 1.);
        let shown =
            covered(0., 210.) + covered(230., 259.) + covered(279., 308.) + covered(329., 357.);
        if shown <= 0. {
            return;
        }
        let lift = ((163. - own) / 163.).max(0.);
        let half = 196. * (1. - lift * lift).max(0.).sqrt() * k;
        // Between the letters it stays clear of their edges; the gap opens a little downwards.
        let (mut left, mut right) = (mid[0] - half, mid[0] + half);
        let gap = (10. + 0.075 * ((y - inner[0][1]) / k).max(0.)) * k;
        left = left.max(wall(inner[0], inner[1], y) + gap);
        right = right.min(wall(inner[2], inner[1], y) - gap);
        if right > left {
            let c = GOLD.mix_srgb(PINK, (own / 214.).clamp(0., 1.));
            p.rect_free(
                Rect::new(left, top, right - left, h),
                c.alpha(shown.min(1.)),
                0.,
            );
        }
    });
    // The top of the disc is too level for rows alone: a hairline rounds it off. While it rises
    // its rim is bright with first light, which goes as it reaches its place.
    let dawn = 1. - ease(part(t, (SUN.1 - 0.34, SUN.1)));
    let rim = |i: i32| {
        let (sin, cos) = (i as f32 * 0.05).sin_cos();
        // Half a pixel inside, so its outer side lies on the edge of the disc.
        [
            mid[0] + (196. * k - 0.5 / s) * sin,
            mid[1] - (163. * k - 0.5 / s) * cos,
        ]
    };
    for i in -20..20 {
        let (a, b) = (rim(i), rim(i + 1));
        let free = |v: P2| {
            v[0] > wall(inner[0], inner[1], v[1]) + 14. * k
                && v[0] < wall(inner[2], inner[1], v[1]) - 14. * k
        };
        if free(a) && free(b) {
            let own = ((a[1] + b[1]) * 0.5 - mid[1]) / k + 163.;
            p.segment(
                a,
                b,
                1. / s,
                GOLD.mix_srgb(PINK, (own / 214.).clamp(0., 1.)),
            );
            if dawn > 0. {
                // It thins out towards the sides.
                let edge = 1. - (i as f32 / 20.).powi(2);
                p.segment(a, b, (5. * k).max(2.2 / s), DAWN.alpha(dawn * edge.max(0.)));
            }
        }
    }
}

/// A round light that fades from its middle outwards, as one quad.
fn glow(p: &mut Painter, at: P2, reach: f32, c: Rgba) {
    let core = Rect::new(at[0] - 1., at[1] - 1., 2., 2.);
    p.border(core, c.with_alpha(0), 1., 1., Some((c, reach)));
}

/// The two ways from the tip of the V to where the lines meet, at the inner top of the I.
/// They are almost equally long.
const WAYS: [&[usize]; 2] = [&[1, 2, 3, 4, 5, 6], &[1, 0, 8, 7, 6]];

/// The letters as clean lines of light that draw themselves. They melt into the filled letters.
fn lines(p: &mut Painter, cam: &Camera, t: f32) {
    if t <= DRAW.0 {
        return;
    }
    let u = cam.stage.unit;
    // Light can't be seen on a light page: there the lines are drawn in ink.
    let white = if p.on_light { DEEP } else { LIGHT };
    let go = part(t, DRAW);
    // Slow away from the tip, quick along the letters, slow into the end.
    let go = 0.25 * go + 0.75 * ease(go);
    let melt = ease(part(t, (SOLID.0 + 0.3, SOLID.1)));
    // Finished lines cool from white to the colour of the letters.
    let hue = |y: f32| VIOLET.mix_srgb(BLUE, ((y - TOP) / (BOTTOM - TOP)).clamp(0., 1.));
    let heads = WAYS.map(|way| {
        let total: f32 = way
            .windows(2)
            .map(|w| length(OUTLINE[w[0]], OUTLINE[w[1]]))
            .sum();
        let drawn = go * total;
        let mut before = 0.;
        let mut head = OUTLINE[way[0]];
        for w in way.windows(2) {
            let (a, b) = (OUTLINE[w[0]], OUTLINE[w[1]]);
            let len = length(a, b);
            let shown = ((drawn - before) / len).min(1.);
            if shown <= 0. {
                break;
            }
            head = lerp(a, b, shown);
            let (from, to) = (cam.page(a, 0.), cam.page(head, 0.));
            let mid = hue((a[1] + head[1]) * 0.5);
            // Many faint layers, so the glow has no steps.
            for layer in 0..12 {
                let width = 27. - 2. * layer as f32;
                p.segment(
                    from,
                    to,
                    width * u,
                    mid.alpha((0.012 + 0.0022 * layer as f32) * (1. - melt)),
                );
            }
            let n = (len * shown / 14.).ceil();
            for i in 0..n as usize {
                let (f, g) = (shown * i as f32 / n, shown * (i + 1) as f32 / n);
                let (v, w) = (lerp(a, b, f), lerp(a, b, g));
                let behind = drawn - before - len * (f + g) * 0.5;
                let heat = (1. - behind / 420.).max(0.).powi(2);
                let c =
                    hue((v[1] + w[1]) * 0.5).mix_srgb(white, (0.24 + 0.76 * heat) * (1. - melt));
                p.segment(
                    cam.page(v, 0.),
                    cam.page(w, 0.),
                    (2.8 + 1.4 * heat - 1.6 * melt) * u,
                    c,
                );
            }
            before += len;
        }
        head
    });
    // The light at each end. Where the two meet it flares up once and is gone.
    let after = ease(part(t, (DRAW.1, DRAW.1 + 0.34)));
    let born = ease(part(t, (DRAW.0, DRAW.0 + 0.2)));
    let meet = ease(part(t, (DRAW.1 - 0.12, DRAW.1 + 0.02)));
    let power = born * (1. - after);
    for head in heads {
        let at = cam.page(head, 0.);
        glow(
            p,
            at,
            (58. + 80. * meet) * u,
            hue(head[1]).mix_srgb(white, 0.35).alpha(0.40 * power),
        );
        glow(p, at, (15. + 13. * meet) * u, white.alpha(0.95 * power));
    }
}

#[test]
fn the_lines_cover_every_edge_once_and_meet() {
    let mut seen: Vec<_> = WAYS
        .iter()
        .flat_map(|way| way.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))))
        .collect();
    seen.sort();
    let mut all: Vec<_> = (0..OUTLINE.len())
        .map(|i| (i, (i + 1) % OUTLINE.len()))
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    all.sort();
    assert_eq!(seen, all);
    let long = WAYS.map(|way| {
        way.windows(2)
            .map(|w| length(OUTLINE[w[0]], OUTLINE[w[1]]))
            .sum::<f32>()
    });
    assert!((long[0] / long[1] - 1.).abs() < 0.05, "{long:?}");
    assert_eq!(WAYS[0].last(), WAYS[1].last());
}

#[test]
fn everything_rests_when_the_typing_begins() {
    let end = DONE_MS as f32 / 1000. + 0.03;
    assert!([DRAW.1, SOLID.1, SUN.1, SHOT.1].iter().all(|t| *t <= end));
    let stage = Stage {
        cx: 500.,
        top: 100.,
        unit: 0.5,
    };
    let places = |t: f32| OUTLINE.map(|v| Camera::at(stage, t).page(v, 0.));
    assert_eq!(places(end), places(60.));
    // At rest the mark keeps the place it has in the picture, give or take its small turn.
    for (seen, v) in places(60.).iter().zip(OUTLINE) {
        assert!((seen[0] - (500. + (v[0] - MARK_X) * 0.5)).abs() < 12.);
        assert!((seen[1] - (100. + (v[1] - MARK_TOP) * 0.5)).abs() < 12.);
    }
}
