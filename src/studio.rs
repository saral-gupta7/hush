//! A picture across the whole window, drawing on it, and taking it out of the note as it is shown.
use super::*;
use crate::pictures::{Look, Part, Pose, WHOLE, show, with_file};
use rune::{LineCap, Shape};
use sky::marks::{self, Image, Kind, Mark, TONES};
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
}
const KINDS: [Kind; 4] = [Kind::Arrow, Kind::Frame, Kind::Light, Kind::Blur];
fn remember(from: &str, marks: &[Mark]) -> String {
    let marks = marks
        .iter()
        .map(|m| {
            let kind = KINDS.iter().position(|k| *k == m.kind).unwrap_or(0);
            (kind as u8, [m.a[0], m.a[1], m.b[0], m.b[1]], m.tone)
        })
        .collect();
    let from = from.to_owned();
    serde_json::to_string(&Memory { from, marks }).unwrap_or_default()
}
/// The original of a marked picture and its marks, when the original is still beside it.
fn recall(path: &Path) -> Option<(PathBuf, Vec<Mark>)> {
    let data = editor::image_data(path).ok()?;
    let memory: Memory = serde_json::from_str(&marks::inscribed(&data)?).ok()?;
    // Only ever a name in the same folder.
    let from = path.with_file_name(Path::new(&memory.from).file_name()?);
    let marks = memory
        .marks
        .into_iter()
        .filter(|m| m.1.iter().all(|v| v.is_finite()))
        .map(|(kind, [a, b, c, d], tone)| Mark {
            kind: KINDS[kind as usize % KINDS.len()],
            a: [a, b],
            b: [c, d],
            tone,
        })
        .collect();
    from.is_file().then_some((from, marks))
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
    tool: Kind,
    tone: u8,
    /// The picked mark came from a key and hasn't been touched.
    fresh: bool,
    warned: bool,
    /// The picked mark when a drag began.
    held: Option<Mark>,
    crop: Part,
    pose: Pose,
}
impl Marking {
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
        let tone = if kind == Kind::Light && self.tone == 0 {
            1
        } else {
            self.tone
        };
        self.marks.push(Mark { kind, a, b, tone });
        self.pick = Some(self.marks.len() - 1)
    }
    /// Move or stretch the picked mark by shares of what is on show.
    fn nudge(&mut self, by: [f32; 2], stretch: bool) {
        let Some(m) = self.pick.and_then(|i| self.marks.get(i).copied()) else {
            return;
        };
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
        if let Some(i) = self.pick {
            self.marks[i] = m
        }
        self.fresh = false
    }
}
fn letter(e: &KeyEvent) -> &str {
    match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl => t,
        _ => "",
    }
}
/// Left, right, up or down, by the arrows or Vim's letters.
fn way(e: &KeyEvent) -> Option<[f32; 2]> {
    Some(match (&e.key, letter(e)) {
        (Key::Left, _) | (_, "h" | "H") => [-1., 0.],
        (Key::Right, _) | (_, "l" | "L") => [1., 0.],
        (Key::Up, _) | (_, "k" | "K") => [0., -1.],
        (Key::Down, _) | (_, "j" | "J") => [0., 1.],
        _ => return None,
    })
}
impl State {
    /// Do slow work off the main thread, then finish on it.
    fn aside<T: Send + 'static>(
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
            if !matches!(e.key, Key::Command('=' | '+' | '-' | '_' | '0')) {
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
            (_, key @ ("r" | "f" | "m" | "y" | "c")) => {
                if key == "c" {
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
            tone: 0,
            fresh: false,
            warned: false,
            held: None,
            crop,
            pose,
        })
    }
    /// Keep what was drawn as a picture beside the original, and show that one in the note.
    pub fn end_marks(&mut self, keep: bool, tx: &mut Tx) {
        let Some(m) = self.marking.take() else { return };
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
            i.draw(&m.marks);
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
                i.draw(&marks);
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
        tx.instant();
        if e.is_command('z') || letter(e) == "u" {
            if let Some(past) = m.past.pop() {
                m.marks = past;
                m.pick = None
            }
            return true;
        }
        if e.mods.cmd || matches!(e.key, Key::Command(_)) {
            return true;
        }
        if let Some(by) = way(e) {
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
            (_, n @ ("1" | "2" | "3" | "4")) => {
                m.tool = KINDS[n.parse::<usize>().unwrap_or(1) - 1];
                // Each new one a little further down, so they don't hide one another.
                let off = (m.marks.len() % 5) as f32 * 0.05;
                m.add(m.tool, [0.36, 0.3 + off], [0.62, 0.5 + off]);
                m.fresh = true
            }
            (Key::Tab, _) | (_, "n") => {
                let n = m.marks.len();
                if n > 0 {
                    let by = if e.mods.shift { n - 1 } else { 1 };
                    m.pick = Some(m.pick.map_or(0, |i| (i + by) % n))
                }
            }
            (_, "c") => {
                let tone = m.pick.map_or(m.tone, |i| m.marks[i].tone);
                self.mark_tone((tone + 1) % TONES.len() as u8)
            }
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
        if m.pick.take().is_some() {
            return;
        }
        if m.marks != m.was && !m.warned {
            m.warned = true;
            return self.notify("esc again to leave without saving", tx);
        }
        self.end_marks(false, tx)
    }
    fn mark_tone(&mut self, tone: u8) {
        let Some(m) = &mut self.marking else { return };
        m.tone = tone;
        if let Some(i) = m.pick {
            m.step();
            m.marks[i].tone = tone
        }
    }
    /// A drag over the picture: it moves the mark it began on, or draws a new one.
    fn mark_drag(&mut self, d: &rune::Drag, (w, h): (f32, f32), tx: &mut Tx) {
        let Some(m) = &mut self.marking else { return };
        tx.instant();
        let at = |x: f32, y: f32| [(x / w).clamp(0., 1.), (y / h).clamp(0., 1.)];
        let from = [d.start_x, d.start_y];
        match d.phase {
            rune::Phase::Down => {
                let p = at(from[0], from[1]);
                let near = |mark: &Mark| {
                    let (a, b) = (m.seen(mark.a), m.seen(mark.b));
                    let e = [10. / w, 10. / h];
                    (0..2).all(|k| p[k] > a[k].min(b[k]) - e[k] && p[k] < a[k].max(b[k]) + e[k])
                };
                // The picked one first, then whatever is on top.
                let hit = m
                    .pick
                    .filter(|i| m.marks.get(*i).is_some_and(near))
                    .or_else(|| m.marks.iter().rposition(near));
                m.held = hit.map(|i| m.marks[i]);
                if hit.is_some() {
                    m.pick = hit;
                    m.step()
                } else {
                    if m.fresh {
                        // The one a key put there was only waiting for this.
                        m.pick.map(|i| m.marks.remove(i));
                    }
                    m.add(m.tool, p, p)
                }
                m.fresh = false
            }
            _ if d.cancelled => {
                if let Some(past) = m.past.pop() {
                    m.marks = past;
                    m.pick = None
                }
            }
            phase => {
                let Some(i) = m.pick.filter(|i| *i < m.marks.len()) else {
                    return;
                };
                match m.held {
                    Some(was) => {
                        m.marks[i] = was;
                        // By an end, or as a whole.
                        let end = m.seen(was.b);
                        let grip = (from[0] - end[0] * w).hypot(from[1] - end[1] * h) < 16.;
                        m.nudge([d.dx / w, d.dy / h], grip)
                    }
                    None => m.marks[i].b = m.source(at(from[0] + d.dx, from[1] + d.dy)),
                }
                if phase == rune::Phase::Up && d.dx.hypot(d.dy) < 5. {
                    // A press: it picks a mark, or lets go of one.
                    m.past.pop();
                    if m.held.is_none() {
                        m.marks.remove(i);
                        m.pick = None
                    }
                }
            }
        }
    }
}
/// A mark as the page draws it. The one that is saved is drawn the same way into the picture.
fn mark(m: &Marking, i: usize, px: &Pixels, (w, h): (f32, f32)) -> El {
    let this = &m.marks[i];
    let c = TONES[this.tone as usize % TONES.len()];
    let tone = hex(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).unwrap();
    let point = |p: [f32; 2]| {
        let [x, y] = m.seen(p);
        [x * w, y * h]
    };
    let (a, b) = (point(this.a), point(this.b));
    let [l, t] = [a[0].min(b[0]), a[1].min(b[1])];
    let (bw, bh) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
    // As thick as it will be on the whole picture.
    let [_, _, cw, ch] = m.pose.seen(m.crop);
    let thick = marks::line(w / cw, h / ch);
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
        Kind::Arrow => {
            let (end, head) = marks::arrow(a, b, thick);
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
        c = c.child(icon(sign, 15.).color(white.alpha(if on { 1. } else { 0.78 })))
    }
    if named {
        c = c.child(label(what, 12.5, 480., white.alpha(0.88)))
    }
    c.child(chord(keys, 11.5, white.alpha(0.5)))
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
            } else {
                s.leave_view()
            }
        })
        .backdrop_blur(BackdropBlur::new(24.))
        .fill(black.alpha(0.93))
        .transition(Transition::opacity());
    let mut sheet = if s.marking.is_some() {
        sheet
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
    if let Some(px) = &px {
        let (x, y) = pictures::shape(px, e.crop, e.pose);
        // A small one isn't blown up until it is only squares.
        let k = (pw / x).min(ph / y).min(3.);
        let size = (x * k, y * k);
        let mut pic = el()
            .key(format!("large-{at}"))
            .absolute((w - size.0) * 0.5, PAD.1 + (ph - size.1) * 0.5)
            .size(size.0, size.1)
            .label(e.alt.clone())
            .child(show(px, e.crop, e.pose, size));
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
            if let Some(this) = m.pick.and_then(|i| m.marks.get(i)) {
                let (a, b) = (m.seen(this.a), m.seen(this.b));
                let (l, t) = (a[0].min(b[0]) * size.0, a[1].min(b[1]) * size.1);
                let (bw, bh) = ((a[0] - b[0]).abs() * size.0, (a[1] - b[1]).abs() * size.1);
                pic = pic
                    .child(
                        el().key("picked-mark")
                            .absolute(l - 7., t - 7.)
                            .size(bw + 14., bh + 14.)
                            .radius(4.)
                            .inert()
                            .border(1., white.alpha(0.6)),
                    )
                    .child(
                        el().absolute(b[0] * size.0 - 5., b[1] * size.1 - 5.)
                            .size(10., 10.)
                            .radius(5.)
                            .inert()
                            .fill(white)
                            .shadow(0., 4., black.alpha(0.6)),
                    )
            }
            pic = pic.child(
                el().key("mark-sheet")
                    .absolute(0., 0.)
                    .size(size.0, size.1)
                    .cursor(rune::Cursor::Crosshair)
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
    let alt = if e.alt.is_empty() { "Picture" } else { &e.alt };
    let mut head = row()
        .absolute(0., 0.)
        .size(w, PAD.1)
        .pl(86. / s.settings.zoom)
        .pr(12.)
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
    if let Some(m) = &s.marking {
        let named = w > 760.;
        let tools: [(&'static Icon, &str); 4] = [
            (&ARROW, "Arrow"),
            (&FRAME, "Box"),
            (&LIGHT, "Highlight"),
            (&SMEAR, "Blur"),
        ];
        for (n, (sign, what)) in tools.into_iter().enumerate() {
            let on = m.tool == KINDS[n];
            let key = (n + 1).to_string();
            foot = foot.child(
                cell(format!("tool-{n}"), Some(sign), what, &key, on, named).on_press(
                    move |s: &mut State| {
                        if let Some(m) = &mut s.marking {
                            m.tool = KINDS[n];
                            m.pick = None
                        }
                    },
                ),
            )
        }
        foot = foot.child(el().size(1., 16.).mx(8.).fill(white.alpha(0.16)));
        let now = m.pick.map_or(m.tone, |i| m.marks[i].tone);
        for (n, c) in TONES.iter().enumerate() {
            let tone = hex(&format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).unwrap();
            let on = n == now as usize;
            foot = foot.child(
                row()
                    .key(format!("tone-{n}"))
                    .role("button")
                    .label(["Red", "Yellow", "Green", "Blue", "White"][n])
                    .size(24., 30.)
                    .center()
                    .on_press(move |s: &mut State| s.mark_tone(n as u8))
                    .child(
                        el().size(12., 12.)
                            .radius(6.)
                            .fill(tone)
                            .border(if on { 2. } else { 0. }, white)
                            .scale(if on { 1.35 } else { 1. }),
                    ),
            )
        }
        foot = foot.child(chord("c", 11.5, white.alpha(0.5)).pl(4.));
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
        let named = w > 660.;
        let all: [(&'static Icon, &str, &'static str); 6] = [
            (&TURN, "Rotate", "r"),
            (&FLIP, "Flip", "f"),
            (&CROP, "Crop", "c"),
            (&PENCIL, "Mark up", "m"),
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
    if all.len() > 1 && s.marking.is_none() {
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
            ] {
                m.tone = tone;
                m.add(kind, a, b)
            }
            m.tool = Kind::Arrow
        }
    }
}
