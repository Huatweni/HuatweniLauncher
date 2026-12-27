//! The small panel's picture: the launcher's letters (`super::super::letters`) painted into
//! premultiplied RGBA on the processor, blended over the swap chain's buffer by a small pixel
//! program (a copy over the picture could not be translucent).
use super::super::letters;

/// A premultiplied RGBA picture (bytes R, G, B, A).
pub(crate) struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas { w, h, px: vec![0; (w * h * 4) as usize] }
    }

    /// `color` at `alpha` over what is there, at one pixel.
    fn put(&mut self, x: i32, y: i32, [r, g, b]: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let keep = 1.0 - a;
        let p = &mut self.px[i..i + 4];
        p[0] = (f32::from(r) * a + f32::from(p[0]) * keep).round() as u8;
        p[1] = (f32::from(g) * a + f32::from(p[1]) * keep).round() as u8;
        p[2] = (f32::from(b) * a + f32::from(p[2]) * keep).round() as u8;
        p[3] = (255.0 * a + f32::from(p[3]) * keep).round() as u8;
    }

    /// `text` of `size` pixels standing on `baseline`; returns its width. A dark halo under it
    /// keeps it readable over a bright picture.
    #[inline(never)]
    pub fn text(&mut self, x: f32, baseline: f32, size: f32, strong: bool, color: [u8; 3], text: &str) -> f32 {
        let off = (size / 14.0).round().max(1.0) as i32;
        let mut width = 0.0;
        for (dx, dy, c, a) in [
            (off, off, [0u8, 0, 0], 0.60),
            (off, 0, [0u8, 0, 0], 0.40),
            (0, off, [0u8, 0, 0], 0.40),
            (-off, 0, [0u8, 0, 0], 0.25),
            (0, -off, [0u8, 0, 0], 0.25),
            (0, 0, color, 1.0),
        ] {
            width = letters::draw(text, size, strong, true, x, baseline, |px, py, cover| {
                self.put(px + dx, py + dy, c, a * cover);
            });
        }
        width
    }
}
