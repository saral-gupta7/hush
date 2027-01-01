//! Hush. Shared by the desktop app and Rune's headless renderer.
#![forbid(unsafe_code)]
mod bars;
mod binds;
mod blocks;
mod editor;
mod finder;
mod folds;
mod grid;
mod jot;
mod keymap;
mod kinds;
mod library;
mod lists;
mod meter;
mod os;
pub use os::see_through;
mod panels;
mod panes;
mod pictures;
mod place;
mod quiet;
mod rows;
mod share;
mod shots;
mod sidebar;
mod studio;
mod tables;
mod tidy;
mod tones;
mod update;
mod vault;
mod vim;
mod welcome;
mod workspace;
mod worlds;
pub use jot::Jot;
use os::{airy, bin};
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

/// What a note mostly is, told by the small sign before its name.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Kind {
    #[default]
    Page,
    /// Boxes to tick, and how many quarters of them are.
    Tasks(u8),
    Photo,
    Code,
}
impl Kind {
    fn of(text: &str) -> Self {
        let (mut all, mut done, mut code, mut photo) = (0, 0, false, false);
        for line in text.lines() {
            let line = line.trim_start();
            if line.starts_with("```") {
                code = true
            }
            photo |= line.starts_with("![");
            let Some(rest) = line.strip_prefix(['-', '*', '+']) else {
                continue;
            };
            let mut box_ = rest.trim_start().chars();
            if box_.next() == Some('[')
                && let Some(mark) = box_.next()
                && box_.next() == Some(']')
            {
                all += 1;
                done += matches!(mark, 'x' | 'X' | '-') as u32
            }
        }
        match (all, photo, code) {
            // Only a finished list is full, and only an untouched one is empty.
            (1.., ..) if done == all => Self::Tasks(4),
            (1.., ..) if done == 0 => Self::Tasks(0),
            (1.., ..) => Self::Tasks((done * 4 / all).clamp(1, 3) as u8),
            (_, true, _) => Self::Photo,
            (_, _, true) => Self::Code,
            _ => Self::Page,
        }
    }
    fn icon(self) -> &'static Icon {
        match self {
            Self::Page => &PAGE,
            Self::Tasks(n) => &RINGS[n.min(4) as usize],
            Self::Photo => &PHOTO,
            Self::Code => &SOURCE,
        }
    }
}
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
    kind: Kind,
    #[serde(skip)]
    modified: Option<SystemTime>,
    /// Of its file, which may end its lines another way than `content` does.
    #[serde(skip)]
    size: u64,
    #[serde(skip)]
    born: Option<SystemTime>,
    /// The day it was begun.
    #[serde(skip)]
    made: Option<chrono::NaiveDate>,
    /// The hour it was begun at, and how that is written out: “Dusk, 22 Dec”.
    #[serde(skip)]
    begun: Option<(f32, String)>,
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
    colors: Vec<String>,
    theme: String,
    pinned: bool,
}
#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    pop: Color,
    /// The surface of the bars and the sidebar, one step back from the page.
    chrome: Color,
    ink: Color,
    body: Color,
    soft: Color,
    accent: Color,
    line: Color,
    hover: Color,
    match_color: Color,
    light: bool,
    glass: bool,
    /// How solid the page is over the desktop, with glass on.
    veil: f32,
    /// Drawing on the card beside the sidebar.
    framed: bool,
    /// The colours chosen for headings, bold and italics.
    tints: tones::Tints,
}
impl Palette {
    /// A third hue between the two accents, used for Visual mode.
    fn violet(&self) -> Color {
        self.accent.mix(self.match_color, 0.5)
    }
    fn shade(&self) -> Color {
        hex(if self.light { "#1c1f1d" } else { "#050606" }).unwrap()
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
        let ink = c(2, "#eceeec", "#171a18");
        let bg = c(0, "#111312", "#fdfdfc");
        Palette {
            bg,
            pop: c(1, "#191c1a", "#ffffff"),
            chrome: if self.light {
                bg.mix(ink, 0.035)
            } else {
                bg.mix(hex("#000000").unwrap(), 0.26)
            },
            ink,
            body: c(3, "#d0d4d1", "#343a36"),
            soft: c(4, "#8f9791", "#646c67"),
            accent: c(5, "#8cc9a6", "#2a7a55"),
            line: ink.alpha(0.07),
            hover: ink.alpha(0.055),
            match_color: c(6, "#e6b566", "#a35a00"),
            light: self.light,
            glass,
            veil: 1.,
            framed: false,
            tints: Default::default(),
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
    /// The picture to share leaves out the art at its head, and it is being made.
    plain: bool,
    making: bool,
    /// What else it leaves out, and the theme it has when that isn't the app's.
    cuts: std::collections::BTreeSet<&'static str>,
    dress: Option<String>,
    folds: folds::Folds,
    /// While reading, the title has gone up out of sight.
    passed: bool,
    search: TextEdit,
    prompt: TextEdit,
    /// The folder a new note or folder will be in, while that is being asked.
    place: String,
    capture: TextEdit,
    /// Query and highlighted row of the theme and font pickers.
    pick_query: TextEdit,
    pick: usize,
    /// Keyboard cursor in the settings sheet.
    cursor: usize,
    toast: Option<(String, f64)>,
    panel: String,
    previous: String,
    /// Where the list of folders was when one was to be deleted from it, and the files in that one that
    /// aren't notes.
    sorting: Option<usize>,
    others: usize,
    dirty: Option<f64>,
    /// The open note was changed since it was opened or formatted.
    touched: bool,
    error: String,
    vim: vim::Vim,
    /// Keymaps from `keymaps.lua`, and the one being made in Settings.
    keymaps: keymap::Keymaps,
    binding: Option<binds::Draft>,
    reading: bool,
    demo: bool,
    loading: bool,
    last_write: Option<std::time::Instant>,
    /// Decoded pictures, where each one a note names was found, and the one shown as text.
    pics: pictures::Shelf,
    found: std::collections::HashMap<(String, String), std::path::PathBuf>,
    raw: Option<usize>,
    /// The banner being moved.
    framing: Option<pictures::Framing>,
    panes: panes::Grid,
    /// The line between two panes that the pointer holds.
    pulling: Option<panes::Seam>,
    /// The list on show: headings, or notes that link here.
    lines: Vec<lists::Item>,
    /// What an empty folder says.
    quip: (String, String),
    /// Quick capture's window, what it was last told, and the shortcut it holds.
    jotter: Option<rune::AppHandle<Jot>>,
    look: Option<jot::Look>,
    bound: (String, Option<rune::ShortcutId>),
    /// The next key pressed becomes that shortcut.
    recording: bool,
    handle: Option<rune::AppHandle<State>>,
    /// The font family now on screen, so a change is only sent once.
    face: String,
    /// A new note whose file name follows its first line until it is closed.
    auto: Option<String>,
    /// What the delete dialog removes: a note id, or a folder path when the flag is set.
    target: Option<(bool, String)>,
    /// Visual mode on home: the notes picked so far.
    marked: Option<std::collections::BTreeSet<String>>,
    /// Message for the note-removed dialog.
    notice: String,
    /// The sidebar's lists: pinned notes, recent notes, and top folders with their counts.
    shelf: Vec<Note>,
    recent: Vec<Note>,
    counts: Vec<(String, usize)>,
    /// Where the first run is, and folders it can offer.
    step: usize,
    known: Vec<std::path::PathBuf>,
    /// The native appearance last requested, so the desktop blur matches the theme.
    scheme: Option<bool>,
    /// Notes begun or written on each day, the day under the pointer, and the only one on show.
    days: std::collections::HashMap<chrono::NaiveDate, u32>,
    at_day: Option<chrono::NaiveDate>,
    only: Option<chrono::NaiveDate>,
    /// The first page's meter has gone quiet.
    calm: bool,
    /// Paintings, skies and weather.
    easel: worlds::Easel,
    /// A new pane is choosing its note. Holds the pane it was split from.
    splitting: Option<(usize, usize)>,
    /// The finder is the small window over a pane, and what it opens takes the open tab.
    here: bool,
    /// It is the one that opens anything, from any page.
    launch: bool,
    /// Notes that were left, the last one at the end.
    trail: Vec<String>,
    /// This search reads the text of notes as well as their names.
    deep: bool,
    /// The only folder this search looks in.
    within: Option<String>,
    /// The search field is in Normal mode, and when its last `j` was typed.
    easy: bool,
    last_j: Option<f64>,
    /// Only the page: no bars, sidebar or art until it is asked for again.
    bare: bool,
    /// The window as it was last drawn.
    size: std::cell::Cell<(f32, f32)>,
    /// The desktop didn't give quick capture its keys.
    uncaught: bool,
    /// What the window's own buttons and the air beside them take at both ends of the bar.
    ends: std::cell::Cell<(f32, f32)>,
    sizing: Option<pictures::Sizing>,
    cropping: Option<pictures::Cropping>,
    /// The widths of a row of pictures while one of them changes, and what they were.
    row: Vec<(usize, f32)>,
    traded: Vec<(usize, f32)>,
    /// How wide the open note's text is on screen.
    column: std::cell::Cell<f32>,
    /// A picture on its way to another place.
    haul: Option<rows::Haul>,
    update: update::Update,
    /// The picture that fills the window, and what is being drawn on it.
    viewing: Option<usize>,
    marking: Option<studio::Marking>,
    pen: studio::Pen,
    /// The picture whose caption is being written.
    naming: Option<usize>,
    /// The table cell the cursor is in, and whether one of its keys is being tried on the whole app.
    cell: Option<grid::Cell>,
    nested: bool,
    /// The last key was left to the note's field, which may have moved the cursor.
    loose: bool,
    /// The progress bar whose number is being typed, and the one the pointer holds.
    value: Option<bars::Value>,
    pull: Option<(usize, f32)>,
    /// A tab on its way from the bar to a place on the page.
    carried: Option<panes::Carry>,
    /// The first tab on show, when there isn't room for all of them.
    strip: std::cell::Cell<usize>,
    /// How far down the open page has been seen, which note that is, and how many of its parts are folded.
    foot: std::cell::RefCell<(String, usize, f32)>,
    /// The blinking block of Normal mode is in its dark half, and what the cursor last did and when.
    dark: bool,
    stirred: (f64, usize, usize),
}
/// Fonts shipped with the app. The last six draw list markers.
const FACES: &[&[u8]] = &[
    include_bytes!("../assets/fonts/GeistMono.ttf"),
    include_bytes!("../assets/fonts/Geist.ttf"),
    include_bytes!("../assets/fonts/HostGrotesk.ttf"),
    include_bytes!("../assets/fonts/InstrumentSans.ttf"),
    include_bytes!("../assets/fonts/Figtree.ttf"),
    include_bytes!("../assets/fonts/HankenGrotesk.ttf"),
    include_bytes!("../assets/fonts/Onest.ttf"),
    include_bytes!("../assets/fonts/Manrope.ttf"),
    include_bytes!("../assets/fonts/DMSans.ttf"),
    include_bytes!("../assets/fonts/Inter.ttf"),
    include_bytes!("../assets/fonts/HushDisc.ttf"),
    include_bytes!("../assets/fonts/HushRing.ttf"),
    include_bytes!("../assets/fonts/HushSquare.ttf"),
    include_bytes!("../assets/fonts/HushDash.ttf"),
    include_bytes!("../assets/fonts/HushTask.ttf"),
    include_bytes!("../assets/fonts/HushRule.ttf"),
];
impl State {
    /// The open note's own picture, if it was given one.
    fn note_banner(&self) -> Option<&str> {
        let n = self.current.as_ref()?;
        let id = self.settings.banners.get(&self.note_key(&n.id))?;
        id.strip_prefix("file:")
    }
    fn home_banner(&self) -> Option<&str> {
        self.settings.banner.strip_prefix("file:")
    }
    /// Whether the page on screen begins with a picture.
    fn banner_shown(&self) -> bool {
        match self.base() {
            "editor" => !self.panes.split() && self.note_banner().is_some(),
            _ => self.home_banner().is_some(),
        }
    }
    fn palette(&self) -> Palette {
        let p = self.model.palette(self.settings.glass);
        let clear = self.settings.clear.clamp(0., 100.) * 0.01;
        // Paper needs a little more of itself than ink does, for words to stay easy to read.
        let least = if p.light { 0.24 } else { 0.14 };
        Palette {
            veil: 0.97 - (0.97 - least) * clear,
            tints: tones::Tints::of(&self.settings, p),
            ..p
        }
    }
    /// The palette of a theme that needn't be the one on screen, for a picture. It is never see-through.
    fn palette_of(&self, t: &finder::Theme) -> Palette {
        let model = Model {
            light: t.light,
            colors: t.colors.clone(),
            ..Default::default()
        };
        let p = model.palette(false);
        Palette {
            tints: tones::Tints::of(&self.settings, p),
            ..p
        }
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
        os::play_env();
        let mut s = Self {
            demo: true,
            model: serde_json::from_str(include_str!("demo.json")).unwrap(),
            ..Default::default()
        };
        // Sample notes keep their listed order: newest first.
        let now = SystemTime::now();
        for (i, n) in s.model.notes.iter_mut().enumerate() {
            n.modified = Some(now - std::time::Duration::from_secs(i as u64));
            n.date_made();
            n.kind = Kind::of(&n.content);
            let hour = (9.4 + i as f32 * 5.3) % 24.;
            n.begun = Some((hour, format!("{}, 22 Dec", sky::name(hour))))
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
        s.easel.fixed = Some(18.2);
        // Lets the headless CLI render any scene in another palette.
        if let Ok(theme) = std::env::var("HUSH_SCENE_THEME") {
            s.settings.theme = theme;
        }
        if let Ok(font) = std::env::var("HUSH_SCENE_FONT") {
            s.settings.font = font;
        }
        s.apply_theme();
        s
    }
}
impl State {
    /// Sample notes side by side, by their place in the list.
    fn demo_splits(&mut self, cols: &[&[usize]]) {
        self.demo_editor();
        let mut uid = 0;
        for i in cols.iter().flat_map(|c| c.iter()).filter(|i| **i > 0) {
            let n = self.library.notes[*i].clone();
            self.open(n)
        }
        let n = self.tabs[0].note.clone();
        self.panes.cols = cols
            .iter()
            .map(|c| {
                c.iter()
                    .map(|i| {
                        uid += 1;
                        panes::Pane::new(uid, self.library.notes[*i].id.clone(), 0)
                    })
                    .collect()
            })
            .collect();
        self.open(n);
        self.model.page = "editor".into()
    }
}
impl State {
    /// A sample page of lists in lists, with colours, numbers, and perhaps some of it folded.
    fn demo_lists(&mut self, folded: bool) {
        *self = Self::demo();
        self.demo_editor();
        let text = "# Scaling\n\n## Vertical\n\n- Increasing what one machine can do, by adding memory, storage or faster processors to a **single server** until it is enough.\n- For a list app:\n  - Say *memory* was the bottleneck, so it is the first thing to be increased, and everything else stays as it was before.\n    - It costs more\n    - It is down while the memory is being put in, which is the part that nobody likes to hear about on a Monday\n      - Unless there are two\n  - [ ] Try it on the small one first, and write down how long it took from beginning to end\n  - [x] Ask about the price\n\n## Horizontal\n\n1. Several machines do the work of one, and something in front of them decides which of them is next.\n2. Any of them can go away.\n   With a line under it.\n10. The tenth keeps its words in line as well, however long they turn out to be when it is written.\n\n### What it costs\n\nA paragraph is only a paragraph.\n";
        self.edit = TextEdit::new(text);
        self.edit.set_caret(text.find("- For a").unwrap_or(0) + 2);
        self.settings.lines = true;
        self.settings.head_tone = "levels".into();
        self.settings.bold_tone = "amber".into();
        self.settings.italic_tone = "teal".into();
        if folded {
            self.settings.relative = true;
            self.settings.head_tone = "theme".into();
            let id = self.current.as_ref().unwrap().id.clone();
            let at = ["  - Say", "## Horizontal"].map(|w| text.find(w).unwrap_or(0));
            self.set_folds(&id, &at)
        }
    }
    /// A page with a block of each of these kinds.
    fn demo_blocks(&mut self, ids: &[&str]) {
        self.demo_editor();
        let mut text = String::from("# Kyoto, on foot\n\nWhat to keep in mind for the week.\n\n");
        for (i, id) in ids.iter().enumerate() {
            let name = blocks::find(id).map_or("", |k| k.name);
            text += &match i % 3 {
                0 => format!(
                    "> [!{id}] {name}\n> The gates are empty **before seven**, and the light comes in from the side. After that the whole city seems to walk up the same hill.\n\n"
                ),
                1 => format!(
                    "> [!{id}] {name}\n> - Take the first train\n> - Bring *cash* for the market\n\n"
                ),
                _ => format!("> [!{id}] Keep the last evening free\n\n"),
            }
        }
        self.edit = TextEdit::new(text);
        self.edit.set_caret(20)
    }
    /// A sample page with a picture in it, and the cursor on the picture.
    fn demo_picture(&mut self, md: &str) {
        self.demo_editor();
        self.size.set((1180., 780.));
        let file = std::path::PathBuf::from("/sample/moon.jpg");
        self.pics.put(
            &file,
            false,
            worlds::photo("railway").unwrap_or_else(sample),
        );
        self.found
            .insert(("Travel".into(), "moon.jpg".into()), file);
        let text = format!(
            "# The river at night\n\nThe lanterns came on one by one.\n\n{md}\n\nWe stayed until the last boat.\n"
        );
        let at = text.find("![").unwrap_or(0);
        self.edit = TextEdit::new(text);
        self.edit.set_caret(at)
    }
}
/// A picture for the sample pages: light falling across a wall.
fn sample() -> Pixels {
    sample_of(1200, 500)
}
fn sample_of(w: u32, h: u32) -> Pixels {
    let data = (0..w * h)
        .flat_map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let beam = (1. - ((x * 1.5 + y * 0.5 - 1.).abs() * 2.6)).clamp(0., 1.);
            let v = 0.16 + 0.1 * (1. - y) + 0.5 * beam * beam * (3. - 2. * beam);
            [v, v * 0.97, v * 0.9, 1.].map(|v| (v * 255.) as u8)
        })
        .collect();
    Pixels::from_rgba(w, h, data)
}
impl State {
    /// Give the open sample note a picture. Returns the key it is kept under.
    fn sample_banner(&mut self) -> String {
        let key = self.note_key(&self.current.as_ref().unwrap().id);
        self.settings
            .banners
            .insert(key.clone(), "file:sample.png".into());
        self.pics
            .put(&vault::banners().join("sample.png"), true, sample());
        key
    }
}
impl State {
    /// The sample note under a photograph that ends in one of the banner's edges.
    fn edge(edge: &str) -> Self {
        let mut s = Self::demo();
        s.demo_editor();
        let key = s.sample_banner();
        if let Some(px) = worlds::photo("comet") {
            s.pics.put(&vault::banners().join("sample.png"), true, px)
        }
        s.settings.frames.insert(
            key,
            pictures::Frame {
                height: 220.,
                ..Default::default()
            },
        );
        s.settings.edge = edge.into();
        s
    }
}
fn font(size: f32, weight: f32) -> tok::TextStyle {
    tok::TextStyle {
        size,
        // Told apart by ink first. What leads is only a little heavier than the rest.
        weight: if weight < 500. {
            400.
        } else {
            400. + (weight - 400.) * 0.4
        },
        line_height: size * 1.32,
        // Letters stand closer as they grow, and a little apart when small.
        tracking: match size {
            20.0.. => -size * 0.025,
            13.0.. => -0.1,
            _ => 0.,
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
/// Small quiet detail: dates, counts, paths.
fn code(v: impl Into<String>, size: f32, c: Color) -> El {
    // Figures of one width, so a count doesn't shift its neighbours as it changes.
    let face = tok::TextStyle {
        features: "'tnum' 1",
        ..font(size, 450.)
    };
    text(v.into()).font(face).color(c).truncate()
}
/// The heading of a group.
fn eyebrow(v: &str, p: Palette) -> El {
    label(v, 12., 500., p.soft)
}
/// A shortcut with air between its keys.
fn chord(keys: &str, size: f32, c: Color) -> El {
    let key = |k: &str| text(k.to_owned()).font(font(size, 500.)).color(c);
    let rest = keys.trim_start_matches(os::sign);
    let air = if os::mac() { 0.32 } else { 0.42 };
    let mut r = row().items_center().gap((size * air).round());
    for m in os::held(&keys[..keys.len() - rest.len()]) {
        r = r.child(key(&m))
    }
    if rest.is_empty() {
        r
    } else {
        r.child(key(rest))
    }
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
/// The same layer for what the keyboard opens many times a day. It is there at once.
fn still(p: Palette, close: &'static str) -> El {
    dim(p, close).fill(p.shade().alpha(if p.light { 0.4 } else { 0.76 }))
}
/// The dimmed layer behind a dialog.
fn scrim(p: Palette, close: &'static str) -> El {
    dim(p, close)
        .transition(Transition::opacity())
        .enter_in_instant()
}
fn dim(p: Palette, close: &'static str) -> El {
    let e = el()
        .key("scrim")
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .on_press(move |s: &mut State| s.act(close));
    if p.glass {
        e.backdrop_blur(BackdropBlur::new(14.).saturate(1.2))
            .fill(p.bg.alpha(if p.light { 0.38 } else { 0.42 }))
    } else {
        e.fill(p.shade().alpha(if p.light { 0.32 } else { 0.62 }))
    }
}
/// The window background: theme colour over the desktop blur, or solid with glass off.
fn backdrop(e: El, p: Palette) -> El {
    // Headless renders have no desktop behind them, only the material's flat fallback.
    if p.glass && !rune::is_headless() {
        // The native view replaces its own element's fill, so the tint is a layer above it.
        let layer = |key| el().key(key).absolute(0., 0.).w_full().h_full();
        e.child(layer("glass").system_material(rune::SystemMaterial::Popover))
            .child(layer("tint").fill(p.bg.alpha(p.veil)))
    } else {
        e.fill(p.bg)
    }
}
fn lift(e: El, p: Palette) -> El {
    e.shadow(12., 32., p.shade().alpha(if p.light { 0.12 } else { 0.4 }))
}
fn float(e: El, p: Palette) -> El {
    appear(lift(e, p))
}
/// A quick scale-and-fade entrance, played even when the commit is instant.
fn appear(e: El) -> El {
    e.transition(Transition::scale(0.97).combined(Transition::opacity()))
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
        .h(28.)
        .px(7.)
        .radius(6.)
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .press_scale(0.96)
        .on_press(move |s: &mut State| s.act(id))
        .child(content)
}
/// The one filled button of a dialog.
fn solid(title: &str, id: &'static str, key: &str, p: Palette) -> El {
    let c = press(title, id)
        .fill(p.ink)
        .child(label(title, 13., 550., p.bg));
    if key.is_empty() {
        c
    } else {
        c.child(chord(key, 11.5, p.bg.alpha(0.65)))
    }
}
fn press(title: &str, id: &'static str) -> El {
    row()
        .key(id)
        .role("button")
        .label(title.to_owned())
        .h(32.)
        .px(12.)
        .gap(8.)
        .radius(6.)
        .items_center()
        .motion(tok::motion::SNAPPY)
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.act(id))
}
/// A hairline that is only there in the middle and is gone before it reaches either end.
fn whisper(w: f32, p: Palette) -> El {
    el().absolute(0., 0.).size(w, 1.).inert().linear_gradient(
        std::f32::consts::FRAC_PI_2,
        [
            (0., p.ink.alpha(0.)),
            (0.5, p.ink.alpha(0.09)),
            (1., p.ink.alpha(0.)),
        ],
    )
}
/// A theme by its painting, or its own small meter, with its name.
fn swatch(t: &'static finder::Theme, on: bool, (w, h): (f32, f32), p: Palette) -> El {
    let tone = |i: usize| hex(&t.colors[i]).unwrap();
    // With the height for it, the name goes under the picture.
    let tall = h > 56.;
    let mut e = if tall {
        col().pt(10.).pb(8.).justify_between()
    } else {
        row().gap(9.).items_center()
    }
    .role("button")
    .label(t.name.clone())
    .size(w, h)
    .px(10.)
    .radius(7.)
    .fill(tone(0))
    .border(
        if on { 2. } else { 1. },
        if on { p.accent } else { p.ink.alpha(0.1) },
    )
    .press_scale(0.97)
    .motion(tok::motion::SNAPPY);
    if !t.of.is_empty() {
        e = e.help(t.of.clone())
    }
    if let Some(px) = worlds::thumb(t) {
        // The painting melts into the theme's page where the name is.
        let (pw, ph) = if tall { (w, h - 20.) } else { (w * 0.46, h) };
        let art = el()
            .absolute(w - pw, 0.)
            .size(pw, ph)
            .radius(6.)
            .inert()
            .pixels_fit(&px, rune::SurfaceFit::Fill);
        e = e.child(if tall {
            art.mask_fade_y(0., 0.4)
        } else {
            art.mask_fade_x(0.75, 0.)
        });
        if tall {
            e = e.child(space())
        }
    } else {
        e = e.child(meter::bars(16., [4, 5, 2, 6, 4].map(tone)))
    }
    e.child(label(&t.name, 12., 520., tone(2)).min_w(0.))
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
/// The bar along the top of every page. It has no ground of its own: its words and signs lie on the page
/// in one line with the window's buttons, whatever size the app is drawn at. That line is as tall as the
/// bar allows, so everything on it shrinks together once the app is zoomed past it.
#[derive(Clone, Copy)]
struct Rail {
    k: f32,
    p: Palette,
}
impl Rail {
    fn new(bar: f32, p: Palette) -> Self {
        Self {
            k: (bar / 32.).min(1.),
            p,
        }
    }
    fn cell(self) -> El {
        row()
            .h(26. * self.k)
            .radius(6. * self.k)
            .items_center()
            .hover_fill(self.p.ink.alpha(0.07))
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
    }
    /// What the open page stands on.
    fn lit(self, e: El) -> El {
        e.fill(self.p.ink.alpha(if self.p.light { 0.08 } else { 0.11 }))
    }
    fn tool(self, sym: &'static Icon, id: &'static str, title: &'static str) -> El {
        self.cell()
            .key(id)
            .role("button")
            .label(title.split("  ").next().unwrap_or(title))
            .help(airy(title))
            .w(28. * self.k)
            .justify_center()
            .on_press(move |s: &mut State| s.act(id))
            .child(icon(sym, 15. * self.k).color(self.p.body.alpha(0.8)))
    }
    /// A sign, what it does, and its key.
    fn named(self, sym: &'static Icon, name: &'static str, key: &str, id: &'static str) -> El {
        let k = self.k;
        self.cell()
            .key(id)
            .role("button")
            .label(name)
            .px(8. * k)
            .gap(7. * k)
            .child(icon(sym, 13. * k).color(self.p.body.alpha(0.8)))
            .child(label(name, 12.5 * k, 470., self.p.body.alpha(0.9)))
            .child(chord(key, 11.5 * k, self.p.soft))
    }
}
/// One open note, by name. A dot follows it while it holds changes that aren't saved yet, and the
/// close button takes the dot's place under the pointer. The open one always shows its own.
fn tab(s: &State, i: usize, on: bool, most: f32, rail: Rail) -> El {
    let Rail { k, p } = rail;
    let note = s.tab_note(i);
    // By its note, not its place: when another one closes, this one is still itself.
    let (id, name) = (note.id.clone(), note.title.clone());
    let dirty = s.dirty.is_some() && s.current.is_some() && i == s.tab;
    let (show, close) = (format!("tab:{i}"), format!("close-tab:{i}"));
    let gone = close.clone();
    let side = 16. * k;
    let mut slot = row().size(side, side).center();
    if dirty {
        slot = slot.child(
            el().key("unsaved")
                .size(5. * k, 5. * k)
                .radius(2.5 * k)
                .fill(p.match_color)
                .label("Not saved yet")
                .group_opacity(1., 0.),
        )
    }
    slot = slot.child(
        row()
            .key(format!("shut-{id}"))
            .role("button")
            .label(format!("Close {name}"))
            .absolute(0., 0.)
            .size(side, side)
            .radius(4. * k)
            .center()
            .hover_fill(p.ink.alpha(0.12))
            .on_press(move |s: &mut State| s.act(&close))
            .group_opacity(if on && !dirty { 0.6 } else { 0. }, 1.)
            .child(icon(&CLOSE, 8. * k).color(p.body)),
    );
    let mut cell = rail
        .cell()
        .key(format!("tab-{id}"))
        .frame_motion(panes::glide())
        .role("tab")
        .label(name.clone())
        .max_w(most)
        .shrink()
        .min_w(60. * k)
        .pl(10. * k)
        .pr(5. * k)
        .gap(5. * k)
        .hover_group()
        .on_press(move |s: &mut State| s.act(&show))
        .on_middle_press(move |s: &mut State| s.act(&gone));
    if s.model.page == "editor" {
        cell = cell.on_drag(move |s: &mut State, d: &mut rune::Drag, tx| s.carry(i, d, tx));
        if s.carried.as_ref().is_some_and(|c| c.tab == i) {
            cell = cell.opacity(0.45).cursor(rune::Cursor::Grabbing)
        }
    }
    if on {
        cell = rail.lit(cell)
    }
    cell.child(
        label(
            &name,
            12.5 * k,
            // Open or not it is as wide, so its neighbours stay where they are.
            500.,
            if on { p.ink } else { p.body.alpha(0.82) },
        )
        // A short name still leaves the button at the end.
        .grow(1.)
        .shrink()
        .min_w(0.),
    )
    .child(slot)
}
/// On the left the sidebar's switch, home under the theme's emblem and the open notes; on the right the
/// way to everything else.
fn toolbar(s: &State, p: Palette, w: f32, h: f32) -> El {
    let editor = s.base() == "editor";
    let rail = Rail::new(h, p);
    let k = rail.k;
    let (lights, right_end) = s.ends.get();
    let lights = if p.framed { 8. } else { lights };
    let mut left = row()
        .key("bar-left")
        .min_w(0.)
        .shrink()
        .gap(2. * k)
        .items_center();
    let mut used = lights + 8.;
    if w >= 820. || p.framed {
        let title = if p.framed {
            "Hide sidebar  ⌘\\"
        } else {
            "Show sidebar  ⌘\\"
        };
        left = left.child(rail.tool(&SIDE, "sidebar", title));
        used += 30. * k
    }
    let mut home = rail
        .cell()
        .key("all")
        .role("tab")
        .label("Home")
        .help(airy("Home  ⇧⌘H"))
        .px(7. * k)
        .gap(7. * k)
        .on_press(|s: &mut State| s.act("all"))
        .child(
            worlds::emblem(s.theme(), 15. * k, p.accent).opacity(if editor { 0.85 } else { 1. }),
        );
    if !editor {
        home = rail
            .lit(home.pr(10. * k))
            .child(label("Home", 12.5 * k, 540., p.ink))
    }
    left = left.child(home);
    used += if editor { 31. * k } else { 78. * k };
    // What stands at the right end, by how much room there is.
    let field = editor && w >= 700.;
    let named = !editor && w >= 640.;
    let far = right_end - 8.;
    // Keys in words take more room than signs.
    let words = if os::mac() { 0. } else { 34. * k };
    let filler = if s.panes.split() { 30. } else { 0. };
    let tail =
        far + k * match (editor, field, named) {
            (true, true, _) => 142. + filler,
            (true, ..) => 76. + filler,
            (_, _, true) => 232.,
            _ => 146.,
        } + if field || named { words } else { 0. };
    let reading = editor && s.reading && w >= 860. * k;
    let count = s.tabs.len();
    let mut ends = used;
    if count > 0 {
        // As many as stay readable, keeping the open one in view.
        // While reading, the middle is kept for the heading.
        let room = match reading {
            true => (w * 0.5 - middle(w, k) * 0.5 - used).max(112. * k),
            false => w - used - tail - 44. * k,
        };
        let fit = ((room / (112. * k)) as usize).clamp(1, count);
        let room = if count > fit { room - 34. * k } else { room };
        let most = (room / fit as f32 - 2. * k).clamp(68. * k, 200. * k);
        // The ones on show stay on show. The strip only moves to bring in the open one.
        let from = s.strip.get().clamp((s.tab + 1).saturating_sub(fit), s.tab);
        let from = from.min(count - fit);
        s.strip.set(from);
        let mut strip = row()
            .key("tabs")
            .role("tablist")
            .gap(2. * k)
            .items_center()
            .min_w(0.)
            .shrink();
        for i in from..from + fit {
            strip = strip.child(tab(s, i, editor && i == s.tab, most, rail))
        }
        if count > fit {
            strip = strip.child(row().w(30. * k).center().child(code(
                format!("+{}", count - fit),
                12. * k,
                p.soft,
            )))
        }
        left = left.child(strip);
        ends += fit as f32 * (most + 2. * k) + if count > fit { 30. * k } else { 0. }
    }
    if editor {
        left = left.child(
            rail.tool(&PLUS, "bar-new", "New note  ⌘N")
                .frame_motion(panes::glide())
                .on_press(|s: &mut State| s.act("new")),
        )
    }
    let right = row().key("bar-right").gap(2. * k).items_center();
    let right = if editor {
        let find = if field {
            rail.named(&FIND, "Find", "⌘K", "bar-find")
        } else {
            rail.tool(&FIND, "bar-find", "Find a note  ⌘K")
        };
        // Beside its fellows a pane can take the window. The switch is lit while it has it.
        let full = s.panes.full;
        let fill = s.panes.split().then(|| {
            let b = rail.tool(
                &LARGE,
                "pane-full",
                if full {
                    "Show every pane  F"
                } else {
                    "Fill the window  F"
                },
            );
            if full { rail.lit(b) } else { b }
        });
        right
            .child(find.on_press(|s: &mut State| s.act("find")))
            .children(fill)
            .child(rail.tool(&SPLIT, "pane-right", "Split to the right  ⌘D"))
    } else {
        // The switch is lit while it is on.
        let on = s.settings.compact;
        let mut compact = if named {
            rail.named(&ROWS, "Compact", "C", "compact")
        } else {
            rail.tool(&ROWS, "compact", "Compact page  c")
        }
        .help(airy(if on {
            "Back to roomy  c"
        } else {
            "Compact page  c"
        }))
        .on_press(|s: &mut State| s.act("compact"));
        if on {
            compact = rail.lit(compact)
        }
        right.child(compact).child(
            rail.named(&PLUS, "New note", "⌘N", "new")
                .on_press(|s: &mut State| s.act("new")),
        )
    };
    row()
        .key("toolbar")
        .absolute(0., 0.)
        .size(w, h)
        .pl(lights)
        .pr(8. * k + far)
        .gap(8. * k)
        .items_center()
        .child(left)
        .child(space().h_full().window_drag())
        .child(right)
        .children(
            (reading && !s.hushed())
                .then(|| heading(s, p, (w, h, k), ends.max(tail)))
                .flatten(),
        )
}
/// Room kept in the middle of the bar for a heading, with air at both ends of it.
fn middle(w: f32, k: f32) -> f32 {
    (w * 0.28).clamp(240. * k, 460. * k) + 80. * k
}
/// The heading of the note on show, once it has gone up out of sight. A press goes back to it.
/// It is there while reading, and in the hush, where it is all that is left of the bar.
fn heading(s: &State, p: Palette, (w, h, k): (f32, f32, f32), side: f32) -> Option<El> {
    let room = (w - (side + 40. * k) * 2.).min(520. * k);
    if room < 120. * k {
        return None;
    }
    let first = s.edit.text.lines().next().unwrap_or("");
    let name = match first.strip_prefix("# ") {
        Some(_) => vault::plain(first),
        None => s.title.text.clone(),
    };
    let words = row()
        .key("pinned")
        .role("button")
        .label("Back to the top")
        .help("Back to the top")
        .max_w(room)
        .px(8. * k)
        .on_press(|_: &mut State, tx: &mut Tx| tx.scroll_to_y("page", 0.))
        .child(label(name, 13. * k, 520., p.ink).min_w(0.))
        .opacity_motion(rune::Spring::new(0.3, 0.));
    let words = if s.passed {
        words
    } else {
        words.opacity(0.).inert()
    };
    Some(
        row()
            .key("middle")
            .absolute((w - room) * 0.5, 0.)
            .size(room, h)
            .items_center()
            .justify_center()
            .child(words),
    )
}
const TABLES: &str = "# Market list\n\nWhat it came to, on **Sunday**.\n\n| Stall | What we took | Price |\n|:--|:-:|--:|\n| Tofu | Two blocks, *silken* | 300 |\n| **Uji** | `sencha` \\| matcha | 1,850 |\n| ~~Kraft~~ | [paper](https://example.com) | |\n\nAnd the longer version.\n\n| Place | Notes |\n|---|---|\n| Nishiki | Go early. By eleven the lane is full, the good knives are gone and the tofu stall has shut its shutter for the day. |\n| Teramachi | Quiet until noon |\n\nThat is all.\n";
const GRID: &str = "# Backend from first principles\n\n[62%]\n\n- The core series [84%]\n- Go, and what is built with it [3/11]\n- [ ] Cloud and platforms [0%]\n- [x] Systems and speed [100%]\n\nHow far along the longest one is, which has too many words before it for a bar beside them [45%]\n\n| # | Video | Length | Watched | Done |\n| :-: | --- | :-: | --- | :-: |\n| 1 | [Roadmap for backend](https://example.com/1) | `31:24` | [100%] | [x] |\n| 2 | [Walk the path of a true backend engineer](https://example.com/2) | `3:53` | [40%] |  |\n| 3 | What is a backend, **really**? | `19:01` | [2/6] |  |\n\n## Next month [5/8]\n\nThat is all.\n";
/// Short-lived confirmation pill.
fn toast(s: &State, p: Palette, w: f32, h: f32, lift: f32) -> Option<El> {
    let (msg, _) = s.toast.as_ref()?;
    let width = (msg.chars().count() as f32 * 8.2 + 64.).min(w - 40.);
    Some(float(
        glass(
            row()
                .key("toast")
                .absolute((w - width) * 0.5, h - lift - 44.)
                .size(width, 34.)
                .radius(8.)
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
    s.size.set((w, h));
    s.ends.set(match os::os() {
        // They keep their size when the app zooms.
        os::Os::Mac => (90. / zoom, 8.),
        // A render of another system leaves the room its window would.
        _ if cfg!(target_os = "macos") => (8., 8. + 138. / zoom),
        _ => {
            let own = cx.chrome_insets();
            (8. + own.leading, 8. + own.trailing)
        }
    });
    let front = cx.window_focused();
    if front && !s.easel.front.replace(front) {
        // The keymap file may have been edited meanwhile, somewhere the watcher doesn't reach.
        if let Some(m) = &s.monitor {
            m.keymaps.store(true, std::sync::atomic::Ordering::Relaxed)
        }
    }
    s.easel.front.set(front);
    s.easel.dense.set(cx.env().scale >= 1.5);
    let bar = 44. / zoom;
    let mut root = if s.setting_up() {
        welcome::view(s, p, w, h, bar)
    } else {
        sidebar::frame(s, p, (w, h), bar)
    };
    if s.model.page == "finder" && s.splitting.is_none() {
        root = if s.here || s.launch {
            finder::here(s, root, p, (w, h), bar)
        } else {
            finder::notes(s, root, p, w, h)
        }
    }
    if let Some(picture) = rows::hauled(s, p) {
        root = root.child(picture)
    }
    let root = panels::overlay(s, studio::view(s, root, w, h), p, w, h);
    let root = match update::card(s, p, w, h) {
        Some(card) if s.viewing.is_none() && s.panel.is_empty() => root.child(card),
        _ => root,
    };
    match toast(s, p, w, h, editor::LOW + 4.) {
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
                s.settings.theme = "hush-light".into();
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
                s.settings.theme = "hush-light".into();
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
                s.deep = true;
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
                s.deep = true;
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
            ("welcome-folder", |s| {
                *s = State::demo();
                s.known = vec!["/Users/you/Documents/Obsidian Vault".into()];
                s.welcome();
                s.step = 1
            }),
            ("welcome-theme", |s| {
                *s = State::demo();
                s.welcome();
                s.step = 2
            }),
            ("welcome-capture", |s| {
                *s = State::demo();
                s.welcome();
                s.step = 3
            }),
            ("welcome-keys", |s| {
                *s = State::demo();
                s.welcome();
                s.step = 4;
                s.cursor = 1
            }),
            // One day of the meter on show.
            ("compact-list", |s| {
                *s = State::demo();
                s.settings.compact = true;
                s.model.page = "all".into();
                s.refresh()
            }),
            // Visual mode on home, with a few notes picked.
            ("visual", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.marked = Some([1, 2, 4].map(|i: usize| s.model.notes[i].id.clone()).into());
                s.selected = Some(3)
            }),
            // A tab on its way to the right half of the page.
            ("carry", |s| {
                *s = State::demo();
                s.demo_editor();
                for i in [1, 3] {
                    let n = s.library.notes[i].clone();
                    s.open(n)
                }
                s.model.page = "editor".into();
                s.demo_carry(0, (0.7, 0.55))
            }),
            ("carry-quarter", |s| {
                *s = State::demo();
                s.demo_splits(&[&[0], &[2]]);
                let n = s.library.notes[4].clone();
                s.tabs.push(Tab::new(n));
                s.demo_carry(2, (0.7, 0.78))
            }),
            ("cropping", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|430](moon.jpg)");
                s.begin_crop(s.edit.focus);
                if let Some(c) = &mut s.cropping {
                    c.now = [0.18, 0.1, 0.56, 0.74]
                }
            }),
            ("cropped", |s| {
                *s = State::demo();
                s.demo_picture("![Moon|420](moon.jpg#xywh=percent:18,10,56,74)")
            }),
            // Pictures among the items of lists, and one that is dimmed.
            ("picture-list", |s| {
                *s = State::demo();
                s.demo_picture("- The first bridge\n![Moon|260](moon.jpg)\n- ![Moon|200](moon.jpg#align=left&dim=40)\n- The last one\n  1. ![Moon|120](moon.jpg)\n\nWords right over it\n![Moon|200](moon.jpg)\nand right under it.")
            }),
            ("blocks", |s| {
                *s = State::demo();
                s.demo_blocks(&["idea", "warning", "key", "travel", "todo", "dream"])
            }),
            ("blocks-read", |s| {
                *s = State::demo();
                s.demo_blocks(&["food", "goal", "music", "quote", "garden", "party"]);
                s.reading = true
            }),
            ("blocks-light", |s| {
                *s = State::demo();
                s.settings.theme = "hush-light".into();
                s.apply_theme();
                s.demo_blocks(&["tip", "decision", "deadline", "example", "health", "book"])
            }),
            ("block-picker", |s| {
                *s = State::demo();
                s.demo_editor();
                s.pick = 6;
                s.panel = "blocks".into()
            }),
            // Cropping while it is large.
            ("cropping-large", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|420](moon.jpg)");
                s.enlarge(s.edit.focus);
                s.begin_crop(s.edit.focus)
            }),
            // Three pictures in two rows, one of them turned.
            ("row", |s| {
                *s = State::demo();
                s.demo_picture("![Moon](moon.jpg#xywh=percent:18,10,56,74) ![Moon](moon.jpg)\n\n![Moon|240](moon.jpg#rotate=90&flip=x&align=center)")
            }),
            ("large", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|420](moon.jpg)\n\n![Again](moon.jpg)");
                s.enlarge(s.edit.focus)
            }),
            ("markup", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|420](moon.jpg)");
                s.demo_marks()
            }),
            ("markup-ink", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|420](moon.jpg)");
                s.demo_choice(studio::Choice::Ink)
            }),
            ("markup-width", |s| {
                *s = State::demo();
                s.demo_picture("![Moon over the river|420](moon.jpg)");
                s.demo_choice(studio::Choice::Width)
            }),
            // Pictures with captions: one, a small one with a line around it, and a row.
            ("captions", |s| {
                *s = State::demo();
                s.demo_picture("![Moon|420](moon.jpg \"The moon over the Kamo, a little after nine\")\n\n![Moon|110](moon.jpg#align=center&border=1 \"The same one, from the bridge at Shijo\")\n\n![Moon](moon.jpg#xywh=percent:18,10,56,74 \"Closer\") ![Moon](moon.jpg#border=1 \"All of it, with the houses along the water and the last train on its way home\")")
            }),
            // The same looks on a page being read, and in a picture of it.
            ("captions-read", |s| {
                *s = State::demo();
                s.demo_picture("## Along the water, from the first bridge to the last one before the station\n\n![Moon|300](moon.jpg#align=center&border=1 \"The moon over the Kamo\")\n\n### Later");
                s.settings.head_tone = tones::LEVELS.into();
                s.reading = true
            }),
            ("captions-share", |s| {
                *s = State::demo();
                s.demo_picture("## Along the water\n\n![Moon|300](moon.jpg#align=center&border=1 \"The moon over the Kamo\")\n\n### Later");
                s.settings.head_tone = tones::LEVELS.into();
                s.panel = "share".into()
            }),
            ("headings", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(
                    "# Two days in Kyoto\n\nA first line.\n\n## Getting there without changing trains, and what to do on the way\n\nWords under it.\n\n### By the river\n\nMore words.\n\n#### Later\n\nThe last of them.\n\n##### Smaller\n\n###### Smallest\n",
                );
                s.settings.head_tone = tones::LEVELS.into();
                s.edit.set_caret(24)
            }),
            ("folder-search", |s| {
                *s = State::demo();
                s.demo_editor();
                s.previous = "editor".into();
                s.model.page = "finder".into();
                s.within = Some("Travel".into());
                s.deep = true;
                s.refresh()
            }),
            // A block of code, and the word that there is a new version.
            ("code", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(
                    "# Serving the page\n\nTwo lines are enough.\n\n```sh\ncd web\npython3 -m http.server\n```\n\nThen open it in a browser.\n",
                );
                s.edit.set_caret(20)
            }),
            ("update", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.demo_update()
            }),
            // For the site.
            ("shot-home", |s| *s = State::shot("home")),
            ("shot-write", |s| *s = State::shot("write")),
            ("shot-code", |s| *s = State::shot("code")),
            ("shot-row", |s| *s = State::shot("row")),
            ("shot-size", |s| *s = State::shot("size")),
            ("shot-all", |s| *s = State::shot("all")),
            ("shot-vim", |s| *s = State::shot("vim")),
            ("shot-table", |s| *s = State::shot("table")),
            ("shot-hush", |s| *s = State::shot("hush")),
            ("shot-messy", |s| *s = State::shot("messy")),
            ("shot-page", |s| *s = State::shot("page")),
            ("shot-note", |s| *s = State::shot("note")),
            ("rename", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.prompt = TextEdit::new("Kyoto after dark");
                s.prompt.set_selection(0, 16);
                s.panel = "rename".into()
            }),
            ("trash-many", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.marked = Some(s.model.notes.iter().take(6).map(|n| n.id.clone()).collect());
                s.panel = "delete".into()
            }),
            ("day", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.show_day(Some(meter::today()));
                s.selected = Some(1)
            }),
            ("soft", |s| {
                *s = State::demo();
                s.demo_editor();
                s.bare = true;
                s.edit.set_caret(60)
            }),
            ("reading", |s| {
                *s = State::demo();
                s.demo_editor();
                s.reading = true
            }),
            ("sidebar", |s| {
                *s = State::demo();
                s.settings.sidebar = true;
                s.demo_editor()
            }),
            ("library-sidebar", |s| {
                *s = State::demo();
                s.settings.sidebar = true;
                s.model.page = "all".into();
                s.refresh()
            }),
            // A note that isn't called what its heading says.
            ("named", |s| {
                *s = State::demo();
                s.demo_editor();
                let text = s
                    .edit
                    .text
                    .replacen("Kyoto after dark", "Lanterns on the river", 1);
                s.edit = TextEdit::new(text);
                s.edit.set_caret(60)
            }),
            ("full", |s| {
                *s = State::demo();
                s.demo_splits(&[&[0], &[2, 3]]);
                s.panes.full = true
            }),
            ("no-dates", |s| {
                *s = State::demo();
                s.settings.dates = false;
                s.model.page = "all".into();
                s.refresh()
            }),
            ("lists", |s| s.demo_lists(false)),
            ("folds", |s| s.demo_lists(true)),
            ("settings-colours", |s| {
                s.demo_lists(false);
                s.panel = "more".into();
                s.cursor = crate::panels::section_start(s, 3)
            }),
            ("share", |s| {
                *s = State::demo();
                s.demo_editor();
                s.panel = "share".into()
            }),
            // A picture in a theme of its own, without its art and its date.
            ("share-dressed", |s| {
                s.demo_lists(false);
                s.panel = "share".into();
                s.dress = Some("flowers".into());
                s.cuts.insert("date");
            }),
            ("splits-numbers", |s| {
                *s = State::demo();
                s.settings.lines = true;
                s.settings.relative = true;
                s.demo_splits(&[&[0], &[2, 3]]);
                s.panes.cols[0][0].wide = 1.4
            }),
            // The small window that opens a note in this tab.
            ("here", |s| {
                *s = State::demo();
                s.demo_editor();
                for i in [3, 1] {
                    let n = s.library.notes[i].clone();
                    s.open(n)
                }
                let n = s.library.notes[0].clone();
                s.open(n);
                s.previous = "editor".into();
                s.model.page = "finder".into();
                s.here = true;
                s.refresh()
            }),
            // The launcher, over home and over a note.
            ("launch", |s| {
                *s = State::demo();
                s.previous = "all".into();
                s.model.page = "finder".into();
                s.launch = true;
                s.refresh()
            }),
            ("launch-find", |s| {
                *s = State::demo();
                s.demo_editor();
                s.previous = "editor".into();
                s.model.page = "finder".into();
                s.launch = true;
                s.search = TextEdit::new("to");
                s.search.set_caret(2);
                s.model.query = "to".into();
                s.refresh()
            }),
            ("compact-sidebar", |s| {
                *s = State::demo();
                s.settings.compact = true;
                s.settings.sidebar = true;
                s.model.page = "all".into();
                s.refresh()
            }),
            // One note beside two others.
            ("splits", |s| {
                *s = State::demo();
                s.demo_splits(&[&[0], &[2, 3]])
            }),
            // Two long notes with a picture each, the cursor some way down.
            ("splits-pictures", |s| {
                *s = State::demo();
                s.settings.lines = true;
                s.demo_splits(&[&[0], &[2]]);
                let file = std::path::PathBuf::from("/sample/moon.jpg");
                s.pics.put(
                    &file,
                    false,
                    worlds::photo("railway").unwrap_or_else(sample),
                );
                for i in [0, 2] {
                    let key = (s.library.notes[i].folder.clone(), "moon.jpg".into());
                    s.found.insert(key, file.clone());
                }
                let words = "- Leetcode does polling.\n\n![A|420](moon.jpg \"Polling\")\n- Usually every *three* seconds.\n\n## Sockets\n\n| Kind | Way |\n| --- | --- |\n| Socket | Both |\n\n```rust\nlet a = 1;\n```\n\n- [ ] Try it\n";
                s.edit = TextEdit::new(words);
                for t in &mut s.tabs {
                    t.edit = TextEdit::new(words)
                }
            }),
            ("choosing", |s| {
                *s = State::demo();
                s.demo_editor();
                s.demo_choose(false)
            }),
            ("nested", |s| {
                *s = State::demo();
                s.library.folders.extend([
                    "Work/Clients".into(),
                    "Work/Ideas".into(),
                    "Work/Talks".into(),
                ]);
                s.model.page = "all".into();
                s.model.folder = "Work".into();
                s.refresh()
            }),
            ("nested-sidebar", |s| {
                *s = State::demo();
                s.library.folders.extend([
                    "Work/Clients".into(),
                    "Work/Ideas".into(),
                    "Work/Talks".into(),
                ]);
                s.model.page = "all".into();
                s.model.folder = "Work".into();
                s.settings.sidebar = true;
                s.refresh()
            }),
            ("easy", |s| {
                *s = State::demo();
                s.demo_editor();
                s.previous = "editor".into();
                s.model.page = "finder".into();
                s.easy = true;
                s.refresh();
                s.choose(2)
            }),
            ("alone", |s| {
                *s = State::demo();
                s.demo_editor();
                s.bare = true
            }),
            ("six", |s| {
                *s = State::demo();
                s.demo_splits(&[&[0, 1], &[2, 3], &[4, 5]])
            }),
            ("capture", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.capture = TextEdit::new("Ask Mei about the ferry times");
                s.capture.set_caret(29);
                s.panel = "capture".into()
            }),
            ("outline", |s| {
                *s = State::demo();
                s.demo_editor();
                s.lines = [
                    ("Kyoto after dark", 0),
                    ("Plan", 1),
                    ("Where to eat", 1),
                    ("Nishiki", 2),
                ]
                .map(|(t, depth)| lists::Item {
                    title: t.into(),
                    detail: String::new(),
                    depth,
                    act: "goto:0".into(),
                })
                .into();
                s.cursor = 1;
                s.panel = "outline".into()
            }),
            ("photos", |s| {
                *s = State::demo();
                s.library.notes.clear();
                s.model.page = "all".into();
                s.refresh();
                s.quip = lists::quip(&lists::Contents {
                    photos: 212,
                    ..Default::default()
                })
            }),
            ("framing", |s| {
                *s = State::demo();
                s.demo_editor();
                let key = s.sample_banner();
                s.settings.frames.insert(
                    key,
                    pictures::Frame {
                        x: 0.7,
                        y: 0.4,
                        zoom: 1.4,
                        height: 200.,
                    },
                );
                s.begin_framing()
            }),
            ("pictures", |s| {
                *s = State::demo();
                s.demo_editor();
                let file = std::path::PathBuf::from("/sample/moon.jpg");
                s.pics.put(&file, false, sample());
                s.found.insert(("Travel".into(), "moon.jpg".into()), file);
                s.edit = TextEdit::new(
                    "# The river at night\n\nThe lanterns came on one by one.\n\n![Moon over the river|460](moon.jpg)\n\nWe stayed until the last boat.\n\n![[moon.jpg]]\n\nA missing one stays as text: ![Gone](gone.png)\n",
                );
                s.edit.set_caret(s.edit.text.find("![Moon").unwrap());
            }),
            // A long note being read, with pictures all the way down.
            ("gallery", |s| {
                *s = State::demo();
                s.demo_editor();
                let mut text = String::from("# The river at night\n\n");
                for i in 0..30 {
                    let file = std::path::PathBuf::from(format!("/sample/{i}.jpg"));
                    s.pics.put(&file, false, sample_of(1400, 700 + i % 3 * 100));
                    s.found.insert(("Travel".into(), format!("{i}.jpg")), file);
                    text += &format!(
                        "## Part {i}\n\nThe lanterns came on one by one, and the river turned into a long ribbon of broken orange light.\n\n![Picture {i}]({i}.jpg)\n\n- A line about it\n- And another\n\n"
                    )
                }
                s.edit = TextEdit::new(text);
                s.reading = true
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
            // The sections with switches and sizes.
            ("settings-look", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.panel = "more".into();
                s.cursor = panels::section_start(s, 1)
            }),
            ("settings-write", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.panel = "more".into();
                s.cursor = panels::section_start(s, 2) + 1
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
            // Home inside a folder that is inside others.
            ("folder-deep", |s| {
                *s = State::demo();
                for f in ["Work/Clients", "Work/Clients/Old", "Work/Clients/Old/2019"] {
                    s.library.folders.push(f.into())
                }
                s.library.folders.sort();
                s.model.page = "all".into();
                s.model.folder = "Work/Clients/Old".into();
                s.refresh()
            }),
            ("folders", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.panel = "folder".into();
                s.cursor = 2
            }),
            // Asking where a new note goes, before anything is typed and after.
            ("ask", |s| {
                *s = State::demo();
                s.library.folders.push("Travel/Japan".into());
                s.demo_editor();
                s.place = "Travel".into();
                s.panel = "new-note".into()
            }),
            ("ask-typed", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.prompt = TextEdit::new("jo");
                s.prompt.set_caret(2);
                s.panel = "new-note".into()
            }),
            ("ask-folder", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.place = "Travel".into();
                s.prompt = TextEdit::new("Kyoto");
                s.prompt.set_caret(5);
                s.panel = "new-folder".into()
            }),
            // Keymaps: pressing the keys, saying what they do, the list, and the sheet with them in it.
            ("keymap-press", |s| {
                s.with_keymaps();
                s.binding = Some(binds::Draft::shown("", '*'));
                s.panel = "keymap".into()
            }),
            ("keymap-does", |s| {
                s.with_keymaps();
                s.binding = Some(binds::Draft::shown("<D-S-j>", '*'));
                s.prompt = TextEdit::new("today");
                s.prompt.set_caret(5);
                s.panel = "keymap".into()
            }),
            ("keymap-type", |s| {
                s.with_keymaps();
                s.binding = Some(binds::Draft::shown("addr", 'i'));
                s.prompt = TextEdit::new("12 Harbour Lane");
                s.prompt.set_caret(15);
                s.panel = "keymap".into()
            }),
            ("keymaps", |s| {
                s.with_keymaps();
                s.panel = "keymaps".into()
            }),
            ("keymaps-none", |s| {
                *s = State::demo();
                s.demo_editor();
                s.panel = "keymaps".into()
            }),
            ("keymaps-keys", |s| {
                s.with_keymaps();
                s.panel = "keys".into()
            }),
            ("keymaps-settings", |s| {
                s.with_keymaps();
                s.panel = "more".into();
                s.cursor = panels::section_start(s, 5)
            }),
            ("folders-find", |s| {
                *s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s.prompt = TextEdit::new("r");
                s.prompt.set_caret(1);
                s.panel = "folder".into()
            }),
            // Line numbers, and a banner with each of its lower edges.
            ("numbers", |s| {
                *s = State::demo();
                s.demo_editor();
                s.settings.lines = true
            }),
            ("numbers-table", |s| {
                *s = State::demo();
                s.demo_editor();
                s.settings.lines = true;
                s.edit = TextEdit::new(TABLES);
                s.edit.set_caret(TABLES.len() - 4)
            }),
            ("edge-fade", |s| *s = State::edge("fade")),
            ("edge-mist", |s| *s = State::edge("mist")),
            ("edge-halo", |s| *s = State::edge("halo")),
            ("edge-dots", |s| *s = State::edge("dots")),
            ("edge-blinds", |s| *s = State::edge("blinds")),
            ("edge-menu", |s| {
                *s = State::edge("fade");
                s.panel = "banner".into();
                s.cursor = 1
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
                s.sample_banner();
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
            // Tables, with the cursor somewhere else.
            ("tables", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(TABLES);
                s.edit.set_caret(TABLES.len() - 4)
            }),
            // The same with the cursor in a cell, boxes to tick and bars.
            ("grid", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(GRID);
                s.edit.set_caret(GRID.find("Walk").unwrap_or(0));
            }),
            ("grid-type", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(GRID);
                s.edit.set_caret(GRID.find("Walk").unwrap_or(0) + 4);
                s.vim.reset(false)
            }),
            ("grid-read", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(GRID);
                s.reading = true
            }),
            ("grid-light", |s| {
                *s = State::demo();
                s.settings.theme = "hush-light".into();
                s.apply_theme();
                s.demo_editor();
                s.edit = TextEdit::new(GRID);
                s.edit.set_caret(GRID.find("[62%]").unwrap_or(0));
            }),
            ("tables-read", |s| {
                *s = State::demo();
                s.demo_editor();
                s.edit = TextEdit::new(TABLES);
                s.reading = true
            }),
            ("solid-editor", |s| {
                *s = State::demo();
                s.settings.glass = false;
                s.demo_editor()
            }),
        ],
        fonts: FACES,
        families: ("Geist", "Geist Mono"),
        ..AppSpec::new("Hush", (1180., 780.), State::default, view)
    }
}

#[cfg(test)]
mod tests;
