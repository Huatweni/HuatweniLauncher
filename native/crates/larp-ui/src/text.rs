use std::collections::HashMap;

use fontdue::{Font, FontSettings};
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, GlyphId, Tag};

use crate::logo::Mask;

pub const ATLAS_SIZE: u32 = 2048;
const PAD: u32 = 1;

/// Inter (SIL OFL 1.1), the UI face.
pub static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
/// Montserrat (SIL OFL 1.1) only fills in glyphs Inter lacks.
pub static MONTSERRAT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Montserrat-Medium.ttf");
pub static MONTSERRAT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Montserrat-SemiBold.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
    /// Semibold for dark letters on a light fill, which look thinner than they are.
    OnLight,
    /// Regular, for the same.
    RegularOnLight,
}

/// Letters sit on quarters of a pixel, so the gaps between them are even.
const PHASES: i32 = 4;
/// From this size on a whole pixel is fine enough, and four pictures of a letter a waste.
const WHOLE_FROM: f32 = 40.0;

/// How the coverage is bent before the shader bends it once more (`UiParams::text_gamma`):
/// light letters on a dark ground glow and get a little thinner, dark ones on light get stronger.
const BEND_LIGHT: f32 = 1.12;
const BEND_DARK: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasGlyph {
    pub uv: [u16; 4],
    pub xmin: i32,
    pub ymin: i32,
    pub advance: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedGlyph {
    pub x: i32,
    pub y: i32,
    pub uv: [u16; 4],
}

#[derive(Debug)]
pub struct GlyphAtlas {
    pixels: Vec<u8>,
    cursor_x: u32,
    cursor_y: u32,
    row_h: u32,
    revision: u64,
    generation: u64,
    replacement: [u16; 4],
}

#[derive(Debug, PartialEq, Eq)]
pub struct AtlasFull;

pub const REPLACEMENT_W: u32 = 8;
pub const REPLACEMENT_H: u32 = 12;

fn replacement_box() -> [u8; (REPLACEMENT_W * REPLACEMENT_H) as usize] {
    let mut c = [0u8; (REPLACEMENT_W * REPLACEMENT_H) as usize];
    for y in 0..REPLACEMENT_H {
        for x in 0..REPLACEMENT_W {
            if x == 0 || y == 0 || x == REPLACEMENT_W - 1 || y == REPLACEMENT_H - 1 {
                c[(y * REPLACEMENT_W + x) as usize] = 255;
            }
        }
    }
    c
}

impl GlyphAtlas {
    fn new() -> Self {
        let mut a = Self {
            pixels: vec![0; (ATLAS_SIZE * ATLAS_SIZE) as usize],
            cursor_x: PAD,
            cursor_y: PAD,
            row_h: 0,
            revision: 0,
            generation: 0,
            replacement: [0; 4],
        };
        a.reserve_replacement();
        a
    }

    fn reserve_replacement(&mut self) {
        let boxed = replacement_box();
        self.replacement = self
            .insert(REPLACEMENT_W, REPLACEMENT_H, &boxed)
            .unwrap_or([0; 4]);
    }

    fn clear(&mut self) {
        self.pixels.fill(0);
        self.cursor_x = PAD;
        self.cursor_y = PAD;
        self.row_h = 0;
        self.revision += 1;
        self.generation += 1;
        self.reserve_replacement();
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn replacement_uv(&self) -> [u16; 4] {
        self.replacement
    }

    fn insert(&mut self, w: u32, h: u32, coverage: &[u8]) -> Result<[u16; 4], AtlasFull> {
        if self.cursor_x + w + PAD > ATLAS_SIZE {
            self.cursor_x = PAD;
            self.cursor_y += self.row_h + PAD;
            self.row_h = 0;
        }
        if self.cursor_y + h + PAD > ATLAS_SIZE || w + 2 * PAD > ATLAS_SIZE {
            return Err(AtlasFull);
        }
        let (x0, y0) = (self.cursor_x, self.cursor_y);
        for row in 0..h {
            let dst = ((y0 + row) * ATLAS_SIZE + x0) as usize;
            let src = (row * w) as usize;
            self.pixels[dst..dst + w as usize].copy_from_slice(&coverage[src..src + w as usize]);
        }
        self.cursor_x += w + PAD;
        self.row_h = self.row_h.max(h);
        self.revision += 1;
        Ok([x0 as u16, y0 as u16, (x0 + w) as u16, (y0 + h) as u16])
    }

    pub fn used_rows(&self) -> u32 {
        self.cursor_y + self.row_h + PAD
    }
}

pub struct TextSystem {
    /// Inter Regular and SemiBold, then the spare for each.
    fonts: [Font; 4],
    /// The two Inter faces again, for their kerning, which `fontdue` does not read.
    kerning: [Option<Face<'static>>; 2],
    pairs: HashMap<(usize, char, char), f32>,
    cache: HashMap<(Weight, u32, char, u8), AtlasGlyph>,
    masks: HashMap<Mask, [u16; 4]>,
    atlas: GlyphAtlas,
    overflowed: bool,
    scale_key: u32,
}

fn quantize(px: f32) -> u32 {
    (px * 4.0).round() as u32
}

/// Inter is spaced for running text; larger sizes want the letters a little closer. This is the
/// curve its makers publish, in pixels per letter.
fn tracking(px: f32) -> f32 {
    (-0.0223 + 0.185 * (-0.1745 * px).exp()) * px
}

/// The kerning between two glyphs in font units, from the face's `kern` feature.
fn pair(face: &Face, a: GlyphId, b: GlyphId) -> i16 {
    let Some(gpos) = face.tables().gpos else { return 0 };
    let Some(feature) = gpos.features.into_iter().find(|f| f.tag == Tag::from_bytes(b"kern")) else {
        return 0;
    };
    let mut sum = 0;
    for lookup in feature.lookup_indices.into_iter().filter_map(|i| gpos.lookups.get(i)) {
        for table in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(table) = table else { continue };
            let Some(at) = table.coverage().get(a) else { continue };
            let found = match table {
                PairAdjustment::Format1 { sets, .. } => sets.get(at).and_then(|s| s.get(b)),
                PairAdjustment::Format2 { classes, matrix, .. } => {
                    matrix.get((classes.0.get(a), classes.1.get(b)))
                }
            };
            if let Some((first, _)) = found {
                sum += first.x_advance;
                break;
            }
        }
    }
    sum
}

/// Heights of a face in pixels: small letters, capitals and tall small letters, and how far
/// round letters reach over a line.
#[derive(Clone, Copy)]
struct Lines {
    x: f32,
    cap: f32,
    tall: f32,
    over: f32,
}

/// Where the lines of a letter go, as (from, to) heights in pixels: its foot, the top of the
/// small letters and its own top land on whole pixels, so horizontal edges are sharp.
fn fit(l: Lines, c: char, bottom: f32, top: f32) -> Vec<(f32, f32)> {
    let near = |v: f32, line: f32| (v - line).abs() <= l.over * 1.6 + 0.02;
    let (x, tall) = (l.x.round().max(1.0), l.tall.round());
    let mut at = Vec::with_capacity(3);
    if near(bottom, 0.0) {
        at.push((bottom, 0.0));
    } else if c.is_alphabetic() && bottom < 0.0 {
        at.push((0.0, 0.0));
    }
    if c.is_lowercase() {
        if near(top, l.x) {
            at.push((top, x));
        } else if top > l.x {
            at.push((l.x, x));
            if near(top, l.tall) {
                at.push((top, tall.max(x + 1.0)));
            }
        }
    } else if near(top, l.cap) {
        at.push((top, l.cap.round().max(1.0)));
    }
    at
}

fn follow(at: &[(f32, f32)], y: f32) -> f32 {
    match at {
        [] => y,
        [(from, to)] => y - from + to,
        [first, .., last] => {
            if y <= first.0 {
                return y - first.0 + first.1;
            }
            if y >= last.0 {
                return y - last.0 + last.1;
            }
            let i = at.partition_point(|p| p.0 <= y).min(at.len() - 1);
            let (a, b) = (at[i - 1], at[i]);
            a.1 + (y - a.0) * (b.1 - a.1) / (b.0 - a.0).max(1e-4)
        }
    }
}

/// How much of each pixel from `first` on every fine step between two `edges` covers.
fn shares(edges: &[f32], first: i32, n: usize) -> Vec<Vec<(usize, f32)>> {
    edges
        .windows(2)
        .map(|e| {
            let (a, b) = (e[0].min(e[1]) - first as f32, e[0].max(e[1]) - first as f32);
            (a.floor().max(0.0) as usize..(b.ceil().max(0.0) as usize).min(n))
                .filter_map(|i| {
                    let part = b.min(i as f32 + 1.0) - a.max(i as f32);
                    (part > 0.0).then_some((i, part))
                })
                .collect()
        })
        .collect()
}

/// A letter's coverage at a place between the pixels, drawn from a much larger picture of it.
struct Drawn {
    w: usize,
    h: usize,
    xmin: i32,
    ymin: i32,
    coverage: Vec<u8>,
}

fn draw(font: &Font, c: char, px: f32, phase: f32, lines: Lines, bend: f32) -> Drawn {
    let k = if px <= 32.0 { 8.0 } else if px <= 72.0 { 4.0 } else { 2.0 };
    let (m, big) = font.rasterize(c, px * k);
    if m.width == 0 || m.height == 0 {
        return Drawn { w: 0, h: 0, xmin: 0, ymin: 0, coverage: Vec::new() };
    }
    let at = fit(lines, c, m.bounds.ymin / k, (m.bounds.ymin + m.bounds.height) / k);
    let xs: Vec<f32> = (0..=m.width).map(|i| (m.xmin as f32 + i as f32) / k + phase).collect();
    let top = m.ymin + m.height as i32;
    // Rows run down, heights run up.
    let ys: Vec<f32> = (0..=m.height).map(|j| follow(&at, (top - j as i32) as f32 / k)).collect();
    let (x0, x1) = (xs[0].floor() as i32, xs[m.width].ceil() as i32);
    // The letter's true foot and top: the large picture has a part of an empty row more.
    let (foot, head) = (m.bounds.ymin / k, (m.bounds.ymin + m.bounds.height) / k);
    let (foot, head) = (follow(&at, foot), follow(&at, head));
    let (y0, y1) = ((foot + 1e-2).floor() as i32, (head - 1e-2).ceil() as i32);
    let (w, h) = ((x1 - x0).max(1) as usize, (y1 - y0).max(1) as usize);
    let down: Vec<f32> = ys.iter().map(|y| y1 as f32 - y).collect();
    let (across, down) = (shares(&xs, x0, w), shares(&down, 0, h));
    let mut sum = vec![0f32; w * h];
    let mut line = vec![0f32; w];
    for (row, parts) in big.chunks_exact(m.width).zip(&down) {
        line.fill(0.0);
        for (v, parts) in row.iter().zip(&across) {
            if *v > 0 {
                for (i, part) in parts {
                    line[*i] += *v as f32 / 255.0 * part;
                }
            }
        }
        for (j, part) in parts {
            for (to, v) in sum[j * w..].iter_mut().zip(&line) {
                *to += v * part;
            }
        }
    }
    let coverage = sum.iter().map(|v| (v.min(1.0).powf(bend) * 255.0).round() as u8).collect();
    Drawn { w, h, xmin: x0, ymin: y0, coverage }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl TextSystem {
    pub fn new() -> Self {
        let load = |bytes: &[u8]| {
            Font::from_bytes(
                bytes,
                FontSettings {
                    scale: 64.0,
                    ..FontSettings::default()
                },
            )
            .expect("embedded font parses")
        };
        Self {
            fonts: [
                load(INTER_REGULAR),
                load(INTER_SEMIBOLD),
                load(MONTSERRAT_MEDIUM),
                load(MONTSERRAT_SEMIBOLD),
            ],
            kerning: [INTER_REGULAR, INTER_SEMIBOLD].map(|b| Face::parse(b, 0).ok()),
            pairs: HashMap::with_capacity(1024),
            cache: HashMap::with_capacity(4096),
            masks: HashMap::new(),
            atlas: GlyphAtlas::new(),
            overflowed: false,
            scale_key: 0,
        }
    }

    pub fn atlas(&self) -> &GlyphAtlas {
        &self.atlas
    }

    pub fn overflowed(&self) -> bool {
        self.overflowed
    }

    pub fn start_generation(&mut self) {
        self.cache.clear();
        self.masks.clear();
        self.atlas.clear();
        self.overflowed = false;
    }

    pub fn set_scale(&mut self, scale: f32) {
        let key = quantize(scale * 64.0);
        if key != self.scale_key {
            if self.scale_key != 0 {
                self.start_generation();
            }
            self.scale_key = key;
        }
    }

    fn face(weight: Weight) -> usize {
        !matches!(weight, Weight::Regular | Weight::RegularOnLight) as usize
    }

    fn font(&self, weight: Weight) -> &Font {
        &self.fonts[Self::face(weight)]
    }

    /// The face that draws `c`: Inter, or Montserrat for a sign Inter lacks.
    fn font_for(&self, weight: Weight, c: char) -> &Font {
        let font = self.font(weight);
        if c == ' ' || font.lookup_glyph_index(c) != 0 {
            return font;
        }
        let spare = &self.fonts[2 + Self::face(weight)];
        if spare.lookup_glyph_index(c) != 0 { spare } else { font }
    }

    pub fn has_glyph(&self, weight: Weight, c: char) -> bool {
        c == ' ' || self.font_for(weight, c).lookup_glyph_index(c) != 0
    }

    /// The atlas place of a mask, baked on first use. `None` when the atlas is full (the next
    /// generation has room again).
    pub fn mask(&mut self, mask: Mask) -> Option<[u16; 4]> {
        if let Some(uv) = self.masks.get(&mask) {
            return Some(*uv);
        }
        let (w, h) = mask.size();
        if w == 0 || h == 0 || w + 2 * PAD > ATLAS_SIZE || h + 2 * PAD > ATLAS_SIZE {
            return None;
        }
        match self.atlas.insert(w, h, &mask.bake()) {
            Ok(uv) => {
                self.masks.insert(mask, uv);
                Some(uv)
            }
            Err(AtlasFull) => {
                self.overflowed = true;
                None
            }
        }
    }

    pub fn missing_glyphs(&self, text: &str) -> Vec<char> {
        let mut out: Vec<char> = text
            .chars()
            .filter(|&c| {
                !self.has_glyph(Weight::Regular, c) || !self.has_glyph(Weight::Semibold, c)
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn line_metrics(&self, weight: Weight, px: f32) -> (f32, f32) {
        let m = self
            .font(weight)
            .horizontal_line_metrics(px)
            .expect("the UI face has horizontal metrics");
        (m.ascent, m.descent)
    }

    fn lines(font: &Font, px: f32) -> Lines {
        let top = |c| {
            let b = font.metrics(c, px).bounds;
            b.ymin + b.height
        };
        let (x, cap) = (top('x'), top('H'));
        Lines { x, cap, tall: top('l'), over: (top('o') - x).max(top('O') - cap).max(0.0) }
    }

    /// How tall the capital letters are drawn, in (whole) pixels.
    pub fn cap_height(&self, weight: Weight, px: f32) -> f32 {
        Self::lines(self.font(weight), quantize(px) as f32 / 4.0).cap.round().max(1.0)
    }

    fn advance(&self, weight: Weight, px: f32, c: char) -> f32 {
        self.font_for(weight, c).metrics(c, quantize(px) as f32 / 4.0).advance_width
    }

    /// The picture of a letter `phase` quarters of a pixel right of a whole one.
    pub fn glyph(&mut self, weight: Weight, px: f32, c: char, phase: u8) -> AtlasGlyph {
        let key = (weight, quantize(px), c, phase);
        if let Some(g) = self.cache.get(&key) {
            return *g;
        }
        let size = key.1 as f32 / 4.0;
        let advance = self.advance(weight, px, c);
        let font = self.font_for(weight, c);
        let dark = matches!(weight, Weight::OnLight | Weight::RegularOnLight);
        let bend = if dark { BEND_DARK } else { BEND_LIGHT };
        let shift = phase as f32 / PHASES as f32;
        let d = draw(font, c, size, shift, Self::lines(font, size), bend);
        let mut g = AtlasGlyph { uv: [0; 4], xmin: d.xmin, ymin: d.ymin, advance };
        if d.w > 0 {
            match self.atlas.insert(d.w as u32, d.h as u32, &d.coverage) {
                Ok(uv) => g.uv = uv,
                Err(AtlasFull) => {
                    self.overflowed = true;
                    return AtlasGlyph {
                        uv: self.atlas.replacement,
                        xmin: 0,
                        ymin: 0,
                        advance: advance.max(REPLACEMENT_W as f32),
                    };
                }
            }
        }
        self.cache.insert(key, g);
        g
    }

    /// Draws these letters now, in every place between the pixels they can take.
    pub fn warm(&mut self, weight: Weight, px: f32, chars: impl Iterator<Item = char>) {
        let phases = if px >= WHOLE_FROM { 1 } else { PHASES as u8 };
        for c in chars {
            for phase in 0..phases {
                self.glyph(weight, px, c, phase);
            }
        }
    }

    fn tabular_advance(&self, weight: Weight, px: f32) -> f32 {
        ('0'..='9').fold(0.0, |best: f32, d| best.max(self.advance(weight, px, d)))
    }

    fn kern(&mut self, weight: Weight, px: f32, a: char, b: char) -> f32 {
        let i = Self::face(weight);
        let kerning = &self.kerning;
        px * *self.pairs.entry((i, a, b)).or_insert_with(|| {
            let Some(face) = &kerning[i] else { return 0.0 };
            match (face.glyph_index(a), face.glyph_index(b)) {
                (Some(a), Some(b)) => pair(face, a, b) as f32 / face.units_per_em() as f32,
                _ => 0.0,
            }
        })
    }

    pub fn measure(&mut self, text: &str, weight: Weight, px: f32, tabular: bool) -> f32 {
        self.walk(text, weight, px, tabular, |_, _, _| {})
    }

    /// Goes along a line and hands out each letter with its place. Returns the line's width.
    fn walk(
        &mut self,
        text: &str,
        weight: Weight,
        px: f32,
        tabular: bool,
        mut each: impl FnMut(&mut Self, char, f32),
    ) -> f32 {
        let tab = if tabular { self.tabular_advance(weight, px) } else { 0.0 };
        let closer = tracking(px);
        let mut pen = 0.0;
        let mut prev: Option<char> = None;
        for c in text.chars() {
            if let Some(p) = prev {
                pen += closer;
                if !(tabular && p.is_ascii_digit() && c.is_ascii_digit()) {
                    pen += self.kern(weight, px, p, c);
                }
            }
            let advance = self.advance(weight, px, c);
            if tabular && c.is_ascii_digit() {
                each(self, c, pen + (tab - advance) * 0.5);
                pen += tab;
            } else {
                each(self, c, pen);
                pen += advance;
            }
            prev = Some(c);
        }
        pen
    }

    #[expect(clippy::too_many_arguments)]
    pub fn layout(
        &mut self,
        text: &str,
        weight: Weight,
        px: f32,
        tabular: bool,
        x: f32,
        baseline: f32,
        mut emit: impl FnMut(PlacedGlyph),
    ) -> f32 {
        let baseline = baseline.round() as i32;
        self.walk(text, weight, px, tabular, |t, c, at| {
            let (whole, phase) = if px >= WHOLE_FROM {
                ((x + at).round() as i32, 0)
            } else {
                let quarters = ((x + at) * PHASES as f32).round() as i32;
                (quarters.div_euclid(PHASES), quarters.rem_euclid(PHASES) as u8)
            };
            let g = t.glyph(weight, px, c, phase);
            if g.uv[2] > g.uv[0] {
                let h = (g.uv[3] - g.uv[1]) as i32;
                emit(PlacedGlyph { x: whole + g.xmin, y: baseline - g.ymin - h, uv: g.uv });
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabular_digits_share_one_advance() {
        let mut t = TextSystem::new();
        let a = t.measure("1111", Weight::Semibold, 28.0, true);
        let b = t.measure("8888", Weight::Semibold, 28.0, true);
        assert!((a - b).abs() < 1e-3, "{a} vs {b}");
        let pa = t.measure("1111", Weight::Semibold, 28.0, false);
        let pb = t.measure("8888", Weight::Semibold, 28.0, false);
        assert!(
            (pa - pb).abs() > 1.0,
            "Inter digits are proportional by default: {pa} vs {pb}"
        );
    }

    #[test]
    fn glyphs_are_cached_once_per_size() {
        let mut t = TextSystem::new();
        let line = |t: &mut TextSystem, px| {
            t.layout("Xbox Series Runtime", Weight::Semibold, px, false, 0.0, 0.0, |_| {});
        };
        line(&mut t, 64.0);
        let rev = t.atlas().revision();
        line(&mut t, 64.0);
        assert_eq!(rev, t.atlas().revision());
        line(&mut t, 128.0);
        assert!(t.atlas().revision() > rev);
    }

    #[test]
    fn ascii_and_badge_punctuation_exist_in_both_weights() {
        let t = TextSystem::new();
        let ascii: String = (' '..='~').collect();
        assert!(t.missing_glyphs(&ascii).is_empty());
        assert!(t.missing_glyphs("·×~→%·").is_empty());
    }

    #[test]
    fn atlas_reports_full_instead_of_overwriting() {
        let mut a = GlyphAtlas::new();
        let big = vec![255u8; 1000 * 1000];
        assert!(a.insert(1000, 1000, &big).is_ok());
        assert!(a.insert(1000, 1000, &big).is_ok());
        assert!(a.insert(1000, 1000, &big).is_ok());
        assert!(a.insert(1000, 1000, &big).is_ok());
        assert_eq!(a.insert(1000, 1000, &big), Err(AtlasFull));
    }

    #[test]
    fn a_full_atlas_draws_the_replacement_box_and_a_new_generation_recovers() {
        let mut t = TextSystem::new();
        let mut px = 40.0;
        while !t.overflowed() {
            t.layout(
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                Weight::Semibold,
                px,
                false,
                0.0,
                0.0,
                |_| {},
            );
            px += 7.25;
        }
        let rep = t.atlas().replacement_uv();
        assert!(rep[2] > rep[0] && rep[3] > rep[1]);
        let mut seen = Vec::new();
        t.layout("Q", Weight::Regular, px + 500.0, false, 0.0, 100.0, |g| {
            seen.push(g.uv)
        });
        assert_eq!(seen, vec![rep]);
        let generation = t.atlas().generation();
        t.start_generation();
        assert!(!t.overflowed());
        assert_eq!(t.atlas().generation(), generation + 1);
        let mut fresh = Vec::new();
        t.layout("Q", Weight::Regular, 40.0, false, 0.0, 100.0, |g| {
            fresh.push(g.uv)
        });
        assert_eq!(fresh.len(), 1);
        assert_ne!(fresh[0], rep);
    }

    #[test]
    fn a_dpi_change_starts_a_new_generation() {
        let mut t = TextSystem::new();
        t.set_scale(1.0);
        t.measure("Graphics", Weight::Semibold, 28.0, false);
        let g0 = t.atlas().generation();
        t.set_scale(1.0);
        assert_eq!(t.atlas().generation(), g0);
        t.set_scale(2.0);
        assert_eq!(t.atlas().generation(), g0 + 1);
    }

    /// Where the picture of a letter lies: rows above the baseline, and its strongest coverage
    /// in the top and bottom row.
    fn edges(t: &mut TextSystem, px: f32, c: char) -> (i32, i32, u8, u8) {
        let g = t.glyph(Weight::Regular, px, c, 0);
        let row = |y: u16| {
            let at = y as usize * ATLAS_SIZE as usize;
            *t.atlas().pixels()[at + g.uv[0] as usize..at + g.uv[2] as usize].iter().max().unwrap()
        };
        (g.ymin, g.ymin + (g.uv[3] - g.uv[1]) as i32, row(g.uv[1]), row(g.uv[3] - 1))
    }

    #[test]
    fn letters_stand_on_the_baseline_and_end_on_whole_pixels() {
        let mut t = TextSystem::new();
        for px in [12.5, 13.75, 14.25, 16.0, 18.75, 26.5] {
            let cap = t.cap_height(Weight::Regular, px) as i32;
            for c in ['H', 'E', 'O', '8'] {
                let (bottom, top, high, low) = edges(&mut t, px, c);
                assert_eq!((bottom, top), (0, cap), "{c} at {px}");
                assert!(high > 90 && low > 90, "{c} at {px} is faint: {high} {low}");
            }
            let x = edges(&mut t, px, 'x').1;
            for c in ['o', 'n', 'e', 'z'] {
                assert_eq!(edges(&mut t, px, c).1, x, "{c} at {px}");
            }
            assert_eq!(edges(&mut t, px, 'p').1, x, "p at {px}");
        }
    }

    #[test]
    fn pairs_are_kerned() {
        let mut t = TextSystem::new();
        assert!(t.kern(Weight::Semibold, 100.0, 'T', 'o') < -2.0);
        assert!(t.kern(Weight::Regular, 100.0, 'A', 'V') < -2.0);
        assert_eq!(t.kern(Weight::Regular, 100.0, 'H', 'H'), 0.0);
    }

    #[test]
    fn letters_move_by_less_than_a_pixel() {
        let mut t = TextSystem::new();
        let mut first = |x: f32| {
            let mut seen = None;
            t.layout("l", Weight::Regular, 15.0, false, x, 20.0, |g| seen = Some((g.x, g.uv)));
            seen.unwrap()
        };
        assert_eq!(first(10.0), first(10.1));
        assert_ne!(first(10.0), first(10.5));
        assert_eq!(first(10.0).0 + 1, first(11.0).0);
        assert_eq!(first(10.0).1, first(11.0).1);
    }
}
