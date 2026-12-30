//! Vim. Normal-mode keys collect in a string that is parsed as a whole after every key, so `.`
//! and macros replay the same strings. Offsets are UTF-8 bytes on grapheme boundaries.
use super::*;
use regex::{Regex, RegexBuilder};
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Insert,
    Replace,
    Visual,
    VisualLine,
    Command,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERT",
            Mode::Replace => "REPLACE",
            Mode::Visual => "VISUAL",
            Mode::VisualLine => "V-LINE",
            Mode::Command => "COMMAND",
        }
    }
    pub fn typing(self) -> bool {
        matches!(self, Mode::Insert | Mode::Replace)
    }
}
#[derive(Clone, Default)]
struct Reg {
    text: String,
    lines: bool,
}
/// The last change, for `.`.
#[derive(Clone, Default)]
struct Dot {
    keys: String,
    typed: String,
    /// Whole lines or not, and how many lines or characters a Visual change covered.
    visual: Option<(bool, usize)>,
}
/// Where an Insert session began: its offset, the bytes after it, and copies still to add.
#[derive(Clone, Copy)]
struct Session {
    at: usize,
    tail: usize,
    copies: usize,
}
#[derive(Default)]
pub struct Vim {
    pub insert: bool,
    replace: bool,
    pending: String,
    visual: Option<(usize, usize, bool)>,
    last_visual: Option<(usize, usize, bool)>,
    regs: HashMap<char, Reg>,
    clip: Clip,
    marks: HashMap<char, usize>,
    jumps: Vec<usize>,
    jump: usize,
    command: String,
    history: Vec<String>,
    recall: usize,
    pub search: String,
    /// Matches stay lit until `:noh` or Escape.
    pub lit: bool,
    backward: bool,
    find: Option<(char, char)>,
    goal: Option<usize>,
    dot: Dot,
    session: Option<Session>,
    replaying: bool,
    recording: Option<(char, String)>,
    macros: HashMap<char, String>,
    last_macro: Option<char>,
    ctrl_r: bool,
    /// What closed folds leave out of sight. Lines in them count as one with the line above.
    pub folds: Vec<std::ops::Range<usize>>,
}
/// The system clipboard, or a private one in tests and headless renders.
#[derive(Default)]
struct Clip {
    board: Option<arboard::Clipboard>,
    text: String,
}
impl Clip {
    fn board(&mut self) -> Option<&mut arboard::Clipboard> {
        if cfg!(test) || rune::is_headless() {
            return None;
        }
        if self.board.is_none() {
            self.board = arboard::Clipboard::new().ok()
        }
        self.board.as_mut()
    }
    fn set(&mut self, text: &str) {
        self.text = text.into();
        if let Some(b) = self.board() {
            let _ = b.set_text(text);
        }
    }
    fn get(&mut self) -> String {
        match self.board() {
            Some(b) => b.get_text().unwrap_or_default().replace("\r\n", "\n"),
            None => self.text.clone(),
        }
    }
}

