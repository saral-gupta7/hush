//! Home. By day, the whole day as one sky with a light for each note, a search line and the notes.
//! Or a hanging scroll, with large titles beside it.
use super::*;

/// Text with the matched letters picked out.
fn marked(text: &str, at: &[[usize; 2]], size: f32, weight: f32, c: Color, p: Palette) -> El {
    let spans = at
        .iter()
        .filter(|[a, b]| text.get(*a..*b).is_some())
        .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(700.))
        .collect();
    rich(text.to_owned(), spans)
        .font(font(size, weight))
        .color(c)
        .truncate()
}
fn press(e: El, i: usize) -> El {
    e.role("button").on_press(move |s: &mut State| {
        s.selected = Some(i);
        s.act("open")
    })
}
/// A note's own line on the home page, and the space text keeps from the edge of a highlight.
const TALL: f32 = 38.;
const INSET: f32 = 12.;
/// When a note was last touched, the way a person would put it.
fn when(n: &Note) -> String {
    match n.group.as_str() {
        "Yesterday" => "Yesterday".into(),
        _ => n.date.replace(" AM", " am").replace(" PM", " pm"),
    }
}
/// One note per line: when, its title, the start of its text, and its folder.
fn entry(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = s.selected == Some(i);
    let command = n.folder == "Command";
    // Hover is a quiet fill. The keyboard cursor is a stronger one and never follows the pointer.
    let mut line = press(
        row()
            .key(format!("row-{i}"))
            .w_full()
            .h(TALL)
            .items_center()
            .px(INSET)
            .gap(14.)
            .radius(6.)
            .hover_fill(p.hover)
            .label(n.title.clone()),
        i,
    );
    if chosen {
        line = line.fill(p.ink.alpha(if p.light { 0.055 } else { 0.07 }))
    }
    let wide = room > 560.;
    if !command {
        line = line.child(code(when(n), 13., p.soft).w(if room > 420. { 72. } else { 64. }))
    }
    let title = marked(&n.title, &n.hits, 14., 540., p.ink, p);
    let (more, at) = if s.finding {
        (&n.line, n.marks.as_slice())
    } else {
        (&n.excerpt, [].as_slice())
    };
    line = if more.is_empty() || !wide && !s.finding {
        line.child(title.grow(1.).min_w(0.))
    } else {
        line.child(title.max_w(room * 0.46).shrink()).child(
            marked(more, at, 13.5, 400., p.soft.alpha(0.9), p)
                .grow(1.)
                .flex_basis(0.)
                .min_w(0.),
        )
    };
    let folder = n.folder.rsplit('/').next().unwrap_or("");
    if wide && !command && !folder.is_empty() && s.model.folder.is_empty() {
        line = line.child(code(folder, 13., p.soft.alpha(0.8)).max_w(140.))
    }
    if n.pinned {
        line = line.child(icon(&PIN, 12.).color(p.soft).label("Pinned"))
    }
    // A little air between pinned notes, today and the days before.
    let new = i > 0 && !s.finding && s.model.notes[i - 1].group != n.group;
    col().w_full().pt(if new { 16. } else { 0. }).child(line)
}
/// Switches searching inside notes on and off, beside the query.
pub fn inside(s: &State, p: Palette) -> El {
    let on = s.settings.inside;
    let mut b = button(
        icon(&INSIDE, 14.).color(if on { p.accent } else { p.soft }),
        "inside",
        "Search inside notes  ⇧⌘K",
        p,
    )
    .h(22.)
    .px(5.)
    .radius(4.);
    if on {
        b = b.fill(p.accent.alpha(0.16))
    }
    b
}
/// The query field, shared by home and the finder.
pub fn query(s: &State, key: &'static str, hint: &str, size: f32, p: Palette) -> El {
    text_input(&s.search, font(size, 440.))
        .label("Find a note")
        .key(key)
        .autofocus()
        .single_line()
        .placeholder(hint.to_owned(), p.soft.alpha(0.8))
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(false)
        .on_edit(|s: &mut State| &mut s.search)
        .on_input_key(workspace::keys)
        .on_input_change(|s: &mut State, tx| {
            s.model.query = s.search.text.clone();
            s.refresh();
            tx.instant();
            if s.selected.is_some() {
                tx.scroll_into_view(if s.finding { "entry-0" } else { "match-0" })
            }
        })
        .on_submit(|s: &mut State, _| s.act("open"))
        .grow(1.)
        .min_w(0.)
}
/// The search line: the way into every note, and into a new one.
fn search(s: &State, p: Palette, size: f32) -> El {
    let line = row()
        .key("find")
        .w_full()
        .h(46.)
        .px(INSET)
        .gap(12.)
        .items_center()
        .child(
            el().pin(Some(0.), None, Some(0.), Some(0.))
                .h(1.)
                .fill(if s.finding {
                    p.accent.alpha(0.6)
                } else {
                    p.ink.alpha(0.12)
                }),
        );
    if !s.finding {
        return line
            .role("button")
            .label("Find a note")
            .on_press(|s: &mut State| s.act("find"))
            .child(
                label("Find or start a note", size, 420., p.soft)
                    .grow(1.)
                    .min_w(0.),
            )
            .child(chord("⌘K", 12., p.soft));
    }
    let count = if s.model.query.starts_with('>') {
        s.model.notes.len().to_string()
    } else {
        format!("{} of {}", s.model.notes.len(), s.library.notes.len())
    };
    line.child(query(s, "home-query", "Find or start a note", size, p).h(size * 1.32))
        .child(code(count, 12., p.soft))
        .child(inside(s, p))
}
/// A picture across the top of a page, melting into it at the foot. `note` is true over a note.
pub fn banner(s: &State, id: &str, w: f32, h: f32, p: Palette, note: bool) -> Option<El> {
    let px = s.banner(id)?;
    let key = if note {
        s.current.as_ref().map(|n| s.note_key(&n.id))
    } else {
        Some(pictures::HOME.to_owned())
    }?;
    let moving = s.framing.as_ref().is_some_and(|f| f.key == key);
    let own = id.starts_with("file:");
    // The living picture ends in the page's own colour, so it is cropped from the foot.
    let live = !own && (id == day::OWN || s.living() && !ART.iter().any(|a| a.0 == id));
    let frame = s.settings.frames.get(&key).copied();
    let holder = el().key("banner").absolute(0., 0.).size(w, h);
    let fade = if p.light { 0.6 } else { 0.5 };
    let art = match frame {
        _ if own || frame.is_some() => pictures::crop(&px, frame.unwrap_or_default(), w, h),
        _ => {
            let e = el().size(w, h).pixels_fit(&px, rune::SurfaceFit::Fill);
            if live {
                e.surface_anchor(rune::Align::Center, rune::Align::Start)
            } else {
                e
            }
        }
    };
    Some(if moving {
        holder.child(art).child(pictures::framing(s, &px, w, h, p))
    } else {
        holder.child(art.mask_fade_y(0., fade))
    })
}
/// A number between 0 and 1 that is always the same for the same note.
fn chance(id: &str) -> f32 {
    let h = id.bytes().fold(0xcbf2_9ce4u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    });
    ((h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d) >> 8) as f32 / 16_777_216.
}
/// Lights shown in the sky at most.
const LIGHTS: usize = 150;
/// Every recent note as a light at the hour it was written, and a line where the day has got to.
fn lights(s: &State, w: f32, tall: f32, bar: f32, p: Palette) -> El {
    let mut sky = el().key("lights").absolute(0., 0.).size(w, tall);
    // A painting can be pale or busy where the living sky never is, so names there get a backing.
    let id = s.settings.banner.as_str();
    let painted = !s.living() || id.starts_with("file:") || ART.iter().any(|a| a.0 == id);
    let white = if painted {
        p.ink
    } else {
        hex("#ffffff").unwrap()
    };
    let (from, to) = ((bar + 12.).max(tall * 0.16), tall * 0.45);
    let spot = |n: &Note| {
        (
            (n.hour / 24. * w).clamp(8., w - 8.),
            from + chance(&n.id) * (to - from),
        )
    };
    // The chosen light carries its name, on the side with more room. A narrow sky has none.
    let named = s
        .selected
        .and_then(|i| s.model.notes.get(i))
        .filter(|n| w >= 560. && !n.written.is_empty())
        .map(|n| {
            let (x, y) = spot(n);
            let long = (n.title.chars().count() as f32 * 7.2).min(240.) + 22.;
            (
                n,
                x,
                y,
                if x > w * 0.5 {
                    x - long..x - 8.
                } else {
                    x + 8.0..x + long
                },
            )
        });
    for (i, n) in s.model.notes.iter().enumerate().take(LIGHTS) {
        if n.written.is_empty() {
            continue;
        }
        let (x, y) = spot(n);
        let on = s.selected == Some(i);
        // Lights behind the name step back for it.
        let behind = named
            .as_ref()
            .is_some_and(|(_, _, at, across)| across.contains(&x) && (y - at).abs() < 14.);
        if behind && !on {
            continue;
        }
        let near = n.group == "Today" || n.group == "Pinned";
        let r = if on || near { 7. } else { 4. };
        // A wider target than what is drawn.
        sky = sky.child(press(
            row()
                .key(format!("light-{i}"))
                .absolute(x - 9., y - 9.)
                .size(18., 18.)
                .center()
                .label(n.title.clone())
                .help(format!("{}\n{}", n.title, n.written))
                .press_scale(0.9)
                .hover_group()
                .child(
                    el().absolute(9. - r * 0.5 - 4., 9. - r * 0.5 - 4.)
                        .size(r + 8., r + 8.)
                        .radius(r)
                        .fill(white.alpha(0.24))
                        .group_opacity(if on { 1. } else { 0. }, 1.),
                )
                .child(
                    el().size(r, r)
                        .radius(r * 0.5)
                        .fill(white.alpha(if on || near { 0.96 } else { 0.62 })),
                ),
            i,
        ))
    }
    // Names lie on the side with more room, and stay clear of the pointer.
    let name = |text: &str, x: f32, y: f32, c: Color| {
        let left = x > w * 0.5;
        let e = row().h(18.).w(240.).items_center().inert();
        let mut words = label(text, 12.5, 480., c);
        if painted {
            words = words.px(5.).radius(4.).fill(p.bg.alpha(0.6))
        }
        if left {
            e.absolute(x - 252., y - 9.).justify_end().child(words)
        } else {
            e.absolute(x + 12., y - 9.).child(words)
        }
    };
    if let Some((n, x, y, _)) = named {
        sky = sky.child(name(&n.title, x, y, white))
    }
    let x = (s.hour() / 24. * w).clamp(1., w - 1.);
    let foot = tall * 0.6;
    sky.child(
        el().key("now")
            .absolute(x, 0.)
            .size(1., foot)
            .inert()
            .linear_gradient(
                std::f32::consts::PI,
                [(0., white.alpha(0.)), (1., white.alpha(0.75))],
            ),
    )
    .child(name("now", x, foot - 10., white.alpha(0.9)))
}
/// The hours along the foot of the day.
fn hours(w: f32, y: f32, p: Palette) -> El {
    let mut r = row().absolute(0., y).w(w).px(24.).justify_between().inert();
    for name in ["midnight", "6", "noon", "6", "midnight"] {
        r = r.child(code(name, 11.5, p.soft))
    }
    r
}
/// The title over the notes: today, or the folder on show, and a word about its size.
fn title(s: &State, room: f32) -> (String, String) {
    let m = &s.model;
    if !m.folder.is_empty() {
        let n = s.shown();
        let name = m.folder.rsplit('/').next().unwrap_or(&m.folder);
        let many = if n == 1 { "" } else { "s" };
        return (name.to_owned(), format!("{n} note{many}"));
    }
    let day = if room > 460. {
        "%A, %-d %B"
    } else {
        "%a, %-d %b"
    };
    let today = chrono::Local::now().date_naive();
    let made = |n: &&Note| {
        n.modified
            .is_some_and(|t| chrono::DateTime::<chrono::Local>::from(t).date_naive() == today)
    };
    let n = if s.demo {
        s.library.notes.len().min(5)
    } else {
        s.library.notes.iter().filter(made).count()
    };
    (
        chrono::Local::now().format(day).to_string(),
        lists::tally(n),
    )
}
impl State {
    /// How many notes the folder on show holds.
    fn shown(&self) -> usize {
        self.library
            .notes
            .iter()
            .filter(|n| std::path::Path::new(&n.folder).starts_with(&self.model.folder))
            .count()
    }
}
/// What stands in for the list when there is nothing in it.
fn nothing(s: &State, room: f32, p: Palette) -> El {
    let middle = col().key("empty").w_full().grow(1.).items_center();
    if s.loading {
        return middle
            .justify_center()
            .child(label("Opening notes…", 13.5, 440., p.soft));
    }
    if s.finding {
        let q = s.model.query.trim();
        if q.starts_with('>') {
            return middle
                .pt(40.)
                .child(label("No such command", 13.5, 440., p.soft));
        }
        return middle.pt(40.).gap(12.).child(button(
            row()
                .gap(10.)
                .items_center()
                .child(label(format!("Start “{q}”"), 14., 520., p.ink).max_w(room * 0.7))
                .child(chord("↵", 12., p.soft)),
            "create",
            "Create note",
            p,
        ));
    }
    middle
        .justify_center()
        .pb(40.)
        .gap(8.)
        .child(label(&s.quip.0, 21., 560., p.ink))
        .child(
            text(s.quip.1.clone())
                .font(font(14., 420.).lh(21.))
                .color(p.soft)
                .align(rune::Align::Center)
                .max_w(room),
        )
}
/// The words along the foot of home.
fn footer(s: &State, p: Palette, w: f32, h: f32) -> El {
    let n = s.library.notes.len();
    let press = |id: &'static str, what: &str, keys: &str, help: &'static str| {
        let mut r = row()
            .key(format!("foot-{id}"))
            .role("button")
            .label(help)
            .h(28.)
            .gap(9.)
            .items_center()
            .on_press(move |s: &mut State| s.act(id))
            .child(label(what, 12.5, 440., p.soft));
        if !keys.is_empty() {
            r = r.child(chord(keys, 11.5, p.soft.alpha(0.8)))
        }
        r
    };
    let count = if n == 0 {
        "No Markdown files in".to_owned()
    } else {
        format!("{n} note{} in", if n == 1 { "" } else { "s" })
    };
    let mut bar = editor::foot(s, p, w, h, None)
        .child(
            row()
                .key("foot-folder")
                .role("button")
                .label("Folders")
                .help(airy("Folders  f"))
                .h(28.)
                .gap(5.)
                .items_center()
                .min_w(0.)
                .shrink()
                .on_press(|s: &mut State| s.act("folder"))
                .child(text(count).font(font(12.5, 440.)).color(p.soft))
                .child(label(s.vault_name(), 12.5, 480., p.ink).min_w(0.)),
        )
        .child(space());
    if w > 560. {
        bar = bar.child(press("more", "Settings", "⌘,", "Settings"))
    }
    bar.child(press("new", "New note", "⌘N", "New note"))
}
fn list(
    s: &State,
    room: f32,
    tall: f32,
    row: fn(&State, usize, f32, Palette) -> El,
    p: Palette,
) -> El {
    col()
        .key("entries")
        .grow(1.)
        .min_h(0.)
        .w_full()
        .scroll(ScrollSpec::default())
        .mask_fade_y(0., 0.06)
        .child(
            col()
                .w_full()
                .pb(28.)
                .growth(rune::GrowthSpec::default())
                .virtual_rows(
                    s.model.notes.len(),
                    tall,
                    |_: &State, i| format!("entry-{i}").into(),
                    move |s: &State, i| row(s, i, room, p),
                ),
        )
}
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let root = el().key("library").w_full().h_full();
    let page = if s.settings.home == "scroll" && w >= 760. && h >= 480. {
        scroll(s, p, w, h, bar)
    } else {
        whole_day(s, p, w, h, bar)
    };
    root.child(page)
        .child(toolbar(s, p, w, bar))
        .child(footer(s, p, w, h))
}
/// The usual home: the whole day across the top, and under it the notes.
fn whole_day(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let room = (w - 40.).min(704.);
    let pad = (w - room) * 0.5;
    let banner_id = s.settings.banner.as_str();
    let none = banner_id == "none";
    let live =
        s.living() && !banner_id.starts_with("file:") && !ART.iter().any(|a| a.0 == banner_id);
    let set = s.frame(pictures::HOME).height;
    // The picture keeps its shape until the window is too low for it.
    let tall = if set > 0. && !live {
        set * 1.12
    } else {
        (w * 0.329).clamp(240., (h * 0.48).max(240.))
    };
    let mut root = col().w_full().h_full();
    if !none {
        let art = if live && !s.playing() {
            s.whole_day(w / (tall * 3.04)).map(|px| {
                el().key("banner")
                    .absolute(0., 0.)
                    .size(w, tall)
                    .pixels_fit(&px, rune::SurfaceFit::Fill)
                    .surface_anchor(rune::Align::Center, rune::Align::Start)
                    .mask_fade_y(0., 0.4)
            })
        } else {
            banner(s, banner_id, w, tall, p, false)
        };
        if let Some(art) = art {
            root = root.child(art)
        }
        if s.framing.is_none() {
            root = root
                .child(lights(s, w, tall, bar, p))
                .child(hours(w, tall * 0.735, p))
        }
    }
    let (name, size) = title(s, room);
    let top = if none { bar + 44. } else { tall * 0.735 + 48. };
    root = root.child(
        col()
            .w_full()
            .px(pad)
            .pt(top)
            .pb(12.)
            .child(
                row()
                    .w_full()
                    .px(INSET)
                    .gap(20.)
                    .items_baseline()
                    .child(label(name, 26., 580., p.ink).grow(1.).min_w(0.))
                    .child(code(size, 13.5, p.soft)),
            )
            .child(search(s, p, 15.5).mt(14.)),
    );
    let rest = col().w_full().grow(1.).min_h(0.).px(pad).mb(editor::LOW);
    root.child(rest.child(if s.model.notes.is_empty() {
        nothing(s, room, p)
    } else {
        list(s, room, TALL, entry, p)
    }))
}
/// A note on the hanging-scroll home. Only the one the cursor is on opens up.
fn verse(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let on = s.selected == Some(i);
    let mut head = row().w_full().h(44.).gap(20.).items_center().child(
        marked(
            &n.title,
            &n.hits,
            20.,
            if on { 540. } else { 420. },
            if on { p.ink } else { p.soft },
            p,
        )
        .grow(1.)
        .min_w(0.),
    );
    if on && n.folder != "Command" {
        head = head.child(code(when(n), 13., p.soft))
    }
    let mut block = press(
        col()
            .key(format!("row-{i}"))
            .w_full()
            .px(INSET)
            .label(n.title.clone())
            .child(head),
        i,
    );
    let more = if n.line.is_empty() {
        &n.excerpt
    } else {
        &n.line
    };
    if on && !more.is_empty() {
        block = block.child(
            text(more.clone())
                .font(font(14., 400.).lh(21.))
                .color(p.soft)
                .max_lines(2)
                .max_w(room * 0.86)
                .mt(-4.)
                .mb(12.),
        )
    }
    block
}
/// The other home: a hanging scroll in the light of the chosen note, and large titles beside it.
fn scroll(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let edge = (w * 0.054).clamp(36., 72.);
    let top = bar + 14.;
    let high = h - top - editor::LOW - edge * 0.6;
    let wide = (high * 0.522).min(w * 0.32).round();
    let id = s.settings.banner.as_str();
    let own = id.starts_with("file:") || ART.iter().any(|a| a.0 == id);
    let chosen = s.selected.and_then(|i| s.model.notes.get(i));
    let hour = match chosen {
        Some(n) if !s.playing() && !n.written.is_empty() => n.hour,
        _ => s.hour(),
    };
    let live = s.living() && !own;
    let px = if live {
        s.sheet(hour, wide / high, 0.72)
    } else {
        s.banner(if id == "none" { "auto" } else { id })
    };
    let mut sheet = el()
        .key("scroll")
        .absolute(edge, top)
        .size(wide, high)
        .radius(8.)
        .clip_rounded(8.)
        .fill(p.pop);
    if let Some(px) = px {
        sheet = sheet.child(if live {
            el().size(wide, high)
                .pixels_fit(&px, rune::SurfaceFit::Fill)
        } else {
            let mut f = s.frame(pictures::HOME);
            if !s.settings.frames.contains_key(pictures::HOME) {
                f.x = focus(&s.model.art, id)
            }
            pictures::crop(&px, f, wide, high)
        })
    }
    let foot = wide.min(170.);
    sheet = sheet.child(
        el().absolute(0., high - foot)
            .size(wide, foot)
            .linear_gradient(
                std::f32::consts::PI,
                [
                    (0., p.bg.alpha(0.)),
                    (0.75, p.bg.alpha(0.82)),
                    (1., p.bg.alpha(0.9)),
                ],
            ),
    );
    let now = chrono::Local::now();
    let light = sky::name(s.hour());
    let (name, size) = if s.model.folder.is_empty() {
        (
            now.format("%-d %B").to_string(),
            format!("{}, {}", now.format("%A"), light),
        )
    } else {
        title(s, 0.)
    };
    sheet = sheet.child(
        col()
            .absolute(20., high - 66.)
            .w(wide - 40.)
            .gap(3.)
            .child(label(name, 20., 580., p.ink).w_full())
            .child(label(size, 13., 440., p.body).w_full()),
    );
    let left = edge + wide + (w * 0.05).clamp(28., 64.) - INSET;
    let room = (w - left - edge + INSET).min(760.);
    let mut tops: Vec<&str> = vec![""];
    tops.extend(
        s.library
            .folders
            .iter()
            .map(String::as_str)
            .filter(|f| !f.contains('/')),
    );
    let mut folders = row()
        .key("chips")
        .w_full()
        .px(INSET)
        .h(44.)
        .gap(20.)
        .items_center();
    let mut space_left = room - 90.;
    for f in tops {
        space_left -= f.chars().count().min(18) as f32 * 7.6 + 20.;
        if space_left < 0. {
            break;
        }
        let on = s.model.folder == f;
        let act = format!("filter:{f}");
        folders = folders.child(
            row()
                .key(act.clone())
                .role("button")
                .label(format!(
                    "Show {}",
                    if f.is_empty() { "all notes" } else { f }
                ))
                .h(28.)
                .items_center()
                .on_press(move |s: &mut State| s.act(&act))
                .child(
                    label(
                        if f.is_empty() { "All" } else { f },
                        13.,
                        if on { 520. } else { 440. },
                        if on { p.ink } else { p.soft },
                    )
                    .max_w(140.),
                ),
        )
    }
    let side = col()
        .absolute(left, top)
        .size(room, h - top - editor::LOW)
        .child(search(s, p, 16.))
        .child(col().h(18.))
        .child(if s.model.notes.is_empty() {
            nothing(s, room, p)
        } else {
            list(s, room, 44., verse, p)
        })
        .child(folders);
    el().w_full().h_full().child(sheet).child(side)
}
/// Where each painting has its subject, so a tall crop still shows it.
fn focus(theme: &str, id: &str) -> f32 {
    let id = if ART.iter().any(|a| a.0 == id) {
        id
    } else {
        theme
    };
    match id {
        "rose-pine" => 0.3,
        "fuji-dawn" | "fuji-dusk" => 0.36,
        "kintsugi" => 0.68,
        "sumi" | "yozakura" => 0.8,
        "momiji" => 0.88,
        // Most have their sun or moon here.
        _ => 0.74,
    }
}
