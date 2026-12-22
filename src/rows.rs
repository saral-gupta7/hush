//! Pictures side by side: ones alone on a line share it as a row. Joining, parting, trading width across
//! the gap, standing left, centre or right, and dragging a picture to any of these.
use super::*;
use crate::pictures::{Look, Pose, Side, embeds, fit, shape, with_shape, with_width};
use std::ops::Range;

pub const GAP: f32 = 10.;
/// Pictures in one row.
pub const MOST: usize = 4;
const SMALL: f32 = 60.;
/// The tallest a row is made by itself.
const TALL: f32 = 460.;

/// Which of these pictures share a row, as ranges of their places in the list.
pub fn runs(text: &str, at: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    let mut i = 0;
    while i < at.len() {
        let (a, b) = editor::line_at(text, at[i].start);
        let n = at[i..].iter().take_while(|r| r.start < b).count().max(1);
        let mut from = a;
        let mut bare = true;
        for r in &at[i..i + n] {
            bare &= r.start >= from && text[from..r.start].trim().is_empty();
            from = r.end.max(from)
        }
        bare &= from <= b && text[from.min(b)..b].trim().is_empty();
        if bare && n <= MOST {
            out.push(i..i + n)
        } else {
            out.extend((i..i + n).map(|k| k..k + 1))
        }
        i += n
    }
    out
}
/// How large each picture of a row is drawn, from its shape and the width it was given.
pub fn sizes(all: &[((f32, f32), Option<f32>)], column: f32) -> Vec<(f32, f32)> {
    if let [(shape, wide)] = all {
        return vec![fit(*shape, *wide, column)];
    }
    let room = column - GAP * (all.len() as f32 - 1.);
    let own: Option<Vec<f32>> = all.iter().map(|x| x.1).collect();
    let wide = own.unwrap_or_else(|| {
        // Equally tall, and together as wide as the column.
        let sum: f32 = all.iter().map(|((x, y), _)| x / y).sum();
        let high = (room / sum).min(TALL);
        all.iter().map(|((x, y), _)| x / y * high).collect()
    });
    let k = (room / wide.iter().sum::<f32>()).min(1.);
    all.iter()
        .zip(wide)
        .map(|(((x, y), _), w)| (w * k, w * k * y / x))
        .collect()
}
/// Where a picture that is moved goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Into the row of the picture that starts here, before or after it.
    Beside(usize, bool),
    /// To a line of its own under its row.
    Alone,
}
/// A text with a picture moved, and where that picture is in it.
pub fn moved(text: &str, from: Range<usize>, to: Place) -> Option<(String, usize)> {
    let bare = |md: &str| {
        let Some(e) = embeds(md).next() else {
            return md.to_owned();
        };
        let pose = Pose {
            side: Side::Left,
            ..e.pose
        };
        with_width(&with_shape(md, e.crop, pose), None)
    };
    let row = |at: usize| -> Vec<Range<usize>> {
        let (a, b) = editor::line_at(text, at);
        embeds(&text[a..b])
            .map(|e| a + e.at.start..a + e.at.end)
            .collect()
    };
    let (c, d) = editor::line_at(text, from.start);
    let home = row(from.start);
    let md = text[from.clone()].to_owned();
    let mut edits: Vec<(Range<usize>, String)> = vec![];
    // Take it out: a word of its line, or the whole line and an empty one with it.
    if home.len() > 1 || text[c..d].trim() != md {
        let after = text[from.end..d].len() - text[from.end..d].trim_start().len();
        let before = text[c..from.start].len() - text[c..from.start].trim_end().len();
        edits.push(if after > 0 {
            (from.start..from.end + after, String::new())
        } else {
            (from.start - before..from.end, String::new())
        })
    } else {
        let mut a = c;
        let b = (d + 1).min(text.len());
        let next = text[b..].lines().next().unwrap_or("");
        if next.trim().is_empty() && text[..a].ends_with("\n\n") {
            a -= 1
        }
        edits.push((a..b, String::new()))
    }
    match to {
        Place::Beside(at, before) => {
            let there = row(at);
            let target = there.iter().find(|r| r.start == at)?.clone();
            let same = there.contains(&from);
            if target == from || !same && there.len() >= MOST {
                return None;
            }
            // Widths belonged to the old rows. The new one starts out even.
            for r in there.iter().filter(|r| **r != from) {
                let old = bare(&text[r.clone()]);
                let new = match (*r == target, before) {
                    (false, _) => old,
                    (_, true) => format!("\0{} {old}", bare(&md)),
                    (_, false) => format!("{old} \0{}", bare(&md)),
                };
                edits.push((r.clone(), new))
            }
        }
        Place::Alone => {
            if home.len() < 2 {
                return None;
            }
            for r in home.iter().filter(|r| **r != from) {
                edits.push((r.clone(), bare(&text[r.clone()])))
            }
            edits.push((d..d, format!("\n\n\0{}", bare(&md))));
        }
    }
    edits.sort_by_key(|e| (e.0.start, e.0.end));
    let (mut out, mut at) = (String::new(), 0);
    for (r, new) in edits {
        out += text.get(at..r.start)?;
        out += &new;
        at = r.end
    }
    out += &text[at..];
    let spot = out.find('\0')?;
    out.remove(spot);
    Some((out, spot))
}
impl State {
    /// The width the open note's column has.
    pub fn column(&self) -> f32 {
        match self.column.get() {
            c if c > 0. => c,
            _ => self.settings.width.min(self.size.get().0 - 56.),
        }
    }
    /// Every picture on show in the open note, by where it starts.
    pub fn gallery(&self) -> Vec<usize> {
        let text = &self.edit.text;
        embeds(text)
            .filter(|e| {
                self.look_here(&e.file).is_some()
                    && !editor::fenced(text, editor::line_at(text, e.at.start).0)
            })
            .map(|e| e.at.start)
            .collect()
    }
    /// The pictures in the row of the one that starts here, and how wide each is drawn.
    pub fn row_at(&self, at: usize) -> Vec<(usize, f32)> {
        let text = &self.edit.text;
        let (a, b) = editor::line_at(text, at);
        let mut seen = vec![];
        for e in embeds(&text[a..b]) {
            let size = match self.look_here(&e.file) {
                Some(Look::Ready(px)) => shape(&px, e.crop, e.pose),
                Some(Look::Wait) => (2., 1.),
                None => continue,
            };
            seen.push((a + e.at.start..a + e.at.end, size, e.wide))
        }
        let spots: Vec<_> = seen.iter().map(|x| x.0.clone()).collect();
        let Some(run) = runs(text, &spots)
            .into_iter()
            .find(|r| seen[r.clone()].iter().any(|x| x.0.start == at))
        else {
            return vec![];
        };
        let seen = &seen[run];
        let all: Vec<_> = seen.iter().map(|x| (x.1, x.2)).collect();
        seen.iter()
            .zip(sizes(&all, self.column()))
            .map(|(x, size)| (x.0.start, size.0))
            .collect()
    }
    /// Keep the widths of a row as they are while one of them changes.
    pub fn hold_row(&mut self, at: usize) {
        let row = self.row_at(at);
        self.row = if row.len() > 1 { row } else { vec![] }
    }
    /// Write widths into a row's text.
    pub fn size_row(&mut self, row: &[(usize, f32)], tx: &mut Tx) {
        self.rewrite_row(row.iter().map(|r| (r.0, Some(r.1))).collect(), tx)
    }
    /// The usual size again, for a picture and its whole row.
    pub fn unsize(&mut self, at: usize, tx: &mut Tx) {
        let row = self.row_at(at).into_iter().map(|r| (r.0, None)).collect();
        self.rewrite_row(row, tx)
    }
    fn rewrite_row(&mut self, row: Vec<(usize, Option<f32>)>, tx: &mut Tx) {
        let mut text = self.edit.text.clone();
        let mut caret = self.edit.focus;
        for (at, wide) in row.into_iter().rev() {
            let Some(e) = self.embed_at(at) else { return };
            let r = at..at + e.at.end;
            let md = with_width(&text[r.clone()], wide.map(|w| w.round() as u32));
            if caret >= r.end {
                caret = caret - r.len() + md.len()
            } else if caret > r.start {
                caret = r.start
            }
            text.replace_range(r, &md)
        }
        self.retext(&text, caret, tx)
    }
    /// Change the open note's text, as one step to undo.
    pub fn retext(&mut self, new: &str, caret: usize, tx: &mut Tx) {
        let old = &self.edit.text;
        if old != new {
            let same = |a: &mut dyn Iterator<Item = (char, char)>| {
                a.take_while(|(a, b)| a == b)
                    .map(|c| c.0.len_utf8())
                    .sum::<usize>()
            };
            let head = same(&mut old.chars().zip(new.chars()));
            let tail = same(&mut old[head..].chars().rev().zip(new[head..].chars().rev()));
            let (to, end) = (old.len() - tail, new.len() - tail);
            self.edit.set_selection(head, to);
            self.edit.insert(&new[head..end]);
            self.changed(tx)
        }
        self.edit
            .set_caret(self.edit.text.floor_char_boundary(caret.min(new.len())))
    }
    /// Step to the next picture of a row, or the one before.
    pub fn along_row(&mut self, at: usize, on: bool) -> bool {
        let row = self.row_at(at);
        let i = row.iter().position(|r| r.0 == at).unwrap_or(0);
        let to = if on { i + 1 } else { i.wrapping_sub(1) };
        match row.get(to) {
            Some(r) => {
                self.edit.set_caret(r.0);
                true
            }
            None => false,
        }
    }
    fn place_picture(&mut self, at: usize, to: Place, stay: bool, tx: &mut Tx) -> bool {
        let Some(e) = self.embed_at(at) else {
            return false;
        };
        let Some((text, spot)) = moved(&self.edit.text, at..at + e.at.end, to) else {
            return false;
        };
        let caret = if stay { self.edit.focus } else { spot };
        self.raw = None;
        self.retext(&text, caret, tx);
        self.load_images();
        true
    }
    /// Bring the next picture of the note into this one's row.
    pub fn join_picture(&mut self, at: usize, tx: &mut Tx) {
        let row = self.row_at(at);
        let last = row.last().map_or(at, |r| r.0);
        let next = self.gallery().into_iter().find(|n| *n > last);
        let (a, b) = editor::line_at(&self.edit.text, at);
        let count = embeds(&self.edit.text[a..b]).count();
        if count != row.len() {
            return self.notify("Give the picture a line of its own first", tx);
        }
        if row.len() >= MOST {
            return self.notify(format!("{MOST} in a row is the most"), tx);
        }
        match next {
            Some(next) => {
                self.place_picture(next, Place::Beside(last, false), true, tx);
                // The first may have lost its width, and the cursor stays on the picture.
                self.edit.set_caret(at.min(self.edit.text.len()))
            }
            None => self.notify("There is no picture after this one", tx),
        }
    }
    /// Give a picture of a row its own line again.
    pub fn part_picture(&mut self, at: usize, tx: &mut Tx) {
        if self.row_at(at).len() < 2 || !self.place_picture(at, Place::Alone, false, tx) {
            self.notify("It has a line of its own", tx)
        }
    }
    /// A step to the left or right: left, centre, right.
    pub fn align_picture(&mut self, at: usize, right: bool, tx: &mut Tx) {
        let first = self.row_at(at).first().map_or(at, |r| r.0);
        let Some(e) = self.embed_at(first) else {
            return;
        };
        let side = match (e.pose.side, right) {
            (Side::Left, true) | (Side::Right, false) => Side::Center,
            (Side::Center, true) => Side::Right,
            (Side::Center, false) => Side::Left,
            (side, _) => side,
        };
        self.stand(first, side, tx)
    }
    /// Stand a picture, or its row, on one side of the column.
    pub fn stand(&mut self, at: usize, side: Side, tx: &mut Tx) {
        let first = self.row_at(at).first().map_or(at, |r| r.0);
        let Some(e) = self.embed_at(first) else {
            return;
        };
        if e.pose.side != side {
            let r = first..first + e.at.end;
            let md = with_shape(&self.edit.text[r.clone()], e.crop, Pose { side, ..e.pose });
            self.replace_picture(r, &md, tx)
        }
    }
}
/// The gap between two pictures of a row, which can be dragged to trade width between them.
pub fn gap(left: usize, right: usize, tall: f32, p: Palette) -> El {
    row()
        .key(format!("gap-{left}"))
        .size(GAP, tall)
        .center()
        .hover_group()
        .label("Move the gap")
        .cursor(rune::Cursor::ResizeColumn)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
            if d.phase == rune::Phase::Down {
                s.hold_row(left);
                s.traded = s.row.clone()
            }
            let was = |at: usize| s.traded.iter().find(|r| r.0 == at).map_or(SMALL, |r| r.1);
            let (a, b) = (was(left), was(right));
            let by = d.dx.clamp((SMALL - a).min(0.), (b - SMALL).max(0.));
            for r in &mut s.row {
                if r.0 == left {
                    r.1 = a + by
                } else if r.0 == right {
                    r.1 = b - by
                }
            }
            if d.phase == rune::Phase::Up {
                let row = std::mem::take(&mut s.row);
                s.traded.clear();
                if !d.cancelled && by.abs() >= 1. {
                    s.size_row(&row, tx)
                }
            }
            tx.instant()
        })
        .on_double_press(move |s: &mut State, tx: &mut Tx| {
            s.row.clear();
            s.unsize(left, tx)
        })
        .child(
            el().size(3., 34f32.min(tall * 0.5))
                .radius(1.5)
                .fill(p.ink.alpha(0.45))
                .group_opacity(0., 1.),
        )
}
/// A picture being dragged to another place.
pub struct Haul {
    pub at: usize,
    size: (f32, f32),
    /// The pointer, and how far it has come.
    to: [f32; 2],
    by: f32,
    /// Where every picture is in the window, and the column.
    spots: Vec<(usize, [f32; 4])>,
    column: Option<[f32; 4]>,
    aim: Option<Aim>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Aim {
    To(Place),
    Stand(Side),
}
impl State {
    pub fn haul_picture(&mut self, at: usize, size: (f32, f32), d: &rune::Drag, tx: &mut Tx) {
        const FAR: f32 = 8.;
        if d.phase == rune::Phase::Up {
            let Some(h) = self.haul.take().filter(|_| !d.cancelled) else {
                return;
            };
            match h.aim {
                Some(Aim::To(place)) => {
                    self.place_picture(h.at, place, false, tx);
                }
                Some(Aim::Stand(side)) => self.stand(h.at, side, tx),
                None => {}
            }
            // It is simply there, the way a thing put down is.
            return tx.instant();
        }
        if self.haul.is_none() && d.dx.hypot(d.dy) < FAR || self.reading {
            return;
        }
        let mut h = self.haul.take().unwrap_or(Haul {
            at,
            size,
            to: d.window,
            by: 0.,
            spots: vec![],
            column: None,
            aim: None,
        });
        h.to = d.window;
        h.by = d.dx;
        h.aim = self.aim_picture(&h);
        self.haul = Some(h);
        // The page can scroll meanwhile, so it is measured each time.
        for at in self.gallery() {
            tx.read_layout(format!("frame-{at}"), move |s: &mut State, rect, _| {
                if let (Some(h), Some(rect)) = (&mut s.haul, rect) {
                    h.spots.retain(|x| x.0 != at);
                    h.spots.push((at, rect))
                }
            })
        }
        tx.read_layout(
            format!("line-of-{}", self.head_of(at)),
            |s: &mut State, rect, _| {
                if let Some(h) = &mut s.haul {
                    h.column = rect
                }
            },
        );
        tx.instant()
    }
    fn head_of(&self, at: usize) -> usize {
        self.row_at(at).first().map_or(at, |r| r.0)
    }
    fn aim_picture(&self, h: &Haul) -> Option<Aim> {
        let [x, y] = h.to;
        // The nearest picture level with the pointer, so the empty space beside a small one counts too.
        const NEAR: f32 = 12.;
        let off = |l: f32, w: f32| (l - x).max(x - l - w).max(0.);
        let level = |r: &[f32; 4]| y >= r[1] - NEAR && y <= r[1] + r[3] + NEAR;
        let over = h
            .spots
            .iter()
            .filter(|(_, r)| level(r))
            .min_by(|a, b| off(a.1[0], a.1[2]).total_cmp(&off(b.1[0], b.1[2])))
            .filter(|s| s.0 != h.at);
        if let Some((at, [l, _, w, _])) = over {
            let row = self.row_at(*at);
            let mine = row.iter().any(|r| r.0 == h.at);
            let (a, b) = editor::line_at(&self.edit.text, *at);
            let bare = embeds(&self.edit.text[a..b]).count() == row.len();
            return (bare && (mine || row.len() < MOST))
                .then_some(Aim::To(Place::Beside(*at, x < l + w * 0.5)));
        }
        let row = self.row_at(h.at);
        let (_, [l, t, w, high]) = h.spots.iter().find(|s| s.0 == h.at)?;
        if row.len() > 1 {
            let clear = y < t - 12. || y > t + high + 12.;
            return clear.then_some(Aim::To(Place::Alone));
        }
        // Whichever of the three places its middle is nearest to.
        let [cl, _, cw, _] = h.column?;
        let middle = l + w * 0.5 + h.by;
        let near = |c: f32| (middle - c).abs();
        let all = [
            (Side::Left, near(cl + w * 0.5)),
            (Side::Center, near(cl + cw * 0.5)),
            (Side::Right, near(cl + cw - w * 0.5)),
        ];
        let best = all.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
        (cw - w > 24.).then_some(Aim::Stand(best.0))
    }
}
/// The picture under the pointer while it is dragged, and where it would go.
pub fn hauled(s: &State, p: Palette) -> Option<El> {
    let h = s.haul.as_ref()?;
    let mut out = el()
        .key("hauled")
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .inert();
    let spot = |at: usize| h.spots.iter().find(|x| x.0 == at).map(|x| x.1);
    match h.aim {
        Some(Aim::To(Place::Beside(at, before))) => {
            if let Some([l, t, w, high]) = spot(at) {
                let x = if before { l - 7. } else { l + w + 3. };
                out = out.child(
                    el().key("haul-aim")
                        .absolute(x, t)
                        .size(4., high)
                        .radius(2.)
                        .fill(p.accent),
                )
            }
        }
        Some(Aim::To(Place::Alone)) => {
            if let (Some([_, t, _, high]), Some([cl, _, cw, _])) = (spot(h.at), h.column) {
                out = out.child(
                    el().key("haul-aim")
                        .absolute(cl, t + high + 8.)
                        .size(cw, 3.)
                        .radius(1.5)
                        .fill(p.accent),
                )
            }
        }
        Some(Aim::Stand(side)) => {
            if let (Some([_, t, w, high]), Some([cl, _, cw, _])) = (spot(h.at), h.column) {
                let x = match side {
                    Side::Left => cl,
                    Side::Center => cl + (cw - w) * 0.5,
                    Side::Right => cl + cw - w,
                };
                out = out.child(
                    el().key("haul-aim")
                        .absolute(x, t)
                        .size(w, high)
                        .radius(7.)
                        .fill(p.accent.alpha(0.12))
                        .border(1.5, p.accent.alpha(0.75)),
                )
            }
        }
        None => {}
    }
    let e = s.embed_at(h.at)?;
    let Some(Look::Ready(px)) = s.look_here(&e.file) else {
        return Some(out);
    };
    let k = (150. / h.size.0).min(110. / h.size.1).min(1.);
    let small = (h.size.0 * k, h.size.1 * k);
    Some(
        out.child(
            lift(
                el().key("haul-ghost")
                    .absolute(h.to[0] - small.0 * 0.5, h.to[1] - small.1 * 0.5)
                    .size(small.0, small.1)
                    .radius(6.),
                p,
            )
            .opacity(0.92)
            .child(pictures::show(&px, e.crop, e.pose, small)),
        ),
    )
}
