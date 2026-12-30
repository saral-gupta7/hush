//! Writing in a table while it is drawn as one. The cell the cursor is in is a field of its own, and what is
//! typed there goes straight into the note's text, whose columns are kept in line.
use super::*;
use crate::{
    editor::{lead, line_at},
    tidy::{align, cells},
    vim::Mode,
    workspace::text_key,
};
use std::ops::Range;

/// The cell being written in.
pub struct Cell {
    /// Where its table begins in the note, and which one it is. The head is row 0.
    pub at: usize,
    pub row: usize,
    pub col: usize,
    pub edit: TextEdit,
    /// Where the note's own cursor stands for it.
    caret: usize,
    /// The note before this visit changed it, and after, so that a visit is one step to undo.
    wrote: Option<(String, String)>,
    /// The keys being typed are for the whole note.
    whole: bool,
}
impl Cell {
    pub fn key(&self) -> String {
        format!("cell-{}-{}-{}", self.at, self.row, self.col)
    }
}
/// A table as its cells.
pub struct Sheet {
    pub range: Range<usize>,
    indent: String,
    /// The head first. What is between the pipes, trimmed.
    pub rows: Vec<Vec<String>>,
    /// The second line, which says how the columns stand.
    under: Vec<String>,
}
impl Sheet {
    pub fn read(text: &str, range: Range<usize>) -> Self {
        let body = &text[range.clone()];
        let words = |l: &str| cells(l).into_iter().map(|r| l[r].to_owned()).collect();
        let mut rows: Vec<Vec<String>> = body.split('\n').map(words).collect();
        let mut under = rows.remove(1);
        let n = rows
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(under.len());
        under.resize(n, "---".into());
        for row in &mut rows {
            row.resize(n, String::new())
        }
        Self {
            range,
            indent: body[..body.len() - body.trim_start().len()].to_owned(),
            rows,
            under,
        }
    }
    pub fn write(&self) -> String {
        let line = |row: &Vec<String>| format!("| {} |", row.join(" | "));
        let mut lines: Vec<String> = self.rows.iter().map(line).collect();
        lines.insert(1, line(&self.under));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let lines = align(&lines).into_iter();
        let lines: Vec<_> = lines.map(|l| format!("{}{l}", self.indent)).collect();
        lines.join("\n")
    }
    pub fn cols(&self) -> usize {
        self.under.len()
    }
    fn blank(&self) -> Vec<String> {
        vec![String::new(); self.cols()]
    }
    /// The columns of boxes to tick.
    pub fn ticks(&self) -> Vec<bool> {
        (0..self.cols())
            .map(|c| {
                let mut under = self.rows[1..].iter().map(|r| r[c].as_str());
                ticked(&self.rows[0][c], &mut under)
            })
            .collect()
    }
}
/// Whether a column is one of boxes, by its name and what is in it.
pub fn ticked<'a>(head: &str, under: &mut impl Iterator<Item = &'a str>) -> bool {
    const NAMES: [&str; 9] = [
        "done",
        "complete",
        "completed",
        "finished",
        "checked",
        "✓",
        "✔",
        "✅",
        "☑",
    ];
    let head = head.trim_matches(['*', '_', ' ', ':']).to_lowercase();
    NAMES.contains(&head.as_str()) && under.all(|c| c.is_empty() || mark(c, true).is_some())
}
/// Whether a cell is a box, and if it is ticked. Some signs only count in a column that is for them.
pub fn mark(words: &str, column: bool) -> Option<bool> {
    match words {
        "[ ]" | "[]" => Some(false),
        "[x]" | "[X]" => Some(true),
        "" | "☐" | "⬜" if column => Some(false),
        "☑" | "✅" | "✔" | "✓" if column => Some(true),
        _ => None,
    }
}
/// The same box the other way round, in the sign it was written with.
fn turned(words: &str) -> &'static str {
    match words {
        "☐" => "☑",
        "☑" => "☐",
        "⬜" => "✅",
        "✅" => "⬜",
        "✔" | "✓" => "",
        "[x]" | "[X]" => "[ ]",
        _ => "[x]",
    }
}
/// What a cell says, and how that is written between two pipes.
pub fn decode(words: &str) -> String {
    words.replace("\\|", "|")
}
fn encode(words: &str) -> String {
    let words = words.replace(['\n', '\r', '\t'], " ");
    let words = words.trim().replace('|', "\\|");
    // One left open would take the pipe after it along.
    if words.ends_with('\\') && !words.ends_with("\\\\") {
        words + "\\"
    } else {
        words
    }
}
/// Whether this line is between the fences of a block of code.
fn in_code(text: &str, start: usize) -> bool {
    let mut open: Option<&str> = None;
    for line in text[..start].lines() {
        let line = line.trim_start();
        match open {
            Some(tick) if line.starts_with(tick) => open = None,
            Some(_) => {}
            None => {
                open = ["```", "~~~"]
                    .into_iter()
                    .find(|t| line.starts_with(t) && !line[3..].contains(t))
            }
        }
    }
    open.is_some()
}
/// The table this place in a text is in, with the row and the column.
pub fn at(text: &str, i: usize) -> Option<(Range<usize>, usize, usize)> {
    let (a, b) = line_at(text, i);
    if !text[a..b].contains('|') {
        return None;
    }
    let mut top = a;
    while top > 0 {
        let (from, to) = line_at(text, top - 1);
        if !text[from..to].contains('|') {
            break;
        }
        top = from
    }
    if in_code(text, top) {
        return None;
    }
    let lines: Vec<&str> = text[top..]
        .split('\n')
        .take_while(|l| l.contains('|'))
        .collect();
    let (mut k, mut from) = (0, top);
    while k < lines.len() && from <= a {
        let Some(n) = tidy::table(&lines[k..], 0) else {
            from += lines[k].len() + 1;
            k += 1;
            continue;
        };
        let end = from + lines[k..k + n].iter().map(|l| l.len() + 1).sum::<usize>() - 1;
        if a <= end {
            let line = text[from..a].matches('\n').count();
            let row = if line > 1 { line - 1 } else { line.min(n - 2) };
            let all = cells(&text[a..b]);
            let col = all.iter().position(|r| i <= a + r.end);
            let last = cells(lines[k + 1]).len().max(1) - 1;
            return Some((from..end, row, col.unwrap_or(last).min(last)));
        }
        from = end + 1;
        k += n
    }
    None
}
/// Where the words of a cell are.
fn spot(text: &str, table: usize, row: usize, col: usize) -> Range<usize> {
    let mut from = table;
    for _ in 0..if row == 0 { 0 } else { row + 1 } {
        from = (line_at(text, from).1 + 1).min(text.len())
    }
    let (a, b) = line_at(text, from);
    match cells(&text[a..b]).get(col) {
        // Of nothing but air, the first of it.
        Some(r) if r.is_empty() => {
            let air = &text[a..a + r.start];
            let i = a + air.trim_end_matches(' ').len();
            let i = (i + 1).min(a + r.start);
            i..i
        }
        Some(r) => a + r.start..a + r.end,
        None => b..b,
    }
}
/// Where the cursor goes in a cell.
#[derive(Clone, Copy)]
pub enum Edge {
    Start,
    End,
    At(usize),
}
impl State {
    fn typing(&self) -> bool {
        !self.settings.vim || self.vim.mode().typing()
    }
    fn sheet_at(&self, i: usize) -> Option<(Sheet, usize, usize)> {
        let (r, row, col) = at(&self.edit.text, i)?;
        Some((Sheet::read(&self.edit.text, r), row, col))
    }
    /// The words of the open cell as they would be with the cursor out of it.
    pub fn sheet_here(&self) -> Option<(Sheet, usize, usize)> {
        self.sheet_at(self.edit.focus)
    }
    /// Keep the open cell and the note's cursor together. Returns whether something changed.
    pub fn settle_cell(&mut self, tx: &mut Tx) -> bool {
        let on = self.settings.tables
            && !self.reading
            && self.model.page == "editor"
            && self.current.is_some()
            && self.edit.anchor == self.edit.focus;
        let i = self.edit.focus;
        let Some((r, row, col)) = on.then(|| at(&self.edit.text, i)).flatten() else {
            return self.cell.take().is_some();
        };
        let words = spot(&self.edit.text, r.start, row, col);
        if let Some(c) = &mut self.cell
            && (c.at, c.row, c.col) == (r.start, row, col)
            && self.edit.text[words.clone()] == encode(&c.edit.text)
        {
            c.caret = i;
            return false;
        }
        let into = i.clamp(words.start, words.end) - words.start;
        let into = decode(&self.edit.text[words.start..words.start + into]).len();
        self.set_cell(r.start, row, col, Edge::At(into), tx);
        true
    }
    /// Put the cursor in a cell, and that in sight.
    pub fn open_cell(&mut self, at: usize, row: usize, col: usize, edge: Edge, tx: &mut Tx) {
        self.set_cell(at, row, col, edge, tx);
        self.show_cell(tx);
        tx.instant()
    }
    pub fn show_cell(&self, tx: &mut Tx) {
        if let Some(c) = &self.cell {
            tx.scroll_into_view(format!("in-{}", c.key()))
        }
    }
    fn set_cell(&mut self, at: usize, row: usize, col: usize, edge: Edge, tx: &mut Tx) {
        let r = spot(&self.edit.text, at, row, col);
        if !self.settings.tables {
            self.cell = None;
            return self.edit.set_caret(r.start);
        }
        let words = decode(&self.edit.text[r]);
        let mut edit = TextEdit::new(&words);
        edit.set_caret(match edge {
            Edge::Start => 0,
            Edge::End => words.len(),
            Edge::At(i) => words.floor_char_boundary(i.min(words.len())),
        });
        self.vim.part();
        self.cell = Some(Cell {
            at,
            row,
            col,
            edit,
            caret: 0,
            wrote: None,
            whole: false,
        });
        self.rest_in_cell(true);
        self.point_at_cell();
        let key = self.cell.as_ref().map(Cell::key).unwrap_or_default();
        tx.focus_when_shown(key, false)
    }
    /// The note's cursor goes where the cell's is.
    fn point_at_cell(&mut self) {
        let Some(c) = &mut self.cell else { return };
        let r = spot(&self.edit.text, c.at, c.row, c.col);
        let into = c.edit.text[..c.edit.focus.min(c.edit.text.len())].replace('|', "\\|");
        c.caret = self
            .edit
            .text
            .floor_char_boundary((r.start + into.len()).min(r.end));
        self.edit.set_caret(c.caret)
    }
    /// In Normal mode the cursor stands on a letter that can be seen.
    pub fn rest_in_cell(&mut self, on: bool) -> bool {
        use unicode_segmentation::UnicodeSegmentation;
        let normal = self.settings.vim && self.vim.mode() == Mode::Normal;
        let p = self.palette();
        let Some(c) = self.cell.as_mut().filter(|_| normal) else {
            return false;
        };
        let (t, was) = (&c.edit.text, c.edit.focus);
        if c.edit.anchor != was || t.is_empty() {
            return false;
        }
        let hidden = editor::hidden(t, p);
        let seen: Vec<usize> = t
            .grapheme_indices(true)
            .map(|g| g.0)
            .filter(|i| !hidden.iter().any(|r| r.contains(i)))
            .collect();
        let after = seen.iter().find(|i| **i >= was);
        let before = seen.iter().rfind(|i| **i <= was);
        let to = if on {
            after.or(before)
        } else {
            before.or(after)
        };
        let to = *to.unwrap_or(&0);
        if to != was {
            c.edit.set_caret(to)
        }
        to != was
    }
    /// Put what the cell says into the note.
    pub fn sync_cell(&mut self, tx: &mut Tx) {
        let Some(c) = &mut self.cell else { return };
        if c.edit.text.contains(['\n', '\r']) {
            let words = c.edit.text.replace(['\n', '\r'], " ");
            let words = words.trim_end().to_owned();
            let i = words.floor_char_boundary(c.edit.focus.min(words.len()));
            c.edit = TextEdit::new(&words);
            c.edit.set_caret(i)
        }
        let (row, col, words) = (c.row, c.col, encode(&c.edit.text));
        let Some((r, ..)) = at(&self.edit.text, c.at) else {
            return;
        };
        let mut sheet = Sheet::read(&self.edit.text, r.clone());
        match sheet.rows.get_mut(row).and_then(|r| r.get_mut(col)) {
            Some(cell) if *cell != words => *cell = words,
            _ => return self.point_at_cell(),
        }
        // What this visit wrote before goes first, so that all of it is one step.
        let base = match c.wrote.take() {
            Some((base, after)) if after == self.edit.text => {
                self.edit.undo();
                if self.edit.text != base {
                    self.edit.redo()
                }
                self.edit.text.clone()
            }
            _ => self.edit.text.clone(),
        };
        let Some((was, ..)) = at(&base, r.start) else {
            return;
        };
        let new = format!(
            "{}{}{}",
            &base[..was.start],
            sheet.write(),
            &base[was.end..]
        );
        self.write_note(&new, r.start, tx);
        if let Some(c) = &mut self.cell {
            c.wrote = (new != base).then_some((base, new))
        }
        self.point_at_cell()
    }
    /// Change the note's text as a step of its own, whatever was typed before it.
    fn write_note(&mut self, new: &str, caret: usize, tx: &mut Tx) {
        if new == self.edit.text {
            return self.edit.set_caret(caret);
        }
        let mut edit = std::mem::take(&mut self.edit);
        edit.undo_group(|edit| {
            let (head, was, now) = differs(&edit.text, new);
            edit.set_selection(head, was);
            edit.insert(&new[head..now])
        });
        edit.set_caret(new.floor_char_boundary(caret.min(new.len())));
        self.edit = edit;
        self.changed(tx)
    }
    /// Write a table back, with the cursor in one of its cells.
    fn write_sheet(&mut self, sheet: &Sheet, to: (usize, usize, Edge), tx: &mut Tx) {
        let r = sheet.range.clone();
        let text = &self.edit.text;
        let new = format!("{}{}{}", &text[..r.start], sheet.write(), &text[r.end..]);
        self.write_note(&new, r.start, tx);
        self.open_cell(r.start, to.0, to.1, to.2, tx)
    }
    /// Change one cell from outside, and leave the cursor where it is.
    pub fn write_cell(&mut self, i: usize, words: &str, tx: &mut Tx) {
        let Some((mut sheet, row, col)) = self.sheet_at(i) else {
            return;
        };
        sheet.rows[row][col] = words.to_owned();
        let (r, caret) = (sheet.range.clone(), self.edit.focus);
        let here = at(&self.edit.text, caret).filter(|h| h.0 == r);
        let new = sheet.write();
        let (was, now) = (r.len(), new.len());
        let text = &self.edit.text;
        let new = format!("{}{new}{}", &text[..r.start], &text[r.end..]);
        let caret = match here {
            Some((_, row, col)) => spot(&new, r.start, row, col).start,
            None if caret >= r.end => caret - was + now,
            None => caret,
        };
        self.write_note(&new, caret, tx);
        if let Some(c) = &mut self.cell {
            c.wrote = None;
            // It may be the one that changed.
            let words = decode(&new[spot(&new, c.at, c.row, c.col)]);
            if encode(&words) != encode(&c.edit.text) {
                c.edit = TextEdit::new(&words)
            }
            self.point_at_cell()
        }
    }
    /// Tick a box, or take the tick out.
    pub fn tick(&mut self, i: usize, tx: &mut Tx) {
        let Some((sheet, row, col)) = self.sheet_at(i) else {
            return;
        };
        self.write_cell(i, turned(&sheet.rows[row][col]), tx);
        tx.instant()
    }
    /// Tick the box in the row of the cursor. Returns whether the cursor is in a table.
    pub fn tick_row(&mut self, tx: &mut Tx) -> bool {
        let Some((sheet, row, col)) = self.sheet_here() else {
            return false;
        };
        let ticks = sheet.ticks();
        let is = |c: &usize| row > 0 && mark(&sheet.rows[row][*c], ticks[*c]).is_some();
        let Some(c) = Some(col).filter(is).or((0..sheet.cols()).find(is)) else {
            self.notify("This row has no box. Add a Done column first", tx);
            return true;
        };
        let i = spot(&self.edit.text, sheet.range.start, row, c).start;
        self.tick(i, tx);
        true
    }
    /// The open cell is a box, or a bar.
    fn cell_sign(&self) -> (bool, bool) {
        let Some((c, (sheet, ..))) = self.cell.as_ref().zip(self.sheet_here()) else {
            return (false, false);
        };
        let Some(words) = sheet.rows.get(c.row).and_then(|r| r.get(c.col)) else {
            return (false, false);
        };
        let tick = c.row > 0 && mark(words, sheet.ticks()[c.col]).is_some();
        (tick, c.row > 0 && bars::read(words).is_some())
    }
    /// Run something on the open cell as if it were the whole note.
    pub fn in_cell<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(mut c) = self.cell.take() else {
            return f(self);
        };
        std::mem::swap(&mut self.edit, &mut c.edit);
        let folds = (
            std::mem::take(&mut self.folds),
            std::mem::take(&mut self.vim.folds),
        );
        let was = (self.dirty, self.touched);
        let out = f(self);
        (self.dirty, self.touched) = was;
        (self.folds, self.vim.folds) = folds;
        std::mem::swap(&mut self.edit, &mut c.edit);
        self.cell = Some(c);
        out
    }
    /// The next cell, or the one before. Past the last one there can be a new row.
    fn step_cell(&mut self, on: bool, more: bool, tx: &mut Tx) {
        let (Some(c), Some((sheet, ..))) = (&self.cell, self.sheet_here()) else {
            return;
        };
        let (at, n) = (c.at, sheet.cols());
        let i = c.row * n + c.col;
        if !on {
            match i.checked_sub(1) {
                Some(i) => self.open_cell(at, i / n, i % n, Edge::End, tx),
                None => self.leave_table(false, tx),
            }
        } else if (i + 1) / n < sheet.rows.len() {
            self.open_cell(at, (i + 1) / n, (i + 1) % n, Edge::Start, tx)
        } else if more {
            self.table_do("row-under", tx)
        }
    }
    fn rows_down(&mut self, by: isize, tx: &mut Tx) {
        let (Some(c), Some((sheet, ..))) = (&self.cell, self.sheet_here()) else {
            return;
        };
        let to = c.row as isize + by;
        if to < 0 && c.row == 0 {
            return self.leave_table(false, tx);
        }
        if to >= sheet.rows.len() as isize && c.row + 1 == sheet.rows.len() {
            return self.leave_table(true, tx);
        }
        let row = to.clamp(0, sheet.rows.len() as isize - 1) as usize;
        let edge = Edge::At(c.edit.focus);
        self.open_cell(c.at, row, c.col, edge, tx)
    }
    /// To the line over the table or the one under it, which is made when there is none.
    fn leave_table(&mut self, under: bool, tx: &mut Tx) {
        let Some((sheet, ..)) = self.sheet_here() else {
            return;
        };
        let r = sheet.range;
        if under {
            if r.end == self.edit.text.len() {
                let new = format!("{}\n", self.edit.text);
                self.write_note(&new, new.len(), tx)
            } else {
                self.edit.set_caret(lead(&self.edit.text, r.end + 1))
            }
        } else if r.start > 0 {
            let i = line_at(&self.edit.text, r.start - 1).0;
            self.edit.set_caret(lead(&self.edit.text, i))
        } else {
            if self.named_by_file() {
                tx.focus("title", false)
            }
            return;
        }
        self.vim.part();
        self.cell = None;
        tx.focus("editor", false);
        tx.scroll_into_view("cursor");
        tx.instant()
    }
    /// Return while typing: down, into a new row, or out of the table from an empty one.
    fn enter_in_cell(&mut self, tx: &mut Tx) {
        let Some((mut sheet, row, col)) = self.sheet_here() else {
            return;
        };
        let line = &sheet.rows[row];
        // Somebody wrote the second line of a table by hand, which is there already.
        let dashes = |c: &String| c.len() > 1 && c.trim_matches([':', '-']).is_empty();
        if row == 1 && line.iter().any(dashes) && line.iter().all(|c| c.is_empty() || dashes(c)) {
            sheet.rows[1] = sheet.blank();
            return self.write_sheet(&sheet, (1, 0, Edge::Start), tx);
        }
        let last = row + 1 == sheet.rows.len();
        if last && row > 1 && line.iter().all(String::is_empty) {
            sheet.rows.pop();
            self.write_sheet(&sheet, (row - 1, col, Edge::End), tx);
            self.leave_table(true, tx)
        } else if last {
            self.table_do("row-under", tx)
        } else {
            self.rows_down(1, tx)
        }
    }
    fn undo_in_cell(&mut self, again: bool, tx: &mut Tx) {
        let Some(c) = self.cell.take() else { return };
        let was = self.edit.text.clone();
        if again {
            self.edit.redo()
        } else {
            self.edit.undo()
        }
        let i = self.edit.range().0;
        self.edit.set_caret(i);
        if self.edit.text != was {
            self.changed(tx)
        }
        // What is over the table is as it was, so this is still the same one.
        let same = self.edit.text.get(..c.at) == Some(&was[..c.at]);
        let still = at(&self.edit.text, c.at.min(self.edit.text.len())).filter(|_| same);
        match still.map(|r| Sheet::read(&self.edit.text, r.0)) {
            Some(sheet) if c.col < sheet.cols() => {
                let row = c.row.min(sheet.rows.len() - 1);
                self.open_cell(c.at, row, c.col, Edge::At(c.edit.focus), tx)
            }
            _ => {
                self.settle_cell(tx);
            }
        }
    }
    /// A key in the open cell.
    pub fn cell_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.in_cell(|s| s.mapped(e, true, tx)) {
            self.sync_cell(tx);
            return true;
        }
        let e = &os::settle(self, e);
        let held = e.mods.cmd || matches!(e.key, Key::Command(_));
        let shift = e.mods.shift;
        if e.is_command('z') || e.is_command('y') && !os::mac() {
            self.undo_in_cell(shift || e.is_command('y'), tx);
            return true;
        }
        if held && !shift {
            let marks = [('b', "**"), ('i', "*"), ('e', "`")];
            if let Some((_, m)) = marks.iter().find(|m| e.is_command(m.0)) {
                if let Some(c) = &mut self.cell {
                    editor::wrap(&mut c.edit, m)
                }
                if self.settings.vim && !self.vim.insert {
                    self.vim.reset(false)
                }
                self.sync_cell(tx);
                return true;
            }
        }
        self.nested = true;
        let done = workspace::note_keys(self, e, tx);
        self.nested = false;
        if done {
            return true;
        }
        if held {
            return false;
        }
        let (typing, ready) = (self.typing(), self.vim.ready());
        let (tick, bar) = self.cell_sign();
        let Some(c) = &self.cell else { return false };
        let (len, at_cell) = (c.edit.text.len(), c.edit.focus);
        let alone = c.edit.anchor == c.edit.focus;
        let normal = !typing && self.vim.mode() == Mode::Normal;
        if typing || normal && ready {
            let n = self.vim.pending().parse::<isize>().unwrap_or(1);
            let count = |s: &mut Self| s.vim.drop_pending();
            match &e.key {
                Key::Tab => {
                    count(self);
                    self.step_cell(!shift, typing, tx);
                    return true;
                }
                Key::Up | Key::Down if e.mods.alt => {
                    self.table_do(
                        if e.key == Key::Up {
                            "row-up"
                        } else {
                            "row-down"
                        },
                        tx,
                    );
                    return true;
                }
                Key::Up | Key::Down if !shift && !e.mods.ctrl => {
                    count(self);
                    self.rows_down(if e.key == Key::Up { -n } else { n }, tx);
                    return true;
                }
                Key::Enter if typing => {
                    self.enter_in_cell(tx);
                    return true;
                }
                Key::Enter if !tick && !bar => {
                    count(self);
                    self.rows_down(n, tx);
                    return true;
                }
                Key::Escape if !self.settings.vim => {
                    self.leave_table(true, tx);
                    return true;
                }
                _ => {}
            }
            let text = text_key(e);
            if tick {
                let clear = matches!(e.key, Key::Backspace | Key::Delete);
                if e.key == Key::Enter || text == Some(" ") || normal && text == Some("x") {
                    self.tick(self.edit.focus, tx);
                    return true;
                }
                if typing && clear && len > 0 {
                    self.write_cell(self.edit.focus, "", tx);
                    return true;
                }
                // Words can go where there is no tick yet.
                if typing && text.is_some() && len > 0 {
                    return true;
                }
            }
            if bar {
                let i = self.edit.focus;
                match (text, &e.key) {
                    (Some("+" | "="), _) => self.step_bar(i, 1, tx),
                    (Some("-" | "_"), _) => self.step_bar(i, -1, tx),
                    (_, Key::Enter) | (Some(" "), _) => self.open_bar(i, None, tx),
                    (Some(d), _) if typing && d.parse::<u8>().is_ok() => {
                        self.open_bar(i, Some(d), tx)
                    }
                    (_, Key::Backspace) if typing => self.open_bar(i, None, tx),
                    (Some("x"), _) | (_, Key::Delete) => self.write_cell(i, "", tx),
                    (Some(_), _) if typing => {}
                    _ => return self.cell_letter(e, typing, normal, ready, tx),
                }
                return true;
            }
            if typing && alone {
                match &e.key {
                    Key::Left if at_cell == 0 && !shift && !e.mods.alt => {
                        self.step_cell(false, false, tx);
                        return true;
                    }
                    Key::Right if at_cell == len && !shift && !e.mods.alt => {
                        self.step_cell(true, false, tx);
                        return true;
                    }
                    Key::Backspace if at_cell == 0 => {
                        let Some((sheet, row, col)) = self.sheet_here() else {
                            return true;
                        };
                        if row > 0 && col == 0 && sheet.rows[row].iter().all(String::is_empty) {
                            self.drop_row(sheet, row, tx)
                        }
                        return true;
                    }
                    // What parts the cells in the file goes to the next one here.
                    Key::Text(t) if t == "|" => {
                        let Some(c) = &mut self.cell else { return true };
                        if c.edit.text[..at_cell].ends_with('\\') {
                            c.edit.set_selection(at_cell - 1, at_cell);
                            c.edit.insert("|");
                            self.sync_cell(tx)
                        } else if len > 0 {
                            self.step_cell(true, false, tx)
                        }
                        return true;
                    }
                    _ => {}
                }
            }
        }
        self.cell_letter(e, typing, normal, ready, tx)
    }
    /// Letters: rows for some of Vim's, the whole note for others, and the cell for the rest.
    fn cell_letter(
        &mut self,
        e: &KeyEvent,
        typing: bool,
        normal: bool,
        ready: bool,
        tx: &mut Tx,
    ) -> bool {
        if !self.settings.vim {
            return false;
        }
        let key = match &e.key {
            Key::Text(t) => t.as_str(),
            _ => "",
        };
        let pending = self.vim.pending();
        if normal && ready && !e.mods.ctrl {
            let n = pending.parse::<isize>().unwrap_or(1);
            match key {
                "j" | "k" => {
                    self.vim.drop_pending();
                    self.rows_down(if key == "j" { n } else { -n }, tx);
                    return true;
                }
                "o" | "O" => {
                    self.vim.drop_pending();
                    self.vim.reset(false);
                    self.table_do(if key == "o" { "row-under" } else { "row-over" }, tx);
                    return true;
                }
                "p" | "P" if self.paste_rows(key == "P", tx) => return true,
                "u" => {
                    self.undo_in_cell(false, tx);
                    return true;
                }
                // Rows aren't joined or indented.
                "J" | ">" | "<" => return true,
                _ => {}
            }
        }
        if normal && e.mods.ctrl && key == "r" {
            self.undo_in_cell(true, tx);
            return true;
        }
        // `dd` and `yy` are about the row.
        let op = pending.trim_matches(|c: char| c.is_ascii_digit());
        if normal && !ready && matches!(op, "d" | "y") {
            if key == op {
                let digits: String = pending.chars().filter(char::is_ascii_digit).collect();
                let n = digits.parse().unwrap_or(1);
                self.vim.drop_pending();
                self.take_rows(n, op == "d", tx);
                return true;
            }
            if matches!(key, "j" | "k") {
                self.vim.drop_pending();
                return true;
            }
        }
        if normal && ready {
            let whole = e.mods.ctrl
                || matches!(
                    key,
                    "g" | "G"
                        | "z"
                        | "Z"
                        | "/"
                        | "?"
                        | "n"
                        | "N"
                        | "*"
                        | "#"
                        | ":"
                        | "{"
                        | "}"
                        | "("
                        | ")"
                        | "["
                        | "]"
                        | "H"
                        | "L"
                        | "M"
                        | "V"
                        | "m"
                        | "'"
                        | "`"
                        | "@"
                        | " "
                );
            if let Some(c) = &mut self.cell {
                c.whole = whole
            }
        }
        if !typing && self.cell.as_ref().is_some_and(|c| c.whole) {
            self.show_folds();
            let done = vim::key(self, e, tx);
            if self.vim.mode() != Mode::Command && self.vim.ready() {
                if let Some(c) = &mut self.cell {
                    c.whole = false
                }
                if self.settle_cell(tx) {
                    self.show_cell(tx)
                }
            }
            return done;
        }
        let look = |s: &Self| {
            let c = s.cell.as_ref();
            c.map(|c| (c.edit.text.clone(), c.edit.anchor, c.edit.focus))
        };
        let was = look(self);
        let done = self.in_cell(|s| vim::key(s, e, tx));
        if !done {
            return false;
        }
        let at = |x: &Option<(String, usize, usize)>| x.as_ref().map_or(0, |x| x.2);
        let on = at(&look(self)) >= at(&was);
        self.rest_in_cell(on);
        let now = look(self);
        if now.as_ref().map(|x| &x.0) != was.as_ref().map(|x| &x.0) {
            self.sync_cell(tx)
        } else {
            self.point_at_cell()
        }
        // A step that went nowhere goes to the next cell, and so does one past the last word.
        let past = matches!(key, "w" | "W")
            && now.as_ref().is_some_and(|(t, _, i)| {
                let last = t[*i..].chars().nth(1).is_none();
                last && t[..*i].ends_with(|c: char| !c.is_whitespace())
            });
        if normal && ready && (now == was || past) && !e.mods.ctrl {
            let on = match (&e.key, key) {
                (Key::Right, _) | (_, "l" | "w" | "e" | "W" | "E") => true,
                (Key::Left | Key::Backspace, _) | (_, "h" | "b" | "B") => false,
                _ => return true,
            };
            self.step_cell(on, false, tx)
        }
        tx.instant();
        true
    }
    fn drop_row(&mut self, mut sheet: Sheet, row: usize, tx: &mut Tx) {
        sheet.rows.remove(row);
        let to = (row - 1, sheet.cols() - 1, Edge::End);
        self.write_sheet(&sheet, to, tx)
    }
    /// Copy rows, and take them out as well.
    fn take_rows(&mut self, n: usize, out: bool, tx: &mut Tx) {
        let Some((mut sheet, row, col)) = self.sheet_here() else {
            return;
        };
        let end = (row + n).min(sheet.rows.len());
        let line = |r: &Vec<String>| format!("| {} |\n", r.join(" | "));
        let words: String = sheet.rows[row..end].iter().map(line).collect();
        self.vim.keep_lines(&words, !out);
        if !out {
            return;
        }
        if row == 0 {
            // Without its head it is no table, so that is only emptied.
            if sheet.rows.len() > 1 {
                sheet.rows[0] = sheet.blank();
                return self.write_sheet(&sheet, (0, col, Edge::Start), tx);
            }
            return self.table_do("table-delete", tx);
        }
        sheet.rows.drain(row..end);
        let to = row.min(sheet.rows.len() - 1);
        self.write_sheet(&sheet, (to, col, Edge::Start), tx)
    }
    /// Put rows that were copied under this one, or over it. Returns whether there were any.
    fn paste_rows(&mut self, over: bool, tx: &mut Tx) -> bool {
        let Some(words) = self.vim.kept_lines() else {
            return false;
        };
        let lines: Vec<&str> = words.lines().collect();
        if lines.is_empty() || !lines.iter().all(|l| l.trim_start().starts_with('|')) {
            return false;
        }
        let Some((mut sheet, row, col)) = self.sheet_here() else {
            return false;
        };
        self.vim.drop_pending();
        let to = if over { row.max(1) } else { row + 1 };
        let n = sheet.cols();
        for (i, l) in lines.iter().enumerate() {
            let mut line: Vec<_> = cells(l).into_iter().map(|r| l[r].to_owned()).collect();
            line.resize(n, String::new());
            sheet.rows.insert(to + i, line)
        }
        self.write_sheet(&sheet, (to, col, Edge::Start), tx);
        true
    }
    /// Rows and columns from somewhere else, such as a spreadsheet, fill the cells from here on.
    pub fn paste_cells(&mut self, words: &str, tx: &mut Tx) -> bool {
        let words = words.trim_end_matches(['\n', '\r']);
        if !words.contains(['\n', '\t']) {
            return false;
        }
        let Some((mut sheet, row, col)) = self.sheet_here() else {
            return false;
        };
        let lines: Vec<Vec<String>> = words
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.split('\t').map(encode).collect())
            .collect();
        let wide = lines.iter().map(Vec::len).max().unwrap_or(0);
        while sheet.cols() < col + wide {
            sheet.under.push("---".into());
            for r in &mut sheet.rows {
                r.push(String::new())
            }
        }
        while sheet.rows.len() < row + lines.len() {
            let blank = sheet.blank();
            sheet.rows.push(blank)
        }
        let mut to = (row, col);
        for (y, line) in lines.into_iter().enumerate() {
            for (x, words) in line.into_iter().enumerate() {
                to = (row + y, col + x);
                sheet.rows[to.0][to.1] = words
            }
        }
        self.write_sheet(&sheet, (to.0, to.1, Edge::End), tx);
        true
    }
    /// What can be done to the table the cursor is in.
    pub fn table_do(&mut self, what: &str, tx: &mut Tx) {
        let Some((mut sheet, row, col)) = self.sheet_here() else {
            return self.notify("Put the cursor in a table first", tx);
        };
        let (n, high) = (sheet.cols(), sheet.rows.len());
        let mut to = (row, col, Edge::Start);
        match what {
            "row-under" | "row-over" => {
                let i = if what == "row-over" {
                    row.max(1)
                } else {
                    row + 1
                };
                let blank = sheet.blank();
                sheet.rows.insert(i, blank);
                to = (i, 0, Edge::Start)
            }
            "row-end" => {
                let blank = sheet.blank();
                sheet.rows.push(blank);
                to = (high, 0, Edge::Start)
            }
            "row-delete" if row > 0 => {
                sheet.rows.remove(row);
                to.0 = row.min(high - 2)
            }
            "row-delete" => return self.notify("The head of a table stays", tx),
            "row-up" if row > 1 => {
                sheet.rows.swap(row, row - 1);
                to.0 = row - 1
            }
            "row-down" if row > 0 && row + 1 < high => {
                sheet.rows.swap(row, row + 1);
                to.0 = row + 1
            }
            "column-after" | "column-end" | "column-done" => {
                if what == "column-done"
                    && let Some(c) = sheet.ticks().iter().position(|t| *t)
                {
                    return self.open_cell(
                        sheet.range.start,
                        row.max(1).min(high - 1),
                        c,
                        to.2,
                        tx,
                    );
                }
                let done = what == "column-done";
                let i = if what == "column-after" { col + 1 } else { n };
                sheet
                    .under
                    .insert(i, if done { ":-:" } else { "---" }.into());
                for (y, r) in sheet.rows.iter_mut().enumerate() {
                    r.insert(i, if done && y == 0 { "Done" } else { "" }.into())
                }
                to = (if done { row } else { 0 }, i, Edge::Start)
            }
            "column-delete" if n > 1 => {
                sheet.under.remove(col);
                for r in &mut sheet.rows {
                    r.remove(col);
                }
                to.1 = col.min(n - 2)
            }
            "column-delete" | "table-delete" => {
                let (r, text) = (sheet.range, &self.edit.text);
                let new = format!("{}{}", &text[..r.start], &text[r.end..]);
                self.cell = None;
                self.write_note(&new, r.start, tx);
                return tx.focus("editor", false);
            }
            "column-left" if col > 0 => {
                sheet.under.swap(col, col - 1);
                for r in &mut sheet.rows {
                    r.swap(col, col - 1)
                }
                to.1 = col - 1
            }
            "column-right" if col + 1 < n => {
                sheet.under.swap(col, col + 1);
                for r in &mut sheet.rows {
                    r.swap(col, col + 1)
                }
                to.1 = col + 1
            }
            "column-align" => {
                let c = &sheet.under[col];
                let next = match (c.starts_with(':'), c.ends_with(':')) {
                    (true, true) => "--:",
                    (false, true) => ":--",
                    _ => ":-:",
                };
                sheet.under[col] = next.into();
                to.2 = Edge::At(self.cell.as_ref().map_or(0, |c| c.edit.focus))
            }
            _ => return,
        }
        self.write_sheet(&sheet, to, tx)
    }
    /// A new table under the cursor's line, with its first name ready to be typed over.
    pub fn insert_table(&mut self, tx: &mut Tx) {
        if self.model.page != "editor" || self.reading {
            return self.notify("Open a note to write in first", tx);
        }
        self.panel.clear();
        if self.sheet_here().is_some() {
            return self.table_do("row-under", tx);
        }
        let new = "| Name | Notes | Done |\n| --- | --- | :-: |\n|  |  |  |\n|  |  |  |";
        let start = self.put_table(new, tx);
        if self.settings.vim {
            self.vim.reset(false)
        }
        self.open_cell(start, 0, 0, Edge::Start, tx);
        if let Some(c) = &mut self.cell {
            c.edit.set_selection(0, c.edit.text.len())
        }
    }
    fn put_table(&mut self, table: &str, tx: &mut Tx) -> usize {
        let text = &self.edit.text;
        let (a, b) = line_at(text, self.edit.focus);
        let empty = text[a..b].trim().is_empty();
        let from = if empty { a } else { b };
        let over = match (empty, a > 0 && !text[..a].ends_with("\n\n")) {
            (false, _) => "\n\n",
            (true, true) => "\n",
            (true, false) => "",
        };
        let under = match &text[b..] {
            "" => "\n",
            t if t == "\n" || t.starts_with("\n\n") => "",
            _ => "\n",
        };
        let end = Sheet::read(table, 0..table.len()).write();
        let start = from + over.len();
        let new = format!("{}{over}{end}{under}{}", &text[..from], &text[b..]);
        self.write_note(&new, start, tx);
        start
    }
    /// Keys while typing beside a table: it is gone into from the line over it and the one under it, and
    /// begun with Return.
    pub fn near_table(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let i = self.edit.focus;
        let plain = !e.mods.shift && !e.mods.alt && !e.mods.cmd && !e.mods.ctrl;
        if !plain || !self.settings.tables || self.edit.anchor != i {
            return false;
        }
        if e.key == Key::Enter {
            return self.begin_table(tx);
        }
        let (a, b) = line_at(&self.edit.text, i);
        let over = a.checked_sub(1);
        let under = (b < self.edit.text.len()).then_some(b + 1);
        let first = i <= lead(&self.edit.text, i);
        let to = match e.key {
            Key::Up => over,
            Key::Left | Key::Backspace if first => over,
            Key::Down => under,
            Key::Right | Key::Delete if i == b => under,
            _ => None,
        };
        // A line that wraps is walked through first.
        let wraps = (b - a) as f32 * self.settings.size * 0.45 > self.column.get();
        if matches!(e.key, Key::Up | Key::Down) && wraps {
            return false;
        }
        let Some((r, row, _)) = to.and_then(|i| at(&self.edit.text, i)) else {
            return false;
        };
        let sheet = Sheet::read(&self.edit.text, r.clone());
        if e.key == Key::Backspace && a == b && b < self.edit.text.len() {
            // An empty line under a table goes.
            let new = format!("{}{}", &self.edit.text[..a], &self.edit.text[b + 1..]);
            self.write_note(&new, r.start, tx)
        }
        let (row, col, edge) = match e.key {
            Key::Left | Key::Backspace => (row, sheet.cols() - 1, Edge::End),
            _ => (row, 0, Edge::Start),
        };
        self.open_cell(r.start, row, col, edge, tx);
        true
    }
    /// The field has no place for what is hidden, so a press on the line over a table seems to be at the end of
    /// it. One under a table that ends the note goes to a line of its own there.
    pub fn beside_table(&mut self, i: usize, y: f32, tx: &mut Tx) -> bool {
        let Some((r, ..)) = at(&self.edit.text, i).filter(|_| self.settings.tables) else {
            return false;
        };
        if r.start > 0 {
            self.edit.set_caret(r.start - 1);
            self.cell = None
        }
        if r.end == self.edit.text.len() {
            tx.read_layout(
                format!("table-{}", r.start),
                move |s: &mut State, rect, tx| {
                    if rect.is_some_and(|t| y > t[1] + t[3]) && s.edit.text.len() == r.end {
                        s.cell = None;
                        let new = format!("{}\n", s.edit.text);
                        s.write_note(&new, new.len(), tx)
                    }
                },
            )
        }
        true
    }
    /// The same for a cursor that the field itself moved.
    pub fn came_beside(&mut self) {
        let i = self.edit.focus;
        if std::mem::take(&mut self.loose)
            && self.cell.is_none()
            && self.settings.tables
            && self.edit.anchor == i
            && let Some((r, ..)) = at(&self.edit.text, i).filter(|r| r.0.start > 0)
        {
            self.edit.set_caret(r.start - 1)
        }
    }
    /// Return after a line such as `| a | b |` makes it the head of a table.
    pub fn begin_table(&mut self, tx: &mut Tx) -> bool {
        let text = &self.edit.text;
        let (i, (a, b)) = (self.edit.focus, line_at(text, self.edit.focus));
        let line = text[a..b].trim();
        let next = text[b..].strip_prefix('\n').and_then(|t| t.lines().next());
        let over = a > 0 && text[line_at(text, a - 1).0..a].contains('|');
        let head = cells(line);
        if !self.settings.tables
            || self.edit.anchor != i
            || i < a + text[a..b].trim_end().len()
            || line.len() < 3
            || !line.starts_with('|')
            || !line.ends_with('|')
            || head.len() < 2
            || head.iter().all(|r| r.is_empty())
            || over
            || next.is_some_and(|l| l.contains('|'))
            || in_code(text, a)
        {
            return false;
        }
        let table = format!(
            "{line}\n|{}\n|{}",
            " --- |".repeat(head.len()),
            "  |".repeat(head.len())
        );
        let table = Sheet::read(&table, 0..table.len()).write();
        let new = format!("{}{table}{}", &text[..a], &text[b..]);
        self.write_note(&new, a, tx);
        self.open_cell(a, 1, 0, Edge::Start, tx);
        true
    }
}
/// Where two texts begin to differ, and where that ends in each.
pub fn differs(old: &str, new: &str) -> (usize, usize, usize) {
    let same = |a: &mut dyn Iterator<Item = (char, char)>| {
        a.take_while(|(a, b)| a == b)
            .map(|c| c.0.len_utf8())
            .sum::<usize>()
    };
    let head = same(&mut old.chars().zip(new.chars()));
    let tail = same(&mut old[head..].chars().rev().zip(new[head..].chars().rev()));
    (head, old.len() - tail, new.len() - tail)
}
