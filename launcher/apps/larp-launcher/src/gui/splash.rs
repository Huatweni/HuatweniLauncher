use super::kit::{bold, primary_fill};
use super::paint::{BASE, DARK, SUB, WHITE};
use super::*;

mod mark;
mod name;
mod sound;

// Seconds from the first splash frame until a light runs around the finished logo.
fn glare_start() -> f32 {
    TYPE_MS as f32 / 1000. + TITLE.len() as f32 * STEP_MS as f32 / 1000. + 0.1
}

// The startup sound starts once, and not at all if the first glare is already over.
fn first_sound(age: f32, sounded: &mut bool) -> bool {
    (0.0..glare_start() + GLARE_SECS).contains(&age) && !std::mem::replace(sounded, true)
}

#[test]
fn sound_starts_once_and_only_with_the_intro() {
    let mut played = false;
    assert!(!first_sound(-0.01, &mut played));
    assert!(first_sound(0.0, &mut played));
    assert!(!first_sound(0.1, &mut played));
    assert!(!first_sound(glare_start() + GLARE_SECS, &mut false));
    assert!(!first_sound(glare_start() + 5., &mut false));
}

const TITLE: &str = "HUATWENI LAUNCHER";
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub(super) const START: u32 = 0x53544152;
// The logo is finished and the first key is struck.
const TYPE_MS: u128 = mark::DONE_MS;
// Milliseconds per typed character.
const STEP_MS: u128 = 45;
// Short pause after typing, then Start and the version fade in over FADE_MS.
const HOLD_MS: u128 = 100;
const FADE_MS: u128 = 450;
// Length of the fade/slide out after Start is pressed.
const OUT_MS: u128 = 450;
// How long the light takes around the logo. It comes once, then the scene rests.
const GLARE_SECS: f32 = 1.5;

#[derive(Default)]
pub(super) struct Splash {
    since: Option<Instant>,
    ready: bool,
    pressed: bool,
    sounded: bool,
    sound: Option<sound::Playback>,
    // Set when Start was pressed; the splash then animates out before it is removed.
    leaving: Option<(Instant, Duration)>,
}

impl Splash {
    /// A splash that started `ms` ago (for screenshots).
    pub(super) fn started_ago(ms: u64) -> Self {
        Splash { since: Some(Instant::now() - Duration::from_millis(ms)), ..Default::default() }
    }
}

// Smoothstep ease-in-out, input clamped to 0..1.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// The typed part of the title at the given time. It is ASCII, so byte slicing is safe.
fn typed(elapsed: Duration, reduced: bool) -> &'static str {
    let n = if reduced { TITLE.len() } else { (elapsed.as_millis().saturating_sub(TYPE_MS) / STEP_MS) as usize };
    &TITLE[..n.min(TITLE.len())]
}

// 0.0 while typing, then eases to 1.0 over FADE_MS.
fn fade_alpha(elapsed: Duration, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let done = TYPE_MS + TITLE.len() as u128 * STEP_MS + HOLD_MS;
    ease(elapsed.as_millis().saturating_sub(done) as f32 / FADE_MS as f32)
}

