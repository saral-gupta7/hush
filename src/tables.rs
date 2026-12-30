//! A table in a note, drawn as one: its columns sized to what is in them, a hairline under each row.
//! The cell with the cursor in it is a field, and boxes and bars in it can be used where they are.
use super::*;
use crate::{
    grid::Edge,
    pictures::Side,
    tidy::{cells, sides},
};
use rune::text::{RichLayoutOptions, measure_with};
use std::ops::Range;

/// The space between two columns, and over and under the words of a row.
const GAP: f32 = 28.;
const PAD: f32 = 7.;
/// The narrowest a column is made.
const SLIM: f32 = 48.;

/// Share out `room` among columns that would like these widths. Slim ones get what they ask for, and
/// the rest is split evenly among the wide.
pub fn share(want: &[f32], room: f32) -> Vec<f32> {
    let mut out = want.to_vec();
    let (mut left, mut open) = (room, want.len());
    let mut order: Vec<usize> = (0..want.len()).collect();
    order.sort_by(|a, b| want[*a].total_cmp(&want[*b]));
    for i in order {
        let fair = (left / open as f32).max(SLIM);
        out[i] = want[i].min(fair);
        left -= out[i];
        open -= 1
    }
    out
}
/// The least a column with bars in it is made.
const BARS: f32 = 190.;
/// A box to tick.
const BOX: f32 = 17.;

