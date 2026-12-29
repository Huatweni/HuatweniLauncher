//! Export the counter on the panels thread, independently of whether it is painted.
use super::live_wire::*;
use larp_ingame_ui::{PerfStatus, Telemetry, paint::fg_line, telemetry::base_and_output_fps};
use std::sync::atomic::Ordering;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

pub(super) struct Publisher {
    _directory: View<1>,
    block: View<WORDS>,
}

impl Publisher {
    pub fn open() -> Option<Self> {
        Self::for_parent(std::env::var("HUATWENI_LIVE_PARENT").ok()?.parse().ok()?)
    }

    pub(super) fn for_parent(parent: u32) -> Option<Self> {
        let pid = std::process::id();
        let block = View::map(game(pid), true)?;
        let link = View::map(directory(parent), true)?;
        link.words()[0].store(pid, Ordering::Release);
        Some(Self {
            _directory: link,
            block,
        })
    }

    pub fn send(&self, frames: &Telemetry, status: &PerfStatus, seconds: u32) {
        let stats = frames.stats();
        let base = base_and_output_fps(&stats, status).map_or(stats.fps, |(base, _)| base);
        let mut graph = [0.; 60];
        let count = frames.spark(&mut graph) as u32;
        let sample = Sample {
            magic: MAGIC,
            version: VERSION,
            pid: std::process::id(),
            tick_ms: unsafe { GetTickCount64() } as u32,
            seconds,
            count,
            base,
            fps: stats.fps,
            ms: stats.frame_ms,
            low: stats.low1_fps,
            cpu: status.cpu_pct.unwrap_or(f32::NAN),
            gpu: status.gpu_pct.unwrap_or(f32::NAN),
            vram: status.vram_used_gb,
            total: status.vram_total_gb,
            ram: status.ram_used_gb,
            render: status.render.unwrap_or_default(),
            output: status.output,
            graph,
            upscaler: label(status.live_upscaler),
            quality: label(status.quality),
            generation: label(fg_line(status).0.as_str()),
            card: label(status.gpu_name),
        };
        publish(self.block.words(), sample);
    }
}

fn label<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0; N];
    let mut n = text.len().min(N);
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    out[..n].copy_from_slice(&text.as_bytes()[..n]);
    out
}

#[test]
fn shared_views_follow_the_counter_and_its_generated_frames() {
    use larp_ingame_ui::{FgHealth, FrameSample};
    let _one = super::lock(&super::tests::ONE);
    let pid = std::process::id();
    let writer = Publisher::for_parent(pid).unwrap();
    let link = View::<1>::map(directory(pid), false).unwrap();
    assert_eq!(link.words()[0].load(Ordering::Acquire), pid);
    let reader = View::map(game(pid), false).unwrap();
    let mut frames = Telemetry::default();
    frames.push_frame_sample(FrameSample {
        frame_ms: 10.,
        ..Default::default()
    });
    let status = PerfStatus {
        fg: FgHealth::Active,
        fg_factor: 2,
        ..Default::default()
    };
    writer.send(&frames, &status, 31);
    let s = read(reader.words(), pid, unsafe { GetTickCount64() } as u32).unwrap();
    assert_eq!(
        (s.base, s.fps, s.ms, s.low, s.seconds),
        (50., 100., 10., 100., 31)
    );
    assert!(s.cpu.is_nan() && s.gpu.is_nan());
    assert_eq!(s.graph[0], frames.stats().frame_ms);
}
