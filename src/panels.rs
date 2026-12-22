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
        self.model.light = if self.living() { self.pale() } else { t.light };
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

/// The settings sheet's side headers and the rows under each.
pub fn sections(s: &State) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut out = vec![
        (
            "Appearance",
            vec![
                "theme",
                "themes",
                "font",
                "home-style",
                "banner",
                "own-banner",
                "glass",
                "motion",
                "zoom",
            ],
        ),
        (
            "Writing",
            vec!["size", "auto-hush", "vim", "sync", "counts"],
        ),
        ("Finding", vec!["inside", "split", "sidebar"]),
        ("Capture", vec!["capture", "jot-to", "record"]),
        ("Folder", vec!["vault", "mkdir", "keys"]),
    ];
    if s.living() {
        out[0].1.insert(2, "page")
    }
    if s.model.page == "editor" {
        out.push((
            "This note",
            vec![
                "note-banner",
                "own-note-banner",
                "frame",
                "reading",
                "rename",
                "delete",
            ],
        ))
    }
    out
}
/// Every row the keyboard cursor visits, in order.
pub fn setting_rows(s: &State) -> Vec<&'static str> {
    sections(s).into_iter().flat_map(|x| x.1).collect()
}
/// The section the cursor is in.
pub fn section_at(s: &State) -> usize {
    let mut left = s.cursor;
    for (i, (_, rows)) in sections(s).iter().enumerate() {
        if left < rows.len() {
            return i;
        }
        left -= rows.len()
    }
    0
}
/// The first row of a section.
pub fn section_start(s: &State, i: usize) -> usize {
    sections(s).iter().take(i).map(|x| x.1.len()).sum()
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
        .h(38.)
        .px(12.)
        .gap(12.)
        .radius(6.)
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
    r = r.child(label(title, 13.5, 500., p.ink));
    r.child(label(detail, 13., 400., p.soft).grow(1.).min_w(0.))
        .child(right)
}
pub fn banner_name(id: &str) -> &'static str {
    if id == day::OWN {
        return "Its own light";
    }
    if id.starts_with("file:") {
        return "Your picture";
    }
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
        .child(row().w(104.).center().child(code(value, 12.5, p.body)))
        .child(arrow("›", "1"))
}
/// A size with minus and plus beside it.
fn amount(value: String, [less, more]: [&'static str; 2], p: Palette) -> El {
    row()
        .items_center()
        .gap(2.)
        .mr(-8.)
        .child(button(label("−", 17., 500., p.accent), less, "Smaller", p))
        .child(row().w(42.).center().child(code(value, 12.5, p.body)))
        .child(button(label("+", 17., 500., p.accent), more, "Larger", p))
}
fn section(name: &str, p: Palette) -> El {
    row()
        .w_full()
        .h(30.)
        .px(12.)
        .mt(12.)
        .items_center()
        .child(eyebrow(name, p))
}
/// Every theme as its painting.
fn theme_grid(s: &State, p: Palette, width: f32) -> El {
    const GAP: f32 = 8.;
    let cols = if width > 380. { 8 } else { 6 };
    let tile = ((width - 24. - GAP * (cols as f32 - 1.)) / cols as f32).floor();
    let focused = setting_rows(s).get(s.cursor) == Some(&"themes");
    let mut grid = col()
        .key("themes")
        .w_full()
        .gap(GAP)
        .px(12.)
        .py(8.)
        .radius(6.);
    if focused {
        grid = grid.fill(p.ink.alpha(0.05))
    }
    // The living theme shows its sky as it is now, on a line of its own.
    let (live, rest) = THEMES.split_at(1);
    for chunk in std::iter::once(live).chain(rest.chunks(cols)) {
        let mut line = row().gap(GAP);
        for t in chunk {
            let on = s.settings.theme == t.id;
            let id = format!("pick:{}", t.id);
            let mut b = el()
                .key(id.clone())
                .size(
                    if t.id == day::LIVE { width - 24. } else { tile },
                    if t.id == day::LIVE { 60. } else { 40. },
                )
                .radius(6.)
                .role("button")
                .label(t.name.clone())
                .help(t.name.clone())
                .press_scale(0.95)
                .motion(tok::motion::SNAPPY)
                .on_press(move |s: &mut State| s.act(&id));
            b = if on {
                b.border(2., p.accent)
            } else {
                b.border(1., p.ink.alpha(0.12))
            };
            if t.id == day::LIVE
                && let Some(px) = s.painting(s.hour())
            {
                // The band from the sun at its highest down to the gate.
                let wide = width - 24.;
                let art = el()
                    .absolute(0., -8.)
                    .size(wide, wide * 0.329)
                    .pixels_fit(&px, rune::SurfaceFit::Fill);
                line = line.child(b.clip_rounded(6.).child(art));
                continue;
            }
            line = line.child(match s.thumb(&t.id) {
                Some(px) => b.pixels_fit(&px, rune::SurfaceFit::Fill),
                None => b.fill(hex(&t.colors[0]).unwrap()),
            })
        }
        grid = grid.child(line)
    }
    grid
}
/// The rows of the section on show.
fn settings(s: &State, p: Palette, width: f32) -> El {
    let set = &s.settings;
    let key = |k: &str| chord(k, 12., p.soft);
    let current = THEMES
        .iter()
        .find(|t| t.id == set.theme)
        .map_or("", |t| t.name.as_str());
    let root = match set
        .root
        .strip_prefix(std::env::home_dir().unwrap_or_default())
    {
        Ok(inside) => format!("~/{}", inside.display()),
        _ => set.root.display().to_string(),
    };
    let shortcut = crate::jot::glyphs(&set.shortcut);
    let place = s.jot_place();
    let mut c = col().w_full().gap(2.);
    for id in sections(s).swap_remove(section_at(s)).1 {
        if id == "themes" {
            c = c.child(theme_grid(s, p, width));
            continue;
        }
        let (title, detail, right) = match id {
            "theme" => ("Theme", current, key("⇧⌘T")),
            "page" => (
                "Page",
                "under the sky",
                stepper(
                    match set.page.as_str() {
                        "light" => "Light",
                        "day" => "By the sun",
                        _ => "Dark",
                    },
                    "page",
                    p,
                ),
            ),
            "font" => ("Font", set.font.as_str(), key("⇧⌘F")),
            "banner" => (
                "Banner",
                "on the home page",
                stepper(banner_name(&set.banner), "banner", p),
            ),
            "glass" => ("Glass", "the desktop shows through", switch(set.glass, p)),
            "motion" => ("Animations", "springs and fades", switch(set.motion, p)),
            "zoom" => (
                "Zoom",
                "the whole app",
                amount(
                    format!("{}%", (set.zoom * 100.).round()),
                    ["zoom-out", "zoom-in"],
                    p,
                ),
            ),
            "size" => (
                "Text size",
                "only the note",
                amount(format!("{} pt", set.size), ["smaller", "larger"], p),
            ),
            "auto-hush" => (
                "Hush",
                "fade all but the note while typing",
                switch(set.hush, p),
            ),
            "vim" => ("Vim keys", "modes, motions and macros", switch(set.vim, p)),
            "sync" => (
                "Neovim mappings",
                "jk, cw and cp from your config",
                switch(set.sync, p),
            ),
            "counts" => ("Word count", "in the status line", switch(set.counts, p)),
            "inside" => (
                "Search inside notes",
                "not only their names",
                switch(set.inside, p),
            ),
            "split" => (
                "Preview",
                "beside the finder’s results",
                switch(set.preview, p),
            ),
            "sidebar" => ("Sidebar", "in wider windows", switch(set.sidebar, p)),
            "vault" => ("Notes folder", root.as_str(), key("⇧⌘O")),
            "mkdir" => ("New folder", "", el()),
            "capture" => ("Quick capture", "try it now", key(&shortcut)),
            "jot-to" => ("Saves to", "↵ for any folder", stepper(&place, "jot-to", p)),
            "record" => (
                "Shortcut",
                "works in every app",
                if s.recording {
                    label("Press new keys", 12.5, 500., p.accent)
                } else {
                    chord(&shortcut, 12., p.ink)
                },
            ),
            "home-style" => (
                "Home",
                "",
                stepper(
                    if set.home == "scroll" {
                        "Scroll"
                    } else {
                        "Whole day"
                    },
                    "home-style",
                    p,
                ),
            ),
            "own-banner" => ("Your own picture", "for home, choose and place it", el()),
            "own-note-banner" => ("Your own picture", "for this note", el()),
            "frame" => ("Move the banner", "drag, zoom or make it shorter", el()),
            "keys" => ("Keyboard shortcuts", "", key("⌘/")),
            "note-banner" => (
                "Banner",
                "above this note",
                stepper(banner_name(s.note_banner()), "note-banner", p),
            ),
            "reading" => ("Reading mode", "", key("⇧⌘R")),
            "rename" => ("Rename file", "", el()),
            _ => ("Move to Trash…", "", el()),
        };
        c = c.child(setting(s, id, title, detail, right, p))
    }
    c
}
/// Settings: headers down the side, the chosen section's rows beside them.
fn sheet(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let slim = w < 620.;
    let width = 660f32.min(w - 32.);
    let height = (if slim { 536f32 } else { 474. }).min(h - 48.);
    let side = if slim { 0. } else { 164. };
    let at = section_at(s);
    let mut nav = if slim {
        row().w_full().px(10.).pt(10.).gap(2.)
    } else {
        col().w(side).h_full().px(10.).py(14.).gap(2.).child(
            row()
                .h(34.)
                .px(10.)
                .mb(6.)
                .items_center()
                .child(label("Settings", 15., 600., p.ink)),
        )
    };
    for (i, (name, _)) in sections(s).into_iter().enumerate() {
        let on = i == at;
        let act = format!("section:{i}");
        let mut r = row()
            .key(format!("section-{i}"))
            .role("tab")
            .label(name)
            .h(32.)
            .px(10.)
            .radius(6.)
            .items_center()
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(&act))
            .child(label(
                name,
                if slim { 12.5 } else { 13.5 },
                if on { 540. } else { 440. },
                if on { p.ink } else { p.soft },
            ));
        r = if on {
            r.fill(p.ink.alpha(0.08))
        } else {
            r.hover_fill(p.hover)
        };
        nav = nav.child(if slim { r } else { r.w_full() })
    }
    if !slim {
        nav = nav.child(space()).child(
            row()
                .key("close-settings")
                .role("button")
                .label("Close settings")
                .h(28.)
                .px(10.)
                .gap(8.)
                .items_center()
                .on_press(|s: &mut State| s.act("close"))
                .child(chord("esc", 12., p.body))
                .child(label("close", 12., 440., p.soft)),
        )
    }
    let body = col()
        .key("sheet-more")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .px(10.)
        .py(14.)
        .scroll(ScrollSpec::default())
        .child(settings(s, p, width - side - 22.));
    let mut frame = if slim { col() } else { row() }
        .key("dialog-more")
        // Tab moves between the side headers, not between controls.
        .on_key_preview(|s: &mut State, e, tx| e.key == Key::Tab && workspace::keys(s, e, tx))
        .absolute((w - width) * 0.5, (h - height) * 0.5)
        .size(width, height)
        .radius(12.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .child(nav);
    frame = if slim {
        frame.child(body.w_full())
    } else {
        frame
            .child(el().w(1.).h_full().fill(p.line))
            .child(body.h_full())
    };
    root.child(scrim(p, "close"))
        .child(float(glass(frame, p, 0.88), p))
}
fn keymap(s: &State, p: Palette) -> El {
    let capture = crate::jot::glyphs(&s.settings.shortcut);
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
                (&[&capture], "Quick capture"),
            ],
        ))
        .child(group(
            "Panes",
            &[
                (&["⌘D"], "Split to the right"),
                (&["⇧⌘D"], "Split below"),
                (&["⌃H", "⌃J", "⌃K", "⌃L"], "Move between"),
                (&["⌥⌘←", "⌥⌘→"], "While typing"),
                (&["⌘W"], "Close"),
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
                (&["⌘."], "Hush"),
                (&["i", "esc"], "Insert, Normal"),
                (&["v", "V"], "Visual, line"),
                (&["/", ":"], "Search, command"),
                (&["ZZ", ":q"], "Save and close"),
                (&["gd"], "Open link"),
                (&["⌘B", "⌘I"], "Bold, italic"),
                (&["⌘↵"], "Toggle task"),
                (&["⇧⌘L"], "Headings"),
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
    if kind == "more" {
        return sheet(s, root, p, w, h);
    }
    if kind == "outline" || kind == "links" {
        return crate::lists::panel(s, root, p, w, h);
    }
    if kind == "capture" {
        return crate::jot::panel(s, root, p, w, h);
    }
    if kind == "folder" {
        return folders(s, root, p, w, h);
    }
    let close = if kind == "error" { "dismiss" } else { "close" };
    let (name, width, natural): (&str, f32, f32) = match kind {
        "keys" => ("Keyboard", 720., 860.),
        "gone" => ("Note removed", 440., 156.),
        "rename" => ("Rename file", 460., 178.),
        "mkdir" => ("New folder", 460., 178.),
        "delete" => ("Move to Trash?", 440., 158.),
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
        "keys" => content = keymap(s, p),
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
        .px(if kind == "keys" { 12. } else { 0. })
        .child(label(name, 20., 650., p.ink))
        .child(button(keycap("esc", p), close, "Close", p).mr(-8.));
    let pad = if kind == "keys" { 12. } else { 22. };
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
            .gap(7.)
            .items_center()
            .child(chord(k, 11.5, p.body))
            .child(code(what, 11., p.soft))
    };
    let card = float(
        glass(
            col()
                .key("dialog-folder")
                .absolute((w - width) * 0.5, (h - height) * 0.5)
                .size(width, height)
                .radius(10.)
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
