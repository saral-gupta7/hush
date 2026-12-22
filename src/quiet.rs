//! The hush: ⌘. leaves only the page, until it is pressed again. Nothing else hides the bars.
use super::*;

impl State {
    /// Whether everything but the note is put away, because it was asked to be.
    pub fn hushed(&self) -> bool {
        self.bare && self.base() == "editor"
    }
}
/// Fade a part of the window out while only the page is on show.
pub fn quiet(e: El, s: &State) -> El {
    let e = e.opacity_motion(rune::Spring::new(0.35, 0.));
    if s.hushed() { e.opacity(0.).inert() } else { e }
}