/// What a cell is drawn as.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Words,
    Tick(bool),
    Bar(bars::Bar),
}
struct Cell {
    /// Where it is in the note.
    at: usize,
    what: What,
    said: editor::Said,
    high: f32,
}
/// How a table is being looked at.
pub struct How {
    pub live: bool,
    pub reading: bool,
    /// What is selected of the note, when some of it is in here.
    pub picked: Option<Range<usize>>,
}
fn face(size: f32, head: bool) -> tok::TextStyle {
    let weight = if head { 600. } else { 400. };
    font(size * 0.94, weight).lh(size * 1.5)
}
fn measure(words: &str, spans: &[Span], face: tok::TextStyle, wide: Option<f32>) -> (f32, f32) {
    let how = RichLayoutOptions::new().wrap_anywhere();
    let size = measure_with(words, spans, face, wide, how);
    (size.0, size.1)
}
/// The letter of a cell under the pointer.
fn letter(
    src: &str,
    side: Side,
    (size, wide): (f32, f32),
    head: bool,
    x: f32,
    y: f32,
    p: Palette,
) -> usize {
    let said = editor::said(src, None, p);
    let (words, face) = (&said.words, face(size, head));
    let line = size * 1.5;
    let row = (y / line).floor().max(0.);
    let ends: Vec<usize> = words
        .char_indices()
        .map(|c| c.0)
        .chain([words.len()])
        .collect();
    let high = |i: usize| measure(&words[..i], &said.spans, face, Some(wide)).1;
    // Where its row begins and ends, and then how far along that the pointer is.
    let from = ends
        .partition_point(|i| high(*i) <= row * line + 1.)
        .saturating_sub(1);
    let from = if row > 0. {
        from.min(ends.len() - 1)
    } else {
        0
    };
    let to = ends.partition_point(|i| high(*i) <= (row + 1.) * line + 1.);
    let span = |i: usize| measure(&words[ends[from]..i], &[], face, None).0;
    let far = ends[to.max(from + 1) - 1];
    let left = match side {
        Side::Left => 0.,
        Side::Center => (wide - span(far)) * 0.5,
        Side::Right => wide - span(far),
    };
    let near = ends[from..to.max(from + 1)]
        .iter()
        .min_by(|a, b| {
            let off = |i: usize| (span(i) + left - x).abs();
            off(**a).total_cmp(&off(**b))
        })
        .copied()
        .unwrap_or(0);
    // Back to the text as it is written, past any marks before that letter.
    let after = said.to.partition_point(|t| *t <= near);
    if near == words.len() {
        src.len()
    } else {
        src.floor_char_boundary(after.saturating_sub(1))
    }
}
/// The box of a cell. `on` is with the cursor on it.
fn tick(at: usize, done: bool, on: bool, press: bool, p: Palette) -> El {
    let mut b = row()
        .size(BOX, BOX)
        .radius(5.)
        .center()
        .fill(if done { p.accent } else { p.ink.alpha(0.03) })
        .border(1.4, if done { p.accent } else { p.soft.alpha(0.6) });
    if done {
        b = b.child(icon(&CHECK, 13.).color(p.bg))
    }
    let mut around = row()
        .size(BOX + 10., BOX + 10.)
        .radius(8.)
        .center()
        .child(b);
    if on {
        around = around.border(1.5, p.accent.alpha(0.7))
    }
    if press {
        around = around
            .key(format!("tick-{at}"))
            .role("checkbox")
            .label(if done { "Done" } else { "Not done" })
            .hover_fill(p.ink.alpha(0.08))
            .press_scale(0.9)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State, tx: &mut Tx| s.tick(at, tx))
    }
    around
}
/// The field of the open cell.
fn field(
    s: &State,
    c: &grid::Cell,
    said: editor::Said,
    (wide, high): (f32, f32),
    side: Side,
    (look, ink): (tok::TextStyle, Color),
    p: Palette,
) -> El {
    let (mut spans, strikes, hidden) = said.own;
    let mode = s.settings.vim.then(|| s.vim.mode());
    let tone = mode.map_or(p.accent, |m| editor::mode_color(m, p));
    let normal = matches!(mode, Some(vim::Mode::Normal | vim::Mode::Command));
    let still = mode.is_some_and(|m| !m.typing());
    let on = (normal && !s.dark && c.edit.anchor == c.edit.focus)
        .then(|| editor::block(&c.edit.text, c.edit.focus))
        .flatten();
    if let Some(r) = on.clone() {
        spans.push(
            Span::new(r.start, r.end)
                .bg(tone.alpha(0.85), 0.5)
                .color(p.bg),
        )
    }
    let empty = c.edit.text.is_empty();
    let caret = rune::CaretStyle::new()
        .width(match (still, empty) {
            (true, true) => look.size * 0.48,
            (true, false) => 0.5,
            _ => 2.,
        })
        .radius(if still { 1. } else { 0.5 });
    let faint = still && (!empty || s.dark);
    text_input(&c.edit, look)
        .key(c.key())
        .label("Cell")
        .autofocus()
        .color(ink)
        .caret(tone.alpha(if faint { 0. } else { 0.85 }), tone.alpha(0.24))
        .caret_style(caret)
        .caret_blink(s.settings.blink)
        .align(match side {
            Side::Left => rune::Align::Start,
            Side::Center => rune::Align::Center,
            Side::Right => rune::Align::End,
        })
        .wrap_anywhere()
        .on_edit(|s: &mut State| match &mut s.cell {
            Some(c) => &mut c.edit,
            None => &mut s.prompt,
        })
        .on_input_change(|s: &mut State, tx| s.sync_cell(tx))
        .on_input_key(State::cell_key)
        .on_input_paste(|s: &mut State, c, tx| s.paste_cells(c.text(), tx))
        .w(wide)
        .h(high)
        .strikes(strikes)
        .decorations(spans)
        .conceal(hidden)
}
/// The table in this part of a note, and how high it is.
pub fn draw(
    s: &State,
    src: &str,
    r: Range<usize>,
    (size, width): (f32, f32),
    how: How,
    p: Palette,
) -> Option<(El, f32)> {
    let press = how.live && !how.reading;
    let open = s.cell.as_ref().filter(|c| press && c.at == r.start);
    let mut side = vec![];
    let mut lines: Vec<(usize, Vec<Range<usize>>)> = vec![];
    let mut start = r.start;
    for (i, line) in src[r.clone()].split('\n').enumerate() {
        let at = start;
        start += line.len() + 1;
        if i == 1 {
            side = sides(line)?;
            continue;
        }
        let all = cells(line).into_iter().map(|c| at + c.start..at + c.end);
        lines.push((at, all.collect()))
    }
    let n = side.len();
    let words = |c: &Range<usize>| &src[c.clone()];
    let ticks: Vec<bool> = (0..n)
        .map(|c| {
            let mut under = lines[1..].iter().map(|l| l.1.get(c).map_or("", words));
            grid::ticked(lines[0].1.get(c).map_or("", words), &mut under)
        })
        .collect();
    let mut done = vec![false; lines.len()];
    let mut rows: Vec<Vec<Cell>> = vec![];
    for (i, (_, line)) in lines.iter().enumerate() {
        // A row that ends early still has all its cells.
        let end = line.last().map_or(lines[i].0, |c| c.end);
        let row = (0..n).map(|c| {
            let at = &line.get(c).cloned().unwrap_or(end..end);
            let text = words(at);
            let what = match (i, grid::mark(text, ticks[c]), bars::read(text)) {
                (0, ..) => What::Words,
                (_, Some(on), _) => {
                    done[i] |= on && ticks[c];
                    What::Tick(on)
                }
                (_, _, Some(bar)) => What::Bar(bar),
                _ => What::Words,
            };
            let here = open.filter(|o| (o.row, o.col) == (i, c));
            let typing = !s.settings.vim || s.vim.mode().typing();
            let said = match here {
                Some(o) => {
                    let cursor = (typing && o.edit.anchor == o.edit.focus).then_some(o.edit.focus);
                    editor::said(&o.edit.text, cursor, p)
                }
                None => {
                    let text = crate::pictures::worded(text, |e| {
                        e.file.rsplit('/').next().unwrap_or(&e.file).to_owned()
                    });
                    editor::said(&text, None, p)
                }
            };
            Cell {
                at: at.start,
                what,
                said,
                high: 0.,
            }
        });
        rows.push(row.collect())
    }
    let mut want = vec![SLIM; n];
    for (i, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let own = match cell.what {
                What::Bar(_) => BARS,
                What::Tick(_) => 0.,
                What::Words => {
                    // As it reads, so a column keeps its width while marks show in it.
                    let read;
                    let said = match open {
                        Some(o) if (o.row, o.col) == (i, c) => {
                            read = editor::said(&o.edit.text, None, p);
                            &read
                        }
                        _ => &cell.said,
                    };
                    measure(&said.words, &said.spans, face(size, i == 0), None)
                        .0
                        .ceil()
                        + 1.
                }
            };
            want[c] = want[c].max(own)
        }
    }
    let room = width - GAP * (n as f32 - 1.);
    let wide = if want.iter().sum::<f32>() > room {
        share(&want, room)
    } else {
        want
    };
    let whole = (wide.iter().sum::<f32>() + GAP * (n as f32 - 1.)).min(width);
    let mut out = col()
        .key(format!("table-{}", r.start))
        .w(whole)
        .hover_group();
    let mut high = 0.;
    let last = rows.len() - 1;
    for (i, mut row) in rows.into_iter().enumerate() {
        let head = i == 0;
        let mut tall = size * 1.5;
        for (cell, w) in row.iter_mut().zip(&wide) {
            if cell.what == What::Words {
                let said = &cell.said;
                cell.high = measure(&said.words, &said.spans, face(size, head), Some(*w)).1;
                cell.high = cell.high.max(size * 1.5);
                tall = tall.max(cell.high)
            }
        }
        let tall = (tall + PAD * 2.).ceil();
        let mut line = rune::row()
            .key(format!("row-{i}"))
            .w(whole)
            .h(tall)
            .items_start();
        let (from, all) = &lines[i];
        let end = all.last().map_or(*from, |c| c.end);
        if let Some(sel) = &how.picked
            && sel.start <= end
            && sel.end > *from
        {
            line = line.child(
                el().key("picked")
                    .absolute(-8., 1.)
                    .size(whole + 16., tall - 1.)
                    .radius(5.)
                    .inert()
                    .fill(p.accent.alpha(0.16)),
            )
        }
        for (c, cell) in row.into_iter().enumerate() {
            let at = cell.at;
            // The gap belongs to the cell on its left, so there is nowhere a press is lost.
            let room = if c + 1 < n { wide[c] + GAP } else { wide[c] };
            let here = open.filter(|o| (o.row, o.col) == (i, c));
            let mut place = el().w(room).h(tall).pt(PAD);
            if let Some(o) = here {
                place = place.child(
                    el().absolute(-9., 2.)
                        .size(wide[c] + 18., tall - 4.)
                        .radius(6.)
                        .inert()
                        .fill(p.accent.alpha(0.07))
                        .border(1., p.accent.alpha(0.38))
                        .key(format!("in-{}", o.key())),
                )
            }
            {
                let ink = match (head, done[i]) {
                    (true, _) => p.ink,
                    (_, true) => p.soft,
                    _ => p.body,
                };
                let line = rune::row().w(wide[c]);
                let line = match side[c] {
                    Side::Left => line,
                    Side::Center => line.justify_center(),
                    Side::Right => line.justify_end(),
                };
                let body = tall - PAD * 2.;
                let shown = match (cell.what, here) {
                    (What::Tick(on), _) => {
                        // It stands on the middle of the first line.
                        let up = (size * 1.5 - BOX - 10.) * 0.5;
                        let b = tick(at, on, here.is_some(), how.live, p);
                        line.h(size * 1.5).child(el().mt(up).child(b))
                    }
                    (What::Bar(bar), _) => line.child(bars::draw(
                        s,
                        (at, bar),
                        (wide[c], size * 1.5),
                        size * 0.94,
                        (how.live, here.is_some()),
                        p,
                    )),
                    (What::Words, Some(o)) => {
                        let own = (wide[c], body.max(cell.high));
                        let look = face(size, head);
                        line.child(field(s, o, cell.said, own, side[c], (look, ink), p))
                    }
                    (What::Words, None) => line.child(
                        rich(cell.said.words, cell.said.spans)
                            .font(face(size, head))
                            .strikes(cell.said.strikes)
                            .color(ink)
                            .wrap_anywhere()
                            .max_w(wide[c]),
                    ),
                };
                // A box and a bar have no words, but the keyboard still needs somewhere to be.
                if let Some(o) = here.filter(|_| cell.what != What::Words) {
                    let quiet = text_input(&o.edit, face(size, false))
                        .key(o.key())
                        .label("Cell")
                        .autofocus()
                        .single_line()
                        .caret(p.accent.alpha(0.), p.accent.alpha(0.))
                        .on_edit(|s: &mut State| match &mut s.cell {
                            Some(c) => &mut c.edit,
                            None => &mut s.prompt,
                        })
                        .on_input_change(|s: &mut State, tx| s.sync_cell(tx))
                        .on_input_key(State::cell_key)
                        .size(1., size)
                        .color(p.ink.alpha(0.));
                    place = place.child(el().key("quiet").absolute(0., PAD).child(quiet))
                }
                place = place.child(shown.key("said"))
            }
            if press {
                let (table, side, wide) = (r.start, side[c], wide[c]);
                place = place
                    .key(format!("cell-at-{i}-{c}"))
                    .cursor(rune::Cursor::Text)
                    .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                        if d.phase != rune::Phase::Down {
                            return;
                        }
                        s.open_cell(table, i, c, Edge::Start, tx);
                        let p = s.palette();
                        let Some(open) = &mut s.cell else { return };
                        let words = open.edit.text.clone();
                        let to = letter(&words, side, (size, wide), i == 0, d.x, d.y - PAD, p);
                        open.edit.set_caret(to);
                        s.rest_in_cell(true);
                        tx.instant()
                    })
            }
            line = line.child(place)
        }
        out = out.child(line);
        high += tall;
        if i < last || head {
            let tone = p.ink.alpha(if head { 0.2 } else { 0.08 });
            out = out.child(el().key(format!("line-{i}")).w(whole).h(1.).fill(tone));
            high += 1.
        }
    }
    if press {
        out = around(out, r.start, open.is_some(), (whole, high), p)
    }
    Some((out.h(high), high))
}
/// What shows around a table while the pointer is on it: a new row under it, a new column beside it, and
/// over it what can be done to the row and the column of the cursor.
fn around(out: El, table: usize, open: bool, (whole, high): (f32, f32), p: Palette) -> El {
    let act = move |s: &mut State, tx: &mut Tx, what: &str| {
        let here = s.sheet_here().is_some_and(|h| h.0.range.start == table);
        if !here {
            s.edit.set_caret(table)
        }
        s.table_do(what, tx)
    };
    // They touch the table, so that the pointer never leaves it on its way to them.
    let more = |key: &str, name: &'static str, what: &'static str, (w, h): (f32, f32)| {
        row()
            .key(format!("{key}-{table}"))
            .role("button")
            .label(name)
            .help(name)
            .size(w, h)
            .group_opacity(0., 1.)
            .on_press(move |s: &mut State, tx: &mut Tx| act(s, tx, what))
            .justify_end()
            .items_end()
            .child(
                row()
                    .size(
                        if w > h { w } else { w - 7. },
                        if w > h { h - 5. } else { h },
                    )
                    .radius(5.)
                    .center()
                    .fill(p.ink.alpha(0.06))
                    .child(icon(&PLUS, 11.).color(p.soft)),
            )
    };
    let mut out = out
        .child(more("more-rows", "New row", "row-end", (whole, 21.)).absolute(0., high))
        .child(more("more-columns", "New column", "column-end", (23., high)).absolute(whole, 0.));
    if open {
        let tools: [(&'static Icon, &'static str, &'static str); 7] = [
            (&ROW_UNDER, "Row below", "row-under"),
            (&COLUMN_AFTER, "Column to the right", "column-after"),
            (&TICK, "Done column", "column-done"),
            (&ALIGN, "Align the column", "column-align"),
            (&ROW_OUT, "Delete the row", "row-delete"),
            (&COLUMN_OUT, "Delete the column", "column-delete"),
            (&SOURCE, "Show as text  ⇧⌘J", "tables"),
        ];
        let long = tools.len() as f32 * 26. + 6.;
        let mut bar = row()
            .key(format!("tools-{table}"))
            .absolute((whole - long).max(0.), -30.)
            .size(long, 30.)
            .px(3.)
            .radius(7.)
            .items_center()
            .group_opacity(0., 1.);
        bar = glass(bar, p, 0.92);
        for (sign, name, what) in tools {
            bar = bar.child(
                row()
                    .key(what)
                    .role("button")
                    .label(name)
                    .help(airy(name))
                    .size(26., 24.)
                    .radius(5.)
                    .center()
                    .hover_fill(p.hover)
                    .press_scale(0.94)
                    .motion(tok::motion::SNAPPY)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if what == "tables" {
                            s.act(what)
                        } else {
                            act(s, tx, what)
                        }
                    })
                    .child(icon(sign, 15.).color(p.soft)),
            )
        }
        out = out.child(bar)
    }
    out
}
