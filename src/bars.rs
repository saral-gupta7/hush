//! Progress bars. `[60%]` or `[3/10]` at the end of a line, or alone in a table's cell, is drawn as a bar
//! that can be dragged, and whose number can be typed.
use super::*;
use crate::editor::line_at;
use std::ops::Range;

/// A bar as it is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bar {
    now: u32,
    /// Out of how many. Without it, it is in hundredths.
    of: Option<u32>,
}
/// The number of a bar while it is typed.
pub struct Value {
    /// Where the bar is in the note.
    pub at: usize,
    pub edit: TextEdit,
}
/// The most parts a bar is drawn in. Past that it is one piece.
const PARTS: u32 = 24;
/// Room for the number, and between it and the bar.
const FIGURE: f32 = 46.;
const AIR: f32 = 14.;
/// The least a bar is worth drawing in, with its number.
pub const LEAST: f32 = 150.;

impl Bar {
    fn most(self) -> u32 {
        self.of.unwrap_or(100)
    }
    pub fn share(self) -> f32 {
        (self.now as f32 / self.most() as f32).clamp(0., 1.)
    }
    fn to(self, now: u32) -> Self {
        Self {
            now: now.min(self.most()),
            ..self
        }
    }
    fn at_share(self, t: f32) -> Self {
        self.to((t.clamp(0., 1.) * self.most() as f32).round() as u32)
    }
    pub fn write(self) -> String {
        match self.of {
            Some(of) => format!("[{}/{of}]", self.now),
            None => format!("[{}%]", self.now),
        }
    }
    /// The number typed over this one: `40`, `40%` or `4/12`.
    fn typed(self, words: &str) -> Option<Self> {
        let words = words.trim();
        if let Some((a, b)) = words.split_once('/') {
            let of = b.trim().parse().ok().filter(|n| (1..=9999).contains(n))?;
            let bar = Self {
                now: 0,
                of: Some(of),
            };
            return Some(bar.to(a.trim().parse().ok()?));
        }
        if let Some(n) = words.strip_suffix('%') {
            let bar = Self { now: 0, of: None };
            return Some(bar.to(n.trim().parse::<f32>().ok()?.round() as u32));
        }
        Some(self.to(words.parse::<f32>().ok().filter(|n| *n >= 0.)?.round() as u32))
    }
}
/// The bar that these words are, and nothing else.
pub fn read(words: &str) -> Option<Bar> {
    let inner = words.trim().strip_prefix('[')?.strip_suffix(']')?;
    let number = |t: &str| {
        let some = (1..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
        some.then(|| t.parse::<u32>().ok()).flatten()
    };
    if let Some(n) = inner.strip_suffix('%') {
        return Some(Bar { now: 0, of: None }.to(number(n)?));
    }
    let (a, b) = inner.split_once('/')?;
    let of = number(b).filter(|n| *n > 0)?;
    Some(
        Bar {
            now: 0,
            of: Some(of),
        }
        .to(number(a)?),
    )
}
/// The bar a line ends with, and where it is written.
pub fn ends(line: &str) -> Option<(Range<usize>, Bar)> {
    let line = line.trim_end();
    if !line.ends_with(']') {
        return None;
    }
    let from = line.rfind('[')?;
    let bar = read(&line[from..])?;
    // Part of something else, such as `[[1/2]]`, or with its bracket escaped.
    let before = line[..from].chars().next_back();
    (before.is_none_or(char::is_whitespace)).then_some((from..line.len(), bar))
}
/// The bar on the line of this place in a text.
pub fn on_line(text: &str, i: usize) -> Option<(Range<usize>, Bar)> {
    let (a, b) = line_at(text, i);
    if let Some((r, row, col)) = grid::at(text, i) {
        let line = &text[a..b];
        let cell = crate::tidy::cells(line).into_iter().nth(col)?;
        let bar = read(&line[cell.clone()]).filter(|_| row > 0 && a > r.start)?;
        return Some((a + cell.start..a + cell.end, bar));
    }
    let (r, bar) = ends(&text[a..b])?;
    (!crate::editor::fenced(text, a)).then_some((a + r.start..a + r.end, bar))
}
impl State {
    /// The bar the cursor is on, in Normal mode.
    pub fn bar_at(&self, i: usize) -> Option<Range<usize>> {
        let r = on_line(&self.edit.text, i)?.0;
        r.contains(&i).then_some(r)
    }
    /// Keep the cursor out of the text a bar stands for.
    pub fn off_bar(&self, i: usize) -> usize {
        match self.bar_at(i) {
            Some(r) if self.settings.vim && !self.vim.mode().typing() => r.start,
            Some(r) if i > r.start => r.end,
            _ => i,
        }
    }
    fn write_bar(&mut self, i: usize, new: Bar, tx: &mut Tx) {
        let Some((r, bar)) = on_line(&self.edit.text, i) else {
            return;
        };
        if bar == new {
            return;
        }
        if grid::at(&self.edit.text, i).is_some() {
            self.write_cell(i, &new.write(), tx)
        } else {
            self.replace_picture(r, &new.write(), tx)
        }
    }
    pub fn step_bar(&mut self, i: usize, by: i32, tx: &mut Tx) {
        if let Some((r, bar)) = on_line(&self.edit.text, i) {
            let now = bar.now.saturating_add_signed(by);
            self.write_bar(r.start, bar.to(now), tx);
            tx.instant()
        }
    }
    /// Type the number of a bar where it stands, perhaps beginning with a figure already typed.
    pub fn open_bar(&mut self, i: usize, with: Option<&str>, tx: &mut Tx) {
        self.end_bar(true, tx);
        let Some((r, bar)) = on_line(&self.edit.text, i) else {
            return;
        };
        let words = with.map_or(bar.now.to_string(), str::to_owned);
        let mut edit = TextEdit::new(&words);
        if with.is_some() {
            edit.set_caret(words.len())
        } else {
            edit.set_selection(0, words.len())
        }
        self.value = Some(Value { at: r.start, edit });
        tx.focus_when_shown("bar-value", false);
        tx.instant()
    }
    pub fn end_bar(&mut self, keep: bool, tx: &mut Tx) {
        let Some(v) = self.value.take() else { return };
        if let Some((r, bar)) = on_line(&self.edit.text, v.at)
            && let Some(new) = bar.typed(&v.edit.text).filter(|_| keep && r.start == v.at)
        {
            self.write_bar(v.at, new, tx)
        }
        tx.instant()
    }
    fn value_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let by = if e.mods.shift { 10. } else { 1. };
        match &e.key {
            Key::Enter | Key::Tab => self.end_bar(true, tx),
            Key::Escape => self.end_bar(false, tx),
            Key::Up | Key::Down => {
                let Some(v) = &mut self.value else {
                    return false;
                };
                let Some((_, bar)) = on_line(&self.edit.text, v.at) else {
                    return true;
                };
                let now = bar.typed(&v.edit.text).unwrap_or(bar);
                let by = if e.key == Key::Up { by } else { -by };
                let now = now.to((now.now as f32 + by).max(0.) as u32);
                let words = match (now.of, now.of == bar.of) {
                    (Some(of), false) => format!("{}/{of}", now.now),
                    _ => now.now.to_string(),
                };
                v.edit = TextEdit::new(&words);
                v.edit.set_caret(words.len());
                tx.instant()
            }
            Key::Text(t) if !e.mods.cmd && !e.mods.ctrl && !e.mods.alt => {
                // Only what a number is made of.
                return !t
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '/' | '%' | '.' | ' '));
            }
            Key::Text(_) | Key::Command(_) if e.mods.cmd || e.mods.ctrl => {
                let edits = ['a', 'c', 'v', 'x', 'z'];
                if edits.iter().any(|c| e.is_command(*c)) {
                    return false;
                }
                self.end_bar(true, tx);
                return workspace::note_keys(self, e, tx);
            }
            _ => return false,
        }
        true
    }
    /// Keys on a bar in Normal mode.
    pub fn bar_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let normal = self.settings.vim
            && self.vim.mode() == vim::Mode::Normal
            && self.vim.pending().is_empty();
        if !normal || self.edit.anchor != self.edit.focus || e.mods.ctrl || e.mods.alt {
            return false;
        }
        let Some(r) = self.bar_at(self.edit.focus) else {
            return false;
        };
        match (workspace::text_key(e), &e.key) {
            (Some("+" | "="), _) => self.step_bar(r.start, 1, tx),
            (Some("-" | "_"), _) => self.step_bar(r.start, -1, tx),
            (Some(" "), _) | (_, Key::Enter) => self.open_bar(r.start, None, tx),
            (Some("x"), _) | (_, Key::Delete) => self.replace_picture(r, "", tx),
            _ => return false,
        }
        true
    }
    /// A bar at the end of the cursor's line, with its number ready to be typed.
    pub fn insert_bar(&mut self, tx: &mut Tx) {
        if self.model.page != "editor" || self.reading {
            return self.notify("Open a note to write in first", tx);
        }
        self.panel.clear();
        let i = self.edit.focus;
        if let Some((r, _)) = on_line(&self.edit.text, i) {
            return self.open_bar(r.start, None, tx);
        }
        if let Some((_, row, _)) = grid::at(&self.edit.text, i) {
            if row == 0 {
                return self.notify("Bars go in the rows under a table’s head", tx);
            }
            self.write_cell(i, "[0%]", tx);
            return self.open_bar(self.edit.focus, None, tx);
        }
        let (a, b) = line_at(&self.edit.text, i);
        let line = &self.edit.text[a..b];
        let gap = if line.is_empty() || line.ends_with(' ') {
            ""
        } else {
            " "
        };
        let at = b + gap.len();
        self.edit.set_caret(b);
        self.edit.insert(&format!("{gap}[0%]"));
        self.changed(tx);
        self.open_bar(at, None, tx)
    }
}
/// How wide the number of a bar is.
fn figure(bar: Bar, size: f32) -> f32 {
    let n = bar.of.map_or(4, |of| of.to_string().len() * 2 + 1);
    (n as f32 * size * 0.56 + 6.).max(FIGURE)
}
/// A bar with its number, in a place this large. `on` is with the cursor on it.
pub fn draw(
    s: &State,
    (i, bar): (usize, Bar),
    (wide, tall): (f32, f32),
    size: f32,
    (press, on): (bool, bool),
    p: Palette,
) -> El {
    const THICK: f32 = 6.;
    const KNOB: f32 = 14.;
    const GAP: f32 = 3.;
    let size = size * 0.84;
    let typing = s.value.as_ref().filter(|v| press && v.at == i);
    let held = s.pull.filter(|h| press && h.0 == i);
    let now = match (held, typing) {
        (Some((_, t)), _) => bar.at_share(t),
        (_, Some(v)) => bar.typed(&v.edit.text).unwrap_or(bar),
        _ => bar,
    };
    let figure = figure(now, size);
    let long = (wide - figure - AIR).max(20.);
    let share = now.share();
    let full = share >= 1.;
    let y = (tall - THICK) * 0.5;
    let (dim, bright) = (
        p.accent.mix(p.bg, if p.light { 0.32 } else { 0.42 }),
        p.accent,
    );
    let mut track = el().size(long, tall);
    match now
        .of
        .filter(|n| *n <= PARTS && long / *n as f32 > GAP + 4.)
    {
        // One piece for each part, every one a little brighter than the last.
        Some(n) => {
            let w = (long - GAP * (n as f32 - 1.)) / n as f32;
            for k in 0..n {
                let lit = k < now.now;
                let tone = dim.mix(bright, (k + 1) as f32 / now.now.max(1) as f32);
                let part = el()
                    .absolute(k as f32 * (w + GAP), y)
                    .size(w, THICK)
                    .radius(THICK * 0.5)
                    .fill(if lit { tone } else { p.ink.alpha(0.1) });
                track = track.child(part)
            }
        }
        None => {
            let far = if share > 0. {
                (long * share).max(THICK)
            } else {
                0.
            };
            track = track.child(
                el().absolute(0., y)
                    .size(long, THICK)
                    .radius(THICK * 0.5)
                    .fill(p.ink.alpha(0.1)),
            );
            if far > 0. {
                let mut fill = el()
                    .absolute(0., y)
                    .size(far, THICK)
                    .radius(THICK * 0.5)
                    .linear_gradient(std::f32::consts::FRAC_PI_2, [(0., dim), (1., bright)]);
                if !p.light {
                    fill = fill.shadow(0., 10., p.accent.alpha(0.28))
                }
                track = track.child(fill)
            }
        }
    }
    if press {
        // The handle keeps out of sight until the pointer or the cursor is there.
        let shown = on || held.is_some() || typing.is_some();
        let knob = el()
            .absolute(
                (long * share - KNOB * 0.5).clamp(-2., long - KNOB + 2.),
                (tall - KNOB) * 0.5,
            )
            .size(KNOB, KNOB)
            .radius(KNOB * 0.5)
            .inert()
            .fill(if p.light { p.bg } else { p.ink })
            .border(if p.light { 1.5 } else { 0. }, p.accent)
            .shadow(1., 5., p.shade().alpha(if p.light { 0.25 } else { 0.6 }));
        track = track
            .key(format!("bar-{i}"))
            .label("Progress")
            .hover_group()
            .cursor(rune::Cursor::ResizeColumn)
            .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                if d.phase == rune::Phase::Down {
                    s.end_bar(true, tx)
                }
                s.pull = Some((i, (d.x / long).clamp(0., 1.)));
                if d.phase == rune::Phase::Up {
                    let t = s.pull.take().map_or(0., |h| h.1);
                    if !d.cancelled
                        && let Some((_, bar)) = on_line(&s.edit.text, i)
                    {
                        s.write_bar(i, bar.at_share(t), tx)
                    }
                }
                tx.instant()
            })
            .child(if shown {
                knob
            } else {
                knob.group_opacity(0., 1.)
            })
    }
    let face = tok::TextStyle {
        features: "'tnum' 1",
        ..font(size, 450.)
    };
    let ink = if full { p.accent } else { p.body };
    let unit = now.of.map_or("%".to_owned(), |n| format!("/{n}"));
    let mut number = row().h(tall).w(figure).items_center().justify_end();
    number = if let Some(v) = typing {
        let own = v.edit.text.contains(['/', '%']);
        number
            .child(
                text_input(&v.edit, face)
                    .key("bar-value")
                    .label("Progress")
                    .autofocus()
                    .single_line()
                    .color(p.ink)
                    .align(rune::Align::End)
                    .caret(p.accent, p.accent.alpha(0.3))
                    .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
                    .caret_blink(s.settings.blink)
                    .on_edit(|s: &mut State| &mut s.value.get_or_insert_with(Value::none).edit)
                    .on_input_key(State::value_key)
                    .on_focus_lost(|s: &mut State, tx| s.end_bar(true, tx))
                    .grow(1.)
                    .min_w(0.)
                    .h(size * 1.32),
            )
            .children((!own).then(|| text(unit).font(face).color(p.soft)))
    } else {
        let mut words = row()
            .h((tall).min(24.))
            .px(4.)
            .mr(-4.)
            .radius(5.)
            .items_center()
            .child(text(now.now.to_string()).font(face).color(ink))
            .child(text(unit).font(face).color(if full { ink } else { p.soft }));
        if press {
            words = words
                .key(format!("bar-number-{i}"))
                .role("button")
                .label("Type the number")
                .cursor(rune::Cursor::Text)
                .hover_fill(p.hover)
                .on_press(move |s: &mut State, tx: &mut Tx| s.open_bar(i, None, tx))
        }
        number.child(words)
    };
    row()
        .size(wide, tall)
        .items_center()
        .gap(AIR)
        .child(track)
        .child(number)
}
impl Value {
    fn none() -> Self {
        Self {
            at: usize::MAX,
            edit: TextEdit::default(),
        }
    }
}
