//! Settings, shortcuts, dialogs and the theme picker routing.
use super::*;
use finder::THEMES;

impl State {
    pub fn apply_theme(&mut self) {
        let id = self.settings.theme.clone();
        self.show_theme(&id)
    }
    fn show_theme(&mut self, id: &str) {
        let t = THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0]);
        self.model.fuji = t.id.starts_with("fuji-");
        self.model.light = t.light;
        self.model.colors = t.colors.clone()
    }
    /// Recolour the app for the highlighted theme without saving it.
    pub fn preview_theme(&mut self) {
        let list = finder::theme_matches(&self.theme_query.text);
        match list.get(self.theme_pick) {
            Some(&i) => self.show_theme(&THEMES[i].id.clone()),
            None => self.apply_theme(),
        }
    }
    pub fn open_themes(&mut self) {
        self.panel = "theme".into();
        self.theme_query = TextEdit::default();
        let list = finder::theme_matches("");
        self.theme_pick = list
            .iter()
            .position(|&i| THEMES[i].id == self.settings.theme)
            .unwrap_or(0);
    }
    pub fn picked_theme(&self) -> Option<String> {
        let list = finder::theme_matches(&self.theme_query.text);
        list.get(self.theme_pick).map(|&i| THEMES[i].id.clone())
    }
    /// Step the saved theme forwards or backwards through the curated list.
    pub fn cycle_theme(&mut self, delta: isize) {
        let i = THEMES
            .iter()
            .position(|t| t.id == self.settings.theme)
            .unwrap_or(0) as isize;
        let n = THEMES.len() as isize;
        self.settings.theme = THEMES[(i + delta).rem_euclid(n) as usize].id.clone();
        self.apply_theme();
        self.persist()
    }
}

