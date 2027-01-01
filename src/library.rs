//! Home: a meter of the days, a search line, and the notes.
use super::*;

/// Text with the matched letters picked out.
pub fn marked(text: &str, at: &[[usize; 2]], size: f32, weight: f32, c: Color, p: Palette) -> El {
    let spans = at
        .iter()
        .filter(|[a, b]| text.get(*a..*b).is_some())
        .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(540.))
        .collect();
    rich(text.to_owned(), spans)
        .font(font(size, weight))
        .color(c)
        .truncate()
}
/// A note's own line on the home page, roomy and compact, and the space text keeps from the edge of a
/// highlight. All text on the page starts that far in, all boxes and hairlines at the column's own edge.
const TALL: f32 = 36.;
const TIGHT: f32 = 26.;
const INSET: f32 = 12.;
/// The column that names each group beside a compact list, and the least room for one.
const ASIDE: f32 = 112.;
const ROOM: f32 = 560.;
/// When a note was last touched, the way a person would put it.
fn when(n: &Note) -> String {
    n.date.replace(" AM", " am").replace(" PM", " pm")
}
/// The box before a name in Visual mode.
fn tick(on: bool, p: Palette) -> El {
    let e = row().size(14., 14.).radius(4.).center();
    if on {
        e.fill(p.violet()).child(icon(&CHECK, 11.).color(p.bg))
    } else {
        e.border(1.3, p.ink.alpha(0.28))
    }
}
/// One note per line: what it is, its title, the start of its text, its folder and when.
fn entry(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let command = n.folder == "Command";
    let compact = s.settings.compact && !command;
    // Beside a compact list the groups have a column of their own.
    let aside = compact && !s.finding && room > ROOM;
    let room = if aside { room - ASIDE } else { room };
    let picked = s.marked.as_ref().map(|m| m.contains(&n.id));
    let id = n.id.clone();
    // Hover is a quiet fill. The keyboard cursor is a stronger one and never follows the pointer.
    let mut line = row()
        .key(format!("row-{i}"))
        .role("button")
        .label(n.title.clone())
        .grow(1.)
        .flex_basis(0.)
        .min_w(0.)
        .h(if compact { TIGHT } else { TALL })
        .items_center()
        .px(INSET)
        .gap(if compact { 10. } else { 16. })
        .radius(6.)
        .hover_fill(p.hover)
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            if s.marked.is_some() {
                s.act(&format!("mark:{id}"))
            } else {
                s.act("open")
            }
        });
    let chosen = s.selected == Some(i);
    line = match (picked, chosen) {
        (Some(true), _) => line.fill(p.violet().alpha(if chosen { 0.26 } else { 0.14 })),
        (_, true) => line.fill(p.ink.alpha(if p.light { 0.06 } else { 0.08 })),
        _ => line,
    };
    let sign = match picked {
        Some(on) => Some(tick(on, p)),
        None if compact || command => None,
        None => {
            let c = if chosen { p.accent } else { p.soft.alpha(0.75) };
            Some(icon(if n.pinned { &PIN } else { n.kind.icon() }, 14.).color(c))
        }
    };
    let wide = room > 560.;
    let (size, weight) = if compact { (13., 480.) } else { (14., 520.) };
    let title = marked(&n.title, &n.hits, size, weight, p.ink, p);
    let mut head = row().gap(11.).items_center().min_w(0.);
    if let Some(sign) = sign {
        head = head.child(sign)
    }
    head = head.child(title.min_w(0.));
    let (more, at) = if s.finding {
        (&n.line, n.marks.as_slice())
    } else {
        (&n.excerpt, [].as_slice())
    };
    line = if more.is_empty() || !wide && !s.finding {
        line.child(head.grow(1.))
    } else {
        line.child(head.max_w(room * if compact { 0.5 } else { 0.44 }).shrink())
            .child(
                marked(more, at, if compact { 12.5 } else { 13. }, 400., p.soft, p)
                    .grow(1.)
                    .flex_basis(0.)
                    .min_w(0.),
            )
    };
    if !command {
        // Two columns that keep their place whatever is in them.
        let folder = n.folder.rsplit('/').next().unwrap_or("");
        if wide && !compact && s.model.folder.is_empty() {
            line = line.child(code(folder, 12.5, p.soft).w(92.))
        }
        if s.settings.dates {
            let size = if compact { 12. } else { 12.5 };
            line = line.child(code(when(n), size, p.soft).align(rune::Align::End).w(62.))
        }
    }
    let first = i == 0 || s.model.notes[i - 1].group != n.group;
    let titled = first && !s.finding && !command;
    if aside {
        let mut name = row().w(ASIDE).h(TIGHT).px(INSET).items_center();
        if first {
            name = name.child(label(&n.group, 12.5, 420., p.soft))
        }
        return row()
            .w_full()
            .pt(match (first, i) {
                (true, 0) => 8.,
                (true, _) => 14.,
                _ => 0.,
            })
            .child(name)
            .child(line);
    }
    let mut out = col().w_full();
    if titled {
        out = out.child(
            row()
                .w_full()
                .h(28.)
                .mt(if i == 0 { 8. } else { 18. })
                .px(INSET)
                .items_center()
                .child(eyebrow(&n.group, p)),
        )
    }
    out.child(row().w_full().child(line))
}
/// Switches searching inside notes on and off, beside the query.
pub fn inside(s: &State, p: Palette) -> El {
    let on = s.deep;
    let mut b = button(
        icon(&INSIDE, 14.).color(if on { p.accent } else { p.soft }),
        "deep",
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
/// What stands before the query: a prompt, or the name of the mode when it isn't for typing.
pub fn sigil(s: &State, p: Palette) -> El {
    if !s.easy {
        return text("❯").font(mono(14., 500.)).color(p.accent);
    }
    row()
        .key("search-mode")
        .h(20.)
        .px(8.)
        .radius(6.)
        .center()
        .fill(p.accent)
        .child(label("Normal", 11.5, 620., p.bg))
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
        .caret(
            p.accent.alpha(if s.easy { 0. } else { 1. }),
            p.accent.alpha(0.28),
        )
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(s.settings.blink)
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
fn search(s: &State, p: Palette) -> El {
    let tight = s.settings.compact;
    let size: f32 = if tight { 13. } else { 14. };
    let line = row()
        .key("find")
        .w_full()
        .h(if tight { 32. } else { 40. })
        .pl(INSET)
        .pr(INSET)
        .gap(10.)
        .radius(8.)
        .items_center()
        .fill(if p.light { p.pop } else { p.ink.alpha(0.025) })
        .border(
            1.,
            if s.finding {
                p.accent.alpha(0.7)
            } else {
                p.ink.alpha(0.14)
            },
        )
        .child(if s.easy {
            sigil(s, p)
        } else {
            icon(&FIND, 14.).color(if s.finding { p.accent } else { p.soft })
        });
    if !s.finding {
        return line
            .role("button")
            .label("Find a note")
            .hover_border(p.ink.alpha(0.26))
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
/// Your own picture across the top of a page. `note` is true over a note.
pub fn banner(s: &State, w: f32, h: f32, p: Palette, note: bool) -> Option<El> {
    let (name, key) = if note {
        let n = s.current.as_ref()?;
        (s.note_banner()?, s.note_key(&n.id))
    } else {
        (s.home_banner()?, pictures::HOME.to_owned())
    };
    let px = s.own_banner(name)?;
    let e = el()
        .key("banner")
        .absolute(0., 0.)
        .size(w, h)
        .hover_group()
        .child(pictures::edged(
            &px,
            s.frame(&key),
            &s.settings.edge,
            (w, h),
            p,
        ));
    Some(if s.framing.as_ref().is_some_and(|f| f.key == key) {
        e.child(pictures::framing(s, &px, w, h, p))
    } else if note && !s.reading {
        // The line with the note's name has the button.
        e
    } else {
        // Over home the bar lies on the picture, so the button stands under it.
        let top = if note {
            10.
        } else {
            44. / s.settings.zoom + 6.
        };
        e.child(
            pictures::handle(p)
                .absolute(w - 28. - 14., top)
                .group_opacity(0.6, 1.),
        )
    })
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
    if s.only.is_some() {
        return middle.pt(48.).gap(12.).child(label(
            "Nothing from that day in this folder",
            13.5,
            440.,
            p.soft,
        ));
    }
    middle
        .justify_center()
        .pb(40.)
        .gap(8.)
        .child(label(&s.quip.0, 19., 580., p.ink))
        .child(
            text(s.quip.1.clone())
                .font(font(14., 420.).lh(21.))
                .color(p.soft)
                .align(rune::Align::Center)
                .max_w(room),
        )
}
/// The bar along the foot of home: the folder of notes, and what can be asked for.
fn footer(s: &State, p: Palette, w: f32, h: f32) -> El {
    let n = s.library.notes.len();
    let cell = |id: &'static str, what: &'static str| {
        row()
            .key(format!("foot-{id}"))
            .role("button")
            .label(what)
            .h(24.)
            .px(9.)
            .gap(8.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(id))
    };
    let press = |id, sign, what, keys: &str| {
        cell(id, what)
            .child(icon(sign, 13.).color(p.soft))
            .child(label(what, 12., 440., p.soft))
            .child(chord(keys, 11., p.soft.alpha(0.75)))
    };
    let mut bar = editor::foot(s, p, w, h, editor::LOW).px(10.).gap(4.);
    if let Some(marked) = &s.marked {
        return visual(bar, marked.len(), p, w);
    }
    // The open sidebar has the folder's name at its own foot.
    if !p.framed {
        bar = bar.child(
            cell("folder", "Folders")
                .help(airy("Folders  f"))
                .min_w(0.)
                .shrink()
                .child(icon(&FOLDER, 13.).color(p.soft))
                .child(label(s.vault_name(), 12., 500., p.body).min_w(0.)),
        )
    }
    bar = bar
        .child(
            code(
                match n {
                    0 => "No Markdown files".to_owned(),
                    1 => "1 note".to_owned(),
                    n => format!("{n} notes"),
                },
                12.,
                p.soft,
            )
            .px(6.),
        )
        .child(space());
    if w > 560. {
        bar = bar.child(press("keys", &BOARD, "Shortcuts", "?"))
    }
    bar.child(press("more", &GEAR, "Settings", "⌘,"))
}
/// The foot of home in Visual mode: the mode, how many are picked, and what the keys do.
fn visual(bar: El, count: usize, p: Palette, w: f32) -> El {
    let press = |id: &'static str, what: &'static str, keys: &str, c: Color| {
        row()
            .key(format!("foot-{id}"))
            .role("button")
            .label(what)
            .h(24.)
            .px(9.)
            .gap(7.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(id))
            .child(chord(keys, 11.5, c))
            .child(label(what, 12., 440., p.soft))
    };
    let still = |keys: &str, what: &str| {
        row()
            .px(9.)
            .gap(7.)
            .items_center()
            .child(chord(keys, 11.5, p.body))
            .child(label(what, 12., 440., p.soft))
    };
    let mut bar = bar
        .child(
            row()
                .key("mode")
                .h(20.)
                .min_w(62.)
                .px(9.)
                .radius(6.)
                .center()
                .fill(p.violet())
                .child(label("Visual", 11.5, 620., p.bg)),
        )
        .child(
            code(
                match count {
                    0 => "None picked".to_owned(),
                    n => format!("{n} picked"),
                },
                12.,
                if count == 0 { p.soft } else { p.ink },
            )
            .px(8.),
        )
        .child(space());
    if w > 620. {
        bar = bar.child(still("space", "pick")).child(still("a", "all"))
    }
    bar.child(press("delete-marked", "Trash", "d", p.body))
        .child(press("unvisual", "Leave", "esc", p.body))
}
/// Where the list is: the folders around the open one, then its own name, which opens all of them. What
/// can be done with folders stands at the other end.
fn folders(s: &State, room: f32, p: Palette) -> El {
    let tight = s.settings.compact;
    let size = if tight { 12.5 } else { 13. };
    let mut line = row()
        .key("path")
        .w_full()
        .h(if tight { 30. } else { 38. })
        .pl(INSET - 8.)
        .pr(INSET - 6.)
        .gap(2.)
        .items_center()
        .child(
            el().pin(Some(0.), None, Some(0.), Some(0.))
                .h(1.)
                .fill(p.line),
        );
    let cell = || {
        row()
            .role("button")
            .h(24.)
            .px(8.)
            .gap(7.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
    };
    let name = |f: &str| match f {
        "" => "All notes".to_owned(),
        f => f.rsplit('/').next().unwrap_or(f).to_owned(),
    };
    let open = s.model.folder.as_str();
    let mut around = vec![];
    let mut f = open;
    while !f.is_empty() {
        f = workspace::parent(f);
        around.push(f)
    }
    // Of a long way down, the first and the nearest are enough.
    let near = if room > 520. { 2 } else { 1 };
    let skips = around.len() > near + 1;
    for (i, f) in around.iter().enumerate().rev() {
        let first = i + 1 == around.len();
        if !first && i > near {
            continue;
        }
        let shown = if skips && i == near {
            "…".to_owned()
        } else {
            name(f)
        };
        let act = format!("filter:{f}");
        line = line
            .child(
                cell()
                    .key(format!("path-{f}"))
                    .label(format!("Back to {}", name(f)))
                    .on_press(move |s: &mut State| s.act(&act))
                    .child(label(shown, size, 440., p.soft).max_w(130.)),
            )
            .child(label("/", size, 400., p.soft.alpha(0.5)))
    }
    line = line
        .child(
            cell()
                .key("path-here")
                .label("Folders")
                .help(airy("Folders  f"))
                .min_w(0.)
                .shrink()
                .on_press(|s: &mut State| s.act("folder"))
                .child(icon(if open.is_empty() { &NOTES } else { &FOLDER }, 13.).color(p.accent))
                .child(label(name(open), size, 520., p.ink).min_w(0.).max_w(220.))
                .child(icon(&DOWN, 10.).color(p.soft)),
        )
        .child(space())
        .child(tool(&PLUS, "mkdir", "New folder  ⇧⌘N", p).h(24.));
    if !open.is_empty() {
        line = line.child(tool(&TRASH, "delete-folder", "Delete this folder  ⌘⌫", p).h(24.))
    }
    line
}
/// How softly the list ends over the footer, and the room between the two.
const FADE: f32 = 64.;
const GAP: f32 = 10.;
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let tight = s.settings.compact;
    let room = (w - 48.).min(if tight { 620. } else { 760. }).round();
    let pad = ((w - room) * 0.5).round();
    let art = s
        .sky_height(w, h, bar)
        .and_then(|tall| Some((worlds::over_home(s, w, tall, bar, p)?, tall)));
    let soft = s.settings.edge != "straight";
    let mut page = col().w_full().h_full().pb(editor::LOW + GAP);
    let mut top = bar + if tight { 22. } else { 44. };
    let over = art.is_some();
    if let Some((art, tall)) = art {
        page = page.child(art);
        // The title begins where the picture has all but gone.
        top = tall
            + match (s.home_banner().is_some(), tight) {
                // One that melts away leaves enough air of its own.
                (true, false) if soft => 6.,
                (true, true) if soft => 0.,
                (true, false) => 26.,
                (true, true) => 16.,
                (_, true) => 0.,
                _ => 4.,
            }
    }
    let folder = &s.model.folder;
    let name = if !folder.is_empty() {
        folder.rsplit('/').next().unwrap_or(folder).to_owned()
    } else if over && s.settings.dates {
        let day = chrono::Local::now();
        day.format(if room > 460. {
            "%A, %-d %B"
        } else {
            "%a, %-d %b"
        })
        .to_string()
    } else {
        "All notes".to_owned()
    };
    let inner = room - INSET * 2.;
    // The meter stands in for the picture, in a window tall enough to leave the list its room.
    let meter = !over && h >= 560. && !s.library.notes.is_empty();
    let facts = if folder.is_empty() || s.only.is_some() {
        meter::reading(s, p)
    } else {
        let n = s.shown();
        code(
            format!("{n} note{}", if n == 1 { "" } else { "s" }),
            if tight { 12.5 } else { 13. },
            p.soft,
        )
    };
    let name = label(name, if tight { 17. } else { 25. }, 600., p.ink).min_w(0.);
    let line = if room > 560. {
        row()
            .gap(20.)
            .items_baseline()
            .child(name.grow(1.))
            .child(facts)
    } else {
        col().gap(4.).child(name).child(facts)
    };
    let mut head = col()
        .w_full()
        .px(pad)
        .pt(top)
        .child(line.w_full().px(INSET));
    if meter {
        head = head.child(
            row()
                .px(INSET)
                .pt(if tight { 14. } else { 22. })
                .child(meter::days(s, inner, p)),
        )
    }
    head = head.child(search(s, p).mt(match (meter, tight) {
        (true, false) => 22.,
        (false, false) => 16.,
        _ => 12.,
    }));
    let tops = s.library.folders.iter().any(|f| !f.contains('/'));
    if !p.framed && tops && !s.finding {
        head = head.child(folders(s, room, p).mt(if tight { 4. } else { 10. }))
    } else {
        head = head.child(el().h(6.))
    }
    let list = (h - top - editor::LOW - GAP - if meter { 330. } else { 130. }).max(FADE * 2.);
    page = page
        .child(head)
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .px(pad)
                .child(if s.model.notes.is_empty() {
                    nothing(s, room, p)
                } else {
                    col()
                        .key("entries")
                        .grow(1.)
                        .min_h(0.)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .scroll_margin(FADE * 0.8)
                        .mask_fade_y(0., FADE / list)
                        .child(
                            col()
                                .w_full()
                                .pt(if s.finding { 2. } else { 0. })
                                .pb(FADE)
                                .growth(rune::GrowthSpec::default())
                                .virtual_rows(
                                    s.model.notes.len(),
                                    if s.settings.compact { TIGHT } else { TALL },
                                    |_: &State, i| format!("entry-{i}").into(),
                                    move |s: &State, i| entry(s, i, room, p),
                                ),
                        )
                }),
        );
    // What slides under the footer goes out of focus first.
    if !s.model.notes.is_empty() {
        page = page.child(
            el().absolute(0., h - editor::LOW - GAP - FADE * 0.7)
                .size(w, FADE * 0.7 + GAP)
                .inert()
                .backdrop_blur(BackdropBlur::new(5.))
                .mask_fade_y(0.8, 0.),
        )
    }
    el().key("library")
        .w_full()
        .h_full()
        .child(page)
        .child(toolbar(s, p, w, bar))
        .child(footer(s, p, w, h))
}
