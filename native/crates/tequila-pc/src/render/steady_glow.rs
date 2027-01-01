//! The glow around lamps, held still. Lamps are a few pixels across and a hundred times as bright as the street. What NVIDIA's upscaler makes of their
//! rims changes a little with each of the small shifts of the camera it works with, and the engine makes the glow of just those pixels: at night
//! it trembled by a tenth and more, over hundreds of pixels around every lamp, while the lamp itself stood still.
//!
//! The engine's glow is a row of pictures, each half as large as the last, added up again from the smallest; the stars around lights are made of them
//! too. The second of them (a quarter of the picture's size) is evened out here as soon as it is there, before anything reads it, and with it all that
//! follows: `shaders/glow_steady.hlsl` has the rule.
//! It follows the movement the upscaler is given, which is kept small for this ([`moved`]), as its texture may be something else by then.
//!
//! `LARP_STEADY_GLOW=0`: as the engine makes it.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::engine::Pipe;
use super::passes::{Is, Pass, Seen, texture, turn, turn_batch};
use super::rays;
use super::recorder::Recorder;
use super::records::Says;
use super::textures::{Tex, UNORDERED};

/// Makes the glow's picture of a quarter of the size, in this entry of table 1, and another for the exposure.
const SECOND: u64 = 0x78f5_4f95_839e_3adf;
const QUARTER: u32 = 2;

const STEADY: &[u8] = include_bytes!("../../shaders/glow_steady.dxil");
const AROUND: &[u8] = include_bytes!("../../shaders/glow_around.dxil");
const MOVES: &[u8] = include_bytes!("../../shaders/glow_moves.dxil");
const GLOW: DXGI_FORMAT = DXGI_FORMAT_R11G11B10_FLOAT;
const BRIGHT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;
const MOVE: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
/// The movement is kept for so many parts of the picture.
const CELLS: [u32; 2] = [160, 90];
/// How far the glow may be from what the engine made, as a part of it. (The beat is about 7 % of it to either side.)
const BAND: f32 = 0.25;
/// How much of the mean is now's picture. (The upscaler's shifts come again every 24 pictures.)
const SHARE: f32 = 0.05;
/// Longer ago than this, the picture before says nothing any more.
const GAP: Duration = Duration::from_millis(250);

fn rule() -> Option<[f32; 2]> {
    static RULE: OnceLock<Option<[f32; 2]>> = OnceLock::new();
    *RULE.get_or_init(|| parsed(std::env::var("LARP_STEADY_GLOW").ok().as_deref()))
}

/// `0`: off. `band,share` are for measuring.
fn parsed(said: Option<&str>) -> Option<[f32; 2]> {
    let said = said.map(str::trim).unwrap_or_default();
    if said == "0" {
        return None;
    }
    let numbers: Vec<f32> = said.split(',').filter_map(|n| n.trim().parse().ok()).filter(|n| (0.0..1.0).contains(n)).collect();
    Some(if let [band, share] = numbers[..] { [band, share] } else { [BAND, SHARE] })
}

struct Made {
    size: [u32; 2],
    /// How bright it was, in turn; at home.
    bright: [ID3D12Resource; 2],
    now: usize,
    /// How bright it is around each point now; at home.
    around: ID3D12Resource,
    used: Option<Instant>,
}

#[derive(Default)]
struct Kept {
    around: Option<Pass>,
    steady: Option<Pass>,
    moves: Option<(Pass, ID3D12Resource)>,
    /// The movement is of this picture, and not used yet.
    moved: bool,
    made: Option<Made>,
    /// Those that lists on their way may still use.
    left: Vec<(Instant, Made)>,
    broken: bool,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Kept {}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Kept) -> Option<T>) -> Option<T> {
    rule()?;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_default();
    if kept.broken { None } else { f(kept) }
}

impl Kept {
    fn fails(&mut self, why: &str) {
        self.broken = true;
        tracing::warn!("the glow around lights stays as the game makes it: {why}");
    }

    /// `vectors` is at home; times `scale` they are parts of the picture, over `area` of it.
    fn keep(&mut self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, vectors: Seen, scale: [f32; 2], area: [u32; 2]) -> Result<(), String> {
        if self.moves.is_none() {
            let to = texture(device, CELLS, MOVE)?;
            self.moves = Some((Pass::new(device, MOVES, 6, 1, 1)?, to));
        }
        let Some((pass, to)) = &mut self.moves else { return Err("no movement".into()) };
        turn_batch(list, &[(vectors.0, Is::Home, Is::Read), (to, Is::Home, Is::Written)]);
        let [across, down] = scale.map(f32::to_bits);
        pass.run(device, list, &[area[0], area[1], across, down, CELLS[0], CELLS[1]], &[Some(vectors)], &[(to, MOVE)], CELLS.map(|c| c.div_ceil(8)));
        turn_batch(list, &[(vectors.0, Is::Read, Is::Home), (to, Is::Written, Is::Home)]);
        self.moved = true;
        Ok(())
    }

