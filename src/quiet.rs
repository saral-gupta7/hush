//! The hush: while you type, everything but the note fades. Moving the pointer brings it back.
use super::*;

/// Seconds of steady typing before the window goes quiet, and the longest pause that counts.
const SETTLE: f64 = 2.5;
const PAUSE: f64 = 2.;
/// How far the pointer moves before everything comes back.
const NUDGE: f32 = 6.;

#[derive(Default)]
pub struct Hush {
    on: bool,
    since: f64,
    last: f64,
    at: Option<(f32, f32)>,
}
impl State {
    /// Whether everything but the note has faded.
    pub fn hushed(&self) -> bool {
        self.alone()
            || self.hushing.on
                && self.model.page == "editor"
                && self.panel.is_empty()
                && self.error.is_empty()
    }
    /// Whether the page was asked to stand alone. It does until it is asked not to.
    pub fn alone(&self) -> bool {
        self.bare && self.base() == "editor"
    }
    /// A key was typed into the note.
    pub fn typed(&mut self, now: f64) {
        let h = &mut self.hushing;
        if now - h.last > PAUSE || h.last == 0. {
            h.since = now
        }
        h.last = now;
        if self.settings.hush && !h.on && now - h.since >= SETTLE {
            h.on = true;
            h.at = None
        }
    }
    /// Quiet at once, or back again.
    pub fn hush(&mut self, on: bool) {
        self.hushing = Hush {
            on,
            ..Default::default()
        }
    }
    /// The pointer moved. A small nudge of the desk doesn't count.
    pub fn stir(&mut self, x: f32, y: f32) {
        match self.hushing.at {
            None => self.hushing.at = Some((x, y)),
            Some((a, b)) if (x - a).hypot(y - b) > NUDGE => self.hush(false),
            _ => {}
        }
    }
}
/// Fade a part of the window away while the note is being written. It goes slowly and comes back at
/// once.
pub fn quiet(e: El, s: &State) -> El {
    let e = e.opacity_motion(rune::Spring::new(if s.hushed() { 1.4 } else { 0.35 }, 0.));
    if s.hushed() { e.opacity(0.).inert() } else { e }
}
