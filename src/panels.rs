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
        self.model.art = t.id.clone();
        self.model.light = t.light;
        self.model.colors = t.colors.clone()
    }
    /// Recolour the app for the highlighted theme without saving it. Fonts follow in `poll`.
    pub fn preview_pick(&mut self) {
        if self.panel != "theme" {
            return;
        }
        match self.picked() {
            Some(id) => self.show_theme(&id),
            None => self.apply_theme(),
        }
    }
    /// Open the theme or font picker.
    pub fn open_picker(&mut self, kind: &str) {
        self.panel = kind.into();
        self.pick_query = TextEdit::default();
        // What is in use now is listed first, so the cursor starts there.
        self.pick = 0;
    }
    /// The highlighted theme id or font family.
    pub fn picked(&self) -> Option<String> {
        let q = &self.pick_query.text;
        if self.panel == "font" {
            finder::font_matches(q, &self.settings.font)
                .get(self.pick)
                .map(|f| f.name.clone())
        } else {
            finder::theme_matches(q, &self.settings.theme)
                .get(self.pick)
                .map(|&i| THEMES[i].id.clone())
        }
    }
    /// Step through the bundled fonts from settings.
    pub fn cycle_font(&mut self, delta: isize) {
        let list: Vec<_> = finder::FONTS.iter().filter(|f| f.bundled).collect();
        let i = list
            .iter()
            .position(|f| f.name == self.settings.font)
            .unwrap_or(0) as isize;
        self.settings.font = list[(i + delta).rem_euclid(list.len() as isize) as usize]
            .name
            .clone();
        self.persist()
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
        "theme", "themes", "font", "banner", "glass", "motion", "zoom", "size", "vim", "sync",
        "counts", "split", "inside", "sidebar",
    ];
    if s.model.page == "editor" {
        rows.extend(["note-banner", "reading", "rename", "delete"]);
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
fn banner_name(id: &str) -> &'static str {
    crate::BANNERS
        .iter()
        .find(|b| b.0 == id)
        .map_or("Match theme", |b| b.1)
}
/// A value with arrows on each side, changed by h/l or ←/→.
fn stepper(value: &str, id: &'static str, p: Palette) -> El {
    let arrow = |glyph: &'static str, dir: &'static str| {
        let act = format!("{id}:{dir}");
        row()
            .key(format!("{id}-{dir}"))
            .size(22., 22.)
            .center()
            .radius(3.)
            .role("button")
            .hover_fill(p.hover)
            .on_press(move |s: &mut State| s.act(&act))
            .child(label(glyph, 14., 500., p.soft))
    };
    row()
        .items_center()
        .gap(2.)
        .mr(-7.)
        .child(arrow("‹", "-1"))
        .child(row().w(118.).center().child(code(value, 12., p.body)))
        .child(arrow("›", "1"))
}
/// A size with minus and plus beside it.
fn amount(value: String, [less, more]: [&'static str; 2], p: Palette) -> El {
    row()
        .items_center()
        .gap(2.)
        .mr(-8.)
        .child(button(label("−", 17., 500., p.accent), less, "Smaller", p))
        .child(row().w(46.).center().child(code(value, 12., p.body)))
        .child(button(label("+", 17., 500., p.accent), more, "Larger", p))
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
    let cols = 4;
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
            "font",
            "Font",
            &set.font,
            hint(&["⇧⌘F"], "Search", p),
            p,
        ))
        .child(setting(
            s,
            "banner",
            "Banner",
            "Artwork across the top of the home page",
            stepper(banner_name(&set.banner), "banner", p),
            p,
        ))
        .child(setting(
            s,
            "glass",
            "Glass",
            "See the desktop through the window, frosted panels",
            switch(set.glass, p),
            p,
        ))
        .child(setting(
            s,
            "motion",
            "Animations",
            "Springs, fades and glides across the app",
            switch(set.motion, p),
            p,
        ))
        .child(setting(
            s,
            "zoom",
            "Zoom",
            "The whole app: ⌘= and ⌘−, ⌘0 resets",
            amount(
                format!("{}%", (set.zoom * 100.).round()),
                ["zoom-out", "zoom-in"],
                p,
            ),
            p,
        ))
        .child(setting(
            s,
            "size",
            "Note text",
            "Only the note: ⌃= and ⌃−, ⌃0 resets",
            amount(format!("{} pt", set.size), ["smaller", "larger"], p),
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
        ))
        .child(setting(
            s,
            "inside",
            "Search inside notes",
            "Match text as well as names  ⇧⌘K",
            switch(set.inside, p),
            p,
        ))
        .child(setting(
            s,
            "sidebar",
            "Sidebar",
            "Folders and recent notes in wider windows  ⌘\\",
            switch(set.sidebar, p),
            p,
        ));
    if s.model.page == "editor" {
        c = c
            .child(section("This note", p))
            .child(setting(
                s,
                "note-banner",
                "Banner",
                "Artwork above this note  ⇧⌘B",
                stepper(banner_name(s.note_banner()), "note-banner", p),
                p,
            ))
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
                    .h(28.)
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
                (&["⇧⌘K"], "Search inside notes"),
                (&["⇧⌘P"], "Commands"),
                (&["⌘N"], "New note"),
                (&["⇧⌘H"], "Home"),
                (&["⇧⌘O"], "Open folder"),
                (&["⇧⌘T"], "Themes"),
                (&["⇧⌘F"], "Fonts"),
                (&["⌘=", "⌘−"], "Zoom the app"),
                (&["⌃=", "⌃−"], "Note text size"),
                (&["⌘\\"], "Sidebar"),
                (&["⌘,"], "Settings"),
                (&["⌘/"], "This sheet"),
                (&["⇧⌘Space"], "Quick capture"),
            ],
        ))
        .child(group(
            "Tabs",
            &[
                (&["⌃tab"], "Next"),
                (&["⌘1", "⌘9"], "Go to"),
                (&["⌘W"], "Close"),
            ],
        ))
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
        ));
    let right = col()
        .grow(1.)
        .flex_basis(0.)
        .min_w(0.)
        .child(group(
            "Home",
            &[
                (&["j", "k"], "Move"),
                (&["g", "G"], "First, last"),
                (&["↵"], "Open"),
                (&["/"], "Find"),
                (&["n"], "New note"),
                (&["p"], "Pin"),
                (&["d"], "Move to Trash"),
                (&["f"], "Folders"),
                (&["tab"], "Next folder"),
            ],
        ))
        .child(group(
            "Editor",
            &[
                (&["⌘["], "Back to all notes"),
                (&["⌘P"], "Pin"),
                (&["⇧⌘B"], "Note banner"),
                (&["⇧⌘R"], "Reading mode"),
                (&["i", "esc"], "Insert, Normal"),
                (&["v", "V"], "Visual, line"),
                (&["/", ":"], "Search, command"),
                (&["ZZ", ":q"], "Save and close"),
                (&["gd"], "Open link"),
                (&["⌘B", "⌘I"], "Bold, italic"),
                (&["⌘↵"], "Toggle task"),
                (&["tab", "⇧tab"], "Nest list item"),
            ],
        ));
    row().w_full().gap(14.).child(left).child(right)
}
/// Unsaved text that can still go into a file of its own.
pub fn keepable(s: &State) -> bool {
    s.dirty.is_some() || s.error.starts_with("File removed externally")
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
    if kind == "font" {
        return finder::fonts(s, root, p, w, h);
    }
    if kind == "folder" {
        return folders(s, root, p, w, h);
    }
    let close = if kind == "error" { "dismiss" } else { "close" };
    let (name, width, natural): (&str, f32, f32) = match kind {
        "more" => (
            "Settings",
            600.,
            if s.model.page == "editor" {
                1292.
            } else {
                1152.
            },
        ),
        "keys" => ("Keyboard", 720., 860.),
        "gone" => ("Note removed", 440., 156.),
        "rename" => ("Rename file", 460., 178.),
        "mkdir" => ("New folder", 460., 178.),
        "delete" => ("Move to Trash?", 440., 158.),
        "capture" => ("Quick capture", 520., 290.),
        _ => {
            // As tall as the message needs.
            let lines = (s.error.chars().count() as f32 / 48.).ceil().max(1.);
            (
                if keepable(s) {
                    "Not saved yet"
                } else {
                    "That didn’t work"
                },
                460.,
                126. + lines * 19.,
            )
        }
    };
    let width = width.min(w - 32.);
    let height = natural.min(h - 48.);
    let mut content = col().w_full().gap(6.);
    match kind {
        "more" => content = settings(s, p, width - 24.),
        "keys" => content = keymap(p),
        "gone" => {
            content = content
                .gap(14.)
                .child(
                    text(s.notice.clone())
                        .w_full()
                        .wrap()
                        .font(font(14., 440.))
                        .color(p.body),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .items_center()
                        .child(if s.edit.text.trim().is_empty() {
                            el()
                        } else {
                            button(
                                label("Restore as a new note", 13., 520., p.accent),
                                "restore",
                                "Restore",
                                p,
                            )
                        })
                        .child(space())
                        .child(solid("OK", "close", "↵", p)),
                )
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
                        .child(solid("Save", "capture-save", "⌘↵", p)),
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
                        .child(solid("Save", "confirm", "↵", p)),
                )
        }
        "delete" => {
            let (folder, id) = s.target.clone().unwrap_or_default();
            let what = if folder {
                let n = s
                    .library
                    .notes
                    .iter()
                    .filter(|n| std::path::Path::new(&n.id).starts_with(&id))
                    .count();
                format!("{id}/  ·  {n} note{}", if n == 1 { "" } else { "s" })
            } else {
                s.library
                    .notes
                    .iter()
                    .find(|n| n.id == id)
                    .map_or(id.clone(), |n| n.title.clone())
            };
            content = content.gap(14.).child(label(what, 15., 520., p.ink)).child(
                row()
                    .w_full()
                    .items_center()
                    .child(code("Restore it from the Trash", 11.5, p.soft))
                    .child(space())
                    .child(solid("Move to Trash", "confirm", "↵", p)),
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
            let mut foot = row().w_full().pt(8.).gap(10.).justify_end();
            foot = if keepable(s) {
                foot.child(outline("Keep editing", "dismiss", "esc", p))
                    .child(solid("Save a copy", "copy", "↵", p))
            } else {
                foot.child(outline("Open folder…", "vault", "", p))
                    .child(solid("OK", "dismiss", "↵", p))
            };
            content = content.child(foot)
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
        .child(button(keycap("esc", p), close, "Close", p).mr(-8.));
    let pad = if matches!(kind, "more" | "keys") {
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
                .radius(6.)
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

/// The folder picker: small, centred, keyboard first.
fn folders(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let width = 380f32.min(w - 32.);
    let rows = s.library.folders.len() + 1;
    let list_h = (rows as f32 * 30. + 8.).min(h * 0.6);
    let height = list_h + 44. + 34.;
    let mut list = col().w_full().px(6.).py(4.);
    for (i, folder) in std::iter::once("")
        .chain(s.library.folders.iter().map(String::as_str))
        .enumerate()
    {
        let chosen = s.cursor == i;
        let act = format!("filter:{folder}");
        let depth = folder.matches('/').count();
        let name = if folder.is_empty() {
            "All notes"
        } else {
            folder.rsplit('/').next().unwrap_or(folder)
        };
        let mut r = row()
            .key(format!("fd-{i}"))
            .h(30.)
            .w_full()
            .pl(10. + depth as f32 * 14.)
            .pr(10.)
            .gap(8.)
            .radius(3.)
            .items_center()
            .role("button")
            .label(name.to_owned())
            .hover_fill(p.hover)
            .on_press(move |s: &mut State| s.act(&act));
        if chosen {
            r = r.fill(p.accent.alpha(if p.light { 0.12 } else { 0.15 }))
        }
        let current = folder == s.model.folder;
        r = r
            .child(icon(&FOLDER, 13.).color(if chosen { p.accent } else { p.soft }))
            .child(
                label(
                    name,
                    13.,
                    if chosen { 560. } else { 460. },
                    if chosen { p.ink } else { p.body },
                )
                .grow(1.)
                .min_w(0.),
            );
        if current {
            r = r.child(icon(&CHECK, 13.).color(p.accent))
        }
        list = list.child(r)
    }
    let hint = |k: &str, what: &str| {
        row()
            .gap(5.)
            .items_center()
            .child(code(k, 11., p.accent))
            .child(code(what, 11., p.soft))
    };
    let card = float(
        glass(
            col()
                .key("dialog-folder")
                .absolute((w - width) * 0.5, (h - height) * 0.5)
                .size(width, height)
                .radius(6.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(
                    row()
                        .h(44.)
                        .w_full()
                        .px(16.)
                        .items_center()
                        .child(label("Folders", 14., 640., p.ink))
                        .child(space())
                        .child(code(format!("{}", rows - 1), 11., p.soft)),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    col()
                        .key("folder-list")
                        .w_full()
                        .h(list_h)
                        .scroll(ScrollSpec::default())
                        .child(list),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    row()
                        .h(33.)
                        .w_full()
                        .px(14.)
                        .gap(14.)
                        .items_center()
                        .child(hint("↵", "open"))
                        .child(hint("n", "new"))
                        .child(hint("d", "trash"))
                        .child(space())
                        .child(hint("esc", "close")),
                ),
            p,
            0.86,
        ),
        p,
    );
    root.child(scrim(p, "close")).child(card)
}
