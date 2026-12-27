//! HUATWENI LAUNCHER, and START, in the lettering of the owner's logo. It is no font: the shapes and their
//! places are measured in the 1254 px picture, like the mark above them.
use super::super::*;
use super::mark::{P2, area, fill_rows};
use std::f32::consts::PI;

pub(super) const FIRST: &str = "HUATWENI";
pub(super) const SECOND: &str = "LAUNCHER";

/// Upper and lower edge of the letters in each line.
const LINE1: (f32, f32) = (873.4, 953.8);
const LINE2: (f32, f32) = (996.75, 1030.6);
/// Where each letter begins, and where the line ends.
const AT1: [f32; 9] = [
    209.0, 329.2, 435.2, 545.2, 645.0, 808.1, 910.7, 1029.0, 1046.0,
];
const AT2: [f32; 9] = [
    328.0, 401.4, 487.8, 569.7, 652.1, 733.0, 818.0, 894.0, 926.6,
];

/// How picture pixels become places on the page.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub cx: f32,
    pub top: f32,
    pub unit: f32,
}

impl Place {
    fn at(&self, [x, y]: P2) -> P2 {
        [
            self.cx + (x - super::mark::MARK_X) * self.unit,
            self.top + (y - super::mark::MARK_TOP) * self.unit,
        ]
    }
}

struct Pen<'a, 'b> {
    p: &'a mut Painter<'b>,
    place: Place,
    color: Rgba,
}

impl Pen<'_, '_> {
    /// An upright rectangle, exact to a part of a pixel.
    fn bar(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let ([x0, y0], [x1, y1]) = (self.place.at([x0, y0]), self.place.at([x1, y1]));
        self.p
            .rect_free(Rect::new(x0, y0, x1 - x0, y1 - y0), self.color, 0.);
    }

