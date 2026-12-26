//! Folds: a heading closes over what is under it, and an item over the ones nested in it. The text stays as
//! it is in the file. Only what is drawn, and where the cursor can go, leaves the closed part out.
use super::*;
use std::ops::Range;

/// How long `z` waits for the rest of `zz` or `za`.
const WAIT: f64 = 0.28;

/// The closed folds of every open note, by where their first lines begin.
#[derive(Default)]
pub struct Folds {
    closed: std::collections::HashMap<String, Vec<usize>>,
    /// The open note and its text when they were last right.
    seen: (String, String),
    /// A lone `z` was pressed, and when it counts.
    due: Option<f64>,
}
/// Where the line that stays begins, and what goes out of sight.
pub type Fold = (usize, Range<usize>);
enum Kind {
    Head(usize),
    Item(usize),
    Blank,
    Text(usize),
}
/// Everything that can be folded: where its first line begins, and what goes out of sight with it. That
/// starts at the end of the first line and stops at the end of the last one.
pub fn all(src: &str) -> Vec<Fold> {
    let mut lines: Vec<(usize, usize, Kind)> = vec![];
    let (mut at, mut code) = (0, None::<&str>);
    for line in src.split('\n') {
        let end = at + line.len();
        let bare = line.trim_start();
        let wide = editor::columns(line);
        let tick = ["```", "~~~"].into_iter().find(|t| bare.starts_with(t));
        let kind = match (code, tick) {
            (Some(open), Some(t)) if t == open => {
                code = None;
                Kind::Text(wide)
            }
            (Some(_), _) => Kind::Text(usize::MAX),
            (None, Some(t)) if !bare[3..].contains(t) => {
                code = Some(t);
                Kind::Text(wide)
            }
            _ if bare.is_empty() => Kind::Blank,
            _ => match editor::level(line) {
                Some(n) => Kind::Head(n),
                None if editor::item(line) => Kind::Item(wide),
                None => Kind::Text(wide),
            },
        };
        lines.push((at, end, kind));
        at = end + 1
    }
    let mut out = vec![];
    for (i, (start, end, kind)) in lines.iter().enumerate() {
        let mut last = *end;
        for (_, to, next) in &lines[i + 1..] {
            let within = match (kind, next) {
                (Kind::Head(_) | Kind::Item(_), Kind::Blank) => continue,
                (Kind::Head(n), Kind::Head(m)) => m > n,
                (Kind::Head(_), _) => true,
                (Kind::Item(w), Kind::Item(x) | Kind::Text(x)) => x > w,
                _ => false,
            };
            if !within {
                break;
            }
            last = *to
        }
        if last > *end {
            out.push((*start, *end..last))
        }
    }
    out
}
/// Where a place in the old text is in the new one, if the line there is still there.
fn carried(old: &str, new: &str, at: usize) -> Option<usize> {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(most)
        .take_while(|(x, y)| x == y)
        .count();
    if at <= head {
        Some(at)
    } else if at >= a.len() - tail {
        Some(at + b.len() - a.len())
    } else {
        None
    }
}
impl State {
    /// What is out of sight in a note, in order, with folds inside folds left to the outer one.
    pub fn hidden(&self, id: &str, src: &str) -> Vec<Fold> {
        let Some(closed) = self.folds.closed.get(id).filter(|c| !c.is_empty()) else {
            return vec![];
        };
        let mut out: Vec<Fold> = vec![];
        for (at, r) in all(src) {
            if closed.contains(&at) && out.last().is_none_or(|o| at > o.1.end) {
                out.push((at, r))
            }
        }
        out
    }
    /// For a sample page.
    pub fn set_folds(&mut self, id: &str, at: &[usize]) {
        self.folds.closed.insert(id.into(), at.to_vec());
        self.folds.seen = (id.into(), self.edit.text.clone())
    }
    fn hidden_here(&self) -> Vec<Fold> {
        self.current
            .as_ref()
            .map_or(vec![], |n| self.hidden(&n.id, &self.edit.text))
    }
    /// Let Vim know what to step over.
    pub fn show_folds(&mut self) {
        self.vim.folds = self.hidden_here().into_iter().map(|f| f.1).collect()
    }
    /// Keep every fold on its line after the text changed, and open one the cursor went into. Returns
    /// whether one opened.
    pub fn check_folds(&mut self) -> bool {
        let Some(id) = self.current.as_ref().map(|n| n.id.clone()) else {
            return false;
        };
        if self.folds.closed.get(&id).is_none_or(Vec::is_empty) {
            return false;
        }
        let (seen, old) = &self.folds.seen;
        if *old != self.edit.text || *seen != id {
            if *seen == id {
                let new = &self.edit.text;
                let list = self.folds.closed.get_mut(&id).unwrap();
                *list = list
                    .iter()
                    .filter_map(|at| carried(old, new, *at))
                    .filter(|at| *at == 0 || new.as_bytes().get(at - 1) == Some(&b'\n'))
                    .collect()
            }
            self.folds.seen = (id.clone(), self.edit.text.clone())
        }
        let mut opened = false;
        for at in [self.edit.focus, self.edit.anchor] {
            // One at a time, since there can be closed ones inside.
            while let Some((from, _)) = self
                .hidden_here()
                .into_iter()
                .find(|(_, r)| at > r.start && at <= r.end)
            {
                self.folds
                    .closed
                    .get_mut(&id)
                    .unwrap()
                    .retain(|x| *x != from);
                opened = true
            }
        }
        opened
    }
    /// A note has another file name.
    pub fn move_folds(&mut self, old: &str, new: &str) {
        if let Some(f) = self.folds.closed.remove(old) {
            self.folds.closed.insert(new.into(), f);
        }
        if self.folds.seen.0 == old {
            self.folds.seen.0 = new.into()
        }
    }
    /// `z` in Normal mode: on its own it folds, once no other letter has come after it.
    pub fn arm_fold(&mut self, tx: &mut Tx) {
        let due = tx.clock() + WAIT;
        self.folds.due = Some(due);
        tx.wake_at(due)
    }
    pub fn disarm_fold(&mut self) {
        self.folds.due = None
    }
    pub fn fold_due(&mut self, now: f64) -> bool {
        if self.folds.due.is_none_or(|due| now < due) {
            return false;
        }
        self.folds.due = None;
        if !self.reading && self.vim.pending() != "z" {
            return false;
        }
        self.vim.drop_pending();
        self.act("fold");
        true
    }
    /// Close or open: the fold at the cursor or the one it is in, the one beginning at `at`, or all.
    pub fn fold(&mut self, cmd: &str, at: Option<usize>, tx: &mut Tx) {
        let Some(id) = self.current.as_ref().map(|n| n.id.clone()) else {
            return;
        };
        if self.model.page != "editor" {
            return;
        }
        let all = all(&self.edit.text);
        let here = self.edit.focus;
        let list = self.folds.closed.entry(id.clone()).or_default();
        list.retain(|x| all.iter().any(|f| f.0 == *x));
        if matches!(cmd, "fold-all" | "folds-close" | "folds-open") {
            if all.is_empty() {
                return self.notify("Nothing here to fold", tx);
            }
            let close = match cmd {
                "fold-all" => list.is_empty(),
                other => other == "folds-close",
            };
            list.clear();
            if close {
                // The note's own title stays open, or there would be nothing left to read.
                let title =
                    |f: &Fold| f.0 == 0 && self.edit.text.starts_with("# ") && all.len() > 1;
                list.extend(all.iter().filter(|f| !title(f)).map(|f| f.0))
            }
        } else {
            let found = match at {
                Some(at) => all.iter().find(|f| f.0 == at),
                None => all
                    .iter()
                    .rfind(|(from, r)| (*from..=r.end).contains(&here)),
            };
            let Some((from, _)) = found else {
                return self.notify("Nothing here to fold", tx);
            };
            match (cmd, list.iter().position(|x| x == from)) {
                ("fold" | "fold-open", Some(i)) => {
                    list.remove(i);
                }
                ("fold" | "fold-close", None) => list.push(*from),
                _ => {}
            }
        }
        self.folds.seen = (id, self.edit.text.clone());
        // The cursor comes out onto the line that stays.
        if let Some((from, _)) = self
            .hidden_here()
            .into_iter()
            .find(|(_, r)| here > r.start && here <= r.end)
        {
            self.edit.set_caret(editor::lead(&self.edit.text, from))
        }
        self.show_folds()
    }
}
/// The mark beside a line that can be folded: it points right when closed, down when open.
pub fn mark(at: usize, closed: bool, ink: Color, p: Palette) -> El {
    row()
        .key(format!("fold-{at}"))
        .role("button")
        .label(if closed { "Unfold" } else { "Fold" })
        .help(airy(if closed { "Unfold  Z" } else { "Fold  Z" }))
        .size(18., 18.)
        .radius(5.)
        .center()
        .hover_fill(p.ink.alpha(0.09))
        .press_scale(0.9)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&format!("fold-at:{at}")))
        .child(icon(if closed { &MORE } else { &DOWN }, 11.).color(ink))
}
/// What stands at the end of a closed line: how much is under it.
pub fn count(at: usize, lines: usize, p: Palette) -> El {
    let s = if lines == 1 { "" } else { "s" };
    row()
        .key(format!("folded-{at}"))
        .role("button")
        .label("Unfold")
        .h(19.)
        .px(7.)
        .radius(6.)
        .items_center()
        .hover_fill(p.ink.alpha(0.1))
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&format!("fold-at:{at}")))
        .child(code(format!("{lines} line{s}"), 11.5, p.soft))
}
