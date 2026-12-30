//! A picture across the whole window, drawing on it, and taking it out of the note as it is shown.
use super::*;
use crate::pictures::{Look, Part, Pose, WHOLE, show, with_file};
use rune::text::{SystemFontFamily, SystemFontStyle, SystemTextEngine};
use rune::{LineCap, Shape};
use sky::marks::{self, Image, Kind, Mark, TONES, WIDTHS};
use std::path::{Path, PathBuf};

/// Sides no picture is read larger than when it is copied, saved or drawn on.
const MOST: u32 = 7000;
/// The room around a large picture: at the sides, over it and under it.
const PAD: (f32, f32, f32) = (56., 52., 64.);

/// A picture's own pixels, as large as they come.
fn read(path: &Path, shelf: Option<Pixels>) -> Option<Image> {
    let from = |(w, h, px): (u32, u32, Vec<u8>)| Image {
        w: w as usize,
        h: h as usize,
        px,
    };
    editor::image_data(path)
        .ok()
        .and_then(|b| rune::raster_rgba_contain(&b, MOST, MOST, ImageLimits::new()).ok())
        .map(from)
        .or_else(|| shelf?.to_rgba().map(from))
}
fn png(i: &Image) -> Option<Vec<u8>> {
    rune::encode_png_rgba8(i.w as u32, i.h as u32, &i.px).ok()
}
/// What a marked picture remembers: the file it was made from, and its marks.
#[derive(serde::Serialize, Deserialize)]
struct Memory {
    from: String,
    marks: Vec<(u8, [f32; 4], u8)>,
    /// What only words and pen strokes have, by their place in the list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    more: Vec<More>,
    /// Marks with a colour or a width of their own. A Hush from before these passes over them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    looks: Vec<Looks>,
}
#[derive(serde::Serialize, Deserialize)]
struct Looks {
    of: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ink: Option<[u8; 3]>,
    #[serde(default)]
    wide: f32,
}
#[derive(serde::Serialize, Deserialize, Default)]
#[serde(default)]
struct More {
    of: usize,
    path: Vec<[f32; 2]>,
    words: String,
    size: f32,
    turn: u8,
    flip: bool,
}
const KINDS: [Kind; 6] = [
    Kind::Arrow,
    Kind::Frame,
    Kind::Light,
    Kind::Blur,
    Kind::Text,
    Kind::Pen,
];
/// The letter that takes up each of them.
const KEYS: [&str; 6] = ["a", "r", "h", "b", "t", "p"];
/// The thinnest and the thickest line, beside the usual one.
const THIN: f32 = WIDTHS[0];
const THICK: f32 = WIDTHS[4];
/// Whether a mark is made of a line, which can be thicker or thinner.
fn lined(k: Kind) -> bool {
    matches!(k, Kind::Arrow | Kind::Frame | Kind::Pen)
}
/// The colour and the width that were last used, kept from one picture to the next.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Pen {
    tone: u8,
    ink: Option<[u8; 3]>,
    /// 0 is the usual one.
    wide: f32,
}
impl Pen {
    fn color(&self) -> [u8; 3] {
        self.mark().color()
    }
    fn wide(&self) -> f32 {
        self.mark().wide()
    }
    fn mark(&self) -> Mark {
        Mark {
            tone: self.tone,
            ink: self.ink,
            wide: self.wide,
            ..Default::default()
        }
    }
}
/// What is being chosen over the toolbar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Ink,
    Width,
}
/// The chooser's colours: a row of greys, then every hue from pale to deep.
const ACROSS: usize = 12;
const DOWN: usize = 8;
fn shade(across: usize, down: usize) -> [u8; 3] {
    if down == 0 {
        return [(255. * (1. - across as f32 / (ACROSS - 1) as f32)).round() as u8; 3];
    }
    let light = [0.88, 0.76, 0.65, 0.55, 0.45, 0.34, 0.22][(down - 1).min(6)];
    let hue = across as f32 / ACROSS as f32 * 6.;
    let full = (1. - (2. * light - 1f32).abs()) * 0.94;
    let mid = full * (1. - (hue % 2. - 1.).abs());
    let [a, b, c] = match hue as usize {
        0 => [full, mid, 0.],
        1 => [mid, full, 0.],
        2 => [0., full, mid],
        3 => [0., mid, full],
        4 => [mid, 0., full],
        _ => [full, 0., mid],
    };
    [a, b, c].map(|v| ((v + light - full * 0.5) * 255.).round() as u8)
}
/// Where in the chooser the colour nearest to this one is.
fn place(c: [u8; 3]) -> (usize, usize) {
    let far = |(x, y): (usize, usize)| -> i32 {
        let s = shade(x, y);
        (0..3).map(|k| (s[k] as i32 - c[k] as i32).pow(2)).sum()
    };
    (0..ACROSS * DOWN)
        .map(|i| (i % ACROSS, i / ACROSS))
        .min_by_key(|p| far(*p))
        .unwrap_or_default()
}
fn written(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
/// A colour from its hex code, with or without the sign, in six digits or in three.
fn coded(t: &str) -> Option<[u8; 3]> {
    let t = t.trim().trim_start_matches('#');
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let all: Vec<u8> = t
        .chars()
        .filter_map(|c| Some(c.to_digit(16)? as u8))
        .collect();
    match all[..] {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [a, b, c, d, e, f] => Some([a * 16 + b, c * 16 + d, e * 16 + f]),
        _ => None,
    }
}
fn remember(from: &str, marks: &[Mark]) -> String {
    let more = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.kind, Kind::Text | Kind::Pen))
        .map(|(of, m)| More {
            of,
            path: m.path.clone(),
            words: m.words.clone(),
            size: m.size,
            turn: m.turn,
            flip: m.flip,
        })
        .collect();
    let looks = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| m.ink.is_some() || m.wide() != 1.)
        .map(|(of, m)| Looks {
            of,
            ink: m.ink,
            wide: m.wide(),
        })
        .collect();
    let marks = marks
        .iter()
        .map(|m| {
            let kind = KINDS.iter().position(|k| *k == m.kind).unwrap_or(0);
            (kind as u8, [m.a[0], m.a[1], m.b[0], m.b[1]], m.tone)
        })
        .collect();
    let from = from.to_owned();
    let memory = Memory {
        from,
        marks,
        more,
        looks,
    };
    serde_json::to_string(&memory).unwrap_or_default()
}
/// The original of a marked picture and its marks, when the original is still beside it.
fn recall(path: &Path) -> Option<(PathBuf, Vec<Mark>)> {
    let data = editor::image_data(path).ok()?;
    let memory: Memory = serde_json::from_str(&marks::inscribed(&data)?).ok()?;
    // Only ever a name in the same folder.
    let from = path.with_file_name(Path::new(&memory.from).file_name()?);
    let mut marks: Vec<Mark> = memory
        .marks
        .into_iter()
        .map(|(kind, [a, b, c, d], tone)| Mark {
            kind: KINDS[kind as usize % KINDS.len()],
            a: [a, b],
            b: [c, d],
            tone,
            ..Default::default()
        })
        .collect();
    for x in memory.more {
        if let Some(m) = marks.get_mut(x.of) {
            m.path = x.path;
            m.words = x.words;
            m.size = x.size.clamp(0.002, 1.);
            (m.turn, m.flip) = (x.turn % 4, x.flip)
        }
    }
    for x in memory.looks {
        if let Some(m) = marks.get_mut(x.of) {
            m.ink = x.ink;
            if x.wide.is_finite() && x.wide > 0. {
                m.wide = x.wide.clamp(THIN, THICK)
            }
        }
    }
    marks.retain(|m| {
        let all = m.path.iter().chain([&m.a, &m.b]).flatten();
        all.into_iter().all(|v| v.is_finite())
            && (m.kind != Kind::Pen || !m.path.is_empty())
            && (m.kind != Kind::Text || !m.words.trim().is_empty())
    });
    from.is_file().then_some((from, marks))
}
/// How tall new words are beside the picture, how far apart their lines stand, and the room around them.
const WORDS: f32 = 0.032;
const LEAD: f32 = 1.24;
const EDGE: f32 = 0.16;
fn engine<T>(f: impl FnOnce(&mut SystemTextEngine) -> Option<T>) -> Option<T> {
    thread_local!(static ENGINE: std::cell::RefCell<Option<SystemTextEngine>> =
        const { std::cell::RefCell::new(None) });
    ENGINE.with_borrow_mut(|e| {
        if e.is_none() {
            *e = SystemTextEngine::new()
        }
        f(e.as_mut()?)
    })
}
fn style(size: f32) -> SystemFontStyle<'static> {
    SystemFontStyle::new(size.clamp(1., 1000.))
        .with_family(SystemFontFamily::Sans)
        .with_weight(600)
}
fn long(line: &str, size: f32) -> f32 {
    if line.is_empty() {
        return 0.;
    }
    engine(|e| e.shape_line(line, style(size))).map_or(0., |l| l.width)
}
/// The room words take at a size, the space around them included.
fn extent(words: &str, size: f32) -> (f32, f32) {
    let wide = words.split('\n').map(|l| long(l, size)).fold(0., f32::max);
    let n = words.split('\n').count() as f32;
    (wide + size * EDGE * 2., size * (n * LEAD + EDGE * 2.))
}
/// Words in their colour, over a soft shade that keeps them readable on anything.
fn lettered(words: &str, size: f32, tone: [u8; 3]) -> Option<Image> {
    let (w, h) = extent(words, size);
    let (w, h) = (w.ceil() as usize, h.ceil() as usize);
    if w * h == 0 || w * h > 64 << 20 {
        return None;
    }
    let edge = size * EDGE;
    let mut ink = vec![0u8; w * h];
    engine(|e| {
        for (i, line) in words.split('\n').enumerate().filter(|l| !l.1.is_empty()) {
            let set = e.shape_line(line, style(size))?;
            let over = (size * LEAD - set.ascent - set.descent) * 0.5;
            let base = edge + i as f32 * size * LEAD + over + set.ascent;
            for g in &set.glyphs {
                let Some(mask) = e.rasterize_placement(g, size) else {
                    continue;
                };
                let x0 = (edge + g.x).round() as i32 + mask.left;
                let y0 = (base + g.y - set.baseline_y).round() as i32 - mask.top;
                let wide = mask.width.max(1) as usize;
                for (y, row) in mask.pixels.chunks(wide).enumerate() {
                    for (x, v) in row.iter().enumerate() {
                        let (x, y) = (x0 + x as i32, y0 + y as i32);
                        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                            let to = &mut ink[y as usize * w + x as usize];
                            *to = (*to).max(*v)
                        }
                    }
                }
            }
        }
        Some(())
    })?;
    // The shade is the letters themselves, spread out once along each row and once down.
    let reach = ((size * 0.09).round() as usize).max(1);
    let spread = |from: &[f32], along: bool| {
        let (n, m, step, next) = if along { (w, h, 1, w) } else { (h, w, w, 1) };
        let mut out = vec![0f32; w * h];
        for j in 0..m {
            let mut sum = 0f32;
            for i in 0..n + reach {
                if i < n {
                    sum += from[j * next + i * step]
                }
                if i > reach * 2 {
                    sum -= from[j * next + (i - reach * 2 - 1) * step]
                }
                if i >= reach {
                    out[j * next + (i - reach) * step] = sum / (reach * 2 + 1) as f32
                }
            }
        }
        out
    };
    let full: Vec<f32> = ink.iter().map(|v| *v as f32 / 255.).collect();
    let shade = spread(&spread(&full, true), false);
    let px = full
        .iter()
        .zip(shade)
        .flat_map(|(ink, shade)| {
            let under = (shade * 1.5).min(1.) * 0.5 * (1. - ink);
            let all = ink + under;
            let c = tone.map(|c| (c as f32 * ink / all.max(1e-4)).round() as u8);
            [c[0], c[1], c[2], (all * 255.).round() as u8]
        })
        .collect();
    Some(Image { w, h, px })
}
/// A mark's words the way they stand on the picture itself, which may be turned on the page.
fn letters(m: &Mark, (w, h): (f32, f32)) -> Option<Image> {
    let up = lettered(&m.words, m.size * w.max(h), m.color())?;
    let back = up.posed(WHOLE, false, (4 - m.turn) % 4);
    Some(if m.flip {
        back.posed(WHOLE, true, 0)
    } else {
        back
    })
}
/// Drawing on a picture.
pub struct Marking {
    at: usize,
    /// The picture that is drawn on, which stays as it is, and the marked one being changed, if any.
    base: PathBuf,
    over: Option<PathBuf>,
    pub marks: Vec<Mark>,
    was: Vec<Mark>,
    past: Vec<Vec<Mark>>,
    pub pick: Option<usize>,
    pub tool: Kind,
    pub pen: Pen,
    /// The open chooser, where in its colours the keys are, and the code being typed there.
    pub choice: Option<Choice>,
    spot: (usize, usize),
    typed: Option<String>,
    /// The mark this chooser has already changed, so all of it is one step to undo.
    chosen: Option<usize>,
    /// The picked mark came from a key and hasn't been touched.
    fresh: bool,
    warned: bool,
    /// The picked mark when a drag began, and which of its ends is held, across and down.
    held: Option<(Mark, Option<[bool; 2]>)>,
    crop: Part,
    pose: Pose,
    /// How large the picture itself is.
    whole: (f32, f32),
    /// The words being typed.
    pub writing: Option<usize>,
    /// Where the pen has been since it was put down.
    trail: Vec<[f32; 2]>,
    /// This press only ended the typing.
    spent: bool,
    /// Words as they were last drawn.
    drawn: std::cell::RefCell<Vec<(Mark, u32, Pixels)>>,
}
/// Whether a mark is as large as its own words make it.
fn lettering(m: &Mark) -> bool {
    m.kind == Kind::Text
}
impl Marking {
    #[cfg(test)]
    pub fn pen_for_test(&self) -> Option<[u8; 3]> {
        self.pen.ink
    }
    fn step(&mut self) {
        self.past.push(self.marks.clone());
        self.warned = false
    }
    /// From the picture itself to what is on show, as shares of it, and back.
    fn seen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [x, y, ..] = self.pose.seen([x, y, 0., 0.]);
        let [l, t, w, h] = self.pose.seen(self.crop);
        [(x - l) / w, (y - t) / h]
    }
    fn source(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [l, t, w, h] = self.pose.seen(self.crop);
        let [x, y, ..] = self.pose.source([l + x * w, t + y * h, 0., 0.]);
        [x, y]
    }
    fn add(&mut self, kind: Kind, a: [f32; 2], b: [f32; 2]) {
        self.step();
        let (a, b) = (self.source(a), self.source(b));
        // A highlight is yellow until another colour is chosen.
        let plain = kind == Kind::Light && self.pen.tone == 0 && self.pen.ink.is_none();
        self.marks.push(Mark {
            kind,
            a,
            b,
            tone: if plain { 1 } else { self.pen.tone },
            ink: self.pen.ink,
            wide: if lined(kind) { self.pen.wide } else { 0. },
            size: WORDS,
            turn: self.pose.turn,
            flip: self.pose.flip,
            ..Default::default()
        });
        self.pick = Some(self.marks.len() - 1)
    }
    /// The look on show in the toolbar: the picked mark's, or the one the next mark will have.
    fn look(&self) -> Pen {
        let picked = self.pick.and_then(|i| self.marks.get(i));
        picked.map_or(self.pen, |m| Pen {
            tone: m.tone,
            ink: m.ink,
            wide: if lined(m.kind) { m.wide } else { self.pen.wide },
        })
    }
    /// Change the picked mark's look, and that of the ones to come. While a chooser is open all of its
    /// changes to a mark are undone together.
    fn restyle(&mut self, how: impl Fn(&mut Pen)) {
        how(&mut self.pen);
        let Some(i) = self.pick.filter(|i| *i < self.marks.len()) else {
            return;
        };
        let mut look = self.look();
        how(&mut look);
        if look == self.look() {
            return;
        }
        if self.choice.is_none() || self.chosen != Some(i) {
            self.step();
            self.chosen = Some(i)
        }
        self.fresh = false;
        let m = &mut self.marks[i];
        (m.tone, m.ink) = (look.tone, look.ink);
        if lined(m.kind) {
            m.wide = look.wide
        }
    }
    fn paint(&mut self, c: [u8; 3]) {
        let tone = marks::nearest(c);
        let ink = (TONES[tone as usize] != c).then_some(c);
        self.restyle(|p| (p.tone, p.ink) = (tone, ink))
    }
    fn choose(&mut self, what: Option<Choice>) {
        self.choice = what;
        self.chosen = None;
        self.typed = None;
        self.spot = place(self.look().color())
    }
    /// The next of the widths there are, up or down from this one.
    fn widen(&mut self, up: bool) {
        let now = self.look().wide();
        let next = if up {
            WIDTHS.iter().find(|w| **w > now + 0.01)
        } else {
            WIDTHS.iter().rev().find(|w| **w < now - 0.01)
        };
        if let Some(w) = next {
            self.restyle(|p| p.wide = *w)
        }
    }
    /// Keys while a chooser is open. Anything that isn't about it closes it and goes on its way.
    fn choice_key(&mut self, e: &KeyEvent, pasted: impl FnOnce() -> String) -> bool {
        let Some(what) = self.choice else {
            return false;
        };
        if e.is_command('v') && what == Choice::Ink {
            if let Some(c) = coded(&pasted()) {
                self.paint(c);
                self.spot = place(c);
                self.typed = None
            }
            return true;
        }
        if e.mods.cmd || matches!(e.key, Key::Command(_)) {
            return false;
        }
        let key = letter(e);
        if let Some(t) = &mut self.typed {
            match &e.key {
                Key::Escape => self.typed = None,
                Key::Backspace => {
                    if t.pop().is_none() {
                        self.typed = None
                    }
                }
                Key::Enter => {
                    if let Some(c) = coded(t) {
                        self.paint(c)
                    }
                    self.choose(None)
                }
                _ if t.len() < 6 && key.len() == 1 && key.as_bytes()[0].is_ascii_hexdigit() => {
                    t.push_str(&key.to_uppercase());
                    if t.len() == 6
                        && let Some(c) = coded(t)
                    {
                        self.paint(c);
                        self.spot = place(c)
                    }
                }
                _ => {}
            }
            return true;
        }
        let step = arrows(e);
        match (&e.key, what) {
            (Key::Escape | Key::Enter, _) => self.choose(None),
            (_, Choice::Ink) if key == "c" => self.choose(None),
            (_, Choice::Width) if key == "w" => self.choose(None),
            (_, Choice::Ink) if key == "#" => self.typed = Some(String::new()),
            (_, _) if matches!(key, "1" | "2" | "3" | "4" | "5") => {
                let n = key.parse::<usize>().unwrap_or(1) - 1;
                match what {
                    Choice::Ink => {
                        self.paint(TONES[n]);
                        self.spot = place(TONES[n])
                    }
                    Choice::Width => self.restyle(|p| p.wide = WIDTHS[n]),
                }
            }
            (_, Choice::Width) if step.is_some() => {
                let [x, y] = step.unwrap_or_default();
                self.widen(x > 0. || y < 0.)
            }
            (_, Choice::Ink) if step.is_some() => {
                let [x, y] = step.unwrap_or_default();
                let to = |v: usize, by: f32, n: usize| {
                    (v as isize + by as isize).clamp(0, n as isize - 1) as usize
                };
                self.spot = (to(self.spot.0, x, ACROSS), to(self.spot.1, y, DOWN));
                self.paint(shade(self.spot.0, self.spot.1))
            }
            _ => {
                if KEYS.contains(&key) || matches!(key, "x" | "d" | "i" | "e") {
                    self.choose(None)
                }
                return false;
            }
        }
        true
    }
    /// Make a mark as large as its words are, from its own top left corner.
    fn fit(&mut self, i: usize) {
        let whole = self.whole;
        let Some(m) = self.marks.get_mut(i).filter(|m| lettering(m)) else {
            return;
        };
        let pose = Pose {
            turn: m.turn,
            flip: m.flip,
            ..Default::default()
        };
        let [l, t, r, b] = m.bounds();
        let [l, t, ..] = pose.seen([l, t, r - l, b - t]);
        let (pw, ph) = pose.size(whole);
        let (w, h) = extent(&m.words, m.size * pw.max(ph));
        let [x, y, w, h] = pose.source([l, t, w / pw, h / ph]);
        (m.a, m.b) = ([x, y], [x + w, y + h])
    }
    /// The places a mark can be taken hold of, and the ends each of them moves.
    fn grips(&self, m: &Mark) -> Vec<([f32; 2], [bool; 2])> {
        let (a, b) = (self.seen(m.a), self.seen(m.b));
        let at = |e: [bool; 2]| {
            [
                if e[0] { b[0] } else { a[0] },
                if e[1] { b[1] } else { a[1] },
            ]
        };
        let ends: &[[bool; 2]] = match m.kind {
            Kind::Arrow => &[[false, false], [true, true]],
            _ => &[[false, false], [true, false], [false, true], [true, true]],
        };
        ends.iter().map(|e| (at(*e), *e)).collect()
    }
    /// Move the held ends of a mark by shares of what is on show. Words keep their shape.
    fn pull(&mut self, i: usize, was: &Mark, ends: [bool; 2], by: [f32; 2]) {
        let (mut a, mut b) = (self.seen(was.a), self.seen(was.b));
        if lettering(was) {
            let hold = [0, 1].map(|k| if ends[k] { b[k] } else { a[k] });
            let stay = [0, 1].map(|k| if ends[k] { a[k] } else { b[k] });
            let way = [hold[0] - stay[0], hold[1] - stay[1]];
            let all = (way[0] * way[0] + way[1] * way[1]).max(1e-6);
            let k = 1. + (by[0] * way[0] + by[1] * way[1]) / all;
            let mut m = was.clone();
            m.size = (was.size * k).clamp(0.008, 0.3);
            self.marks[i] = m;
            self.fit(i);
            // The corner across from the held one stays put.
            let m = &self.marks[i];
            let (a, b) = (self.seen(m.a), self.seen(m.b));
            let to = [0, 1].map(|k| {
                let (lo, hi) = (a[k].min(b[k]), a[k].max(b[k]));
                stay[k] - if way[k] > 0. { lo } else { hi }
            });
            let shift = |p: [f32; 2]| self.source([p[0] + to[0], p[1] + to[1]]);
            let (a, b) = (shift(a), shift(b));
            (self.marks[i].a, self.marks[i].b) = (a, b);
            return;
        }
        for k in 0..2 {
            let end = if ends[k] { &mut b[k] } else { &mut a[k] };
            *end = (*end + by[k]).clamp(0., 1.)
        }
        self.marks[i] = Mark {
            a: self.source(a),
            b: self.source(b),
            ..was.clone()
        }
    }
    /// Move or stretch the picked mark by shares of what is on show.
    fn nudge(&mut self, by: [f32; 2], stretch: bool) {
        let Some((i, m)) = self
            .pick
            .and_then(|i| Some((i, self.marks.get(i)?.clone())))
        else {
            return;
        };
        self.fresh = false;
        if stretch && lettering(&m) {
            self.marks[i].size = (m.size * (1. + (by[0] + by[1]) * 4.)).clamp(0.008, 0.3);
            return self.fit(i);
        }
        let hold = |v: f32| v.clamp(0., 1.);
        let (a, b) = (self.seen(m.a), self.seen(m.b));
        let to = |p: [f32; 2]| [hold(p[0] + by[0]), hold(p[1] + by[1])];
        let (a, b) = if stretch {
            (a, to(b))
        } else {
            // The whole of it stops at an edge.
            let (na, nb) = (to(a), to(b));
            let kept = |k: usize| (na[k] - a[k]).abs().min((nb[k] - b[k]).abs()) * by[k].signum();
            let by = [kept(0), kept(1)];
            ([a[0] + by[0], a[1] + by[1]], [b[0] + by[0], b[1] + by[1]])
        };
        let m = Mark {
            a: self.source(a),
            b: self.source(b),
            ..m
        };
        self.marks[i] = m
    }
}
fn letter(e: &KeyEvent) -> &str {
    match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl => t,
        _ => "",
    }
}
fn arrows(e: &KeyEvent) -> Option<[f32; 2]> {
    Some(match e.key {
        Key::Left => [-1., 0.],
        Key::Right => [1., 0.],
        Key::Up => [0., -1.],
        Key::Down => [0., 1.],
        _ => return None,
    })
}
/// Left, right, up or down, by the arrows or Vim's letters.
fn way(e: &KeyEvent) -> Option<[f32; 2]> {
    arrows(e).or(match letter(e) {
        "h" | "H" => Some([-1., 0.]),
        "l" | "L" => Some([1., 0.]),
        "k" | "K" => Some([0., -1.]),
        "j" | "J" => Some([0., 1.]),
        _ => None,
    })
}
impl State {
    /// Do slow work off the main thread, then finish on it.
    pub fn aside<T: Send + 'static>(
        &mut self,
        tx: &mut Tx,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) {
        match self.handle.clone() {
            Some(handle) => {
                std::thread::spawn(move || {
                    let out = work();
                    handle.update(move |s, tx| done(s, out, tx))
                });
            }
            None => {
                let out = work();
                done(self, out, tx)
            }
        }
    }
    /// A picture of the open note: its file, the copy on screen, and how it is shown.
    fn shown_as(&self, at: usize) -> Option<(PathBuf, Option<Pixels>, Part, Pose)> {
        let e = self.embed_at(at)?;
        let folder = self.current.as_ref()?.folder.clone();
        let path = self.found.get(&(folder, e.file))?.clone();
        let px = self.pics.ready(&path);
        Some((path, px, e.crop.unwrap_or(WHOLE), e.pose))
    }
    /// Copy a picture with its crop, its turn and its marks.
    pub fn copy_picture(&mut self, at: usize, tx: &mut Tx) {
        let Some((path, px, crop, pose)) = self.shown_as(at) else {
            return;
        };
        self.aside(
            tx,
            move || {
                let i = read(&path, px)?.posed(crop, pose.flip, pose.turn);
                rune::ClipboardImage::from_png(png(&i)?)
            },
            |s, image, tx| match image {
                Some(image) => {
                    tx.copy_rich(rune::ClipboardContent::default().with_image(image));
                    s.notify("Picture copied", tx)
                }
                None => s.notify("That picture couldn’t be copied", tx),
            },
        )
    }
    /// Ask where to, then save a picture as it is shown.
    pub fn save_picture(&mut self, at: usize, tx: &mut Tx) {
        let Some((path, px, crop, pose)) = self.shown_as(at) else {
            return;
        };
        if self.demo {
            return;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let options = rune::FileDialogOptions {
            file_name: Some(format!("{stem}.png")),
            ..rune::FileDialogOptions::default().filter("PNG picture", &["png"])
        };
        tx.save_file(options, move |s: &mut State, res, tx| match res {
            Ok(Some(to)) => s.export_picture(path, px, (crop, pose), to, tx),
            Ok(None) => {}
            Err(e) => s.error = e.to_string(),
        })
    }
    pub fn export_picture(
        &mut self,
        path: PathBuf,
        px: Option<Pixels>,
        (crop, pose): (Part, Pose),
        to: PathBuf,
        tx: &mut Tx,
    ) {
        self.aside(
            tx,
            move || {
                let i = read(&path, px)
                    .ok_or_else(|| std::io::Error::other("That picture can’t be read"))?
                    .posed(crop, pose.flip, pose.turn);
                let data = png(&i).ok_or_else(|| std::io::Error::other("It is too large"))?;
                vault::keep_picture(&to, &data, true)?;
                Ok(to)
            },
            |s, done: std::io::Result<PathBuf>, tx| match done {
                Ok(to) => {
                    let name = to.file_name().unwrap_or_default().to_string_lossy();
                    s.notify(format!("Saved {name}"), tx)
                }
                Err(e) => s.error = e.to_string(),
            },
        )
    }
    /// Show a picture across the window.
    pub fn enlarge(&mut self, at: usize) {
        if self.embed_at(at).is_none() {
            return;
        }
        self.panel.clear();
        self.raw = None;
        self.cropping = None;
        self.viewing = Some(at);
        if !self.demo {
            // Sharper copies of this one and its neighbours.
            let all = self.gallery();
            let i = all.iter().position(|x| *x == at).unwrap_or(0);
            for near in all.iter().skip(i.saturating_sub(1)).take(3) {
                if let Some((path, ..)) = self.shown_as(*near) {
                    self.pics.want(&path, true, self.wake.as_ref())
                }
            }
        }
    }
    /// The picture under the cursor, or the first one after it, or the first there is.
    pub fn enlarge_near(&mut self, tx: &mut Tx) {
        let all = self.gallery();
        let caret = self.edit.focus;
        let at = self
            .meant()
            .or_else(|| all.iter().copied().find(|x| *x >= caret))
            .or(all.first().copied());
        match at {
            Some(at) => self.enlarge(at),
            None => self.notify("There is no picture in this note", tx),
        }
    }
    fn leave_view(&mut self) {
        self.cropping = None;
        if let Some(at) = self.viewing.take()
            && !self.reading
        {
            self.edit.set_caret(at.min(self.edit.text.len()))
        }
    }
    /// Keys while a picture is large.
    pub fn view_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(at) = self.viewing else { return false };
        if e.is_command('c') || e.is_command('s') || e.is_command('y') {
            if e.is_command('c') {
                self.copy_picture(at, tx)
            } else if e.is_command('s') {
                self.save_picture(at, tx)
            } else {
                self.leave_view()
            }
            return true;
        }
        if e.mods.cmd || matches!(e.key, Key::Command(_)) {
            // Zooming the app leaves it up. Anything else is about the note again.
            if !matches!(e.key, Key::Command('=' | '+' | '-' | '_' | ')'))
                && !(e.is_command('0') && e.mods.shift)
            {
                self.leave_view()
            }
            return false;
        }
        tx.instant();
        if let Some([x, y]) = way(e) {
            self.view_step(x + y);
            return true;
        }
        match (&e.key, letter(e)) {
            (Key::Escape | Key::Enter, _) | (_, " " | "q") => self.leave_view(),
            (_, "n") => self.view_step(1.),
            (_, "p") => self.view_step(-1.),
            (_, "s") => self.save_picture(at, tx),
            (_, "d") => {
                self.picture_do("D", at, tx);
            }
            (_, key @ ("r" | "f" | "m" | "y" | "c" | "b" | "t" | "D")) => {
                if key == "t" {
                    self.leave_view()
                }
                self.picture_do(key, at, tx);
            }
            _ => {}
        }
        true
    }
    pub fn view_step(&mut self, by: f32) {
        let all = self.gallery();
        let Some(i) = all.iter().position(|x| Some(*x) == self.viewing) else {
            return;
        };
        let to = i as isize + by as isize;
        if let Some(at) = all.get(to.rem_euclid(all.len() as isize) as usize) {
            self.enlarge(*at)
        }
    }
    /// Draw on a picture.
    pub fn begin_marks(&mut self, at: usize) {
        let Some((path, _, crop, pose)) = self.shown_as(at) else {
            return;
        };
        let (base, over, marks) = match recall(&path) {
            Some((base, marks)) => (base, Some(path), marks),
            None => (path, None, vec![]),
        };
        if !self.demo {
            self.pics.want(&base, true, self.wake.as_ref())
        }
        let whole = self.pics.ready(&base).map_or((3., 2.), |px| {
            let (w, h) = px.size();
            (w as f32, h as f32)
        });
        self.enlarge(at);
        self.marking = Some(Marking {
            at,
            base,
            over,
            was: marks.clone(),
            marks,
            past: vec![],
            pick: None,
            tool: Kind::Arrow,
            pen: self.pen,
            choice: None,
            spot: (0, 0),
            typed: None,
            chosen: None,
            fresh: false,
            warned: false,
            held: None,
            crop,
            pose,
            whole,
            writing: None,
            trail: vec![],
            spent: false,
            drawn: Default::default(),
        })
    }
    /// Type into a mark, or again into one that has words.
    fn begin_words(&mut self, i: usize, tx: &mut Tx) {
        let Some(m) = &mut self.marking else { return };
        m.pick = Some(i);
        m.fresh = false;
        m.writing = Some(i);
        self.prompt = TextEdit::new(&m.marks[i].words);
        self.prompt.set_caret(self.prompt.text.len());
        tx.focus_when_shown("mark-words", false)
    }
    fn words_changed(&mut self) {
        let Some(m) = &mut self.marking else { return };
        if let Some(i) = m.writing.filter(|i| *i < m.marks.len()) {
            m.marks[i].words = self.prompt.text.clone();
            m.fit(i);
            // Words that would run past the side start further to the left, while there is room.
            let (a, b) = (m.seen(m.marks[i].a), m.seen(m.marks[i].b));
            let over = a[0].max(b[0]) - 1.;
            let by = over.min(a[0].min(b[0]).max(0.));
            if by > 0. {
                let to = |p: [f32; 2]| m.source([p[0] - by, p[1]]);
                (m.marks[i].a, m.marks[i].b) = (to(a), to(b))
            }
        }
    }
    /// Done typing. A mark without a word goes again.
    fn end_words(&mut self, tx: &mut Tx) {
        let Some(m) = &mut self.marking else { return };
        if let Some(i) = m.writing.take()
            && m.marks.get(i).is_some_and(|m| m.words.trim().is_empty())
        {
            m.marks.remove(i);
            m.pick = None;
            m.past.pop();
        }
        // The field goes with the words. Letting go of it here would hand this key to the page as well.
        tx.instant()
    }
    fn words_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        tx.instant();
        match e.key {
            Key::Enter if e.mods.shift => {
                self.prompt.insert("\n");
                self.words_changed()
            }
            Key::Enter | Key::Escape | Key::Tab => self.end_words(tx),
            _ => return false,
        }
        true
    }
    /// Keep what was drawn as a picture beside the original, and show that one in the note.
    pub fn end_marks(&mut self, keep: bool, tx: &mut Tx) {
        let Some(m) = self.marking.take() else { return };
        self.pen = m.pen;
        if !keep || m.marks == m.was {
            return;
        }
        if self.demo {
            // A sample has no files, so the new picture is only kept in memory.
            let Some((w, h, px)) = self.pics.ready(&m.base).and_then(|px| px.to_rgba()) else {
                return self.leave_view();
            };
            let (at, file) = (m.at, self.embed_at(m.at).map(|e| e.file));
            let note = self.current.as_ref().map(|n| n.id.clone());
            let mut i = Image {
                w: w as usize,
                h: h as usize,
                px,
            };
            i.draw(&m.marks, letters);
            let path = m.base.with_extension("marked.png");
            self.pics.put(&path, false, Pixels::from_rgba(w, h, i.px));
            self.leave_view();
            return self.show_marked(note, at, file, path, tx);
        }
        self.leave_view();
        self.notify("Saving the picture…", tx);
        let px = self.pics.ready(&m.base);
        let file = self.embed_at(m.at).map(|e| e.file);
        let note = self.current.as_ref().map(|n| n.id.clone());
        let root = self.settings.root.clone();
        let (at, marks) = (m.at, m.marks);
        self.aside(
            tx,
            move || {
                // With nothing left on it, the original goes back.
                if marks.is_empty() {
                    return Ok(m.base);
                }
                let sorry = |why: &str| std::io::Error::other(why.to_owned());
                let mut i = read(&m.base, px).ok_or_else(|| sorry("That picture can’t be read"))?;
                i.draw(&marks, letters);
                let data = png(&i).ok_or_else(|| sorry("That picture is too large"))?;
                let name = m.base.file_name().unwrap_or_default().to_string_lossy();
                let data = marks::inscribe(&data, &remember(&name, &marks));
                vault::keep_marked(&root, &m.base, m.over.as_deref(), &data)
            },
            move |s, done: std::io::Result<PathBuf>, tx| match done {
                Ok(path) => s.show_marked(note, at, file, path, tx),
                Err(e) => s.error = e.to_string(),
            },
        )
    }
    /// Point the note at the picture that was just made.
    fn show_marked(
        &mut self,
        note: Option<String>,
        at: usize,
        file: Option<String>,
        path: PathBuf,
        tx: &mut Tx,
    ) {
        let here = self
            .current
            .as_ref()
            .map(|n| (n.id.clone(), n.folder.clone()));
        let Some((id, folder)) = here else { return };
        // The note may have been changed or left while the picture was being saved.
        let at = [at]
            .into_iter()
            .chain(self.gallery())
            .find(|at| self.embed_at(*at).map(|e| e.file) == file);
        let Some(at) = at.filter(|_| Some(id) == note) else {
            return self.notify("Saved beside the original", tx);
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let Some(e) = self.embed_at(at) else { return };
        let r = at..at + e.at.end;
        let md = with_file(&self.edit.text[r.clone()], &name);
        if let Ok(root) = self.settings.root.canonicalize()
            && let Ok(rel) = path.strip_prefix(&root)
        {
            self.library
                .pictures
                .insert(name.to_lowercase(), rel.into());
        }
        if let Some(new) = pictures::embeds(&md).next() {
            self.found.insert((folder, new.file), path);
        }
        self.replace_picture(r, &md, tx);
        self.load_images();
        self.notify("Saved. The original is as it was", tx)
    }
    /// Keys while drawing.
    pub fn mark_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(m) = &mut self.marking else {
            return false;
        };
        if m.writing.is_some() {
            return self.words_key(e, tx);
        }
        tx.instant();
        let vim = &mut self.vim;
        if m.choice_key(e, || vim.clipboard()) {
            return true;
        }
        if e.is_command('z') || letter(e) == "u" {
            if let Some(past) = m.past.pop() {
                m.marks = past;
                m.pick = None;
                m.chosen = None
            }
            return true;
        }
        if e.mods.cmd || matches!(e.key, Key::Command(_)) {
            return true;
        }
        if let Some(by) = arrows(e) {
            if m.pick.is_some() {
                if !m.fresh {
                    m.step()
                }
                m.nudge(by.map(|v| v * 0.02), e.mods.shift)
            }
            return true;
        }
        match (&e.key, letter(e)) {
            (Key::Enter, _) => self.end_marks(true, tx),
            (Key::Escape, _) => self.leave_marks(tx),
            (_, key @ ("a" | "r" | "h" | "b")) => {
                m.tool = KINDS[KEYS.iter().position(|k| *k == key).unwrap_or(0)];
                // Each new one a little further down, so they don't hide one another.
                let off = (m.marks.len() % 5) as f32 * 0.05;
                m.add(m.tool, [0.36, 0.3 + off], [0.62, 0.5 + off]);
                m.fresh = true
            }
            (_, "t") => {
                m.tool = Kind::Text;
                let off = (m.marks.len() % 5) as f32 * 0.08;
                m.add(m.tool, [0.4, 0.3 + off], [0.4, 0.3 + off]);
                let i = m.marks.len() - 1;
                m.fit(i);
                self.begin_words(i, tx)
            }
            // The pen waits for the pointer.
            (_, "p") => {
                m.tool = Kind::Pen;
                m.pick = None
            }
            (_, "i" | "e") => {
                if let Some(i) = m.pick.filter(|i| lettering(&m.marks[*i])) {
                    m.step();
                    self.begin_words(i, tx)
                }
            }
            (Key::Tab, _) | (_, "n") => {
                let n = m.marks.len();
                if n > 0 {
                    let by = if e.mods.shift { n - 1 } else { 1 };
                    m.pick = Some(m.pick.map_or(0, |i| (i + by) % n))
                }
            }
            (_, "c") => m.choose(Some(Choice::Ink)),
            (_, "w") => m.choose(Some(Choice::Width)),
            (_, key @ ("[" | "]")) => m.widen(key == "]"),
            (Key::Backspace | Key::Delete, _) | (_, "x" | "d") => {
                if let Some(i) = m.pick.take() {
                    m.step();
                    m.marks.remove(i);
                }
            }
            _ => {}
        }
        true
    }
    /// One step out: of the picked mark, then of the picture, which asks for a second press when
    /// something would be lost.
    fn leave_marks(&mut self, tx: &mut Tx) {
        let Some(m) = &mut self.marking else { return };
        if m.writing.is_some() {
            return self.end_words(tx);
        }
        if m.choice.is_some() {
            return m.choose(None);
        }
        if m.pick.take().is_some() {
            return;
        }
        if m.marks != m.was && !m.warned {
            m.warned = true;
            return self.notify("esc again to leave without saving", tx);
        }
        self.end_marks(false, tx)
    }
    /// A drag over the picture: it moves the mark it began on, or draws a new one.
    fn mark_drag(&mut self, d: &rune::Drag, (w, h): (f32, f32), tx: &mut Tx) {
        tx.instant();
        let at = |x: f32, y: f32| [(x / w).clamp(0., 1.), (y / h).clamp(0., 1.)];
        let from = [d.start_x, d.start_y];
        if d.phase == rune::Phase::Down
            && self.marking.as_ref().is_some_and(|m| m.writing.is_some())
        {
            // The press puts the words down. With none typed yet, it is about where they go.
            let empty = self.prompt.text.trim().is_empty();
            self.end_words(tx);
            if let Some(m) = &mut self.marking {
                m.spent = !empty
            }
        }
        let Some(m) = &mut self.marking else { return };
        if d.phase == rune::Phase::Down && m.choice.is_some() {
            // This press only closes the chooser.
            m.choose(None);
            m.spent = true
        }
        if m.spent {
            m.spent = d.phase != rune::Phase::Up;
            return;
        }
        let tap = d.dx.hypot(d.dy) < 5.;
        // Half of a mark's line as it is on screen, and a little air.
        let [_, _, cw, ch] = m.pose.seen(m.crop);
        let usual = marks::line(w / cw, h / ch);
        let slack = move |m: &Mark| usual * m.wide() * 0.5 + 4.;
        match d.phase {
            rune::Phase::Down => {
                let p = at(from[0], from[1]);
                let near = |mark: &Mark| {
                    let (a, b) = (m.seen(mark.a), m.seen(mark.b));
                    let e = slack(mark).max(10.);
                    let e = [e / w, e / h];
                    (0..2).all(|k| p[k] > a[k].min(b[k]) - e[k] && p[k] < a[k].max(b[k]) + e[k])
                };
                let picked = m.pick.filter(|i| *i < m.marks.len());
                let grip = picked.and_then(|i| {
                    let far = |g: &[f32; 2]| ((g[0] - p[0]) * w).hypot((g[1] - p[1]) * h);
                    let all = m.grips(&m.marks[i]).into_iter().filter(|g| far(&g.0) < 14.);
                    all.min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))
                });
                // The picked one first, then whatever is on top. A pen writes over anything else.
                let hit = picked
                    .filter(|i| grip.is_some() || near(&m.marks[*i]))
                    .or_else(|| match m.tool {
                        Kind::Pen => None,
                        _ => m.marks.iter().rposition(near),
                    });
                m.held = hit.map(|i| (m.marks[i].clone(), grip.map(|g| g.1)));
                if m.held.is_none() && m.fresh {
                    // The one a key put there was only waiting for this.
                    m.pick.take().map(|i| m.marks.remove(i));
                }
                m.trail.clear();
                match m.tool {
                    _ if hit.is_some() => {
                        m.pick = hit;
                        m.step()
                    }
                    Kind::Text => m.pick = None,
                    Kind::Pen => {
                        m.add(Kind::Pen, p, p);
                        m.trail.push(m.source(p));
                        let i = m.marks.len() - 1;
                        m.marks[i].trace(&m.trail);
                        m.pick = None
                    }
                    kind => m.add(kind, p, p),
                }
                m.fresh = false
            }
            _ if d.cancelled => {
                if m.held.is_some() || m.tool != Kind::Text {
                    m.marks = m.past.pop().unwrap_or_default()
                }
                m.pick = None
            }
            phase => {
                let up = phase == rune::Phase::Up;
                if let Some((was, grip)) = m.held.clone() {
                    let Some(i) = m.pick.filter(|i| *i < m.marks.len()) else {
                        return;
                    };
                    m.marks[i] = was.clone();
                    let by = [d.dx / w, d.dy / h];
                    match grip {
                        Some(ends) => m.pull(i, &was, ends, by),
                        None => m.nudge(by, false),
                    }
                    if up && tap {
                        // A press only picks, or with the text tool opens words to type in again.
                        m.marks[i] = was;
                        if m.tool == Kind::Text && lettering(&m.marks[i]) {
                            return self.begin_words(i, tx);
                        }
                        m.past.pop();
                    }
                    return;
                }
                let to = at(from[0] + d.dx, from[1] + d.dy);
                match m.tool {
                    Kind::Text if up => {
                        // The pointer is at the middle of the first line.
                        let long = m.whole.0.max(m.whole.1);
                        let (_, tall) = m.pose.size(m.whole);
                        let [.., ch] = m.pose.seen(m.crop);
                        let half = WORDS * long * (LEAD * 0.5 + EDGE) / tall / ch;
                        let p = [to[0], (to[1] - half).max(0.)];
                        m.add(Kind::Text, p, p);
                        let i = m.marks.len() - 1;
                        m.fit(i);
                        self.begin_words(i, tx)
                    }
                    Kind::Text => {}
                    Kind::Pen => {
                        let last = m.trail.last().map(|p| m.seen(*p)).unwrap_or(to);
                        if ((to[0] - last[0]) * w).hypot((to[1] - last[1]) * h) > 1.5 {
                            m.trail.push(m.source(to));
                            if let Some(mark) = m.marks.last_mut() {
                                mark.trace(&m.trail)
                            }
                        }
                        if up && tap {
                            // A press picks the stroke under it. On nothing, it leaves a dot.
                            let new = m.marks.pop();
                            let p = at(from[0], from[1]);
                            let on = |mark: &Mark| {
                                let far = |q: [f32; 2]| {
                                    let q = m.seen(q);
                                    ((q[0] - p[0]) * w).hypot((q[1] - p[1]) * h)
                                };
                                mark.kind == Kind::Pen
                                    && mark.track().any(|q| far(q) < slack(mark).max(9.))
                            };
                            m.pick = m.marks.iter().rposition(on);
                            match m.pick {
                                Some(_) => {
                                    m.past.pop();
                                }
                                None => m.marks.extend(new),
                            }
                        }
                    }
                    _ => {
                        let Some(i) = m.pick.filter(|i| *i < m.marks.len()) else {
                            return;
                        };
                        m.marks[i].b = m.source(to);
                        if up && tap {
                            m.past.pop();
                            m.marks.remove(i);
                            m.pick = None
                        }
                    }
                }
            }
        }
    }
}
impl Marking {
    /// A mark's words as they are seen now, on a picture whose longer side is this long on screen.
    fn lettered(&self, m: &Mark, long: f32) -> Option<Pixels> {
        let long = (long * 2.).round();
        let mut drawn = self.drawn.borrow_mut();
        let like = |x: &Mark| {
            (&x.words, x.color(), x.size, x.turn, x.flip)
                == (&m.words, m.color(), m.size, m.turn, m.flip)
        };
        if let Some(i) = drawn.iter().position(|x| x.1 == long as u32 && like(&x.0)) {
            return Some(drawn[i].2.clone());
        }
        let i = letters(m, (long, 1.))?.posed(WHOLE, self.pose.flip, self.pose.turn);
        let px = Pixels::from_rgba(i.w as u32, i.h as u32, i.px);
        if drawn.len() >= 24 {
            drawn.remove(0);
        }
        drawn.push((m.clone(), long as u32, px.clone()));
        Some(px)
    }
}
fn tint(c: [u8; 3]) -> Color {
    hex(&format!("#{}", written(c))).unwrap()
}
/// A mark as the page draws it. The one that is saved is drawn the same way into the picture.
fn mark(m: &Marking, i: usize, px: &Pixels, (w, h): (f32, f32)) -> El {
    let this = &m.marks[i];
    let tone = tint(this.color());
    let point = |p: [f32; 2]| {
        let [x, y] = m.seen(p);
        [x * w, y * h]
    };
    let (a, b) = (point(this.a), point(this.b));
    let [l, t] = [a[0].min(b[0]), a[1].min(b[1])];
    let (bw, bh) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
    // As thick as it will be on the whole picture.
    let [_, _, cw, ch] = m.pose.seen(m.crop);
    let usual = marks::line(w / cw, h / ch);
    let thick = usual * this.wide();
    let part = el().absolute(l, t).size(bw.max(1.), bh.max(1.)).inert();
    match this.kind {
        Kind::Frame => el()
            .absolute(l - thick * 0.5, t - thick * 0.5)
            .size(bw + thick, bh + thick)
            .inert()
            .border(thick, tone),
        Kind::Light => part.fill(tone.alpha(marks::COVER)),
        Kind::Blur => {
            let few =
                px.with_rgba(|w, h, px| marks::cells(px, (w as usize, h as usize), this.bounds()));
            match few {
                Some((nx, ny, few)) => {
                    let few = Image {
                        w: nx,
                        h: ny,
                        px: few,
                    };
                    let few = few.posed(WHOLE, m.pose.flip, m.pose.turn);
                    let px = Pixels::from_rgba(few.w as u32, few.h as u32, few.px);
                    part.pixels_fit(&px, rune::SurfaceFit::Fill)
                }
                None => part.fill(tone.alpha(0.5)),
            }
        }
        Kind::Pen => {
            let p: Vec<_> = this.track().map(point).collect();
            let mut p = marks::smooth(&p);
            if let [only] = p[..] {
                p.push([only[0] + 0.1, only[1]])
            }
            el().absolute(0., 0.)
                .size(w, h)
                .inert()
                .shape(Shape::new().stroke(p, thick * marks::PEN, tone))
        }
        Kind::Text => match m.lettered(this, (w / cw).max(h / ch)) {
            Some(px) => part.pixels_fit(&px, rune::SurfaceFit::Fill),
            None => part,
        },
        Kind::Arrow => {
            let (end, head) = marks::arrow(a, b, thick, usual);
            el().absolute(0., 0.).size(w, h).inert().shape(
                Shape::new()
                    .line(a, end, thick * 1.2, LineCap::Round, tone)
                    .fill(head.to_vec(), tone),
            )
        }
    }
}
/// A sign with its name and its key, over the dark.
fn cell(
    id: String,
    sign: Option<&'static Icon>,
    what: &str,
    keys: &str,
    on: bool,
    named: bool,
) -> El {
    let white = hex("#ffffff").unwrap();
    let sign = sign.map(|i| icon(i, 15.).color(white.alpha(if on { 1. } else { 0.78 })));
    signed(id, sign, what, keys, on, named)
}
/// The same, for a sign that is drawn here.
fn signed(id: String, sign: Option<El>, what: &str, keys: &str, on: bool, named: bool) -> El {
    let white = hex("#ffffff").unwrap();
    let mut c = row()
        .key(id)
        .role("button")
        .label(what.to_owned())
        .h(30.)
        .px(10.)
        .gap(7.)
        .radius(7.)
        .items_center()
        .hover_fill(white.alpha(0.1))
        .press_scale(0.97)
        .motion(tok::motion::SNAPPY);
    if on {
        c = c.fill(white.alpha(0.16))
    }
    if let Some(sign) = sign {
        c = c.child(sign)
    }
    if named {
        c = c.child(label(what, 12.5, 480., white.alpha(0.88)))
    }
    c.child(chord(keys, 11.5, white.alpha(0.5)))
}
/// A line as thick as this width is, on something small.
fn stroke(wide: f32, long: f32, c: Color) -> El {
    let thick = (wide * 2.).clamp(1., 10.);
    el().size(long, thick).radius(thick * 0.5).fill(c)
}
/// The room a chooser takes over its button.
fn over(key: &str, (w, h): (f32, f32), white: Color) -> El {
    el().key(key.to_owned())
        .absolute(46. - w * 0.5, -h - 10.)
        .size(w, h)
        .radius(10.)
        .fill(hex("#16181b").unwrap())
        .border(1., white.alpha(0.12))
        .shadow(8., 28., hex("#000000").unwrap().alpha(0.5))
        .transition(Transition::opacity())
        // A press between the colours isn't one outside.
        .on_press(|_: &mut State| {})
}
/// The colours to choose from.
fn inks(m: &Marking, white: Color) -> El {
    const CELL: f32 = 18.;
    const AIR: f32 = 12.;
    let now = m.look().color();
    let wide = ACROSS as f32 * CELL;
    let mut all = over("inks", (wide + AIR * 2., DOWN as f32 * CELL + 90.), white);
    for (n, c) in TONES.iter().enumerate() {
        let on = *c == now;
        let c = *c;
        all = all.child(
            row()
                .key(format!("tone-{n}"))
                .role("button")
                .label(["Red", "Yellow", "Green", "Blue", "White"][n])
                .absolute(AIR + n as f32 * wide / 5., 8.)
                .size(wide / 5., 28.)
                .gap(6.)
                .center()
                .radius(6.)
                .hover_fill(white.alpha(0.08))
                .on_press(move |s: &mut State| s.mark_ink(c))
                .child(
                    el().size(13., 13.)
                        .radius(6.5)
                        .fill(tint(c))
                        .border(if on { 2. } else { 0. }, white)
                        .scale(if on { 1.25 } else { 1. }),
                )
                .child(chord(&(n + 1).to_string(), 11., white.alpha(0.5))),
        )
    }
    let top = 44.;
    let mut grid = el()
        .absolute(AIR, top)
        .size(wide, DOWN as f32 * CELL)
        .clip_rounded(5.);
    for i in 0..ACROSS * DOWN {
        let (x, y) = (i % ACROSS, i / ACROSS);
        let c = shade(x, y);
        grid = grid.child(
            el().key(format!("ink-{x}-{y}"))
                .absolute(x as f32 * CELL, y as f32 * CELL)
                .size(CELL, CELL)
                .fill(tint(c))
                .on_press(move |s: &mut State| s.mark_ink(c)),
        )
    }
    all = all.child(grid);
    let (x, y) = m.spot;
    if shade(x, y) == now {
        all = all.child(
            el().absolute(AIR + x as f32 * CELL - 1., top + y as f32 * CELL - 1.)
                .size(CELL + 2., CELL + 2.)
                .radius(4.)
                .inert()
                .fill(tint(now))
                .border(2., white),
        )
    }
    let code = m.typed.clone().unwrap_or(written(now));
    let faint = white.alpha(if m.typed.is_some() { 0.95 } else { 0.72 });
    all.child(
        row()
            .key("ink-code")
            .role("button")
            .label("Colour code")
            .absolute(AIR, top + DOWN as f32 * CELL + 8.)
            .size(wide, 30.)
            .px(8.)
            .gap(8.)
            .radius(6.)
            .items_center()
            .hover_fill(white.alpha(0.06))
            .on_press(|s: &mut State| {
                if let Some(m) = &mut s.marking {
                    m.typed = Some(String::new())
                }
            })
            .child(chord("#", 12., white.alpha(0.5)))
            .child(label(code, 12.5, 500., faint))
            .child(
                el().size(1.5, 13.)
                    .fill(white.alpha(if m.typed.is_some() { 0.9 } else { 0. })),
            )
            .child(space())
            .child(chord("←↑↓→", 11., white.alpha(0.4))),
    )
}
/// The lines to choose from.
fn widths(m: &Marking, white: Color) -> El {
    const EACH: f32 = 46.;
    let now = m.look().wide();
    let mut all = over("widths", (EACH * 5. + 12., 62.), white);
    for (n, wide) in WIDTHS.into_iter().enumerate() {
        let on = (wide - now).abs() < 0.01;
        all = all.child(
            col()
                .key(format!("width-{n}"))
                .role("button")
                .label(["Fine", "Usual", "Medium", "Thick", "Heavy"][n])
                .absolute(6. + n as f32 * EACH, 6.)
                .size(EACH, 50.)
                .center()
                .radius(6.)
                .fill(white.alpha(if on { 0.14 } else { 0. }))
                .hover_fill(white.alpha(if on { 0.14 } else { 0.07 }))
                .on_press(move |s: &mut State| {
                    if let Some(m) = &mut s.marking {
                        m.restyle(|p| p.wide = wide)
                    }
                })
                .child(col().h(20.).center().child(stroke(
                    wide,
                    24.,
                    white.alpha(if on { 1. } else { 0.75 }),
                )))
                .child(chord(&(n + 1).to_string(), 11., white.alpha(0.5))),
        )
    }
    all
}
impl State {
    /// A colour picked with the pointer.
    fn mark_ink(&mut self, c: [u8; 3]) {
        if let Some(m) = &mut self.marking {
            m.typed = None;
            m.paint(c);
            m.spot = place(c)
        }
    }
}
/// The field words are typed in. It is clear: the letters over it are drawn as they will be saved, and
/// so is the cursor between them.
fn writer(s: &State, m: &Marking, this: &Mark, (w, h): (f32, f32)) -> El {
    let (a, b) = (m.seen(this.a), m.seen(this.b));
    let (l, t) = (a[0].min(b[0]) * w, a[1].min(b[1]) * h);
    let (bw, bh) = ((a[0] - b[0]).abs() * w, (a[1] - b[1]).abs() * h);
    let [_, _, cw, ch] = m.pose.seen(m.crop);
    let size = this.size * (w / cw).max(h / ch);
    let white = hex("#ffffff").unwrap();
    let field = text_input(
        &s.prompt,
        tok::TextStyle {
            // As heavy as the letters that are saved into the picture.
            weight: 600.,
            ..font(size.max(6.), 600.)
        },
    )
    .key("mark-words")
    .label("Words on the picture")
    .autofocus()
    .color(white.alpha(0.))
    .caret(white.alpha(0.), white.alpha(0.))
    .on_edit(|s: &mut State| &mut s.prompt)
    .on_input_key(workspace::keys)
    .on_input_change(|s: &mut State, tx| {
        s.words_changed();
        tx.instant()
    });
    let before = &s.prompt.text[..s.prompt.text.floor_char_boundary(s.prompt.focus)];
    let line = before.matches('\n').count() as f32;
    let x = size * EDGE + long(before.rsplit('\n').next().unwrap_or(""), size);
    let wide = (size * 0.07).max(1.5);
    el().absolute(l, t)
        .size(bw.max(size), bh.max(size))
        .child(field.w(bw.max(size) + size).h(bh.max(size)))
        .child(
            el().key("words-caret")
                .absolute(x, size * (EDGE + line * LEAD + (LEAD - 1.) * 0.5))
                .size(wide, size)
                .radius(wide * 0.5)
                .fill(white)
                .shadow(0., 3., hex("#000000").unwrap().alpha(0.6)),
        )
}
/// A picture across the window, with what can be done to it along the foot.
pub fn view(s: &State, root: El, w: f32, h: f32) -> El {
    let Some(at) = s.viewing else { return root };
    let Some(e) = s.embed_at(at) else { return root };
    let (white, black) = (hex("#ffffff").unwrap(), hex("#08090a").unwrap());
    let sheet = el()
        .key("viewer")
        .absolute(0., 0.)
        .size(w, h)
        .modal_tx(true, |s: &mut State, tx| {
            if s.marking.is_some() {
                s.leave_marks(tx)
            } else if s.cropping.is_some() {
                s.end_crop(false, tx)
            } else {
                s.leave_view()
            }
        })
        .backdrop_blur(BackdropBlur::new(24.))
        .fill(black.alpha(0.93))
        .transition(Transition::opacity());
    let cut = s.cropping.filter(|c| c.at == at);
    let mut sheet = if cut.is_some() {
        // A press beside the frame isn't the end of it.
        sheet.on_press(|_: &mut State| {})
    } else if s.marking.is_some() {
        sheet.on_press(|s: &mut State| {
            if let Some(m) = &mut s.marking {
                m.choose(None)
            }
        })
    } else {
        sheet.on_press(|s: &mut State| s.leave_view())
    };
    let px = match &s.marking {
        Some(m) => s.pics.ready(&m.base),
        None => match s.look_here(&e.file) {
            Some(Look::Ready(px)) => Some(px),
            _ => None,
        },
    };
    let (pw, ph) = ((w - PAD.0 * 2.).max(80.), (h - PAD.1 - PAD.2).max(80.));
    if let (Some(px), Some(mut c)) = (&px, cut) {
        let (x, y) = pictures::shape(px, None, c.pose);
        let k = (pw / x).min(ph / y).min(3.);
        c.size = (x * k, y * k);
        let left = ((w - x * k) * 0.5, PAD.1 + (ph - y * k) * 0.5);
        sheet = sheet.child(pictures::cropper(c, px).absolute(left.0, left.1))
    } else if let Some(px) = &px {
        let (x, y) = pictures::shape(px, e.crop, e.pose);
        // A small one isn't blown up until it is only squares.
        let k = (pw / x).min(ph / y).min(3.);
        let size = (x * k, y * k);
        let mut pic = el()
            .key(format!("large-{at}"))
            .absolute((w - size.0) * 0.5, PAD.1 + (ph - size.1) * 0.5)
            .size(size.0, size.1)
            .label(e.alt.clone())
            .child(if s.marking.is_some() {
                show(px, e.crop, e.pose, size)
            } else if s.edge_of(&e) {
                pictures::ringed(
                    show(px, e.crop, s.pose_of(&e), size),
                    size,
                    white.alpha(0.4),
                )
            } else {
                show(px, e.crop, s.pose_of(&e), size)
            });
        if let Some(m) = &s.marking {
            let mut over = el().absolute(0., 0.).size(size.0, size.1).clip_rounded(6.);
            let blurs = |b: bool| move |i: &usize| (m.marks[*i].kind == Kind::Blur) == b;
            let all = 0..m.marks.len();
            for i in all
                .clone()
                .filter(blurs(true))
                .chain(all.filter(blurs(false)))
            {
                over = over.child(mark(m, i, px, size))
            }
            pic = pic.child(over);
            if let Some(i) = m.writing.filter(|i| *i < m.marks.len()) {
                pic = pic.child(writer(s, m, &m.marks[i], size))
            } else if let Some(this) = m.pick.and_then(|i| m.marks.get(i)) {
                // Only dots to take hold of it by: a line around it would hide what it is over.
                for (n, (at, _)) in m.grips(this).into_iter().enumerate() {
                    pic = pic.child(
                        el().key(format!("grip-{n}"))
                            .absolute(at[0] * size.0 - 4.5, at[1] * size.1 - 4.5)
                            .size(9., 9.)
                            .radius(4.5)
                            .inert()
                            .fill(white)
                            .shadow(0., 4., black.alpha(0.55)),
                    )
                }
            }
            pic = pic.child(
                el().key("mark-sheet")
                    .absolute(0., 0.)
                    .size(size.0, size.1)
                    .cursor(if m.tool == Kind::Text {
                        rune::Cursor::Text
                    } else {
                        rune::Cursor::Crosshair
                    })
                    .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| s.mark_drag(d, size, tx)),
            )
        } else {
            // A press on the picture isn't one beside it.
            pic = pic.on_press(|_: &mut State| {})
        }
        sheet = sheet.child(pic)
    }
    let all = s.gallery();
    let i = all.iter().position(|x| *x == at).unwrap_or(0);
    let alt = match (&e.cap, &e.alt) {
        (Some(cap), _) => cap,
        (_, alt) if !alt.is_empty() => alt,
        _ => "Picture",
    };
    let mut head = row()
        .absolute(0., 0.)
        .size(w, 44. / s.settings.zoom)
        .pl(s.ends.get().0 + 2.)
        .pr(s.ends.get().1 + 4.)
        .gap(12.)
        .items_center()
        .child(label(alt, 13., 520., white.alpha(0.92)).min_w(0.));
    if all.len() > 1 && s.marking.is_none() {
        head = head.child(code(
            format!("{} of {}", i + 1, all.len()),
            12.5,
            white.alpha(0.55),
        ))
    }
    head = head.child(space());
    let mut foot = row()
        .absolute(0., h - PAD.2)
        .size(w, PAD.2)
        .gap(2.)
        .center();
    if cut.is_some() {
        for (id, what, key, on) in [
            ("crop-done", "Crop", "↵", true),
            ("crop-whole", "Whole", "0", false),
            ("crop-cancel", "Cancel", "esc", false),
        ] {
            foot = foot.child(cell(id.into(), None, what, key, on, true).on_press(
                move |s: &mut State, tx: &mut Tx| match id {
                    "crop-whole" => s.crop_whole(),
                    _ => s.end_crop(id == "crop-done", tx),
                },
            ))
        }
    } else if let Some(m) = &s.marking {
        let named = w > 980.;
        let tools: [(&'static Icon, &str); 6] = [
            (&ARROW, "Arrow"),
            (&FRAME, "Rectangle"),
            (&LIGHT, "Highlight"),
            (&SMEAR, "Blur"),
            (&LETTER, "Text"),
            (&SCRIBBLE, "Pen"),
        ];
        for (n, (sign, what)) in tools.into_iter().enumerate() {
            let on = m.tool == KINDS[n];
            foot = foot.child(
                cell(format!("tool-{n}"), Some(sign), what, KEYS[n], on, named).on_press(
                    move |s: &mut State| {
                        if let Some(m) = &mut s.marking {
                            m.choose(None);
                            m.tool = KINDS[n];
                            m.pick = None
                        }
                    },
                ),
            )
        }
        foot = foot.child(el().size(1., 16.).mx(8.).fill(white.alpha(0.16)));
        let look = m.look();
        for what in [Choice::Ink, Choice::Width] {
            let on = m.choice == Some(what);
            let (id, name, key, sign) = match what {
                Choice::Ink => (
                    "pick-ink",
                    "Colour",
                    "c",
                    el().size(13., 13.)
                        .radius(6.5)
                        .fill(tint(look.color()))
                        .border(1., white.alpha(0.35)),
                ),
                Choice::Width => ("pick-width", "Width", "w", stroke(look.wide(), 14., white)),
            };
            let mut c = signed(id.into(), Some(sign), name, key, on, named).on_press(
                move |s: &mut State| {
                    if let Some(m) = &mut s.marking {
                        m.choose((m.choice != Some(what)).then_some(what))
                    }
                },
            );
            if on {
                c = c.label(format!("Close {}", name.to_lowercase()))
            }
            let mut spot = el().child(c);
            if on {
                spot = spot.child(match what {
                    Choice::Ink => inks(m, white),
                    Choice::Width => widths(m, white),
                })
            }
            foot = foot.child(spot)
        }
        head = head
            .child(
                cell("marks-save".into(), None, "Save", "↵", true, true)
                    .on_press(|s: &mut State, tx: &mut Tx| s.end_marks(true, tx)),
            )
            .child(
                cell("marks-leave".into(), None, "Cancel", "esc", false, true)
                    .on_press(|s: &mut State, tx: &mut Tx| s.end_marks(false, tx)),
            )
    } else {
        let named = w > 860.;
        let all: [(&'static Icon, &str, &'static str); 8] = [
            (&QUOTE, "Caption", "t"),
            (&TURN, "Rotate", "r"),
            (&FLIP, "Flip", "f"),
            (&CROP, "Crop", "c"),
            (&PENCIL, "Mark up", "m"),
            (&DIM, "Dim", "d"),
            (&COPY, "Copy", "y"),
            (&SAVE, "Save", "s"),
        ];
        for (sign, what, key) in all {
            foot = foot.child(
                cell(format!("large-{key}"), Some(sign), what, key, false, named).on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        let e = KeyEvent {
                            key: Key::Text(key.into()),
                            mods: Default::default(),
                        };
                        s.view_key(&e, tx);
                    },
                ),
            )
        }
        head = head.child(
            cell("large-close".into(), None, "Close", "esc", false, true)
                .on_press(|s: &mut State| s.leave_view()),
        )
    }
    if all.len() > 1 && s.marking.is_none() && cut.is_none() {
        for (id, x, by) in [("large-prev", 10., -1.), ("large-next", w - 46., 1.)] {
            let mut sign = icon(&BACK, 16.).color(white.alpha(0.7));
            if by > 0. {
                sign = sign.rotate(std::f32::consts::PI)
            }
            sheet = sheet.child(
                row()
                    .key(id)
                    .role("button")
                    .label(if by > 0. { "Next" } else { "Previous" })
                    .absolute(x, PAD.1 + ph * 0.5 - 24.)
                    .size(36., 48.)
                    .radius(8.)
                    .center()
                    .hover_fill(white.alpha(0.1))
                    .on_press(move |s: &mut State| s.view_step(by))
                    .child(sign),
            )
        }
    }
    root.child(sheet.child(head).child(foot))
}
impl State {
    pub fn demo_update(&mut self) {
        self.update.next = Some(update::Release {
            version: "9.0.0".into(),
            sha256: String::new(),
        });
        self.update.card = true
    }
    /// Sample marks on a sample picture.
    pub fn demo_marks(&mut self) {
        self.begin_marks(self.edit.focus);
        if let Some(m) = &mut self.marking {
            for (kind, tone, a, b) in [
                (Kind::Blur, 0, [0.06, 0.74], [0.3, 0.9]),
                (Kind::Frame, 0, [0.52, 0.12], [0.72, 0.46]),
                (Kind::Arrow, 0, [0.36, 0.66], [0.5, 0.42]),
                (Kind::Text, 4, [0.24, 0.68], [0.24, 0.68]),
                (Kind::Pen, 1, [0.6, 0.6], [0.9, 0.8]),
            ] {
                m.pen.tone = tone;
                m.add(kind, a, b);
                let i = m.marks.len() - 1;
                if kind == Kind::Text {
                    m.marks[i].words = "Wait here".into();
                    m.fit(i)
                } else if kind == Kind::Pen {
                    m.marks[i].ink = Some(shade(9, 3));
                    m.marks[i].wide = WIDTHS[2];
                    m.marks[i].path = (0..=40)
                        .map(|i| {
                            let t = i as f32 / 40.;
                            [t, 0.5 + 0.5 * (t * 14.).sin()]
                        })
                        .collect()
                }
            }
            m.pick = Some(m.marks.len() - 2);
            m.tool = Kind::Arrow;
            m.pen = Pen::default()
        }
    }
    /// The same with a chooser open.
    pub fn demo_choice(&mut self, what: Choice) {
        self.demo_marks();
        if let Some(m) = &mut self.marking {
            m.pick = Some(4);
            m.choose(Some(what))
        }
    }
}
