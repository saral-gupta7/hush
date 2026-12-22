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
fn short(path: &Path) -> String {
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
fn count(s: &State) -> usize {
    match s.step {
        _ if s.model.page == "missing" => places(s).len(),
        HELLO => 1,
        FOLDER_STEP => places(s).len(),
        VIEW => THEMES.len(),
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
            VIEW => THEMES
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
                self.settings.theme = THEMES[self.cursor.min(THEMES.len() - 1)].id.clone();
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
            if grid && s.cursor > 0 {
                4
            } else {
                1
            }
        }
        (Key::Up, _) | (_, "k") => {
            if grid && s.cursor > 0 {
                -(s.cursor.min(4) as isize)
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
/// The shortcut as large keys.
fn keys_now(s: &State, p: Palette) -> El {
    let shown = crate::jot::glyphs(&s.settings.shortcut);
    let rest = shown.trim_start_matches(modifier);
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
    for m in shown[..shown.len() - rest.len()].chars() {
        r = r.child(cap(&m.to_string()))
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
    // The living theme has a line to itself.
    let (live, rest) = THEMES.split_at(1);
    for (r, chunk) in std::iter::once(live).chain(rest.chunks(4)).enumerate() {
        let mut line = row().gap(gap);
        for (c, t) in chunk.iter().enumerate() {
            let i = if r == 0 { 0 } else { r * 4 - 3 + c };
            let tone = |i: usize| hex(&t.colors[i]).unwrap();
            let on = s.cursor == i;
            let dots = row()
                .gap(4.)
                .child(el().size(7., 7.).radius(4.).fill(tone(5)))
                .child(el().size(7., 7.).radius(4.).fill(tone(6)));
            line = line.child(
                col()
                    .key(format!("theme-{i}"))
                    .role("button")
                    .label(t.name.clone())
                    .size(if i == 0 { room } else { wide }, 48.)
                    .px(10.)
                    .py(8.)
                    .radius(5.)
                    .justify_between()
                    .fill(tone(0))
                    .border(
                        if on { 2. } else { 1. },
                        if on { p.accent } else { tone(2).alpha(0.16) },
                    )
                    .motion(tok::motion::SNAPPY)
                    .press_scale(0.97)
                    .on_press(move |s: &mut State| s.act(&format!("setup-row:{i}")))
                    .child(
                        row()
                            .w_full()
                            .gap(8.)
                            .items_center()
                            .child(label(&t.name, 11.5, 580., tone(2)).min_w(0.))
                            .child(if i == 0 {
                                label("follows the time of day", 11.5, 440., tone(4)).min_w(0.)
                            } else {
                                el()
                            }),
                    )
                    .child(dots),
            )
        }
        grid = grid.child(line)
    }
    grid
}
/// The first thing anyone sees: the mountain, the name, and nothing to do but begin.
fn hello(s: &State, p: Palette, w: f32, h: f32) -> El {
    let mut root = el().w_full().h_full();
    let hour = s.day.fixed.unwrap_or(17.7);
    let px = if s.living() {
        s.sheet(hour, w / h, (0.62f32).max(w / h * 0.33 * 1.02).min(1.))
    } else {
        s.banner("auto")
    };
    if let Some(px) = px {
        root = root.child(
            el().key("banner")
                .absolute(0., 0.)
                .size(w, h)
                .pixels_fit(&px, rune::SurfaceFit::Fill),
        )
    }
    root.child(
        col()
            .absolute(0., h * 0.17)
            .w(w)
            .gap(14.)
            .items_center()
            .child(label("Hush", 46., 560., hex("#ffffff").unwrap()))
            .child(label(
                "A quiet place to write.",
                16.,
                440.,
                hex("#ffffff").unwrap().alpha(0.82),
            )),
    )
    .child(
        // The page's own colour under the footer.
        el().absolute(0., h - 150.).size(w, 150.).linear_gradient(
            std::f32::consts::PI,
            [(0., p.bg.alpha(0.)), (0.7, p.bg), (1., p.bg)],
        ),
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
                "Choose a view",
                "Fuji moves with your day. The others stay as they are.".into(),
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
    let mut foot = editor::foot(s, p, w, h, None);
    if !missing {
        let mut dots = row().gap(6.).items_center();
        for i in 0..STEPS {
            let on = i == s.step;
            dots = dots.child(
                el().key(format!("dot-{i}"))
                    .size(if on { 16. } else { 5. }, 5.)
                    .radius(2.5)
                    .fill(if on { p.accent } else { p.ink.alpha(0.2) })
                    .motion(tok::motion::SNAPPY),
            )
        }
        foot = foot.child(dots)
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
            .size(w, h - editor::LOW)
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