impl AppState {
    pub(super) fn paint_splash(&mut self, p: &mut Painter, width: f32, height: f32) {
        // Only the launcher's own reduce-motion setting skips the animation.
        // The Windows "animation effects" flag no longer hides the typing.
        let reduced = self.cfg.ui.reduce_motion;
        let splash = self.splash.as_mut().unwrap();
        let mut elapsed = splash.since.get_or_insert_with(Instant::now).elapsed();
        // Freeze the entrance where it was when Start was pressed.
        if let Some((_, at)) = splash.leaving {
            elapsed = at;
        }
        // Exit progress 0..1 (eased) once Start was pressed.
        let leaving = splash.leaving.is_some();
        let out = splash.leaving.map(|(t, _)| ease(t.elapsed().as_millis() as f32 / OUT_MS as f32));
        if out.is_some_and(|o| o >= 1.0) {
            // Exit finished: the caller paints the page in this same frame.
            self.finish_splash();
            return;
        }
        let out = out.unwrap_or(0.0);
        let title = typed(elapsed, reduced);
        let typing_done = title.len() == TITLE.len();
        let alpha = fade_alpha(elapsed, reduced);
        // Start is only live once it is visible (alpha > 0), so it cannot be clicked while invisible.
        splash.ready = typing_done && alpha * 255. >= 1.0 && !leaving;
        let ready = splash.ready;
        let t = elapsed.as_secs_f32();
        // Once the light has run around the logo nothing moves, and nothing is drawn again.
        let resting = reduced || t >= glare_start() + GLARE_SECS;
        self.animate = leaving || !resting;
        let sound = self.cfg.ui.intro_sound.as_str();
        if sound != "off" && !self.smoke && !reduced && !leaving && first_sound(t, &mut splash.sounded) {
            splash.sound = sound::play(sound::file(&self.root, sound), t, rows::music_volume(&self.cfg));
        }

        // Laid out in the pixels of the logo's own picture, so the name keeps its place under it.
        let on_light = p.on_light;
        let cx = width / 2.;
        let unit = (height * 0.42 / 604.).min(width * 0.62 / 838.);
        let foot = 130.;
        let top = ((height - 832. * unit - foot) * 0.5).max(14.) - 10. * out;
        let glint = if reduced { 0. } else { ((t - glare_start()) / GLARE_SECS).clamp(0., 1.) };
        let stage = mark::Stage { cx, top, unit };
        mark::paint(p, stage, if reduced { 60. } else { t }, glint);

        // The name in the logo's own lettering, letter by letter as on a typewriter.
        let at = |y: f32| top + (y - mark::MARK_TOP) * unit;
        let place = name::Place { cx, top, unit };
        let violet = Rgba::hex(if on_light { 0x7434d2 } else { 0xb884ff });
        name::paint(p, place, title.len(), WHITE, violet);
        // The caret stands where the next letter goes, and leaves as Start comes.
        if t >= TYPE_MS as f32 / 1000. && alpha < 0.5 && !reduced {
            p.rect_free(name::caret(place, title.len()), WHITE.alpha(1. - alpha * 2.), 0.);
        }

        if typing_done && alpha * 255. >= 1.0 {
            // The version stands midway between the name and Start; all rise a few pixels into place.
            let name_foot = at(1031.);
            let r = Rect::new(cx - 100., name_foot + 46. + (1. - alpha) * 10., 200., 52.);
            p.text_mid(VERSION, cx, r.y - 23., bold(13.), SUB);
            // Pointing at START (or having it focused without a mouse) makes it glow.
            let glow = self.hover_t(START);
            primary_fill(p, r, glow);
            name::start(p, cx, r.y + r.h * 0.5 - 1., 14., DARK);
            p.text_mid("Press Enter", cx, r.bottom() + 23., bold(13.), SUB);
            if alpha < 1. {
                // The page is one colour here, so a veil fades the button and its light as one.
                let veil = Rect::new(cx - 160., name_foot + 4., 320., r.bottom() + 40. - name_foot);
                p.rect(veil, BASE.alpha(1. - alpha), 0.);
            }
            if ready {
                p.hit(START, Part::Button, r);
            }
        }
        if out > 0. {
            // The same for the exit: every layer goes evenly, and none shows through another.
            p.rect(Rect::new(0., 0., width, height), BASE.alpha(out), 0.);
        }
    }

    // Removes the splash and leaves the page ready for input, with one more frame requested.
    fn finish_splash(&mut self) {
        self.splash = None;
        self.hover = None;
        self.down = None;
        self.reset_focus();
        self.animate = true;
    }

    pub(super) fn splash_input(&mut self, input: Input) -> Action {
        if matches!(input, Input::Key(27)) {
            return Action::Quit;
        }
        let reduced = self.cfg.ui.reduce_motion;
        let splash = self.splash.as_mut().unwrap();
        // Safety net: if the exit time has passed but no frame ended it, end it now.
        // The event is consumed so it cannot also press something on the page.
        if splash
            .leaving
            .is_some_and(|(t, _)| t.elapsed().as_millis() >= OUT_MS)
        {
            self.finish_splash();
            return Action::None;
        }
        // Ignore everything while Start is not visible yet or the exit is already running.
        if !splash.ready || splash.leaving.is_some() {
            return Action::None;
        }
        let start = match input {
            // Space arrives as a character, not a key code.
            Input::Key(13 | 32) | Input::Char(' ') | Input::Pad(4096) => true,
            Input::Move(x, y) | Input::Down(x, y) | Input::Up(x, y) => {
                self.mode = InputMode::Pointer;
                let over = self
                    .hits
                    .test(x, y, self.displayed, self.mask)
                    .is_some_and(|h| h.node == START);
                self.hover = over.then_some(START);
                match input {
                    Input::Down(..) => {
                        splash.pressed = over;
                        false
                    }
                    Input::Up(..) => std::mem::take(&mut splash.pressed) && over,
                    _ => false,
                }
            }
            _ => false,
        };
        if start {
            splash.sound = None;
            if reduced {
                self.finish_splash();
            } else {
                let at = splash.since.map_or(Duration::ZERO, |t| t.elapsed());
                splash.leaving = Some((Instant::now(), at));
                splash.ready = false;
                splash.pressed = false;
                self.animate = true;
            }
            self.hover = None;
        }
        Action::None
    }
}

