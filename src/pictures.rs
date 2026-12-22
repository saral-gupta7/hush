//! Pictures: the ones inside notes, decoded off the main thread and kept while they are near, and
//! the user's own banners, which can be moved, zoomed and made shorter.
use super::*;
use regex::Regex;
use std::{
    collections::HashMap,
    ops::Range,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Enough for the widest column on a dense screen, and for a banner across the window.
const PAGE: (u32, u32) = (1400, 900);
const WIDE: (u32, u32) = (2400, 1400);
/// Decoded pictures kept at once, unless the pages on screen hold more.
const KEPT: usize = 24;
/// Bytes of pictures kept from pages that aren't on screen, so going back to one is instant.
const SPARE: usize = 24 << 20;
/// Pictures looked for in one note.
const MANY: usize = 60;
/// Heights a banner can be dragged to.
pub const TALL: std::ops::RangeInclusive<f32> = 110. ..=460.;
pub const CLOSE: f32 = 4.;

static EMBED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"!\[([^\]\n]*)\]\(([^)\n]+)\)|!\[\[([^\]\n|#]+)(?:\|([^\]\n]*))?\]\]").unwrap()
});
pub fn is_picture(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    )
}
/// A picture written into a note: where, what file, its caption, and a width if one was given.
pub struct Embed {
    pub at: Range<usize>,
    pub file: String,
    pub alt: String,
    pub wide: Option<f32>,
}
/// Every picture in a piece of text, in Markdown's form and in Obsidian's.
pub fn embeds(text: &str) -> impl Iterator<Item = Embed> + '_ {
    EMBED.captures_iter(text).filter_map(|c| {
        let at = c.get(0)?.range();
        if let Some(file) = c.get(2) {
            let file = file.as_str().trim();
            // A title can follow the address, and angle brackets can hold it.
            let file = file.split(" \"").next().unwrap_or(file);
            let file = decode(file.trim_matches(['<', '>']));
            if file.contains("://") {
                return None;
            }
            let (alt, wide) = match c[1].rsplit_once('|') {
                Some((alt, n)) if n.parse::<f32>().is_ok() => (alt, n.parse().ok()),
                _ => (&c[1], None),
            };
            return Some(Embed {
                at,
                file,
                alt: alt.into(),
                wide,
            });
        }
        let file = c[3].trim().to_owned();
        is_picture(&file).then(|| Embed {
            at,
            alt: file.clone(),
            // `|320`, `|a caption`, or both.
            wide: c
                .get(4)
                .and_then(|w| w.as_str().rsplit('|').next()?.trim().parse().ok()),
            file,
        })
    })
}
/// A picture's text with another width in it, or with none.
pub fn with_width(md: &str, wide: Option<u32>) -> String {
    let (head, body, tail) = if let Some(rest) = md.strip_prefix("![[") {
        ("![[", rest.trim_end_matches("]]"), "]]")
    } else {
        let end = md.find("](").unwrap_or(md.len());
        ("![", md.get(2..end).unwrap_or(""), &md[end..])
    };
    let name = match body.rsplit_once('|') {
        Some((name, n)) if n.trim().parse::<f32>().is_ok() => name,
        _ => body,
    };
    match wide {
        Some(w) => format!("{head}{name}|{w}{tail}"),
        None => format!("{head}{name}{tail}"),
    }
}
/// The size a picture is drawn at. One with no width of its own is never made larger than it is or
/// taller than most of a page.
pub fn fit((x, y): (f32, f32), wide: Option<f32>, column: f32) -> (f32, f32) {
    let k = match wide {
        Some(w) => w.clamp(SMALL, column.max(SMALL)) / x,
        None => (column / x).min(460. / y).min(1.),
    };
    (x * k, y * k)
}
/// The narrowest a picture can be dragged.
const SMALL: f32 = 60.;
/// A picture being resized by one of its corners.
#[derive(Clone, Copy)]
pub struct Sizing {
    /// Where the picture is in the text.
    pub at: usize,
    /// The size it had when the corner was taken hold of.
    was: (f32, f32),
    pub now: f32,
    left: bool,
    top: bool,
}
impl Sizing {
    /// How far the picture moves so that the corner opposite the held one stays put.
    fn shift(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            if self.left { self.was.0 - x } else { 0. },
            if self.top { self.was.1 - y } else { 0. },
        )
    }
}
/// The width a corner dragged this far gives, keeping the picture's shape.
pub fn pull((x, y): (f32, f32), (dx, dy): (f32, f32), column: f32) -> f32 {
    let along = (dx * x + dy * y) / (x * x + y * y).max(1.);
    (x * (1. + along)).clamp(SMALL, column.max(SMALL))
}
/// A picture with a round handle on each corner, there when it is `on` or under the pointer. Drag one
/// to resize it, double-click one for the usual size. The second value is the height it takes up.
pub fn framed(
    s: &State,
    at: usize,
    (x, y): (f32, f32),
    column: f32,
    pic: El,
    (on, tone, p): (bool, Color, Palette),
) -> (El, f32) {
    const HIT: f32 = 22.;
    const DOT: f32 = 10.;
    let held = s.sizing.filter(|z| z.at == at);
    let (ox, oy) = held.map_or((0., 0.), |z| z.shift((x, y)));
    // A picture held by its top grows upwards, so what is under it waits.
    let tall = held.filter(|z| z.top).map_or(y, |z| z.was.1);
    let mut e = el()
        .key(format!("frame-{at}"))
        .size(x, tall)
        .hover_group()
        .child(pic.absolute(ox, oy));
    if on || held.is_some() {
        e = e.child(el().absolute(ox, oy).size(x, y).border(1.5, tone))
    }
    for (n, (left, top)) in [(true, true), (false, true), (true, false), (false, false)]
        .into_iter()
        .enumerate()
    {
        let dot = el()
            .absolute((HIT - DOT) * 0.5, (HIT - DOT) * 0.5)
            .size(DOT, DOT)
            .radius(DOT * 0.5)
            .fill(p.bg)
            .border(1.5, tone);
        let dot = if on || held.is_some() {
            dot
        } else {
            dot.group_opacity(0., 1.)
        };
        let (cx, cy) = (if left { 0. } else { x }, if top { 0. } else { y });
        e = e.child(
            el().key(format!("corner-{at}-{n}"))
                .absolute(ox + cx - HIT * 0.5, oy + cy - HIT * 0.5)
                .size(HIT, HIT)
                .label("Resize picture")
                .cursor(if left == top {
                    rune::Cursor::ResizeNwse
                } else {
                    rune::Cursor::ResizeNesw
                })
                .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                    if d.phase == rune::Phase::Down {
                        s.sizing = Some(Sizing {
                            at,
                            was: (x, y),
                            now: x,
                            left,
                            top,
                        })
                    }
                    if let Some(z) = &mut s.sizing {
                        let out = |d: f32, back: bool| if back { -d } else { d };
                        z.now = pull(z.was, (out(d.dx, left), out(d.dy, top)), column);
                    }
                    if d.phase == rune::Phase::Up
                        && let Some(z) = s.sizing.take()
                        && (z.now - z.was.0).abs() >= 1.
                    {
                        s.resize_picture(at, Some(z.now), tx)
                    }
                    tx.instant()
                })
                .on_double_press(move |s: &mut State, tx: &mut Tx| {
                    s.sizing = None;
                    s.resize_picture(at, None, tx)
                })
                .child(dot),
        )
    }
    if held.is_some() {
        let tag = label(
            format!("{} \u{d7} {}", x.round(), y.round()),
            11.5,
            500.,
            p.ink,
        );
        e = e.child(
            row()
                .absolute(ox + (x - 84.) * 0.5, oy + y - 32.)
                .size(84., 22.)
                .radius(5.)
                .center()
                .fill(p.bg.alpha(0.9))
                .child(tag),
        )
    }
    (e, tall)
}
/// `%20` and its kin.
fn decode(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3
            }
            None => {
                out.push(b[i]);
                i += 1
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.into())
}

