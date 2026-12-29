//! One reader per launch. The renderer owns the mappings. Keep a view until the
//! supervisor exits or a restart announces a different game PID.
#[path = "live_wire.rs"]
pub(super) mod wire;
use wire::*;

#[derive(Default)]
pub(super) struct Reader {
    pub sample: Option<Sample>,
    #[cfg(windows)]
    link: Option<View<1>>,
    #[cfg(windows)]
    block: Option<(u32, View<WORDS>)>,
}

impl Reader {
    #[cfg(windows)]
    pub fn refresh(&mut self, parent: u32) -> bool {
        use std::sync::atomic::Ordering;
        use windows::Win32::System::SystemInformation::GetTickCount64;
        if parent == 0 {
            return false;
        }
        if self.link.is_none() {
            self.link = View::map(directory(parent), false);
        }
        let Some(link) = &self.link else { return false };
        let pid = link.words()[0].load(Ordering::Acquire);
        if pid == 0 {
            return false;
        }
        if self.block.as_ref().is_none_or(|(last, _)| *last != pid) {
            self.block = View::map(game(pid), false).map(|view| (pid, view));
        }
        self.sample = self
            .block
            .as_ref()
            .and_then(|(_, block)| read(block.words(), pid, unsafe { GetTickCount64() } as u32));
        true
    }

    #[cfg(not(windows))]
    pub fn refresh(&mut self, _: u32) -> bool {
        false
    }
}

#[cfg(windows)]
#[test]
fn reconnects_after_a_restart_and_releases_views_on_exit() {
    use std::sync::atomic::Ordering;
    use windows::Win32::System::SystemInformation::GetTickCount64;
    let parent = std::process::id();
    let mut reader = Reader::default();
    assert!(!reader.refresh(parent));
    let link = View::<1>::map(directory(parent), true).unwrap();
    let pid = parent + 1;
    let block = View::map(game(pid), true).unwrap();
    link.words()[0].store(pid, Ordering::Release);
    assert!(reader.refresh(parent));
    assert!(reader.sample.is_none());
    let mut s: Sample = unsafe { std::mem::zeroed() };
    s.pid = pid;
    s.magic = MAGIC;
    s.version = VERSION;
    s.tick_ms = unsafe { GetTickCount64() } as u32;
    publish(block.words(), s);
    assert!(reader.refresh(parent));
    assert_eq!(reader.sample.unwrap().pid, pid);
    drop(block);
    link.words()[0].store(pid + 1, Ordering::Release);
    assert!(reader.refresh(parent));
    assert!(reader.sample.is_none());
    assert!(View::<WORDS>::map(game(pid), false).is_none());
    drop(link);
    drop(reader);
    assert!(View::<1>::map(directory(parent), false).is_none());
}