fn prev(t: &str, i: usize) -> usize {
    t[..i].grapheme_indices(true).next_back().map_or(0, |x| x.0)
}
fn next(t: &str, i: usize) -> usize {
    i + t[i..].graphemes(true).next().map_or(0, str::len)
}
fn start(t: &str, i: usize) -> usize {
    t[..i].rfind('\n').map_or(0, |x| x + 1)
}
fn end(t: &str, i: usize) -> usize {
    i + t[i..].find('\n').unwrap_or(t.len() - i)
}
/// The last place a Normal-mode cursor can rest on this line.
fn last(t: &str, i: usize) -> usize {
    let (a, b) = (start(t, i), end(t, i));
    if a == b { a } else { prev(t, b).max(a) }
}
fn line(t: &str, n: usize) -> usize {
    if n <= 1 {
        0
    } else {
        t.match_indices('\n')
            .nth(n - 2)
            .map_or_else(|| start(t, t.len()), |x| x.0 + 1)
    }
}
fn down(t: &str, i: usize) -> Option<usize> {
    let b = end(t, i);
    (b < t.len()).then_some(b + 1)
}
fn up(t: &str, i: usize) -> Option<usize> {
    let a = start(t, i);
    (a > 0).then(|| start(t, a - 1))
}
fn first(t: &str, i: usize) -> usize {
    let a = start(t, i);
    let line = &t[a..end(t, i)];
    a + line.len() - line.trim_start().len()
}
fn blank(t: &str, i: usize) -> bool {
    t[start(t, i)..end(t, i)].trim().is_empty()
}
fn class(t: &str, i: usize, big: bool) -> u8 {
    match t[i..].chars().next() {
        None => 0,
        Some(c) if c.is_whitespace() => 0,
        Some(_) if big => 1,
        Some(c) if c.is_alphanumeric() || c == '_' => 1,
        _ => 2,
    }
}
/// An empty line counts as a word for `w` and `b`.
fn empty(t: &str, i: usize) -> bool {
    t[i..].starts_with('\n') && start(t, i) == i
}
fn word(t: &str, i: usize, big: bool) -> usize {
    let c = class(t, i, big);
    let mut j = i;
    while c != 0 && j < t.len() && class(t, j, big) == c {
        j = next(t, j)
    }
    while j < t.len() && class(t, j, big) == 0 && (j == i || !empty(t, j)) {
        j = next(t, j)
    }
    j
}
fn word_back(t: &str, i: usize, big: bool) -> usize {
    let mut j = i;
    while j > 0 {
        j = prev(t, j);
        if class(t, j, big) != 0 {
            break;
        }
        if empty(t, j) {
            return j;
        }
    }
    let c = class(t, j, big);
    while c != 0 && j > 0 && class(t, prev(t, j), big) == c {
        j = prev(t, j)
    }
    j
}
fn word_end(t: &str, i: usize, big: bool) -> usize {
    let mut j = next(t, i);
    while j < t.len() && class(t, j, big) == 0 {
        j = next(t, j)
    }
    if j >= t.len() {
        return prev(t, t.len()).max(i);
    }
    while next(t, j) < t.len() && class(t, next(t, j), big) == class(t, j, big) {
        j = next(t, j)
    }
    j
}
fn word_end_back(t: &str, i: usize, big: bool) -> usize {
    let mut j = i;
    let c = class(t, i, big);
    while c != 0 && j > 0 && class(t, j, big) == c {
        j = prev(t, j)
    }
    while j > 0 && class(t, j, big) == 0 {
        j = prev(t, j)
    }
    j
}
fn sentence(t: &str, i: usize, back: bool) -> usize {
    static END: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"[.!?][)\]"'*_]*\s+|\n\s*\n"#).unwrap());
    let mut starts = std::iter::once(0).chain(END.find_iter(t).map(|m| m.end()));
    if back {
        starts.take_while(|s| *s < i).last().unwrap_or(0)
    } else {
        starts.find(|s| *s > i).unwrap_or(t.len())
    }
}
fn paragraph(t: &str, i: usize, back: bool) -> usize {
    let step = |a| if back { up(t, a) } else { down(t, a) };
    let mut a = start(t, i);
    while blank(t, a) {
        let Some(b) = step(a) else { break };
        a = b
    }
    while !blank(t, a) {
        let Some(b) = step(a) else {
            return if back { 0 } else { t.len() };
        };
        a = b
    }
    a
}
fn heading(t: &str, i: usize, back: bool) -> usize {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^#{1,6} ").unwrap());
    let mut at = HEAD.find_iter(t).map(|m| m.start());
    if back {
        let here = start(t, i);
        at.take_while(|s| *s < here).last().unwrap_or(0)
    } else {
        at.find(|s| *s > i).unwrap_or(t.len())
    }
}
/// The bracket that pairs with the one at `i`.
fn pair(t: &str, i: usize) -> Option<usize> {
    let c = t[i..].chars().next()?;
    let (open, close, back) = match c {
        '(' => ('(', ')', false),
        '[' => ('[', ']', false),
        '{' => ('{', '}', false),
        ')' => ('(', ')', true),
        ']' => ('[', ']', true),
        '}' => ('{', '}', true),
        _ => return None,
    };
    let mut depth = 0;
    let mut count = |c: char| {
        depth += i32::from(c == open) - i32::from(c == close);
        depth == 0
    };
    if back {
        t[..=i]
            .char_indices()
            .rev()
            .find(|x| count(x.1))
            .map(|x| x.0)
    } else {
        t[i..].char_indices().find(|x| count(x.1)).map(|x| i + x.0)
    }
}
/// `f`, `F`, `t` and `T` on the current line.
fn seek(t: &str, i: usize, kind: char, c: char, n: usize, again: bool) -> Option<usize> {
    let (a, b) = (start(t, i), end(t, i));
    if kind.is_lowercase() {
        let mut from = next(t, i).min(b);
        if again && kind == 't' {
            from = next(t, from).min(b)
        }
        let at = from + t[from..b].match_indices(c).nth(n - 1)?.0;
        Some(if kind == 't' { prev(t, at) } else { at })
    } else {
        let mut to = i;
        if again && kind == 'T' {
            to = prev(t, to).max(a)
        }
        let at = a + t[a..to].rmatch_indices(c).nth(n - 1)?.0;
        Some(if kind == 'T' { next(t, at) } else { at })
    }
}
/// A text object's range, and whether it is made of whole lines.
fn object(t: &str, i: usize, kind: char, around: bool) -> Option<(usize, usize, bool)> {
    match kind {
        'w' | 'W' => {
            let big = kind == 'W';
            let c = class(t, i, big);
            let (lo, hi) = (start(t, i), end(t, i));
            let grow = |mut b: usize, c: u8| {
                while b < hi && class(t, b, big) == c {
                    b = next(t, b)
                }
                b
            };
            let mut a = i;
            while a > lo && class(t, prev(t, a), big) == c {
                a = prev(t, a)
            }
            let mut b = grow(i, c);
            if around {
                if c == 0 {
                    b = grow(b, class(t, b, big))
                } else {
                    let after = grow(b, 0);
                    if after == b {
                        while a > lo && class(t, prev(t, a), big) == 0 {
                            a = prev(t, a)
                        }
                    }
                    b = after
                }
            }
            Some((a, b, false))
        }
        's' => {
            let a = sentence(t, next(t, i), true);
            let mut b = sentence(t, i, false);
            if !around {
                b = a + t[a..b].trim_end().len()
            }
            Some((a, b, false))
        }
        'p' => {
            let was = blank(t, i);
            let (mut a, mut b) = (start(t, i), start(t, i));
            while let Some(x) = up(t, a).filter(|x| blank(t, *x) == was) {
                a = x
            }
            while let Some(x) = down(t, b).filter(|x| blank(t, *x) == was) {
                b = x
            }
            if around {
                while let Some(x) = down(t, b).filter(|x| blank(t, *x) != was) {
                    b = x
                }
            }
            Some((a, next(t, end(t, b)), true))
        }
        '"' | '\'' | '`' | '*' | '_' | '~' | '=' => {
            let (lo, hi) = (start(t, i), end(t, i));
            let quotes: Vec<usize> = t[lo..hi].match_indices(kind).map(|x| lo + x.0).collect();
            // Doubled Markdown marks such as ** count as one.
            let wide = matches!(kind, '*' | '_' | '~' | '=')
                && quotes.windows(2).any(|w| w[1] == w[0] + 1);
            let n = if wide { 2 } else { 1 };
            let at: Vec<usize> = quotes.into_iter().step_by(n).collect();
            let q = at.as_chunks::<2>().0.iter().find(|q| i < q[1] + n)?;
            Some(if around {
                (q[0], q[1] + n, false)
            } else {
                (q[0] + n, q[1], false)
            })
        }
        _ => {
            let (l, r) = match kind {
                '(' | ')' | 'b' => ('(', ')'),
                '[' | ']' => ('[', ']'),
                '{' | '}' | 'B' => ('{', '}'),
                '<' | '>' => ('<', '>'),
                _ => return None,
            };
            let mut depth = 0;
            let upto = next(t, i);
            let a = t[..upto]
                .char_indices()
                .rev()
                .find(|&(k, c)| {
                    if c == r && k != i {
                        depth += 1
                    } else if c == l {
                        if depth == 0 {
                            return true;
                        }
                        depth -= 1
                    }
                    false
                })
                .map(|x| x.0)
                // Outside a pair, use the next one on the line.
                .or_else(|| t[i..end(t, i)].find(l).map(|x| i + x))?;
            depth = 0;
            let b = a
                + 1
                + t[a + 1..]
                    .char_indices()
                    .find(|&(_, c)| {
                        if c == l {
                            depth += 1
                        } else if c == r {
                            if depth == 0 {
                                return true;
                            }
                            depth -= 1
                        }
                        false
                    })?
                    .0;
            Some(if around {
                (a, b + 1, false)
            } else {
                (a + 1, b, false)
            })
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    Exclusive,
    Inclusive,
    Lines,
}
#[derive(Debug, Default, Clone, PartialEq)]
struct Cmd {
    reg: Option<char>,
    count: usize,
    /// `d c y > < = u U ~`, where the last three stand for `gu gU g~`.
    op: Option<char>,
    /// The motion, `i`/`a` plus an object, or a plain command.
    what: String,
}
enum Parse {
    More,
    Bad,
    Do(Cmd),
}
const MOTIONS: &str = "hjklwWbBeE0^$G{}()%;,nN*#+-_|\n\x08\x0e\x10";
fn parse(keys: &str, visual: bool) -> Parse {
    let mut c = Cmd::default();
    let mut it = keys.chars().peekable();
    macro_rules! key {
        () => {
            match it.next() {
                Some(k) => k,
                None => return Parse::More,
            }
        };
    }
    let number = |it: &mut std::iter::Peekable<std::str::Chars>| {
        let mut n = 0usize;
        while let Some(d) = it.peek().and_then(|k| k.to_digit(10))
            && (d > 0 || n > 0)
        {
            n = (n * 10 + d as usize).min(99_999);
            it.next();
        }
        n
    };
    c.count = number(&mut it);
    if it.peek() == Some(&'"') {
        it.next();
        c.reg = Some(key!());
        c.count = c.count.max(number(&mut it));
    }
    let mut k = key!();
    if !visual {
        let mut op = None;
        if matches!(k, 'd' | 'c' | 'y' | '>' | '<' | '=') {
            op = Some(k)
        } else if k == 'g' && matches!(it.peek(), Some('u' | 'U' | '~')) {
            op = it.next()
        }
        if let Some(o) = op {
            c.op = Some(o);
            let more = number(&mut it);
            if more > 0 {
                c.count = c.count.max(1) * more
            }
            k = key!();
            if k == o {
                c.what = "line".into();
                return Parse::Do(c);
            }
            if matches!(k, 'i' | 'a') {
                c.what = format!("{k}{}", key!());
                return Parse::Do(c);
            }
            if k == 'g' && matches!(o, 'u' | 'U' | '~') && it.peek() == Some(&o) {
                c.what = "line".into();
                return Parse::Do(c);
            }
        }
    } else if matches!(k, 'i' | 'a') {
        c.what = format!("{k}{}", key!());
        return Parse::Do(c);
    }
    c.what = match k {
        'g' => format!("g{}", key!()),
        'f' | 'F' | 't' | 'T' | '\'' | '`' | ']' | '[' => format!("{k}{}", key!()),
        _ if MOTIONS.contains(k) => k.into(),
        _ if c.op.is_some() => return Parse::Bad,
        'r' | 'm' | '@' | 'q' | 'z' | 'Z' => format!("{k}{}", key!()),
        ' ' => {
            let m = key!();
            match m {
                't' | 'x' => format!(" {m}"),
                'm' => format!(" m{}", key!()),
                _ => return Parse::Bad,
            }
        }
        _ => k.into(),
    };
    Parse::Do(c)
}
/// The smart-case pattern for a search: a regular expression when it is one, else literal.
pub fn pattern(q: &str) -> Option<Regex> {
    if q.is_empty() {
        return None;
    }
    let fold = !q.chars().any(char::is_uppercase);
    let build = |s: &str| {
        RegexBuilder::new(s)
            .case_insensitive(fold)
            .multi_line(true)
            .build()
            .ok()
    };
    build(&q.replace(r"\<", r"\b").replace(r"\>", r"\b")).or_else(|| build(&regex::escape(q)))
}
/// Replace `a..b` and leave the caret at `a`.
fn put(ed: &mut TextEdit, a: usize, b: usize, s: &str) {
    ed.set_selection(a, b);
    ed.insert(s);
    ed.set_caret(a)
}
impl Vim {
    pub fn clipboard(&mut self) -> String {
        self.clip.get()
    }
    /// Nothing is half typed, except perhaps a count.
    pub fn ready(&self) -> bool {
        self.command.is_empty() && self.pending.chars().all(|c| c.is_ascii_digit())
    }
    /// The next key names a register.
    pub fn quoting(&self) -> bool {
        self.ctrl_r
    }
    /// The last letters typed were a keymap, so a macro being recorded shouldn't type them.
    pub fn forget(&mut self, n: usize) {
        if let Some((_, keys)) = &mut self.recording {
            for _ in 0..n {
                keys.pop();
            }
        }
    }
    /// The keys typed so far were for something else.
    pub fn drop_pending(&mut self) {
        self.pending.clear()
    }
    /// The end of a run of lines, past the fold its last line closes over.
    fn past(&self, t: &str, b: usize) -> usize {
        let edge = if b > 0 && t[..b].ends_with('\n') {
            b - 1
        } else {
            b
        };
        match self.folds.iter().find(|f| f.start == edge) {
            Some(f) => next(t, f.end.min(t.len())),
            None => b,
        }
    }
    /// The cursor went to another text. The mode stays.
    pub fn part(&mut self) {
        self.session = None;
        self.visual = None;
        self.goal = None
    }
    /// Keep whole lines, as `yy` and `dd` do.
    pub fn keep_lines(&mut self, words: &str, yank: bool) {
        self.store(None, words, true, yank)
    }
    /// What `p` would put in, when it is whole lines.
    pub fn kept_lines(&mut self) -> Option<String> {
        let reg = self.fetch(None);
        reg.lines.then_some(reg.text)
    }
    pub fn reset(&mut self, normal: bool) {
        self.insert = !normal;
        self.replace = false;
        self.visual = None;
        self.pending.clear();
        self.command.clear();
        self.session = None;
        self.ctrl_r = false;
        self.goal = None
    }
    /// Marks, jumps and a recording belong to one note.
    pub fn leave_note(&mut self) {
        self.marks.clear();
        self.jumps.clear();
        self.jump = 0;
        self.last_visual = None;
        self.lit = false
    }
    /// The mode shown in the status line and used to shape the cursor.
    pub fn mode(&self) -> Mode {
        if !self.command.is_empty() {
            return Mode::Command;
        }
        match self.visual {
            Some((_, _, true)) => Mode::VisualLine,
            Some(_) => Mode::Visual,
            None if self.insert && self.replace => Mode::Replace,
            None if self.insert => Mode::Insert,
            None => Mode::Normal,
        }
    }
    /// Keys typed so far: a count, an operator, or a `:`/`/` command line.
    pub fn pending(&self) -> String {
        if !self.command.is_empty() {
            return self.command.clone();
        }
        let keys = self.pending.replace(char::is_control, "");
        match &self.recording {
            Some((r, _)) => format!("rec @{r} {keys}").trim_end().to_owned(),
            None => keys,
        }
    }
    fn store(&mut self, reg: Option<char>, text: &str, lines: bool, yank: bool) {
        let entry = Reg {
            text: text.into(),
            lines,
        };
        match reg {
            Some('_') => return,
            Some(r) if r.is_ascii_uppercase() => {
                let old = self.regs.entry(r.to_ascii_lowercase()).or_default();
                old.text.push_str(text);
                old.lines |= lines
            }
            Some(r) if r.is_ascii_alphanumeric() => {
                self.regs.insert(r, entry.clone());
            }
            _ => {
                // Like clipboard=unnamedplus: every yank and delete is on the system clipboard.
                self.clip.set(text);
                if yank {
                    self.regs.insert('0', entry.clone());
                }
            }
        }
        self.regs.insert('"', entry);
    }
    fn fetch(&mut self, reg: Option<char>) -> Reg {
        if let Some(r) = reg.filter(char::is_ascii_alphanumeric) {
            return self
                .regs
                .get(&r.to_ascii_lowercase())
                .cloned()
                .unwrap_or_default();
        }
        let ours = self.regs.get(&'"').cloned().unwrap_or_default();
        let text = self.clip.get();
        if text.is_empty() || text == ours.text {
            return ours;
        }
        // Copied in another app: whole lines when it ends in a newline.
        Reg {
            lines: text.ends_with('\n'),
            text,
        }
    }
    fn next_match(&self, t: &str, i: usize, back: bool) -> Option<usize> {
        let re = pattern(&self.search)?;
        let hits = || re.find_iter(t).map(|m| m.start());
        if back {
            hits()
                .take_while(|x| *x < i)
                .last()
                .or_else(|| hits().last())
        } else {
            hits().find(|x| *x > i).or_else(|| hits().next())
        }
    }
    fn motion(
        &mut self,
        t: &str,
        i: usize,
        what: &str,
        count: usize,
        op: Option<char>,
    ) -> Option<(usize, Reach)> {
        use Reach::*;
        let n = count.max(1);
        let times = |f: &dyn Fn(usize) -> usize| {
            let mut j = i;
            for _ in 0..n {
                let k = f(j);
                if k == j {
                    break;
                }
                j = k
            }
            j
        };
        // Moving back over a hidden list marker continues into the line above it.
        let over = |f: &dyn Fn(usize) -> usize| {
            times(&|j| {
                let k = f(j);
                let lead = crate::editor::lead(t, k);
                if k >= lead {
                    k
                } else if j > lead {
                    lead
                } else if start(t, k) == 0 {
                    j
                } else {
                    f(start(t, k))
                }
            })
        };
        let mut c = what.chars();
        let (k, arg) = (c.next()?, c.next());
        if !matches!(what, "j" | "k" | "gj" | "gk" | "$") {
            self.goal = None
        }
        Some(match (k, arg) {
            ('h' | '\x08', _) => (times(&|j| prev(t, j).max(start(t, j))), Exclusive),
            ('l', _) => (times(&|j| next(t, j).min(end(t, j))), Exclusive),
            ('0', _) | ('g', Some('0')) => (start(t, i), Exclusive),
            ('^', _) => (first(t, i), Exclusive),
            ('$', _) | ('g', Some('$')) => {
                self.goal = Some(usize::MAX);
                (
                    last(t, times(&|j| down(t, j).unwrap_or(j)).max(i)),
                    Inclusive,
                )
            }
            ('g', Some('_')) => {
                let a = start(t, i);
                let len = t[a..end(t, i)].trim_end().len();
                (if len == 0 { a } else { prev(t, a + len) }, Inclusive)
            }
            ('|', _) => {
                let a = start(t, i);
                let line = &t[a..end(t, i)];
                (
                    a + line.grapheme_indices(true).nth(n - 1).map_or(0, |x| x.0),
                    Exclusive,
                )
            }
            ('G', _) if count == 0 => (start(t, t.len()), Lines),
            ('G', _) | ('g', Some('g')) => (line(t, n), Lines),
            ('j' | 'k', _) | ('g', Some('j' | 'k')) => {
                let folds = &self.folds;
                let step = |j| {
                    let (there, on) = if what.ends_with('j') {
                        (down(t, j)?, true)
                    } else {
                        (up(t, j)?, false)
                    };
                    match folds.iter().find(|f| there > f.start && there <= f.end) {
                        Some(f) if on => down(t, f.end),
                        Some(f) => Some(start(t, f.start)),
                        None => Some(there),
                    }
                };
                let goal = self
                    .goal
                    .unwrap_or_else(|| t[start(t, i)..i].graphemes(true).count());
                self.goal = Some(goal);
                let mut a = start(t, i);
                let from = a;
                for _ in 0..n {
                    let Some(b) = step(a) else { break };
                    a = b
                }
                if a == from {
                    return op.is_none().then_some((i, Lines));
                }
                let line = &t[a..end(t, a)];
                (
                    line.grapheme_indices(true)
                        .nth(goal)
                        .map_or_else(|| last(t, a), |x| a + x.0),
                    Lines,
                )
            }
            ('+' | '\n' | '\x0e', _) => (first(t, times(&|j| down(t, j).unwrap_or(j))), Lines),
            ('-' | '\x10', _) => (first(t, times(&|j| up(t, j).unwrap_or(j))), Lines),
            ('_', _) => {
                let mut a = i;
                for _ in 1..n {
                    a = down(t, a).unwrap_or(a)
                }
                (first(t, a), Lines)
            }
            ('w' | 'W', _) => {
                let big = k == 'W';
                // `cw` stops at the end of the word; `dw` stays on its line.
                if op == Some('c') && class(t, i, big) != 0 {
                    let mut j = i;
                    for step in 0..n {
                        let at_end = class(t, next(t, j), big) != class(t, j, big);
                        if step > 0 || !at_end {
                            j = word_end(t, j, big)
                        }
                    }
                    return Some((j, Inclusive));
                }
                let mut to = times(&|j| word(t, j, big));
                if op.is_some() && t[i..to].contains('\n') {
                    let cut = i + t[i..to].trim_end().len();
                    if cut > i {
                        to = cut.max(start(t, to)).min(to);
                        if t[cut..to].contains('\n') && to == start(t, to) {
                            to = cut
                        }
                    } else {
                        to = end(t, i)
                    }
                }
                (to, Exclusive)
            }
            ('b' | 'B', _) => (over(&|j| word_back(t, j, k == 'B')), Exclusive),
            ('e' | 'E', _) => (times(&|j| word_end(t, j, k == 'E')), Inclusive),
            ('g', Some(e @ ('e' | 'E'))) => (over(&|j| word_end_back(t, j, e == 'E')), Inclusive),
            ('{' | '}', _) => (times(&|j| paragraph(t, j, k == '{')), Exclusive),
            ('(' | ')', _) => (times(&|j| sentence(t, j, k == '(')), Exclusive),
            (']' | '[', Some(a)) if a == k => (times(&|j| heading(t, j, k == '[')), Exclusive),
            ('%', _) => {
                let at = i + t[i..end(t, i)].find(['(', ')', '[', ']', '{', '}'])?;
                (pair(t, at)?, Inclusive)
            }
            ('f' | 'F' | 't' | 'T', Some(c)) => {
                self.find = Some((k, c));
                (
                    seek(t, i, k, c, n, false)?,
                    if k.is_lowercase() {
                        Inclusive
                    } else {
                        Exclusive
                    },
                )
            }
            (';' | ',', _) => {
                let (mut kind, c) = self.find?;
                if k == ',' {
                    kind = if kind.is_lowercase() {
                        kind.to_ascii_uppercase()
                    } else {
                        kind.to_ascii_lowercase()
                    }
                }
                (
                    seek(t, i, kind, c, n, true)?,
                    if kind.is_lowercase() {
                        Inclusive
                    } else {
                        Exclusive
                    },
                )
            }
            ('n' | 'N', _) => {
                self.lit = true;
                let back = self.backward != (k == 'N');
                let mut j = i;
                for _ in 0..n {
                    j = self.next_match(t, j, back)?
                }
                (j, Exclusive)
            }
            ('*' | '#', _) => {
                let at = if class(t, i, false) == 1 {
                    i
                } else {
                    i + t[i..end(t, i)].find(|c: char| c.is_alphanumeric())?
                };
                let (a, b, _) = object(t, at, 'w', false)?;
                self.search = format!(r"\b{}\b", regex::escape(&t[a..b]));
                self.lit = true;
                self.backward = k == '#';
                (self.next_match(t, a, self.backward)?, Exclusive)
            }
            ('\'' | '`', Some(m)) => {
                let at = if matches!(m, '\'' | '`') {
                    *self.jumps.last()?
                } else {
                    *self.marks.get(&m)?
                };
                let at = t.floor_char_boundary(at.min(t.len()));
                if k == '\'' {
                    (first(t, at), Lines)
                } else {
                    (at, Exclusive)
                }
            }
            _ => return None,
        })
    }
    fn operate(
        &mut self,
        ed: &mut TextEdit,
        op: char,
        reg: Option<char>,
        (a, b, lines): (usize, usize, bool),
        steps: usize,
    ) {
        let b = if lines { self.past(&ed.text, b) } else { b };
        let body = ed.text[a..b].to_owned();
        match op {
            '>' | '<' => {
                let a = start(&ed.text, a);
                // An exclusive end at a line start leaves that line alone.
                let b = if b > a && ed.text[..b].ends_with('\n') {
                    b
                } else {
                    next(&ed.text, end(&ed.text, b))
                };
                let moved: String = ed.text[a..b]
                    .split_inclusive('\n')
                    .map(|l| {
                        if op == '>' {
                            if l.trim().is_empty() {
                                l.to_owned()
                            } else {
                                "  ".repeat(steps) + l
                            }
                        } else {
                            let cut = l.bytes().take(steps * 2).take_while(|c| *c == b' ').count();
                            let cut = if l.starts_with('\t') { 1 } else { cut };
                            l[cut..].to_owned()
                        }
                    })
                    .collect();
                put(ed, a, b, &moved);
                ed.set_caret(first(&ed.text, a))
            }
            'u' | 'U' | '~' => {
                let turned: String = match op {
                    'u' => body.to_lowercase(),
                    'U' => body.to_uppercase(),
                    _ => body
                        .chars()
                        .flat_map(|c| -> Box<dyn Iterator<Item = char>> {
                            if c.is_uppercase() {
                                Box::new(c.to_lowercase())
                            } else {
                                Box::new(c.to_uppercase())
                            }
                        })
                        .collect(),
                };
                put(ed, a, b, &turned)
            }
            '=' => ed.set_caret(a),
            'y' => {
                let text = if lines && !body.ends_with('\n') {
                    body + "\n"
                } else {
                    body
                };
                self.store(reg, &text, lines, true);
                ed.set_caret(if lines { ed.focus.min(a).max(a) } else { a })
            }
            _ => {
                let text = if lines && !body.ends_with('\n') {
                    body.clone() + "\n"
                } else {
                    body.clone()
                };
                self.store(reg, &text, lines, false);
                let (mut from, mut to) = (a, b);
                if lines && op == 'c' {
                    if body.ends_with('\n') {
                        to -= 1
                    }
                } else if lines && b == ed.text.len() && a > 0 && !body.ends_with('\n') {
                    from -= 1
                }
                put(ed, from, to, "");
                if lines && op == 'd' {
                    let at = from.min(ed.text.len());
                    let at = if at == ed.text.len() && at > 0 && ed.text.ends_with('\n') {
                        start(&ed.text, at - 1)
                    } else {
                        at
                    };
                    ed.set_caret(first(&ed.text, at))
                }
            }
        }
        if op == 'c' {
            self.begin(ed, 1)
        } else {
            self.reset(true)
        }
    }
    /// Enter Insert mode here.
    fn begin(&mut self, ed: &TextEdit, copies: usize) {
        self.reset(false);
        self.session = Some(Session {
            at: ed.focus,
            tail: ed.text.len() - ed.focus,
            copies,
        })
    }
    /// Leave Insert mode, keeping what was typed for `.` and adding the copies a count asked for.
    fn finish(&mut self, ed: &mut TextEdit) {
        if let Some(s) = self.session.take()
            && let Some(to) = ed.text.len().checked_sub(s.tail)
            && let Some(typed) = ed.text.get(s.at..to).map(str::to_owned)
        {
            for _ in 1..s.copies {
                ed.insert(&typed)
            }
            if !self.replaying {
                self.dot.typed = typed
            }
        }
        let i = ed.focus;
        let t = &ed.text;
        ed.set_caret(prev(t, i).max(start(t, i)));
        self.marks.insert('^', i);
        self.reset(true)
    }
    fn select(&mut self, ed: &mut TextEdit, anchor: usize, pos: usize, lines: bool) {
        let limit = |x: usize| x.min(ed.text.len());
        let (anchor, pos) = (limit(anchor), limit(pos));
        self.visual = Some((anchor, pos, lines));
        self.last_visual = self.visual;
        let (a, b) = (anchor.min(pos), anchor.max(pos));
        if lines {
            ed.set_selection(start(&ed.text, a), next(&ed.text, end(&ed.text, b)))
        } else {
            ed.set_selection(a, next(&ed.text, b))
        }
    }
    fn paste(&mut self, ed: &mut TextEdit, reg: Reg, before: bool, n: usize, after: bool) {
        if reg.text.is_empty() {
            return;
        }
        let i = ed.focus;
        let t = &ed.text;
        if reg.lines {
            let body = reg.text.strip_suffix('\n').unwrap_or(&reg.text);
            let body = vec![body; n].join("\n");
            let at = if before { start(t, i) } else { end(t, i) };
            ed.set_caret(at);
            ed.insert(&if before {
                format!("{body}\n")
            } else {
                format!("\n{body}")
            });
            let from = if before { at } else { at + 1 };
            ed.set_caret(if after {
                (from + body.len() + 1).min(ed.text.len())
            } else {
                first(&ed.text, from)
            })
        } else {
            let at = if before || empty(t, i) || i == t.len() {
                i
            } else {
                next(t, i).min(end(t, i))
            };
            let body = reg.text.repeat(n);
            ed.set_caret(at);
            ed.insert(&body);
            let to = at + body.len();
            ed.set_caret(if after { to } else { prev(&ed.text, to) })
        }
    }
    fn remember(&mut self, i: usize) {
        self.jumps.retain(|x| *x != i);
        self.jumps.push(i);
        self.jump = self.jumps.len()
    }
    fn run(&mut self, ed: &mut TextEdit, c: &Cmd, act: &mut String) {
        let n = c.count.max(1);
        let what = c.what.as_str();
        let i = self.visual.map_or(ed.focus, |v| v.1).min(ed.text.len());
        // Objects, alone in Visual mode or after an operator.
        if what.len() > 1 && what.starts_with(['i', 'a']) {
            let kind = what[1..].chars().next().unwrap();
            if let Some((a, b, lines)) = object(&ed.text, i, kind, what.starts_with('a')) {
                match c.op {
                    Some(op) => self.operate(ed, op, c.reg, (a, b, lines), 1),
                    None if b > a => {
                        let was = self.visual.is_some_and(|v| v.2);
                        let to = prev(&ed.text, b);
                        self.select(ed, a, to, lines || was)
                    }
                    None => {}
                }
            }
            return;
        }
        if let Some(op) = c.op.filter(|_| what == "line") {
            let mut b = i;
            let steps = if matches!(op, '>' | '<') { 1 } else { 0 };
            for _ in 1..n {
                b = down(&ed.text, b).unwrap_or(b)
            }
            let t = &ed.text;
            let mut a = start(t, i);
            // `cc` on a list item keeps its marker.
            if op == 'c' && n == 1 {
                a = crate::editor::lead(t, i).max(first(t, i));
                let b = end(t, i);
                return self.operate(ed, 'c', c.reg, (a, b, false), 1);
            }
            a = a.min(b);
            let range = (a, next(t, end(t, b)), true);
            return self.operate(ed, op, c.reg, range, steps);
        }
        let text = ed.text.clone();
        let t = text.as_str();
        if let Some((to, reach)) = self.motion(t, i, what, c.count, c.op) {
            if let Some(op) = c.op {
                let (a, b) = (i.min(to), i.max(to));
                let range = match reach {
                    Reach::Lines => (start(t, a), next(t, end(t, b)), true),
                    Reach::Inclusive => (a, next(t, b).min(end(t, b).max(b)), false),
                    Reach::Exclusive => (a, b, false),
                };
                if range.0 < range.1 || op == 'c' {
                    self.operate(ed, op, c.reg, range, 1)
                }
            } else {
                if matches!(
                    what,
                    "G" | "gg" | "n" | "N" | "*" | "#" | "%" | "{" | "}" | "(" | ")" | "]]" | "[["
                ) || what.starts_with(['\'', '`'])
                {
                    self.remember(i)
                }
                match self.visual {
                    Some((anchor, _, lines)) => self.select(ed, anchor, to, lines),
                    // Normal mode rests on a character, never past the last one.
                    None => ed.set_caret(to.min(last(t, to.min(t.len())))),
                }
            }
            return;
        }
        if c.op.is_some() {
            return;
        }
        match what {
            " t" => return *act = "checkbox".into(),
            " x" => return *act = "task".into(),
            _ => {}
        }
        if self.visual.is_some() {
            return self.run_visual(ed, c);
        }
        let mut chars = what.chars();
        let (k, arg) = (chars.next().unwrap_or(' '), chars.next());
        match (k, arg) {
            ('v' | 'V', _) => self.select(ed, i, i, k == 'V'),
            ('i', _) => self.begin(ed, n),
            ('a', _) => {
                ed.set_caret(next(t, i).min(end(t, i)));
                self.begin(ed, n)
            }
            ('A', _) => {
                ed.set_caret(end(t, i));
                self.begin(ed, n)
            }
            ('I', _) => {
                ed.set_caret(first(t, i).max(crate::editor::lead(t, i)));
                self.begin(ed, n)
            }
            ('g', Some('I')) => {
                ed.set_caret(start(t, i));
                self.begin(ed, n)
            }
            ('g', Some('i')) => {
                let at = self.marks.get(&'^').copied().unwrap_or(i).min(t.len());
                ed.set_caret(t.floor_char_boundary(at));
                self.begin(ed, n)
            }
            ('o' | 'O', _) => {
                let (a, b) = (start(t, i), end(t, i));
                // A list goes on: the new line gets the next marker.
                let mark = crate::editor::continuation(t, i)
                    .unwrap_or_else(|| t[a..first(t, i)].to_owned());
                if k == 'o' {
                    ed.set_caret(b);
                    ed.insert(&format!("\n{mark}"))
                } else {
                    let mark = if mark.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                        t[a..crate::editor::lead(t, i)].to_owned()
                    } else {
                        mark
                    };
                    ed.set_caret(a);
                    ed.insert(&format!("{mark}\n"));
                    ed.set_caret(a + mark.len())
                }
                crate::editor::renumber(ed);
                self.begin(ed, 1)
            }
            ('R', _) => {
                self.begin(ed, 1);
                self.replace = true
            }
            ('x' | '\x7f' | 's', _) => {
                let mut b = i;
                for _ in 0..n {
                    b = next(t, b).min(end(t, i))
                }
                let op = if k == 's' { 'c' } else { 'd' };
                if b > i || op == 'c' {
                    self.operate(ed, op, c.reg, (i, b, false), 1)
                }
            }
            ('X', _) => {
                let mut a = i;
                let floor = start(t, i).max(crate::editor::lead(t, i));
                for _ in 0..n {
                    a = prev(t, a).max(floor)
                }
                if a < i {
                    self.operate(ed, 'd', c.reg, (a, i, false), 1)
                }
            }
            ('D' | 'C', _) => {
                let mut b = i;
                for _ in 1..n {
                    b = down(t, b).unwrap_or(b)
                }
                let op = k.to_ascii_lowercase();
                self.operate(ed, op, c.reg, (i, end(t, b), false), 1)
            }
            ('S', _) => {
                let again = Cmd {
                    op: Some('c'),
                    what: "line".into(),
                    ..c.clone()
                };
                self.run(ed, &again, act)
            }
            ('Y', _) => self.operate(ed, 'y', c.reg, (i, end(t, i), false), 1),
            ('p' | 'P', _) => {
                let reg = self.fetch(c.reg);
                self.paste(ed, reg, k == 'P', n, false)
            }
            ('g', Some(p @ ('p' | 'P'))) => {
                let reg = self.fetch(c.reg);
                self.paste(ed, reg, p == 'P', n, true)
            }
            ('J', _) | ('g', Some('J')) => {
                for _ in 0..n.max(2) - 1 {
                    join(ed, k == 'J')
                }
            }
            ('r', Some(ch)) => {
                let mut b = i;
                for _ in 0..n {
                    if b >= end(t, i) {
                        return;
                    }
                    b = next(t, b)
                }
                put(ed, i, b, &ch.to_string().repeat(n));
                if ch != '\n' {
                    let to = i + ch.len_utf8() * (n - 1);
                    ed.set_caret(to)
                }
            }
            ('~', _) => {
                let mut b = i;
                for _ in 0..n {
                    b = next(t, b).min(end(t, i))
                }
                if b > i {
                    self.operate(ed, '~', c.reg, (i, b, false), 1);
                    ed.set_caret(b.min(last(&ed.text, i)))
                }
            }
            ('u', _) => {
                for _ in 0..n {
                    ed.undo()
                }
                ed.set_caret(ed.range().0)
            }
            ('\x12', _) => {
                for _ in 0..n {
                    ed.redo()
                }
                ed.set_caret(ed.range().0)
            }
            ('\x01' | '\x18', _) => {
                let by = if k == '\x01' { n as i64 } else { -(n as i64) };
                increment(ed, by)
            }
            ('.', _) => self.again(ed, c.count, act),
            ('m', Some(m)) => {
                self.marks.insert(m, i);
            }
            ('q', Some(r)) => self.recording = Some((r, String::new())),
            ('@', Some(r)) => {
                let r = if r == '@' {
                    self.last_macro.unwrap_or(r)
                } else {
                    r
                };
                self.last_macro = Some(r);
                if let Some(keys) = self.macros.get(&r).cloned().filter(|_| !self.replaying) {
                    self.replaying = true;
                    ed.undo_group(|ed| {
                        for _ in 0..n.min(1000) {
                            self.play(ed, &keys, act)
                        }
                    });
                    self.replaying = false
                }
            }
            ('\x0f' | '\t', _) => {
                if k == '\x0f' {
                    if self.jump == self.jumps.len() {
                        self.remember(i);
                        self.jump -= 1
                    }
                    self.jump = self.jump.saturating_sub(1)
                } else {
                    self.jump = (self.jump + 1).min(self.jumps.len().saturating_sub(1))
                }
                if let Some(&at) = self.jumps.get(self.jump) {
                    ed.set_caret(t.floor_char_boundary(at.min(t.len())))
                }
            }
            ('\x04' | '\x15' | '\x06' | '\x02', _) => {
                let lines = if matches!(k, '\x04' | '\x15') { 14 } else { 28 };
                let way = if matches!(k, '\x04' | '\x06') {
                    "j"
                } else {
                    "k"
                };
                if let Some((to, _)) = self.motion(t, i, way, lines * n, None) {
                    ed.set_caret(to)
                }
            }
            ('z', Some(z)) => {
                *act = match z {
                    'z' | '.' => "view-center",
                    't' | '\n' => "view-top",
                    'b' | '-' => "view-bottom",
                    'a' => "fold-all",
                    'o' | 'O' => "fold-open",
                    'c' | 'C' => "fold-close",
                    'M' | 'm' => "folds-close",
                    'R' | 'r' | 'n' => "folds-open",
                    _ => "",
                }
                .into()
            }
            ('Z', Some('Z' | 'Q')) => *act = "quit".into(),
            ('g', Some('v')) => {
                if let Some((a, b, lines)) = self.last_visual {
                    let fit = |x: usize| t.floor_char_boundary(x.min(t.len()));
                    self.select(ed, fit(a), fit(b), lines)
                }
            }
            ('g', Some('t')) if c.count > 0 => *act = format!("tab:{}", c.count - 1),
            ('g', Some('t')) => *act = "next-tab".into(),
            ('g', Some('T')) => *act = "prev-tab".into(),
            ('g', Some('x' | 'd' | 'f')) => *act = "follow".into(),
            (' ', _) if what == " mr" => *act = "reading".into(),
            ('?', _) => *act = "keys".into(),
            (':', _) => {
                self.command = if c.count > 0 {
                    format!(":.,.+{}", c.count - 1)
                } else {
                    ":".into()
                };
                self.recall = self.history.len()
            }
            ('/', _) => {
                self.command = k.into();
                self.recall = self.history.len()
            }
            ('&', _) => {
                if let Some(s) = self
                    .history
                    .iter()
                    .rev()
                    .find(|h| h.trim_start_matches([':', '%']).starts_with("s/"))
                    .cloned()
                {
                    self.execute(ed, &format!(":{}", s.trim_start_matches([':', '%'])), act)
                }
            }
            _ => {}
        }
    }
    fn run_visual(&mut self, ed: &mut TextEdit, c: &Cmd) {
        let Some((anchor, pos, lines)) = self.visual else {
            return;
        };
        let t = &ed.text;
        let (lo, hi) = (anchor.min(pos), anchor.max(pos));
        let range = if lines {
            (start(t, lo), next(t, end(t, hi)), true)
        } else {
            (lo, next(t, hi), false)
        };
        let whole = (start(t, lo), next(t, end(t, hi)), true);
        let mut chars = c.what.chars();
        let (k, arg) = (chars.next().unwrap_or(' '), chars.next());
        match (k, arg) {
            ('d' | 'x' | '\x7f', _) => self.operate(ed, 'd', c.reg, range, 1),
            ('c' | 's', _) => self.operate(ed, 'c', c.reg, range, 1),
            ('y', _) => self.operate(ed, 'y', c.reg, range, 1),
            ('X' | 'D', _) => self.operate(ed, 'd', c.reg, whole, 1),
            ('Y', _) => self.operate(ed, 'y', c.reg, whole, 1),
            ('C' | 'S' | 'R', _) => self.operate(ed, 'c', c.reg, whole, 1),
            ('>' | '<', _) => self.operate(ed, k, c.reg, whole, c.count.max(1)),
            ('u' | 'U' | '~', _) => self.operate(ed, k, c.reg, range, 1),
            ('g', Some(o @ ('u' | 'U' | '~'))) => self.operate(ed, o, c.reg, range, 1),
            ('J', _) | ('g', Some('J')) => {
                let n = t[lo..hi].matches('\n').count().max(1);
                ed.set_caret(lo);
                self.reset(true);
                for _ in 0..n {
                    join(ed, k == 'J')
                }
            }
            ('r', Some(ch)) => {
                let text: String = t[range.0..range.1]
                    .graphemes(true)
                    .map(|g| if g == "\n" { '\n' } else { ch })
                    .collect();
                put(ed, range.0, range.1, &text);
                self.reset(true)
            }
            ('p' | 'P', _) => {
                let reg = self.fetch(c.reg);
                let old = t[range.0..range.1].to_owned();
                let text = match (reg.lines, lines) {
                    (true, false) => format!("\n{}", reg.text),
                    (false, true) => format!("{}\n", reg.text),
                    _ => reg.text,
                };
                put(ed, range.0, range.1, &text);
                self.reset(true);
                if k == 'p' {
                    self.store(None, &old, lines, false)
                }
            }
            ('o' | 'O', _) => self.select(ed, pos, anchor, lines),
            ('v' | 'V', _) => {
                if lines == (k == 'V') {
                    ed.set_caret(pos);
                    self.reset(true)
                } else {
                    self.select(ed, anchor, pos, k == 'V')
                }
            }
            ('I' | 'A', _) => {
                ed.set_caret(if k == 'I' { range.0 } else { next(t, hi) });
                self.begin(ed, 1)
            }
            (':', _) => {
                self.command = ":'<,'>".into();
                self.recall = self.history.len();
                self.visual = None;
                ed.set_caret(lo)
            }
            ('/' | '?', _) => {
                self.command = k.into();
                self.recall = self.history.len()
            }
            _ => {}
        }
    }
    /// `.`: run the last change again here.
    fn again(&mut self, ed: &mut TextEdit, count: usize, act: &mut String) {
        let dot = self.dot.clone();
        if dot.keys.is_empty() || self.replaying && self.recording.is_some() {
            return;
        }
        let was = std::mem::replace(&mut self.replaying, true);
        ed.undo_group(|ed| {
            if let Some((lines, n)) = dot.visual {
                let t = &ed.text;
                let mut b = ed.focus;
                for _ in 1..n {
                    b = if lines {
                        down(t, b).unwrap_or(b)
                    } else {
                        next(t, b).min(last(t, b))
                    }
                }
                let a = ed.focus;
                self.select(ed, a, b, lines)
            }
            if let Parse::Do(mut c) = parse(&dot.keys, dot.visual.is_some()) {
                if count > 0 {
                    c.count = count
                }
                self.run(ed, &c, act);
            }
            if self.insert {
                ed.insert(&dot.typed);
                self.finish(ed)
            }
        });
        self.replaying = was;
        self.dot = dot
    }
    /// Feed recorded keys back through the same handler.
    fn play(&mut self, ed: &mut TextEdit, keys: &str, act: &mut String) {
        for k in keys.chars() {
            let (key, ctrl) = match k {
                '\n' => (Key::Enter, false),
                '\x1b' => (Key::Escape, false),
                '\x08' => (Key::Backspace, false),
                '\x7f' => (Key::Delete, false),
                '\t' => (Key::Tab, false),
                c if crate::keymap::ARROWS.iter().any(|a| a.1 == c) => (
                    crate::keymap::ARROWS
                        .iter()
                        .find(|a| a.1 == c)
                        .map_or(Key::Left, |a| a.2.clone()),
                    false,
                ),
                c if c.is_control() => (Key::Text(((c as u8 + 96) as char).into()), true),
                c => (Key::Text(c.to_string()), false),
            };
            let ev = KeyEvent {
                key,
                mods: rune::Mods {
                    ctrl,
                    ..Default::default()
                },
            };
            if !self.handle(ed, &ev, act) && self.insert {
                type_into(ed, &ev)
            }
        }
    }
    /// A `:` command line.
    fn execute(&mut self, ed: &mut TextEdit, cmd: &str, act: &mut String) {
        static RANGE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:(?P<all>%)|(?P<a>\d+|\.|\$|'.)(?:,(?P<b>\d+|\.|\$|'.)(?:\+(?P<n>\d+))?)?)?\s*(?P<rest>.*)$").unwrap()
        });
        let t = ed.text.clone();
        let Some(m) = RANGE.captures(cmd.trim_start_matches(':').trim()) else {
            return;
        };
        let place = |s: &str| -> usize {
            match s {
                "." => ed.focus,
                "$" => t.len(),
                "'<" | "'>" => self.last_visual.map_or(ed.focus, |v| {
                    let v = if s == "'<" {
                        v.0.min(v.1)
                    } else {
                        v.0.max(v.1)
                    };
                    t.floor_char_boundary(v.min(t.len()))
                }),
                s if s.starts_with('\'') => {
                    let at = s.chars().nth(1).and_then(|c| self.marks.get(&c));
                    t.floor_char_boundary(at.copied().unwrap_or(ed.focus).min(t.len()))
                }
                s => line(&t, s.parse().unwrap_or(1)),
            }
        };
        let given = m.name("all").is_some() || m.name("a").is_some();
        let (a, mut b) = if m.name("all").is_some() {
            (0, t.len())
        } else {
            let a = m.name("a").map_or(ed.focus, |x| place(x.as_str()));
            (a, m.name("b").map_or(a, |x| place(x.as_str())))
        };
        for _ in 0..m.name("n").map_or(0, |n| n.as_str().parse().unwrap_or(0)) {
            b = down(&t, b).unwrap_or(b)
        }
        let (a, b) = (start(&t, a.min(b)), next(&t, end(&t, a.max(b))));
        let rest = &m["rest"];
        if rest.is_empty() {
            if given {
                self.remember(ed.focus);
                ed.set_caret(first(&t, start(&t, b.saturating_sub(1).max(a))))
            }
            return;
        }
        // Substitute: the character after `s` is the separator.
        if let Some(sub) = rest.strip_prefix('s')
            && let Some(sep) = sub.chars().next().filter(|c| c.is_ascii_punctuation())
        {
            let mut parts = vec![String::new()];
            let mut chars = sub[sep.len_utf8()..].chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some(x) if x == sep => parts.last_mut().unwrap().push(x),
                        Some(x) => {
                            let part = parts.last_mut().unwrap();
                            part.push('\\');
                            part.push(x)
                        }
                        None => {}
                    }
                } else if c == sep && parts.len() < 3 {
                    parts.push(String::new())
                } else {
                    parts.last_mut().unwrap().push(c)
                }
            }
            parts.resize(3, String::new());
            let find = if parts[0].is_empty() {
                self.search.clone()
            } else {
                parts[0].clone()
            };
            let find = if parts[2].contains('i') {
                format!("(?i){find}")
            } else {
                find
            };
            let Some(re) = pattern(&find) else { return };
            // Vim's \1, & and \n, written the way the regex crate reads them.
            let mut with = String::new();
            let mut chars = parts[1].chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => match chars.next() {
                        Some('n' | 'r') => with.push('\n'),
                        Some('t') => with.push('\t'),
                        Some(d) if d.is_ascii_digit() => with.push_str(&format!("${{{d}}}")),
                        Some(x) => with.push(x),
                        None => {}
                    },
                    '&' => with.push_str("${0}"),
                    '$' => with.push_str("$$"),
                    c => with.push(c),
                }
            }
            let all = parts[2].contains('g');
            let mut hits = 0;
            let changed: String = t[a..b]
                .split_inclusive('\n')
                .map(|l| {
                    let (body, tail) = l.strip_suffix('\n').map_or((l, ""), |x| (x, "\n"));
                    hits += re
                        .find_iter(body)
                        .take(if all { usize::MAX } else { 1 })
                        .count();
                    let limit = if all { 0 } else { 1 };
                    re.replacen(body, limit, with.as_str()).into_owned() + tail
                })
                .collect();
            if hits > 0 {
                put(ed, a, b, &changed)
            }
            self.search = find;
            *act = format!("say:{hits} replacement{}", if hits == 1 { "" } else { "s" });
            return;
        }
        let (name, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        match name.trim_end_matches('!') {
            "d" | "delete" => self.operate(ed, 'd', None, (a, b, true), 1),
            "y" | "yank" => self.operate(ed, 'y', None, (a, b, true), 1),
            ">" | "<" => {
                let op = name.chars().next().unwrap();
                self.operate(ed, op, None, (a, b, true), 1)
            }
            "sort" => {
                let (a, b) = if given { (a, b) } else { (0, t.len()) };
                let mut lines: Vec<&str> = t[a..b].lines().collect();
                lines.sort();
                if name.ends_with('!') {
                    lines.reverse()
                }
                let end = if t[a..b].ends_with('\n') { "\n" } else { "" };
                put(ed, a, b, &(lines.join("\n") + end))
            }
            "u" | "undo" => ed.undo(),
            "red" | "redo" => ed.redo(),
            "noh" | "nohl" | "nohlsearch" => self.lit = false,
            "e" | "edit" | "find" | "tabe" | "tabedit" | "tabnew" if !arg.is_empty() => {
                *act = format!("find:{arg}")
            }
            "se" | "set" => {
                // `m` has lost a `!` at its end, which is how Vim turns an option over.
                let flip = cmd.trim_end().ends_with('!');
                *act = match arg.trim_end_matches('!') {
                    "nu" | "number" if flip => "lines".into(),
                    "invnu" | "invnumber" => "lines".into(),
                    "nu" | "number" => "lines:on".into(),
                    "nonu" | "nonumber" => "lines:off".into(),
                    "rnu" | "relativenumber" if flip => "relative".into(),
                    "invrnu" | "invrelativenumber" => "relative".into(),
                    "rnu" | "relativenumber" => "relative:on".into(),
                    "nornu" | "norelativenumber" => "relative:off".into(),
                    other => format!("say:Not an option here: {other}"),
                }
            }
            name => {
                *act = match name {
                    "w" | "write" | "wa" | "up" => "save",
                    "q" | "quit" | "wq" | "x" | "xit" | "bd" | "bdelete" | "tabc" | "tabclose"
                    | "clo" => "quit",
                    "qa" | "wqa" | "xa" | "qall" => "quit-all",
                    "tabo" | "tabonly" | "on" | "only" => "only-tab",
                    "tabn" | "tabnext" | "bn" | "bnext" => "next-tab",
                    "tabp" | "tabprevious" | "bp" | "bprevious" => "prev-tab",
                    "tabnew" | "enew" | "new" => "new",
                    "e" | "edit" | "find" | "ls" | "buffers" | "tabe" => "find",
                    "theme" | "colorscheme" | "colo" => "theme",
                    "font" => "font",
                    "vs" | "vsp" | "vsplit" => "pane-right",
                    "sp" | "split" => "pane-down",
                    "read" => "reading",
                    "format" | "fmt" | "tidy" => "format",
                    "h" | "help" => "keys",
                    "map" | "nmap" | "imap" | "vmap" => "keymaps",
                    "" => "",
                    other => {
                        *act = format!("say:Not a command: {other}");
                        return;
                    }
                }
                .into()
            }
        }
    }
    fn command_key(&mut self, ed: &mut TextEdit, event: &KeyEvent, act: &mut String) {
        match &event.key {
            Key::Text(s) if event.mods.ctrl => match s.as_str() {
                "u" => self.command.truncate(1),
                "w" => {
                    let cut = self.command.trim_end().rfind(' ').map_or(1, |x| x + 1);
                    self.command.truncate(cut.max(1))
                }
                "c" | "[" => self.command.clear(),
                "r" => self.ctrl_r = true,
                _ => {}
            },
            Key::Text(s) if std::mem::take(&mut self.ctrl_r) => {
                let reg = self.fetch(s.chars().next());
                self.command.push_str(reg.text.trim_end())
            }
            Key::Text(s) => self.command.push_str(s),
            Key::Backspace => {
                self.command.pop();
            }
            Key::Up | Key::Down => {
                let kind = self.command.chars().next();
                let past: Vec<_> = self
                    .history
                    .iter()
                    .filter(|h| h.chars().next() == kind)
                    .cloned()
                    .collect();
                let at = self.recall.min(past.len());
                let at = if event.key == Key::Up {
                    at.saturating_sub(1)
                } else {
                    at + 1
                };
                self.recall = at;
                if let Some(h) = past.get(at) {
                    self.command = h.clone()
                } else if event.key == Key::Down {
                    self.command.truncate(1)
                }
            }
            Key::Enter => {
                let cmd = std::mem::take(&mut self.command);
                if cmd.len() > 1 {
                    self.history.retain(|h| *h != cmd);
                    self.history.push(cmd.clone())
                }
                if let Some(term) = cmd.strip_prefix(['/', '?']) {
                    if !term.is_empty() {
                        self.search = term.into()
                    }
                    self.backward = cmd.starts_with('?');
                    self.lit = true;
                    let i = self.visual.map_or(ed.focus, |v| v.1);
                    match self.next_match(&ed.text, i, self.backward) {
                        Some(to) => {
                            self.remember(i);
                            match self.visual {
                                Some((a, _, lines)) => self.select(ed, a, to, lines),
                                None => ed.set_caret(to),
                            }
                        }
                        None => *act = format!("say:No match for {}", self.search),
                    }
                } else {
                    self.execute(ed, &cmd, act)
                }
            }
            _ => {}
        }
    }
    /// Insert-mode keys that Vim adds to ordinary typing.
    fn insert_key(&mut self, ed: &mut TextEdit, event: &KeyEvent) -> bool {
        let i = ed.focus;
        let Key::Text(k) = &event.key else {
            return false;
        };
        if event.mods.ctrl {
            let t = &ed.text;
            let floor = start(t, i).max(crate::editor::lead(t, i).min(i));
            match k.as_str() {
                "[" | "c" => self.finish(ed),
                "w" | "u" => {
                    let a = if k == "u" {
                        floor
                    } else {
                        word_back(t, i, false).max(floor)
                    };
                    let a = if a == i { prev(t, i) } else { a };
                    ed.set_selection(a, i);
                    ed.insert("")
                }
                "h" => {
                    ed.set_selection(prev(t, i), i);
                    ed.insert("")
                }
                "r" => self.ctrl_r = true,
                "t" | "d" => crate::editor::shift(ed, k == "t"),
                _ => return false,
            }
            return true;
        }
        if event.mods.alt {
            return false;
        }
        if std::mem::take(&mut self.ctrl_r) {
            let reg = self.fetch(k.chars().next());
            ed.insert(&reg.text);
            return true;
        }
        if self.replace {
            let to = next(&ed.text, i).min(end(&ed.text, i).max(i));
            ed.set_selection(i, to);
            ed.insert(k);
            return true;
        }
        false
    }
    fn handle(&mut self, ed: &mut TextEdit, event: &KeyEvent, act: &mut String) -> bool {
        if event.mods.cmd || matches!(event.key, Key::Command(_)) {
            return false;
        }
        // Each key as one character: control keys take their ASCII control codes.
        let code: String = match &event.key {
            Key::Text(k) if event.mods.ctrl => match k.chars().next() {
                Some(c @ 'a'..='z') => ((c as u8 - 96) as char).into(),
                Some('[') => "\x1b".into(),
                _ => return true,
            },
            Key::Text(k) => k.clone(),
            Key::Escape => "\x1b".into(),
            Key::Enter => "\n".into(),
            Key::Backspace => "\x08".into(),
            Key::Delete => "\x7f".into(),
            Key::Tab => "\t".into(),
            Key::Left => "h".into(),
            Key::Right => "l".into(),
            Key::Up => "k".into(),
            Key::Down => "j".into(),
            Key::Home => "0".into(),
            Key::End => "$".into(),
            _ => return false,
        };
        if !self.replaying
            && let Some((_, keys)) = &mut self.recording
        {
            keys.push_str(&code)
        }
        if code == "\x1b" || code == "\x03" {
            if !self.command.is_empty() {
                self.command.clear()
            } else if self.insert {
                self.finish(ed)
            } else {
                let at = self.visual.map_or(ed.focus, |v| v.1.min(ed.text.len()));
                ed.set_caret(ed.text.floor_char_boundary(at));
                self.lit = false;
                self.reset(true)
            }
            return true;
        }
        if !self.command.is_empty() {
            self.command_key(ed, event, act);
            return true;
        }
        if self.insert {
            return self.insert_key(ed, event);
        }
        // A selection made with the mouse, or moved by it, becomes a Visual one.
        let (lo, hi) = ed.range();
        let held = self.visual.is_some_and(|(a, b, lines)| {
            let t = &ed.text;
            let (a, b) = (a.min(b), a.max(b));
            b <= t.len()
                && t.is_char_boundary(a)
                && t.is_char_boundary(b)
                && lo == if lines { start(t, a) } else { a }
        });
        if !held {
            self.visual = None;
            if lo != hi {
                let to = prev(&ed.text, hi);
                self.select(ed, lo, to, false)
            }
        }
        self.pending.push_str(&code);
        if self.pending == "q"
            && let Some((r, mut keys)) = self.recording.take()
        {
            self.pending.clear();
            keys.pop();
            self.macros.insert(r, keys);
            return true;
        }
        let visual = self.visual;
        match parse(&self.pending, visual.is_some()) {
            Parse::More => {}
            Parse::Bad => self.pending.clear(),
            Parse::Do(c) => {
                let keys = std::mem::take(&mut self.pending);
                let changes = match c.op {
                    Some(op) => op != 'y',
                    None if visual.is_some() => {
                        c.what.starts_with([
                            'd', 'x', 'c', 's', 'X', 'D', 'C', 'S', 'R', '>', '<', 'u', 'U', '~',
                            'J', 'r', 'p', 'P', '\x7f',
                        ]) || matches!(c.what.as_str(), "gu" | "gU" | "g~" | "gJ")
                    }
                    None => {
                        matches!(
                            c.what.as_str(),
                            "i" | "a"
                                | "I"
                                | "A"
                                | "o"
                                | "O"
                                | "s"
                                | "S"
                                | "R"
                                | "x"
                                | "X"
                                | "D"
                                | "C"
                                | "p"
                                | "P"
                                | "gp"
                                | "gP"
                                | "J"
                                | "gJ"
                                | "~"
                                | "gi"
                                | "gI"
                                | "\x7f"
                                | "\x01"
                                | "\x18"
                        ) || c.what.starts_with('r')
                    }
                };
                if changes && !self.replaying {
                    self.dot = Dot {
                        keys,
                        typed: String::new(),
                        visual: visual.map(|(a, b, lines)| {
                            let t = &ed.text[a.min(b)..a.max(b)];
                            let n = if lines {
                                t.matches('\n').count()
                            } else {
                                t.graphemes(true).count()
                            };
                            (lines, n + 1)
                        }),
                    }
                }
                self.run(ed, &c, act)
            }
        }
        if !self.insert && self.visual.is_none() {
            // The cursor rests on text, never on a list marker.
            let i = ed.focus;
            let rest = i.min(last(&ed.text, i));
            let to = rest.max(crate::editor::lead(&ed.text, i));
            if to != i || ed.anchor != i {
                ed.set_caret(to)
            }
        }
        true
    }
}
/// Join the next line onto this one, with a space and without its list marker when `spaced`.
fn join(ed: &mut TextEdit, spaced: bool) {
    let t = &ed.text;
    let e = end(t, ed.focus);
    if e >= t.len() {
        return;
    }
    let mut to = e + 1;
    let mut with = "";
    if spaced {
        to = first(t, to).max(crate::editor::lead(t, to));
        if to < end(t, e + 1) && !t[..e].ends_with([' ', '\n']) && e > 0 {
            with = " "
        }
    }
    put(ed, e, to, with)
}
/// Add to the number under or after the cursor.
fn increment(ed: &mut TextEdit, by: i64) {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-?\d+").unwrap());
    let a = start(&ed.text, ed.focus);
    let line = &ed.text[a..end(&ed.text, a)];
    if let Some(m) = NUM.find_iter(line).find(|m| a + m.end() > ed.focus)
        && let Ok(n) = m.as_str().parse::<i64>()
    {
        let new = n.saturating_add(by).to_string();
        let at = a + m.start();
        put(ed, at, a + m.end(), &new);
        ed.set_caret(at + new.len() - 1)
    }
}
/// What the editor itself does with a key while typing, for macros and unfocused keys.
pub fn type_into(ed: &mut TextEdit, ev: &KeyEvent) {
    if crate::editor::typing_key(ed, ev) {
        return;
    }
    match &ev.key {
        Key::Text(s) if !ev.mods.ctrl && !ev.mods.cmd => ed.insert(s),
        Key::Enter => ed.insert("\n"),
        Key::Backspace => {
            let (a, b) = ed.range();
            let a = if a == b { prev(&ed.text, a) } else { a };
            ed.set_selection(a, b);
            ed.insert("")
        }
        Key::Delete => {
            let (a, b) = ed.range();
            let b = if a == b { next(&ed.text, b) } else { b };
            ed.set_selection(a, b);
            ed.insert("")
        }
        Key::Left => ed.set_caret(prev(&ed.text, ed.focus)),
        Key::Right => ed.set_caret(next(&ed.text, ed.focus)),
        Key::Home => ed.set_caret(start(&ed.text, ed.focus)),
        Key::End => ed.set_caret(end(&ed.text, ed.focus)),
        Key::Up => {
            if let Some(i) = up(&ed.text, ed.focus) {
                ed.set_caret(i)
            }
        }
        Key::Down => {
            if let Some(i) = down(&ed.text, ed.focus) {
                ed.set_caret(i)
            }
        }
        _ => {}
    }
}
/// Press keys for a keymap. Returns whether the note changed.
pub fn press(s: &mut State, keys: &str) -> bool {
    let old = s.edit.text.clone();
    if s.settings.vim {
        s.vim.play(&mut s.edit, keys, &mut s.action)
    } else {
        // Without Vim there is only typing.
        for c in keys.chars().filter(|c| *c != '\x1b') {
            let key = match c {
                '\n' => Key::Enter,
                '\t' => Key::Tab,
                '\x08' => Key::Backspace,
                '\x7f' => Key::Delete,
                c if c.is_control() => continue,
                c => match crate::keymap::ARROWS.iter().find(|a| a.1 == c) {
                    Some(a) => a.2.clone(),
                    None => Key::Text(c.into()),
                },
            };
            let mods = rune::Mods::NONE;
            type_into(&mut s.edit, &KeyEvent { key, mods })
        }
    }
    s.edit.text != old
}
pub fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let before = (s.edit.text.len(), s.vim.insert);
    let old = (!s.vim.insert).then(|| s.edit.text.clone());
    let handled = s.vim.handle(&mut s.edit, event, &mut s.action);
    if handled
        && s.current.is_some()
        && (before.0 != s.edit.text.len()
            || before.1 && s.vim.replace
            || old.is_some_and(|t| t != s.edit.text))
    {
        s.changed(tx)
    }
    handled
}
