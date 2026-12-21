//! Hush. Shared by the desktop app and Rune's headless renderer.
#![forbid(unsafe_code)]
mod editor;
mod finder;
mod library;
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
    AppSpec, BackdropBlur, Color, Cx, El, Icon, ImageLimits, Pixels, ScrollSpec, Span, Transition,
    col, el, hex, icon, rich, row, text, tok,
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
    light: bool,
    glass: bool,
}
impl Palette {
    /// A third hue between the two accents, used for Visual mode.
    fn violet(&self) -> Color {
        self.accent.mix(self.match_color, 0.5)
    }
    fn shade(&self) -> Color {
        if self.light {
            hex("#1a1830").unwrap()
        } else {
            hex("#04050c").unwrap()
        }
    }
}
impl Model {
    fn palette(&self, glass: bool) -> Palette {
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
            line: ink.alpha(0.09),
            hover: ink.alpha(0.055),
            match_color: c(6, "#ffbd94", "#b44621"),
            light: self.light,
            glass,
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
    /// Theme picker query, highlighted row, and the theme to restore on Escape.
    theme_query: TextEdit,
    theme_pick: usize,
    /// Keyboard cursor in the settings sheet.
    cursor: usize,
    toast: Option<(String, f64)>,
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
    art: [OnceCell<Pixels>; 2],
    /// The theme-tinted banner, keyed by the palette it was drawn from.
    ink: std::cell::RefCell<Option<(String, Pixels)>>,
    /// A new note whose file name follows its first line until it is closed.
    auto: Option<String>,
    /// What the delete dialog removes: a note id, or a folder path when the flag is set.
    target: Option<(bool, String)>,
    /// Message for the note-removed dialog.
    notice: String,
    /// The native appearance last requested, so the desktop blur matches the theme.
    scheme: Option<bool>,
}
const DUSK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fuji-dusk"));
const DAWN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fuji-dawn"));
/// Banner choices: id and name.
const BANNERS: &[(&str, &str)] = &[
    ("auto", "Match theme"),
    ("fuji-dusk", "Fuji Dusk"),
    ("fuji-dawn", "Fuji Dawn"),
    ("ink", "Ink wash"),
    ("none", "None"),
];
fn rgb(h: &str) -> [f32; 3] {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16) as f32, (v >> 8 & 255) as f32, (v & 255) as f32]
}
fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
impl State {
    fn fuji(&self, dawn: bool) -> Pixels {
        let i = usize::from(dawn);
        self.art[i]
            .get_or_init(|| {
                let data = if dawn { DAWN } else { DUSK };
                Pixels::from_rgba(1800, (data.len() / 7200) as u32, data.to_vec())
            })
            .clone()
    }
    /// The dusk scene redrawn as a duotone in the current theme's colours.
    fn ink_wash(&self) -> Pixels {
        let key = self.model.colors.join("");
        if let Some((k, px)) = &*self.ink.borrow()
            && *k == key
        {
            return px.clone();
        }
        let c = |i: usize| rgb(self.model.colors.get(i).map_or("#10121b", String::as_str));
        let stops = [
            c(0),
            blend(c(0), c(5), 0.5),
            blend(c(5), c(6), 0.55),
            blend(c(6), c(2), 0.5),
        ];
        let mut out = DUSK.to_vec();
        for px in out.as_chunks_mut::<4>().0 {
            let l = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32) / 255.;
            // Stretch the art's dark range so the sky carries the accent.
            let t = ((l - 0.06) / 0.62).clamp(0., 1.) * 3.;
            let i = (t as usize).min(2);
            let v = blend(stops[i], stops[i + 1], t - i as f32);
            px[0] = v[0] as u8;
            px[1] = v[1] as u8;
            px[2] = v[2] as u8;
        }
        let px = Pixels::from_rgba(1800, (DUSK.len() / 7200) as u32, out);
        *self.ink.borrow_mut() = Some((key, px.clone()));
        px
    }
    /// Pixels for a banner id. `auto` follows the theme.
    fn banner(&self, id: &str) -> Option<Pixels> {
        let fuji = self.model.fuji;
        match id {
            "fuji-dusk" => Some(self.fuji(false)),
            "fuji-dawn" => Some(self.fuji(true)),
            "ink" => Some(self.ink_wash()),
            "auto" | "" if fuji => Some(self.fuji(self.model.light)),
            "auto" | "" => Some(self.ink_wash()),
            _ => None,
        }
    }
    /// The open note's banner, `none` unless one was chosen for it.
    fn note_banner(&self) -> &str {
        self.current
            .as_ref()
            .and_then(|n| {
                self.settings.banners.get(
                    &self
                        .settings
                        .root
                        .join(&n.id)
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .map_or("none", String::as_str)
    }
    fn palette(&self) -> Palette {
        self.model.palette(self.settings.glass)
    }
    /// The page drawn under the finder.
    fn base(&self) -> &str {
        match self.model.page.as_str() {
            "finder" if self.previous == "editor" && self.current.is_some() => "editor",
            "finder" => "all",
            page => page,
        }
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
        // Sample notes keep their listed order: newest first.
        let now = SystemTime::now();
        for (i, n) in s.model.notes.iter_mut().enumerate() {
            n.modified = Some(now - std::time::Duration::from_secs(600 * i as u64))
        }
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
        // Lets the headless CLI render any scene in another palette.
        if let Ok(theme) = std::env::var("HUSH_SCENE_THEME") {
            s.settings.theme = theme;
            s.apply_theme()
        }
        s
    }
}
fn font(size: f32, weight: f32) -> tok::TextStyle {
    tok::TextStyle {
        size,
        weight: if weight < 500. { 400. } else { weight },
        line_height: size * 1.32,
        tracking: if size >= 28. {
            -0.9
        } else if size >= 20. {
            -0.55
        } else {
            -0.1
        },
        ..tok::type_::BODY
    }
}
fn mono(size: f32, weight: f32) -> tok::TextStyle {
    tok::TextStyle {
        tracking: 0.,
        ..font(size, weight).mono()
    }
}
fn label(v: impl Into<String>, size: f32, weight: f32, c: Color) -> El {
    text(v.into()).font(font(size, weight)).color(c).truncate()
}
fn code(v: impl Into<String>, size: f32, c: Color) -> El {
    text(v.into()).font(mono(size, 500.)).color(c).truncate()
}
/// Small uppercase section label.
fn eyebrow(v: &str, p: Palette) -> El {
    text(v.to_uppercase())
        .font(tok::TextStyle {
            tracking: 0.9,
            ..mono(10.5, 600.)
        })
        .color(p.soft)
}
fn space() -> El {
    el().grow(1.)
}
/// Frosted glass when the setting is on, a solid surface when it's off.
fn glass(e: El, p: Palette, tint: f32) -> El {
    if p.glass {
        e.backdrop_blur(BackdropBlur::new(26.).saturate(1.7))
            .fill(p.pop.alpha(tint))
            .border(1., p.ink.alpha(if p.light { 0.10 } else { 0.12 }))
    } else {
        e.fill(p.pop).border(1., p.line)
    }
}
/// The dimmed, blurred layer behind floating panels.
fn scrim(p: Palette, close: &'static str) -> El {
    let e = el()
        .key("scrim")
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .on_press(move |s: &mut State| s.act(close))
        .transition(Transition::opacity())
        .enter_in_instant();
    if p.glass {
        e.backdrop_blur(BackdropBlur::new(14.).saturate(1.2))
            .fill(p.bg.alpha(if p.light { 0.38 } else { 0.42 }))
    } else {
        e.fill(p.shade().alpha(if p.light { 0.5 } else { 0.8 }))
    }
}
/// The window background: theme colour over the desktop blur, or solid with glass off.
fn backdrop(e: El, p: Palette) -> El {
    // Headless renders have no desktop behind them, only the material's flat fallback.
    if p.glass && !rune::is_headless() {
        // The native view replaces its own element's fill, so the tint is a layer above it.
        let layer = |key| el().key(key).absolute(0., 0.).w_full().h_full();
        e.child(layer("glass").system_material(rune::SystemMaterial::Popover))
            .child(layer("tint").fill(p.bg.alpha(if p.light { 0.88 } else { 0.84 })))
    } else {
        e.fill(p.bg)
    }
}
fn lift(e: El, p: Palette) -> El {
    e.shadow(18., 48., p.shade().alpha(if p.light { 0.14 } else { 0.42 }))
}
fn float(e: El, p: Palette) -> El {
    appear(lift(e, p))
}
/// A quick scale-and-fade entrance, played even when the commit is instant.
fn appear(e: El) -> El {
    e.transition(Transition::scale(0.975).combined(Transition::opacity()))
        .enter_in_instant()
}
fn button(content: El, id: &'static str, title: &'static str, p: Palette) -> El {
    row()
        .key(id)
        .label(title)
        .help(title)
        .role("button")
        .focusable(true)
        .center()
        .h(30.)
        .px(8.)
        .radius(5.)
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .press_scale(0.96)
        .on_press(move |s: &mut State| s.act(id))
        .child(content)
}
fn keycap(name: &str, p: Palette) -> El {
    row()
        .center()
        .min_w(20.)
        .px(5.)
        .h(20.)
        .radius(3.)
        .fill(p.ink.alpha(0.07))
        .border(1., p.ink.alpha(0.11))
        .child(code(name, 11., p.body))
}
/// A row of keycaps followed by what they do.
fn hint(keys: &[&str], what: &str, p: Palette) -> El {
    let mut r = row().items_center().gap(4.);
    for k in keys {
        r = r.child(keycap(k, p))
    }
    r.child(label(what, 12., 460., p.soft).ml(3.))
}
fn tool(sym: &'static Icon, id: &'static str, title: &'static str, p: Palette) -> El {
    button(icon(sym, 16.).color(p.soft), id, title, p)
}
/// The glass bar along the top of the library and editor.
fn toolbar(s: &State, p: Palette, w: f32) -> El {
    let editor = s.base() == "editor";
    let mut bar = row()
        .key("toolbar")
        .absolute(0., 0.)
        .h(50.)
        .w_full()
        .items_center()
        .pl(84.)
        .pr(12.)
        .gap(2.);
    // The library header never scrolls under the bar, so only the editor frosts it.
    if editor {
        bar = if p.glass {
            bar.backdrop_blur(BackdropBlur::new(22.).saturate(1.6))
                .fill(p.bg.alpha(0.62))
        } else {
            bar.fill(p.bg)
        }
    }
    if editor {
        bar = bar.child(button(
            icon(&BACK, 17.).color(p.body),
            "all",
            "Home  ⇧⌘H",
            p,
        ));
        if let Some(n) = &s.current {
            let file = n.id.rsplit('/').next().unwrap_or(&n.id).to_owned();
            // The crumb gives way first when the window is narrow.
            let mut crumb = row()
                .items_center()
                .gap(6.)
                .ml(4.)
                .min_w(0.)
                .shrink()
                .clip_rounded(0.);
            if w > 620. {
                crumb = crumb.child(icon(&FOLDER, 14.).color(p.soft)).child(
                    code(
                        if n.folder.is_empty() {
                            "Vault".to_owned()
                        } else {
                            n.folder.clone()
                        },
                        12.,
                        p.soft,
                    )
                    .max_w(180.)
                    .shrink(),
                );
                crumb = crumb.child(code("/", 12., p.soft.alpha(0.6)))
            }
            crumb = crumb.child(code(file, 12., p.body).min_w(0.).shrink());
            if s.dirty.is_some() {
                crumb = crumb.child(el().size(6., 6.).radius(3.).fill(p.match_color).ml(2.))
            }
            bar = bar.child(crumb.window_drag())
        }
    }
    bar = bar.child(space().h_full().window_drag());
    if editor {
        bar = bar
            .child(button(
                row()
                    .gap(7.)
                    .items_center()
                    .child(icon(&SEARCH, 15.).color(p.body))
                    .child(keycap("⌘K", p)),
                "find",
                "Find a note  ⌘K",
                p,
            ))
            .child(button(
                icon(&PIN, 16.).color(if s.model.pinned { p.accent } else { p.soft }),
                "pin",
                "Pin note  ⌘P",
                p,
            ))
            .child(tool(&IMAGE, "note-banner", "Note banner  ⇧⌘B", p))
            .child(tool(&PEN, "new", "New note  ⌘N", p))
    }
    bar.child(tool(&THEME, "theme", "Themes  ⇧⌘T", p))
        .child(tool(&MORE, "more", "Settings  ⌘,", p))
}
/// Short-lived confirmation pill.
fn toast(s: &State, p: Palette, w: f32, h: f32, lift: f32) -> Option<El> {
    let (msg, _) = s.toast.as_ref()?;
    let width = (msg.chars().count() as f32 * 7.4 + 64.).min(w - 40.);
    Some(float(
        glass(
            row()
                .key("toast")
                .absolute((w - width) * 0.5, h - lift - 44.)
                .size(width, 36.)
                .radius(6.)
                .px(14.)
                .gap(8.)
                .items_center()
                .child(icon(&CHECK, 15.).color(p.accent))
                .child(label(msg.clone(), 13., 500., p.ink).min_w(0.)),
            p,
            0.82,
        ),
        p,
    ))
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let p = s.palette();
    let (w, h) = cx.window_size();
    let mut root = match s.base() {
        "editor" => editor::view(s, p, w, h),
        _ => library::view(s, p, w, h),
    };
    if s.model.page == "finder" {
        root = finder::notes(s, root, p, w, h)
    }
    let root = panels::overlay(s, root, p, w, h);
    let lift = if s.base() == "editor" { 30. } else { 24. };
    match toast(s, p, w, h, lift) {
        Some(t) => root.child(t),
        None => root,
    }
}
pub fn spec() -> AppSpec<State> {
    AppSpec {
        // Portrait at its smallest, like a page.
        min_size: Some((460., 620.)),
        on_key: Some(workspace::keys),
        setup: Some(workspace::setup),
        poll: Some(workspace::poll),
        scenes: &[
            ("finder", |s| {
                *s = State::demo();
                s.model.page = "finder".into();
                s.previous = "all".into();
            }),
            ("search", |s| {
                *s = State::demo();
                s.model.page = "finder".into();
                s.previous = "all".into();
                s.search = TextEdit::new("kyo");
                s.search.set_caret(3);
                s.model.query = "kyo".into();
                s.refresh()
            }),
            ("dawn", |s| {
                *s = State::demo();
                s.settings.theme = "fuji-dawn".into();
                s.apply_theme();
                s.model.page = "finder".into();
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
            ("library-dawn", |s| {
                *s = State::demo();
                s.settings.theme = "fuji-dawn".into();
                s.apply_theme();
                s.model.page = "all".into();
                s.refresh()
            }),
            ("editor", |s| {
                *s = State::demo();
                s.demo_editor()
            }),
            ("insert", |s| {
                *s = State::demo();
                s.demo_editor();
                s.vim.reset(false)
            }),
            ("themes", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.open_themes()
            }),
            ("settings", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.panel = "more".into()
            }),
            ("keys", |s| {
                *s = State::demo();
                s.demo_editor();
                s.panel = "keys".into()
            }),
            ("compact", |s| {
                *s = State::demo();
                s.model.page = "finder".into();
                s.model.preview = false
            }),
            ("empty", |s| {
                *s = State::demo();
                s.model.page = "finder".into();
                s.model.query = "zzz".into();
                s.model.notes.clear();
                s.selected = None
            }),
            ("solid", |s| {
                *s = State::demo();
                s.settings.glass = false;
                s.model.page = "finder".into();
            }),
            ("folders", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.panel = "folder".into();
                s.cursor = 2
            }),
            ("trash", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.target = Some((false, s.model.notes[0].id.clone()));
                s.panel = "delete".into()
            }),
            ("gone", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.edit = TextEdit::new("unsaved words");
                s.notice = "“Kyoto after dark” was deleted or moved outside Hush.".into();
                s.panel = "gone".into()
            }),
            ("banner-note", |s| {
                *s = State::demo();
                s.demo_editor();
                let key = s.settings.root.join(&s.current.as_ref().unwrap().id);
                s.settings
                    .banners
                    .insert(key.to_string_lossy().into_owned(), "fuji-dusk".into());
                s.vim.reset(false)
            }),
            ("long", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(
                    "[]()A1: https://youtube.com/playlist?list=PLMGkVF6m5JL8&si=la5q1zOqB5t4uPqE\nA2: https://youtube.com/playlist?list=PLlkyGnKCT4uU&si=8sfqJQvCTNlqJwZo\n\n> [!Note]\n> some\n\n- [ ] Stack using Queue\n- [c] Queue using Stack (two stacks required, one input and one output)\n1. [ ] Start docker\n- [ ] \n\n``` this is a code block```\n",
                );
                s.edit.set_caret(s.edit.text.len() - 3);
            }),
            ("solid-editor", |s| {
                *s = State::demo();
                s.settings.glass = false;
                s.demo_editor()
            }),
        ],
        ..AppSpec::new("Hush", (940., 680.), State::default, view)
    }
}

#[cfg(test)]
mod tests;
