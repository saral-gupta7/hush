//! Keymaps made without writing Lua: the list of them, and the small window that takes the keys, asks
//! what they should do and writes the line in `keymaps.lua`.
use super::*;
use crate::finder::{THEMES, press};
use keymap::{PLACES, Stroke, place};
use workspace::fuzzy;

/// How long after the last key the keys are taken as they are.
const REST: f64 = 0.9;

/// The keymap being made or changed.
#[derive(Clone, Default)]
pub struct Draft {
    keys: Vec<Stroke>,
    mode: char,
    /// The keys are being pressed now. Once there is one, when to stop.
    catching: bool,
    due: f64,
    /// The line it is on already.
    line: Option<usize>,
    /// Its own words, kept while it does the same.
    kept: Option<(String, String)>,
    problem: String,
    /// It was begun from the list, and goes back there.
    listed: bool,
}
/// A thing for it to do: what it is called, the letters that were typed, and what the file will say.
pub struct Choice {
    title: String,
    hits: Vec<[usize; 2]>,
    rhs: String,
    sign: &'static Icon,
    /// Its title says what it does, so the file keeps it.
    named: bool,
}
fn shown(keys: &[Stroke]) -> Vec<String> {
    keys.iter().map(Stroke::sign).collect()
}
/// Text with nothing in it that would be read as the name of a key.
fn literal(t: &str) -> String {
    t.replace('<', "<lt>")
}
impl Draft {
    /// As it is part of the way through, for a render.
    pub fn shown(keys: &str, mode: char) -> Self {
        Self {
            catching: keys.is_empty(),
            keys: keymap::strokes(keys, " ").unwrap_or_default(),
            mode,
            ..Self::default()
        }
    }
}
impl State {
    /// The demo with a few keymaps.
    pub fn with_keymaps(&mut self) {
        *self = Self::demo();
        self.demo_editor();
        self.keymaps.take(include_str!("keymaps.demo.lua"))
    }
    pub fn open_keymaps(&mut self, tx: &mut Tx) {
        self.check_keymaps(tx);
        self.binding = None;
        self.panel = "keymaps".into();
        self.prompt = TextEdit::default();
        self.cursor = 0;
        tx.focus("prompt", false)
    }
    /// The keymaps that fit what was typed, by their place in the list.
    pub fn keymap_rows(&self) -> Vec<usize> {
        let q = self.prompt.text.trim();
        let all = self.keymaps.maps.iter().enumerate();
        if q.is_empty() {
            return all.map(|x| x.0).collect();
        }
        let mut found: Vec<_> = all
            .filter_map(|(i, m)| {
                let score = fuzzy(&m.desc, q).map(|f| f.0);
                let keys = m.lhs.to_lowercase().contains(&q.to_lowercase());
                score.or(keys.then_some(0)).map(|s| (s, i))
            })
            .collect();
        found.sort_by_key(|(s, i)| (-s, *i));
        found.into_iter().map(|x| x.1).collect()
    }
    /// Whether Settings can write a keymap again, or it was made by more than a plain line.
    fn plain(&self, line: usize) -> bool {
        let text = self
            .keymaps
            .path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        line > 0 && text.lines().nth(line - 1).is_some_and(keymap::plain)
    }
    /// Open the file in whatever edits text here, with its first lines in it when it is new.
    pub fn edit_keymaps(&mut self, tx: &mut Tx) -> std::io::Result<()> {
        let Some(path) = self.keymaps.path.clone() else {
            self.notify("Keymaps are off in this window", tx);
            return Ok(());
        };
        if !path.exists() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?
            }
            std::fs::write(&path, keymap::HEAD)?;
            self.watch_keymaps()
        }
        let mut open = match () {
            _ if cfg!(target_os = "macos") => {
                let mut c = std::process::Command::new("/usr/bin/open");
                c.arg("-t");
                c
            }
            _ if cfg!(windows) => std::process::Command::new("notepad"),
            _ => std::process::Command::new("xdg-open"),
        };
        let mut child = open.arg(&path).spawn()?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }
    pub fn watch_keymaps(&mut self) {
        if let (Some(m), Some(p)) = (&mut self.monitor, &self.keymaps.path) {
            m.also(p)
        }
    }
    /// Begin a keymap, or change the one at this place in the list.
    pub fn bind(&mut self, at: Option<usize>, tx: &mut Tx) {
        let listed = self.panel == "keymaps";
        self.prompt = TextEdit::default();
        self.cursor = 0;
        if self.keymaps.path.is_none() && !self.demo {
            return self.notify("Keymaps are off in this window", tx);
        }
        let old = at.and_then(|i| self.keymaps.maps.get(i)).cloned();
        self.binding = Some(match old {
            Some(m) if self.plain(m.line) => Draft {
                kept: m.named.then(|| (m.rhs.clone(), m.desc.clone())),
                keys: m.keys,
                mode: m.mode,
                line: Some(m.line),
                listed,
                ..Draft::default()
            },
            Some(_) => {
                self.binding = None;
                self.act("keymap-file");
                return;
            }
            None => Draft {
                catching: true,
                listed,
                ..Draft::default()
            },
        });
        self.panel = "keymap".into();
        if at.is_some() {
            tx.focus("prompt", false)
        }
        tx.instant()
    }
    pub fn catching(&self) -> bool {
        self.panel == "keymap" && self.binding.as_ref().is_some_and(|b| b.catching)
    }
    /// A key pressed while the keys are being chosen.
    pub fn catch(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(b) = &mut self.binding else {
            return false;
        };
        tx.instant();
        if e.key == Key::Escape && b.keys.is_empty() {
            self.act("close");
            return true;
        }
        let Some(k) = Stroke::read(e) else {
            return true;
        };
        // Return after some keys means they are all there.
        if e.key == Key::Enter && !b.keys.is_empty() {
            self.caught(tx);
            return true;
        }
        let alone = b.keys.is_empty() && k.held();
        b.keys.push(k);
        b.due = tx.clock() + REST;
        tx.wake_at(b.due);
        if alone {
            self.caught(tx)
        }
        true
    }
    pub fn bind_due(&mut self, now: f64, tx: &mut Tx) -> bool {
        let due = self.catching()
            && self
                .binding
                .as_ref()
                .is_some_and(|b| !b.keys.is_empty() && now >= b.due);
        if due {
            self.caught(tx)
        }
        due
    }
    fn caught(&mut self, tx: &mut Tx) {
        let vim = self.settings.vim;
        if let Some(b) = &mut self.binding {
            b.catching = false;
            let fits = places(&b.keys, vim);
            if !fits.contains(&b.mode) {
                b.mode = match fits.first() {
                    Some('*') => '*',
                    _ if vim => 'n',
                    _ => 'h',
                }
            }
        }
        self.already();
        tx.focus("prompt", false);
        tx.instant()
    }
    /// The same keys in the same place are the keymap that is there, not another one.
    fn already(&mut self) {
        let Some(b) = self.binding.clone().filter(|b| b.line.is_none()) else {
            return;
        };
        let there = self
            .keymaps
            .maps
            .iter()
            .find(|m| m.mode == b.mode && m.keys == b.keys)
            .map(|m| m.line);
        if let Some(line) = there.filter(|l| self.plain(*l))
            && let Some(b) = &mut self.binding
        {
            b.line = Some(line)
        }
    }
    /// What the keys could do, for what was typed.
    pub fn bind_rows(&self) -> Vec<Choice> {
        let q = self.prompt.text.trim();
        let mode = self.binding.as_ref().map_or('*', |b| b.mode);
        let act = |name: &str| format!("<Cmd>{name}<CR>");
        let mut out: Vec<(i32, Choice)> = keymap::commands()
            .filter_map(|(name, title)| {
                let (score, hits) = if q.is_empty() {
                    (0, vec![])
                } else {
                    fuzzy(title, q)?
                };
                Some((
                    score,
                    Choice {
                        title: title.into(),
                        hits,
                        rhs: act(name),
                        sign: &ARROW,
                        named: true,
                    },
                ))
            })
            .collect();
        out.sort_by_key(|x| -x.0);
        let mut out: Vec<Choice> = out.into_iter().map(|x| x.1).collect();
        if q.chars().count() > 1 {
            let named = |title: String, rhs: String, sign| {
                let (_, hits) = fuzzy(&title, q)?;
                Some(Choice {
                    title,
                    hits,
                    rhs,
                    sign,
                    named: true,
                })
            };
            let themes = THEMES.iter().filter_map(|t| {
                named(
                    format!("Theme: {}", t.name),
                    act(&format!("theme {}", t.id)),
                    &THEME,
                )
            });
            let notes = self.library.notes.iter().filter_map(|n| {
                let plain = !n.title.contains(['<', '>']);
                named(
                    format!("Open {}", n.title),
                    act(&format!("open {}", n.title)),
                    &PAGE,
                )
                .filter(|_| plain && !n.title.is_empty())
            });
            out.extend(themes.take(4));
            out.extend(notes.take(4))
        }
        if !q.is_empty() && matches!(mode, 'n' | 'v' | 'i') {
            let typed = self.prompt.text.clone();
            let mut more = vec![Choice {
                title: format!("Press {q}"),
                hits: vec![],
                rhs: q.into(),
                sign: &BOARD,
                named: false,
            }];
            if mode == 'i' {
                more.insert(
                    0,
                    Choice {
                        title: format!("Type “{typed}”"),
                        hits: vec![],
                        rhs: literal(&typed),
                        sign: &TYPE,
                        named: false,
                    },
                )
            }
            // Something like `yiw` or `<Esc>` is keys, whatever command has those letters.
            if q.contains('<') || out.is_empty() {
                out.splice(0..0, more);
            } else {
                out.extend(more)
            }
        }
        out
    }
    pub fn bind_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if let Some(d) = workspace::vertical(e, false) {
            let n = self.bind_rows().len().max(1) as isize;
            self.cursor = (self.cursor as isize + d).rem_euclid(n) as usize;
            tx.instant();
            tx.scroll_into_view(format!("does-{}", self.cursor));
            return true;
        }
        match e.key {
            Key::Escape if self.binding.as_ref().is_some_and(|b| b.listed) => self.act("keymaps"),
            Key::Escape => self.act("close"),
            Key::Enter => self.act(&format!("keymap-pick:{}", self.cursor)),
            Key::Tab => self.bind_turn(if e.mods.shift { -1 } else { 1 }),
            // Back to the keys.
            Key::Backspace if self.prompt.text.is_empty() => {
                if let Some(b) = &mut self.binding {
                    b.keys.clear();
                    b.catching = true;
                    b.problem.clear()
                }
            }
            _ => return false,
        }
        tx.instant();
        true
    }
    /// Where it works: the next place that these keys can work in.
    fn bind_turn(&mut self, by: isize) {
        let vim = self.settings.vim;
        if let Some(b) = &mut self.binding {
            let fits = places(&b.keys, vim);
            let at = fits.iter().position(|m| *m == b.mode).unwrap_or(0) as isize;
            b.mode = fits[(at + by).rem_euclid(fits.len() as isize) as usize];
            b.problem.clear()
        }
        self.cursor = 0
    }
    /// Return on something for it to do.
    pub fn bind_pick(&mut self, i: usize, tx: &mut Tx) {
        let Some(pick) = self.bind_rows().into_iter().nth(i) else {
            return;
        };
        let Some(b) = self.binding.clone() else {
            return;
        };
        let leader = keymap::strokes(&self.keymaps.leader, " ").unwrap_or_default();
        let mut lhs = String::new();
        for (i, k) in b.keys.iter().enumerate() {
            if i == 0 && b.keys.len() > 1 && leader.len() == 1 && leader[0] == *k {
                lhs += "<leader>"
            } else {
                lhs += &k.write()
            }
        }
        let desc = match &b.kept {
            Some((rhs, desc)) if *rhs == pick.rhs => desc.clone(),
            _ if !pick.named => String::new(),
            _ => pick.title.clone(),
        };
        let line = keymap::sentence(b.mode, &lhs, &pick.rhs, &desc);
        let done = if self.keymaps.path.is_some() {
            self.keymaps.write(b.line, Some(&line))
        } else {
            // A render or a test has no file.
            let text = self.keymaps.maps.iter().fold(String::new(), |t, m| {
                t + &keymap::sentence(m.mode, &m.lhs, &m.rhs, &m.desc) + "\n"
            });
            self.keymaps.take(&(text + &line));
            Ok(())
        };
        if let Err(e) = done {
            if let Some(b) = &mut self.binding {
                b.problem = e
            }
            return;
        }
        self.watch_keymaps();
        let keys = shown(&b.keys).join(" ");
        self.binding = None;
        if b.listed {
            self.open_keymaps(tx)
        } else {
            self.act("close")
        }
        self.notify(format!("{keys}  {}", pick.title), tx)
    }
    pub fn keymaps_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let rows = self.keymap_rows();
        if let Some(d) = workspace::vertical(e, false) {
            let n = rows.len().max(1) as isize;
            self.cursor = (self.cursor as isize + d).rem_euclid(n) as usize;
            tx.instant();
            tx.scroll_into_view(format!("map-{}", self.cursor));
            return true;
        }
        let on = rows.get(self.cursor).copied();
        let trash = e.mods.cmd && matches!(e.key, Key::Backspace | Key::Delete);
        match e.key {
            Key::Escape => self.act("close"),
            Key::Enter => match on {
                Some(i) => self.bind(Some(i), tx),
                None => self.bind(None, tx),
            },
            _ if e.is_command('n') => self.bind(None, tx),
            _ if e.is_command('e') => self.act("keymap-file"),
            _ if trash => {
                if let Some(i) = on {
                    self.unbind(i, tx)
                }
            }
            _ => return false,
        }
        tx.instant();
        true
    }
    /// Take a keymap out. One that a loop or a function made is undone by a line of its own.
    pub fn unbind(&mut self, i: usize, tx: &mut Tx) {
        let Some(m) = self.keymaps.maps.get(i).cloned() else {
            return;
        };
        let done = if self.plain(m.line) {
            self.keymaps.write(Some(m.line), None)
        } else {
            let line = format!("hush.keymap.del(\"{}\", {})", m.mode, keymap::quote(&m.lhs));
            self.keymaps.write(None, Some(&line))
        };
        match done {
            Ok(()) => self.notify(format!("Removed {}", shown(&m.keys).join(" ")), tx),
            Err(e) => self.notify(e, tx),
        }
        self.cursor = self.cursor.min(self.keymap_rows().len().saturating_sub(1))
    }
}
/// The places where these keys can work.
fn places(keys: &[Stroke], vim: bool) -> Vec<char> {
    let chord = keys.len() == 1 && keys[0].held();
    PLACES
        .iter()
        .map(|p| p.0)
        .filter(|m| match m {
            '*' => chord,
            'n' | 'v' => vim,
            _ => true,
        })
        .collect()
}
/// What Hush does with these keys already.
fn taken(s: &State, b: &Draft) -> Option<String> {
    let keys: Vec<String> = shown(&b.keys);
    let mine = airy(&keys.join(" "));
    let groups: &[&str] = match b.mode {
        '*' => &["Anywhere", "Editor", "Panes", "Tabs"],
        'h' => &["Anywhere", "Home"],
        _ => &["Anywhere", "Editor", "Panes"],
    };
    // Ctrl is one key off a Mac, where the sheet writes it as ⌘.
    let same = |k: &str| airy(k) == mine;
    panels::built_in(s)
        .into_iter()
        .flatten()
        .filter(|g| groups.contains(&g.0))
        .flat_map(|g| g.1)
        .find(|(k, _)| k.iter().any(|k| same(k)))
        .map(|(_, what)| what)
}
fn caps(keys: &[Stroke], p: Palette) -> El {
    keys.iter().fold(row().gap(4.).items_center(), |r, k| {
        r.child(keycap(&k.sign(), p))
    })
}
/// The window that makes one.
pub fn make(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let Some(b) = &s.binding else {
        return root;
    };
    let foot = || crate::place::foot();
    if b.catching {
        let head = row().h(46.).w_full().px(16.).gap(10.).items_center();
        let head = if b.keys.is_empty() {
            head.child(icon(&BOARD, 14.).color(p.accent)).child(label(
                "Press the keys",
                14.,
                440.,
                p.ink,
            ))
        } else {
            head.child(caps(&b.keys, p))
        };
        let words = if b.keys.is_empty() {
            format!(
                "One press such as {}, or a few letters one after another.",
                airy("⇧⌘J")
            )
        } else {
            "Go on, or wait a moment.".into()
        };
        let body = row()
            .w_full()
            .h(56.)
            .px(16.)
            .items_center()
            .child(label(words, 13., 420., p.soft));
        let keys = if b.keys.is_empty() {
            foot()
        } else {
            foot().child(press("↵", "that’s all", p))
        };
        let keys = keys.child(space()).child(press("esc", "close", p));
        return crate::place::card(root, "keymap", p, (w, h), 136., [head, body, keys]);
    }
    let spot = row()
        .key("bind-place")
        .role("button")
        .label(format!("Works: {}", place(b.mode)))
        .h(24.)
        .px(8.)
        .gap(7.)
        .radius(6.)
        .items_center()
        .fill(p.ink.alpha(0.07))
        .press_scale(0.97)
        .on_press(|s: &mut State| s.bind_turn(1))
        .child(label(place(b.mode), 12.5, 480., p.ink));
    let head = row()
        .h(46.)
        .w_full()
        .pl(11.)
        .pr(14.)
        .gap(8.)
        .items_center()
        .child(
            caps(&b.keys, p)
                .key("bind-keys")
                .role("button")
                .label("Press other keys")
                .on_press(|s: &mut State| {
                    if let Some(b) = &mut s.binding {
                        b.keys.clear();
                        b.catching = true
                    }
                }),
        )
        .child(spot)
        .child(crate::place::line(
            s,
            if b.mode == 'i' {
                "Text to type, or a command"
            } else {
                "What should it do?"
            },
            |s, tx| {
                s.cursor = 0;
                if let Some(b) = &mut s.binding {
                    b.problem.clear()
                }
                tx.instant();
                tx.scroll_into_view("does-0")
            },
            p,
        ));
    let rows = s.bind_rows();
    let n = rows.len();
    let tall = crate::place::TALL;
    let high =
        ((n as f32).clamp(1., 7.) * tall + 12. + if n > 7 { tall * 0.5 } else { 0. }).min(h - 140.);
    let body = if rows.is_empty() {
        row()
            .w_full()
            .h(high)
            .center()
            .child(label("No command like that", 12.5, 400., p.soft))
    } else {
        let cells = rows
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let chosen = i == s.cursor;
                let ink = if chosen { p.ink } else { p.body };
                crate::place::cell(format!("does-{i}"), &c.title, chosen, p)
                    .on_press(move |s: &mut State| s.act(&format!("keymap-pick:{i}")))
                    .child(icon(c.sign, 13.).color(if chosen { p.accent } else { p.soft }))
                    .child(
                        crate::library::marked(&c.title, &c.hits, 13.5, 460., ink, p)
                            .grow(1.)
                            .min_w(0.),
                    )
            })
            .collect();
        crate::place::list("does", cells, high)
    };
    let mut keys = foot();
    keys = if !b.problem.is_empty() {
        keys.child(label(&b.problem, 12., 440., p.match_color).max_w(400.))
    } else {
        keys = keys
            .child(press("↵", "save", p))
            .child(press("tab", "where", p))
            .child(press("⌫", "keys", p))
            .child(space());
        match taken(s, b) {
            Some(what) if w > 420. => keys.child(
                label(
                    format!("instead of {}", lower(&what)),
                    11.5,
                    420.,
                    p.match_color,
                )
                .max_w(170.),
            ),
            _ => keys.child(press("esc", "close", p)),
        }
    };
    crate::place::card(root, "keymap", p, (w, h), high + 80., [head, body, keys])
}
fn lower(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| {
        f.to_lowercase().collect::<String>() + c.as_str()
    })
}
/// The list of them.
pub fn all(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let rows = s.keymap_rows();
    let head = row()
        .h(46.)
        .w_full()
        .px(16.)
        .gap(10.)
        .items_center()
        .child(icon(&BOARD, 14.).color(p.accent))
        .child(crate::place::line(
            s,
            "Find a keymap",
            |s, tx| {
                s.cursor = 0;
                tx.instant();
                tx.scroll_into_view("map-0")
            },
            p,
        ))
        .child(code(s.keymaps.maps.len().to_string(), 12., p.soft));
    let tall = crate::place::TALL;
    let wrong = s.keymaps.problem.as_ref();
    let high = (rows.len().max(1) as f32 * tall + 12.).clamp(56., (h * 0.56).max(56.));
    let list = if rows.is_empty() {
        let words = if s.keymaps.maps.is_empty() {
            "None yet. Press the keys you want, then say what they do."
        } else {
            "No keymap like that"
        };
        row()
            .w_full()
            .h(high)
            .center()
            .child(label(words, 12.5, 400., p.soft))
    } else {
        let cells = rows
            .iter()
            .enumerate()
            .map(|(i, at)| {
                let m = &s.keymaps.maps[*at];
                let chosen = i == s.cursor;
                let at = *at;
                crate::place::cell(format!("map-{i}"), &m.desc, chosen, p)
                    .on_press(move |s: &mut State| s.act(&format!("keymap-edit:{at}")))
                    .child(
                        label(&m.desc, 13.5, 460., if chosen { p.ink } else { p.body })
                            .min_w(0.)
                            .shrink(),
                    )
                    .child(label(place(m.mode), 12., 400., p.soft))
                    .child(space())
                    .child(caps(&m.keys, p))
            })
            .collect();
        crate::place::list("keymap-list", cells, high)
    };
    let body = match wrong {
        Some((n, e)) => col().w_full().child(list).child(
            row().w_full().h(32.).px(16.).items_center().child(label(
                format!("Line {n}: {e}"),
                12.,
                440.,
                p.match_color,
            )),
        ),
        None => list,
    };
    let more = if wrong.is_some() { 32. } else { 0. };
    let mut keys = crate::place::foot().child(press("⌘N", "new", p));
    if !rows.is_empty() {
        keys = keys.child(press("↵", "change", p));
        if w > 420. {
            keys = keys.child(press("⌘⌫", "remove", p))
        }
    }
    let keys = keys.child(press("⌘E", "keymaps.lua", p)).child(space());
    // Held keys are words on the others, and take the room.
    let keys = if crate::os::mac() || rows.is_empty() {
        keys.child(press("esc", "close", p))
    } else {
        keys
    };
    crate::place::card(
        root,
        "keymaps",
        p,
        (w, h),
        high + more + 80.,
        [head, body, keys],
    )
}
/// The keymaps on the sheet of shortcuts, in two columns.
pub fn yours(s: &State, p: Palette) -> Option<El> {
    let maps = &s.keymaps.maps;
    if maps.is_empty() {
        return None;
    }
    let side = |part: &[keymap::Map]| {
        part.iter()
            .fold(col().grow(1.).flex_basis(0.).min_w(0.).gap(2.), |c, m| {
                c.child(
                    row()
                        .w_full()
                        .h(28.)
                        .px(12.)
                        .gap(10.)
                        .items_center()
                        .child(label(&m.desc, 13.5, 460., p.body).min_w(0.).shrink())
                        .child(label(place(m.mode), 12., 400., p.soft))
                        .child(space())
                        .child(caps(&m.keys, p)),
                )
            })
    };
    let (a, b) = maps.split_at(maps.len().div_ceil(2));
    Some(row().w_full().gap(14.).child(side(a)).child(side(b)))
}
/// For the settings row: how many there are, or what is wrong.
pub fn state(s: &State) -> String {
    match (&s.keymaps.problem, s.keymaps.maps.len()) {
        (Some((n, _)), _) => format!("line {n} of keymaps.lua needs a look"),
        (_, 0) => "none yet".into(),
        (_, 1) => "one, also under Keyboard shortcuts".into(),
        (_, n) => format!("{n}, also under Keyboard shortcuts"),
    }
}
