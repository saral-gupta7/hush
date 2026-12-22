//! Hush. Shared by the desktop app and Rune's headless renderer.
#![forbid(unsafe_code)]
mod day;
mod editor;
mod finder;
mod library;
mod panels;
mod sidebar;
mod vault;
mod vim;
mod welcome;
mod workspace;
use rune::{Key, KeyEvent, TextEdit, Tx, text_input};
use std::{
    sync::{Arc, LazyLock},
    time::SystemTime,
};
pub use vault::PREVIEW;
use vault::{Library, Settings};

mod icons;
use icons::*;
use rune::{
    AppSpec, BackdropBlur, Color, Cx, El, Icon, ImageLimits, Pixels, ScrollSpec, Span, Transition,
    col, el, hex, icon, rich, row, text, tok,
};
use serde::Deserialize;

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
    #[serde(skip)]
    born: Option<SystemTime>,
    /// The hour the note was written, and how to say it.
    hour: f32,
    written: String,
    pinned: bool,
    /// Where the query matched the title.
    hits: Vec<[usize; 2]>,
    /// A line of the note that holds the query, and where.
    line: String,
    marks: Vec<[usize; 2]>,
}
/// An open note. The one on screen lives in `State`, its place here holds the tab's order.
#[derive(Default)]
struct Tab {
    note: Note,
    edit: TextEdit,
    reading: bool,
}
impl Tab {
    fn new(note: Note) -> Self {
        let mut edit = TextEdit::new(note.content.as_ref());
        edit.set_caret(editor::first_line(&note.content));
        Self {
            note,
            edit,
            reading: false,
        }
    }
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
    /// Banner id that belongs to the theme on screen.
    art: String,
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
    /// Drawing on the card beside the sidebar.
    framed: bool,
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
            framed: false,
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
    tabs: Vec<Tab>,
    /// The tab on screen, or the last one that was.
    tab: usize,
    /// Home's search line is taking typing.
    finding: bool,
    edit: TextEdit,
    /// The open note's name in the page header, and whether it has been typed in.
    title: TextEdit,
    titling: bool,
    search: TextEdit,
    prompt: TextEdit,
    capture: TextEdit,
    /// Query and highlighted row of the theme and font pickers.
    pick_query: TextEdit,
    pick: usize,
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
    /// Recently decoded banners.
    art: std::cell::RefCell<Vec<(&'static str, Pixels)>>,
    /// The font family now on screen, so a change is only sent once.
    face: String,
    /// A new note whose file name follows its first line until it is closed.
    auto: Option<String>,
    /// What the delete dialog removes: a note id, or a folder path when the flag is set.
    target: Option<(bool, String)>,
    /// Message for the note-removed dialog.
    notice: String,
    /// The sidebar's lists: pinned notes, recent notes, and top folders with their counts.
    shelf: Vec<Note>,
    recent: Vec<Note>,
    counts: Vec<(String, usize)>,
    thumbs: std::cell::RefCell<std::collections::HashMap<&'static str, Pixels>>,
    /// Where the first run is, and folders it can offer.
    step: usize,
    known: Vec<std::path::PathBuf>,
    /// The native appearance last requested, so the desktop blur matches the theme.
    scheme: Option<bool>,
    /// The living theme's clock, paintings and hush.
    day: day::Day,
    /// How far the open note has scrolled under the toolbar.
    veil: day::Veil,
}
macro_rules! art {
    ($($id:literal $name:literal),* $(,)?) => {
        /// Banner choices: id and name. Every theme has a scene of its own.
        const BANNERS: &[(&str, &str)] =
            &[("auto", "Match theme"), $(($id, $name),)* ("none", "None")];
        const ART: &[(&str, &[u8])] =
            &[$(($id, include_bytes!(concat!("../assets/art/", $id, ".jpg"))),)*];
        /// The same scenes cropped to small squares.
        const SMALL: &[(&str, &[u8])] =
            &[$(($id, include_bytes!(concat!("../assets/art/small/", $id, ".jpg"))),)*];
    };
}
art! {
    "fuji-dusk" "Fuji at dusk",
    "sumi" "Ink mountains",
    "yoru" "Moon on water",
    "aizome" "Indigo swell",
    "matcha" "Tea terraces",
    "momiji" "Maple valley",
    "yozakura" "Night cherry",
    "kintsugi" "Mended gold",
    "tokyo-night" "Tokyo lights",
    "vague" "Fog dunes",
    "rose-pine" "Pine woods",
    "gruvbox-dark" "Low sun",
    "fuji-dawn" "Fuji at dawn",
    "washi" "Torn paper",
    "rose-pine-dawn" "Still lake",
    "gruvbox-light" "Raked sand",
}
/// Fonts shipped with the app: Paper Mono is the default, the rest are for the picker, and the
/// last five draw list markers.
const FACES: &[&[u8]] = &[
    include_bytes!("../assets/fonts/PaperMono.ttf"),
    include_bytes!("../assets/fonts/GeistMono.ttf"),
    include_bytes!("../assets/fonts/Geist.ttf"),
    include_bytes!("../assets/fonts/HostGrotesk.ttf"),
    include_bytes!("../assets/fonts/Inter.ttf"),
    include_bytes!("../assets/fonts/HushDisc.ttf"),
    include_bytes!("../assets/fonts/HushRing.ttf"),
    include_bytes!("../assets/fonts/HushSquare.ttf"),
    include_bytes!("../assets/fonts/HushTask.ttf"),
    include_bytes!("../assets/fonts/HushRule.ttf"),
];
impl State {
    /// Pixels for a banner id. `auto` follows the theme on screen.
    fn banner(&self, id: &str) -> Option<Pixels> {
        let id = match id {
            "none" => return None,
            day::OWN => {
                return self.painting(self.current.as_ref().map_or(self.hour(), |n| n.hour));
            }
            // Anything unknown, such as the old ink wash, follows the theme.
            id if ART.iter().any(|a| a.0 == id) => id,
            _ if self.living() => return self.painting(self.hour()),
            _ => self.model.art.as_str(),
        };
        let (id, bytes) = ART.iter().find(|a| a.0 == id).unwrap_or(&ART[0]);
        let mut cache = self.art.borrow_mut();
        if let Some((_, px)) = cache.iter().find(|a| a.0 == *id) {
            return Some(px.clone());
        }
        let (w, h, data) = rune::raster_rgba_contain(bytes, 1800, 600, ImageLimits::new()).ok()?;
        let px = Pixels::from_rgba(w, h, data);
        // Decoded art is about 4 MB, so only the last few stay in memory.
        if cache.len() >= 3 {
            cache.remove(0);
        }
        cache.push((id, px.clone()));
        Some(px)
    }
    /// The open note's banner: the one chosen for it, or the light it was written in.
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
            .map_or(self.plain_banner(), String::as_str)
    }
    /// What a note has above it when nothing was chosen.
    fn plain_banner(&self) -> &'static str {
        if self.living() { day::OWN } else { "none" }
    }
    /// Whether the page on screen begins with a picture.
    fn banner_shown(&self) -> bool {
        match self.base() {
            "editor" => self.note_banner() != "none",
            _ => self.settings.banner != "none",
        }
    }
    fn palette(&self) -> Palette {
        if self.living() {
            return day::palette(self.light(), self.model.light, self.settings.glass);
        }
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
            n.modified = Some(now - std::time::Duration::from_secs(600 * i as u64));
            // "10:42 PM" is an hour; older samples only have a day.
            let time = chrono::NaiveTime::parse_from_str(&n.date, "%I:%M %p").ok();
            n.hour = time.map_or([21.3, 6.9, 17.6][i % 3], |t| {
                use chrono::Timelike;
                t.hour() as f32 + t.minute() as f32 / 60.
            });
            let date = if time.is_some() { "22 Dec" } else { "18 Dec" };
            n.written = day::written(n.hour, date)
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
        s.day.fixed = Some(
            std::env::var("HUSH_SCENE_HOUR")
                .ok()
                .and_then(|h| h.parse().ok())
                .unwrap_or(17.9),
        );
        // Lets the headless CLI render any scene in another palette.
        if let Ok(theme) = std::env::var("HUSH_SCENE_THEME") {
            s.settings.theme = theme;
        }
        if let Ok(font) = std::env::var("HUSH_SCENE_FONT") {
            s.settings.font = font;
        }
        if let Ok(page) = std::env::var("HUSH_SCENE_PAGE") {
            s.settings.page = page;
        }
        s.apply_theme();
        s
    }
}
fn font(size: f32, weight: f32) -> tok::TextStyle {
    tok::TextStyle {
        size,
        weight: if weight < 500. { 400. } else { weight },
        line_height: size * 1.32,
        tracking: if size >= 20. { -size * 0.03 } else { -0.1 },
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
/// Small quiet detail: dates, counts, paths.
fn code(v: impl Into<String>, size: f32, c: Color) -> El {
    label(v, size, 450., c)
}
/// The heading of a group.
fn eyebrow(v: &str, p: Palette) -> El {
    label(v, 12.5, 500., p.soft)
}
fn modifier(c: char) -> bool {
    matches!(c, '⌘' | '⇧' | '⌃' | '⌥')
}
/// A shortcut with air between its keys.
fn chord(keys: &str, size: f32, c: Color) -> El {
    let key = |k: &str| text(k.to_owned()).font(font(size, 500.)).color(c);
    let rest = keys.trim_start_matches(modifier);
    let mut r = row().items_center().gap((size * 0.32).round());
    for m in keys[..keys.len() - rest.len()].chars() {
        r = r.child(key(&m.to_string()))
    }
    if rest.is_empty() {
        r
    } else {
        r.child(key(rest))
    }
}
/// The same air inside a line of text.
fn airy(v: &str) -> String {
    let mut out = String::new();
    for c in v.chars() {
        out.push(c);
        if modifier(c) {
            out.push('\u{2009}')
        }
    }
    out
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
    if p.framed {
        return e.fill(p.bg.alpha(if p.glass { 0.94 } else { 1. }));
    }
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
        .help(airy(title))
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
/// A filled button standing on a hard edge. It goes down when pressed.
fn solid(title: &str, id: &'static str, key: &str, p: Palette) -> El {
    let c = raised(title, id, p)
        .fill(p.accent)
        .shadow(2., 0., p.accent.mix(p.shade(), 0.55))
        .child(label(title, 13., 600., p.bg));
    if key.is_empty() {
        c
    } else {
        c.child(chord(key, 11.5, p.bg.alpha(0.7)))
    }
}
/// The quieter button beside it.
fn outline(title: &str, id: &'static str, key: &str, p: Palette) -> El {
    let c = raised(title, id, p)
        .fill(p.pop.mix(p.ink, 0.03))
        .border(1., p.ink.alpha(0.2))
        .shadow(2., 0., p.ink.alpha(0.2))
        .child(label(title, 13., 520., p.ink));
    if key.is_empty() {
        c
    } else {
        c.child(chord(key, 11., p.soft))
    }
}
fn raised(title: &str, id: &'static str, _: Palette) -> El {
    row()
        .key(id)
        .role("button")
        .label(title.to_owned())
        .h(32.)
        .px(14.)
        .gap(8.)
        .radius(5.)
        .items_center()
        .motion(tok::motion::SNAPPY)
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.act(id))
}
fn keycap(name: &str, p: Palette) -> El {
    row()
        .center()
        .min_w(20.)
        .px(6.)
        .h(20.)
        .radius(5.)
        .fill(p.ink.alpha(0.07))
        .child(chord(name, 11., p.body))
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
/// One open note on the strip: the light it was written in and its name. The open one is a raised card;
/// the others show their close button under the pointer.
fn tab(s: &State, i: usize, on: bool, most: f32, p: Palette) -> El {
    let name = s.tab_note(i).title.clone();
    let dirty = on && s.dirty.is_some();
    let (show, close) = (format!("tab:{i}"), format!("close-tab:{i}"));
    let gone = close.clone();
    let mark = if dirty {
        el().size(6., 6.).radius(3.).fill(p.match_color)
    } else {
        icon(&CLOSE, 9.5).color(if on { p.soft } else { p.ink })
    };
    let mut shut = row()
        .key(format!("shut-{i}"))
        .role("button")
        .label(format!("Close {name}"))
        .help(airy("Close tab  ⌘W"))
        .size(18., 18.)
        .radius(5.)
        .center()
        .on_press(move |s: &mut State| s.act(&close))
        .child(mark);
    let mut pic = row()
        .size(8., 14.)
        .center()
        .child(day::mark(s.tab_note(i), p));
    if !on {
        // It lies over the end of the name, so the name keeps the whole tab.
        shut = shut.fill(p.bg.mix(p.pop, 0.8)).group_opacity(0., 1.);
        pic = pic.group_opacity(0.55, 1.)
    }
    let t = row()
        .key(format!("tab-{i}"))
        .role("tab")
        .label(name.clone())
        .help(name.clone())
        .h(28.)
        .max_w(if on { most + 36. } else { most })
        .shrink()
        .min_w(0.)
        .pl(9.)
        .pr(if on { 5. } else { 11. })
        .gap(8.)
        .radius(8.)
        .items_center()
        .hover_group()
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&show))
        .on_middle_press(move |s: &mut State| s.act(&gone))
        .child(pic)
        .child(
            label(
                &name,
                12.5,
                if on { 540. } else { 440. },
                if on { p.ink } else { p.soft },
            )
            .shrink()
            .min_w(0.),
        );
    if on {
        t.child(shut.hover_fill(p.ink.alpha(0.1)))
            .fill(if p.light { p.pop } else { p.ink.alpha(0.09) })
            .border(1., p.ink.alpha(if p.light { 0.1 } else { 0.05 }))
    } else {
        t.hover_fill(p.hover).child(
            row()
                .absolute(0., 0.)
                .w_full()
                .h_full()
                .pr(5.)
                .items_center()
                .justify_end()
                .child(shut),
        )
    }
}
/// The bar along the top: open notes as tabs, then tools.
fn toolbar(s: &State, p: Palette, w: f32, h: f32) -> El {
    let editor = s.base() == "editor";
    let slim = w < if p.framed { 480. } else { 680. };
    // The traffic lights keep their size when the app zooms.
    let lights = if p.framed { 10. } else { 84. / s.settings.zoom };
    let mut bar = row()
        .key("toolbar")
        .absolute(0., 0.)
        .h(h)
        .w_full()
        .items_center()
        .pl(lights)
        .pr(12.)
        .gap(2.);
    // Over a sky the buttons sit on small panes, so they read in any light.
    let sky = s.banner_shown();
    let pane = |e: El| {
        let e = e.h(34.).items_center().gap(2.);
        if !sky {
            return e;
        }
        let e = e.px(3.).radius(9.);
        if p.glass {
            e.backdrop_blur(BackdropBlur::new(18.).saturate(1.4))
                .fill(p.bg.alpha(if p.light { 0.8 } else { 0.6 }))
        } else {
            e.fill(p.bg.alpha(0.86))
        }
    };
    let mut left = row().key("bar-left").shrink().min_w(0.);
    let mut right = row().key("bar-right");
    let mut any = false;
    if !p.framed && w >= 820. {
        any = true;
        left = left.child(tool(&SIDE, "sidebar", "Show sidebar  ⌘\\", p))
    }
    // Home never scrolls under the bar, so only the editor frosts it.
    if editor {
        // Clear over the note's sky, frosted once text scrolls beneath it.
        let frost = el()
            .key("frost")
            .absolute(0., 0.)
            .w_full()
            .h_full()
            .live_opacity(&s.veil.0);
        bar = bar.child(if p.glass {
            frost
                .backdrop_blur(BackdropBlur::new(22.).saturate(1.6))
                .fill(p.bg.alpha(0.62))
        } else {
            frost.fill(p.bg)
        });
        any = true;
        left = left.child(button(
            icon(&BACK, 17.).color(p.body),
            "all",
            "Home  ⇧⌘H",
            p,
        ))
    }
    if !s.tabs.is_empty() {
        let count = s.tabs.len();
        let tools = match (editor, slim) {
            (true, _) if p.framed => 130.,
            (true, true) => 150.,
            (true, false) => 280.,
            _ => 90.,
        };
        // As many as stay readable, keeping the open one in view.
        let space = w - lights - tools;
        let mut fit = ((space / 118.) as usize).max(1);
        // Room for the count of the tabs that don't fit.
        let space = if count > fit { space - 32. } else { space };
        fit = fit.min(((space / 100.) as usize).max(1));
        let most = (space / count.min(fit) as f32 - 4.).clamp(90., 210.);
        let from = (s.tab + 1)
            .saturating_sub(fit)
            .min(count.saturating_sub(fit));
        let mut strip = row()
            .key("tabs")
            .role("tablist")
            .items_center()
            .gap(4.)
            .ml(if editor { 4. } else { 0. })
            .min_w(0.)
            .shrink();
        for i in (from..count).take(fit) {
            strip = strip.child(tab(s, i, editor && i == s.tab, most, p))
        }
        let rest = count - count.min(fit);
        if rest > 0 {
            strip = strip.child(code(format!("+{rest}"), 11., p.soft).w(28.).px(5.))
        }
        any = true;
        left = left.child(strip);
        if editor {
            left = left.child(tool(&PLUS, "new", "New note  ⌘N", p))
        }
    }
    if any {
        bar = bar.child(pane(left))
    }
    bar = bar.child(space().h_full().window_drag());
    if editor {
        let mut find = row()
            .gap(7.)
            .items_center()
            .child(icon(&SEARCH, 15.).color(p.body));
        if !slim {
            find = find.child(keycap("⌘K", p))
        }
        // The sidebar has its own.
        if !p.framed {
            right = right.child(button(find, "find", "Find a note  ⌘K", p))
        }
        if !slim {
            right = right
                .child(button(
                    icon(&PIN, 16.).color(if s.model.pinned { p.accent } else { p.soft }),
                    "pin",
                    "Pin note  ⌘P",
                    p,
                ))
                .child(tool(&IMAGE, "note-banner", "Note banner  ⇧⌘B", p))
        }
    }
    if p.framed {
        // Home's own tools are in the sidebar.
        return if editor && !slim {
            bar.child(pane(right))
        } else {
            bar
        };
    }
    if !(editor && slim) {
        right = right.child(tool(&THEME, "theme", "Themes  ⇧⌘T", p))
    }
    bar.child(pane(right.child(tool(&MORE, "more", "Settings  ⌘,", p))))
}
/// Short-lived confirmation pill.
fn toast(s: &State, p: Palette, w: f32, h: f32, lift: f32) -> Option<El> {
    let (msg, _) = s.toast.as_ref()?;
    let width = (msg.chars().count() as f32 * 8.2 + 64.).min(w - 40.);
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
    let zoom = s.settings.zoom;
    cx.zoom(zoom);
    if !s.settings.motion {
        cx.reduced_motion(true);
        cx.time_scale(8.)
    }
    let (w, h) = cx.window_size();
    let bar = (50. / zoom).max(36.);
    let framed = s.framed(w);
    let hushed = s.hushed();
    let on = Palette { framed, ..p };
    let (pw, ph) = if framed {
        (w - sidebar::WIDE - 8., h - 16.)
    } else {
        (w, h)
    };
    let mut root = match s.base() {
        "editor" => editor::view(s, cx, on, pw, ph, bar),
        "welcome" | "missing" => welcome::view(s, p, w, h, bar),
        _ => library::view(s, on, pw, ph, bar),
    };
    if framed {
        root = sidebar::frame(s, root, p, (w, h), bar)
    }
    if s.model.page == "finder" {
        root = finder::notes(s, root, p, w, h)
    }
    // The first real movement of the pointer brings everything back.
    if hushed {
        root = root.on_pointer_move(|s: &mut State, at| s.stir(at.x, at.y))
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
            // A note without a heading of its own: the header is its file name.
            ("titled", |s| {
                *s = State::demo();
                s.demo_editor();
                let from = s.edit.text.find("We").unwrap_or(0);
                s.edit = TextEdit::new(&s.edit.text[from..]);
            }),
            // Three-digit line numbers beside a match far down a note.
            ("deep", |s| {
                *s = State::demo();
                s.settings.inside = true;
                let mut n = s.library.notes[1].clone();
                let lines: Vec<String> = (1..240)
                    .map(|i| match i {
                        214 => {
                            "- [ ] Optimised for occasional writes, or keys that never meet".into()
                        }
                        i if i % 9 == 0 => format!("### Part {i}"),
                        i => format!(
                            "- [ ] Step {i}, written out so that it runs on for a while and wraps"
                        ),
                    })
                    .collect();
                n.refresh(lines.join("\n").into(), SystemTime::now());
                s.library.notes[1] = n;
                s.model.page = "finder".into();
                s.previous = "all".into();
                s.search = TextEdit::new("casio");
                s.model.query = "casio".into();
                s.refresh()
            }),
            ("insert", |s| {
                *s = State::demo();
                s.demo_editor();
                s.vim.reset(false)
            }),
            // Everything but the note has faded.
            ("hush", |s| {
                *s = State::demo();
                s.demo_editor();
                s.vim.reset(false);
                s.hush(true)
            }),
            ("tabs", |s| {
                *s = State::demo();
                s.demo_editor();
                for i in [1, 3, 4] {
                    let n = s.library.notes[i].clone();
                    s.open(n)
                }
                s.model.page = "editor".into()
            }),
            ("home-search", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.finding = true;
                s.search = TextEdit::new("kyo");
                s.search.set_caret(3);
                s.model.query = "kyo".into();
                s.refresh()
            }),
            ("inside", |s| {
                *s = State::demo();
                s.settings.inside = true;
                s.model.page = "finder".into();
                s.previous = "all".into();
                s.search = TextEdit::new("tea");
                s.search.set_caret(3);
                s.model.query = "tea".into();
                s.refresh()
            }),
            ("welcome", |s| {
                *s = State::demo();
                s.known = vec!["/Users/you/Documents/Obsidian Vault".into()];
                s.welcome()
            }),
            ("welcome-theme", |s| {
                *s = State::demo();
                s.welcome();
                s.step = 1
            }),
            ("welcome-keys", |s| {
                *s = State::demo();
                s.welcome();
                s.step = 2
            }),
            ("missing", |s| {
                *s = State::demo();
                s.settings.root = "/Volumes/Work/Notes".into();
                s.missing()
            }),
            ("error", |s| {
                *s = State::demo();
                s.demo_editor();
                s.dirty = Some(9e9);
                s.error = "Save failed. This note changed on disk since you opened it.".into()
            }),
            ("themes", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.open_picker("theme")
            }),
            ("fonts", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.open_picker("font")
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
            ("marks", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(
                    "# Market list\n\nThings for **Sunday**, with `code`, *slant* and ==marks==.\n\n- Tea from Uji\n- Paper\n  - Washi, two sheets that are long enough to wrap onto a second line of text\n    - Cream\n  - Kraft\n1. First stop\n2. Second stop\n\n- [ ] Open\n- [/] Half done\n- [x] Done\n- [-] Dropped\n\n---\n\n> [!warning]\n> Bring cash.\n\n| Stall | Price |\n| --- | --- |\n| Tofu | 300 |\n",
                );
                s.edit.set_caret(18)
            }),
            ("solid-editor", |s| {
                *s = State::demo();
                s.settings.glass = false;
                s.demo_editor()
            }),
        ],
        fonts: FACES,
        families: ("Paper Mono", "Paper Mono"),
        ..AppSpec::new("Hush", (1180., 780.), State::default, view)
    }
}

#[cfg(test)]
mod tests;
