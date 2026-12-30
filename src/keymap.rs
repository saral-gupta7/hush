//! Keymaps of your own. They live in `keymaps.lua`, which Hush runs in a small Lua with nothing in it
//! that reaches outside. Settings changes the same file a line at a time, so the two always agree.
use super::*;
use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
    rc::Rc,
};

/// Seconds that keys typed as text may be apart, unless the file sets `timeoutlen`.
const QUICK: f64 = 0.35;
/// How long Normal mode waits for the rest of a keymap.
const WAIT: f64 = 1.;
/// Keys a string can't hold otherwise stand for themselves here, for `Vim::play`.
pub const ARROWS: [(&str, char, Key); 6] = [
    ("left", '\u{f0001}', Key::Left),
    ("right", '\u{f0002}', Key::Right),
    ("up", '\u{f0003}', Key::Up),
    ("down", '\u{f0004}', Key::Down),
    ("home", '\u{f0005}', Key::Home),
    ("end", '\u{f0006}', Key::End),
];
/// The places a keymap can work, by the letter used for each in the file.
pub const PLACES: [(char, &str, &str); 5] = [
    ('*', "Anywhere", "everywhere in Hush"),
    ('h', "Home", "on the home page"),
    ('n', "Normal", "in Vim’s Normal mode"),
    ('v', "Visual", "with text selected"),
    ('i', "Typing", "while you type"),
];
pub fn place(mode: char) -> &'static str {
    PLACES.iter().find(|m| m.0 == mode).map_or("", |m| m.1)
}
/// Commands by the name they have in the file, where that isn't the one Hush uses itself.
const NAMES: &[(&str, &str)] = &[
    ("open-anything", "launch"),
    ("open-here", "here"),
    ("search-inside", "deep"),
    ("search-folder", "near"),
    ("new-folder", "mkdir"),
    ("folders", "folder"),
    ("open-folder", "vault"),
    ("split-right", "pane-right"),
    ("split-below", "pane-down"),
    ("close-pane", "pane-close"),
    ("fill-window", "pane-full"),
    ("settings", "more"),
    ("shortcuts", "keys"),
    ("headings", "outline"),
    ("banner", "banner-menu"),
    ("change-home-banner", "banner"),
    ("remove-home-banner", "no-banner"),
    ("change-note-banner", "note-banner"),
    ("remove-note-banner", "no-note-banner"),
    ("resize-banner", "frame"),
    ("only-page", "hush"),
    ("line-numbers", "lines"),
    ("format-on-save", "tidy"),
    ("soft-paragraphs", "soften"),
    ("animations", "motion"),
    ("pick-notes", "visual"),
    ("enlarge-picture", "view"),
    ("crop-picture", "crop"),
    ("rotate-picture", "rotate"),
    ("flip-picture", "flip"),
    ("mark-up-picture", "markup"),
    ("join-picture", "join"),
    ("part-picture", "part"),
    ("caption-picture", "caption"),
    ("border-picture", "border"),
    ("picture-borders", "borders"),
    ("dim-picture", "dim"),
    ("insert-block", "blocks"),
    ("insert-progress-bar", "progress"),
    ("insert-table", "table"),
    ("tables-as-text", "tables"),
];
/// The name of a command in the file.
pub fn public(id: &str) -> &str {
    NAMES.iter().find(|n| n.1 == id).map_or(id, |n| n.0)
}
/// Every command a keymap can run: its name in the file and what it does.
pub fn commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    workspace::COMMANDS.iter().map(|(id, t)| (public(id), *t))
}
/// What Hush should do for `name words`, and how it is said.
fn command(line: &str) -> Result<(String, String), String> {
    let line = line.trim();
    let (name, word) = line.split_once(' ').unwrap_or((line, ""));
    let word = word.trim();
    if !word.is_empty() {
        return match name {
            "theme" => finder::THEMES
                .iter()
                .find(|t| t.id == word || t.name.eq_ignore_ascii_case(word))
                .map(|t| (format!("pick:{}", t.id), format!("Theme: {}", t.name)))
                .ok_or(format!("there is no theme called “{word}”")),
            "open" => Ok((format!("open-named:{word}"), format!("Open {word}"))),
            _ => Err(format!("“{name}” takes no words after it")),
        };
    }
    // What Vim calls them.
    let name = match name {
        "w" | "write" => "save",
        "q" | "quit" => "close-tab",
        n => n,
    };
    commands()
        .find(|c| c.0 == name)
        .or_else(|| {
            let id = workspace::COMMANDS.iter().find(|c| c.0 == name)?;
            Some((public(id.0), id.1))
        })
        .map(|(name, title)| {
            let id = NAMES.iter().find(|n| n.0 == name).map_or(name, |n| n.1);
            (id.to_owned(), title.to_owned())
        })
        .ok_or(format!("there is no command called “{name}”"))
}