type File = (PathBuf, bool);
type Decoded = Option<(u32, u32, Vec<u8>)>;
enum Slot {
    Wait,
    Ready(Pixels),
    Bad,
}
/// Decoded pictures, and the thread that decodes them.
#[derive(Default)]
pub struct Shelf {
    kept: HashMap<File, (Slot, Option<SystemTime>, u64)>,
    clock: u64,
    /// The clock when the pictures on screen were last asked for.
    round: u64,
    jobs: Option<mpsc::Sender<File>>,
    done: Option<mpsc::Receiver<(File, Decoded)>>,
}
impl Shelf {
    /// Have a picture ready soon. One that changed on disk is read again.
    fn want(&mut self, path: &Path, wide: bool, wake: Option<&rune::Waker>) {
        let key = (path.to_owned(), wide);
        let stamp = path.metadata().and_then(|m| m.modified()).ok();
        self.clock += 1;
        if let Some(slot) = self.kept.get_mut(&key)
            && slot.1 == stamp
        {
            slot.2 = self.clock;
            return;
        }
        if self.jobs.is_none() {
            let (jobs, todo) = mpsc::channel::<File>();
            let (tx, done) = mpsc::channel();
            let wake = wake.cloned();
            std::thread::spawn(move || {
                for key in todo {
                    let (w, h) = if key.1 { WIDE } else { PAGE };
                    let px = crate::editor::image_data(&key.0)
                        .ok()
                        .and_then(|b| rune::raster_rgba_contain(&b, w, h, ImageLimits::new()).ok());
                    if tx.send((key, px)).is_err() {
                        return;
                    }
                    if let Some(wake) = &wake {
                        wake()
                    }
                }
            });
            self.jobs = Some(jobs);
            self.done = Some(done)
        }
        // An older copy stays up until the new one is ready.
        let old = match self.kept.remove(&key) {
            Some((Slot::Ready(px), ..)) => Slot::Ready(px),
            _ => Slot::Wait,
        };
        self.kept.insert(key.clone(), (old, stamp, self.clock));
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(key);
        }
        while self.kept.len() > KEPT {
            let Some(old) = self
                .kept
                .iter()
                // Never one the pages on screen have asked for.
                .filter(|(_, slot)| slot.2 <= self.round)
                .min_by_key(|(_, slot)| slot.2)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.kept.remove(&old);
        }
    }
    /// Let go of pictures nobody has asked for since `load_images` last began, the oldest first, until
    /// the rest of them take no more than `spare` bytes.
    pub fn tidy(&mut self, spare: usize) {
        let mut old: Vec<_> = self
            .kept
            .iter()
            .filter(|(_, slot)| slot.2 <= self.round)
            .map(|(key, slot)| {
                let (w, h) = match &slot.0 {
                    Slot::Ready(px) => px.size(),
                    _ => (0, 0),
                };
                (slot.2, w as usize * h as usize * 4, key.clone())
            })
            .collect();
        old.sort_by_key(|o| std::cmp::Reverse(o.0));
        let mut sum = 0;
        for (_, size, key) in old {
            sum += size;
            if sum > spare {
                self.kept.remove(&key);
            }
        }
    }
    /// Take in what the thread has finished. Returns whether there was any.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Some((key, px)) = self.done.as_ref().and_then(|d| d.try_recv().ok()) {
            if let Some(slot) = self.kept.get_mut(&key) {
                slot.0 = match px {
                    Some((w, h, data)) => Slot::Ready(Pixels::from_rgba(w, h, data)),
                    None => Slot::Bad,
                };
                any = true
            }
        }
        any
    }
    /// Put a finished picture on the shelf, for sample pages.
    pub fn put(&mut self, path: &Path, wide: bool, px: Pixels) {
        self.kept
            .insert((path.to_owned(), wide), (Slot::Ready(px), None, 0));
    }
    fn get(&self, path: &Path, wide: bool) -> Option<&Slot> {
        self.kept.get(&(path.to_owned(), wide)).map(|s| &s.0)
    }
}
/// A picture as the page draws it.
pub enum Look {
    Ready(Pixels),
    /// Still being read.
    Wait,
}
/// How a banner sits in its strip: the point kept in view, how close, and how tall the strip is.
#[derive(serde::Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    /// 0 is the usual height.
    pub height: f32,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.,
            height: 0.,
        }
    }
}
/// A banner being moved: whose it is, how it was, and where the drag began.
pub struct Framing {
    pub key: String,
    was: Option<Frame>,
    from: Frame,
}
/// The settings key of home's banner.
pub const HOME: &str = "home";
impl State {
    /// Find and decode the pictures of every note on screen.
    pub fn load_images(&mut self) {
        if self.demo {
            return;
        }
        self.pics.round = self.pics.clock;
        let mut texts = vec![];
        if let Some(n) = &self.current {
            texts.push((n.folder.clone(), self.edit.text.clone()))
        }
        for pane in self.panes.cols.iter().flatten() {
            if let Some((n, text)) = self.pane_text(&pane.note) {
                texts.push((n.folder.clone(), text.to_owned()))
            }
        }
        for (folder, text) in texts {
            if !text.contains("![") {
                continue;
            }
            for e in embeds(&text).take(MANY) {
                let key = (folder.clone(), e.file);
                if self.found.get(&key).is_none_or(|p| !p.exists()) {
                    match self.find_picture(&key.0, &key.1) {
                        Some(path) => {
                            self.found.insert(key.clone(), path);
                        }
                        None => {
                            self.found.remove(&key);
                            continue;
                        }
                    }
                }
                self.pics.want(&self.found[&key], false, self.wake.as_ref())
            }
        }
        self.load_banners();
        self.pics.tidy(SPARE)
    }
    /// A picture's file: beside the note, from the top of the vault, or anywhere by its name.
    fn find_picture(&self, folder: &str, file: &str) -> Option<PathBuf> {
        let root = self.settings.root.canonicalize().ok()?;
        let named = || {
            let name = file.rsplit('/').next()?.to_lowercase();
            Some(root.join(self.library.pictures.get(&name)?))
        };
        [
            Some(root.join(folder).join(file)),
            Some(root.join(file)),
            Some(root.join("attachments").join(file)),
            named(),
        ]
        .into_iter()
        .flatten()
        .filter_map(|p| p.canonicalize().ok())
        .find(|p| p.starts_with(&root) && p.is_file())
    }
    /// What to draw for a picture in a note, or `None` when it can't be found or read.
    pub fn look(&self, folder: &str, file: &str) -> Option<Look> {
        let path = self.found.get(&(folder.to_owned(), file.to_owned()))?;
        match self.pics.get(path, false)? {
            Slot::Ready(px) => Some(Look::Ready(px.clone())),
            Slot::Wait => Some(Look::Wait),
            Slot::Bad => None,
        }
    }
    /// The picture under the cursor of the open note, shown in place of its text.
    pub fn picture_at(&self, i: usize) -> Option<Range<usize>> {
        let folder = &self.current.as_ref()?.folder;
        let text = &self.edit.text;
        let (a, b) = crate::editor::line_at(text, i);
        if !text[a..b].contains("![") || crate::editor::fenced(text, a) {
            return None;
        }
        embeds(&text[a..b])
            .find(|e| (a + e.at.start..=a + e.at.end).contains(&i))
            .filter(|e| self.raw != Some(a + e.at.start) && self.look(folder, &e.file).is_some())
            .map(|e| a + e.at.start..a + e.at.end)
    }
    /// The width to draw the picture at this place in the text: the one being dragged, or its own.
    pub fn width_of(&self, at: usize, own: Option<f32>) -> Option<f32> {
        self.sizing.filter(|z| z.at == at).map(|z| z.now).or(own)
    }
    /// Write a picture's width into its text, or take it out.
    pub fn resize_picture(&mut self, at: usize, wide: Option<f32>, tx: &mut Tx) {
        let Some(e) = self.edit.text.get(at..).and_then(|t| embeds(t).next()) else {
            return;
        };
        if e.at.start != 0 {
            return;
        }
        let r = at..at + e.at.end;
        let new = with_width(&self.edit.text[r.clone()], wide.map(|w| w.round() as u32));
        if new == self.edit.text[r.clone()] {
            return;
        }
        let caret = self.edit.focus;
        self.edit.set_selection(r.start, r.end);
        self.edit.insert(&new);
        let end = r.start + new.len();
        self.edit.set_caret(match caret {
            c if c <= r.start => c,
            c if c < r.end => r.start,
            c => end + (c - r.end),
        });
        self.changed(tx)
    }
    /// Make the picture under the cursor a step larger or smaller.
    fn step_picture(&mut self, r: Range<usize>, k: f32, tx: &mut Tx) {
        let Some(folder) = self.current.as_ref().map(|n| n.folder.clone()) else {
            return;
        };
        let Some(e) = embeds(&self.edit.text[r.clone()]).next() else {
            return;
        };
        if let Some(Look::Ready(px)) = self.look(&folder, &e.file) {
            let (w, h) = px.size();
            let column = self.settings.width;
            let (x, _) = fit((w as f32, h as f32), e.wide, column);
            self.resize_picture(r.start, Some((x * k).clamp(SMALL, column)), tx)
        }
    }
    /// Keys on a picture: it is erased whole, Return shows its text, and `+`, `-` and `=` size it.
    pub fn picture_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.edit.anchor != self.edit.focus || e.mods.cmd || e.mods.ctrl || e.mods.alt {
            return false;
        }
        let at = self.edit.focus;
        let Some(r) = self.picture_at(at) else {
            return false;
        };
        let typing = !self.settings.vim || self.vim.mode().typing();
        let idle = self.vim.pending().is_empty();
        let erase = match &e.key {
            Key::Backspace => typing && at == r.end,
            Key::Delete => at == r.start,
            Key::Text(t) if !typing && idle && matches!(t.as_str(), "+" | "-") => {
                self.step_picture(r, if t == "+" { 1.15 } else { 1. / 1.15 }, tx);
                return true;
            }
            Key::Text(t) if !typing && idle && t == "=" => {
                self.resize_picture(r.start, None, tx);
                return true;
            }
            Key::Enter if !typing && idle => {
                self.raw = Some(r.start);
                return true;
            }
            Key::Text(t) => !typing && idle && t == "x",
            _ => false,
        };
        if erase {
            self.edit.set_selection(r.start, r.end);
            self.edit.insert("");
            self.changed(tx)
        }
        erase
    }
    /// Keep the cursor out of text that a picture stands for.
    pub fn off_picture(&self, i: usize) -> usize {
        let Some(r) = self.picture_at(i) else {
            return i;
        };
        if i == r.start || i == r.end {
            return i;
        }
        let normal = self.settings.vim && !self.vim.mode().typing();
        let more = !matches!(self.edit.text[r.end..].chars().next(), None | Some('\n'));
        // One step right goes over the picture when there is something after it.
        if normal && !(more && i == r.start + 1) {
            r.start
        } else {
            r.end
        }
    }
    /// The settings key for what is above the page on screen.
    fn frame_key(&self) -> Option<String> {
        if self.base() == "editor" {
            let n = self.current.as_ref()?;
            Some(self.note_key(&n.id))
        } else {
            Some(HOME.into())
        }
    }
    pub fn note_key(&self, id: &str) -> String {
        self.settings.root.join(id).to_string_lossy().into_owned()
    }
    pub fn frame(&self, key: &str) -> Frame {
        self.settings.frames.get(key).copied().unwrap_or_default()
    }
    /// One of the user's own banners.
    pub fn own_banner(&self, name: &str) -> Option<Pixels> {
        match self.pics.get(&vault::banners().join(name), true)? {
            Slot::Ready(px) => Some(px.clone()),
            _ => None,
        }
    }
    /// Ask for the banners in use.
    pub fn load_banners(&mut self) {
        let names = [self.home_banner(), self.note_banner()].map(|n| n.map(str::to_owned));
        if self.demo {
            return;
        }
        for name in names.into_iter().flatten() {
            self.pics
                .want(&vault::banners().join(name), true, self.wake.as_ref())
        }
    }
    /// Use a picture file as home's banner or the open note's, then let it be moved into place.
    pub fn use_banner(&mut self, file: &Path, home: bool) -> std::io::Result<()> {
        let id = format!("file:{}", vault::keep_banner(file)?);
        let key = if home {
            HOME.to_owned()
        } else {
            let Some(n) = &self.current else {
                return Ok(());
            };
            self.note_key(&n.id)
        };
        if home {
            self.settings.banner = id
        } else {
            self.settings.banners.insert(key.clone(), id);
        }
        self.settings.frames.remove(&key);
        self.panel.clear();
        self.persist();
        self.load_banners();
        self.begin_framing();
        Ok(())
    }
    pub fn pick_banner(&mut self, home: bool, tx: &mut Tx) {
        if self.demo || !home && self.current.is_none() {
            return;
        }
        tx.open_file(
            rune::FileDialogOptions::default()
                .filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]),
            move |s: &mut State, res, _| match res {
                Ok(Some(path)) => {
                    if let Err(e) = s.use_banner(&path, home) {
                        s.error = e.to_string()
                    }
                }
                Ok(None) => {}
                Err(e) => s.error = e.to_string(),
            },
        )
    }
    /// Start moving the banner on screen.
    pub fn begin_framing(&mut self) {
        let Some(key) = self.frame_key().filter(|_| self.banner_shown()) else {
            return;
        };
        let was = self.settings.frames.get(&key).copied();
        self.panel.clear();
        self.framing = Some(Framing {
            from: was.unwrap_or_default(),
            key,
            was,
        })
    }
    pub fn end_framing(&mut self, keep: bool) {
        let Some(f) = self.framing.take() else {
            return;
        };
        if !keep {
            match f.was {
                Some(was) => self.settings.frames.insert(f.key, was),
                None => self.settings.frames.remove(&f.key),
            };
        }
        self.persist()
    }
    fn reframe(&mut self, set: impl FnOnce(&mut Frame)) {
        if let Some(f) = &self.framing {
            let frame = self.settings.frames.entry(f.key.clone()).or_default();
            set(frame);
            frame.x = frame.x.clamp(0., 1.);
            frame.y = frame.y.clamp(0., 1.);
            frame.zoom = frame.zoom.clamp(1., CLOSE)
        }
    }
    /// Keys while a banner is being moved.
    pub fn framing_key(&mut self, e: &KeyEvent) -> bool {
        if self.framing.is_none() {
            return false;
        }
        let text = match &e.key {
            Key::Text(t) => t.as_str(),
            _ => "",
        };
        match (&e.key, text) {
            (Key::Enter, _) => self.end_framing(true),
            (Key::Escape, _) => self.end_framing(false),
            (Key::Left, _) | (_, "h") => self.reframe(|f| f.x -= 0.03),
            (Key::Right, _) | (_, "l") => self.reframe(|f| f.x += 0.03),
            (Key::Up, _) | (_, "k") => self.reframe(|f| f.y -= 0.03),
            (Key::Down, _) | (_, "j") => self.reframe(|f| f.y += 0.03),
            (_, "+" | "=") => self.reframe(|f| f.zoom *= 1.08),
            (_, "-" | "_") => self.reframe(|f| f.zoom /= 1.08),
            _ => {}
        }
        true
    }
}
/// A picture filling `w` by `h` the way its frame says.
pub fn crop(px: &Pixels, f: Frame, w: f32, h: f32) -> El {
    let (iw, ih) = px.size();
    let k = (w / iw as f32).max(h / ih as f32) * f.zoom.clamp(1., CLOSE);
    let (big_w, big_h) = (iw as f32 * k, ih as f32 * k);
    el().size(w, h).clip_rounded(0.).child(
        el().absolute((w - big_w) * f.x, (h - big_h) * f.y)
            .size(big_w, big_h)
            .pixels_fit(px, rune::SurfaceFit::Fill),
    )
}
/// What lies over a banner while it is moved: the drag, the zoom, and a handle for its height.
pub fn framing(s: &State, px: &Pixels, w: f32, h: f32, p: Palette) -> El {
    let Some(at) = &s.framing else { return el() };
    let f = s.frame(&at.key);
    let (iw, ih) = px.size();
    let k = (w / iw as f32).max(h / ih as f32) * f.zoom;
    let spare = ((iw as f32 * k - w).max(1.), (ih as f32 * k - h).max(1.));
    let sheet = el()
        .key("frame-drag")
        .absolute(0., 0.)
        .size(w, h)
        .cursor(rune::Cursor::Grab)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
            if d.phase == rune::Phase::Down
                && let Some(key) = s.framing.as_ref().map(|f| f.key.clone())
            {
                let now = s.frame(&key);
                if let Some(f) = &mut s.framing {
                    f.from = now
                }
            }
            if let Some(from) = s.framing.as_ref().map(|f| f.from) {
                let (dx, dy) = (d.dx, d.dy);
                s.reframe(|f| {
                    f.x = from.x - dx / spare.0;
                    f.y = from.y - dy / spare.1
                })
            }
            tx.instant()
        });
    // The zoom's track.
    let t = (f.zoom - 1.) / (CLOSE - 1.);
    const TRACK: f32 = 96.;
    let track = row()
        .key("frame-zoom")
        .size(TRACK, 28.)
        .items_center()
        .label("Zoom")
        .on_drag(|s: &mut State, d: &mut rune::Drag, tx| {
            let t = (d.x / TRACK).clamp(0., 1.);
            s.reframe(|f| f.zoom = 1. + t * (CLOSE - 1.));
            tx.instant()
        })
        .child(
            el().absolute(0., 13.)
                .size(TRACK, 2.)
                .radius(1.)
                .fill(p.ink.alpha(0.2)),
        )
        .child(
            el().absolute(0., 13.)
                .size(TRACK * t, 2.)
                .radius(1.)
                .fill(p.ink),
        )
        .child(
            el().absolute((TRACK - 10.) * t, 9.)
                .size(10., 10.)
                .radius(5.)
                .fill(p.ink),
        );
    let slim = w < 420.;
    let mut pill = row()
        .key("frame-pill")
        .h(40.)
        .px(16.)
        .gap(14.)
        .radius(8.)
        .items_center()
        .fill(p.bg.alpha(0.92))
        .border(1., p.ink.alpha(0.1));
    if !slim {
        pill = pill
            .child(label("Drag to move", 13., 480., p.ink))
            .child(label("Zoom", 13., 440., p.soft))
    }
    pill = pill.child(track).child(
        row()
            .key("frame-done")
            .role("button")
            .label("Done")
            .h_full()
            .gap(8.)
            .items_center()
            .on_press(|s: &mut State| s.act("frame-done"))
            .child(label("Done", 13., 520., p.ink))
            .child(chord("↵", 12., p.soft)),
    );
    el().key("framing")
        .absolute(0., 0.)
        .size(w, h)
        .child(sheet)
        .child(
            row()
                .absolute(0., h * 0.5 - 20.)
                .w(w)
                .justify_center()
                .child(pill),
        )
        .child(
            row()
                .key("frame-height")
                .absolute(w * 0.5 - 40., h - 16.)
                .size(80., 16.)
                .center()
                .label("Banner height")
                .cursor(rune::Cursor::ResizeRow)
                .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                    if d.phase == rune::Phase::Down
                        && let Some(f) = &mut s.framing
                    {
                        f.from.height = h
                    }
                    if let Some(from) = s.framing.as_ref().map(|f| f.from.height) {
                        let tall = from + d.dy;
                        s.reframe(|f| f.height = tall.clamp(*TALL.start(), *TALL.end()))
                    }
                    tx.instant()
                })
                .child(el().size(34., 4.).radius(2.).fill(p.ink.alpha(0.85))),
        )
}
