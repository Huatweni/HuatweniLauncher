//! `LARP_LIVE=<file>`: distances changed while the game runs, for comparisons with a standing camera (tests only). One `NAME=number` a line, read
//! again every 50 ms. Unset, as in every normal run: one look at a flag that is never set, and no thread.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, Once, PoisonError};

static ON: AtomicBool = AtomicBool::new(false);
static VALUES: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);

fn parse(text: &str) -> HashMap<String, f32> {
    let line = |line: &str| {
        let (name, value) = line.split_once('=')?;
        Some((name.trim().to_owned(), value.trim().parse().ok().filter(|v: &f32| v.is_finite())?))
    };
    text.lines().filter_map(line).collect()
}

fn begin() {
    let Some(path) = std::env::var_os("LARP_LIVE").filter(|p| !p.is_empty()) else { return };
    tracing::info!(file = %path.to_string_lossy(), "live values for tests (LARP_LIVE)");
    ON.store(true, Relaxed);
    std::thread::spawn(move || {
        loop {
            if let Ok(text) = std::fs::read_to_string(&path) {
                *VALUES.lock().unwrap_or_else(PoisonError::into_inner) = Some(parse(&text));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
}

/// What the file says for `name` now; nothing in every normal run.
pub(super) fn value(name: &str) -> Option<f32> {
    static BEGIN: Once = Once::new();
    BEGIN.call_once(begin);
    if !ON.load(Relaxed) {
        return None;
    }
    VALUES.lock().unwrap_or_else(PoisonError::into_inner).as_ref()?.get(name).copied()
}

#[test]
fn lines_without_a_number_are_left_out() {
    let v = parse("A = 1.5\nB=x\n\nC=0\nD=inf\n");
    assert_eq!((v.len(), v["A"], v["C"]), (2, 1.5, 0.0));
}
