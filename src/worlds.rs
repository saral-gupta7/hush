//! What each theme brings with it besides colour: a painting over home and behind the head of a note,
//! an emblem, a few words of its own, and sometimes weather. Themes without a painting have Fuji
//! instead, under the sky of a whole day.
use super::*;
use chrono::{DateTime, Local, Timelike};
use finder::{THEMES, Theme};
use std::cell::RefCell;
use std::collections::HashMap;

macro_rules! paintings {
    ($($id:literal)*) => {
        /// A theme's painting, and the small crop of it the pickers show.
        fn files(id: &str) -> Option<(&'static [u8], &'static [u8])> {
            Some(match id {
                $($id => (
                    include_bytes!(concat!("../assets/art/", $id, ".jpg")),
                    include_bytes!(concat!("../assets/art/thumbs/", $id, ".jpg")),
                ),)*
                _ => return None,
            })
        }
    };
}
paintings!("spider" "nevermore" "knight" "grand" "soul" "hunter" "leafy" "wisteria" "walls"
    "notebook" "domain" "unit" "upside" "desert" "arrakis" "ring" "castle" "twin" "railway"
    "winter" "bebop");

/// Settings values for the picture over home: the theme's own, or none.
pub const ART: &str = "art";
pub const NONE: &str = "none";
/// The sky is painted again every other minute, too small a step to see.
const PER_HOUR: f32 = 30.;
/// Lights shown in the sky at most.
const LIGHTS: usize = 150;
/// Weather moves this many times a second while the window is in front.
const FRAMES: f64 = 30.;
const WEATHER: rune::WakeKey = rune::WakeKey::new(1);

/// Every emblem twice: for the bar, and in a finer line for the corner of a page.
static EMBLEMS: LazyLock<HashMap<&'static str, [Icon; 2]>> = LazyLock::new(|| {
    THEMES
        .iter()
        .filter(|t| !t.icon.is_empty())
        .map(|t| {
            // Icons live as long as the app does, so what they are made of can too.
            let drawn = |line: f32| Icon {
                name: Box::leak(format!("hush-of-{}-{line}", t.id).into_boxed_str()),
                view: 24.,
                body: Box::leak(
                    format!(
                        r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="{line}">{}</g>"#,
                        t.icon
                    )
                    .into_boxed_str(),
                ),
            };
            (t.id.as_str(), [drawn(1.6), drawn(0.6)])
        })
        .collect()
});
static THUMBS: LazyLock<HashMap<&'static str, Pixels>> = LazyLock::new(|| {
    THEMES
        .iter()
        .filter_map(|t| Some((t.id.as_str(), decode(files(&t.id)?.1, 260, 100)?)))
        .collect()
});
static LAND: LazyLock<Option<sky::Scene>> = LazyLock::new(|| {
    let bytes = include_bytes!("../assets/art/fuji-land.png");
    let (w, h, data) = rune::raster_rgba_contain(bytes, 1800, 600, ImageLimits::new()).ok()?;
    sky::Scene::new(w as usize, h as usize, &data)
});
fn decode(bytes: &[u8], w: u32, h: u32) -> Option<Pixels> {
    let (w, h, data) = rune::raster_rgba_contain(bytes, w, h, ImageLimits::new()).ok()?;
    Some(Pixels::from_rgba(w, h, data))
}
/// The small picture of a theme, when it has one.
pub fn thumb(t: &Theme) -> Option<&'static Pixels> {
    THUMBS.get(t.id.as_str())
}
/// A theme's own sign, or the app's.
pub fn emblem(t: &Theme, size: f32, c: Color) -> El {
    match EMBLEMS.get(t.id.as_str()) {
        Some([i, _]) => icon(i, size).color(c),
        None => meter::mark(size, c),
    }
}

/// Paintings and skies kept between frames, and the clock the weather runs on.
pub struct Easel {
    art: RefCell<Vec<(String, Pixels)>>,
    skies: RefCell<Vec<(Sky, Pixels)>>,
    time: rune::Live<f32>,
    /// The hour to show instead of the real one, for samples and tests.
    pub fixed: Option<f32>,
    step: Option<i32>,
    /// Whether the window was in front when it was last drawn.
    pub front: std::cell::Cell<bool>,
}
/// Whether it is a whole day, the step of the day, whether the page is pale, and the page's colour.
type Sky = (bool, i32, bool, String);
impl Default for Easel {
    fn default() -> Self {
        Self {
            art: RefCell::default(),
            skies: RefCell::default(),
            time: rune::Live::new(0.),
            fixed: None,
            step: None,
            front: std::cell::Cell::new(false),
        }
    }
}

