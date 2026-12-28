//! Telescope-style pickers over a blurred page: notes (⌘K) and themes (⇧⌘T).
use super::*;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Theme {
    pub name: String,
    pub id: String,
    pub light: bool,
    pub colors: Vec<String>,
    /// The story it comes from, when it comes from one, and what it brings along: see `worlds`.
    #[serde(default)]
    pub of: String,
    #[serde(default)]
    pub weather: String,
    /// How far down its painting the part worth seeing is, from 0 to 1.
    #[serde(default)]
    pub y: Option<f32>,
    /// Its words for a saved note and one that isn't yet.
    #[serde(default)]
    pub said: Vec<String>,
    /// The end of “Five notes today”, a line for a day without any, and one for an empty folder.
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub none: String,
    #[serde(default)]
    pub quip: Vec<String>,
    /// Its emblem, as the inside of an SVG.
    #[serde(default)]
    pub icon: String,
}
pub static THEMES: LazyLock<Vec<Theme>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/themes.json")).unwrap());

/// One side of the finder.
fn pane(body: El, p: Palette) -> El {
    let c = col()
        .radius(8.)
        .border(1., p.ink.alpha(0.13))
        .fill(if p.glass { p.pop.alpha(0.9) } else { p.pop })
        .child(col().w_full().h_full().clip_rounded(8.).child(body));
    lift(
        if p.glass {
            c.backdrop_blur(BackdropBlur::new(24.).saturate(1.5))
        } else {
            c
        },
        p,
    )
}
/// A row of the results.
const TALL: f32 = 30.;
fn result(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = Some(i) == s.selected;
    let mut r = row()
        .h(TALL)
        .w_full()
        .items_center()
        .px(10.)
        .gap(6.)
        .radius(5.)
        .label(n.title.clone())
        .role("button")
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            s.act("open")
        });
    if chosen {
        r = r.fill(p.accent.alpha(if p.light { 0.12 } else { 0.16 }))
    } else {
        r = r.hover_fill(p.hover)
    }
    let spans = |text: &str, at: &[[usize; 2]]| {
        at.iter()
            .filter(|[a, b]| text.get(*a..*b).is_some())
            .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(540.))
            .collect::<Vec<_>>()
    };
    let command = n.folder == "Command";
    if command {
        r = r.child(code(":", 12., p.soft))
    }
    let title = rich(n.title.clone(), spans(&n.title, &n.hits))
        .font(font(13.5, if chosen { 560. } else { 440. }))
        .color(if chosen { p.ink } else { p.body })
        .truncate();
    r = if n.line.is_empty() {
        r.child(title.min_w(0.).grow(1.))
    } else {
        r.child(title.max_w(room * 0.5).shrink()).child(
            rich(n.line.clone(), spans(&n.line, &n.marks))
                .font(font(12., 400.))
                .color(p.soft)
                .truncate()
                .ml(6.)
                .min_w(0.)
                .flex_basis(0.)
                .grow(1.),
        )
    };
    // Where it lives, from the vault's root. The name matters more when there is little room.
    if room > 420. && !command && !n.folder.is_empty() {
        r = r.child(
            code(&n.folder, 11.5, p.soft.alpha(0.85))
                .max_w(room * 0.4)
                .ml(10.),
        )
    }
    r
}
/// The highlighted note as Neovim would show it: numbered lines, lightly coloured, wrapped.
/// A line of a note with a picture's caption in place of its text.
fn shown(line: &str) -> std::borrow::Cow<'_, str> {
    pictures::worded(line, |_| "Picture".into())
}
fn preview(n: &Note, find: Option<&regex::Regex>, p: Palette) -> El {
    let mut content = col().w_full().pt(12.).pb(16.).pl(14.).pr(18.);
    let mut fence = false;
    // Opens a few lines above the first match when searching inside notes.
    let from = find
        .and_then(|re| n.content.lines().position(|l| re.is_match(&shown(l))))
        .unwrap_or(0)
        .saturating_sub(5);
    // The gutter is as wide as its longest number.
    let last = n.content.lines().count().min(from + 240).max(10);
    let gutter = last.to_string().len() as f32 * 7. + 2.;
    for (i, line) in n.content.lines().enumerate().take(from + 240) {
        let line = &*if fence { line.into() } else { shown(line) };
        let t = line.trim_start();
        if t.starts_with("```") {
            fence = !fence;
        }
        let (c, weight) = if t.starts_with("```") || fence {
            (p.match_color, 400.)
        } else if t.starts_with('#') {
            (p.ink, 650.)
        } else if t.starts_with('>') {
            (p.soft, 400.)
        } else {
            (p.body, 400.)
        };
        if i < from {
            continue;
        }
        let spans = find.map_or(vec![], |re| {
            re.find_iter(line)
                .map(|m| {
                    Span::new(m.start(), m.end())
                        .bg(p.match_color.alpha(0.3), 1.)
                        .color(p.ink)
                })
                .collect()
        });
        content = content.child(
            row()
                .w_full()
                .gap(16.)
                .child(
                    text((i + 1).to_string())
                        .font(mono(11., 400.))
                        .color(p.soft.alpha(0.55))
                        .align(rune::Align::End)
                        .w(gutter)
                        .pt(2.),
                )
                .child(
                    rich(
                        if line.is_empty() {
                            " ".to_owned()
                        } else {
                            line.to_owned()
                        },
                        spans,
                    )
                    .font(tok::TextStyle {
                        line_height: 20.,
                        ..font(13., weight)
                    })
                    .color(c)
                    .wrap_anywhere()
                    .grow(1.)
                    .min_w(0.),
                ),
        );
    }
    col()
        .key(format!("preview-{}", n.id))
        .w_full()
        .h_full()
        .min_h(0.)
        .child(content)
        .scroll(ScrollSpec::default())
}
/// What was found, or the offer to start it.
fn results(s: &State, room: f32, p: Palette) -> El {
    let m = &s.model;
    let command = m.query.starts_with('>');
    if m.notes.is_empty() {
        let q = m.query.trim();
        col()
            .w_full()
            .grow(1.)
            .center()
            .gap(8.)
            .pb(20.)
            .child(code(
                if command {
                    "no matching command"
                } else {
                    "no note by that name"
                },
                12.5,
                p.soft,
            ))
            .child(if command || q.is_empty() {
                el()
            } else {
                button(
                    row()
                        .gap(8.)
                        .items_center()
                        .child(label(format!("Create “{q}”"), 13., 560., p.accent))
                        .child(keycap("↵", p)),
                    "create",
                    "Create note",
                    p,
                )
            })
    } else {
        col()
            .key("matches")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .px(6.)
            .py(6.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        m.notes.len(),
                        TALL,
                        |_: &State, i| format!("match-{i}").into(),
                        move |s: &State, i| result(s, i, room, p),
                    ),
            )
    }
}
pub fn press(k: &str, what: &str, p: Palette) -> El {
    row()
        .gap(7.)
        .items_center()
        .child(chord(k, 11., p.body))
        .child(code(what, 11.5, p.soft))
}
/// What an empty pane shows: a line to type in and the notes, set like a page and not like a window.
pub fn chooser(s: &State, p: Palette, w: f32, h: f32) -> El {
    let gutter = if w < 420. { 18. } else { 40. };
    let room = (w - gutter * 2.).min(520.);
    let field = crate::library::query(s, "query", "Open a note here", 16., p);
    let mut keys = row().h(34.).w_full().px(10.).gap(18.).items_center();
    keys = if s.easy {
        keys.child(press("j k", "move", p))
            .child(press("i", "type", p))
    } else {
        keys.child(press("↵", "open", p))
            .child(press("⌘N", "new", p))
    };
    if room > 280. {
        keys = keys.child(press("esc", "close", p))
    }
    row().key("chooser").size(w, h).justify_center().child(
        col()
            .w(room)
            .h_full()
            .pt(if h < 260. { 14. } else { 26. })
            .child(
                row()
                    .w_full()
                    .h(40.)
                    .px(10.)
                    .gap(10.)
                    .items_center()
                    .child(crate::library::sigil(s, p))
                    .child(field.h(21.2))
                    .child(crate::library::inside(s, p)),
            )
            .child(el().w_full().h(1.).fill(p.line))
            .child(results(s, room, p))
            .child(keys),
    )
}
/// A line of the small window, set like one on home: what it is, its name, and where or when.
fn glance(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = Some(i) == s.selected;
    let command = n.folder == "Command";
    let mark = |text: &str, at: &[[usize; 2]]| {
        at.iter()
            .filter(|[a, b]| text.get(*a..*b).is_some())
            .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(540.))
            .collect::<Vec<_>>()
    };
    let mut r = row()
        .h(TALL)
        .w_full()
        .items_center()
        .px(10.)
        .gap(10.)
        .radius(6.)
        .label(n.title.clone())
        .role("button")
        .hover_fill(p.hover)
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            s.act("open")
        });
    if chosen {
        r = r.fill(p.accent.alpha(if p.light { 0.13 } else { 0.17 }))
    }
    let title = rich(n.title.clone(), mark(&n.title, &n.hits))
        .font(font(13.5, if chosen { 540. } else { 460. }))
        .color(if chosen { p.ink } else { p.body })
        .truncate();
    if !n.line.is_empty() {
        return r.child(title.max_w(room * 0.45).shrink()).child(
            rich(n.line.clone(), mark(&n.line, &n.marks))
                .font(font(12.5, 400.))
                .color(p.soft)
                .truncate()
                .min_w(0.)
                .flex_basis(0.)
                .grow(1.),
        );
    }
    r = r.child(title.min_w(0.).grow(1.));
    // Among notes a command says that it is one. In a list of them that goes without saying.
    let place = if command && s.model.query.starts_with('>') {
        ""
    } else {
        n.folder.as_str()
    };
    if place.is_empty() {
        return r;
    }
    r.child(label(place, 12.5, 400., p.soft).max_w(room * 0.42))
}
/// The small window over the page: a line to type in and a plain list, no larger than they need to be.
/// ⌘O brings it up over the open note's pane, for another note in that tab. ⌘0 brings it up over any
/// page, and there it finds commands as well.
pub fn here(s: &State, base: El, p: Palette, (w, h): (f32, f32), bar: f32) -> El {
    const LINE: f32 = 44.;
    const FOOT: f32 = 32.;
    let m = &s.model;
    let any = s.launch;
    // Over the pane it opens in, or the whole window.
    let left = if s.framed(w) && !any {
        sidebar::WIDE
    } else {
        0.
    };
    let (pw, ph) = (w - left, h - bar - editor::LOW);
    let [x, y, pw, ph] = s
        .panes
        .rects(pw, ph)
        .into_iter()
        .find(|r| r.1 && !any)
        .map_or([0., 0., pw, ph], |r| r.2);
    let width = if any { 520f32 } else { 460. }.min(pw - 24.).max(220.);
    let rows = m.notes.len().clamp(1, 8) as f32;
    let list = (rows * TALL + 12.).min(ph - LINE - FOOT - 24.).max(TALL);
    let high = LINE + list + FOOT + 2.;
    let top = bar + y + ((ph - high) * 0.32).max(12.);
    let rule = || el().w_full().h(1.).fill(p.line);
    let ask = if m.query.starts_with('>') {
        "Command"
    } else if any {
        "Open a note or run a command"
    } else {
        "Open in this tab"
    };
    let head = row()
        .h(LINE)
        .w_full()
        .pl(16.)
        .pr(11.)
        .gap(10.)
        .items_center()
        .child(crate::library::sigil(s, p))
        .children(place(s, p))
        .child(crate::library::query(s, "query", ask, 14., p).h(18.5))
        .child(crate::library::inside(s, p));
    let body = if m.notes.is_empty() {
        let q = m.query.trim();
        let sorry = |words: &str| {
            row()
                .w_full()
                .h(list)
                .center()
                .child(code(words, 12.5, p.soft))
        };
        if q.is_empty() || q.starts_with('>') {
            sorry(if q.is_empty() {
                "No other notes yet"
            } else {
                "No such command"
            })
        } else {
            row().w_full().h(list).center().child(button(
                row()
                    .gap(9.)
                    .items_center()
                    .child(label(format!("Start “{q}”"), 13.5, 520., p.ink).max_w(width * 0.6))
                    .child(chord("↵", 12., p.soft)),
                "create",
                "Create note",
                p,
            ))
        }
    } else {
        col()
            .key("matches")
            .w_full()
            .h(list)
            .padding(6.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        m.notes.len(),
                        TALL,
                        |_: &State, i| format!("match-{i}").into(),
                        move |s: &State, i| glance(s, i, width, p),
                    ),
            )
    };
    let mut keys = row().h(FOOT).w_full().px(16.).gap(16.).items_center();
    let over = s.base() == "editor";
    keys = keys.child(press("↵", if any { "open" } else { "this tab" }, p));
    if width > 300. {
        keys = match (any, over) {
            (true, true) => keys.child(press("⌘↵", "this tab", p)),
            (true, false) => keys,
            _ => keys.child(press("⌘↵", "new tab", p)),
        }
    }
    if any && width > 400. {
        keys = keys.child(press("⌘N", "new", p))
    }
    keys = keys.child(space()).child(press("esc", "close", p));
    let card = col()
        .key("here")
        .absolute(left + x + (pw - width) * 0.5, top)
        .w(width)
        .radius(12.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .backdrop_blur(BackdropBlur::new(26.).saturate(1.5))
        .fill(p.pop.alpha(if p.glass { 0.82 } else { 0.95 }))
        .border(1., p.accent.mix(p.ink, 0.6).alpha(0.16))
        .child(head)
        .child(rule())
        .child(body)
        .child(rule())
        .child(keys);
    // The page stays in view, a step back.
    let veil = dim(p, "close")
        .backdrop_blur(BackdropBlur::new(0.))
        .fill(p.bg.alpha(0.45));
    base.child(veil).child(lift(card, p))
}
/// The folder that is searched, when it is only one. A press looks everywhere again.
fn place(s: &State, p: Palette) -> Option<El> {
    let at = s.within.as_deref()?;
    let name = match at.rsplit('/').next() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => s.vault_name(),
    };
    Some(
        row()
            .key("within")
            .role("button")
            .label(format!("Only in {name}"))
            .help(airy("Search everywhere  ⌥⌘K"))
            .h(22.)
            .px(8.)
            .gap(6.)
            .radius(6.)
            .items_center()
            .fill(p.accent.alpha(0.14))
            .hover_fill(p.accent.alpha(0.2))
            .on_press(|s: &mut State| s.act("near"))
            .child(icon(&FOLDER, 12.).color(p.accent))
            .child(label(name, 12., 500., p.ink).max_w(150.)),
    )
}
pub fn notes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let m = &s.model;
    let command = m.query.starts_with('>');
    // Centred both ways, keys included.
    let width = (w - 48.).min(940.);
    let height = (h - 170.).clamp(240., 580.);
    let y = ((h - height - 32.) * 0.5).max(46.);
    let show = m.preview && width > 700. && !m.notes.is_empty() && !command;
    let left = if show { (width * 0.62).round() } else { width };
    let total = s.within_count();
    let count = if command {
        format!("{}", m.notes.len())
    } else {
        format!("{}/{}", m.notes.len(), total)
    };
    let placeholder = if command {
        "command…"
    } else if s.deep {
        "name or text…"
    } else {
        "note name…"
    };
    let field = crate::library::query(s, "query", placeholder, 13., p);
    let prompt = row()
        .h(42.)
        .w_full()
        .pl(16.)
        .pr(10.)
        .gap(9.)
        .items_center()
        .child(crate::library::sigil(s, p))
        .children(place(s, p))
        .child(field.h(17.2))
        .child(code(count, 11., p.soft))
        .child(crate::library::inside(s, p))
        .child(
            button(
                icon(&SPLIT, 15.).color(if m.preview { p.accent } else { p.soft }),
                "split",
                "Toggle preview  ⌘\\",
                p,
            )
            .h(22.)
            .px(5.),
        );
    let list = results(s, left, p);
    let found = pane(
        col()
            .w_full()
            .h_full()
            .child(prompt)
            .child(el().w_full().h(1.).fill(p.line))
            .child(list),
        p,
    )
    .w(left)
    .h_full();
    let mut panes = row().w_full().h(height).gap(10.).child(found);
    if show && let Some(n) = s.selected.and_then(|i| m.notes.get(i)) {
        let find = (s.deep && !n.line.is_empty())
            .then(|| {
                regex::RegexBuilder::new(&regex::escape(m.query.trim()))
                    .case_insensitive(true)
                    .build()
                    .ok()
            })
            .flatten();
        let file = n.id.rsplit('/').next().unwrap_or(&n.id).to_owned();
        panes = panes.child(
            pane(
                col()
                    .w_full()
                    .h_full()
                    .child(
                        row()
                            .h(42.)
                            .w_full()
                            .px(16.)
                            .gap(12.)
                            .items_center()
                            .child(label(file, 13., 520., p.ink).grow(1.).min_w(0.))
                            .child(code(
                                format!("{} words", n.content.split_whitespace().count()),
                                11.5,
                                p.soft,
                            )),
                    )
                    .child(el().w_full().h(1.).fill(p.line))
                    .child(preview(n, find.as_ref(), p).grow(1.)),
                p,
            )
            .grow(1.)
            .min_w(0.)
            .h_full(),
        )
    }
    // On a ground of its own, so what is behind never runs through it.
    let mut keys = row()
        .h(30.)
        .px(16.)
        .radius(6.)
        .fill(p.pop)
        .border(1., p.line)
        .items_center()
        .gap(20.)
        .child(if s.easy {
            press("j k", "move", p)
        } else {
            press("↑↓", "move", p)
        })
        .child(press("↵", if command { "run" } else { "open" }, p));
    if s.easy {
        keys = keys
            .child(press("g G", "ends", p))
            .child(press("i", "type", p))
    } else {
        if s.settings.vim && width > 460. {
            keys = match s.keymaps.escape() {
                Some(k) => keys.child(press(&k, "Normal", p)),
                None => keys,
            }
        }
        if !command {
            let other = if s.deep { "names only" } else { "inside notes" };
            keys = keys.child(press("⇧⌘K", other, p));
            if width > 780. && s.near_folder().is_some() {
                let other = if s.within.is_some() {
                    "everywhere"
                } else {
                    "this folder"
                };
                keys = keys.child(press("⌥⌘K", other, p))
            }
            if width > 640. {
                keys = keys
                    .child(press("⌘N", "create", p))
                    .child(press("⌘P", "pin", p))
                    .child(press("⇧⌘P", "commands", p))
            }
        }
    }
    keys = keys.child(press("esc", "close", p));
    let panel = col()
        .key("finder")
        .absolute((w - width) * 0.5, y)
        .w(width)
        .gap(12.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .child(panes)
        .child(row().w_full().justify_center().child(keys));
    base.child(still(p, "close")).child(panel)
}