/// Rows the settings sheet's keyboard cursor visits, in order.
pub fn setting_rows(s: &State) -> Vec<&'static str> {
    let mut rows = vec![
        "theme", "themes", "glass", "size", "vim", "sync", "counts", "split",
    ];
    if s.model.page == "editor" {
        rows.extend(["reading", "rename", "delete"]);
    }
    rows.extend(["vault", "mkdir", "capture", "keys"]);
    rows
}
fn switch(on: bool, p: Palette) -> El {
    let knob = el()
        .size(16., 16.)
        .radius(8.)
        .fill(if on {
            hex("#ffffff").unwrap()
        } else {
            p.ink.alpha(0.8)
        })
        .shadow(1., 3., p.shade().alpha(0.25))
        .offset(if on { 14. } else { 0. }, 0.)
        .offset_motion(tok::motion::SNAPPY);
    row()
        .w(34.)
        .h(20.)
        .px(2.)
        .radius(10.)
        .items_center()
        .fill(if on { p.accent } else { p.ink.alpha(0.16) })
        .motion(tok::motion::SNAPPY)
        .child(knob)
}
fn setting(s: &State, id: &'static str, title: &str, detail: &str, right: El, p: Palette) -> El {
    let rows = setting_rows(s);
    let focused = rows.get(s.cursor) == Some(&id);
    let mut r = row()
        .key(id)
        .w_full()
        .min_h(46.)
        .px(12.)
        .py(6.)
        .gap(14.)
        .radius(5.)
        .items_center()
        .role("button")
        .label(title.to_owned())
        .hover_fill(p.hover)
        .press_scale(0.99)
        .on_pointer_move(move |s: &mut State, _| {
            if let Some(i) = setting_rows(s).iter().position(|r| *r == id)
                && s.cursor != i
            {
                s.cursor = i
            }
        })
        .on_press(move |s: &mut State| s.act(id));
    if focused {
        r = r.fill(p.ink.alpha(0.07))
    }
    let mut text_col = col()
        .grow(1.)
        .min_w(0.)
        .gap(3.)
        .child(label(title, 14., 540., p.ink));
    if !detail.is_empty() {
        text_col = text_col.child(label(detail, 12., 440., p.soft))
    }
    r.child(text_col).child(right)
}
fn section(name: &str, p: Palette) -> El {
    row()
        .w_full()
        .px(12.)
        .pt(18.)
        .pb(6.)
        .gap(10.)
        .items_center()
        .child(eyebrow(name, p))
        .child(el().h(1.).grow(1.).fill(p.line))
}
fn theme_grid(s: &State, p: Palette, width: f32) -> El {
    let cols = 5;
    let gap = 8.;
    let tile = ((width - 24. - gap * (cols as f32 - 1.)) / cols as f32).floor();
    let focused = setting_rows(s).get(s.cursor) == Some(&"themes");
    let mut grid = col().gap(gap).px(12.).pt(4.).pb(4.).key("themes");
    for chunk in THEMES.chunks(cols) {
        let mut line = row().gap(gap);
        for t in chunk {
            let c = |i: usize| hex(&t.colors[i]).unwrap();
            let on = s.settings.theme == t.id;
            let id = format!("pick:{}", t.id);
            let mut b = col()
                .key(id.clone())
                .w(tile)
                .h(54.)
                .radius(5.)
                .px(10.)
                .py(8.)
                .justify_between()
                .fill(c(0))
                .role("button")
                .label(t.name.clone())
                .press_scale(0.96)
                .motion(tok::motion::SNAPPY)
                .on_press(move |s: &mut State| s.act(&id));
            b = if on {
                b.border(2., p.accent)
            } else {
                b.border(1., c(2).alpha(0.12))
            };
            let dots = row()
                .gap(4.)
                .child(el().size(8., 8.).radius(4.).fill(c(5)))
                .child(el().size(8., 8.).radius(4.).fill(c(6)))
                .child(el().size(8., 8.).radius(4.).fill(c(3).alpha(0.6)));
            line = line.child(
                b.child(label(&t.name, 11.5, 600., c(2)).w_full())
                    .child(dots),
            )
        }
        grid = grid.child(line)
    }
    let mut wrap = col().w_full().radius(6.).py(4.);
    if focused {
        wrap = wrap.fill(p.ink.alpha(0.05))
    }
    wrap.child(grid)
}
fn settings(s: &State, p: Palette, width: f32) -> El {
    let set = &s.settings;
    let current = THEMES
        .iter()
        .find(|t| t.id == set.theme)
        .map_or("", |t| t.name.as_str());
    let mut c = col()
        .w_full()
        .gap(2.)
        .child(section("Appearance", p))
        .child(setting(
            s,
            "theme",
            "Theme",
            current,
            hint(&["⇧⌘T"], "Search", p),
            p,
        ))
        .child(theme_grid(s, p, width))
        .child(setting(
            s,
            "glass",
            "Glass",
            "Frosted toolbars and panels over a blurred page",
            switch(set.glass, p),
            p,
        ))
        .child(setting(
            s,
            "size",
            "Text size",
            "Editor body size",
            row()
                .items_center()
                .gap(2.)
                .child(button(
                    label("−", 17., 500., p.accent),
                    "smaller",
                    "Smaller",
                    p,
                ))
                .child(
                    code(format!("{} pt", set.size), 12., p.body)
                        .w(42.)
                        .center(),
                )
                .child(button(
                    label("+", 17., 500., p.accent),
                    "larger",
                    "Larger",
                    p,
                )),
            p,
        ))
        .child(section("Editor", p))
        .child(setting(
            s,
            "vim",
            "Vim mode",
            "Modal editing with a block cursor in Normal",
            switch(set.vim, p),
            p,
        ))
        .child(setting(
            s,
            "sync",
            "Neovim mappings",
            "Reads jk, cw and cp from ~/.config/nvim",
            switch(set.sync, p),
            p,
        ))
        .child(setting(
            s,
            "counts",
            "Word count",
            "Shown in the status line",
            switch(set.counts, p),
            p,
        ))
        .child(setting(
            s,
            "split",
            "Finder preview",
            "Show the highlighted note beside results",
            switch(set.preview, p),
            p,
        ));
    if s.model.page == "editor" {
        c = c
            .child(section("This note", p))
            .child(setting(
                s,
                "reading",
                "Reading mode",
                "Hide Markdown syntax",
                hint(&["⇧⌘R"], "", p),
                p,
            ))
            .child(setting(s, "rename", "Rename file", "", el(), p))
            .child(setting(s, "delete", "Move to Trash…", "", el(), p));
    }
    c.child(section("Vault", p))
        .child(setting(
            s,
            "vault",
            "Vault folder",
            &set.root.display().to_string(),
            hint(&["⇧⌘O"], "Change", p),
            p,
        ))
        .child(setting(s, "mkdir", "New folder", "", el(), p))
        .child(setting(
            s,
            "capture",
            "Quick capture",
            "Append a thought to Inbox.md from anywhere",
            hint(&["⇧⌘Space"], "", p),
            p,
        ))
        .child(setting(
            s,
            "keys",
            "Keyboard shortcuts",
            "",
            hint(&["⌘/"], "", p),
            p,
        ))
}
fn keymap(p: Palette) -> El {
    let group = |title: &str, items: &[(&[&str], &str)]| {
        let mut c = col().w_full().gap(2.).child(section(title, p));
        for (keys, what) in items {
            let mut caps = row().gap(4.);
            for k in *keys {
                caps = caps.child(keycap(k, p))
            }
            c = c.child(
                row()
                    .w_full()
                    .h(30.)
                    .px(12.)
                    .items_center()
                    .child(label(*what, 13.5, 460., p.body).grow(1.).min_w(0.))
                    .child(caps),
            )
        }
        c
    };
    let left = col()
        .grow(1.)
        .flex_basis(0.)
        .min_w(0.)
        .child(group(
            "Anywhere",
            &[
                (&["⌘K"], "Find a note"),
                (&["⌘N"], "New note"),
                (&["⇧⌘A"], "All notes"),
                (&["⇧⌘T"], "Themes"),
                (&["⌘,"], "Settings"),
                (&["⌘/"], "This sheet"),
                (&["⇧⌘Space"], "Quick capture"),
            ],
        ))
        .child(group(
            "All notes",
            &[
                (&["j", "k"], "Move"),
                (&["g", "G"], "First, last"),
                (&["↵"], "Open"),
                (&["/"], "Find"),
                (&["n"], "New note"),
                (&["p"], "Pin"),
                (&["tab"], "Next folder"),
            ],
        ));
    let right = col()
        .grow(1.)
        .flex_basis(0.)
        .min_w(0.)
        .child(group(
            "Finder",
            &[
                (&["↑", "↓"], "Move"),
                (&["⌃J", "⌃K"], "Move"),
                (&["↵"], "Open or create"),
                (&["⌘P"], "Pin"),
                (&["⌘\\"], "Preview"),
                (&[">"], "Commands"),
            ],
        ))
        .child(group(
            "Editor",
            &[
                (&["⌘["], "Back to all notes"),
                (&["⌘P"], "Pin"),
                (&["⇧⌘R"], "Reading mode"),
                (&["i", "esc"], "Insert, Normal"),
                (&["v", "V"], "Visual, line"),
                (&["/", ":"], "Search, command"),
            ],
        ));
    row().w_full().gap(14.).child(left).child(right)
}
fn item(title: &str, id: String, right: &str, p: Palette) -> El {
    row()
        .key(id.clone())
        .w_full()
        .h(38.)
        .px(12.)
        .items_center()
        .radius(5.)
        .role("button")
        .hover_fill(p.hover)
        .press_scale(0.99)
        .on_press(move |s: &mut State| s.act(&id))
        .child(label(title, 14., 500., p.ink).min_w(0.).grow(1.))
        .child(label(right, 13., 480., p.accent))
}
fn primary(title: &str, id: &'static str, key: &str, p: Palette) -> El {
    row()
        .key(id)
        .h(36.)
        .px(14.)
        .gap(8.)
        .radius(5.)
        .items_center()
        .role("button")
        .label(title.to_owned())
        .fill(p.accent)
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.act(id))
        .child(label(title, 13.5, 600., p.bg))
        .child(code(key, 11.5, p.bg.alpha(0.75)))
}
fn field(edit: &TextEdit, key: &'static str, p: Palette) -> El {
    text_input(edit, font(16., 420.))
        .autofocus()
        .key(key)
        .w_full()
        .px(12.)
        .radius(5.)
        .fill(p.ink.alpha(0.05))
        .border(1., p.line)
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
}
pub fn overlay(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let kind = if s.error.is_empty() {
        s.panel.as_str()
    } else {
        "error"
    };
    if kind.is_empty() {
        return root;
    }
    if kind == "theme" {
        return finder::themes(s, root, p, w, h);
    }
    let close = if kind == "error" { "dismiss" } else { "close" };
    let (name, width, natural): (&str, f32, f32) = match kind {
        "more" => (
            "Settings",
            600.,
            if s.model.page == "editor" {
                1040.
            } else {
                900.
            },
        ),
        "keys" => ("Keyboard", 680., 610.),
        "folder" => (
            "Folders",
            440.,
            120. + 38. * (s.library.folders.len() as f32 + 2.),
        ),
        "rename" => ("Rename file", 460., 178.),
        "mkdir" => ("New folder", 460., 178.),
        "delete" => ("Move to Trash?", 460., 182.),
        "capture" => ("Quick capture", 520., 290.),
        _ => ("Something went wrong", 480., 200.),
    };
    let width = width.min(w - 32.);
    let height = natural.min(h - 48.);
    let mut content = col().w_full().gap(6.);
    match kind {
        "more" => content = settings(s, p, width - 24.),
        "keys" => content = keymap(p),
        "folder" => {
            for folder in std::iter::once("").chain(s.library.folders.iter().map(String::as_str)) {
                content = content.child(item(
                    if folder.is_empty() {
                        "All folders"
                    } else {
                        folder
                    },
                    format!("filter:{folder}"),
                    if folder == s.model.folder { "✓" } else { "" },
                    p,
                ))
            }
            content = content.child(item("New folder…", "mkdir".into(), "+", p))
        }
        "capture" => {
            content = content
                .gap(12.)
                .child(
                    field(&s.capture, "capture", p)
                        .h(150.)
                        .py(10.)
                        .placeholder("A thought, a link, a todo…", p.soft)
                        .return_inserts_newline(true)
                        .on_edit(|s: &mut State| &mut s.capture)
                        .on_input_key(workspace::keys),
                )
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(code("→ Inbox.md", 12., p.soft))
                        .child(space())
                        .child(primary("Save", "capture-save", "⌘↵", p)),
                )
        }
        "rename" | "mkdir" => {
            content = content
                .gap(12.)
                .child(
                    field(&s.prompt, "prompt", p)
                        .single_line()
                        .h(42.)
                        .placeholder("Name", p.soft)
                        .on_edit(|s: &mut State| &mut s.prompt)
                        .on_submit(|s: &mut State, _| s.act("confirm")),
                )
                .child(
                    row()
                        .w_full()
                        .child(space())
                        .child(primary("Save", "confirm", "↵", p)),
                )
        }
        "delete" => {
            content = content
                .gap(14.)
                .child(label(
                    s.current.as_ref().map_or("", |n| &n.title),
                    15.,
                    480.,
                    p.body,
                ))
                .child(
                    row()
                        .w_full()
                        .child(code("You can restore it from the Trash", 12., p.soft))
                        .child(space())
                        .child(primary("Move to Trash", "confirm", "", p)),
                )
        }
        _ => {
            content = content.child(
                text(s.error.clone())
                    .w_full()
                    .wrap()
                    .font(font(14., 440.))
                    .color(p.body),
            );
            if s.dirty.is_some() || s.error.starts_with("File removed externally") {
                content = content.child(item("Save a copy", "copy".into(), "", p))
            }
        }
    }
    let title = row()
        .w_full()
        .items_center()
        .justify_between()
        .px(if matches!(kind, "more" | "keys") {
            12.
        } else {
            0.
        })
        .child(label(name, 20., 650., p.ink))
        .child(button(keycap("esc", p), close, "Close", p));
    let pad = if matches!(kind, "more" | "keys" | "folder") {
        12.
    } else {
        22.
    };
    let card = float(
        glass(
            col()
                .key(format!("dialog-{kind}"))
                .absolute((w - width) * 0.5, (h - height) * 0.5)
                .size(width, height)
                .padding(pad)
                .pt(18.)
                .gap(10.)
                .radius(10.)
                .modal_tx(true, move |s: &mut State, _| s.act(close))
                .child(title)
                .child(
                    col()
                        .key(format!("sheet-{kind}"))
                        .w_full()
                        .grow(1.)
                        .min_h(0.)
                        .scroll(ScrollSpec::default())
                        .child(content.pb(6.)),
                ),
            p,
            0.84,
        ),
        p,
    );
    root.child(scrim(p, close)).child(card)
}
