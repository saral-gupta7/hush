//! Where things go: the small window that asks for a new note's folder or a new folder's, and the
//! list of folders. Both are a line to type in over the folders that fit what was typed.
use super::*;
use workspace::{fuzzy, parent};

/// Rows in sight before the list scrolls.
const MOST: f32 = 6.;
pub const TALL: f32 = 30.;
const WIDE: f32 = 440.;

/// What Return does with a row.
#[derive(Clone, PartialEq, Debug)]
pub enum Spot {
    /// Make what was typed, in the folder before the line.
    Here,
    /// A folder, and the letters of it that were typed.
    Folder(String, Vec<[usize; 2]>),
}
fn last(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}
/// How well a folder answers to a word, best first: its own name or the start of it, a word in it, then
/// letters in order anywhere in its path.
fn fit(folder: &str, q: &str) -> Option<(i32, Vec<[usize; 2]>)> {
    let name = last(folder);
    let from = folder.len() - name.len();
    let (low, want) = (name.to_lowercase(), q.to_lowercase());
    let rank = if low == want {
        3
    } else if low.starts_with(&want) {
        2
    } else if low
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.starts_with(&want))
    {
        1
    } else {
        0
    };
    let (score, hits, base) = match fuzzy(name, q) {
        Some((score, hits)) => (score, hits, from),
        None => {
            let (score, hits) = fuzzy(folder, q)?;
            (score, hits, 0)
        }
    };
    let hits = hits.iter().map(|[a, b]| [a + base, b + base]).collect();
    Some((rank * 10_000 + score, hits))
}
/// The folders that fit a word, best first. Those inside `near` come before others as good.
pub fn matches(folders: &[String], q: &str, near: &str) -> Vec<(i32, String, Vec<[usize; 2]>)> {
    let mut out: Vec<_> = folders
        .iter()
        .filter(|f| !f.is_empty())
        .filter_map(|f| {
            let (score, hits) = fit(f, q)?;
            let close = if parent(f) == near { 400 } else { 0 };
            Some((score + close, f.clone(), hits))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    out
}
/// Whether a match is one a person would mean by the word.
fn meant(score: i32) -> bool {
    score >= 10_000
}

impl State {
    /// Ask where a new note or folder goes. It starts at the open note's folder, or the one home shows.
    pub fn ask_place(&mut self, folder: bool, name: &str, tx: &mut Tx) {
        let at = match (self.base(), &self.current) {
            ("editor", Some(n)) => n.folder.clone(),
            _ => self.model.folder.clone(),
        };
        self.ask_place_in(folder, name, at, tx)
    }
    pub fn ask_place_in(&mut self, folder: bool, name: &str, at: String, tx: &mut Tx) {
        self.place = at;
        self.prompt = TextEdit::new(name);
        self.prompt.set_caret(name.len());
        self.cursor = 0;
        self.panel = if folder { "new-folder" } else { "new-note" }.into();
        tx.focus("prompt", false)
    }
    /// The rows of the window, the likeliest first.
    pub fn spots(&self) -> Vec<Spot> {
        let folder = self.panel == "new-folder";
        let q = self.prompt.text.trim();
        let row = |f: &String| Spot::Folder(f.clone(), vec![]);
        if q.is_empty() {
            // What is inside comes first, then the way to everywhere else.
            let all = &self.library.folders;
            let inner = all.iter().filter(|f| parent(f) == self.place);
            let other = all.iter().filter(|f| parent(f) != self.place);
            let some = inner
                .chain(other)
                .filter(|f| !f.is_empty() && **f != self.place)
                .map(row);
            return if folder {
                some.collect()
            } else {
                std::iter::once(Spot::Here).chain(some).collect()
            };
        }
        let found = matches(&self.library.folders, q, &self.place);
        // The start of a folder's name means the folder. Anything else is a name for the new note.
        let sure = !folder && q.chars().count() > 1 && found.first().is_some_and(|f| meant(f.0));
        let mut out: Vec<_> = found
            .into_iter()
            .map(|(_, f, hits)| Spot::Folder(f, hits))
            .collect();
        out.insert(if sure { 1 } else { 0 }, Spot::Here);
        out
    }
    /// The folder a written name stands for, looked for in the folder on show first.
    fn resolve(&self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let (score, folder, _) = matches(&self.library.folders, name, &self.place)
            .into_iter()
            .next()?;
        // Loose letters count only when they begin as the folder does.
        let first = |s: &str| s.chars().next().map(|c| c.to_lowercase().to_string());
        (meant(score) || first(last(&folder)) == first(name)).then_some(folder)
    }
    /// A slash ends the name of a folder: what stood before it moves out of the line and into the place.
    pub fn place_typed(&mut self) {
        self.cursor = 0;
        let mut text = self.prompt.text.clone();
        let whole = text.clone();
        while let Some((name, rest)) = text.split_once('/') {
            let to = match name.trim() {
                "" | "~" => Some(String::new()),
                "." => Some(self.place.clone()),
                ".." => Some(parent(&self.place).to_owned()),
                name => self.resolve(name),
            };
            let Some(to) = to else { break };
            self.place = to;
            text = rest.to_owned()
        }
        if text != whole {
            self.prompt = TextEdit::new(&text);
            self.prompt.set_caret(text.len())
        }
    }
    /// The folder Tab goes to: the chosen one, or the first in the list.
    fn next_place(&self) -> Option<String> {
        let all = self.spots();
        let of = |s: &Spot| match s {
            Spot::Folder(f, _) => Some(f.clone()),
            Spot::Here => None,
        };
        all.get(self.cursor)
            .and_then(of)
            .or_else(|| all.iter().find_map(of))
    }
    fn step_into(&mut self, folder: String) {
        self.place = folder;
        self.prompt = TextEdit::default();
        self.cursor = 0
    }
    /// Return on a row.
    pub fn place_pick(&mut self, i: usize, tx: &mut Tx) -> std::io::Result<()> {
        let folder = self.panel == "new-folder";
        let Some(spot) = self.spots().into_iter().nth(i) else {
            return Ok(());
        };
        let typed = self.prompt.text.trim().to_owned();
        match spot {
            Spot::Folder(to, _) if folder => {
                self.step_into(to);
                Ok(())
            }
            Spot::Folder(to, _) => self.make_note(to, "", tx),
            Spot::Here if folder => self.make_folder(&typed, tx),
            Spot::Here => {
                // Folders that aren't there yet are made on the way.
                let (dirs, name) = typed.rsplit_once('/').unwrap_or(("", &typed));
                let at = self.dig(dirs)?;
                self.make_note(at, name.trim(), tx)
            }
        }
    }
    /// Make the folders of a path inside the place, and return the last one's.
    fn dig(&mut self, path: &str) -> std::io::Result<String> {
        let mut at = self.place.clone();
        for name in path.split('/').map(str::trim).filter(|n| !n.is_empty()) {
            let name = vault::clean(name);
            let next = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}/{name}")
            };
            let there = |f: &&String| f.to_lowercase() == next.to_lowercase();
            if let Some(known) = self.library.folders.iter().find(there) {
                at = known.clone();
                continue;
            }
            at = if self.demo {
                next
            } else {
                vault::folder(&self.settings.root, &at, &name)?
            };
            self.library.folders.push(at.clone());
            self.library.folders.sort();
            self.last_write = Some(std::time::Instant::now())
        }
        Ok(at)
    }
    fn make_note(&mut self, folder: String, name: &str, tx: &mut Tx) -> std::io::Result<()> {
        self.panel.clear();
        // A note begun in a new pane belongs there.
        self.fill_split("new");
        self.new_note(&folder, name, &workspace::first(name), tx)?;
        // It has its name already, so the writing starts under it.
        if !name.trim().is_empty() {
            self.edit.set_caret(self.edit.text.len())
        }
        Ok(())
    }
    fn make_folder(&mut self, path: &str, tx: &mut Tx) -> std::io::Result<()> {
        if path.trim_matches(['/', ' ']).is_empty() {
            return Ok(());
        }
        let had = self.library.folders.len();
        let made = self.dig(path)?;
        if self.library.folders.len() == had {
            self.notify("That folder is already there", tx);
            return Ok(());
        }
        self.panel.clear();
        if self.model.page == "editor" {
            // The note stays open.
            self.refresh();
            tx.focus("editor", false)
        } else {
            self.model.folder = made.clone();
            self.goto("all", tx)
        }
        self.notify(format!("New folder {made}"), tx);
        Ok(())
    }
    pub fn place_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if let Some(d) = workspace::vertical(e, false) {
            let n = self.spots().len().max(1) as isize;
            self.cursor = (self.cursor as isize + d).rem_euclid(n) as usize;
            tx.instant();
            tx.scroll_into_view(format!("spot-{}", self.cursor));
            return true;
        }
        match e.key {
            Key::Escape => self.act("close"),
            Key::Enter => self.act(&format!("place-pick:{}", self.cursor)),
            Key::Tab if e.mods.shift => self.step_into(parent(&self.place.clone()).to_owned()),
            Key::Tab => {
                if let Some(to) = self.next_place() {
                    self.step_into(to)
                }
            }
            Key::Backspace if self.prompt.text.is_empty() => {
                self.step_into(parent(&self.place.clone()).to_owned())
            }
            _ if e.is_command('n') => {
                // The same keys again put it away, and the other pair turns it into the other.
                let folder = self.panel == "new-folder";
                if folder == e.mods.shift {
                    self.act("close")
                } else {
                    self.panel = if e.mods.shift {
                        "new-folder"
                    } else {
                        "new-note"
                    }
                    .into();
                    self.cursor = 0
                }
            }
            _ => return false,
        }
        tx.instant();
        true
    }
    /// The rows of the folder list: every folder as a tree, or those that fit what was typed.
    pub fn folder_rows(&self) -> Vec<(String, Vec<[usize; 2]>)> {
        let q = self.prompt.text.trim();
        if q.is_empty() {
            return std::iter::once(String::new())
                .chain(
                    self.library
                        .folders
                        .iter()
                        .filter(|f| !f.is_empty())
                        .cloned(),
                )
                .map(|f| (f, vec![]))
                .collect();
        }
        matches(&self.library.folders, q, "")
            .into_iter()
            .map(|(_, f, hits)| (f, hits))
            .collect()
    }
    pub fn open_folders(&mut self, tx: &mut Tx) {
        self.panel = "folder".into();
        self.prompt = TextEdit::default();
        self.easy = false;
        self.last_j = None;
        self.cursor = self
            .folder_rows()
            .iter()
            .position(|(f, _)| *f == self.model.folder)
            .unwrap_or(0);
        tx.focus("prompt", false);
        tx.scroll_into_view(format!("fd-{}", self.cursor))
    }
    /// Typing looks for a folder. A keymap for Escape leaves the line for the list as it does in the finder, and there
    /// single letters work.
    pub fn folder_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let rows = self.folder_rows();
        if let Some(d) = workspace::vertical(e, self.easy) {
            let n = rows.len().max(1) as isize;
            self.cursor = (self.cursor as isize + d).rem_euclid(n) as usize;
            tx.instant();
            tx.scroll_into_view(format!("fd-{}", self.cursor));
            return true;
        }
        let on = rows.get(self.cursor).map(|r| r.0.clone());
        let letter = workspace::text_key(e).map(str::to_owned);
        if !self.easy
            && self.settings.vim
            && let Some(k) = &letter
        {
            let now = tx.clock();
            let quick = self
                .last_j
                .take()
                .is_some_and(|t| now - t <= self.keymaps.quick());
            let at = self.prompt.focus;
            let before = self.prompt.text[..at].chars().next_back();
            if quick && self.keymaps.escapes(&self.prompt.text[..at], k) {
                self.prompt
                    .set_selection(at - before.map_or(0, char::len_utf8), at);
                self.prompt.insert("");
                self.easy = true;
                self.cursor = self.cursor.min(self.folder_rows().len().saturating_sub(1));
                tx.instant();
                return true;
            }
            self.last_j = Some(now);
        }
        let trash = e.mods.cmd && matches!(e.key, Key::Backspace | Key::Delete);
        match (&e.key, letter.as_deref()) {
            (Key::Escape, _) => self.act("close"),
            (Key::Enter, _) => match on {
                Some(f) => self.act(&format!("filter:{f}")),
                None => {
                    let name = self.prompt.text.trim().to_owned();
                    self.ask_place_in(true, &name, String::new(), tx)
                }
            },
            _ if e.is_command('n') => {
                self.ask_place_in(e.mods.shift, "", on.unwrap_or_default(), tx)
            }
            _ if trash => {
                if let Some(f) = on.filter(|f| !f.is_empty()) {
                    self.act(&format!("delete-folder:{f}"))
                }
            }
            (_, Some(k)) if self.easy => match (k, on) {
                ("l" | "o", Some(f)) => self.act(&format!("filter:{f}")),
                ("d", Some(f)) if !f.is_empty() => self.act(&format!("delete-folder:{f}")),
                ("n", on) => self.ask_place_in(true, "", on.unwrap_or_default(), tx),
                ("g", _) => {
                    self.cursor = 0;
                    tx.scroll_into_view("fd-0")
                }
                ("G", _) => {
                    self.cursor = rows.len().saturating_sub(1);
                    tx.scroll_into_view(format!("fd-{}", self.cursor))
                }
                ("i" | "a" | "/", _) => self.easy = false,
                ("q", _) => self.act("close"),
                _ => {}
            },
            _ => return false,
        }
        tx.instant();
        true
    }
}
/// The line both windows are typed into.
pub fn line(s: &State, hint: &str, changed: fn(&mut State, &mut Tx), p: Palette) -> El {
    text_input(&s.prompt, font(14., 440.))
        .key("prompt")
        .label(hint.to_owned())
        .autofocus()
        .single_line()
        .placeholder(hint.to_owned(), p.soft.alpha(0.8))
        .color(p.ink)
        .caret(
            p.accent.alpha(if s.easy { 0. } else { 1. }),
            p.accent.alpha(0.28),
        )
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(s.settings.blink)
        .on_edit(|s: &mut State| &mut s.prompt)
        .on_input_key(workspace::keys)
        .on_input_change(changed)
        .grow(1.)
        .min_w(0.)
        .h(18.5)
}
/// The window itself, over a page that is one step back.
pub fn card(root: El, key: &str, p: Palette, (w, h): (f32, f32), high: f32, parts: [El; 3]) -> El {
    let width = WIDE.min(w - 32.);
    let rule = || el().w_full().h(1.).fill(p.line);
    let [head, body, foot] = parts;
    let card = col()
        .key(format!("dialog-{key}"))
        .absolute((w - width) * 0.5, ((h - high) * 0.34).max(12.))
        .w(width)
        .radius(12.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .backdrop_blur(BackdropBlur::new(26.).saturate(1.5))
        .fill(p.pop.alpha(if p.glass { 0.82 } else { 0.95 }))
        .border(1., p.accent.mix(p.ink, 0.6).alpha(0.16))
        .child(head)
        .child(rule())
        .child(body)
        .child(rule())
        .child(foot);
    let veil = dim(p, "close")
        .backdrop_blur(BackdropBlur::new(0.))
        .fill(p.bg.alpha(0.45));
    root.child(veil).child(lift(card, p))
}
pub fn foot() -> El {
    row().h(32.).w_full().px(16.).gap(16.).items_center()
}
pub fn cell(key: String, name: &str, chosen: bool, p: Palette) -> El {
    let r = row()
        .key(key)
        .h(TALL)
        .w_full()
        .px(10.)
        .gap(9.)
        .radius(6.)
        .items_center()
        .role("button")
        .label(name.to_owned())
        .hover_fill(p.hover);
    if chosen {
        r.fill(p.accent.alpha(if p.light { 0.13 } else { 0.17 }))
    } else {
        r
    }
}
pub fn list(key: &'static str, rows: Vec<El>, high: f32) -> El {
    col()
        .key(key)
        .w_full()
        .h(high)
        .padding(6.)
        .scroll(ScrollSpec::default())
        .children(rows)
}
/// How many notes a folder holds. Under the pointer the way to the Trash takes its place.
pub fn tally(at: &str, folder: &str, count: usize, p: Palette) -> El {
    let count = code(count.to_string(), 12., p.soft.alpha(0.8));
    if folder.is_empty() {
        return count;
    }
    let act = format!("delete-folder:{folder}");
    let trash = row()
        .key(format!("{at}-{folder}"))
        .role("button")
        .label(format!("Delete {}", last(folder)))
        .pin(None, Some(0.), Some(-5.), None)
        .size(22., 22.)
        .radius(5.)
        .center()
        .hover_fill(p.ink.alpha(0.1))
        .press_scale(0.92)
        .motion(tok::motion::SNAPPY)
        .group_opacity(0., 1.)
        .on_press(move |s: &mut State| s.act(&act))
        .child(icon(&TRASH, 13.).color(p.body));
    row()
        .h(22.)
        .min_w(14.)
        .items_center()
        .justify_end()
        .child(count.group_opacity(1., 0.))
        .child(trash)
}
/// ⌘N and ⇧⌘N.
pub fn ask(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let folder = s.panel == "new-folder";
    let spots = s.spots();
    let typed = s.prompt.text.trim();
    let shown = |f: &str| match f {
        "" => s.vault_name(),
        f => f.replace('/', " / "),
    };
    // The folder it goes in stands before the line, a press or a Backspace away from the one around it.
    let place = row()
        .key("place-chip")
        .role("button")
        .label(format!("In {}", shown(&s.place)))
        .help(airy("Up a folder  ⌫"))
        .h(24.)
        .px(8.)
        .gap(7.)
        .radius(6.)
        .items_center()
        .fill(p.ink.alpha(0.07))
        .press_scale(0.97)
        .on_press(|s: &mut State| s.step_into(parent(&s.place.clone()).to_owned()))
        .child(icon(&FOLDER, 12.).color(p.accent))
        .child(label(shown(&s.place), 12.5, 480., p.ink).max_w(190.));
    let hint = if folder {
        "Name the new folder"
    } else {
        "Name it, or type a folder"
    };
    let head = row()
        .h(46.)
        .w_full()
        .pl(11.)
        .pr(14.)
        .gap(10.)
        .items_center()
        .child(place)
        .child(line(
            s,
            hint,
            |s, tx| {
                s.place_typed();
                tx.instant();
                tx.scroll_into_view("spot-0")
            },
            p,
        ));
    let tab = s.next_place();
    let mut rows = vec![];
    for (i, spot) in spots.iter().enumerate() {
        let chosen = i == s.cursor;
        let ink = if chosen { p.ink } else { p.body };
        let cell = |name: &str| {
            cell(format!("spot-{i}"), name, chosen, p)
                .on_press(move |s: &mut State| s.act(&format!("place-pick:{i}")))
        };
        rows.push(match spot {
            Spot::Here => {
                let name = match typed {
                    "" => "Untitled",
                    name => name,
                };
                let sign = if folder { &FOLDER } else { &PEN };
                cell(name)
                    .child(icon(sign, 13.).color(if chosen { p.accent } else { p.soft }))
                    .child(
                        label(name.replace('/', " / "), 13.5, 500., ink)
                            .min_w(0.)
                            .shrink(),
                    )
                    .child(space())
                    .child(
                        label(format!("in {}", last(&shown(&s.place))), 12.5, 400., p.soft)
                            .max_w(170.),
                    )
            }
            Spot::Folder(f, hits) => {
                let r = cell(f)
                    .child(icon(&FOLDER, 13.).color(if chosen { p.accent } else { p.soft }))
                    .child(
                        crate::library::marked(f, hits, 13.5, 460., ink, p)
                            .grow(1.)
                            .min_w(0.),
                    );
                if tab.as_ref() == Some(f) {
                    r.child(chord("tab", 11., p.soft))
                } else {
                    r
                }
            }
        })
    }
    let n = spots.len();
    let high =
        ((n as f32).clamp(1., MOST) * TALL + 12. + if n as f32 > MOST { TALL * 0.5 } else { 0. })
            .min(h - 120.);
    let body = if rows.is_empty() {
        row()
            .w_full()
            .h(high)
            .center()
            .child(label("The first folder in here", 12.5, 400., p.soft))
    } else {
        list("spots", rows, high)
    };
    use crate::finder::press;
    let on = spots.get(s.cursor);
    let does = match (folder, on) {
        (true, Some(Spot::Folder(..))) => "go in",
        (true, _) => "create",
        (_, Some(Spot::Folder(..))) => "new note there",
        _ => "create",
    };
    let mut keys = foot().child(press("↵", does, p));
    if tab.is_some() {
        keys = keys.child(press("tab", "complete", p))
    }
    if !s.place.is_empty() && w > 420. {
        keys = keys.child(press("⌫", "up", p))
    }
    let keys = keys.child(space()).child(press("esc", "close", p));
    card(root, &s.panel, p, (w, h), high + 80., [head, body, keys])
}
/// The list of folders: type to find one, Return to open it.
pub fn folders(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let all = s.folder_rows();
    let typed = s.prompt.text.trim();
    let count = s.library.folders.iter().filter(|f| !f.is_empty()).count();
    let head = row()
        .h(46.)
        .w_full()
        .pl(16.)
        .pr(16.)
        .gap(10.)
        .items_center()
        .child(if s.easy {
            crate::library::sigil(s, p)
        } else {
            icon(&FIND, 14.).color(p.accent)
        })
        .child(line(
            s,
            "Find a folder",
            |s, tx| {
                s.cursor = 0;
                tx.instant();
                tx.scroll_into_view("fd-0")
            },
            p,
        ))
        .child(code(
            if typed.is_empty() {
                count.to_string()
            } else {
                format!("{} of {count}", all.len())
            },
            12.,
            p.soft,
        ));
    let high = (all.len().max(1) as f32 * TALL + 12.).min(h * 0.56).round();
    let body = if all.is_empty() {
        row()
            .key("folder-none")
            .w_full()
            .h(high)
            .center()
            .child(label(format!("Make “{typed}”"), 13.5, 500., p.ink).max_w(WIDE * 0.7))
    } else {
        let rows = all
            .iter()
            .enumerate()
            .map(|(i, (f, hits))| {
                let chosen = s.cursor == i;
                let ink = if chosen { p.ink } else { p.body };
                let act = format!("filter:{f}");
                // A tree while nothing is typed. What was found is told apart by its whole path.
                let (name, deep) = match (f.as_str(), typed) {
                    ("", _) => ("All notes", 0),
                    (f, "") => (last(f), f.matches('/').count()),
                    (f, _) => (f, 0),
                };
                let r = cell(format!("fd-{i}"), name, chosen, p)
                    .pl(10. + deep as f32 * 14.)
                    .hover_group()
                    .on_press(move |s: &mut State| s.act(&act))
                    .child(icon(&FOLDER, 13.).color(if chosen { p.accent } else { p.soft }))
                    .child(
                        crate::library::marked(name, hits, 13., 460., ink, p)
                            .grow(1.)
                            .min_w(0.),
                    );
                let r = if *f == s.model.folder {
                    r.child(icon(&CHECK, 13.).color(p.accent))
                } else {
                    r
                };
                let n = match f.as_str() {
                    "" => s.library.notes.len(),
                    f => s.counts.iter().find(|c| c.0 == f).map_or(0, |c| c.1),
                };
                r.child(tally("trash", f, n, p))
            })
            .collect();
        list("folder-list", rows, high)
    };
    use crate::finder::press;
    let (new, trash) = if s.easy {
        ("n", "d")
    } else {
        ("⇧⌘N", "⌘⌫")
    };
    let mut keys = foot().child(press(
        "↵",
        if all.is_empty() { "create" } else { "open" },
        p,
    ));
    if w > 420. {
        keys = keys
            .child(press(new, "new", p))
            .child(press(trash, "delete", p))
    }
    let keys = keys.child(space()).child(press("esc", "close", p));
    card(root, "folder", p, (w, h), high + 80., [head, body, keys])
}
