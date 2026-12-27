//! A shuffle bag shared by the loading surfaces. No allocation on the render thread.
const LINES: [&str; 51] = [
    "Waiting faster than Rockstar releases games...",
    "Teaching Florida Man new tricks...",
    "Calculating how many times you've watched the trailer...",
    "Bribing the Vice City Police Department...",
    "Giving NPCs absolutely zero survival instincts...",
    "Checking if your PC can afford this...",
    "Convincing Rockstar to release another trailer...",
    "Installing questionable life choices...",
    "Teaching alligators how to use crosswalks...",
    "Preparing your first six-star wanted level...",
    "Adding another year to the development cycle...",
    "Making sure traffic turns directly into you...",
    "Loading 16 billion individually rendered grains of sand...",
    "Explaining to your GPU that this is necessary...",
    "Removing the brakes from every NPC vehicle...",
    "Checking if we got GTA VI before GTA VI...",
    "Preparing another GTA V re-release...",
    "Giving Lucia and Jason terrible financial advice...",
    "Simulating the entire population of Florida on a Tuesday...",
    "Downloading more RAM from the dark web...",
    "Making sure the cops know exactly where you are...",
    "Replacing your social life with Vice City...",
    "Generating completely reasonable Shark Card prices...",
    "Teaching pedestrians to dive under your car...",
    "Checking if your grandchildren are old enough to play...",
    "Applying sunscreen to the entire state of Leonida...",
    "Turning your graphics card into a space heater...",
    "Finalizing things that should've been finished years ago...",
    "Relax, you've already waited over a decade...",
    "Burning through Claude tokens...",
    "Eating up all the VRAM...",
    "Making sure the jiggle physics work...",
    "Asking Claude to port GTA VI to PC...",
    "Converting PlayStation buttons into keyboard keys...",
    "Claude has reached its usage limit. Try again in 5 hours...",
    "Compiling 14 million lines of AI-generated spaghetti code...",
    "Checking if Rockstar's lawyers are online...",
    "Convincing the game it's running on a PS5...",
    "Removing console-exclusive molecules...",
    "Asking Claude why the game worked yesterday...",
    "Waiting for Cyberleek to wake up...",
    "Fixing 1 bug and introducing 47 new ones...",
    "Porting the port of an unofficial port...",
    "Hiding from Take-Two's legal department...",
    "Claude is absolutely right. The game still crashes...",
    "Replacing missing game assets with educated guesses...",
    "Checking if the latest Fluxer build is executable...",
    "Translating console magic into Windows errors...",
    "Giving Claude one last prompt before bankruptcy...",
    "Praying Huatweni didn't forget to push the latest commit...",
    "Loading GTA VI before Rockstar officially approves...",
];

#[derive(Clone, Copy, Debug)]
pub struct Captions {
    order: [u8; LINES.len()],
    next: usize,
    percent: Option<u8>,
    since: f64,
    seed: u64,
}

impl Default for Captions {
    fn default() -> Self {
        use std::hash::{BuildHasher, RandomState};
        Self {
            order: std::array::from_fn(|i| i as u8),
            next: LINES.len(),
            percent: None,
            since: 0.0,
            seed: RandomState::new().hash_one(0u8).max(1),
        }
    }
}

impl Captions {
    pub fn update(&mut self, percent: u8, seconds: f64) -> &'static str {
        if self.percent.is_none() || (self.percent != Some(percent) && seconds - self.since >= 1.5) {
            if self.next == LINES.len() {
                let last = self.order[LINES.len() - 1];
                for i in (1..LINES.len()).rev() {
                    self.seed ^= self.seed << 13;
                    self.seed ^= self.seed >> 7;
                    self.seed ^= self.seed << 17;
                    self.order.swap(i, self.seed as usize % (i + 1));
                }
                if self.percent.is_some() && self.order[0] == last {
                    self.order.swap(0, 1);
                }
                self.next = 0;
            }
            self.next += 1;
            self.percent = Some(percent);
            self.since = seconds;
        }
        LINES[self.order[self.next - 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_captions_once_per_cycle_and_no_immediate_repeat() {
        let mut bag = Captions::default();
        let mut previous = "";
        for cycle in 0..4 {
            let mut seen = std::collections::BTreeSet::new();
            for i in 0..51 {
                let t = (cycle * 51 + i) as f64 * 4.0;
                let line = bag.update(i, t);
                assert_ne!(line, previous);
                assert_eq!(bag.update(i + 1, t + 1.49), line);
                assert_eq!(bag.update(i, t + 3.0), line);
                seen.insert(line);
                previous = line;
            }
            assert_eq!(seen.len(), 51);
        }
    }
}