fn clock(t: impl Timelike) -> f32 {
    t.hour() as f32 + t.minute() as f32 / 60. + t.second() as f32 / 3600.
}
impl Note {
    /// Work out the hour the note was begun at, from its front matter or else from `born`.
    pub fn hour_made(&mut self) {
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
        let made = front.or_else(|| self.born.map(|t| DateTime::<Local>::from(t).naive_local()));
        self.begun = made.map(|t| {
            let year = if t.format("%Y").to_string() == Local::now().format("%Y").to_string() {
                ""
            } else {
                " %Y"
            };
            let hour = clock(t);
            let name = sky::name(hour);
            let date = t.format(&format!("%-d %b{year}")).to_string();
            (
                hour,
                format!("{}{}, {date}", name[..1].to_uppercase(), &name[1..]),
            )
        })
    }
}
impl State {
    /// The theme on screen, which may only be being tried on.
    pub fn theme(&self) -> &'static Theme {
        THEMES
            .iter()
            .find(|t| t.id == self.model.theme)
            .unwrap_or(&THEMES[0])
    }
    pub fn hour(&self) -> f32 {
        self.easel.fixed.unwrap_or_else(|| clock(Local::now()))
    }
    /// The painting of the theme on screen.
    fn painting(&self) -> Option<Pixels> {
        let t = self.theme();
        let mut kept = self.easel.art.borrow_mut();
        if let Some((_, px)) = kept.iter().find(|k| k.0 == t.id) {
            return Some(px.clone());
        }
        let px = decode(files(&t.id)?.0, 1800, 420)?;
        if kept.len() >= 3 {
            kept.remove(0);
        }
        kept.push((t.id.clone(), px.clone()));
        Some(px)
    }
    /// Fuji: the whole day side by side, or as it looks at one hour.
    fn fuji(&self, hour: Option<f32>, p: Palette) -> Option<Pixels> {
        // The whole day is the same picture at any time of it. A note's hour is near enough to the
        // quarter, and faint enough for half the detail, so opening one never waits for paint.
        let step = (hour.unwrap_or(0.) * 4.).round() as i32;
        let key = (
            hour.is_none(),
            step,
            p.light,
            self.theme().colors[0].clone(),
        );
        let mut kept = self.easel.skies.borrow_mut();
        if let Some((_, px)) = kept.iter().find(|k| k.0 == key) {
            return Some(px.clone());
        }
        let scene = LAND.as_ref()?;
        let (w, h, data) = if hour.is_none() {
            let part = |i: usize| {
                let v = self.theme().colors[0].get(i..i + 2);
                v.and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0) as f32 / 255.
            };
            scene.whole_day(p.light, [part(1), part(3), part(5)], 1.)
        } else {
            scene.paint(step as f32 / 4., p.light, 2)
        };
        let px = Pixels::from_rgba(w as u32, h as u32, data);
        if kept.len() >= 4 {
            kept.remove(0);
        }
        kept.push((key, px.clone()));
        Some(px)
    }
    /// How tall the picture over home stands, the bar over it included. None when there is none.
    pub fn sky_height(&self, w: f32, h: f32, bar: f32) -> Option<f32> {
        if self.home_banner().is_some() {
            return Some(bar + self.banner_height(pictures::HOME) - 20.);
        }
        (self.settings.banner != NONE).then(|| (w * 0.155).clamp(132., 230.).min(h * 0.3).round())
    }
    /// “Five notes in the ship’s log today”, or what the theme says on an empty day.
    pub fn tally(&self) -> String {
        let n = self.days.get(&meter::today()).copied().unwrap_or(0) as usize;
        let t = self.theme();
        match n {
            0 if !t.none.is_empty() => t.none.clone(),
            _ if t.day.is_empty() || n == 0 => lists::tally(n),
            _ => lists::tally(n).replace("today", &t.day),
        }
    }
    /// How the theme says whether a note is saved.
    pub fn said(&self) -> &'static str {
        let edited = self.dirty.is_some();
        match self.theme().said.get(edited as usize) {
            Some(word) => word,
            None if edited => "Edited",
            None => "Saved",
        }
    }
    /// Whether weather is falling over the page on screen.
    fn weather(&self) -> Option<f32> {
        let kinds = [
            "rain", "snow", "petals", "leaves", "embers", "spores", "sand",
        ];
        let kind = kinds.iter().position(|k| *k == self.theme().weather)?;
        (self.settings.weather
            && self.settings.motion
            && self.settings.banner == ART
            && self.base() == "all"
            && self.framing.is_none())
        .then_some(kind as f32)
    }
    /// Keep the sky on time and the weather moving. Returns whether the window needs drawing again.
    pub fn pass(&mut self, now: f64, tx: &mut Tx) -> bool {
        if self.demo || self.settings.banner != ART || self.base() != "all" {
            return false;
        }
        if self.weather().is_some() && tx.window_visible() {
            let front = self.easel.front.get();
            if front {
                self.easel.time.set((now % 7200.) as f32);
            }
            // Behind another window it stands still, and looks now and then whether it still is.
            tx.wake_at_key(WEATHER, now + if front { 1. / FRAMES } else { 1. })
        }
        let step = (self.hour() * PER_HOUR).round() as i32;
        if self.easel.step.replace(step) == Some(step) {
            return false;
        }
        tx.wake_at(now + 3600. / PER_HOUR as f64);
        true
    }
}

