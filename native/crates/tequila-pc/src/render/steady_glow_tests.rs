//! The glow as the next program reads it, of small pictures on this machine's card.
use super::super::generate;
use super::super::testgpu::{Gpu, committed};
use super::*;

const SIZE: [u32; 2] = [64, 32];
const WIDE: u32 = 256;
const MOVES_WIDE: u32 = 512;

#[test]
fn the_programs_are_their_sources_and_signed() {
    for (made, source) in [(STEADY, include_str!("../../shaders/glow_steady.hlsl")), (AROUND, include_str!("../../shaders/glow_around.hlsl")), (MOVES, include_str!("../../shaders/glow_moves.hlsl"))] {
        assert!(made.starts_with(b"DXBC") && made[4..20].iter().any(|&b| b != 0), "compiled with dxil.dll beside dxc.exe");
        let Some(again) = super::super::pipelines::tests::compiled("cs_6_0", source) else { return };
        assert!(again == made, "not this source's compile: make it again as its header says");
    }
}

#[test]
fn nought_is_off_and_two_numbers_are_the_rule() {
    assert_eq!(parsed(Some("0")), None);
    assert_eq!(parsed(None), Some([BAND, SHARE]));
    assert_eq!(parsed(Some("1")), Some([BAND, SHARE]));
    assert_eq!(parsed(Some("0.3, 0.1")), Some([0.3, 0.1]));
}

struct Looks {
    gpu: Gpu,
    kept: Kept,
    vectors: ID3D12Resource,
    glow: ID3D12Resource,
}

fn put(gpu: &Gpu, to: &ID3D12Resource, format: DXGI_FORMAT, rows: &[u8], wide: u32) {
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, rows.len() as u64, D3D12_RESOURCE_FLAG_NONE);
    gpu.write_buffer(&buffer, 0, rows);
    gpu.copy_rows(to, &buffer, format, SIZE, wide, true);
}

impl Looks {
    /// Everything was `right` texels further right in the picture before.
    fn new(right: f32) -> Option<Looks> {
        let gpu = Gpu::get()?;
        let vectors = generate::texture(&gpu.device, &generate::plain(SIZE, DXGI_FORMAT_R32G32_FLOAT, D3D12_RESOURCE_FLAG_NONE)).unwrap();
        let rows = [right.to_le_bytes(), 0f32.to_le_bytes()].concat().repeat((SIZE[0] * SIZE[1]) as usize);
        put(&gpu, &vectors, DXGI_FORMAT_R32G32_FLOAT, &rows, MOVES_WIDE);
        let glow = texture(&gpu.device, SIZE, GLOW).unwrap();
        Some(Looks { gpu, kept: Kept::default(), vectors, glow })
    }

    /// What becomes of a glow of these (red and green), in a picture with movement or without.
    fn at(&mut self, of: impl Fn(u32, u32) -> f32, moves: bool) -> Vec<f32> {
        // (A float's top bits are those of the short one: no sign, five of the exponent, six more.)
        let short = |v: f32| if v == 0.0 { 0 } else { ((v.to_bits() >> 17) - ((127 - 15) << 6)) & 0x7ff };
        let rows: Vec<u8> = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y))).flat_map(|(x, y)| (short(of(x, y)) * (1 | 1 << 11)).to_le_bytes()).collect();
        put(&self.gpu, &self.glow, GLOW, &rows, WIDE);
        let (kept, device, glow, vectors) = (&mut self.kept, &self.gpu.device, &self.glow, &self.vectors);
        // (A test may stand still for longer than a picture before counts.)
        if let Some(used) = kept.made.as_mut().and_then(|m| m.used.as_mut()) {
            *used = Instant::now();
        }
        self.gpu.run(|list| {
            if moves {
                kept.keep(device, list, (vectors, DXGI_FORMAT_R32G32_FLOAT), SIZE.map(|s| 1.0 / s as f32), SIZE).unwrap();
            }
            kept.steady(device, list, glow, SIZE, [BAND, SHARE], |_| true).unwrap();
        });
        let buffer = committed(device, D3D12_HEAP_TYPE_DEFAULT, u64::from(WIDE * SIZE[1]), D3D12_RESOURCE_FLAG_NONE);
        self.gpu.copy_rows(&self.glow, &buffer, GLOW, SIZE, WIDE, false);
        let long = |w: u32| if w & 0x7ff == 0 { 0.0 } else { f32::from_bits(((w & 0x7ff) + ((127 - 15) << 6)) << 17) };
        let texels = self.gpu.read_buffer(&buffer, 0, u64::from(WIDE * SIZE[1]));
        texels.as_chunks::<4>().0.iter().map(|b| long(u32::from_le_bytes(*b))).collect()
    }
}

fn of(glow: &[f32], x: u32, y: u32) -> f32 {
    glow[(y * SIZE[0] + x) as usize]
}

#[test]
fn a_beat_is_evened_out_and_a_change_shows_at_once() {
    let Some(mut looks) = Looks::new(0.0) else { return };
    // The first is as it came: there is none before.
    assert_eq!(of(&looks.at(|_, _| 8.0, true), 9, 9), 8.0);
    let beat = |n: u32| if n.is_multiple_of(2) { 8.5 } else { 7.5 };
    let got: Vec<f32> = (0..24).map(|n| of(&looks.at(|_, _| beat(n), n % 3 != 0), 9, 9)).collect();
    let (least, most) = got.iter().fold((f32::MAX, 0f32), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(least >= 7.75 && most <= 8.25, "a beat of 1 in 8 is less than half of it left: {got:?}");
    // On by much more: a quarter under it at the most, in the same picture; off: dark at once.
    let on = of(&looks.at(|_, _| 64.0, true), 9, 9);
    assert_eq!(on, 48.0);
    assert_eq!(of(&looks.at(|_, _| 0.0, true), 9, 9), 0.0);
    assert_eq!(of(&looks.at(|_, _| 8.0, true), 9, 9), 6.0, "nothing was there: a quarter under it");
}

#[test]
fn it_goes_by_the_movement_of_the_picture() {
    // A step of a tenth, which was 8 texels further right in the picture before.
    let Some(mut looks) = Looks::new(8.0) else { return };
    let step = |from: u32| move |x: u32, _: u32| if x < from { 8.0 } else { 7.0 };
    looks.at(step(40), true);
    let got = looks.at(step(32), true);
    assert_eq!([of(&got, 20, 9), of(&got, 31, 9), of(&got, 32, 9), of(&got, 50, 9)], [8.0, 8.0, 7.0, 7.0]);
    // Without it, it is taken for a change that stays in the band.
    let got = looks.at(step(40), false);
    assert!(of(&got, 36, 9) < 7.25, "{}", of(&got, 36, 9));
}

#[test]
fn another_size_begins_anew() {
    let Some(mut looks) = Looks::new(0.0) else { return };
    looks.at(|_, _| 8.0, false);
    let (kept, device) = (&mut looks.kept, &looks.gpu.device);
    let small = texture(device, [16, 8], GLOW).unwrap();
    looks.gpu.run(|list| kept.steady(device, list, &small, [16, 8], [BAND, SHARE], |_| false).unwrap());
    assert_eq!((kept.left.len(), kept.made.as_ref().unwrap().size), (1, [16, 8]));
    looks.gpu.run(|list| kept.steady(device, list, &small, [16, 8], [BAND, SHARE], |_| true).unwrap());
    assert!(kept.left.is_empty());
}
