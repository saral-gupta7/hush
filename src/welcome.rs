//! The first run, and what shows when the notes folder has gone missing.
use super::*;
use crate::finder::THEMES;
use std::path::{Path, PathBuf};

/// A choice of where notes live: title, detail and what picking it does.
struct Place {
    title: String,
    detail: String,
    act: String,
}
/// A path the way people write it, with `~` for home.
pub fn short(path: &Path) -> String {
    if cfg!(windows) {
        return path.display().to_string();
    }
    match std::env::home_dir().and_then(|h| path.strip_prefix(h).ok().map(Path::to_owned)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
fn places(s: &State) -> Vec<Place> {
    let missing = s.model.page == "missing";
    let fresh = Settings::default().root;
    let mut out = vec![];
    let choose = |title: &str| Place {
        title: title.into(),
        detail: "Any folder of Markdown files works".into(),
        act: "setup-pick".into(),
    };
    if missing {
        out.push(choose("Choose a folder…"));
        out.push(Place {
            title: "Look again".into(),
            detail: "If it’s on a drive that wasn’t connected".into(),
            act: "retry".into(),
        })
    } else {
        out.push(Place {
            title: "Start with a new folder".into(),
            detail: short(&fresh),
            act: format!("setup-root:{}", fresh.display()),
        })
    }
    for path in s.known.iter().take(3) {
        out.push(Place {
            title: path
                .file_name()
                .map_or("Folder".into(), |n| n.to_string_lossy().into_owned()),
            detail: short(path),
            act: format!("setup-root:{}", path.display()),
        })
    }
    if missing {
        if !s.known.contains(&fresh) {
            out.push(Place {
                title: "Start with a new folder".into(),
                detail: short(&fresh),
                act: format!("setup-root:{}", fresh.display()),
            })
        }
    } else {
        out.push(choose("Choose another folder…"))
    }
    out
}
/// The steps of the first run.
const HELLO: usize = 0;
const FOLDER_STEP: usize = 1;
const VIEW: usize = 2;
const CAPTURE: usize = 3;
const TYPING: usize = 4;
const STEPS: usize = 5;
/// The themes offered at the start: a few of each kind. The picker has the rest.
fn offered() -> Vec<&'static finder::Theme> {
    [
        "hush-dark",
        "hush-light",
        "tokyo-night",
        "rose-pine",
        "spider",
        "nevermore",
        "knight",
        "grand",
        "hunter",
        "wisteria",
        "railway",
        "winter",
    ]
    .iter()
    .filter_map(|id| THEMES.iter().find(|t| t.id == *id))
    .collect()
}
fn count(s: &State) -> usize {
    match s.step {
        _ if s.model.page == "missing" => places(s).len(),
        HELLO => 1,
        FOLDER_STEP => places(s).len(),
        VIEW => offered().len(),
        CAPTURE => jots(s).len(),
        _ => 2,
    }
}
/// Where quick captures can go: name, detail, and the folder, or `None` to choose one.
fn jots(s: &State) -> Vec<(String, &'static str, Option<PathBuf>)> {
    let mut out = vec![("Inbox".to_owned(), "One running note", Some(PathBuf::new()))];
    let each = "A new note each time";
    for name in ["Journal", "Daily", "Notes"] {
        let dir = s.settings.root.join(name);
        if dir.is_dir() {
            out.push((name.into(), each, Some(dir)))
        }
    }
    let set = &s.settings.jot;
    if !set.as_os_str().is_empty() && !out.iter().any(|x| x.2.as_ref() == Some(set)) {
        out.push((s.jot_place(), each, Some(set.clone())))
    }
    out.push(("Choose a folder…".into(), "", None));
    out
}
impl State {
    /// Begin the first run.
    pub fn welcome(&mut self) {
        self.model.page = "welcome".into();
        self.step = 0;
        self.calm = false;
        self.cursor = 0
    }
    /// Say the notes folder is gone and offer ways on.
    pub fn missing(&mut self) {
        self.monitor = None;
        self.loading = false;
        self.panel.clear();
        self.model.page = "missing".into();
        self.cursor = 0
    }
    pub fn setting_up(&self) -> bool {
        matches!(self.model.page.as_str(), "welcome" | "missing")
    }
    /// Move to a step and put the cursor on what is chosen there.
    fn go_step(&mut self, step: usize) {
        self.step = step;
        self.cursor = match step {
            VIEW => offered()
                .iter()
                .position(|t| t.id == self.settings.theme)
                .unwrap_or(0),
            CAPTURE => jots(self)
                .iter()
                .position(|x| x.2.as_ref() == Some(&self.settings.jot))
                .unwrap_or(0),
            TYPING => self.settings.vim as usize,
            _ => 0,
        }
    }
    /// Actions that belong to these pages. Returns whether it was one of them.
    pub fn setup_action(&mut self, cmd: &str, id: &str, tx: &mut Tx) -> bool {
        match cmd {
            "setup-pick" if !self.demo => tx.open_folder(
                rune::FileDialogOptions::default(),
                |s: &mut Self, res, _| match res {
                    Ok(Some(path)) => s.place(path),
                    Err(e) => s.error = e.to_string(),
                    _ => {}
                },
            ),
            "setup-pick" => {}
            "setup-root" => self.place(id.into()),
            "retry" => {
                let root = self.settings.root.clone();
                if root.is_dir() {
                    self.switch_root(root)
                } else {
                    self.notify("Still not there", tx)
                }
            }
            "setup-row" => {
                self.cursor = id.parse().unwrap_or(0);
                self.chose();
                // A picture is worth a second look. The rest is a choice made.
                if !matches!(self.step, VIEW | CAPTURE) || self.model.page == "missing" {
                    self.advance()
                } else if self.step == CAPTURE && self.cursor + 1 == count(self) {
                    self.pick_jot(tx)
                }
            }
            "setup-skip" => self.finish(),
            "setup-next" => {
                self.chose();
                self.advance()
            }
            "setup-back" if self.model.page == "welcome" => {
                self.go_step(self.step.saturating_sub(1))
            }
            _ => return false,
        }
        true
    }
    /// Apply what the cursor is on, for the steps that show it live.
    fn chose(&mut self) {
        if self.model.page != "welcome" {
            return;
        }
        match self.step {
            VIEW => {
                self.settings.theme = offered()[self.cursor.min(offered().len() - 1)].id.clone();
                self.apply_theme()
            }
            CAPTURE => {
                if let Some((_, _, Some(dir))) = jots(self).into_iter().nth(self.cursor) {
                    self.settings.jot = dir
                }
            }
            TYPING => self.settings.vim = self.cursor == 1,
            _ => {}
        }
    }
    fn advance(&mut self) {
        if self.model.page == "missing" || self.step == FOLDER_STEP {
            if let Some(p) = places(self).into_iter().nth(self.cursor) {
                self.action = p.act
            }
        } else if self.step == CAPTURE && self.cursor + 1 == count(self) {
            self.action = "jot-pick".into()
        } else if self.step == TYPING {
            self.finish()
        } else {
            self.go_step(self.step + 1)
        }
    }
    /// A folder was picked: go on with the first run, or straight back to work.
    fn place(&mut self, path: PathBuf) {
        self.settings.root = path;
        if self.model.page == "welcome" {
            self.go_step(VIEW)
        } else if let Err(e) = self.settle() {
            self.error = e.to_string()
        }
    }
    fn finish(&mut self) {
        self.vim = vim::Vim::load(&self.settings);
        if self.demo {
            self.model.page = "all".into();
            return self.refresh();
        }
        if let Err(e) = self.settle() {
            self.error = e.to_string()
        }
    }
    /// Open the chosen folder, making it first when it is new. A new one starts with one note.
    fn settle(&mut self) -> std::io::Result<()> {
        let root = self.settings.root.clone();
        if !root.exists() {
            std::fs::create_dir_all(&root)?;
            vault::create(&root, "", "Welcome", include_str!("welcome.md"))?;
        }
        self.settings.welcomed = true;
        self.switch_root(root);
        self.persist();
        Ok(())
    }
}
pub fn keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let n = count(s) as isize;
    // Any new combination on the capture step becomes its shortcut.
    if s.model.page == "welcome"
        && s.step == CAPTURE
        && let Some(keys) = crate::jot::recorded(e)
    {
        s.settings.shortcut = keys;
        return true;
    }
    let grid = s.model.page == "welcome" && s.step == VIEW;
    let text = match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl => t.as_str(),
        _ => "",
    };
    let d = match (&e.key, text) {
        (Key::Down, _) | (_, "j") => {
            if grid {
                4
            } else {
                1
            }
        }
        (Key::Up, _) | (_, "k") => {
            if grid {
                -4
            } else {
                -1
            }
        }
        (Key::Right, _) | (_, "l") if grid => 1,
        (Key::Left, _) | (_, "h") if grid => -1,
        (Key::Tab, _) => {
            if e.mods.shift {
                -1
            } else {
                1
            }
        }
        (Key::Enter, _) => {
            s.act("setup-next");
            return true;
        }
        (Key::Escape | Key::Backspace, _) => {
            s.act("setup-back");
            return true;
        }
        // Nothing else has a page to act on yet.
        _ => return true,
    };
    s.cursor = (s.cursor as isize + d).rem_euclid(n) as usize;
    s.chose();
    tx.instant();
    true
}
/// One choice on a line: its name, and a word about it.
fn option(s: &State, i: usize, title: &str, detail: &str, p: Palette) -> El {
    let on = s.cursor == i;
    let mut r = row()
        .key(format!("place-{i}"))
        .role("button")
        .label(title.to_owned())
        .w_full()
        .h(46.)
        .px(INSET)
        .gap(16.)
        .radius(6.)
        .items_center()
        .on_press(move |s: &mut State| s.act(&format!("setup-row:{i}")))
        .child(
            label(
                title,
                14.5,
                if on { 540. } else { 440. },
                if on { p.ink } else { p.body },
            )
            .min_w(0.),
        )
        .child(space())
        .child(label(detail, 13., 420., p.soft).min_w(0.));
    r = if on {
        r.fill(p.ink.alpha(0.07))
    } else {
        r.hover_fill(p.hover)
    };
    r
}
/// The space text keeps from the edge of a highlight.
const INSET: f32 = 14.;
/// Height of the bar along the foot of these pages.
const FOOT: f32 = 46.;
/// The shortcut as large keys.
fn keys_now(s: &State, p: Palette) -> El {
    let shown = crate::jot::glyphs(&s.settings.shortcut);
    let rest = shown.trim_start_matches(os::sign);
    let mut r = row().gap(8.).items_center().px(INSET);
    let cap = |k: &str| {
        row()
            .h(44.)
            .min_w(44.)
            .px(14.)
            .center()
            .radius(7.)
            .border(1., p.ink.alpha(0.16))
            .child(label(k, 15., 480., p.ink))
    };
    for m in os::held(&shown[..shown.len() - rest.len()]) {
        r = r.child(cap(&m))
    }
    r.child(cap(rest)).child(
        label("Press new keys to change it", 13., 420., p.soft)
            .ml(12.)
            .min_w(0.),
    )
}
fn swatches(s: &State, p: Palette, room: f32) -> El {
    let gap = 8.;
    let wide = ((room - gap * 3.) / 4.).floor();
    let mut grid = col().gap(gap);
    for (r, chunk) in offered().chunks(4).enumerate() {
        let mut line = row().gap(gap);
        for (c, t) in chunk.iter().enumerate() {
            let i = r * 4 + c;
            line = line.child(
                swatch(t, s.cursor == i, (wide, 74.), p)
                    .key(format!("theme-{i}"))
                    .on_press(move |s: &mut State| s.act(&format!("setup-row:{i}"))),
            )
        }
        grid = grid.child(line)
    }
    grid
}
/// The first thing anyone sees: a room full of noise that falls quiet around the name.
fn hello(s: &State, p: Palette, w: f32, h: f32) -> El {
    const SIDE: i32 = 26;
    const TALL: f32 = 76.;
    let mut wave = row()
        .key("wave")
        .h(TALL)
        .gap(5.)
        .items_center()
        .on_mount(|s: &mut State, _| s.calm = true);
    for i in -SIDE..=SIDE {
        let far = i.unsigned_abs() as f32 / SIDE as f32;
        // What is left when it is quiet is the mark, and a dot for everything else.
        let rest = crate::meter::MARK
            .get((i + 2) as usize)
            .map_or(4., |v| v * TALL * 0.62);
        let x = i as f32;
        let loud = ((x * 0.9).sin() * (x * 0.37 + 1.).cos() + (x * 1.7).sin() * 0.5).abs();
        let loud = (TALL * loud * (1. - far * far * 0.8)).clamp(6., TALL);
        let mark = i.abs() <= 2;
        wave = wave.child(
            el().w(4.)
                .radius(2.)
                .fill(if mark {
                    p.accent
                } else {
                    p.ink.alpha(0.34 * (1. - far * 0.8))
                })
                // The middle settles first and the quiet spreads outwards.
                .animated_height(
                    if s.calm { rest } else { loud },
                    rune::Spring::new(0.7 + far * 0.9, 0.),
                ),
        )
    }
    el().w_full().h_full().child(
        col()
            .absolute(0., (h - FOOT) * 0.5 - 120.)
            .w(w)
            .items_center()
            .child(wave)
            .child(label("Hush", 40., 600., p.ink).mt(34.))
            .child(label("A quiet place to write.", 15., 420., p.soft).mt(8.)),
    )
}
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let missing = s.model.page == "missing";
    let room = 520f32.min(w - 40.);
    let (title, body) = if missing {
        (
            "Your notes folder isn’t there",
            format!(
                "Hush looked for {}. Nothing has been deleted.",
                short(&s.settings.root)
            ),
        )
    } else {
        match s.step {
            HELLO => ("", String::new()),
            FOLDER_STEP => (
                "Where should your notes live?",
                "Plain Markdown files, in a folder that stays yours.".into(),
            ),
            VIEW => (
                "Choose a theme",
                airy("Move through them to see each one. ⇧⌘T has many more."),
            ),
            CAPTURE => (
                "Catch a thought anywhere",
                "Press these keys in any app and start typing.".into(),
            ),
            _ => (
                "How do you like to type?",
                "You can change your mind in Settings.".into(),
            ),
        }
    };
    let mut choices = col().w_full().gap(2.);
    if missing || s.step == FOLDER_STEP {
        for (i, o) in places(s).into_iter().enumerate() {
            choices = choices.child(option(s, i, &o.title, &o.detail, p))
        }
    } else if s.step == VIEW {
        choices = choices.child(swatches(s, p, room - INSET * 2.).mx(INSET))
    } else if s.step == CAPTURE {
        choices = choices
            .child(keys_now(s, p).mb(22.))
            .child(el().h(1.).mx(INSET).mb(10.).fill(p.line));
        for (i, (name, what, _)) in jots(s).into_iter().enumerate() {
            choices = choices.child(option(s, i, &name, what, p))
        }
    } else if s.step == TYPING {
        choices = choices
            .child(option(s, 0, "Like any other app", "Click and type", p))
            .child(option(
                s,
                1,
                "With Vim keys",
                "Modes, motions and your Neovim mappings",
                p,
            ))
    }
    let mut foot = editor::foot(s, p, w, h, FOOT).px(24.).gap(20.);
    if !missing {
        // The mark fills up, a bar for each step.
        let colors = std::array::from_fn(|i| {
            if i <= s.step {
                p.accent
            } else {
                p.ink.alpha(0.2)
            }
        });
        foot = foot
            .child(crate::meter::bars(18., colors).label(format!("Step {} of {STEPS}", s.step + 1)))
    }
    foot = foot.child(space());
    let word = |id: &'static str, what: &str, key: &str, strong: bool| {
        let mut r = row()
            .key(id)
            .role("button")
            .label(what.to_owned())
            .h(30.)
            .gap(9.)
            .items_center()
            .on_press(move |s: &mut State| s.act(id))
            .child(label(
                what,
                13.,
                if strong { 520. } else { 440. },
                if strong { p.ink } else { p.soft },
            ));
        if !key.is_empty() {
            r = r.child(chord(key, 12., p.soft))
        }
        r
    };
    if !missing && s.step > HELLO {
        foot = foot
            .child(word("setup-back", "Back", "", false))
            .child(word("setup-skip", "Skip", "", false))
    }
    foot = foot.child(word(
        "setup-next",
        match s.step {
            _ if missing => "Choose",
            HELLO => "Begin",
            TYPING => "Open Hush",
            _ => "Continue",
        },
        "↵",
        true,
    ));
    let root = backdrop(el().key("welcome").w_full().h_full(), p);
    let page = if !missing && s.step == HELLO {
        el().key("setup").w_full().h_full().child(hello(s, p, w, h))
    } else {
        col()
            .key("setup")
            .absolute(0., 0.)
            .size(w, h - FOOT)
            .items_center()
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key(format!("step-{}", s.step))
                    .w(room)
                    .pt((h * 0.17).max(bar + 16.))
                    .pb(28.)
                    .gap(28.)
                    .child(
                        col()
                            .w_full()
                            .px(INSET)
                            .gap(9.)
                            .child(label(title, 26., 580., p.ink).w_full())
                            .child(
                                text(body)
                                    .font(font(14.5, 420.).lh(22.))
                                    .color(p.soft)
                                    .wrap_anywhere()
                                    .w_full(),
                            ),
                    )
                    .child(choices),
            )
    };
    root.child(page)
        .child(foot)
        .child(el().absolute(0., 0.).w_full().h(bar).window_drag())
}