    /// `glow` is at home before and after.
    fn steady(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        glow: &ID3D12Resource,
        size: [u32; 2],
        [band, share]: [f32; 2],
        through: impl Fn(Instant) -> bool,
    ) -> Result<(), String> {
        self.left.retain(|(since, _)| !through(*since));
        if self.made.as_ref().is_some_and(|m| m.size != size) {
            self.left.extend(self.made.take().map(|m| (Instant::now(), m)));
        }
        if self.steady.is_none() {
            self.around = Some(Pass::new(device, AROUND, 4, 1, 1)?);
            self.steady = Some(Pass::new(device, STEADY, 7, 3, 2)?);
        }
        if self.made.is_none() {
            self.made = Some(Made { size, bright: [texture(device, size, BRIGHT)?, texture(device, size, BRIGHT)?], now: 0, around: texture(device, size, BRIGHT)?, used: None });
        }
        let (Some(around), Some(pass), Some(made)) = (&mut self.around, &mut self.steady, &mut self.made) else { return Err("nothing to do it with".into()) };
        let valid = made.used.replace(Instant::now()).is_some_and(|used| used.elapsed() <= GAP);
        // (Without the upscaler's movement what stands still is steadied, and what moves stays inside the band.)
        let moves = self.moves.as_ref().filter(|_| std::mem::take(&mut self.moved)).map(|(_, t)| t);
        let [before, after] = [made.now, 1 - made.now].map(|n| &made.bright[n]);
        let [across, down] = size.map(|s| (1.0 / s as f32).to_bits());
        let words = [size[0], size[1], across, down, band.to_bits(), share.to_bits(), valid.into()];
        let groups = size.map(|s| s.div_ceil(8));
        use Is::{Home, Read, Written};
        turn_batch(list, &[(glow, Home, Read), (&made.around, Home, Written)]);
        around.run(device, list, &words[..4], &[Some((glow, GLOW))], &[(&made.around, BRIGHT)], groups);
        turn_batch(list, &[(glow, Read, Written), (&made.around, Written, Read), (before, Home, Read), (after, Home, Written)]);
        moves.iter().for_each(|m| turn(list, m, Home, Read));
        let reads = [Some((before, BRIGHT)), moves.map(|m| (m, MOVE)), Some((&made.around, BRIGHT))];
        pass.run(device, list, &words, &reads, &[(glow, GLOW), (after, BRIGHT)], groups);
        moves.iter().for_each(|m| turn(list, m, Read, Home));
        turn_batch(list, &[(glow, Written, Home), (&made.around, Read, Home), (before, Read, Home), (after, Written, Home)]);
        made.now = 1 - made.now;
        Ok(())
    }
}

/// An upscaler was given this movement, which is at home: kept for the glow of the same picture.
pub(super) fn moved(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, vectors: Seen, scale: [f32; 2], [render, area]: [[u32; 2]; 2]) {
    with(|kept| {
        let scale = [0, 1].map(|i| if scale[i] == 0.0 { 1.0 } else { scale[i] } / render[i].max(1) as f32);
        // SAFETY: a plain question.
        let desc = unsafe { vectors.0.GetDesc() };
        let area = [area[0].min(desc.Width as u32), area[1].min(desc.Height)];
        if let Err(why) = kept.keep(device, list, vectors, scale, area) {
            kept.fails(&why);
        }
        Some(())
    });
}

fn fits(tex: &Tex) -> bool {
    tex.title.dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D.0 as u32
        && tex.title.slices() == 1
        && tex.title.samples == 1
        && tex.flags & UNORDERED != 0
        && tex.view_format(GLOW.0 as u32, true, 0) == Some(GLOW.0 as u32)
}

impl Recorder {
    /// Run after every dispatch: it knows the one it is about.
    ///
    /// # Safety
    /// Called at the end of [`Recorder::dispatch`], while its bindings are current. It may end the recorder's current list.
    #[inline]
    pub(super) unsafe fn steady_glow(&mut self, pipe: Pipe) {
        if self.hashes()[0] == Some(SECOND) {
            // SAFETY: the caller's.
            unsafe { self.steady_glow_at(pipe) };
        }
    }

    #[cold]
    unsafe fn steady_glow_at(&mut self, pipe: Pipe) {
        static SAID: AtomicBool = AtomicBool::new(false);
        let Some(rule) = rule() else { return };
        let r = self.shared();
        // SAFETY: the caller's.
        let glow = match unsafe { self.says(pipe, 1, QUARTER) } {
            Some(Says::Unordered { resource, .. }) => r.textures.get(resource.object),
            _ => None,
        };
        // (Not there yet: the next picture tries again.)
        let Some(glow) = glow else { return };
        let why = if !fits(&glow) {
            Some("its picture is not as expected")
        } else if with(|kept| Some(kept.steady.is_none())) == Some(true) && !super::dlss_inputs::reads_in_place(&r.device, GLOW) {
            Some("this card cannot change it in place")
        } else {
            None
        };
        if let Some(why) = why {
            with(|kept| Some(kept.fails(why)));
            return;
        }
        let textures = [glow];
        // SAFETY: the dispatch is complete and the texture stays alive through recording. (Without a list it is as the engine made it.)
        unsafe {
            self.aside(&textures, |list| {
                let [glow] = &textures;
                rays::barrier(list);
                with(|kept| {
                    let size = [glow.title.width as u32, glow.title.height];
                    match kept.steady(&r.device, list, &glow.resource, size, rule, |when| r.lists.through(when)) {
                        Ok(()) if !SAID.swap(true, Relaxed) => tracing::info!("the glow around lights is held still ({size:?}; LARP_STEADY_GLOW=0: not)"),
                        Ok(()) => {}
                        Err(why) => kept.fails(&why),
                    }
                    Some(())
                });
            })
        };
    }
}

#[cfg(test)]
#[path = "steady_glow_tests.rs"]
mod tests;
