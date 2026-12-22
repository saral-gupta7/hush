//! A table in a note, drawn as one: its columns sized to what is in them, a hairline under each row.
//! While the cursor is inside, its text is shown instead.
use super::*;
use crate::{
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
struct Cell {
    /// Where its words are in the note.
    at: usize,
    words: String,
    spans: Vec<Span>,
    strikes: Vec<editor::Strike>,
    high: f32,
}
/// The table in this part of a note, and how high it is.
pub fn draw(
    src: &str,
    r: Range<usize>,
    size: f32,
    width: f32,
    press: bool,
    p: Palette,
) -> Option<(El, f32)> {
    let face = |head: bool| {
        let weight = if head { 600. } else { 400. };
        font(size * 0.94, weight).lh(size * 1.5)
    };
    let measure = |c: &Cell, head: bool, wide: Option<f32>| {
        let how = RichLayoutOptions::new().wrap_anywhere();
        measure_with(&c.words, &c.spans, face(head), wide, how)
    };
    let mut side = vec![];
    let mut rows: Vec<Vec<Cell>> = vec![];
    let mut start = r.start;
    for (i, line) in src[r.clone()].split('\n').enumerate() {
        let at = start;
        start += line.len() + 1;
        if i == 1 {
            side = sides(line)?;
            continue;
        }
        let row = cells(line).into_iter().map(|c| {
            let (words, spans, strikes) = editor::cell(&line[c.clone()], p);
            Cell {
                at: at + c.start,
                words,
                spans,
                strikes,
                high: 0.,
            }
        });
        rows.push(row.collect())
    }
    let n = side.len();
    let mut want = vec![SLIM; n];
    for (i, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().take(n).enumerate() {
            want[c] = want[c].max(measure(cell, i == 0, None).0.ceil() + 1.)
        }
    }
    let room = width - GAP * (n as f32 - 1.);
    let wide = if want.iter().sum::<f32>() > room {
        share(&want, room)
    } else {
        want
    };
    let whole = (wide.iter().sum::<f32>() + GAP * (n as f32 - 1.)).min(width);
    let mut out = col().key(format!("table-{}", r.start)).w(whole);
    let mut high = 0.;
    let last = rows.len() - 1;
    for (i, mut row) in rows.into_iter().enumerate() {
        let head = i == 0;
        let mut tall = size * 1.5;
        for (cell, w) in row.iter_mut().zip(&wide) {
            cell.high = measure(cell, head, Some(*w)).1;
            tall = tall.max(cell.high)
        }
        let tall = (tall + PAD * 2.).ceil();
        let mut line = rune::row().w(whole).h(tall).py(PAD).items_start();
        let end = row.last().map_or(r.start, |c| c.at);
        let mut row = row.into_iter();
        for c in 0..n {
            let cell = row.next();
            let at = cell.as_ref().map_or(end, |c| c.at);
            // The gap belongs to the cell on its left, so there is nowhere a press is lost.
            let room = if c + 1 < n { wide[c] + GAP } else { wide[c] };
            let mut place = el().w(room).h_full();
            if let Some(cell) = cell {
                let words = rich(cell.words, cell.spans)
                    .font(face(head))
                    .strikes(cell.strikes)
                    .color(if head { p.ink } else { p.body })
                    .wrap_anywhere()
                    .max_w(wide[c]);
                let line = rune::row().w(wide[c]);
                place = place.child(
                    match side[c] {
                        Side::Left => line,
                        Side::Center => line.justify_center(),
                        Side::Right => line.justify_end(),
                    }
                    .child(words),
                )
            }
            if press {
                place = place
                    .key(format!("cell-{at}-{c}"))
                    .cursor(rune::Cursor::Text)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.edit.set_caret(at.min(s.edit.text.len()));
                        tx.focus("editor", false);
                        tx.instant()
                    })
            }
            line = line.child(place)
        }
        out = out.child(line);
        high += tall;
        if i < last || head {
            let tone = p.ink.alpha(if head { 0.2 } else { 0.08 });
            out = out.child(el().w(whole).h(1.).fill(tone));
            high += 1.
        }
    }
    Some((out.h(high), high))
}