/// One press: a character or the name of a key, and what is held with it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Stroke {
    key: String,
    ctrl: bool,
    cmd: bool,
    alt: bool,
    shift: bool,
}
impl Stroke {
    pub fn read(e: &KeyEvent) -> Option<Self> {
        let m = e.mods;
        // Off a Mac, Ctrl is said twice. There it is Ctrl.
        let cmd = if os::mac() {
            m.cmd || matches!(e.key, Key::Command(_))
        } else {
            m.logo
        };
        let mut s = Self {
            key: String::new(),
            ctrl: m.ctrl || !os::mac() && (m.cmd || matches!(e.key, Key::Command(_))),
            cmd,
            alt: m.alt,
            shift: m.shift,
        };
        let name = match &e.key {
            Key::Text(t) if t == " " || t == "\u{a0}" => "space",
            Key::Command(' ') => "space",
            Key::Text(t) => {
                s.letter(t);
                return Some(s);
            }
            Key::Command(c) => {
                s.letter(&c.to_string());
                return Some(s);
            }
            Key::Enter => "cr",
            Key::Escape => "esc",
            Key::Tab => "tab",
            Key::Backspace => "bs",
            Key::Delete => "del",
            Key::Function(n) => {
                s.key = format!("f{n}");
                return Some(s);
            }
            other => ARROWS.iter().find(|a| a.2 == *other)?.0,
        };
        s.key = name.into();
        Some(s)
    }
    /// A character. Its capital says Shift by itself, until something else is held as well.
    fn letter(&mut self, t: &str) {
        let one = t.chars().next().filter(|_| t.chars().count() == 1);
        if self.held() && one.is_some_and(char::is_alphanumeric) {
            self.shift |= one.is_some_and(char::is_uppercase);
            self.key = t.to_lowercase()
        } else {
            self.shift = false;
            self.key = t.into()
        }
    }
    pub fn held(&self) -> bool {
        self.ctrl || self.cmd || self.alt
    }
    /// Works while typing: something is held with it, or it types nothing.
    fn chord(&self) -> bool {
        self.held() || self.key.len() > 1 && self.key.starts_with('f')
    }
    /// The text it types on its own.
    fn text(&self) -> Option<&str> {
        match self.key.as_str() {
            _ if self.held() => None,
            "space" => Some(" "),
            k if self.named() => {
                debug_assert!(!k.is_empty());
                None
            }
            k => Some(k),
        }
    }
    fn named(&self) -> bool {
        matches!(
            self.key.as_str(),
            "space" | "cr" | "esc" | "tab" | "bs" | "del"
        ) || ARROWS.iter().any(|a| a.0 == self.key)
            || self.key.len() > 1 && self.key.starts_with('f') && self.key.is_ascii()
    }
    /// The same press again, for keys that turned out not to begin a keymap.
    fn event(&self) -> KeyEvent {
        let key = match self.key.as_str() {
            "space" => Key::Text(" ".into()),
            "cr" => Key::Enter,
            "esc" => Key::Escape,
            "tab" => Key::Tab,
            "bs" => Key::Backspace,
            "del" => Key::Delete,
            k => match ARROWS.iter().find(|a| a.0 == k) {
                Some(a) => a.2.clone(),
                None if self.cmd || self.ctrl && !os::mac() => {
                    Key::Command(k.chars().next().unwrap_or(' '))
                }
                None => Key::Text(k.into()),
            },
        };
        KeyEvent {
            key,
            mods: rune::Mods {
                ctrl: self.ctrl,
                cmd: self.cmd || self.ctrl && !os::mac(),
                alt: self.alt,
                shift: self.shift,
                logo: self.cmd,
            },
        }
    }
    /// As it is written in the file.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for (on, c) in [
            (self.ctrl, "C-"),
            (self.alt, "A-"),
            (self.shift, "S-"),
            (self.cmd, "D-"),
        ] {
            if on {
                out += c
            }
        }
        let name = match self.key.as_str() {
            "space" => "Space",
            "cr" => "CR",
            "esc" => "Esc",
            "tab" => "Tab",
            "bs" => "BS",
            "del" => "Del",
            "left" => "Left",
            "right" => "Right",
            "up" => "Up",
            "down" => "Down",
            "home" => "Home",
            "end" => "End",
            "<" => "lt",
            k if out.is_empty() && !self.named() => return k.into(),
            k => k,
        };
        format!("<{out}{name}>")
    }
    /// As it is shown, in the signs a Mac uses. `chord` puts them into words elsewhere.
    pub fn sign(&self) -> String {
        let mut out = String::new();
        for (on, c) in [
            (self.ctrl, '⌃'),
            (self.alt, '⌥'),
            (self.shift, '⇧'),
            (self.cmd, '⌘'),
        ] {
            if on {
                out.push(c)
            }
        }
        out + &match self.key.as_str() {
            "space" => "space".into(),
            "cr" => "↵".into(),
            "esc" => "esc".into(),
            "tab" => "tab".into(),
            "bs" => "⌫".into(),
            "del" => "del".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            k if self.held() || self.named() => k.to_uppercase(),
            k => k.into(),
        }
    }
}
/// Cut `<...>` names and characters apart. `<leader>` is put in on the way.
fn pieces(keys: &str, leader: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = keys;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
            && end > 1
            && rest[1..end].chars().all(|c| !c.is_whitespace() && c != '<')
        {
            let name = &rest[1..end];
            if name.eq_ignore_ascii_case("leader") || name.eq_ignore_ascii_case("localleader") {
                out.extend(pieces(leader, " "))
            } else {
                out.push(rest[..=end].into())
            }
            rest = &rest[end + 1..];
            continue;
        }
        out.push(c.into());
        rest = &rest[c.len_utf8()..]
    }
    out
}
fn stroke(piece: &str) -> Result<Stroke, String> {
    let bad = || format!("“{piece}” isn’t a key");
    let mut s = Stroke::default();
    let Some(inner) = piece
        .strip_prefix('<')
        .and_then(|p| p.strip_suffix('>'))
        .filter(|p| !p.is_empty())
    else {
        s.letter(piece);
        if piece == " " {
            s.key = "space".into()
        }
        return Ok(s);
    };
    let mut name = inner;
    while let Some((held, rest)) = name.split_once('-') {
        if rest.is_empty() {
            break;
        }
        match held.to_ascii_lowercase().as_str() {
            "c" => s.ctrl = true,
            "a" | "m" => s.alt = true,
            "s" => s.shift = true,
            // One file can serve a Mac and a PC.
            "d" if os::mac() => s.cmd = true,
            "d" => s.ctrl = true,
            _ => return Err(bad()),
        }
        name = rest
    }
    let low = name.to_ascii_lowercase();
    s.key = match low.as_str() {
        "space" => "space",
        "cr" | "enter" | "return" => "cr",
        "esc" | "escape" => "esc",
        "tab" => "tab",
        "bs" | "backspace" => "bs",
        "del" | "delete" => "del",
        "lt" => "<",
        "bar" => "|",
        "bslash" => "\\",
        k if ARROWS.iter().any(|a| a.0 == k) => k,
        k if k
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n)) =>
        {
            k
        }
        _ if name.chars().count() == 1 => {
            let shift = s.shift;
            // `<C-J>` is `<C-j>`, as in Vim.
            s.letter(&low);
            s.shift = shift && s.held();
            if shift && !s.held() {
                s.key = name.to_uppercase()
            }
            return Ok(s);
        }
        _ => return Err(bad()),
    }
    .into();
    Ok(s)
}
pub fn strokes(keys: &str, leader: &str) -> Result<Vec<Stroke>, String> {
    pieces(keys, leader).iter().map(|p| stroke(p)).collect()
}
/// The keys on the right of a keymap, one character each, as Vim's macros are kept.
fn encode(keys: &str, leader: &str) -> Result<String, String> {
    let mut out = String::new();
    for p in pieces(keys, leader) {
        let s = stroke(&p)?;
        if s.cmd || s.alt {
            return Err(format!("“{p}” can’t be pressed for you. Use a command"));
        }
        if s.ctrl {
            let c = s.key.chars().next().unwrap_or(' ');
            match c {
                'a'..='z' if s.key.len() == 1 => out.push((c as u8 & 0x1f) as char),
                '[' => out.push('\x1b'),
                _ => return Err(format!("“{p}” can’t be pressed for you")),
            }
            continue;
        }
        match s.key.as_str() {
            "space" => out.push(' '),
            "cr" => out.push('\n'),
            "esc" => out.push('\x1b'),
            "tab" => out.push('\t'),
            "bs" => out.push('\x08'),
            "del" => out.push('\x7f'),
            k => match ARROWS.iter().find(|a| a.0 == k) {
                Some(a) => out.push(a.1),
                None if s.named() => return Err(format!("“{p}” can’t be pressed for you")),
                None => out += k,
            },
        }
    }
    Ok(out)
}

