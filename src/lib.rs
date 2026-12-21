//! Hush. Shared by the desktop app and Rune's headless renderer.
#![forbid(unsafe_code)]
mod editor;
mod panels;
mod vault;
mod vim;
mod workspace;
use rune::{Key, KeyEvent, TextEdit, Tx, text_input};
use std::{
    sync::{Arc, LazyLock},
    time::SystemTime,
};
use vault::{Library, Settings};

mod icons;
use icons::*;
use rune::{
    AppSpec, Color, Cx, El, Icon, ImageLimits, Pixels, ScrollSpec, Span, col, el, hex, icon, rich,
    row, text, tok,
};
use serde::Deserialize;
use std::cell::OnceCell;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Note {
    id: String,
    title: String,
    folder: String,
    date: String,
    group: String,
    excerpt: String,
    content: Arc<str>,
    #[serde(skip)]
    modified: Option<SystemTime>,
    pinned: bool,
    hits: Vec<[usize; 2]>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Model {
    page: String,
    notes: Vec<Note>,
    folder: String,
    query: String,
    preview: bool,
    light: bool,
    fuji: bool,
    colors: Vec<String>,
    pinned: bool,
}
#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    pop: Color,
    ink: Color,
    body: Color,
    soft: Color,
    accent: Color,
    line: Color,
    hover: Color,
    match_color: Color,
}
impl Model {
    fn palette(&self) -> Palette {
        let c = |i: usize, d, l| {
            self.colors
                .get(i)
                .and_then(|x| hex(x))
                .unwrap_or_else(|| hex(if self.light { l } else { d }).unwrap())
        };
        let ink = c(2, "#f4f3fa", "#1c1c2a");
        Palette {
            bg: c(0, "#10121b", "#faf8f6"),
            pop: c(1, "#191c29", "#ffffff"),
            ink,
            body: c(3, "#d6d7e4", "#36364a"),
            soft: c(4, "#a0a4b9", "#68697e"),
            accent: c(5, "#a9baff", "#535b9e"),
            line: ink.alpha(0.10),
            hover: ink.alpha(0.055),
            match_color: c(6, "#ffbd94", "#b44621"),
        }
    }
}
#[derive(Default)]
pub struct State {
    model: Model,
    selected: Option<usize>,
    action: String,
    settings: Settings,
    library: Library,
    monitor: Option<vault::Monitor>,
    wake: Option<rune::Waker>,
    current: Option<Note>,
    edit: TextEdit,
    search: TextEdit,
    prompt: TextEdit,
    capture: TextEdit,
    panel: String,
    previous: String,
    dirty: Option<f64>,
    error: String,
    vim: vim::Vim,
    reading: bool,
    demo: bool,
    loading: bool,
    last_write: Option<std::time::Instant>,
    images: Vec<(String, Pixels)>,
    handle: Option<rune::AppHandle<State>>,
    art: [OnceCell<Pixels>; 4],
}
impl State {
    fn art(&self, full: bool) -> &Pixels {
        let i = usize::from(self.model.light) + 2 * usize::from(full);
        self.art[i].get_or_init(|| {
            let data: &[u8] = match i {
                0 => include_bytes!(concat!(env!("OUT_DIR"), "/library-dusk")),
                1 => include_bytes!(concat!(env!("OUT_DIR"), "/library-dawn")),
                2 => include_bytes!(concat!(env!("OUT_DIR"), "/fuji-dusk")),
                _ => include_bytes!(concat!(env!("OUT_DIR"), "/fuji-dawn")),
            };
            Pixels::from_rgba(1800, (data.len() / 7200) as u32, data.to_vec())
        })
    }
    fn choose(&mut self, delta: isize) {
        let len = self.model.notes.len();
        if len > 0 {
            self.selected = Some(
                self.selected
                    .map_or(if delta < 0 { len - 1 } else { 0 }, |i| {
                        (i as isize + delta).rem_euclid(len as isize) as usize
                    }),
            )
        }
    }
    fn act(&mut self, name: &str) {
        self.action = if matches!(name, "open" | "pinNote" | "context") {
            let Some(n) = self.selected.and_then(|i| self.model.notes.get(i)) else {
                return;
            };
            format!("{name}:{}", n.id)
        } else {
            name.to_owned()
        };
    }
    pub fn demo() -> Self {
        let mut s = Self {
            demo: true,
            model: serde_json::from_str(include_str!("demo.json")).unwrap(),
            ..Default::default()
        };
        s.library.notes = s.model.notes.clone();
        s.library.folders = vec![
            "Journal".into(),
            "Travel".into(),
            "Reading".into(),
            "Work".into(),
        ];
        s.settings.pins.insert(
            s.settings.root.clone(),
            s.model
                .notes
                .iter()
                .filter(|n| n.pinned)
                .map(|n| n.id.clone())
                .collect(),
        );
        s.selected = Some(0);
        s
    }
}
fn font(size: f32, weight: f32) -> tok::TextStyle {
    tok::TextStyle {
        size,
        weight: if weight < 500. { 400. } else { weight },
        line_height: size * 1.32,
        tracking: if size >= 20. { -0.65 } else { -0.1 },
        ..tok::type_::BODY
    }
}
fn label(v: impl Into<String>, size: f32, weight: f32, c: Color) -> El {
    text(v.into()).font(font(size, weight)).color(c).truncate()
}
fn space() -> El {
    el().grow(1.)
}
fn button(content: El, id: &'static str, title: &'static str, p: Palette) -> El {
    row()
        .key(id)
        .label(title)
        .role("button")
        .focusable(true)
        .center()
        .h(31.)
        .px(8.)
        .radius(6.)
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.act(id))
        .child(content)
}
fn keycap(name: &str, p: Palette) -> El {
    row()
        .center()
        .min_w(20.)
        .px(5.)
        .h(20.)
        .radius(4.)
        .fill(p.hover)
        .border(1., p.line)
        .child(label(name, 12., 450., p.body))
}
fn tool(sym: &'static Icon, id: &'static str, title: &'static str, p: Palette) -> El {
    button(icon(sym, 17.).color(p.body), id, title, p)
}
fn toolbar(s: &State, p: Palette) -> El {
    let mut bar = row()
        .key("toolbar")
        .h(48.)
        .w_full()
        .items_center()
        .pl(83.)
        .pr(14.)
        .gap(4.);
    if s.model.page == "editor" {
        bar = bar.child(button(
            row()
                .gap(4.)
                .items_center()
                .child(icon(&BACK, 16.).color(p.body))
                .child(label("All notes", 14., 460., p.body)),
            "all",
            "All notes",
            p,
        ));
    }
    bar = bar.child(space().window_drag()).child(button(
        row()
            .gap(7.)
            .items_center()
            .child(icon(&SEARCH, 17.).color(p.body))
            .child(label("⌘K", 12., 480., p.soft)),
        "find",
        "Find notes",
        p,
    ));
    if s.model.page == "editor" {
        bar = bar.child(button(
            icon(&PIN, 17.).color(if s.model.pinned { p.accent } else { p.soft }),
            "pin",
            "Toggle pin",
            p,
        ))
    }
    bar.child(tool(&PEN, "new", "New note", p))
        .child(tool(&THEME, "theme", "Themes", p))
        .child(tool(&MORE, "more", "More actions", p))
}
fn note_icon(n: &Note) -> &'static Icon {
    match n.folder.split('/').next().unwrap_or("") {
        "Travel" => &TRAVEL,
        "Work" => &WORK,
        "Reading" => &READING,
        "Journal" => &JOURNAL,
        _ => &NOTE,
    }
}
fn result(s: &State, i: usize, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = Some(i) == s.selected;
    let mut r = row()
        .h(40.)
        .w_full()
        .items_center()
        .px(12.)
        .gap(11.)
        .radius(7.)
        .label(n.title.clone())
        .role("button")
        .on_pointer_move(move |s: &mut State, _| s.selected = Some(i))
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            s.act("open")
        });
    if chosen {
        r = r.fill(p.accent.alpha(0.155)).child(
            el().absolute(0., 11.)
                .size(3., 18.)
                .radius(2.)
                .fill(p.accent),
        )
    }
    let spans = n
        .hits
        .iter()
        .filter(|[a, b]| n.title.get(*a..*b).is_some())
        .map(|[a, b]| Span::new(*a, *b).color(p.match_color))
        .collect();
    r = r
        .child(icon(note_icon(n), 17.).color(if chosen { p.accent } else { p.soft }))
        .child(
            rich(n.title.clone(), spans)
                .font(font(14.5, if chosen { 560. } else { 430. }))
                .color(if chosen { p.ink } else { p.body })
                .truncate()
                .min_w(0.)
                .grow(1.),
        );
    if !s.model.preview {
        r = r.child(label(&n.folder, 12., 440., p.soft).max_w(140.))
    }
    if n.pinned {
        r = r.child(icon(&PIN, 13.).color(if chosen { p.accent } else { p.soft }))
    }
    r
}
fn preview(n: &Note, p: Palette) -> El {
    let crumb = row()
        .w_full()
        .gap(6.)
        .items_center()
        .child(icon(&FOLDER, 15.).color(p.soft))
        .child(
            label(
                if n.folder.is_empty() {
                    "Vault"
                } else {
                    &n.folder
                },
                12.5,
                460.,
                p.soft,
            )
            .grow(1.)
            .min_w(0.),
        )
        .child(label(&n.date, 12., 450., p.soft));
    let mut content = col().w_full().gap(12.).padding(24.).child(crumb).child(
        text(n.title.clone())
            .font(font(25., 660.))
            .color(p.ink)
            .wrap()
            .w_full(),
    );
    for line in n
        .content
        .lines()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .take(100)
    {
        let clean = line.trim_start_matches('#').trim_start();
        if clean == n.title {
            continue;
        }
        let heading = line.starts_with('#');
        let style = if heading {
            font(17., 630.)
        } else {
            tok::TextStyle {
                line_height: 22.,
                ..font(14.5, 420.)
            }
        };
        content = content.child(
            text(clean.to_owned())
                .w_full()
                .wrap()
                .font(style)
                .color(if heading { p.ink } else { p.body }),
        );
    }
    col()
        .key(format!("preview-{}", n.id))
        .grow(1.)
        .min_w(0.)
        .h_full()
        .fill(p.bg.alpha(0.29))
        .child(content)
        .scroll(ScrollSpec::default())
}
fn finder(s: &State, p: Palette, w: f32, h: f32) -> El {
    let m = &s.model;
    let width = (w - 68.).min(870.);
    let y = (h * 0.27).min(188.);
    let height = (h - y - 42.).min(550.);
    let mut top = row()
        .h(60.)
        .w_full()
        .items_center()
        .gap(10.)
        .px(16.)
        .child(icon(&SEARCH, 22.).color(p.accent));
    let field = text_input(&s.search, font(19., 400.))
        .label("Find a note")
        .autofocus()
        .single_line()
        .placeholder("Find a note…", p.soft)
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.25))
        .on_edit(|s: &mut State| &mut s.search)
        .on_input_key(workspace::keys)
        .on_input_change(|s: &mut State, tx| {
            s.model.query = s.search.text.clone();
            s.refresh();
            tx.instant();
            if s.selected.is_some() {
                tx.scroll_into_view("match-0")
            }
        })
        .on_submit(|s: &mut State, _| s.act("open"));
    top = top
        .child(field.key("query").grow(1.).h(28.))
        .child(button(
            icon(&SPLIT, 19.).color(if m.preview { p.accent } else { p.soft }),
            "split",
            "Toggle note preview",
            p,
        ))
        .child(button(keycap("esc", p), "close", "Close finder", p));
    let show = m.preview && !m.notes.is_empty() && !m.query.starts_with('>');
    let mut results = col()
        .w(if show { width * 0.455 } else { width })
        .h_full()
        .px(9.);
    let caption = if m.notes.is_empty() {
        "No matching notes"
    } else if m.query.is_empty() {
        "Recently edited"
    } else {
        "Matches"
    };
    results = results.child(
        row()
            .h(38.)
            .w_full()
            .items_center()
            .px(10.)
            .justify_between()
            .child(label(caption, 12., 480., p.soft))
            .child(label(m.notes.len().to_string(), 12., 450., p.soft)),
    );
    if !m.notes.is_empty() {
        results = results.child(
            col()
                .key("matches")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows(
                            m.notes.len(),
                            40.,
                            |_: &State, i| format!("match-{i}").into(),
                            move |s: &State, i| result(s, i, p),
                        ),
                ),
        );
    }
    let mut panes = row().w_full().grow(1.).min_h(0.).child(results);
    let current = s.selected.and_then(|i| m.notes.get(i));
    if show && let Some(n) = current {
        panes = panes
            .child(el().w(1.).h_full().fill(p.line))
            .child(preview(n, p))
    }
    let mut foot = row()
        .h(48.)
        .w_full()
        .px(14.)
        .gap(5.)
        .items_center()
        .fill(p.hover)
        .child(keycap("↑", p))
        .child(keycap("↓", p))
        .child(label(" Navigate", 12.5, 450., p.soft))
        .child(space());
    if m.query.starts_with('>') {
        if current.is_some() {
            foot = foot.child(button(
                row()
                    .items_center()
                    .gap(7.)
                    .child(label("Run command", 13., 560., p.ink))
                    .child(keycap("↵", p)),
                "open",
                "Run command",
                p,
            ))
        }
    } else if let Some(n) = current {
        foot = foot
            .child(button(
                row()
                    .items_center()
                    .gap(7.)
                    .child(label(
                        if n.pinned { "Unpin" } else { "Pin" },
                        13.,
                        450.,
                        p.body,
                    ))
                    .child(keycap("⌘ P", p)),
                "pinNote",
                "Toggle pin",
                p,
            ))
            .child(button(
                row()
                    .items_center()
                    .gap(7.)
                    .child(label("Open note", 13., 560., p.ink))
                    .child(keycap("↵", p)),
                "open",
                "Open note",
                p,
            ));
    } else {
        foot = foot.child(button(
            label("Create note", 13., 550., p.accent),
            "new",
            "Create note",
            p,
        ))
    }
    let rule = || el().w_full().h(1.).fill(p.line);
    let panel = col()
        .key("finder")
        .absolute((w - width) * 0.5, y)
        .size(width, height)
        .radius(16.)
        .fill(p.pop)
        .shadow(14., 36., hex("#060714").unwrap().alpha(0.27))
        .border(1., p.ink.alpha(0.14))
        .child(top)
        .child(rule())
        .child(panes)
        .child(rule())
        .child(foot);
    let mut root = col().w_full().h_full().fill(p.bg);
    if m.fuji {
        root = root.child(el().window_drag().w_full().h(y * 1.74).pixels(s.art(true)))
    }
    root.child(panel)
}
fn library(s: &State, p: Palette, w: f32) -> El {
    let m = &s.model;
    let pad = ((w - 760.) * 0.5).max(w * 0.095);
    let mut root = col().key("library").w_full().h_full().fill(p.bg);
    if m.fuji {
        root = root.child(el().absolute(0., 0.).w_full().h(166.).pixels(s.art(false)))
    }
    let filters = row()
        .items_center()
        .gap(6.)
        .child(label(
            format!(
                "{} {}  ·",
                m.notes.len(),
                if m.notes.len() == 1 { "note" } else { "notes" }
            ),
            13.,
            430.,
            p.soft,
        ))
        .child(button(
            row()
                .items_center()
                .gap(5.)
                .child(
                    label(
                        if m.folder.is_empty() {
                            "All folders"
                        } else {
                            &m.folder
                        },
                        13.,
                        450.,
                        p.body,
                    )
                    .max_w(240.),
                )
                .child(icon(&DOWN, 14.).color(p.body)),
            "folder",
            "Filter by folder",
            p,
        ));
    root = root.child(toolbar(s, p)).child(
        col()
            .h(118.)
            .pl(pad)
            .pt(21.)
            .gap(2.)
            .child(label("All notes", 36., 650., p.ink))
            .child(filters),
    );
    if s.loading && m.notes.is_empty() {
        return root.child(col().w_full().grow(1.).center().child(label(
            "Opening notes…",
            15.,
            460.,
            p.soft,
        )));
    }
    if m.notes.is_empty() {
        return root.child(
            col()
                .w_full()
                .center()
                .grow(1.)
                .gap(10.)
                .child(label("No notes here yet", 19., 570., p.body))
                .child(button(
                    label("Create a note   ⌘N", 15., 500., p.accent),
                    "create",
                    "Create note",
                    p,
                )),
        );
    }
    root.child(
        col()
            .key("entries")
            .grow(1.)
            .min_h(0.)
            .w_full()
            .px(pad - 12.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        m.notes.len(),
                        72.,
                        |_: &State, i| format!("entry-{i}").into(),
                        move |s: &State, i| {
                            let n = &s.model.notes[i];
                            let mut block = col().w_full();
                            if i == 0 || s.model.notes[i - 1].group != n.group {
                                let mut header = row()
                                    .w_full()
                                    .items_center()
                                    .gap(9.)
                                    .px(12.)
                                    .h(if i == 0 { 33. } else { 46. });
                                if n.pinned {
                                    header = header.child(icon(&PIN, 15.).color(p.accent))
                                }
                                block = block.child(
                                    header
                                        .child(label(&n.group, 14., 590., p.accent))
                                        .child(el().h(1.).grow(1.).fill(p.line)),
                                );
                            }
                            let mut line = row()
                                .w_full()
                                .h(70.)
                                .items_center()
                                .px(12.)
                                .gap(18.)
                                .radius(8.)
                                .hover_fill(p.hover)
                                .role("button")
                                .label(n.title.clone())
                                .on_press(move |s: &mut State| {
                                    s.selected = Some(i);
                                    s.act("open")
                                });
                            if s.selected == Some(i) {
                                line = line.fill(p.accent.alpha(0.12))
                            }
                            block.child(
                                line.child(
                                    col()
                                        .grow(1.)
                                        .min_w(0.)
                                        .gap(5.)
                                        .child(label(&n.title, 17., 580., p.ink).w_full())
                                        .child(label(&n.excerpt, 14., 430., p.soft).w_full()),
                                )
                                .child(label(&n.date, 12.5, 430., p.soft)),
                            )
                        },
                    ),
            ),
    )
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let p = s.model.palette();
    let (w, h) = cx.window_size();
    let root = match s.model.page.as_str() {
        "finder" => finder(s, p, w, h),
        "editor" => editor::view(s, p, w, h),
        _ => library(s, p, w),
    };
    panels::overlay(s, root, p, w, h)
}
pub fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((720., 520.)),
        on_key: Some(workspace::keys),
        setup: Some(workspace::setup),
        poll: Some(workspace::poll),
        scenes: &[
            ("finder", |s| *s = State::demo()),
            ("dawn", |s| {
                *s = State::demo();
                s.model.light = true
            }),
            ("blank", |s| {
                *s = State::demo();
                s.library.notes.clear();
                s.model.page = "all".into();
                s.refresh()
            }),
            ("library", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh()
            }),
            ("editor", |s| {
                *s = State::demo();
                s.demo_editor()
            }),
            ("themes", |s| {
                *s = State::demo();
                s.panel = "theme".into()
            }),
            ("compact", |s| {
                *s = State::demo();
                s.model.preview = false
            }),
            ("empty", |s| {
                *s = State::demo();
                s.model.notes.clear();
                s.selected = None
            }),
        ],
        ..AppSpec::new("Hush", (940., 680.), State::default, view)
    }
}

#[cfg(test)]
mod tests;