    /// Any closed outline. A fine line runs just inside it and gives every edge, however it
    /// leans, the same soft pixel; the rest is filled in rows.
    fn shape(&mut self, outline: &[P2]) {
        let n = outline.len();
        let half = 0.65 / self.p.s;
        let v: Vec<P2> = outline.iter().map(|v| self.place.at(*v)).collect();
        let inward = area(&v).signum() * half;
        let normal = |i: usize| {
            let (a, b) = (v[i % n], v[(i + 1) % n]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
            [(a[1] - b[1]) / len, (b[0] - a[0]) / len]
        };
        let inner: Vec<P2> = (0..n)
            .map(|i| {
                let (a, b) = (normal(i + n - 1), normal(i));
                // Both edges move in by the same way; the corner stays where they meet.
                let k = inward / (1. + a[0] * b[0] + a[1] * b[1]).max(0.2);
                [v[i][0] + (a[0] + b[0]) * k, v[i][1] + (a[1] + b[1]) * k]
            })
            .collect();
        fill_rows(self.p, &inner, |_| self.color);
        for i in 0..n {
            self.p
                .segment(inner[i], inner[(i + 1) % n], half * 2., self.color);
        }
    }

    fn letter(&mut self, line: usize, i: usize) {
        let (t, b) = if line == 0 { LINE1 } else { LINE2 };
        match (line, i) {
            // H
            (0, 0) => self.h([209.0, 226.3, 275.2, 292.5], t, b, 905.9, 919.9),
            (1, 5) => self.h([733.0, 741.0, 759.7, 767.4], t, b, 1010.3, 1016.4),
            // U
            (0, 1) => self.shape(&bowl(370.35, t, 920.2, (41.15, 35.0), (23.65, 19.7))),
            (1, 2) => self.shape(&bowl(504.3, t, 1017.2, (16.5, 13.95), (9.15, 7.05))),
            // A
            (0, 2) => {
                self.shape(&[
                    [481.7, t],
                    [491.1, t],
                    [537.2, b],
                    [518.3, b],
                    [486.4, 897.6],
                    [454.4, b],
                    [435.2, b],
                ]);
                self.bar(463.0, 923.1, 509.8, 935.9);
            }
            (1, 1) => {
                self.shape(&[
                    [419.4, t],
                    [424.7, t],
                    [442.4, b],
                    [434.3, b],
                    [422.0, 1007.7],
                    [409.9, b],
                    [401.4, b],
                ]);
                self.bar(413.6, 1017.5, 430.3, 1023.3);
            }
            // T
            (0, 3) => {
                self.bar(545.2, t, 622.5, 887.5);
                self.bar(575.9, 880., 593.0, b);
            }
            // W
            (0, 4) => self.shape(&[
                [645.0, t],
                [663.9, t],
                [684.9, 928.4],
                [709.8, t],
                [716.0, t],
                [740.4, 928.4],
                [762.6, t],
                [781.2, t],
                [747.4, b],
                [734.2, b],
                [712.4, 904.1],
                [690.1, b],
                [677.5, b],
            ]),
            // E
            (0, 5) => self.e(
                [808.1, 825.2, 876.2, 870.1, 877.0],
                t,
                b,
                [887.5, 906.0, 919.8, 939.3],
            ),
            (1, 6) => self.e(
                [818.0, 825.2, 845.7, 842.8, 846.2],
                t,
                b,
                [1003.1, 1010.4, 1016.0, 1024.8],
            ),
            // N
            (0, 6) => self.n([910.7, 927.4, 978.0, 994.9], t, b, 11.0, (885.3, 941.7)),
            (1, 3) => self.n([569.7, 577.2, 596.6, 603.9], t, b, 5.4, (1001.2, 1025.9)),
            // I
            (0, 7) => self.bar(1029.0, t, 1046.0, b),
            // L
            (1, 0) => {
                self.bar(328.0, t, 335.5, b);
                self.bar(330.0, 1024.2, 355.2, b);
            }
            // C
            (1, 4) => self.shape(&cup()),
            // R
            (1, 7) => {
                self.bar(894.0, t, 902.0, b);
                let mut d = vec![[897., t]];
                d.extend(arc([913.2, 1009.3], (12.9, 12.45), -0.5, 0.5, 18));
                d.extend([[897., 1021.75], [897., 1015.1]]);
                d.extend(arc([912.6, 1009.2], (5.1, 6.0), 0.5, -0.5, 14));
                d.push([897., 1003.1]);
                self.shape(&d);
                self.shape(&[[909.6, 1018.4], [918.4, 1018.4], [926.6, b], [917.9, b]]);
            }
            _ => {}
        }
    }

    fn h(&mut self, x: [f32; 4], t: f32, b: f32, from: f32, to: f32) {
        self.bar(x[0], t, x[1], b);
        self.bar(x[2], t, x[3], b);
        self.bar(x[1] - 2., from, x[2] + 2., to);
    }
    /// Stem and its right edge, then where each of the three arms ends.
    fn e(&mut self, x: [f32; 5], t: f32, b: f32, y: [f32; 4]) {
        self.bar(x[0], t, x[1], b);
        self.bar(x[0] + 2., t, x[2], y[0]);
        self.bar(x[0] + 2., y[1], x[3], y[2]);
        self.bar(x[0] + 2., y[3], x[4], b);
    }
    /// Two stems and the diagonal, whose corners are only `flat` wide: it cuts into the stems.
    /// Its upper edge ends at `high` on the right side, its lower one begins at `low` on the left.
    fn n(&mut self, x: [f32; 4], t: f32, b: f32, flat: f32, (low, high): (f32, f32)) {
        let upper = t + (high - t) * (x[2] - x[0] - flat) / (x[3] - x[0] - flat);
        let lower = low + (b - low) * (x[1] - x[0]) / (x[3] - x[0] - flat);
        self.shape(&[
            [x[0], t],
            [x[0] + flat, t],
            [x[2], upper],
            [x[2], t],
            [x[3], t],
            [x[3], b],
            [x[3] - flat, b],
            [x[1], lower],
            [x[1], b],
            [x[0], b],
        ]);
    }
}

/// Points on an ellipse around `c`, angles in half turns: 0 is right, 0.5 below.
fn arc(c: P2, (rx, ry): (f32, f32), from: f32, to: f32, steps: usize) -> impl Iterator<Item = P2> {
    (0..=steps).map(move |i| {
        let (sin, cos) = (PI * (from + (to - from) * i as f32 / steps as f32)).sin_cos();
        [c[0] + rx * cos, c[1] + ry * sin]
    })
}
/// The U: upright sides down to `turn`, then half an ellipse outside and one inside.
fn bowl(cx: f32, t: f32, turn: f32, outer: (f32, f32), inner: (f32, f32)) -> Vec<P2> {
    let mut v = vec![[cx + outer.0, t]];
    v.extend(arc([cx, turn], outer, 0., 1., 30));
    v.extend([[cx - outer.0, t], [cx - inner.0, t]]);
    v.extend(arc([cx, turn], inner, 1., 0., 24));
    v.push([cx + inner.0, t]);
    v
}
/// The C, whose ends open a little wider than an ellipse.
fn cup() -> Vec<P2> {
    let c = [671.0, 1013.75];
    let mirror = |[x, y]: P2| [x, 2. * c[1] - y];
    let mut v: Vec<P2> = vec![[685.4, 1000.9], [681.0, 998.0], [676.2, 996.6]];
    v.extend(arc(c, (18.9, 17.45), 1.5, 0.5, 34));
    v.extend(
        [
            [676.2, 996.6],
            [681.0, 998.0],
            [685.4, 1000.9],
            [681.2, 1005.7],
        ]
        .map(mirror),
    );
    v.extend([[678.6, 1004.1], [675.2, 1003.5]].map(mirror));
    v.extend(arc(c, (10.7, 10.4), 0.5, 1.5, 26));
    v.extend([[675.2, 1003.5], [678.6, 1004.1], [681.2, 1005.7]]);
    v
}

/// Draws the first `shown` characters of "HUATWENI LAUNCHER", the space being one of them.
pub(super) fn paint(p: &mut Painter, place: Place, shown: usize, first: Rgba, second: Rgba) {
    let mut pen = Pen {
        p,
        place,
        color: first,
    };
    for i in 0..shown.min(FIRST.len()) {
        pen.letter(0, i);
    }
    pen.color = second;
    for i in 0..shown.saturating_sub(FIRST.len() + 1).min(SECOND.len()) {
        pen.letter(1, i);
    }
}

/// S, T, A, R, T: how wide each is and the gap after it, in the measure of LAUNCHER. The gaps
/// differ so that they look even: beside the slopes of an A there is room already.
const START: [(f32, f32); 5] = [(30.4, 15.5), (32.6, 9.0), (41.0, 14.0), (32.6, 12.5), (32.6, 0.)];

/// START for the button, in the lettering of LAUNCHER, centred on `cx` and `cy`, `tall` high.
pub(super) fn start(p: &mut Painter, cx: f32, cy: f32, tall: f32, color: Rgba) {
    let (t, b) = LINE2;
    let unit = tall / (b - t);
    let mut x = -START.iter().map(|(w, gap)| w + gap).sum::<f32>() * 0.5;
    for (i, (w, gap)) in START.into_iter().enumerate() {
        // Letters LAUNCHER has keep their own shape and are only moved here.
        let from = match i {
            2 => AT2[1],
            3 => AT2[7],
            _ => 0.,
        };
        let place = Place {
            cx: cx + (x - from + super::mark::MARK_X) * unit,
            top: cy - ((t + b) * 0.5 - super::mark::MARK_TOP) * unit,
            unit,
        };
        let mut pen = Pen { p, place, color };
        match i {
            0 => pen.shape(&ess([w * 0.5, (t + b) * 0.5])),
            2 => pen.letter(1, 1),
            3 => pen.letter(1, 7),
            _ => {
                pen.bar(0., t, w, t + 6.3);
                pen.bar(w * 0.5 - 4., t + 5., w * 0.5 + 4., b);
            }
        }
        x += w + gap;
    }
}

/// The S around `c`: one stroke of even width, the same when turned upside down.
fn ess(c: P2) -> Vec<P2> {
    const HALF: f32 = 3.3;
    // The middle of the stroke from its upper end to the centre; the rest mirrors it.
    let (rx, high, turn) = (11.9, -14.1, -7.4);
    let mut mid: Vec<P2> = arc([0., turn], (rx, turn - high), -0.22, -1., 26).collect();
    let bend = |t: f32| {
        let (u, k) = (1. - t, 9.6);
        let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
        [rx * (c + d - a - b), turn * (a + b - c - d) + k * (b - c)]
    };
    mid.extend((1..=12).map(|i| bend(i as f32 / 24.)));
    let rest: Vec<P2> = mid.iter().rev().skip(1).map(|[x, y]| [-x, -y]).collect();
    mid.extend(rest);
    let side = |i: usize, way: f32| {
        let (a, b) = (mid[i.saturating_sub(1)], mid[(i + 1).min(mid.len() - 1)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let k = way * HALF / dx.hypot(dy);
        [c[0] + mid[i][0] - dy * k, c[1] + mid[i][1] + dx * k]
    };
    let mut v: Vec<P2> = (0..mid.len()).map(|i| side(i, 1.)).collect();
    v.extend((0..mid.len()).rev().map(|i| side(i, -1.)));
    v
}

/// The caret after `shown` characters: where the next letter goes, as tall as its line.
pub(super) fn caret(place: Place, shown: usize) -> Rect {
    let (line, i, at) = match shown.checked_sub(FIRST.len() + 1) {
        Some(i) => (LINE2, i.min(8), AT2),
        None => (LINE1, shown.min(8), AT1),
    };
    let x = at[i] + if i == 8 { 12. } else { 0. };
    let [x, y] = place.at([x, line.0]);
    Rect::new(x, y, 5. * place.unit, (line.1 - line.0) * place.unit)
}

#[test]
fn letters_stay_in_their_places() {
    // Every letter starts where the caret stood before it, and none runs into the next.
    for at in [AT1, AT2] {
        assert!(at.windows(2).all(|w| w[0] + 8. < w[1]));
    }
    let place = Place {
        cx: 624.,
        top: 199.,
        unit: 1.,
    };
    for (shown, x) in [(0, AT1[0]), (7, AT1[7]), (9, AT2[0]), (16, AT2[7])] {
        assert_eq!(caret(place, shown).x, x);
    }
    assert!(caret(place, 17).x > AT2[8]);
    let c = cup();
    assert!(
        c.iter()
            .all(|v| (651.0..686.5).contains(&v[0]) && (996.0..1031.5).contains(&v[1]))
    );
}

#[test]
fn start_is_as_tall_and_wide_as_its_letters() {
    // The S fills its place between the lines, round letters reaching a little over them.
    let (t, b) = LINE2;
    let half = START[0].0 * 0.5;
    let s = ess([half, (t + b) * 0.5]);
    for (i, low, high) in [(0, 0., half * 2.), (1, t, b)] {
        let min = s.iter().map(|v| v[i]).fold(f32::MAX, f32::min);
        let max = s.iter().map(|v| v[i]).fold(f32::MIN, f32::max);
        assert!((min - low).abs() < 0.7 && (max - high).abs() < 0.7, "{min} {max}");
    }
    // The letters taken over from LAUNCHER are as wide as START counts them.
    assert!((START[2].0 - (442.4 - AT2[1])).abs() < 0.1);
    assert!((START[3].0 - (AT2[8] - AT2[7])).abs() < 0.1);
}