/// What a keymap does.
#[derive(Clone, Debug)]
pub enum Does {
    Keys(String),
    Act(String),
    Call(mlua::Function),
    Nothing,
}
#[derive(Clone, Debug)]
pub struct Map {
    pub mode: char,
    pub keys: Vec<Stroke>,
    /// As the file writes both sides.
    pub lhs: String,
    pub rhs: String,
    pub does: Does,
    /// Its own words for what it does, or Hush's.
    pub desc: String,
    pub named: bool,
    /// Its line in the file, counted from 1.
    pub line: usize,
}
/// Something for a function to have done, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Keys(String),
    Text(String),
    Act(String),
    Say(String),
}
/// What the file asked for while it ran.
#[derive(Default)]
struct Read {
    maps: Vec<Map>,
    problems: Vec<(usize, String)>,
    steps: Vec<Step>,
    ticks: u32,
}
#[derive(Default)]
pub struct Keymaps {
    pub maps: Vec<Map>,
    /// The first thing wrong with the file, and its line.
    pub problem: Option<(usize, String)>,
    pub leader: String,
    wait: Option<f64>,
    /// Kept only when a keymap is a function.
    lua: Option<(Lua, Rc<RefCell<Read>>)>,
    /// Keys pressed so far, and when to stop waiting for more.
    pend: Vec<Stroke>,
    due: f64,
    /// Letters just typed: when, which, and where they went.
    typed: VecDeque<(f64, String, usize)>,
    pub steps: VecDeque<Step>,
    /// Keys being handed back are not looked at again.
    passing: bool,
    /// The file as it was last read.
    stamp: Option<(SystemTime, u64)>,
    pub path: Option<PathBuf>,
}
/// Longest a file or a function may run, in thousands of steps, and the memory it may take.
const LIMIT: u32 = 2_000;
const MEMORY: usize = 16 << 20;

