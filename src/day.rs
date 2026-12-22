//! The living theme: Fuji under the sky of the hour, the light each note was written in, and the
//! hush that falls over the window while you type.
use super::*;
use chrono::{DateTime, Local, Timelike};
use std::cell::OnceCell;

/// The theme that follows the day.
pub const LIVE: &str = "fuji";
/// The note banner that shows the light a note was written in.
pub const OWN: &str = "light";
/// Pictures are repainted every other minute, too small a step to see.
const PER_HOUR: f32 = 30.;
/// Seconds of steady typing before the window goes quiet, and the longest pause that counts.
const SETTLE: f64 = 2.5;
const PAUSE: f64 = 2.;
/// Seconds it takes to play a whole day.
const PLAY: f64 = 16.;
/// How far the pointer moves before everything comes back.
const NUDGE: f32 = 6.;

/// Which picture, the step of the day, whether the page is pale, and the shape of it.
type Moment = (Kind, i32, bool, i32);
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Strip,
    WholeDay,
    Sheet,
}

/// What the living theme remembers between frames.
#[derive(Default)]
pub struct Day {
    /// The hour to show instead of the real one, for samples and tests.
    pub fixed: Option<f32>,
    /// When a played day began, the hour it began at, and the hour it has reached.
    play: Option<(f64, f32)>,
    now: f32,
    /// The picture on screen, counted in steps since midnight.
    step: Option<i32>,
    scene: OnceCell<Option<sky::Scene>>,
    skies: std::cell::RefCell<Vec<(Moment, Pixels)>>,
    pub hush: Hush,
}
#[derive(Default)]
pub struct Hush {
    on: bool,
    since: f64,
    last: f64,
    at: Option<(f32, f32)>,
}
/// How far the page has scrolled under the toolbar, from 0 to 1.
pub struct Veil(pub rune::Live<f32>);
impl Default for Veil {
    fn default() -> Self {
        Self(rune::Live::new(0.))
    }
}