#[test]
fn start_gates_input_and_preserves_destination() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = smoke::fixture(dir.path(), None, dir.path().join("art"))?;
    for page in [Page::Setup(1), Page::Home] {
        app.goto(page);
        app.splash = Some(Splash::default());
        app.input(Input::Key(13))?;
        assert!(app.splash.is_some());
        app.cfg.ui.reduce_motion = true;
        smoke::frame(&mut app)?;
        assert_eq!(app.hits.iter().filter(|h| h.node == START).count(), 1);
        if page == Page::Home {
            smoke::click(&mut app, START)?;
        } else {
            app.input(Input::Pad(4096))?;
        }
        assert!(app.splash.is_none());
        assert_eq!(app.page, page);
        smoke::frame(&mut app)?;
        assert!(app.hits.iter().all(|h| h.node != START));
    }
    Ok(())
}

// Full animated exit for every way of pressing Start: after OUT_MS the page must be painted
// in the very frame the splash ends, and a late input must also finish a stalled exit.
#[test]
fn animated_exit_reaches_the_page_for_every_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = smoke::fixture(dir.path(), None, dir.path().join("art"))?;
    app.cfg.ui.reduce_motion = false;
    let ago = |ms: u64| Instant::now() - Duration::from_millis(ms);
    for (case, press) in ["enter", "space", "pad", "mouse"].into_iter().enumerate() {
        app.goto(Page::Home);
        app.splash = Some(Splash { since: Some(ago(10_000)), ..Default::default() });
        smoke::frame(&mut app)?;
        assert!(app.splash.as_ref().unwrap().ready, "{press}: Start not ready");
        match press {
            "enter" => drop(app.input(Input::Key(13))?),
            "space" => drop(app.input(Input::Char(' '))?),
            "pad" => drop(app.input(Input::Pad(4096))?),
            _ => drop(smoke::click(&mut app, START)?),
        }
        let leaving = app.splash.as_mut().unwrap().leaving.as_mut();
        let (t, _) = leaving.unwrap_or_else(|| panic!("{press}: Start press ignored"));
        *t = ago(OUT_MS as u64 + 50);
        if case % 2 == 0 {
            // Normal path: the next frame ends the exit and already shows the page.
            smoke::frame(&mut app)?;
        } else {
            // Stalled path: no frame came, any input finishes the exit and is consumed.
            assert_eq!(app.input(Input::Key(13))?, Action::None);
            smoke::frame(&mut app)?;
        }
        assert!(app.splash.is_none(), "{press}: splash still up");
        assert_eq!(app.page, Page::Home);
        assert!(app.hits.iter().any(|h| h.node != START), "{press}: page not painted");
        assert!(app.hits.iter().all(|h| h.node != START));
    }
    Ok(())
}

#[test]
fn title_is_typed_after_the_logo_and_respects_reduced_motion() {
    let at = |ms: u128| Duration::from_millis(ms as u64);
    assert_eq!(typed(Duration::ZERO, false), "");
    assert_eq!(typed(at(TYPE_MS), false), "");
    assert_eq!(typed(at(TYPE_MS + STEP_MS * 3), false), "HUA");
    assert_eq!(typed(at(TYPE_MS + STEP_MS * name::FIRST.len() as u128), false), "HUATWENI");
    assert_eq!(typed(at(4000), false), TITLE);
    assert_eq!(typed(Duration::ZERO, true), TITLE);
    assert_eq!(TITLE, format!("{} {}", name::FIRST, name::SECOND));
}

#[test]
fn start_fades_in_after_typing() {
    let done = Duration::from_millis((TYPE_MS + TITLE.len() as u128 * STEP_MS) as u64);
    assert_eq!(fade_alpha(done, false), 0.0);
    assert_eq!(fade_alpha(Duration::ZERO, false), 0.0);
    assert_eq!(fade_alpha(Duration::from_secs(4), false), 1.0);
    assert_eq!(fade_alpha(Duration::ZERO, true), 1.0);
}

// The scene stays far below the frame's quad limit at every moment, and rests at the end.
#[test]
fn every_moment_is_cheap_and_the_end_is_still() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = smoke::fixture(dir.path(), None, dir.path().join("art"))?;
    app.cfg.ui.reduce_motion = false;
    let mut most = 0;
    for spec in [OutputSpec::new(1024, 704, 1), OutputSpec::new(2560, 1440, 1), OutputSpec::new(3840, 2160, 1)] {
        for ms in (0..6000).step_by(150) {
            app.splash = Some(Splash::started_ago(ms));
            app.paint(spec)?;
            most = most.max(app.packet.quads().len());
        }
        app.splash = Some(Splash::started_ago(20_000));
        // Springs of the fixture's pointer may need a frame.
        app.paint(spec)?;
        app.paint(spec)?;
        assert!(!app.animate, "the finished scene still asks for frames");
    }
    println!("most quads in a frame: {most}");
    assert!(most < 8_000, "{most} quads");
    Ok(())
}