fn clean(e: &mlua::Error) -> (usize, String) {
    let text = match e {
        mlua::Error::CallbackError { cause, .. } => return clean(cause),
        mlua::Error::RuntimeError(t) => t.clone(),
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        mlua::Error::MemoryError(_) => "it needs too much memory".into(),
        other => other.to_string(),
    };
    let first = text.lines().next().unwrap_or("").trim();
    // `keymaps.lua:12: words`
    let rest = first.split_once("keymaps.lua:").map_or("", |x| x.1);
    match rest.split_once(':') {
        Some((n, words)) if n.parse::<usize>().is_ok() => {
            (n.parse().unwrap_or(0), words.trim().into())
        }
        _ => (0, first.into()),
    }
}
/// The line of the file that is calling.
fn called_from(lua: &Lua) -> usize {
    lua.inspect_stack(1, |d| d.current_line())
        .flatten()
        .unwrap_or(0)
}
/// An error that says where, as Lua's own do.
fn fail(lua: &Lua, words: String) -> mlua::Error {
    mlua::Error::runtime(format!("keymaps.lua:{}: {words}", called_from(lua)))
}
/// The Lua, what the file set, the leader, and how long to wait.
type Ran = (Lua, Rc<RefCell<Read>>, String, Option<f64>);
/// Run the file. What it set is in `Read`, and the Lua is still there for its functions.
fn run(text: &str) -> mlua::Result<Ran> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::default(),
    )?;
    lua.set_memory_limit(MEMORY)?;
    let read = Rc::new(RefCell::new(Read::default()));
    let counted = read.clone();
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(1_000),
        move |_, at| {
            let mut r = counted.borrow_mut();
            r.ticks += 1;
            if r.ticks > LIMIT {
                let line = at.current_line().unwrap_or(0);
                return Err(mlua::Error::runtime(format!(
                    "keymaps.lua:{line}: it never comes to an end"
                )));
            }
            Ok(VmState::Continue)
        },
    )?;
    let g = lua.globals();
    for gone in [
        "dofile",
        "loadfile",
        "load",
        "pcall",
        "xpcall",
        "collectgarbage",
    ] {
        g.set(gone, Value::Nil)?
    }
    g.set(
        "print",
        lua.create_function(|_, _: mlua::MultiValue| Ok(()))?,
    )?;
    g.set(
        "require",
        lua.create_function(|lua, name: String| -> mlua::Result<()> {
            Err(fail(
                lua,
                format!("Hush reads only keymaps.lua, so it can’t load “{name}”"),
            ))
        })?,
    )?;
    let hush = lua.create_table()?;
    let globals = lua.create_table()?;
    globals.set("mapleader", " ")?;
    hush.set("g", &globals)?;
    let opt = lua.create_table()?;
    hush.set("opt", &opt)?;
    hush.set("o", &opt)?;
    let keymap = lua.create_table()?;
    let r = read.clone();
    let vars = globals.clone();
    keymap.set(
        "set",
        lua.create_function(
            move |lua, (modes, lhs, rhs, opts): (Value, String, Value, Option<Table>)| {
                let line = called_from(lua);
                let leader: String = vars.get("mapleader").unwrap_or(" ".into());
                let desc = opts
                    .and_then(|o| o.get::<Option<String>>("desc").ok().flatten())
                    .unwrap_or_default();
                let mut r = r.borrow_mut();
                let modes = match modes_of(&modes) {
                    Ok(m) => m,
                    Err(e) => {
                        r.problems.push((line, e));
                        return Ok(());
                    }
                };
                for mode in modes {
                    match map(mode, &lhs, &rhs, &desc, &leader, line) {
                        Ok(m) => {
                            r.maps.retain(|x| (x.mode, &x.keys) != (mode, &m.keys));
                            r.maps.push(m)
                        }
                        Err(e) => r.problems.push((line, e)),
                    }
                }
                Ok(())
            },
        )?,
    )?;
    let r = read.clone();
    let vars = globals.clone();
    keymap.set(
        "del",
        lua.create_function(move |lua, (modes, lhs, _): (Value, String, Value)| {
            let leader: String = vars.get("mapleader").unwrap_or(" ".into());
            let keys = strokes(&lhs, &leader).map_err(|e| fail(lua, e))?;
            let modes = modes_of(&modes).map_err(|e| fail(lua, e))?;
            r.borrow_mut()
                .maps
                .retain(|m| !(modes.contains(&m.mode) && m.keys == keys));
            Ok(())
        })?,
    )?;
    hush.set("keymap", keymap)?;
    // For functions.
    let step = |make: fn(String) -> Result<Step, String>| {
        let r = read.clone();
        lua.create_function(move |lua, text: String| {
            let step = make(text).map_err(|e| fail(lua, e))?;
            r.borrow_mut().steps.push(step);
            Ok(())
        })
    };
    hush.set("cmd", step(|t| command(&t).map(|c| Step::Act(c.0)))?)?;
    hush.set("keys", step(|t| encode(&t, " ").map(Step::Keys))?)?;
    hush.set("insert", step(|t| Ok(Step::Text(t)))?)?;
    hush.set("notify", step(|t| Ok(Step::Say(t)))?)?;
    hush.set(
        "date",
        lua.create_function(|_, form: Option<String>| {
            use std::fmt::Write;
            let form = form.unwrap_or("%Y-%m-%d".into());
            let mut out = String::new();
            write!(out, "{}", chrono::Local::now().format(&form)).map_err(|_| {
                mlua::Error::runtime(format!("“{form}” isn’t a way to write a date"))
            })?;
            Ok(out)
        })?,
    )?;
    g.set("hush", &hush)?;
    // Lines from a Neovim config that only map keys work as they are.
    g.set("vim", &hush)?;
    lua.load(text).set_name("@keymaps.lua").exec()?;
    let leader = globals.get("mapleader").unwrap_or(" ".into());
    let wait = opt
        .get::<Option<f64>>("timeoutlen")
        .ok()
        .flatten()
        .map(|ms| (ms / 1000.).clamp(0.05, 10.));
    Ok((lua, read, leader, wait))
}
fn modes_of(v: &Value) -> Result<Vec<char>, String> {
    let one = |t: &str| -> Result<Vec<char>, String> {
        Ok(match t {
            "" => vec!['n', 'v'],
            "x" | "v" => vec!['v'],
            "n" | "i" | "h" | "*" => vec![t.chars().next().unwrap_or('n')],
            _ => return Err(format!("“{t}” isn’t one of n, i, v, h and *")),
        })
    };
    let text = |v: &Value| {
        v.as_string()
            .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
    };
    let mut out: Vec<char> = vec![];
    match v {
        Value::Table(t) => {
            for v in t.sequence_values::<Value>().flatten() {
                out.extend(one(&text(&v).unwrap_or_default())?)
            }
        }
        v => out = one(&text(v).ok_or("the mode has to be text, such as \"n\"")?)?,
    }
    out.dedup();
    Ok(out)
}
/// Check a keymap and get it ready.
fn map(
    mode: char,
    lhs: &str,
    rhs: &Value,
    desc: &str,
    leader: &str,
    line: usize,
) -> Result<Map, String> {
    let keys = strokes(lhs, leader)?;
    let Some(first) = keys.first() else {
        return Err("it has no keys".into());
    };
    if mode == '*' && !(keys.len() == 1 && first.chord()) {
        return Err(format!(
            "{lhs} would get in the way of typing. Anywhere needs one press with {} held",
            if os::mac() {
                "⌘, ⌃ or ⌥"
            } else {
                "Ctrl or Alt"
            }
        ));
    }
    if mode == 'i' && keys.len() > 1 && keys.iter().any(|k| k.text().is_none()) {
        return Err(format!(
            "{lhs} has to be letters only, or one press, while typing"
        ));
    }
    let (rhs, does, said) = match rhs {
        Value::Function(f) => (String::new(), Does::Call(f.clone()), "A function".into()),
        Value::String(s) => {
            let text = s.to_string_lossy();
            let (does, said) = does(mode, &text, leader)?;
            (text, does, said)
        }
        _ => return Err("the second part has to be keys, a command or a function".into()),
    };
    Ok(Map {
        mode,
        keys,
        lhs: lhs.into(),
        rhs,
        does,
        named: !desc.is_empty(),
        desc: if desc.is_empty() { said } else { desc.into() },
        line,
    })
}
/// What the right side means, and Hush's words for it.
fn does(mode: char, rhs: &str, leader: &str) -> Result<(Does, String), String> {
    if rhs.is_empty() || rhs.eq_ignore_ascii_case("<nop>") {
        return Ok((Does::Nothing, "Nothing".into()));
    }
    let low = rhs.to_ascii_lowercase();
    if let Some(name) = low
        .strip_prefix("<cmd>")
        .and_then(|r| r.strip_suffix("<cr>"))
    {
        let name = &rhs[5..5 + name.len()];
        return command(name).map(|(act, said)| (Does::Act(act), said));
    }
    // `:name<CR>` runs a command of Hush's too. Those Vim has go through its own line.
    let line = low.strip_prefix(':').and_then(|r| r.strip_suffix("<cr>"));
    if let Some(name) = line
        && let Ok((act, said)) = command(&rhs[1..1 + name.len()])
    {
        return Ok((Does::Act(act), said));
    }
    if matches!(mode, '*' | 'h') {
        return Err(format!(
            "{} there is no text to type into, so it needs a command, like <Cmd>new<CR>",
            if mode == 'h' {
                "on home"
            } else {
                "from anywhere"
            }
        ));
    }
    let keys = encode(rhs, leader)?;
    let said = if keys == "\x1b" {
        "Leave Insert mode".into()
    } else if mode == 'i' && !keys.chars().any(char::is_control) {
        format!("Type “{rhs}”")
    } else {
        format!("Press {rhs}")
    };
    Ok((Does::Keys(keys), said))
}

