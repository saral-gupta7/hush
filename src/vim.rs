//! Vim motions use grapheme boundaries. Rune selections and Markdown ranges use UTF-8 bytes.
use super::*;
use regex::RegexBuilder;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Insert,
    Visual,
    VisualLine,
    Command,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERT",
            Mode::Visual => "VISUAL",
            Mode::VisualLine => "V-LINE",
            Mode::Command => "COMMAND",
        }
    }
}
#[derive(Default)]
pub struct Vim {
    pub insert: bool,
    pending: String,
    count: usize,
    visual: Option<(usize, usize, bool)>,
    register: String,
    lines: bool,
    command: String,
    search: String,
    last_j: Option<(f64, usize)>,
    maps: Mappings,
}
#[derive(Default)]
struct Mappings {
    jk: bool,
    cw: bool,
    cp: bool,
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
fn line(t: &str, n: usize) -> usize {
    if n <= 1 {
        0
    } else {
        t.match_indices('\n')
            .nth(n - 2)
            .map_or_else(|| start(t, t.len()), |x| x.0 + 1)
    }
}
fn class(t: &str, i: usize) -> u8 {
    match t[i..].chars().next() {
        None => 0,
        Some(c) if c.is_whitespace() => 0,
        Some(c) if c.is_alphanumeric() || c == '_' => 1,
        _ => 2,
    }
}
fn motion(t: &str, i: usize, k: &str) -> Option<usize> {
    let mut j = i;
    Some(match k {
        "h" => prev(t, i).max(start(t, i)),
        "l" => next(t, i).min(end(t, i)),
        "0" => start(t, i),
        "^" => {
            let a = start(t, i);
            let line = &t[a..end(t, i)];
            a + line.len() - line.trim_start().len()
        }
        "$" => prev(t, end(t, i)).max(start(t, i)),
        "G" => start(t, t.len()),
        "gg" => 0,
        "j" | "k" => {
            let a = start(t, i);
            let b = end(t, i);
            let at = if k == "j" {
                if b == t.len() {
                    return Some(i);
                }
                b + 1
            } else {
                if a == 0 {
                    return Some(i);
                }
                start(t, a - 1)
            };
            let to = end(t, at);
            let col = t[a..i].graphemes(true).count();
            t[at..to]
                .grapheme_indices(true)
                .nth(col)
                .map_or(to, |x| at + x.0)
        }
        "w" => {
            let c = class(t, i);
            while j < t.len() && class(t, j) == c {
                j = next(t, j)
            }
            while j < t.len() && class(t, j) == 0 {
                j = next(t, j)
            }
            j
        }
        "e" => {
            j = next(t, i);
            while j < t.len() && class(t, j) == 0 {
                j = next(t, j)
            }
            while next(t, j) < t.len() && class(t, next(t, j)) == class(t, j) {
                j = next(t, j)
            }
            j
        }
        "b" => {
            while j > 0 && class(t, prev(t, j)) == 0 {
                j = prev(t, j)
            }
            if j > 0 {
                j = prev(t, j);
                while j > 0 && class(t, prev(t, j)) == class(t, j) {
                    j = prev(t, j)
                }
            }
            j
        }
        _ => return None,
    })
}
fn object(t: &str, i: usize, k: &str, around: bool) -> Option<(usize, usize)> {
    if k == "w" {
        let mut a = i;
        let mut b = i;
        let c = class(t, i);
        while a > 0 && class(t, prev(t, a)) == c {
            a = prev(t, a)
        }
        while b < t.len() && class(t, b) == c {
            b = next(t, b)
        }
        if around {
            while t[b..].starts_with(' ') {
                b += 1
            }
        }
        return Some((a, b));
    }
    let (l, r) = match k {
        "(" | ")" => ('(', ')'),
        "[" | "]" => ('[', ']'),
        "{" | "}" => ('{', '}'),
        "\"" => ('"', '"'),
        "'" => ('\'', '\''),
        _ => return None,
    };
    let s = start(t, i);
    let e = end(t, i);
    let a = s + t[s..next(t, i).min(e)].rfind(l)?;
    let b = a + 1 + t.get(a + 1..e)?.find(r)?;
    Some(if around { (a, b + 1) } else { (a + 1, b) })
}
impl Vim {
    pub fn load(set: &Settings) -> Self {
        let mut v = Self::default();
        if set.sync {
            // Only inspect known literal mappings. User Lua never executes in Hush.
            for file in ["init.lua", "lua/config/keymaps.lua", "lua/keymaps.lua"] {
                if let Ok(src) = std::fs::read_to_string(set.nvim.join(file)) {
                    for line in src
                        .lines()
                        .filter(|x| !x.trim_start().starts_with("--") && x.contains("keymap.set("))
                    {
                        let text = line.replace([' ', '\'', '"'], "");
                        v.maps.jk |= text.contains("set(i,jk,<Esc>");
                        v.maps.cw |= text.contains("set(n,cw,yiw");
                        v.maps.cp |= text.contains("set(n,cp,_ci<C-r><Esc>");
                    }
                }
            }
        }
        v
    }
    pub fn reset(&mut self, normal: bool) {
        self.insert = !normal;
        self.visual = None;
        self.pending.clear();
        self.command.clear();
        self.count = 0;
        self.last_j = None
    }
    /// The mode shown in the status line and used to shape the cursor.
    pub fn mode(&self) -> Mode {
        if !self.command.is_empty() {
            return Mode::Command;
        }
        match self.visual {
            Some((_, _, true)) => Mode::VisualLine,
            Some(_) => Mode::Visual,
            None if self.insert => Mode::Insert,
            None => Mode::Normal,
        }
    }
    /// Keys typed so far: a count, an operator, or a `:`/`/` command line.
    pub fn pending(&self) -> String {
        if !self.command.is_empty() {
            return self.command.clone();
        }
        let count = if self.count == 0 {
            String::new()
        } else {
            self.count.to_string()
        };
        format!("{count}{}", self.pending)
    }
    #[allow(dead_code)]
    pub fn status(&self) -> String {
        if !self.command.is_empty() {
            return self.command.clone();
        }
        let mode = match self.visual {
            Some((_, _, true)) => "Visual line",
            Some(_) => "Visual",
            None if self.insert => "Insert",
            _ => "Normal",
        };
        let count = if self.count == 0 {
            String::new()
        } else {
            self.count.to_string()
        };
        format!("{mode}  {count}{}", self.pending)
    }
    fn find(&self, edit: &mut TextEdit, back: bool) {
        if self.search.is_empty() {
            return;
        }
        if let Ok(re) = RegexBuilder::new(&regex::escape(&self.search))
            .case_insensitive(!self.search.chars().any(char::is_uppercase))
            .build()
        {
            let hits = || re.find_iter(&edit.text).map(|m| m.start());
            let target = if back {
                hits()
                    .filter(|i| *i < edit.focus)
                    .last()
                    .or_else(|| hits().last())
            } else {
                hits().find(|i| *i > edit.focus).or_else(|| hits().next())
            };
            if let Some(i) = target {
                edit.set_caret(i)
            }
        }
    }
    fn operate(&mut self, edit: &mut TextEdit, k: &str, a: usize, b: usize, lines: bool) {
        if k == ">" || k == "<" {
            let a = start(&edit.text, a);
            let text: String = edit.text[a..b]
                .split_inclusive('\n')
                .map(|s| {
                    if k == ">" {
                        format!("  {s}")
                    } else {
                        s.strip_prefix("  ").unwrap_or(s).into()
                    }
                })
                .collect();
            edit.set_selection(a, b);
            edit.insert(&text)
        } else {
            self.register = edit.text[a..b].to_string();
            self.lines = lines;
            if k != "y" {
                let mut from = a;
                let mut to = b;
                if lines && k == "c" && edit.text[a..b].ends_with('\n') {
                    to -= 1
                } else if lines
                    && k == "d"
                    && b == edit.text.len()
                    && a > 0
                    && !edit.text[a..b].ends_with('\n')
                {
                    from -= 1
                }
                edit.set_selection(from, to);
                edit.insert("");
            }
        }
        edit.set_caret(a.min(edit.text.len()));
        self.reset(k != "c")
    }
    fn select(&mut self, ed: &mut TextEdit, anchor: usize, pos: usize, lines: bool) {
        self.visual = Some((anchor, pos, lines));
        let (a, b) = (anchor.min(pos), anchor.max(pos));
        if lines {
            ed.set_selection(start(&ed.text, a), next(&ed.text, end(&ed.text, b)))
        } else {
            ed.set_selection(a, next(&ed.text, b))
        }
    }
    fn handle(
        &mut self,
        ed: &mut TextEdit,
        event: &KeyEvent,
        now: f64,
        action: &mut String,
    ) -> bool {
        let t = &ed.text;
        let i = ed.focus;
        if event.key == Key::Escape {
            let to = if self.insert {
                prev(t, i).max(start(t, i))
            } else {
                self.visual.map_or(i, |x| x.1.min(t.len()))
            };
            ed.set_caret(to);
            self.reset(true);
            return true;
        }
        if event.mods.cmd || matches!(event.key, Key::Command(_)) {
            self.visual = None;
            return false;
        }
        if self.insert {
            let last = self.last_j.take();
            if self.maps.jk
                && let Key::Text(c) = &event.key
            {
                if c == "k"
                    && last.is_some_and(|(time, pos)| now - time <= 0.35 && i == pos + 1)
                    && t[..i].ends_with('j')
                {
                    ed.set_selection(i - 1, i);
                    ed.insert("");
                    ed.set_caret(prev(&ed.text, i - 1).max(start(&ed.text, i - 1)));
                    self.reset(true);
                    return true;
                }
                if c == "j" {
                    self.last_j = Some((now, i))
                }
            }
            return false;
        }
        if !self.command.is_empty() {
            match &event.key {
                Key::Text(s) => self.command.push_str(s),
                Key::Backspace => {
                    self.command.pop();
                }
                Key::Enter => {
                    let cmd = std::mem::take(&mut self.command);
                    if let Some(term) = cmd.strip_prefix('/') {
                        self.search = term.into();
                        self.find(ed, false)
                    } else if let Ok(n) = cmd[1..].parse::<usize>() {
                        ed.set_caret(line(t, n))
                    } else {
                        *action = match cmd.as_str() {
                            ":w" => "save",
                            ":q" | ":wq" => "all",
                            ":theme" => "theme",
                            ":font" => "font",
                            ":read" => "reading",
                            ":find" => "find",
                            _ => "",
                        }
                        .into()
                    }
                }
                _ => {}
            }
            return true;
        }
        let key = match &event.key {
            Key::Text(k) => k.as_str(),
            Key::Left | Key::Backspace => "h",
            Key::Right => "l",
            Key::Up => "k",
            Key::Down | Key::Enter => "j",
            Key::Delete => "x",
            Key::Tab => return true,
            _ => return false,
        };
        if event.mods.ctrl {
            if key == "r" {
                ed.redo()
            }
            return true;
        }
        if (key != "0" || self.count > 0)
            && let Ok(num) = key.parse::<u8>()
            && num < 10
        {
            self.count = (self.count * 10 + num as usize).min(9999);
            return true;
        }
        let pending = std::mem::take(&mut self.pending);
        if pending.is_empty()
            && ((self.visual.is_none() && matches!(key, "d" | "c" | "y" | "<" | ">"))
                || matches!(key, "g" | " "))
            || pending == " " && key == "m"
            || matches!(pending.as_str(), "d" | "c" | "y") && matches!(key, "i" | "a")
        {
            self.pending = pending + key;
            return true;
        }
        let count = std::mem::take(&mut self.count);
        let repeat = count.max(1);
        if pending == " m" && key == "r" {
            *action = "reading".into();
            return true;
        }
        if pending == "c" && key == "p" && self.maps.cp {
            if let Some((a, b)) = object(t, i, "\"", false) {
                ed.set_selection(a, b);
                ed.insert(&self.register);
                ed.set_caret(prev(&ed.text, ed.focus))
            }
            return true;
        }
        if pending.len() == 2 || pending == "c" && key == "w" && self.maps.cw {
            if let Some((a, b)) = object(t, i, key, pending.ends_with('a')) {
                self.operate(
                    ed,
                    if pending == "c" { "y" } else { &pending[..1] },
                    a,
                    b,
                    false,
                )
            }
            return true;
        }
        if !pending.is_empty() && pending == key && key != "g" {
            let a = start(t, i);
            let mut b = a;
            for _ in 0..repeat {
                b = next(t, end(t, b))
            }
            self.operate(ed, key, a, b, true);
            return true;
        }
        if let Some((a, pos, lines)) = self.visual
            && (!t.is_char_boundary(a)
                || !t.is_char_boundary(pos)
                || ed.range().0
                    != if lines {
                        start(t, a.min(pos))
                    } else {
                        a.min(pos)
                    })
        {
            self.visual = None
        }
        let i = self.visual.map_or(i, |v| v.1);
        let k = if pending == "g" && key == "g" {
            "gg"
        } else {
            key
        };
        if let Some(mut to) = motion(t, i, k) {
            if count > 0 && matches!(k, "gg" | "G") {
                to = line(t, count)
            } else {
                for _ in 1..repeat {
                    let x = motion(t, to, k).unwrap();
                    if x == to {
                        break;
                    }
                    to = x
                }
            }
            if matches!(pending.as_str(), "d" | "c" | "y") {
                let (mut a, mut b) = (i.min(to), i.max(to));
                let lines = matches!(k, "j" | "k" | "G");
                if lines {
                    a = start(t, a);
                    b = next(t, end(t, b))
                } else if matches!(k, "e" | "$") {
                    b = next(t, b)
                }
                self.operate(ed, &pending, a, b, lines)
            } else if let Some((anchor, _, lines)) = self.visual {
                self.select(ed, anchor, to, lines)
            } else {
                ed.set_caret(to)
            }
            return true;
        }
        if !pending.is_empty() {
            return true;
        }
        if let Some((_, _, lines)) = self.visual {
            let (a, b) = ed.range();
            match key {
                "d" | "c" | "y" | ">" | "<" | "x" => self.operate(ed, key, a, b, lines),
                "v" | "V" => {
                    ed.set_caret(i);
                    self.reset(true)
                }
                _ => {}
            }
            return true;
        }
        match key {
            "v" | "V" => self.select(ed, i, i, key == "V"),
            "i" | "a" | "A" | "I" => {
                ed.set_caret(match key {
                    "a" => next(t, i).min(end(t, i)),
                    "A" => end(t, i),
                    "I" => motion(t, i, "^").unwrap(),
                    _ => i,
                });
                self.reset(false)
            }
            "o" | "O" => {
                let pos = if key == "O" { start(t, i) } else { end(t, i) };
                ed.set_caret(pos);
                ed.insert("\n");
                if key == "O" {
                    ed.set_caret(pos)
                }
                self.reset(false)
            }
            "x" | "X" | "D" | "C" => {
                let mut a = i;
                let mut b = i;
                match key {
                    "x" => {
                        for _ in 0..repeat {
                            b = next(t, b).min(end(t, i))
                        }
                    }
                    "X" => {
                        for _ in 0..repeat {
                            a = prev(t, a).max(start(t, i))
                        }
                    }
                    _ => b = end(t, i),
                }
                self.operate(ed, if key == "C" { "c" } else { "d" }, a, b, false)
            }
            "p" | "P" if !self.register.is_empty() => {
                if self.lines {
                    let pos = if key == "P" {
                        start(t, i)
                    } else {
                        next(t, end(t, i))
                    };
                    let prepend = key == "p" && end(t, i) == t.len();
                    let body = self.register.strip_suffix('\n').unwrap_or(&self.register);
                    ed.set_caret(pos);
                    ed.insert(&if prepend {
                        format!("\n{body}")
                    } else {
                        format!("{body}\n")
                    });
                    ed.set_caret(pos + usize::from(prepend))
                } else {
                    ed.set_caret(if key == "p" { next(t, i) } else { i });
                    ed.insert(&self.register);
                    ed.set_caret(prev(&ed.text, ed.focus))
                }
            }
            "J" => {
                let e = end(t, i);
                if e < t.len() {
                    ed.set_selection(e, e + 1);
                    ed.insert(" ")
                }
            }
            "u" => ed.undo(),
            "/" | ":" => self.command = key.into(),
            "n" | "N" => self.find(ed, key == "N"),
            _ => {}
        }
        true
    }
}
pub fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let handled = s.vim.handle(&mut s.edit, event, tx.clock(), &mut s.action);
    if handled
        && s.dirty.is_none()
        && s.current
            .as_ref()
            .is_some_and(|n| *n.content != s.edit.text)
    {
        s.changed(tx)
    }
    handled
}
