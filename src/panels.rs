use super::*;
#[derive(Deserialize)]
struct Theme {
    name: String,
    id: String,
    light: bool,
    colors: Vec<String>,
}
static THEMES: LazyLock<Vec<Theme>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../web/themes.json")).unwrap());
impl State {
    pub fn apply_theme(&mut self) {
        let t = THEMES
            .iter()
            .find(|t| t.id == self.settings.theme)
            .unwrap_or(&THEMES[0]);
        self.model.fuji = t.id.starts_with("fuji-");
        self.model.light = t.light;
        self.model.colors = t.colors.clone()
    }
}
fn item(title: &str, id: String, right: &str, p: Palette) -> El {
    row()
        .key(id.clone())
        .w_full()
        .h(38.)
        .px(10.)
        .items_center()
        .radius(7.)
        .hover_fill(p.hover)
        .on_press(move |s: &mut State| s.act(&id))
        .child(label(title, 14., 480., p.ink).min_w(0.).grow(1.))
        .child(label(right, 13., 450., p.accent))
}
fn themes(s: &State, p: Palette) -> El {
    let mut grid = col().gap(6.).w_full();
    for pair in THEMES.chunks(2) {
        let mut line = row().w_full().gap(7.);
        for t in pair {
            let id = format!("pick:{}", t.id);
            let mut b = row()
                .key(id.clone())
                .h(39.)
                .w(238.)
                .items_center()
                .gap(5.)
                .px(11.)
                .radius(7.)
                .hover_fill(p.hover)
                .on_press(move |s: &mut State| s.act(&id));
            if s.settings.theme == t.id {
                b = b
                    .fill(p.accent.alpha(0.14))
                    .border(1., p.accent.alpha(0.42))
            }
            for i in [0, 5, 6] {
                b = b.child(
                    el().size(12., 12.)
                        .radius(6.)
                        .border(0.6, p.line)
                        .fill(hex(&t.colors[i]).unwrap()),
                )
            }
            line = line.child(b.child(label(&t.name, 13.5, 530., p.ink).ml(6.)))
        }
        grid = grid.child(line)
    }
    grid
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
    let close = if kind == "error" { "dismiss" } else { "close" };
    let (name, height): (&str, f32) = match kind {
        "theme" => ("Themes", 552.),
        "more" => ("Hush", 554.),
        "folder" => ("Folders", 400.),
        "rename" => ("Rename file", 212.),
        "mkdir" => ("New folder", 212.),
        "delete" => ("Move note to Trash?", 195.),
        "capture" => ("Quick capture", 310.),
        _ => ("Hush", 232.),
    };
    let height = height.min(h - 50.);
    let width = 528.;
    let mut content = col().w_full().gap(3.);
    match kind {
        "theme" => content = themes(s, p),
        "more" => {
            let on = |v: bool| if v { "On" } else { "Off" };
            if s.model.page == "editor" {
                for (id, name, key) in [
                    ("reading", "Reading mode", "⇧⌘R"),
                    ("rename", "Rename file", ""),
                    ("delete", "Move to Trash…", ""),
                ] {
                    content = content.child(item(name, id.into(), key, p))
                }
            }
            for (id, name, key) in [
                ("theme", "Themes", "⇧⌘T"),
                ("vim", "Vim mode", on(s.settings.vim)),
                ("sync", "Neovim mappings", on(s.settings.sync)),
                ("counts", "Word count", on(s.settings.counts)),
                ("capture", "Quick capture", "⇧⌘Space"),
                ("mkdir", "New folder", ""),
                ("vault", "Open vault…", "⇧⌘O"),
            ] {
                content = content.child(item(name, id.into(), key, p))
            }
            content = content
                .child(
                    row()
                        .w_full()
                        .h(38.)
                        .items_center()
                        .px(10.)
                        .child(label("Text size", 14., 480., p.ink))
                        .child(space())
                        .child(button(
                            label("−", 18., 500., p.accent),
                            "smaller",
                            "Decrease size",
                            p,
                        ))
                        .child(label(format!("{} pt", s.settings.size), 13., 470., p.body))
                        .child(button(
                            label("+", 18., 500., p.accent),
                            "larger",
                            "Increase size",
                            p,
                        )),
                )
                .child(
                    label(s.settings.root.display().to_string(), 12., 410., p.soft)
                        .px(10.)
                        .w_full(),
                );
        }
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
                .child(
                    text_input(&s.capture, font(16., 400.))
                        .autofocus()
                        .key("capture")
                        .h(139.)
                        .w_full()
                        .padding(12.)
                        .radius(8.)
                        .fill(p.bg)
                        .color(p.ink)
                        .placeholder("Write a thought…", p.soft)
                        .return_inserts_newline(true)
                        .on_edit(|s: &mut State| &mut s.capture)
                        .on_input_key(keys),
                )
                .child(item("Append to Inbox", "capture-save".into(), "⌘↵", p))
        }
        "rename" | "mkdir" => {
            content = content
                .child(
                    text_input(&s.prompt, font(16., 400.))
                        .autofocus()
                        .single_line()
                        .key("prompt")
                        .h(44.)
                        .w_full()
                        .px(12.)
                        .radius(8.)
                        .fill(p.bg)
                        .color(p.ink)
                        .placeholder("Name", p.soft)
                        .on_edit(|s: &mut State| &mut s.prompt)
                        .on_submit(|s: &mut State, _| s.act("confirm")),
                )
                .child(item("Save", "confirm".into(), "↵", p))
        }
        "delete" => {
            content = content
                .child(label(
                    s.current.as_ref().map_or("", |n| &n.title),
                    15.,
                    450.,
                    p.body,
                ))
                .child(item("Move to Trash", "confirm".into(), "", p))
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
        .child(label(name, 22., 620., p.ink))
        .child(button(keycap("esc", p), close, "Close", p));
    let card = col()
        .key(format!("dialog-{kind}"))
        .absolute((w - width) * 0.5, (h - height) * 0.5)
        .size(width, height)
        .padding(20.)
        .gap(13.)
        .radius(16.)
        .fill(p.pop)
        .shadow(14., 36., hex("#080918").unwrap().alpha(0.28))
        .border(1., p.line)
        .modal_tx(true, move |s: &mut State, _| s.act(close))
        .child(title)
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(content),
        );
    root.child(
        el().absolute(0., 0.)
            .w_full()
            .h_full()
            .fill(hex("#090b18").unwrap().alpha(0.48)),
    )
    .child(card)
}
use workspace::keys;
