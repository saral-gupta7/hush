//! Blocks for what matters in a note: a panel in the colour of its kind, with a small picture. The window
//! that offers them, writing one into the text, and drawing what goes with it.
use super::*;
use crate::editor::{lead, line_at};
use crate::kinds::{KINDS, Kind};
use std::ops::Range;

/// How far in the words of a block stand, so that its sign has a place of its own.
pub const INSET: f32 = 27.;

pub fn find(name: &str) -> Option<&'static Kind> {
    KINDS
        .iter()
        .find(|k| k.id.eq_ignore_ascii_case(name))
        .or_else(|| {
            KINDS
                .iter()
                .find(|k| k.other.iter().any(|o| o.eq_ignore_ascii_case(name)))
        })
}
/// The colour of a kind, softened toward the theme. A name that isn't known has the theme's own.
pub fn tone(kind: Option<&Kind>, p: Palette) -> Color {
    match kind {
        None => p.accent,
        Some(k) => match hex(k.tone) {
            None => p.soft,
            Some(c) if p.light => c.mix(p.ink, 0.38),
            Some(c) => c.mix(p.body, 0.12),
        },
    }
}
/// What begins a line of a quote or a block.
pub struct Quoted {
    /// Where its words begin, past every `>`.
    pub body: usize,
    /// The name of a block's kind, and where its title begins.
    pub head: Option<(Range<usize>, usize)>,
}
pub fn quoted(line: &str) -> Option<Quoted> {
    let mut rest = line.trim_start();
    if !rest.starts_with('>') {
        return None;
    }
    while let Some(r) = rest.strip_prefix('>') {
        rest = r.strip_prefix(' ').unwrap_or(r)
    }
    let body = line.len() - rest.len();
    let head = rest.strip_prefix("[!").and_then(|r| {
        let close = r.find(']')?;
        let mut after = body + 2 + close + 1;
        if line[after..].starts_with(['-', '+']) {
            after += 1
        }
        if line[after..].starts_with(' ') {
            after += 1
        }
        Some((body + 2..body + 2 + close, after))
    });
    Some(Quoted { body, head })
}
/// A block in a note: where it begins, and where the words of its first line do.
pub struct Spot {
    pub from: usize,
    pub words: usize,
    pub kind: Option<&'static Kind>,
}
/// The sign before a block's title, and the same picture, large and faint, in its far corner. It begins at
/// the top left of the first line, which is this tall.
pub fn dress(spot: &Spot, (size, tall, width): (f32, f32, f32), open: bool, p: Palette) -> El {
    let art = &spot.kind.unwrap_or(&KINDS[0]).art;
    let c = tone(spot.kind, p);
    let small = size * 1.12;
    let large = size * 2.1;
    let from = spot.from;
    let mut sign = row()
        .key(format!("block-sign-{from}"))
        .absolute(-3., (tall - small) * 0.5 - 3.)
        .size(small + 6., small + 6.)
        .radius(5.)
        .center()
        .child(icon(art, small).color(c));
    sign = if open {
        sign.role("button")
            .label("Change block")
            .hover_fill(c.alpha(0.16))
            .on_press(move |s: &mut State| {
                s.edit.set_caret(lead(&s.edit.text, from));
                s.act("blocks")
            })
    } else {
        sign.inert()
    };
    el().child(
        el().absolute(width - large + 4., (tall - large) * 0.5)
            .size(large, large)
            .inert()
            .child(icon(art, large).color(c.alpha(if p.light { 0.2 } else { 0.17 }))),
    )
    .child(sign)
}
/// The lines of the block that this place in a text is in, from its first line to its last.
pub fn around(text: &str, at: usize) -> Option<Range<usize>> {
    let (mut a, mut b) = line_at(text, at);
    if crate::editor::fenced(text, a) {
        return None;
    }
    while quoted(&text[a..line_at(text, a).1])?.head.is_none() {
        if a == 0 {
            return None;
        }
        a = line_at(text, a - 1).0
    }
    while b < text.len() {
        let (from, to) = line_at(text, b + 1);
        if quoted(&text[from..to]).is_none_or(|q| q.head.is_some()) {
            break;
        }
        b = to
    }
    Some(a..b)
}
/// Write a block of this kind: around what is selected, over the kind of the block the cursor is in, or as a
/// new one under the cursor's line.
pub fn write(ed: &mut TextEdit, kind: &Kind) {
    let (lo, hi) = ed.range();
    if lo == hi
        && let Some(r) = around(&ed.text, lo)
    {
        let line = &ed.text[r.start..line_at(&ed.text, r.start).1];
        let Some((name, words)) = quoted(line).and_then(|q| q.head) else {
            return;
        };
        let title = line[words..].trim();
        // A title of its own stays. One that only said the kind says the new one.
        let own = !title.is_empty() && find(&line[name.clone()]).is_none_or(|k| k.name != title);
        let title = if own { title } else { kind.name };
        let new = format!("{}{}] {title}", &line[..name.start], kind.id);
        let end = r.start + line.len();
        let left = ed.text.len() - lo.max(end);
        ed.set_selection(r.start, end);
        ed.insert(&new);
        return ed.set_caret(ed.text.len() - left);
    }
    let (a, b) = (
        line_at(&ed.text, lo).0,
        line_at(
            &ed.text,
            if hi > lo && ed.text[..hi].ends_with('\n') {
                hi - 1
            } else {
                hi
            },
        )
        .1,
    );
    let head = format!("> [!{}] {}", kind.id, kind.name);
    let lines = ed.text[a..b].to_owned();
    let empty = lines.trim().is_empty();
    // A blank line on both sides, so no other app takes its neighbours for a part of it.
    let gap = |has: bool, there: bool| if has && !there { "\n" } else { "" };
    let over = |at: usize| gap(at > 0, ed.text[..at].ends_with("\n\n"));
    let under = gap(
        b < ed.text.len(),
        ed.text[b..].starts_with("\n\n") || &ed.text[b..] == "\n",
    );
    let (from, before, body) = if empty {
        (a, over(a).to_owned(), "> ".to_owned())
    } else if lo == hi {
        (b, "\n\n".to_owned(), "> ".to_owned())
    } else {
        let body: Vec<_> = lines.split('\n').map(|l| format!("> {l}")).collect();
        (a, over(a).to_owned(), body.join("\n"))
    };
    let new = format!("{before}{head}\n{body}");
    let caret = from + new.len();
    let new = format!("{new}{under}");
    ed.set_selection(from, b);
    ed.insert(&new);
    ed.set_caret(caret)
}
/// The kinds that fit what was typed, by their places in the list, in rows of so many. With nothing typed
/// each group begins a row of its own.
fn laid(q: &str, across: usize) -> Vec<Vec<usize>> {
    let q = q.trim();
    let mut out: Vec<Vec<usize>> = vec![];
    if q.is_empty() {
        for (i, k) in KINDS.iter().enumerate() {
            match out.last_mut() {
                Some(r) if r.len() < across && KINDS[r[0]].group == k.group => r.push(i),
                _ => out.push(vec![i]),
            }
        }
        return out;
    }
    let mut found: Vec<_> = KINDS
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            let names = std::iter::once(k.name).chain(k.other.iter().copied());
            let best = names.filter_map(|n| workspace::fuzzy(n, q)).map(|x| x.0);
            Some((best.max()?, i))
        })
        .collect();
    found.sort_by_key(|(score, i)| (-score, *i));
    let found: Vec<_> = found.into_iter().map(|x| x.1).collect();
    found.chunks(across).map(<[usize]>::to_vec).collect()
}
fn across(w: f32) -> usize {
    if w < 640. { 2 } else { 4 }
}
impl State {
    pub fn open_blocks(&mut self, tx: &mut Tx) {
        if self.model.page != "editor" || self.reading {
            return self.notify("Open a note to write in first", tx);
        }
        self.panel = "blocks".into();
        self.pick_query = TextEdit::default();
        self.pick = around(&self.edit.text, self.edit.focus)
            .and_then(|r| {
                let line = &self.edit.text[r.start..line_at(&self.edit.text, r.start).1];
                let kind = find(&line[quoted(line)?.head?.0])?;
                KINDS.iter().position(|k| k.id == kind.id)
            })
            .unwrap_or(0);
        tx.focus_when_shown("pick-query", false);
        tx.scroll_into_view(format!("block-{}", self.pick))
    }
    pub fn insert_block(&mut self, id: &str, tx: &mut Tx) {
        let Some(kind) = find(id) else { return };
        self.panel.clear();
        write(&mut self.edit, kind);
        self.vim.reset(false);
        self.changed(tx);
        tx.focus("editor", false)
    }
    /// Keys while the blocks are on show. What is picked is a kind, wherever it stands.
    pub fn blocks_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let rows = laid(&self.pick_query.text, across(self.size.get().0));
        let here = rows
            .iter()
            .enumerate()
            .find_map(|(y, r)| Some((r.iter().position(|i| *i == self.pick)?, y)));
        let (x, y) = here.unwrap_or_default();
        let to = match e.key {
            Key::Enter => {
                if let Some(i) = rows.get(y).and_then(|r| r.get(x)) {
                    self.act(&format!("block:{}", KINDS[*i].id))
                }
                return true;
            }
            Key::Escape => {
                self.act("close");
                return true;
            }
            _ if e.is_command('e') && e.mods.shift => {
                self.act("close");
                return true;
            }
            Key::Left if x > 0 => (x - 1, y),
            Key::Left => (usize::MAX, y.wrapping_sub(1).min(rows.len().max(1) - 1)),
            Key::Right if x + 1 < rows.get(y).map_or(0, Vec::len) => (x + 1, y),
            Key::Right | Key::Tab => (0, (y + 1) % rows.len().max(1)),
            _ => match workspace::vertical(e, false) {
                Some(d) => {
                    let n = rows.len().max(1) as isize;
                    (x, (y as isize + d).rem_euclid(n) as usize)
                }
                None => return false,
            },
        };
        if let Some(r) = rows.get(to.1) {
            self.pick = r[to.0.min(r.len() - 1)];
            tx.instant();
            tx.scroll_into_view(format!("block-{}", self.pick))
        }
        true
    }
}
fn tile(s: &State, i: usize, wide: f32, p: Palette) -> El {
    let k = &KINDS[i];
    let c = tone(Some(k), p);
    let on = s.pick == i;
    el().key(format!("block-{i}"))
        .role("button")
        .label(k.name)
        .size(wide, 46.)
        .clip_rounded(8.)
        .fill(c.alpha(if on { 0.2 } else { 0.08 }))
        .hover_fill(c.alpha(if on { 0.2 } else { 0.13 }))
        .press_scale(0.98)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&format!("block:{}", k.id)))
        .child(
            el().absolute(wide - 42., 6.)
                .size(48., 48.)
                .inert()
                .child(icon(&k.art, 48.).color(c.alpha(0.16))),
        )
        .child(
            row()
                .w_full()
                .h_full()
                .px(12.)
                .gap(10.)
                .items_center()
                .child(icon(&k.art, 18.).color(c))
                .child(label(k.name, 13., 500., if on { p.ink } else { p.body }).min_w(0.)),
        )
}
/// The window that offers every kind.
pub fn panel(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    const GAP: f32 = 8.;
    let cols = across(w);
    let width = if cols == 4 { 640f32 } else { 380. }.min(w - 32.);
    let wide = (width - 28. - GAP * (cols as f32 - 1.)) / cols as f32;
    let rows = laid(&s.pick_query.text, cols);
    let grouped = s.pick_query.text.trim().is_empty();
    let field = text_input(&s.pick_query, font(15., 440.))
        .key("pick-query")
        .label("Insert a block")
        .autofocus()
        .single_line()
        .placeholder("Insert a block…", p.soft.alpha(0.8))
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(s.settings.blink)
        .on_edit(|s: &mut State| &mut s.pick_query)
        .on_input_key(workspace::keys)
        .on_input_change(|s: &mut State, tx| {
            let rows = laid(&s.pick_query.text, 1);
            s.pick = rows.first().map_or(0, |r| r[0]);
            tx.instant();
            tx.scroll_into_view(format!("block-{}", s.pick))
        });
    let mut list = col().w_full().px(14.).py(12.).gap(GAP);
    let mut group = "";
    for r in &rows {
        let k = &KINDS[r[0]];
        if grouped && k.group != group {
            let first = std::mem::replace(&mut group, k.group).is_empty();
            list = list.child(
                row()
                    .h(18.)
                    .mt(if first { 0. } else { 8. })
                    .items_center()
                    .child(eyebrow(k.group, p)),
            )
        }
        list = list.child(
            row()
                .gap(GAP)
                .children(r.iter().map(|i| tile(s, *i, wide, p))),
        )
    }
    if rows.is_empty() {
        list = list.child(row().h(46.).w_full().center().child(label(
            "Nothing by that name",
            13.,
            460.,
            p.soft,
        )))
    }
    // As tall for every search, so it doesn't jump about while a name is typed.
    let list_h = 440f32.min(h - 160.);
    let line = || el().w_full().h(1.).fill(p.line);
    let card = float(
        glass(
            col()
                .key("dialog-blocks")
                .absolute((w - width) * 0.5, ((h - list_h - 94.) * 0.5).max(24.))
                .w(width)
                .radius(10.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(
                    row()
                        .h(52.)
                        .w_full()
                        .px(16.)
                        .gap(12.)
                        .items_center()
                        .child(icon(&BLOCK, 17.).color(p.accent))
                        .child(field.grow(1.).h(24.)),
                )
                .child(line())
                .child(
                    col()
                        .key("block-list")
                        .w_full()
                        .h(list_h)
                        .scroll(ScrollSpec::default())
                        .child(list),
                )
                .child(line())
                .child(
                    row()
                        .h(40.)
                        .w_full()
                        .px(14.)
                        .gap(16.)
                        .items_center()
                        .child(hint(&["↑", "↓", "←", "→"], "Choose", p))
                        .child(hint(&["↵"], "Insert", p))
                        .child(space())
                        .child(hint(&["esc"], "Close", p)),
                ),
            p,
            0.9,
        ),
        p,
    );
    root.child(scrim(p, "close")).child(card)
}