fn kind(t: &Theme) -> &'static str {
    match (t.of.is_empty(), t.light) {
        (false, _) => "Stories",
        (_, true) => "Light",
        _ => "Dark",
    }
}
/// Themes for the picker. With no query: the current theme, then dark, light, and those from stories,
/// which answer to the story's name as well.
pub fn theme_matches(q: &str, current: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        let now = THEMES.iter().position(|t| t.id == current);
        let mut out: Vec<usize> = now.into_iter().collect();
        for group in ["Dark", "Light", "Stories"] {
            out.extend((0..THEMES.len()).filter(|&i| kind(&THEMES[i]) == group && Some(i) != now))
        }
        return out;
    }
    let mut found: Vec<(i32, usize)> = THEMES
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let kind = kind(t).to_lowercase();
            workspace::fuzzy(&t.name, &q)
                .map(|x| x.0)
                .max(workspace::fuzzy(&t.of, &q).map(|x| x.0))
                .or_else(|| kind.starts_with(&q).then_some(1))
                .map(|score| (score, i))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|x| x.1).collect()
}
/// The app's mark on a chip of the theme's page, a bar for each of its colours.
fn strip(t: &'static Theme, p: Palette) -> El {
    let tone = |i: usize| hex(&t.colors[i]).unwrap();
    if let Some(px) = worlds::thumb(t) {
        return el()
            .size(44., 24.)
            .radius(4.)
            .pixels_fit(&px, rune::SurfaceFit::Fill);
    }
    row()
        .size(44., 24.)
        .radius(4.)
        .center()
        .fill(tone(0))
        .border(1., p.ink.alpha(0.14))
        .child(crate::meter::bars(12., [4, 5, 2, 6, 4].map(tone)))
}
/// A font family the picker offers.
pub struct Face {
    pub name: String,
    pub bundled: bool,
}
/// The families that come with the app.
pub const BUNDLED: [&str; 9] = [
    "Geist",
    "Inter",
    "Host Grotesk",
    "Instrument Sans",
    "Figtree",
    "Hanken Grotesk",
    "Onest",
    "Manrope",
    "DM Sans",
];
/// Bundled families first, then everything installed that can set text. Listing what is installed
/// takes a while, so nothing on the way to the first page may ask for this.
pub static FONTS: LazyLock<Vec<Face>> = LazyLock::new(|| {
    let mut all: Vec<Face> = BUNDLED
        .map(|name| Face {
            name: name.into(),
            bundled: true,
        })
        .into();
    const SKIP: &[&str] = &[
        "emoji",
        "symbol",
        "dingbat",
        "webdings",
        "wingdings",
        "ornament",
        "braille",
        "resort",
        "icons",
    ];
    for f in rune::text::installed_families() {
        let name = f.name().to_lowercase();
        // One width for every letter suits code, and code has a face of its own.
        if !f.monospace()
            && !SKIP.iter().any(|x| name.contains(x))
            && !all.iter().any(|x| x.name.to_lowercase() == name)
        {
            all.push(Face {
                name: f.name().into(),
                bundled: false,
            })
        }
    }
    all
});
/// The text and code families for a chosen font.
pub fn families(name: &str) -> (String, String) {
    (
        format!("\"{}\", \"Geist\"", name.replace('"', "")),
        "Geist Mono".into(),
    )
}
/// Fonts for the picker. With no query: the current font, the bundled ones, then installed.
pub fn font_matches(q: &str, current: &str) -> Vec<&'static Face> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        let (now, rest): (Vec<_>, Vec<_>) = FONTS.iter().partition(|f| f.name == current);
        return now.into_iter().chain(rest).collect();
    }
    let mut found: Vec<_> = FONTS
        .iter()
        .filter_map(|f| {
            workspace::fuzzy(&f.name, &q)
                .map(|x| x.0)
                .map(|score| (score, f))
        })
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    found.into_iter().map(|x| x.1).collect()
}
/// One picker row: a group heading when it starts a group, then `body`.
fn choice(
    s: &State,
    i: usize,
    head: Option<&str>,
    name: &str,
    saved: bool,
    body: El,
    p: Palette,
) -> El {
    let chosen = i == s.pick;
    let mut r = row()
        .key(format!("pick-{i}"))
        .h(34.)
        .w_full()
        .px(10.)
        .gap(12.)
        .radius(4.)
        .items_center()
        .role("button")
        .label(name.to_owned())
        .on_press(move |s: &mut State| {
            s.pick = i;
            let act = format!("{}-apply", s.panel);
            s.act(&act)
        });
    r = if chosen {
        r.fill(p.accent.alpha(if p.light { 0.12 } else { 0.15 }))
    } else {
        r.hover_fill(p.hover)
    };
    r = r.child(body.grow(1.).min_w(0.));
    if saved {
        r = r.child(icon(&CHECK, 15.).color(p.accent))
    }
    let mut block = col().w_full();
    if let Some(head) = head {
        block = block.child(
            row()
                .h(30.)
                .w_full()
                .px(10.)
                .pt(8.)
                .items_center()
                .child(eyebrow(head, p)),
        )
    }
    block.child(r)
}
/// The centred sheet both pickers share: a query line, a list, and its keys.
fn picker(
    s: &State,
    base: El,
    (sym, ask, count): (&'static Icon, &'static str, String),
    rows: usize,
    make: impl Fn(&State, usize) -> El + 'static,
    p: Palette,
    (w, h): (f32, f32),
) -> El {
    let width = 480f32.min(w - 40.);
    let grouped = s.pick_query.text.trim().is_empty();
    let natural = rows.clamp(1, 11) as f32 * 34. + if grouped { 120. } else { 0. } + 12.;
    let list_h = natural.min(h - 200.);
    let y = ((h - list_h - 94.) * 0.5).max(48.);
    let field = text_input(&s.pick_query, font(15., 440.))
        .label(ask)
        .autofocus()
        .single_line()
        .placeholder(ask, p.soft.alpha(0.8))
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(s.settings.blink)
        .on_edit(|s: &mut State| &mut s.pick_query)
        .on_input_key(workspace::keys)
        .on_input_change(|s: &mut State, tx| {
            s.pick = 0;
            s.preview_pick();
            tx.instant();
            tx.scroll_into_view("pk-0")
        })
        .on_submit(|s: &mut State, _| {
            let act = format!("{}-apply", s.panel);
            s.act(&act)
        });
    let list = if rows == 0 {
        row()
            .h(46.)
            .w_full()
            .center()
            .child(label("Nothing by that name", 13., 460., p.soft))
    } else {
        col().w_full().px(6.).py(6.).child(
            col()
                .w_full()
                .growth(rune::GrowthSpec::default())
                .virtual_rows(rows, 34., |_: &State, i| format!("pk-{i}").into(), make),
        )
    };
    let panel = lift(
        glass(
            col()
                .key(format!("dialog-{}", s.panel))
                .absolute((w - width) * 0.5, y)
                .w(width)
                .radius(10.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(
                    row()
                        .h(52.)
                        .w_full()
                        .px(16.)
                        .gap(12.)
                        .items_center()
                        .child(icon(sym, 17.).color(p.accent))
                        .child(field.key("pick-query").grow(1.).h(24.))
                        .child(code(count, 11.5, p.soft)),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    col()
                        .key("pick-list")
                        .w_full()
                        .h(list_h)
                        .scroll(ScrollSpec::default())
                        .child(list),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    row()
                        .h(40.)
                        .w_full()
                        .px(14.)
                        .gap(16.)
                        .items_center()
                        .child(hint(&["↑", "↓"], "Preview", p))
                        .child(hint(&["↵"], "Apply", p))
                        .child(space())
                        .child(hint(&["esc"], "Revert", p)),
                ),
            p,
            0.84,
        ),
        p,
    );
    base.child(still(p, "close")).child(panel)
}
fn pick_label(name: &str, chosen: bool, p: Palette) -> El {
    label(
        name,
        13.5,
        if chosen { 600. } else { 460. },
        if chosen { p.ink } else { p.body },
    )
}
pub fn themes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let list = theme_matches(&s.pick_query.text, &s.settings.theme);
    let grouped = s.pick_query.text.trim().is_empty();
    let count = format!("{}/{}", list.len(), THEMES.len());
    let n = list.len();
    let make = move |s: &State, i: usize| {
        let t = &THEMES[list[i]];
        let head = match i {
            _ if !grouped => None,
            0 => Some("Current"),
            1 => Some(kind(t)),
            _ => (kind(&THEMES[list[i - 1]]) != kind(t)).then(|| kind(t)),
        };
        let body = row()
            .items_center()
            .gap(12.)
            .child(strip(t, p))
            .child(pick_label(&t.name, i == s.pick, p).grow(1.).min_w(0.))
            .child(code(t.of.clone(), 12., p.soft));
        choice(s, i, head, &t.name, s.settings.theme == t.id, body, p)
    };
    picker(s, base, (&THEME, "Theme…", count), n, make, p, (w, h))
}
pub fn fonts(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let list = font_matches(&s.pick_query.text, &s.settings.font);
    let grouped = s.pick_query.text.trim().is_empty();
    let count = format!("{}/{}", list.len(), FONTS.len());
    let n = list.len();
    let make = move |s: &State, i: usize| {
        let f = list[i];
        let kind = |f: &Face| if f.bundled { "Bundled" } else { "Installed" };
        let head = match i {
            _ if !grouped => None,
            0 => Some("Current"),
            1 => Some(kind(f)),
            _ => (list[i - 1].bundled != f.bundled).then(|| kind(f)),
        };
        // Every name is set in its own face.
        let body = row().items_center().gap(12.).child(
            pick_label(&f.name, i == s.pick, p)
                .span_family(0..f.name.len(), f.name.as_str())
                .grow(1.)
                .min_w(0.),
        );
        choice(s, i, head, &f.name, s.settings.font == f.name, body, p)
    };
    picker(s, base, (&TYPE, "Font…", count), n, make, p, (w, h))
}
