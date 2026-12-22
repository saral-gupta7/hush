//! The first run, and what shows when the notes folder has gone missing.
use super::*;
use crate::finder::THEMES;
use std::path::{Path, PathBuf};

/// A choice of where notes live: picture, title, detail and what picking it does.
struct Place {
    icon: &'static Icon,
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
        icon: &OPEN,
        title: title.into(),
        detail: "Any folder of Markdown files works".into(),
        act: "setup-pick".into(),
    };
    if missing {
        out.push(choose("Choose a folder…"));
        out.push(Place {
            icon: &RETRY,
            title: "Look again".into(),
            detail: "If it’s on a drive that wasn’t connected".into(),
            act: "retry".into(),
        })
    } else {
        out.push(Place {
            icon: &PEN,
            title: "Start with a new folder".into(),
            detail: short(&fresh),
            act: format!("setup-root:{}", fresh.display()),
        })
    }
    for path in s.known.iter().take(3) {
        out.push(Place {
            icon: &FOLDER,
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
                icon: &PEN,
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
fn count(s: &State) -> usize {
    match s.step {
        _ if s.model.page == "missing" => places(s).len(),
        0 => places(s).len(),
        1 => THEMES.len(),
        _ => 2,
    }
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
            1 => THEMES
                .iter()
                .position(|t| t.id == self.settings.theme)
                .unwrap_or(0),
            2 => self.settings.vim as usize,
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
                if self.step != 1 {
                    self.advance()
                }
            }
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
            1 => {
                self.settings.theme = THEMES[self.cursor.min(THEMES.len() - 1)].id.clone();
                self.apply_theme()
            }
            2 => self.settings.vim = self.cursor == 1,
            _ => {}
        }
    }
    fn advance(&mut self) {
        if self.model.page == "missing" || self.step == 0 {
            if let Some(p) = places(self).into_iter().nth(self.cursor) {
                self.action = p.act
            }
        } else if self.step == 1 {
            self.go_step(2)
        } else {
            self.finish()
        }
    }
    /// A folder was picked: go on with the first run, or straight back to work.
    fn place(&mut self, path: PathBuf) {
        self.settings.root = path;
        if self.model.page == "welcome" {
            self.go_step(1)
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
    let grid = s.model.page == "welcome" && s.step == 1;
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
/// One choice: a picture, a title and a detail.
fn option(s: &State, i: usize, sym: &'static Icon, title: &str, detail: &str, p: Palette) -> El {
    let on = s.cursor == i;
    let r = row()
        .key(format!("place-{i}"))
        .role("button")
        .label(title.to_owned())
        .w_full()
        .h(54.)
        .px(12.)
        .gap(12.)
        .radius(6.)
        .items_center()
        .motion(tok::motion::SNAPPY)
        .press_scale(0.99)
        .on_press(move |s: &mut State| s.act(&format!("setup-row:{i}")))
        .child(
            row()
                .size(30., 30.)
                .center()
                .radius(5.)
                .fill(if on { p.accent } else { p.ink.alpha(0.08) })
                .child(icon(sym, 15.).color(if on { p.bg } else { p.soft })),
        )
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(3.)
                .child(label(title, 13.5, 580., p.ink).w_full())
                .child(label(detail, 12., 420., p.soft).w_full()),
        );
    let r = if on {
        r.child(chord("↵", 12., p.accent))
    } else {
        r
    };
    r.fill(p.pop.alpha(if p.light { 0.85 } else { 0.7 }))
        .border(
            1.,
            if on {
                p.accent.alpha(0.8)
            } else {
                p.ink.alpha(0.12)
            },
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
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let missing = s.model.page == "missing";
    let room = 520f32.min(w - 48.);
    let deep = (h * 0.42).clamp(200., 360.);
    let (title, body) = if missing {
        (
            "Notes folder not found".to_owned(),
            format!(
                "Hush looked for {} and it isn’t there. Hush hasn’t deleted anything.",
                short(&s.settings.root)
            ),
        )
    } else {
        match s.step {
            0 => (
                "Welcome to Hush".to_owned(),
                "Notes are plain Markdown files in a folder you own. Where should they live?"
                    .into(),
            ),
            1 => (
                "Pick a view".to_owned(),
                "Fuji moves with your day. The others stay as they are. Change it any time.".into(),
            ),
            _ => (
                "How do you like to type?".to_owned(),
                "You can switch in Settings at any time.".into(),
            ),
        }
    };
    let mut choices = col().w_full().gap(8.);
    if missing || s.step == 0 {
        for (i, o) in places(s).into_iter().enumerate() {
            choices = choices.child(option(s, i, o.icon, &o.title, &o.detail, p))
        }
    } else if s.step == 1 {
        choices = choices.child(swatches(s, p, room))
    } else {
        choices = choices
            .child(option(
                s,
                0,
                &TYPE,
                "Like any other app",
                "Click and type",
                p,
            ))
            .child(option(
                s,
                1,
                &KEYS,
                "With Vim keys",
                "Modes, motions and Neovim mappings",
                p,
            ))
            .child(
                row()
                    .w_full()
                    .justify_center()
                    .gap(if room > 440. { 24. } else { 14. })
                    .pt(14.)
                    .child(hint(&["⌘K"], "Find", p))
                    .child(hint(&["⌘N"], "New note", p))
                    .child(hint(&["⌘/"], "All keys", p)),
            )
    }
    let mut foot = row().w_full().h(40.).items_center();
    if !missing {
        let mut dots = row().gap(6.).items_center();
        for i in 0..3 {
            dots = dots.child(
                el().size(if i == s.step { 18. } else { 6. }, 6.)
                    .radius(3.)
                    .fill(if i == s.step {
                        p.accent
                    } else {
                        p.ink.alpha(0.2)
                    })
                    .motion(tok::motion::SNAPPY),
            )
        }
        foot = foot.child(dots).child(space());
        if s.step > 0 {
            foot = foot.child(outline("Back", "setup-back", "esc", p).mr(8.))
        }
        foot = foot.child(solid(
            if s.step == 2 { "Open Hush" } else { "Continue" },
            "setup-next",
            "↵",
            p,
        ))
    }
    let mut root = backdrop(col().key("welcome").w_full().h_full(), p);
    if let Some(art) = library::banner(s, "auto", w, deep, p) {
        root = root.child(art)
    }
    root.child(
        col()
            .key("setup")
            .w_full()
            .h_full()
            .items_center()
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key(format!("step-{}", s.step))
                    .w(room)
                    .pt(deep - 92.)
                    .pb(28.)
                    .gap(20.)
                    .child(
                        col()
                            .w_full()
                            .gap(8.)
                            .child(label(title, 28., 620., p.ink).w_full())
                            .child(
                                text(body)
                                    .font(font(13.5, 420.).lh(20.))
                                    .color(p.body)
                                    .wrap_anywhere()
                                    .w_full(),
                            ),
                    )
                    .child(choices)
                    .child(foot),
            ),
    )
    .child(el().absolute(0., 0.).w_full().h(bar).window_drag())
}
