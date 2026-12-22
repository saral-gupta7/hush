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
        self.model.light = t.light;
        self.model.colors = t.colors.clone();
        self.model.theme = t.id.clone()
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
        let list = finder::BUNDLED;
        let i = list
            .iter()
            .position(|f| f.0 == self.settings.font)
            .unwrap_or(0) as isize;
        self.settings.font = list[(i + delta).rem_euclid(list.len() as isize) as usize]
            .0
            .into();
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
        ("Themes", vec!["theme", "themes"]),
        (
            "Appearance",
            vec![
                "font", "zoom", "compact", "home-art", "banner", "art", "weather", "motion",
                "glass",
            ],
        ),
        (
            "Writing",
            vec!["size", "tidy", "blink", "soften", "vim", "sync", "counts"],
        ),
        ("Finding", vec!["inside", "split", "sidebar"]),
        ("Capture", vec!["capture", "jot-to", "record"]),
        ("Folder", vec!["vault", "mkdir", "keys"]),
        ("Updates", vec!["update", "updates"]),
    ];
    if s.home_banner().is_some() {
        out[1].1.insert(5, "no-banner")
    }
    if s.model.page == "editor" {
        let mut rows = vec!["reading", "rename", "note-banner"];
        if s.note_banner().is_some() {
            rows.extend(["frame", "no-note-banner"])
        }
        rows.push("delete");
        out.push(("This note", rows))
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
fn section_icon(name: &str) -> &'static Icon {
    match name {
        "Themes" => &THEME,
        "Appearance" => &GEAR,
        "Writing" => &PEN,
        "Finding" => &FIND,
        "Capture" => &TRAY,
        "Folder" => &FOLDER,
        "Updates" => &SAVE,
        _ => &PAGE,
    }
}
/// Every control at the end of a row is this high, and ends on the same line.
const CONTROL: f32 = 22.;
fn switch(on: bool, p: Palette) -> El {
    const WIDE: f32 = 36.;
    const EDGE: f32 = 3.;
    const KNOB: f32 = CONTROL - EDGE * 2.;
    let knob = el()
        .absolute(EDGE, EDGE)
        .size(KNOB, KNOB)
        .radius(KNOB * 0.5)
        .fill(if on {
            hex("#ffffff").unwrap()
        } else {
            p.ink.alpha(0.72)
        })
        .offset(if on { WIDE - KNOB - EDGE * 2. } else { 0. }, 0.)
        .offset_motion(tok::motion::SNAPPY);
    el().size(WIDE, CONTROL)
        .radius(CONTROL * 0.5)
        .fill(if on { p.accent } else { p.ink.alpha(0.13) })
        .motion(tok::motion::SNAPPY)
        .child(knob)
}
/// A value between two buttons, in one quiet strip.
fn dial(value: &str, wide: f32, ends: [(&'static Icon, &str, &str); 2], p: Palette) -> El {
    let end = |(sign, what, act): (&'static Icon, &str, &str)| {
        let to = act.to_owned();
        row()
            .key(act.replace(':', "-"))
            .role("button")
            .label(what.to_owned())
            .size(26., CONTROL)
            .radius(CONTROL * 0.5)
            .center()
            .hover_fill(p.ink.alpha(0.1))
            .press_scale(0.94)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(&to))
            .child(icon(sign, 12.).color(p.body))
    };
    let [less, more] = ends;
    row()
        .h(CONTROL)
        .radius(CONTROL * 0.5)
        .items_center()
        .fill(p.ink.alpha(0.07))
        .child(end(less))
        .child(
            row()
                .w(wide)
                .h(CONTROL)
                .center()
                .child(code(value, 12., p.body)),
        )
        .child(end(more))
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
/// A value with arrows on each side, changed by h/l or ←/→.
fn stepper(value: &str, id: &'static str, p: Palette) -> El {
    let (back, on) = (format!("{id}:-1"), format!("{id}:1"));
    let ends = [(&LESS, "Before", &*back), (&MORE, "Next", &*on)];
    dial(value, 104., ends, p)
}
/// A size with minus and plus beside it.
fn amount(value: String, [less, more]: [&'static str; 2], p: Palette) -> El {
    let ends = [(&MINUS, "Smaller", less), (&PLUS, "Larger", more)];
    dial(&value, 44., ends, p)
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
/// Every theme as its own small meter.
fn theme_grid(s: &State, p: Palette, width: f32) -> El {
    const GAP: f32 = 8.;
    let cols = if width > 420. { 3 } else { 2 };
    let wide = ((width - 24. - GAP * (cols as f32 - 1.)) / cols as f32).floor();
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
    for (title, stories) in [("Classic", false), ("From stories", true)] {
        let list: Vec<_> = THEMES
            .iter()
            .filter(|t| t.of.is_empty() != stories)
            .collect();
        grid = grid.child(
            row()
                .h(22.)
                .mt(if stories { 10. } else { 0. })
                .items_center()
                .child(eyebrow(title, p)),
        );
        for chunk in list.chunks(cols) {
            let mut line = row().gap(GAP);
            for t in chunk {
                let id = format!("pick:{}", t.id);
                line = line.child(
                    swatch(t, s.settings.theme == t.id, (wide, 40.), p)
                        .key(id.clone())
                        .on_press(move |s: &mut State| s.act(&id)),
                )
            }
            grid = grid.child(line)
        }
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
    let (state, step) = s.update_words();
    let mut c = col().w_full().gap(2.);
    for id in sections(s).swap_remove(section_at(s)).1 {
        if id == "themes" {
            c = c.child(theme_grid(s, p, width));
            continue;
        }
        let (title, detail, right) = match id {
            "theme" => ("Theme", current, key("⇧⌘T")),
            "font" => ("Font", set.font.as_str(), key("⇧⌘F")),
            "banner" => (
                "Your picture on home",
                if s.home_banner().is_some() {
                    "choose another"
                } else {
                    "none"
                },
                el(),
            ),
            "no-banner" => ("Remove your picture", "back to the theme’s", el()),
            "home-art" => (
                "Picture on home",
                "the theme’s, or your own",
                switch(set.banner != worlds::NONE, p),
            ),
            "art" => (
                "Art behind notes",
                "the same picture, faint",
                switch(set.art, p),
            ),
            "weather" => (
                "Weather",
                "rain, snow and petals on home",
                switch(set.weather, p),
            ),
            "tidy" => (
                "Format on save",
                "lists, tables and spacing",
                switch(set.tidy, p),
            ),
            "blink" => ("Blinking cursor", "in every mode", switch(set.blink, p)),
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
            "compact" => (
                "Compact page",
                "home and the sidebar, smaller and closer",
                switch(set.compact, p),
            ),
            "soften" => (
                "Soft paragraphs",
                "⌘. dims the ones you aren’t in",
                switch(set.soften, p),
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
            "sidebar" => ("Sidebar", "⌘\\  or  ⌃⌘S", switch(set.sidebar, p)),
            "update" => (step, state.as_str(), key("⇧⌘U")),
            "updates" => (
                "Look for new versions",
                "you’re told once about each",
                switch(set.updates, p),
            ),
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
            "frame" => ("Move the picture", "drag, zoom or make it shorter", el()),
            "keys" => ("Keyboard shortcuts", "", key("⌘/")),
            "note-banner" => (
                "Your picture on this note",
                if s.note_banner().is_some() {
                    "choose another"
                } else {
                    "none"
                },
                key("⇧⌘B"),
            ),
            "no-note-banner" => ("Remove the picture", "from this note", el()),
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
            .on_press(move |s: &mut State| s.act(&act));
        if !slim {
            r = r.gap(10.).child(icon(section_icon(name), 15.).color(if on {
                p.accent
            } else {
                p.soft
            }))
        }
        r = r.child(label(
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
                (&["⌘0"], "Open anything"),
                (&["⌘O"], "Open in this tab"),
                (&["⇧⌘K"], "Search inside notes"),
                (&["⇧⌘P"], "Commands"),
                (&["⌘N"], "New note"),
                (&["⇧⌘H"], "Home"),
                (&["⇧⌘O"], "Open folder"),
                (&["⇧⌘T"], "Themes"),
                (&["⇧⌘F"], "Fonts"),
                (&["⌘=", "⌘−", "⇧⌘0"], "Zoom in, out, not at all"),
                (&["⌃=", "⌃−"], "Note text size"),
                (&["⌘\\", "⌃⌘S"], "Sidebar"),
                (&["⌘,"], "Settings"),
                (&["⇧⌘U"], "Update Hush"),
                (&["⌘/"], "This sheet"),
                (&[&capture], "Quick capture"),
            ],
        ))
        .child(group(
            "Panes",
            &[
                (&["⌘D"], "Open on the right"),
                (&["⇧⌘D"], "Open below"),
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
                (&["jk"], "Normal mode"),
                (&["i"], "Type again"),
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
                (&["←", "→"], "Day by day"),
                (&["↵"], "Open"),
                (&["/"], "Find"),
                (&["n"], "New note"),
                (&["p"], "Pin"),
                (&["d"], "Move to Trash"),
                (&["v"], "Pick several"),
                (&["space"], "Pick, then d"),
                (&["c"], "Compact page"),
                (&["r"], "Rename"),
                (&["f"], "Folders"),
                (&["1", "9"], "Go to a folder"),
                (&["esc"], "Up a folder"),
                (&["tab"], "Next folder"),
                (&["s"], "Sidebar"),
            ],
        ))
        .child(group(
            "Editor",
            &[
                (&["⌘["], "Back to all notes"),
                (&["⌘P"], "Pin"),
                (&["⇧⌘B"], "Note picture"),
                (&["⇧⌘R"], "Reading mode"),
                (&["⌘."], "Only the page"),
                (&["i", "esc"], "Insert, Normal"),
                (&["v", "V"], "Visual, line"),
                (&["/", ":"], "Search, command"),
                (&["ZZ", ":q"], "Save and close"),
                (&["gd"], "Open link"),
                (&["⌘B", "⌘I"], "Bold, italic"),
                (&["⌘L"], "Checkbox"),
                (&["⌘↵"], "Tick it"),
                (&["space t", "space x"], "The same in Normal"),
                (&["⇧⌘L"], "Headings"),
                (&["tab", "⇧tab"], "Nest list item"),
                (&["⇧⌘C"], "Copy code block"),
                (&["⇧⌘I"], "Format the note"),
            ],
        ))
        .child(group(
            "On a picture",
            &[
                (&["space", "⌘Y"], "Enlarge"),
                (&["+", "−", "="], "Size"),
                (&["c"], "Crop"),
                (&["r", "f"], "Rotate, flip"),
                (&["m"], "Mark up"),
                (&["y", "⌘C"], "Copy as shown"),
                (&["J", "K"], "Join a row, leave it"),
                (&["h", "j", "k", "l"], "Along a row"),
                (&["<", ">"], "Left, centre, right"),
            ],
        ));
    row().w_full().gap(14.).child(left).child(right)
}
/// Unsaved text that can still go into a file of its own.
pub fn keepable(s: &State) -> bool {
    s.dirty.is_some() || s.error.starts_with("File removed externally")
}
/// A line to type in. The words sit in the middle of it, whatever its height.
fn field(edit: &TextEdit, key: &'static str, blink: bool, p: Palette) -> El {
    const SIZE: f32 = 13.5;
    row()
        .w_full()
        .h(34.)
        .px(10.)
        .radius(6.)
        .items_center()
        .fill(p.ink.alpha(0.05))
        .border(1., p.ink.alpha(0.12))
        .child(
            text_input(edit, font(SIZE, 440.))
                .autofocus()
                .key(key)
                .single_line()
                .grow(1.)
                .min_w(0.)
                .h(SIZE * 1.32)
                .placeholder("Name", p.soft)
                .color(p.ink)
                .caret(p.accent, p.accent.alpha(0.28))
                .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
                .caret_blink(blink)
                .on_edit(|s: &mut State| &mut s.prompt)
                .on_submit(|s: &mut State, _| s.act("confirm")),
        )
}
/// The small dialogs: a sign and a title, a line or two, and the buttons. Each is as tall as what is
/// in it.
fn slip(s: &State, kind: &str, p: Palette, w: f32, h: f32) -> El {
    const WIDE: f32 = 364.;
    let say = |words: String| {
        text(words)
            .w_full()
            .wrap()
            .font(font(13., 420.).lh(19.))
            .color(p.soft)
    };
    let small = |name: &str, id: &'static str, key: &str, main: bool| {
        let b = if main {
            solid(name, id, key, p)
        } else {
            quieter(name, id, key, p)
        };
        b.h(28.).px(10.).gap(7.)
    };
    let named = |sign: &'static Icon, name: String| {
        row()
            .w_full()
            .h(24.)
            .gap(9.)
            .items_center()
            .child(icon(sign, 14.).color(p.soft))
            .child(label(name, 13., 480., p.ink).grow(1.).min_w(0.))
    };
    let mut foot = row().w_full().gap(4.).items_center().child(space());
    let mut body = col().w_full();
    let (sign, title): (&'static Icon, String) = match kind {
        "rename" | "mkdir" => {
            body = body.child(field(&s.prompt, "prompt", s.settings.blink, p));
            let new = kind == "mkdir";
            foot = foot
                .child(small("Cancel", "close", "esc", false))
                .child(small(
                    if new { "Create" } else { "Rename" },
                    "confirm",
                    "↵",
                    true,
                ));
            if new {
                (&FOLDER, "New folder".into())
            } else {
                (&PEN, "Rename".into())
            }
        }
        "delete" => {
            const LISTED: usize = 4;
            let doomed = s.doomed();
            let folder = matches!(&s.target, Some((true, _)));
            for (sign, name) in doomed.iter().take(LISTED) {
                body = body.child(named(sign, name.clone()))
            }
            if doomed.len() > LISTED {
                let more = format!("and {} more", doomed.len() - LISTED);
                body = body.child(
                    row()
                        .h(24.)
                        .pl(23.)
                        .items_center()
                        .child(label(more, 13., 420., p.soft)),
                )
            }
            foot = foot
                .child(small("Cancel", "close", "esc", false))
                .child(small("Move to Trash", "confirm", "↵", true));
            let title = match doomed.len() {
                _ if folder => "Move this folder to the Trash?".into(),
                0 | 1 => "Move to the Trash?".into(),
                n => format!("Move {n} notes to the Trash?"),
            };
            (&TRASH, title)
        }
        "gone" => {
            body = body.child(say(s.notice.clone()));
            if !s.edit.text.trim().is_empty() {
                foot = foot.child(small("Restore as a new note", "restore", "", false))
            }
            foot = foot.child(small("OK", "close", "↵", true));
            (&PAGE, "Note removed".into())
        }
        _ => {
            body = body.child(say(s.error.clone()));
            if keepable(s) {
                foot = foot
                    .child(small("Keep editing", "dismiss", "esc", false))
                    .child(small("Save a copy", "copy", "↵", true));
                (&WARN, "Not saved yet".into())
            } else {
                foot = foot
                    .child(small("Open folder…", "vault", "", false))
                    .child(small("OK", "dismiss", "↵", true));
                (&WARN, "That didn’t work".into())
            }
        }
    };
    let close = if kind == "error" { "dismiss" } else { "close" };
    let card = float(
        glass(
            col()
                .key(format!("dialog-{kind}"))
                .w(WIDE.min(w - 32.))
                .padding(14.)
                .gap(12.)
                .radius(10.)
                .modal_tx(true, move |s: &mut State, _| s.act(close))
                .child(
                    row()
                        .w_full()
                        .h(20.)
                        .gap(9.)
                        .items_center()
                        .child(icon(sign, 15.).color(p.accent))
                        .child(label(title, 13.5, 580., p.ink).min_w(0.)),
                )
                .child(body)
                .child(foot),
            p,
            0.9,
        ),
        p,
    );
    // A little over the middle, where the eye already is.
    col()
        .absolute(0., 0.)
        .size(w, h)
        .items_center()
        .justify_center()
        .pb(h * 0.08)
        .child(card)
}
/// A button of a small dialog that isn't the main one.
fn quieter(title: &str, id: &'static str, key: &str, p: Palette) -> El {
    let b = press(title, id)
        .hover_fill(p.hover)
        .child(label(title, 13., 460., p.body));
    if key.is_empty() {
        b
    } else {
        b.child(chord(key, 11.5, p.soft))
    }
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
    if kind != "keys" {
        let close = if kind == "error" { "dismiss" } else { "close" };
        return root.child(scrim(p, close)).child(slip(s, kind, p, w, h));
    }
    let width = 720f32.min(w - 32.);
    let height = 860f32.min(h - 48.);
    let title = row()
        .w_full()
        .items_center()
        .justify_between()
        .px(12.)
        .child(
            row()
                .gap(10.)
                .items_center()
                .child(icon(&BOARD, 17.).color(p.accent))
                .child(label("Keyboard", 15., 600., p.ink)),
        )
        .child(button(keycap("esc", p), "close", "Close", p).mr(-8.));
    let card = float(
        glass(
            col()
                .key("dialog-keys")
                .absolute((w - width) * 0.5, (h - height) * 0.5)
                .size(width, height)
                .padding(12.)
                .pt(14.)
                .gap(8.)
                .radius(10.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(title)
                .child(
                    col()
                        .key("sheet-keys")
                        .w_full()
                        .grow(1.)
                        .min_h(0.)
                        .scroll(ScrollSpec::default())
                        .child(keymap(s, p).pb(6.)),
                ),
            p,
            0.84,
        ),
        p,
    );
    root.child(scrim(p, "close")).child(card)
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
    let card = lift(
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
    root.child(still(p, "close")).child(card)
}
