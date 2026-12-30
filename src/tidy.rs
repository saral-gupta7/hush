//! Formats a note: lists nested by the marker they belong to and numbered in order, tables with their
//! columns lined up, one blank line where one is due. Words are never changed, and code, front matter,
//! HTML and math are left as they are.
use super::*;
use regex::Regex;
use unicode_width::UnicodeWidthStr;

/// A list item: its marker, the space after it, a task's box, and its words.
static ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<mark>[-*+]|(?P<n>\d{1,9})(?P<dot>[.)]))(?:(?P<gap>[ \t]+)(?P<rest>.*))?$")
        .unwrap()
});
static BOX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[([^\]]?)\](?:\s+(.*))?$").unwrap());
/// Between the pipes of a table's second line.
static DASHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^:?-+:?$").unwrap());
/// Tables wider than this keep their cells close, since lining them up would only add space.
const WIDE: usize = 110;
const TAB: usize = 4;

/// The whole note, formatted. Formatting it again changes nothing.
pub fn tidy(src: &str) -> String {
    let mut out = draft(src);
    for _ in 0..3 {
        let next = draft(&out);
        if next == out {
            break;
        }
        out = next
    }
    // Whatever happens, every word has to come out the way it went in.
    let words = |s: &str| -> Vec<char> {
        s.chars()
            .filter(|c| c.is_alphabetic())
            .flat_map(char::to_lowercase)
            .collect()
    };
    if words(&out) == words(src) {
        out
    } else {
        src.to_owned()
    }
}
pub fn draft(src: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let (front, body) = src.split_at(front_matter(&src));
    let lines: Vec<&str> = body.lines().collect();
    let mut out = block(&lines);
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let blank = lines.first().is_some_and(|l| l.trim().is_empty());
    let mut text = front.to_owned();
    if blank && !front.is_empty() && !out.is_empty() {
        text += "\n"
    }
    text += &out.join("\n");
    // A title waiting for its words keeps the space they go after, and the line under it.
    if !text.is_empty() && !text.ends_with('\n') {
        text += "\n"
    }
    if src.starts_with("# ") && src.trim_end().trim_end_matches('#').is_empty() {
        return src;
    }
    text
}
/// How long the YAML at the top is.
fn front_matter(src: &str) -> usize {
    let Some(rest) = src.strip_prefix("---\n") else {
        return 0;
    };
    let mut at = 4;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        if matches!(line.trim_end(), "---" | "...") {
            return at;
        }
    }
    0
}
/// A line's own indent in columns, and the rest of it.
fn indent(line: &str) -> (usize, &str) {
    let mut wide = 0;
    for (i, c) in line.char_indices() {
        match c {
            ' ' => wide += 1,
            '\t' => wide += TAB - wide % TAB,
            _ => return (wide, &line[i..]),
        }
    }
    (wide, "")
}
/// Take up to this many columns of indent off a line.
fn outdent(line: &str, by: usize) -> String {
    let (wide, rest) = indent(line);
    " ".repeat(wide.saturating_sub(by)) + rest
}
/// The open list items around a line, outermost first.
struct Item {
    /// The column of its marker, and where its words begin, before and after.
    mark: usize,
    from: usize,
    to: usize,
}
/// The numbers of a list at one depth.
#[derive(Clone, Copy)]
struct Count {
    dot: u8,
    next: u64,
    /// What the last item said, and whether the list is counted at all.
    said: u64,
    on: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Blank,
    Text,
    Item,
    /// Wants a blank line on both sides.
    Apart,
    /// Left as it is.
    Raw,
}
struct Out {
    lines: Vec<String>,
    last: Kind,
}
impl Out {
    fn push(&mut self, kind: Kind, line: String) {
        let apart = self.last == Kind::Apart || kind == Kind::Apart;
        if apart && self.last != Kind::Blank && !self.lines.is_empty() {
            self.lines.push(String::new())
        }
        self.lines.push(line);
        self.last = kind
    }
    fn blank(&mut self) {
        if self.last != Kind::Blank {
            self.lines.push(String::new())
        }
        self.last = Kind::Blank
    }
    /// Lines that belong together, as one block.
    fn all(&mut self, kind: Kind, lines: Vec<String>) {
        for (i, line) in lines.into_iter().enumerate() {
            if i == 0 {
                self.push(kind, line)
            } else {
                self.lines.push(line)
            }
        }
    }
}
fn block(lines: &[&str]) -> Vec<String> {
    let mut out = Out {
        lines: vec![],
        last: Kind::Blank,
    };
    let mut items: Vec<Item> = vec![];
    let mut counts: Vec<Option<Count>> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (wide, rest) = indent(line);
        let blank = out.last == Kind::Blank;
        if rest.is_empty() {
            out.blank();
            i += 1;
            continue;
        }
        // The item this line is in, if it isn't an item itself.
        let inside = items.iter().rposition(|x| wide > x.mark && wide > 0);
        let (from, to) = inside.map_or((0, 0), |k| (items[k].from, items[k].to));
        let deep = wide.saturating_sub(from);
        let shift = |line: &str| {
            let (w, rest) = indent(line);
            if rest.is_empty() {
                return String::new();
            }
            if w < from {
                return " ".repeat(to) + rest;
            }
            " ".repeat(to) + &outdent(line, from)
        };
        // Code by its indent: after an empty line, four columns in.
        if blank && deep >= 4 && (inside.is_none() || !ITEM.is_match(rest)) {
            let mut end = i + 1;
            while end < lines.len() {
                let (w, rest) = indent(lines[end]);
                if !rest.is_empty() && w < from + 4 {
                    break;
                }
                end += 1
            }
            while lines[end - 1].trim().is_empty() {
                end -= 1
            }
            let code = lines[i..end]
                .iter()
                .map(|l| if from == to { l.to_string() } else { shift(l) });
            out.all(Kind::Raw, code.collect());
            i = end;
            continue;
        }
        // Fences, math, comments and HTML go through as they are, in their item's indent.
        if let Some(end) = verbatim(lines, i) {
            if wide == 0 && blank {
                items.clear();
                counts.clear()
            }
            let kept: Vec<String> = lines[i..end]
                .iter()
                .map(|l| {
                    if inside.is_some() && from != to {
                        shift(l)
                    } else {
                        l.to_string()
                    }
                })
                .collect();
            let fence = rest.starts_with("```") || rest.starts_with("~~~");
            let apart = fence && inside.is_none();
            out.all(if apart { Kind::Apart } else { Kind::Raw }, kept);
            i = end;
            continue;
        }
        if let Some(n) = table(lines, i) {
            let rows: Vec<&str> = lines[i..i + n].iter().map(|l| indent(l).1).collect();
            let pad = " ".repeat(to);
            let rows = align(&rows).into_iter().map(|r| format!("{pad}{r}"));
            let kind = if inside.is_none() {
                items.clear();
                counts.clear();
                Kind::Apart
            } else {
                Kind::Raw
            };
            out.all(kind, rows.collect());
            i += n;
            continue;
        }
        // A quote is a page within the page.
        if rest.starts_with('>') {
            let mut end = i;
            let mut inner = vec![];
            while end < lines.len()
                && let Some(l) = indent(lines[end]).1.strip_prefix('>')
            {
                inner.push(l.strip_prefix(' ').unwrap_or(l));
                end += 1
            }
            if inside.is_none() {
                items.clear();
                counts.clear()
            }
            let pad = " ".repeat(to);
            let quoted = block(&inner).into_iter().map(|l| {
                if l.is_empty() {
                    format!("{pad}>")
                } else {
                    format!("{pad}> {l}")
                }
            });
            out.all(Kind::Text, quoted.collect());
            i = end;
            continue;
        }
        // Two spaces at the end of a line break it, when there is a line after it.
        let next = lines.get(i + 1).is_some_and(|l| !l.trim().is_empty());
        let words = rest.trim_end_matches([' ', '\t']);
        let tail = if next && rest[words.len()..].starts_with("  ") {
            "  "
        } else {
            ""
        };
        i += 1;
        if rule(words) {
            // Right under text, dashes make that text a heading.
            let under = out.last == Kind::Text && words.starts_with('-');
            if inside.is_none() && !under {
                items.clear();
                counts.clear()
            }
            out.push(Kind::Text, " ".repeat(to) + words);
            if !under {
                // Nothing after it is part of it.
                out.last = Kind::Raw
            }
            continue;
        }
        let hashes = words.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && deep < 4 {
            let after = &words[hashes..];
            let spaced =
                after.is_empty() && rest.len() > words.len() || after.starts_with([' ', '\t']);
            // One hash with a word right after it is a tag.
            let joined = hashes > 1 && after.starts_with(char::is_alphanumeric);
            if spaced || joined {
                if inside.is_none() {
                    items.clear();
                    counts.clear()
                }
                let head = format!("{}{} {}", " ".repeat(to), &words[..hashes], after.trim());
                out.push(Kind::Apart, head);
                continue;
            }
        }
        if let Some(m) = ITEM.captures(rest).filter(|m| {
            // A number alone on a line, or a marker with code after it, is left be.
            m.name("rest").is_some() && m["gap"].len() < 5
        }) {
            while items.last().is_some_and(|x| wide < x.mark + 2) {
                items.pop();
            }
            let level = items.len();
            counts.resize(level + 1, None);
            let to = items.last().map_or(0, |x| x.to);
            let from = wide + rest.len() - m["rest"].len();
            let mark = match m.name("n") {
                None => {
                    counts[level] = None;
                    "-".to_owned()
                }
                Some(n) => {
                    let said = n.as_str().parse::<u64>().unwrap_or(0);
                    let dot = m["dot"].as_bytes()[0];
                    let count = match counts[level] {
                        // After a gap, a one begins another list, unless they are all ones.
                        Some(c) if c.dot == dot && !(blank && said == 1 && c.said != 1) => c,
                        _ => Count {
                            dot,
                            next: said,
                            said,
                            on: said < 2,
                        },
                    };
                    let shown = if count.on { count.next } else { said };
                    counts[level] = Some(Count {
                        next: count.next + 1,
                        said,
                        ..count
                    });
                    if count.on {
                        format!("{shown}{}", dot as char)
                    } else {
                        m["mark"].to_owned()
                    }
                }
            };
            let mut body = m["rest"].trim_end_matches([' ', '\t']).to_owned();
            if let Some(b) = BOX.captures(&body) {
                let state = match &b[1] {
                    "" => " ",
                    "X" => "x",
                    s => s,
                };
                body = format!("[{state}] {}", b.get(2).map_or("", |x| x.as_str()))
            }
            items.push(Item {
                mark: wide,
                from,
                to: to + mark.len() + 1,
            });
            // An empty item keeps the space its words go after.
            out.push(Kind::Item, format!("{}{mark} {body}{tail}", " ".repeat(to)));
            continue;
        }
        if inside.is_none() && blank {
            items.clear();
            counts.clear()
        }
        let text = if inside.is_none() && wide >= 4 {
            // It goes on from the line above, set in on purpose.
            line.trim_end_matches([' ', '\t']).to_owned()
        } else {
            " ".repeat(to) + words
        };
        out.push(Kind::Text, text + tail)
    }
    out.lines
}
fn rule(line: &str) -> bool {
    let first = line.chars().next().unwrap_or(' ');
    matches!(first, '-' | '*' | '_')
        && line.chars().all(|c| c == first || c == ' ')
        && line.chars().filter(|c| *c == first).count() > 2
}
/// Where a stretch that has to stay as it is ends, if one begins on this line.
fn verbatim(lines: &[&str], i: usize) -> Option<usize> {
    let rest = indent(lines[i]).1.trim_end();
    let until = |done: &dyn Fn(&str) -> bool| {
        let n = lines[i + 1..].iter().position(|l| done(l.trim()));
        Some(n.map_or(lines.len(), |n| i + n + 2))
    };
    for tick in ['`', '~'] {
        let n = rest.chars().take_while(|c| *c == tick).count();
        if n > 2 && !rest[n..].contains(tick) {
            return until(&|l| l.len() >= n && l.chars().all(|c| c == tick));
        }
    }
    for sign in ["$$", "%%"] {
        if rest.starts_with(sign) {
            if rest.len() > 2 && rest[2..].contains(sign) {
                return Some(i + 1);
            }
            return until(&|l| l.ends_with(sign));
        }
    }
    if rest.starts_with("<!--") {
        if rest.contains("-->") {
            return Some(i + 1);
        }
        return until(&|l| l.contains("-->"));
    }
    let tag = rest.strip_prefix('<')?;
    let low = tag.to_lowercase();
    for name in ["pre", "script", "style", "textarea"] {
        if low.starts_with(name) {
            let close = format!("</{name}");
            if low.contains(&close) {
                return Some(i + 1);
            }
            return until(&|l| l.to_lowercase().contains(&close));
        }
    }
    let named = tag.trim_start_matches('/');
    if !named.starts_with(|c: char| c.is_ascii_alphabetic()) || low.contains("://") {
        return None;
    }
    let n = lines[i..].iter().position(|l| l.trim().is_empty());
    Some(n.map_or(lines.len(), |n| i + n))
}
/// The cells of a table's line, by where they are in it, trimmed. A pipe that is escaped or in code is
/// part of its cell.
pub fn cells(line: &str) -> Vec<std::ops::Range<usize>> {
    let end = line.trim_end().len();
    let mut at = line.len() - line.trim_start().len();
    if line[at..].starts_with('|') {
        at += 1
    }
    let mut out = vec![];
    let mut from = at;
    let mut code = false;
    let mut held = false;
    let mut cut = |a: usize, b: usize| {
        let cell = &line[a..b];
        let left = a + cell.len() - cell.trim_start().len();
        out.push(left..left.max(a + cell.trim_end().len()))
    };
    for (i, c) in line[..end].char_indices().skip_while(|x| x.0 < at) {
        if held {
            held = false;
            continue;
        }
        match c {
            '\\' => held = true,
            // Code only counts when it is closed before the line ends.
            '`' => code = !code && line[i + 1..end].contains('`'),
            '|' if !code => {
                cut(from, i);
                from = i + 1
            }
            _ => {}
        }
    }
    if from < end {
        cut(from, end)
    }
    out
}
fn texts(line: &str) -> Vec<&str> {
    cells(line).into_iter().map(|r| &line[r]).collect()
}
/// How the columns of a table stand, from its second line: left, centre or right.
pub fn sides(line: &str) -> Option<Vec<pictures::Side>> {
    use pictures::Side;
    let all = texts(line);
    if all.is_empty() || !line.contains('-') || !all.iter().all(|c| DASHES.is_match(c)) {
        return None;
    }
    let side = |c: &&str| match (c.starts_with(':'), c.ends_with(':')) {
        (true, true) if c.len() > 1 => Side::Center,
        (false, true) => Side::Right,
        _ => Side::Left,
    };
    Some(all.iter().map(side).collect())
}
/// How many lines the table that begins here has.
pub fn table(lines: &[&str], i: usize) -> Option<usize> {
    let head = lines[i].trim();
    if !head.contains('|') || head.starts_with('>') {
        return None;
    }
    let under = lines.get(i + 1)?;
    if !under.contains('|') || sides(under)?.len() != cells(head).len() {
        return None;
    }
    let more = lines[i + 2..]
        .iter()
        .take_while(|l| l.contains('|') && !l.trim_start().starts_with('>'));
    Some(2 + more.count())
}
pub fn align(rows: &[&str]) -> Vec<String> {
    use pictures::Side;
    let mut sides = sides(rows[1]).unwrap_or_default();
    let marked: Vec<bool> = texts(rows[1]).iter().map(|c| c.starts_with(':')).collect();
    let mut all: Vec<Vec<&str>> = rows.iter().map(|r| texts(r)).collect();
    let n = all.iter().map(Vec::len).max().unwrap_or(0);
    sides.resize(n, Side::Left);
    for row in &mut all {
        row.resize(n, "")
    }
    let body = |i: &usize| *i != 1;
    let mut wide: Vec<usize> = (0..n)
        .map(|c| {
            let rows = (0..all.len()).filter(body);
            rows.map(|r| all[r][c].width()).max().unwrap_or(0).max(3)
        })
        .collect();
    let roomy = wide.iter().sum::<usize>() + n * 3 < WIDE;
    if !roomy {
        wide = vec![3; n]
    }
    all.iter()
        .enumerate()
        .map(|(r, row)| {
            let mut out = String::from("|");
            for (c, cell) in row.iter().enumerate() {
                let side = sides[c];
                if r == 1 {
                    let (a, b) = match side {
                        Side::Center => (":", ":"),
                        Side::Right => ("", ":"),
                        Side::Left if marked.get(c) == Some(&true) => (":", ""),
                        Side::Left => ("", ""),
                    };
                    let dashes = "-".repeat(wide[c] - a.len() - b.len());
                    out += &format!(" {a}{dashes}{b} |");
                    continue;
                }
                let spare = if roomy { wide[c] - cell.width() } else { 0 };
                let left = match side {
                    Side::Left => 0,
                    Side::Center => spare / 2,
                    Side::Right => spare,
                };
                let (a, b) = (" ".repeat(left), " ".repeat(spare - left));
                out += &format!(" {a}{cell}{b} |")
            }
            out
        })
        .collect()
}
/// Where the cursor belongs in the formatted text: at the same letter it was at.
pub fn follow(old: &str, new: &str, at: usize) -> usize {
    let word = |c: char| c.is_alphabetic();
    let before = old[..at].chars().filter(|c| word(*c)).count();
    let nth = |n: usize| {
        let mut all = new.char_indices().filter(|c| word(c.1));
        all.nth(n)
    };
    if old[at..].starts_with(word) {
        return nth(before).map_or(new.len(), |c| c.0);
    }
    // Between words: as far from the last letter, but not into the next.
    let from = match before {
        0 => 0,
        n => nth(n - 1).map_or(new.len(), |(i, c)| i + c.len_utf8()),
    };
    let past = old[..at].chars().rev().take_while(|c| !word(*c)).count();
    let step = new[from..].chars().take(past).take_while(|c| !word(*c));
    from + step.map(char::len_utf8).sum::<usize>()
}
impl State {
    /// Format the open note, as one step to undo. Returns whether there was anything to do.
    pub fn tidy_up(&mut self, tx: &mut Tx) -> bool {
        let new = tidy(&self.edit.text);
        let some = new != self.edit.text;
        if some {
            let at = self.edit.text.floor_char_boundary(self.edit.focus);
            let at = follow(&self.edit.text, &new, at);
            self.raw = None;
            self.retext(&new, at, tx)
        }
        self.touched = false;
        some
    }
    pub fn format_note(&mut self, tx: &mut Tx) {
        self.panel.clear();
        if self.model.page != "editor" || self.reading {
            return;
        }
        let some = self.tidy_up(tx);
        self.notify(
            if some {
                "Formatted"
            } else {
                "Already in order"
            },
            tx,
        )
    }
    /// On the way out of a note that was changed, when the setting asks for it.
    pub fn tidy_leaving(&mut self, tx: &mut Tx) {
        if self.settings.tidy && self.touched && self.current.is_some() && !self.reading {
            self.tidy_up(tx);
        }
    }
}