/// A soft ground under the bar, so its words read over any picture.
fn shade(w: f32, bar: f32, p: Palette, much: f32) -> El {
    el().absolute(0., 0.)
        .size(w, bar * 1.5)
        .inert()
        .linear_gradient(
            std::f32::consts::PI,
            [(0., p.bg.alpha(much)), (1., p.bg.alpha(0.))],
        )
}
/// The picture across the top of home, with a light for every note at the hour it was begun.
pub fn over_home(s: &State, w: f32, tall: f32, bar: f32, p: Palette) -> Option<El> {
    if s.home_banner().is_some() {
        let art = library::banner(s, w, tall, p, false)?;
        return Some(art.child(shade(w, bar, p, 0.6)));
    }
    let painted = s.painting();
    let (px, y) = match &painted {
        Some(px) => (px.clone(), s.theme().y.unwrap_or(0.6)),
        None => (s.fuji(None, p)?, 0.24),
    };
    let frame = pictures::Frame {
        y,
        ..Default::default()
    };
    let mut out = el()
        .key("banner")
        .absolute(0., 0.)
        .size(w, tall)
        .child(pictures::crop(&px, frame, w, tall).mask_fade_y(0., 0.42))
        .child(shade(w, bar, p, 0.5));
    if let Some(kind) = s.weather() {
        out = out.child(falling(s, kind, w, tall, p))
    }
    Some(out.child(lights(s, w, tall, bar, p)))
}
/// The same picture, low and faint, behind the head of a note. Without a painting it is the sky of the
/// hour the note was begun at.
pub fn over_note(s: &State, w: f32, bar: f32, split: bool, p: Palette) -> Option<El> {
    if !s.settings.art || !split && s.note_banner().is_some() {
        return None;
    }
    let (px, y) = match s.painting() {
        Some(px) => (px, s.theme().y.unwrap_or(0.6)),
        None => {
            let hour = s.current.as_ref()?.begun.as_ref().map_or(18., |b| b.0);
            (s.fuji(Some(hour), p)?, 0.24)
        }
    };
    let frame = pictures::Frame {
        y,
        ..Default::default()
    };
    let tall = if split {
        bar + 6.
    } else {
        bar + (w * 0.075).clamp(58., 92.)
    };
    Some(
        el().key("page-art")
            .absolute(0., 0.)
            .size(w, tall)
            .inert()
            .child(
                pictures::crop(&px, frame, w, tall)
                    .mask_fade_y(0., if split { 0.5 } else { 0.72 })
                    .opacity(if split {
                        0.42
                    } else if p.light {
                        0.75
                    } else {
                        0.62
                    }),
            )
            .child(shade(w, bar, p, 0.6)),
    )
}
/// The theme's emblem, large and barely there, in the corner of the page.
pub fn watermark(s: &State, w: f32, h: f32, p: Palette) -> Option<El> {
    const SIZE: f32 = 150.;
    let [_, i] = EMBLEMS.get(s.theme().id.as_str())?;
    let beside = (w - s.settings.width) * 0.5;
    (s.settings.art && beside > SIZE * 0.9).then(|| {
        el().key("watermark")
            .absolute(w - SIZE - 22., h - SIZE - 20.)
            .size(SIZE, SIZE)
            .inert()
            .child(icon(i, SIZE).color(p.ink.alpha(if p.light { 0.12 } else { 0.08 })))
    })
}
/// A number between 0 and 1 that is always the same for the same note.
fn chance(id: &str) -> f32 {
    let h = id.bytes().fold(0xcbf2_9ce4u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    });
    ((h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d) >> 8) as f32 / 16_777_216.
}
/// Every recent note as a light at the hour it was begun, and a line where the day has got to.
fn lights(s: &State, w: f32, tall: f32, bar: f32, p: Palette) -> El {
    let mut sky = el().key("lights").absolute(0., 0.).size(w, tall);
    let white = if p.light {
        p.ink
    } else {
        hex("#ffffff").unwrap()
    };
    let (from, to) = (bar + 8., (tall * 0.66).max(bar + 20.));
    let spot = |n: &Note| {
        let hour = n.begun.as_ref().map_or(12., |b| b.0);
        (
            (hour / 24. * w).clamp(9., w - 9.).round(),
            (from + chance(&n.id) * (to - from)).round(),
        )
    };
    let named = s
        .selected
        .and_then(|i| s.model.notes.get(i))
        .filter(|n| w >= 560. && n.begun.is_some());
    let long = |v: &str| (v.chars().count() as f32 * 7.2).min(240.) + 30.;
    for (i, n) in s.model.notes.iter().enumerate().take(LIGHTS) {
        let Some((_, written)) = &n.begun else {
            continue;
        };
        let (x, y) = spot(n);
        let on = s.selected == Some(i);
        // Lights behind the name step back for it.
        let behind = named.is_some_and(|m| {
            let (a, b) = spot(m);
            let far = if a > w * 0.5 { a - x } else { x - a };
            (0. ..long(&m.title)).contains(&far) && (y - b).abs() < 13.
        });
        if behind && !on {
            continue;
        }
        let near = n.group == "Today" || n.group == "Pinned";
        let r = if on || near { 6. } else { 4. };
        sky = sky.child(
            row()
                .key(format!("light-{i}"))
                .absolute(x - 9., y - 9.)
                .size(18., 18.)
                .center()
                .role("button")
                .label(n.title.clone())
                .help(format!("{}\n{written}", n.title))
                .press_scale(0.9)
                .hover_group()
                .on_press(move |s: &mut State| {
                    s.selected = Some(i);
                    s.act("open")
                })
                .child(
                    el().absolute(5. - r * 0.5, 5. - r * 0.5)
                        .size(r + 8., r + 8.)
                        .radius(r * 0.5 + 4.)
                        .fill(white.alpha(0.24))
                        .group_opacity(if on { 1. } else { 0. }, 1.),
                )
                .child(
                    el().size(r, r)
                        .radius(r * 0.5)
                        .fill(white.alpha(if on || near { 0.96 } else { 0.6 })),
                ),
        )
    }
    // Names lie on the side with more room, on ground of their own where the painting is busy.
    let name = |v: &str, x: f32, y: f32, c: Color| {
        let e = row().h(18.).w(260.).items_center().inert();
        let words = row()
            .h(18.)
            .px(6.)
            .radius(5.)
            .items_center()
            .min_w(0.)
            .fill(p.bg.alpha(0.55))
            .child(label(v, 12., 500., c).min_w(0.));
        if x > w * 0.5 {
            e.absolute(x - 270., y - 9.).justify_end().child(words)
        } else {
            e.absolute(x + 10., y - 9.).child(words)
        }
    };
    if let Some(n) = named {
        let (x, y) = spot(n);
        sky = sky.child(name(&n.title, x, y, white))
    }
    let x = (s.hour() / 24. * w).clamp(1., w - 1.).round();
    sky.child(
        el().key("now")
            .absolute(x, 0.)
            .size(1., tall * 0.8)
            .inert()
            .linear_gradient(
                std::f32::consts::PI,
                [
                    (0., white.alpha(0.)),
                    (0.75, white.alpha(0.6)),
                    (1., white.alpha(0.)),
                ],
            ),
    )
}
/// Rain, snow, petals, leaves, embers, spores or sand, drawn by the graphics card.
fn falling(s: &State, kind: f32, w: f32, tall: f32, p: Palette) -> El {
    let c = match kind as u32 {
        2 => p.accent.mix(hex("#ffd6ee").unwrap(), 0.55),
        3 => p.accent.mix(p.match_color, 0.35),
        4 => p.accent,
        0 => p.body,
        1 => hex("#ffffff").unwrap(),
        _ if p.light => p.soft,
        _ => p.ink,
    };
    el().key("weather")
        .absolute(0., 0.)
        .size(w, tall)
        .inert()
        .shader(
            rune::ElementShader::new(include_str!("weather.wgsl"))
                .live_f32(&s.easel.time)
                .uniform_f32(kind)
                .uniform_f32(0.)
                .uniform_f32(0.)
                .uniform_color(c)
                .hide_while_compiling(),
        )
}