/// A string as Lua writes it, in whichever quotes need no backslash.
pub fn quote(t: &str) -> String {
    let q = if t.contains('"') && !t.contains('\'') {
        '\''
    } else {
        '"'
    };
    let mut out = String::from(q);
    for c in t.chars() {
        match c {
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            c if c == q => {
                out.push('\\');
                out.push(c)
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}
/// A keymap as a line of the file.
pub fn sentence(mode: char, lhs: &str, rhs: &str, desc: &str) -> String {
    let mut out = format!("hush.keymap.set(\"{mode}\", {}, {}", quote(lhs), quote(rhs));
    if !desc.is_empty() {
        out += &format!(", {{ desc = {} }}", quote(desc))
    }
    out + ")"
}
/// Whether a line is one whole keymap in plain words, which Settings can write again: a call with one
/// mode, two strings and at most a description.
pub fn plain(line: &str) -> bool {
    static CALL: LazyLock<regex::Regex> = LazyLock::new(|| {
        let s = r#"(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')"#;
        regex::Regex::new(&format!(
            r"^\s*[\w.]+\(\s*{s}\s*,\s*{s}\s*,\s*{s}\s*(?:,\s*\{{\s*(?:desc\s*=\s*{s}\s*,?\s*)?\}}\s*)?\)\s*;?\s*$"
        ))
        .unwrap()
    });
    CALL.is_match(line)
}
/// The file with one line put in the place of another, or added at the end, or taken out.
pub fn edited(text: &str, line: Option<usize>, with: Option<&str>) -> String {
    let mut all: Vec<&str> = text.lines().collect();
    match (line.filter(|n| (1..=all.len()).contains(n)), with) {
        (Some(n), Some(w)) => all[n - 1] = w,
        (Some(n), None) => {
            all.remove(n - 1);
        }
        (None, Some(w)) => all.push(w),
        (None, None) => {}
    }
    let mut out = all.join("\n");
    if !out.is_empty() {
        out.push('\n')
    }
    out
}
/// What a new file begins with.
pub const HEAD: &str = "\
-- Keymaps for Hush. Settings > Keymaps changes this file too, and Hush reads it again when it is saved.
--
--   hush.keymap.set(mode, keys, what, { desc = \"Its name in the list of shortcuts\" })
--
-- mode  n Normal, i typing, v Visual, h home, * anywhere
-- what  keys to press, or a command: \"<Cmd>new<CR>\"
--
-- Every key and command: https://hush.srlgpta.xyz/docs

";
/// Two mappings and Escape's stand-in that Hush used to look for in a Neovim config. For people who had
/// them on, they are written down as keymaps, once.
pub fn from_neovim(dir: &Path) -> String {
    let mut out = String::new();
    for file in ["init.lua", "lua/config/keymaps.lua", "lua/keymaps.lua"] {
        let Ok(src) = std::fs::read_to_string(dir.join(file)) else {
            continue;
        };
        for line in src
            .lines()
            .filter(|x| !x.trim_start().starts_with("--") && x.contains("keymap.set("))
        {
            let text = line.replace([' ', '\'', '"'], "");
            for (like, mode, lhs, rhs, desc) in [
                ("set(i,jk,<Esc>", 'i', "jk", "<Esc>", "Leave Insert mode"),
                ("set(n,cw,yiw", 'n', "cw", "yiw", "Copy the word"),
                (
                    "set(n,cp,_ci<C-r><Esc>",
                    'n',
                    "cp",
                    "\"_ci\"<C-r>\"<Esc>",
                    "Paste over what is in quotes",
                ),
            ] {
                let new = sentence(mode, lhs, rhs, desc) + "\n";
                if text.contains(like) && !out.contains(&new) {
                    out += &new
                }
            }
        }
    }
    out
}

impl Keymaps {
    /// Read the text of the file. When it can't be run at all, the keymaps from before stay.
    pub fn take(&mut self, text: &str) {
        self.pend.clear();
        self.typed.clear();
        if text.trim().is_empty() {
            let path = self.path.take();
            *self = Self {
                path,
                stamp: self.stamp,
                leader: " ".into(),
                ..Self::default()
            };
            return;
        }
        match run(text) {
            Ok((lua, read, leader, wait)) => {
                let mut r = read.borrow_mut();
                self.maps = std::mem::take(&mut r.maps);
                self.problem = r.problems.first().cloned();
                r.steps.clear();
                drop(r);
                (self.leader, self.wait) = (leader, wait);
                let called = self.maps.iter().any(|m| matches!(m.does, Does::Call(_)));
                self.lua = called.then_some((lua, read))
            }
            Err(e) => self.problem = Some(clean(&e)),
        }
    }
    /// Look at the file if it has changed. Returns whether it had.
    pub fn refresh(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let stamp = std::fs::metadata(path)
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp == self.stamp && !self.leader.is_empty() {
            return false;
        }
        self.stamp = stamp;
        let text = std::fs::read_to_string(path).unwrap_or_default();
        self.take(&text);
        true
    }
    /// Put a line in the file, or take one out. The file is run first, and left alone if it would break.
    pub fn write(&mut self, line: Option<usize>, with: Option<&str>) -> Result<(), String> {
        let path = self.path.clone().ok_or("Keymaps are off in this window")?;
        let old = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => HEAD.into(),
            Err(e) => return Err(e.to_string()),
        };
        let new = edited(&old, line, with);
        let mut test = Self::default();
        test.take(&new);
        let before = self.problem.clone();
        if let Some((n, e)) = test.problem.filter(|p| Some(p) != before.as_ref()) {
            return Err(if n > 0 && Some(n) != line && with.is_none() {
                format!("keymaps.lua, line {n}: {e}")
            } else {
                e
            });
        }
        save(&path, &new).map_err(|e| e.to_string())?;
        self.stamp = None;
        self.leader.clear();
        self.refresh();
        Ok(())
    }
    /// The text typed so far that may become a keymap, for the status line.
    pub fn pending(&self) -> String {
        self.pend.iter().map(Stroke::sign).collect()
    }
    fn find(&self, mode: char, keys: &[Stroke]) -> Option<&Map> {
        self.maps.iter().find(|m| m.mode == mode && m.keys == keys)
    }
    /// Whether this key, after `before`, is a keymap for Escape. Search fields use it to leave the text.
    pub fn escapes(&self, before: &str, key: &str) -> bool {
        self.maps.iter().any(|m| {
            m.mode == 'i'
                && m.keys.len() == 2
                && matches!(&m.does, Does::Keys(k) if k == "\x1b")
                && m.keys[1].text() == Some(key)
                && m.keys[0].text().is_some_and(|k| before.ends_with(k))
        })
    }
    /// The signs of such a keymap, for hints.
    pub fn escape(&self) -> Option<String> {
        self.maps
            .iter()
            .find(|m| m.mode == 'i' && matches!(&m.does, Does::Keys(k) if k == "\x1b"))
            .map(|m| m.keys.iter().map(Stroke::sign).collect())
    }
    pub fn quick(&self) -> f64 {
        self.wait.unwrap_or(QUICK)
    }
}
/// Write through a link, so that a file kept with other dotfiles stays there.
fn save(path: &Path, text: &str) -> std::io::Result<()> {
    let real = path.canonicalize().unwrap_or_else(|_| path.into());
    if let Some(dir) = real.parent() {
        std::fs::create_dir_all(dir)?
    }
    vault::atomic(&real, text.as_bytes())
}
/// Where the file is.
pub fn file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HUSH_KEYMAPS") {
        return Some(p.into());
    }
    if cfg!(test) || rune::is_headless() || std::env::var_os("HUSH_VAULT").is_some() {
        return None;
    }
    Some(
        os::config(if vault::PREVIEW {
            "Hush Preview"
        } else {
            "Hush"
        })
        .join("keymaps.lua"),
    )
}

impl State {
    pub fn load_keymaps(&mut self) {
        self.keymaps.path = file();
        let was = self.settings.sync.take();
        if let Some(path) = self.keymaps.path.clone()
            && was == Some(true)
            && !path.exists()
        {
            let old = from_neovim(&os::nvim());
            if !old.is_empty() && save(&path, &format!("{HEAD}{old}")).is_err() {
                // Kept for the next start.
                self.settings.sync = was
            }
        }
        if was.is_some() && self.settings.sync.is_none() {
            self.persist()
        }
        self.keymaps.refresh();
    }
    /// The file may have been changed by something else.
    pub fn check_keymaps(&mut self, tx: &mut Tx) {
        if !self.keymaps.refresh() {
            return;
        }
        if let Some((n, e)) = self.keymaps.problem.clone() {
            self.notify(format!("keymaps.lua, line {n}: {e}"), tx)
        }
    }
    /// Where keys go now, as a keymap's mode.
    fn key_place(&self, note: bool) -> Option<char> {
        if !self.panel.is_empty() || !self.error.is_empty() || self.setting_up() {
            return None;
        }
        let busy = self.cropping.is_some()
            || self.viewing.is_some()
            || self.marking.is_some()
            || self.naming.is_some()
            || self.framing.is_some();
        match self.model.page.as_str() {
            _ if busy => None,
            "editor" if note && !self.reading => {
                if !self.settings.vim {
                    return Some('i');
                }
                match self.vim.mode() {
                    vim::Mode::Normal => Some('n'),
                    vim::Mode::Visual | vim::Mode::VisualLine => Some('v'),
                    vim::Mode::Insert => Some('i'),
                    _ => None,
                }
            }
            "all" if !self.finding => Some('h'),
            _ => None,
        }
    }
    /// Try the keymaps before anything else. `note` is whether the key was pressed in the note's text.
    pub fn mapped(&mut self, e: &KeyEvent, note: bool, tx: &mut Tx) -> bool {
        if self.keymaps.maps.is_empty() || self.keymaps.passing || self.recording {
            return false;
        }
        let Some(k) = Stroke::read(e) else {
            return false;
        };
        if self.binding.is_none()
            && !self.setting_up()
            && k.chord()
            && let Some(m) = self.keymaps.find('*', std::slice::from_ref(&k))
        {
            let m = m.clone();
            self.fire(m, tx);
            return true;
        }
        let Some(mode) = self.key_place(note) else {
            self.keymaps.pend.clear();
            return false;
        };
        if mode == 'i' {
            return self.mapped_typing(k, tx);
        }
        if self.keymaps.pend.is_empty() {
            // Not between an operator and what it works on. A count may stand before a keymap.
            if mode != 'h' && !self.vim.ready() {
                return false;
            }
        } else if k.key == "esc" {
            self.keymaps.pend.clear();
            return true;
        }
        let mut keys = self.keymaps.pend.clone();
        keys.push(k);
        let longer = self
            .keymaps
            .maps
            .iter()
            .any(|m| m.mode == mode && m.keys.len() > keys.len() && m.keys.starts_with(&keys));
        if longer {
            self.keymaps.pend = keys;
            self.keymaps.due = tx.clock() + self.keymaps.wait.unwrap_or(WAIT);
            tx.wake_at(self.keymaps.due);
            tx.instant();
            return true;
        }
        if let Some(m) = self.keymaps.find(mode, &keys).cloned() {
            self.keymaps.pend.clear();
            self.fire(m, tx);
            return true;
        }
        if self.keymaps.pend.is_empty() {
            return false;
        }
        // They were something else after all.
        self.let_go(mode, tx);
        self.mapped(e, note, tx)
    }
    /// Give waiting keys back: the longest keymap among them, then the rest as they were pressed.
    fn let_go(&mut self, mode: char, tx: &mut Tx) {
        let keys = std::mem::take(&mut self.keymaps.pend);
        let short = (1..=keys.len())
            .rev()
            .find_map(|n| Some((n, self.keymaps.find(mode, &keys[..n])?.clone())));
        let from = match short {
            Some((n, m)) => {
                self.fire(m, tx);
                n
            }
            None => 0,
        };
        self.keymaps.passing = true;
        for k in &keys[from..] {
            if mode == 'h' {
                workspace::keys(self, &k.event(), tx);
            } else {
                workspace::editor_key(self, &k.event(), tx);
            }
        }
        self.keymaps.passing = false
    }
    /// Nothing more came in time.
    pub fn keymaps_due(&mut self, now: f64, tx: &mut Tx) -> bool {
        if self.keymaps.pend.is_empty() || now < self.keymaps.due {
            return false;
        }
        match self.key_place(true) {
            Some(mode) if mode != 'i' => self.let_go(mode, tx),
            _ => self.keymaps.pend.clear(),
        }
        true
    }
    /// Letters go into the text as they are typed, and are taken out again if they were a keymap, so
    /// typing never waits.
    fn mapped_typing(&mut self, k: Stroke, tx: &mut Tx) -> bool {
        let Some(text) = k.text().map(str::to_owned) else {
            self.keymaps.typed.clear();
            let Some(m) = self.keymaps.find('i', &[k]).cloned() else {
                return false;
            };
            self.fire(m, tx);
            return true;
        };
        let (now, at, quick) = (tx.clock(), self.edit.focus, self.keymaps.quick());
        let (lo, hi) = self.edit.range();
        let longest = |s: &Self| {
            s.keymaps
                .maps
                .iter()
                .filter(|m| m.mode == 'i')
                .map(|m| m.keys.len())
                .max()
                .unwrap_or(0)
        };
        let most = longest(self);
        if most == 0 || self.vim.quoting() {
            return false;
        }
        let typed = &mut self.keymaps.typed;
        // Only letters side by side, one soon after the other.
        let follows = lo == hi
            && typed
                .back()
                .is_some_and(|(t, c, i)| now - t <= quick && i + c.len() == at);
        if !follows {
            typed.clear()
        }
        typed.push_back((now, text, at));
        while typed.len() > most {
            typed.pop_front();
        }
        let hit = self
            .keymaps
            .maps
            .iter()
            .filter(|m| m.mode == 'i' && m.keys.len() <= typed.len())
            .filter(|m| {
                let from = typed.len() - m.keys.len();
                m.keys
                    .iter()
                    .zip(typed.iter().skip(from))
                    .all(|(k, t)| k.text() == Some(&t.1))
            })
            .max_by_key(|m| m.keys.len())
            .cloned();
        let Some(m) = hit else {
            return false;
        };
        let before = m.keys.len() - 1;
        let from = typed[typed.len() - m.keys.len()].2;
        let was: String = typed
            .iter()
            .skip(typed.len() - m.keys.len())
            .take(before)
            .map(|t| t.1.as_str())
            .collect();
        typed.clear();
        if self.edit.text.get(from..at) != Some(&was) {
            return false;
        }
        if before > 0 {
            self.edit.set_selection(from, at);
            self.edit.insert("");
            self.vim.forget(was.chars().count());
            self.changed(tx)
        }
        self.fire(m, tx);
        true
    }
    fn fire(&mut self, m: Map, tx: &mut Tx) {
        tx.instant();
        match m.does {
            Does::Nothing => {}
            Does::Keys(k) => self.keymaps.steps.push_back(Step::Keys(k)),
            Does::Act(a) => self.keymaps.steps.push_back(Step::Act(a)),
            Does::Call(f) => {
                let Some((_, read)) = &self.keymaps.lua else {
                    return;
                };
                let read = read.clone();
                read.borrow_mut().ticks = 0;
                let done = f.call::<()>(());
                let steps = std::mem::take(&mut read.borrow_mut().steps);
                if let Err(e) = done {
                    let (n, words) = clean(&e);
                    return self.notify(format!("keymaps.lua, line {n}: {words}"), tx);
                }
                self.keymaps.steps.extend(steps)
            }
        }
        self.keymap_steps(tx)
    }
    /// Do what is next, up to a command, which the next frame carries out.
    pub fn keymap_steps(&mut self, tx: &mut Tx) {
        while self.action.is_empty()
            && let Some(step) = self.keymaps.steps.pop_front()
        {
            let note = self.model.page == "editor" && self.panel.is_empty() && !self.reading;
            match step {
                Step::Act(a) => {
                    if a == "open" || a == "pinNote" {
                        self.act(&a)
                    } else {
                        self.action = a
                    }
                }
                Step::Say(t) => self.notify(t, tx),
                Step::Keys(k) if note => {
                    if self.in_cell(|s| vim::press(s, &k)) {
                        self.changed(tx)
                    }
                    self.sync_cell(tx)
                }
                Step::Text(t) if note => {
                    self.in_cell(|s| s.edit.insert(&t));
                    self.changed(tx);
                    self.sync_cell(tx)
                }
                _ => {}
            }
        }
        if !self.keymaps.steps.is_empty() {
            tx.wake_at(tx.clock())
        }
    }
}