fn clock(t: impl Timelike) -> f32 {
    t.hour() as f32 + t.minute() as f32 / 60. + t.second() as f32 / 3600.
}
fn color(c: sky::Rgb) -> Color {
    let [r, g, b] = c.map(|v| (v * 255.).round() as u8);
    hex(&format!("#{r:02x}{g:02x}{b:02x}")).unwrap()
}
/// The palette of an hour.
pub fn palette(hour: f32, light: bool, glass: bool) -> Palette {
    let [bg, pop, ink, body, soft, accent, match_color] = sky::tone(hour, light).map(color);
    Palette {
        bg,
        pop,
        ink,
        body,
        soft,
        accent,
        line: ink.alpha(0.09),
        hover: ink.alpha(0.055),
        match_color,
        light,
        glass,
        framed: false,
    }
}
/// The theme as the pickers list it, in its evening colours.
pub fn theme() -> finder::Theme {
    let hex = |c: sky::Rgb| {
        let [r, g, b] = c.map(|v| (v * 255.).round() as u8);
        format!("#{r:02X}{g:02X}{b:02X}")
    };
    finder::Theme {
        name: "Fuji".into(),
        id: LIVE.into(),
        light: false,
        colors: sky::tone(18., false).map(hex).to_vec(),
    }
}
impl Note {
    /// Work out the light the note was written in, from its front matter or else from `born`.
    pub fn light(&mut self) {
        static STAMP: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(
                r#"(?m)^(?:created|date)\s*:\s*["']?(\d{4}-\d\d-\d\d)[T ](\d\d:\d\d)"#,
            )
            .unwrap()
        });
        let front = self
            .content
            .strip_prefix("---\n")
            .and_then(|t| t.split_once("\n---"))
            .and_then(|(head, _)| STAMP.captures(head))
            .and_then(|m| {
                chrono::NaiveDateTime::parse_from_str(
                    &format!("{} {}", &m[1], &m[2]),
                    "%Y-%m-%d %H:%M",
                )
                .ok()
            });
        let Some(time) =
            front.or_else(|| self.born.map(|t| DateTime::<Local>::from(t).naive_local()))
        else {
            return;
        };
        self.hour = clock(time);
        let year = if time.date().format("%Y").to_string() == Local::now().format("%Y").to_string()
        {
            ""
        } else {
            " %Y"
        };
        self.written = written(
            self.hour,
            &time.format(&format!("%-d %b{year}")).to_string(),
        );
    }
}
/// “Dusk, 22 Dec”.
pub fn written(hour: f32, date: &str) -> String {
    let name = sky::name(hour);
    format!("{}{}, {date}", name[..1].to_uppercase(), &name[1..])
}
impl State {
    pub fn living(&self) -> bool {
        self.model.art == LIVE
    }
    /// The hour on the wall, or the one being played.
    pub fn hour(&self) -> f32 {
        if self.day.play.is_some() {
            self.day.now
        } else {
            self.day.fixed.unwrap_or_else(|| clock(Local::now()))
        }
    }
    /// The light the page is drawn in: the open note's own, or this hour's.
    pub fn light(&self) -> f32 {
        match &self.current {
            Some(n) if self.base() == "editor" => n.hour,
            _ => self.hour(),
        }
    }
    /// Whether the living theme's page is pale at this hour.
    pub fn pale(&self) -> bool {
        match self.settings.page.as_str() {
            "light" => true,
            "day" => (7. ..18.).contains(&self.hour()),
            _ => false,
        }
    }
    fn scene_of_fuji(&self) -> Option<&sky::Scene> {
        self.day
            .scene
            .get_or_init(|| {
                let bytes = include_bytes!("../assets/art/fuji-land.png");
                let (w, h, data) =
                    rune::raster_rgba_contain(bytes, 1800, 600, ImageLimits::new()).ok()?;
                sky::Scene::new(w as usize, h as usize, &data)
            })
            .as_ref()
    }
    /// A picture from the last few, or a new one.
    fn painted(
        &self,
        key: Moment,
        paint: impl FnOnce(&sky::Scene) -> (usize, usize, Vec<u8>),
    ) -> Option<Pixels> {
        // While a day plays every frame has a picture of its own, not worth keeping.
        let keep = self.day.play.is_none();
        let mut kept = self.day.skies.borrow_mut();
        if keep && let Some((_, px)) = kept.iter().find(|k| k.0 == key) {
            return Some(px.clone());
        }
        let (w, h, data) = paint(self.scene_of_fuji()?);
        let px = Pixels::from_rgba(w as u32, h as u32, data);
        if keep {
            // Home's sky and the last few notes'.
            if kept.len() >= 5 {
                kept.remove(0);
            }
            kept.push((key, px.clone()));
        }
        Some(px)
    }
    /// The hour a picture is painted for, and its step.
    fn moment(&self, hour: f32) -> (f32, i32) {
        let step = (hour * PER_HOUR).round() as i32;
        if self.day.play.is_some() {
            (hour, step)
        } else {
            (step as f32 / PER_HOUR, step)
        }
    }
    /// The painting for an hour.
    pub fn painting(&self, hour: f32) -> Option<Pixels> {
        let (hour, step) = self.moment(hour);
        let pale = self.model.light;
        // While a day plays, half the detail keeps every frame quick.
        let rough = if self.day.play.is_some() { 2 } else { 1 };
        self.painted((Kind::Strip, step, pale, rough), |s| {
            s.paint(hour, pale, rough as usize)
        })
    }
    /// The whole day as one strip, with this share of the land in view.
    pub fn whole_day(&self, span: f32) -> Option<Pixels> {
        let (hour, step) = self.moment(self.hour());
        let pale = self.model.light;
        // Twentieths are close enough: a resize doesn't paint a picture for every point.
        let part = (span.clamp(0.2, 1.) * 20.).ceil() as i32;
        self.painted((Kind::WholeDay, step, pale, part), |s| {
            s.whole_day(pale, sky::tone(hour, pale)[0], part as f32 / 20.)
        })
    }
    /// The painting as a tall sheet, this much wider than high, with the land over its lower part.
    pub fn sheet(&self, hour: f32, ratio: f32, land: f32) -> Option<Pixels> {
        let (hour, step) = self.moment(hour);
        let pale = self.model.light;
        let shape = (ratio * 40.).round().max(4.);
        let key = (
            Kind::Sheet,
            step,
            pale,
            shape as i32 * 100 + (land * 100.) as i32,
        );
        self.painted(key, |s| s.hang(hour, pale, shape / 40., land))
    }
    /// Whether a day is being played.
    pub fn playing(&self) -> bool {
        self.day.play.is_some()
    }
    /// Move the sky on. Returns whether the window needs drawing again.
    pub fn pass(&mut self, now: f64, tx: &mut Tx) -> bool {
        if !self.living() {
            self.day.play = None;
            return false;
        }
        let light = self.model.light;
        self.model.light = self.pale();
        if let Some((began, from)) = self.day.play {
            let t = ((now - began) / PLAY).clamp(0., 1.);
            // Eases away from now and back into it.
            let t = t * t * (3. - 2. * t);
            self.day.now = (from + 24. * t as f32).rem_euclid(24.);
            if t >= 1. {
                self.day.play = None
            } else {
                tx.wake_at(now + 1. / 40.)
            }
            tx.instant();
            return true;
        }
        let step = (self.hour() * PER_HOUR).round() as i32;
        if self.day.fixed.is_some() || self.day.step == Some(step) {
            return light != self.model.light;
        }
        let first = self.day.step.replace(step).is_none();
        tx.wake_at(now + 3600. / PER_HOUR as f64);
        !first
    }
    /// Play one whole day over the home page, starting and ending now.
    pub fn play(&mut self, tx: &mut Tx) {
        self.day.now = self.hour();
        self.day.play = Some((tx.clock(), self.day.now));
        tx.wake_at(tx.clock() + 1. / 40.)
    }
    /// End a played day. Returns whether one was playing.
    pub fn stop(&mut self) -> bool {
        self.day.play.take().is_some()
    }
    /// Whether everything but the note has faded.
    pub fn hushed(&self) -> bool {
        self.day.hush.on
            && self.model.page == "editor"
            && self.panel.is_empty()
            && self.error.is_empty()
    }
    /// A key was typed into the note.
    pub fn typed(&mut self, now: f64) {
        let h = &mut self.day.hush;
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
        self.day.hush = Hush {
            on,
            ..Default::default()
        }
    }
    /// The pointer moved. A small nudge of the desk doesn't count.
    pub fn stir(&mut self, x: f32, y: f32) {
        match self.day.hush.at {
            None => self.day.hush.at = Some((x, y)),
            Some((a, b)) if (x - a).hypot(y - b) > NUDGE => self.hush(false),
            _ => {}
        }
    }
}
/// It goes slowly and comes back at once.
fn breath(s: &State) -> rune::Spring {
    rune::Spring::new(if s.hushed() { 1.4 } else { 0.35 }, 0.)
}
/// The opposite of `quiet`: something seen only through the hush.
pub fn loud(e: El, s: &State) -> El {
    e.opacity_motion(breath(s))
        .opacity(if s.hushed() { 1. } else { 0. })
        .inert()
}
/// Fade a part of the window away while the note is being written.
pub fn quiet(e: El, s: &State) -> El {
    let e = e.opacity_motion(breath(s));
    if s.hushed() { e.opacity(0.).inert() } else { e }
}
