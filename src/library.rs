//! Home: the day, one search line, pinned notes as cards, then a compact index.
use super::*;

/// Folder tabs under the title. Nested folders live in the folder picker.
fn chips(s: &State, p: Palette, room: f32) -> El {
    let mut r = row().items_center().gap(2.).key("chips");
    let tops: Vec<&str> = s
        .library
        .folders
        .iter()
        .map(String::as_str)
        .filter(|f| !f.contains('/'))
        .collect();
    // As many as fit on one line, leaving space for the picker.
    let mut left = room - 180.;
    let shown = tops
        .iter()
        .take_while(|f| {
            left -= f.chars().count().min(16) as f32 * 7.8 + 26.;
            left > 0.
        })
        .count();
    for f in std::iter::once("").chain(tops.iter().copied().take(shown)) {
        let on = s.model.folder == f;
        let id = format!("filter:{f}");
        let name = if f.is_empty() { "All" } else { f };
        let mut chip = row()
            .key(id.clone())
            .role("button")
            .label(format!("Show {name}"))
            .h(26.)
            .px(12.)
            .radius(4.)
            .items_center()
            .hover_fill(p.hover)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(&id));
        if on {
            chip = chip.fill(p.ink.alpha(0.08))
        }
        r = r.child(
            chip.child(
                label(
                    name,
                    12.5,
                    if on { 600. } else { 470. },
                    if on { p.ink } else { p.soft },
                )
                .max_w(150.),
            ),
        )
    }
    let nested = !s.model.folder.is_empty() && !tops.contains(&s.model.folder.as_str());
    if tops.len() > shown || nested || !s.library.folders.is_empty() {
        r = r.child(
            button(
                row()
                    .items_center()
                    .gap(4.)
                    .child(label(
                        if nested {
                            s.model.folder.as_str()
                        } else if tops.len() > shown {
                            "More"
                        } else {
                            "Folders"
                        },
                        12.5,
                        470.,
                        if nested { p.accent } else { p.soft },
                    ))
                    .child(icon(&DOWN, 12.).color(p.soft)),
                "folder",
                "All folders  f",
                p,
            )
            .h(26.)
            .px(12.),
        )
    }
    r
}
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
/// A group heading with its count and a hairline.
fn heading(name: &str, count: usize, p: Palette) -> El {
    row()
        .w_full()
        .h(26.)
        .px(12.)
        .gap(10.)
        .items_center()
        .child(eyebrow(name, p))
        .child(code(count.to_string(), 10.5, p.soft.alpha(0.7)))
        .child(el().h(1.).grow(1.).fill(p.line))
}
fn press(e: El, i: usize) -> El {
    e.role("button").on_press(move |s: &mut State| {
        s.selected = Some(i);
        s.act("open")
    })
}
/// One note per line: title, the start of its text, folder and date.
fn entry(s: &State, i: usize, room: f32, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = s.selected == Some(i);
    let first = i == cards(s, room);
    let mut block = col().w_full();
    if first || s.model.notes[i - 1].group != n.group {
        let count = s.model.notes[i..]
            .iter()
            .take_while(|x| x.group == n.group)
            .count();
        block = block.child(heading(&n.group, count, p).mt(if first { 0. } else { 16. }));
    }
    // Hover is a quiet fill. The keyboard cursor adds a thin bar and never follows the pointer.
    let mut line = press(
        row()
            .key(format!("row-{i}"))
            .w_full()
            .h(34.)
            .items_center()
            .px(12.)
            .gap(14.)
            .radius(4.)
            .hover_fill(p.hover)
            .motion(tok::motion::SNAPPY)
            .label(n.title.clone()),
        i,
    );
    if chosen {
        line = line.fill(p.accent.alpha(0.11)).child(
            el().absolute(0., 9.)
                .size(2., 16.)
                .radius(1.)
                .fill(p.accent),
        )
    }
    let wide = room > 620.;
    let command = n.folder == "Command";
    let title = marked(
        &n.title,
        &n.hits,
        13.5,
        if chosen { 620. } else { 540. },
        if chosen { p.ink } else { p.body },
        p,
    );
    line = if s.finding {
        // Results are a name and a path, plus the matching line when searching inside notes.
        let mut line = line.child(if n.line.is_empty() {
            title.grow(1.).min_w(0.)
        } else {
            title.max_w(room * 0.44).shrink()
        });
        if !n.line.is_empty() {
            line = line.child(
                marked(&n.line, &n.marks, 12., 400., p.soft, p)
                    .grow(1.)
                    .flex_basis(0.)
                    .min_w(0.),
            )
        }
        if wide && !command && !n.folder.is_empty() {
            line = line.child(code(&n.folder, 11., p.soft.alpha(0.75)).max_w(220.))
        }
        return block.child(line);
    } else if wide {
        line.child(title.max_w(room * 0.44).shrink()).child(
            label(&n.excerpt, 12., 400., p.soft.alpha(0.75))
                .grow(1.)
                .flex_basis(0.)
                .min_w(0.),
        )
    } else {
        line.child(title.grow(1.).min_w(0.))
    };
    if wide && !n.folder.is_empty() && s.model.folder.is_empty() {
        let folder = n.folder.rsplit('/').next().unwrap_or(&n.folder);
        line = line.child(code(folder, 11., p.soft.alpha(0.75)).max_w(130.))
    }
    block.child(line.child(row().w(66.).justify_end().child(code(&n.date, 11., p.soft))))
}
/// How many pinned notes sit in the card row.
fn cards(s: &State, room: f32) -> usize {
    if room < 560. || s.finding {
        return 0;
    }
    s.model
        .notes
        .iter()
        .take(3)
        .take_while(|n| n.pinned)
        .count()
}
fn card(s: &State, i: usize, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = s.selected == Some(i);
    let mut c = press(
        col()
            .key(format!("card-{i}"))
            .grow(1.)
            .flex_basis(0.)
            .min_w(0.)
            .h(112.)
            .px(12.)
            .py(12.)
            .gap(6.)
            .radius(6.)
            .hover_fill(p.pop.mix(p.ink, 0.05).alpha(0.8))
            .motion(tok::motion::SNAPPY)
            .press_scale(0.985)
            .label(n.title.clone()),
        i,
    )
    .fill(p.pop.alpha(if p.light { 0.8 } else { 0.62 }))
    .border(1., if chosen { p.accent.alpha(0.75) } else { p.line });
    c = c.child(
        row()
            .w_full()
            .items_center()
            .gap(6.)
            .child(sidebar::picture(s, &n.folder, 16., p))
            .child(
                code(
                    if n.folder.is_empty() {
                        "Pinned"
                    } else {
                        &n.folder
                    },
                    10.5,
                    p.soft,
                )
                .grow(1.)
                .min_w(0.),
            )
            .child(code(&n.date, 10.5, p.soft.alpha(0.8))),
    );
    c.child(label(&n.title, 14., 620., p.ink).w_full()).child(
        text(if n.excerpt.is_empty() {
            "Empty note".to_owned()
        } else {
            n.excerpt.clone()
        })
        .font(tok::TextStyle {
            line_height: 17.5,
            ..font(12., 400.)
        })
        .color(p.soft)
        .wrap()
        .max_lines(2)
        .w_full(),
    )
}
/// Notes touched on each of the last 30 days, oldest first.
fn month(s: &State) -> [usize; 30] {
    if s.demo {
        return [
            1, 0, 2, 3, 0, 0, 1, 4, 2, 0, 1, 1, 0, 3, 5, 2, 0, 0, 1, 2, 6, 3, 1, 0, 2, 4, 3, 1, 2,
            7,
        ];
    }
    let mut out = [0; 30];
    let today = chrono::Local::now().date_naive();
    for t in s.library.notes.iter().filter_map(|n| n.modified) {
        let day = chrono::DateTime::<chrono::Local>::from(t).date_naive();
        if let Ok(ago @ 0..30) = usize::try_from((today - day).num_days()) {
            out[29 - ago] += 1
        }
    }
    out
}
/// Thirty strokes, one per day, taller when more notes were touched.
fn strokes(s: &State, p: Palette) -> El {
    let days = month(s);
    let most = days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let mut r = row().h(30.).items_end().gap(4.);
    for (i, &n) in days.iter().enumerate() {
        let c = if i == 29 {
            p.accent
        } else {
            p.ink.alpha(if n == 0 { 0.22 } else { 0.55 })
        };
        // Square root keeps one busy day from flattening the rest.
        let tall = if n == 0 {
            3.
        } else {
            7. + 23. * (n as f32 / most).sqrt()
        };
        r = r.child(el().size(2., tall).radius(1.).fill(c))
    }
    col()
        .key("month")
        .label("Notes edited over the last 30 days")
        .help("Notes edited over the last 30 days")
        .items_end()
        .gap(8.)
        .child(r)
        .child(code("last 30 days", 10.5, p.soft))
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
pub fn query(s: &State, key: &'static str, hint: &str, p: Palette) -> El {
    text_input(&s.search, font(13., 450.))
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
fn search(s: &State, p: Palette, room: f32) -> El {
    const TALL: f32 = 32.;
    let act = |sym: &'static Icon, what: &'static str, keys: &str, id: &'static str| {
        let mut r = row()
            .items_center()
            .gap(7.)
            .child(icon(sym, 14.).color(p.soft));
        if room > 700. {
            r = r.child(label(what, 12.5, 480., p.body))
        }
        if room > 480. {
            r = r.child(code(keys, 11., p.soft.alpha(0.8)))
        }
        button(r, id, what, p).h(TALL).px(12.)
    };
    let mut line = row()
        .key("find")
        .grow(1.)
        .min_w(0.)
        .h(TALL)
        .px(12.)
        .gap(9.)
        .radius(5.)
        .items_center()
        .fill(p.pop.alpha(if p.light { 0.85 } else { 0.7 }))
        .motion(tok::motion::SNAPPY)
        .child(text("❯").font(mono(12.5, 700.)).color(p.accent));
    line = if s.finding {
        let count = if s.model.query.starts_with('>') {
            s.model.notes.len().to_string()
        } else {
            format!("{}/{}", s.model.notes.len(), s.library.notes.len())
        };
        line.border(1., p.accent.alpha(0.55))
            .child(query(s, "home-query", "Find a note", p).h(17.2))
            .child(code(count, 11., p.soft))
            .child(inside(s, p))
            .child(code("esc", 11., p.soft))
    } else {
        line.border(1., p.ink.alpha(0.12))
            .role("button")
            .label("Find a note")
            .hover_fill(p.pop.mix(p.ink, 0.05))
            .on_press(|s: &mut State| s.act("find"))
            .child(label("Find a note", 13., 450., p.soft).grow(1.).min_w(0.))
            .child(code("⌘K", 11., p.soft))
    };
    let bar = row()
        .key("actions")
        .w_full()
        .items_center()
        .gap(4.)
        .child(line);
    // The sidebar has these already.
    if p.framed {
        return bar;
    }
    bar.child(act(&PEN, "New note", "⌘N", "new"))
        .child(act(&OPEN, "Open folder", "⇧⌘O", "vault"))
}
pub fn banner(s: &State, id: &str, w: f32, h: f32, p: Palette) -> Option<El> {
    let px = s.banner(id)?;
    Some(
        el().key("banner")
            .absolute(0., 0.)
            .size(w, h)
            .pixels_fit(&px, rune::SurfaceFit::Fill)
            .mask_fade_y(0., if p.light { 0.7 } else { 0.55 }),
    )
}
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let m = &s.model;
    let room = (w - 56.).min(880.);
    let pad = (w - room) * 0.5;
    let mut root = backdrop(col().key("library").w_full().h_full(), p);
    let deep = (h * 0.36).clamp(210., 300.);
    let art = banner(s, &s.settings.banner, w, deep, p);
    let top = if art.is_some() { deep - 104. } else { 72. };
    if let Some(art) = art {
        root = root.child(art)
    }
    let vault = s
        .settings
        .root
        .file_name()
        .map_or("Vault".into(), |x| x.to_string_lossy().into_owned());
    let count = m.notes.len();
    let total = if s.finding {
        s.library.notes.len()
    } else {
        count
    };
    let meta = format!(
        "{total} note{} in {vault}",
        if total == 1 { "" } else { "s" }
    );
    // Home is titled with the day; a folder with its name.
    let title = if m.folder.is_empty() {
        chrono::Local::now()
            .format(if room > 560. {
                "%A, %-d %B"
            } else {
                "%a, %-d %b"
            })
            .to_string()
    } else {
        m.folder.rsplit('/').next().unwrap_or(&m.folder).to_owned()
    };
    let mut head = row().w_full().items_end().gap(20.).child(
        col()
            .grow(1.)
            .min_w(0.)
            .gap(6.)
            .child(label(title, 30., 600., p.ink).w_full())
            .child(code(meta, 12., p.soft)),
    );
    if room > 560. {
        head = head.child(strokes(s, p))
    }
    let mut upper = col()
        .w_full()
        .px(pad)
        .pt(top)
        .pb(if p.framed { 16. } else { 12. })
        .child(head)
        .child(search(s, p, room).mt(18.));
    if !p.framed {
        upper = upper.child(chips(s, p, room).mt(10.))
    }
    root = root.child(upper);
    if s.loading && m.notes.is_empty() {
        return root
            .child(col().w_full().grow(1.).center().child(label(
                "Opening notes…",
                13.5,
                460.,
                p.soft,
            )))
            .child(toolbar(s, p, w, bar));
    }
    if m.notes.is_empty() && s.finding {
        let q = m.query.trim();
        let command = q.starts_with('>');
        let mut none = col()
            .key("empty")
            .w_full()
            .grow(1.)
            .items_center()
            .pt(36.)
            .gap(10.)
            .child(label(
                if command {
                    "No such command"
                } else {
                    "No note by that name"
                },
                13.,
                460.,
                p.soft,
            ));
        if !command && !q.is_empty() {
            none = none.child(button(
                row()
                    .gap(8.)
                    .items_center()
                    .child(label(format!("Create “{q}”"), 13., 560., p.accent).max_w(room * 0.7))
                    .child(keycap("↵", p)),
                "create",
                "Create note",
                p,
            ))
        }
        return root.child(none).child(toolbar(s, p, w, bar));
    }
    if m.notes.is_empty() {
        return root
            .child(
                col()
                    .key("empty")
                    .w_full()
                    .center()
                    .grow(1.)
                    .gap(8.)
                    .pb(60.)
                    .child(label(
                        if m.folder.is_empty() {
                            "Nothing here yet"
                        } else {
                            "This folder is empty"
                        },
                        15.,
                        600.,
                        p.ink,
                    ))
                    .child(label(
                        "Plain Markdown files, saved as you type.",
                        12.5,
                        440.,
                        p.soft,
                    )),
            )
            .child(toolbar(s, p, w, bar));
    }
    let k = cards(s, room);
    if k > 0 {
        let mut shelf = row().w_full().px(pad).pb(18.).gap(10.).key("pinned");
        for i in 0..k {
            shelf = shelf.child(card(s, i, p))
        }
        // One or two cards keep the width they have in a full row.
        for _ in k..3 {
            shelf = shelf.child(el().grow(1.).flex_basis(0.))
        }
        root = root.child(shelf)
    }
    root.child(
        col()
            .key("entries")
            .grow(1.)
            .min_h(0.)
            .w_full()
            .px(pad)
            .mb(20.)
            .scroll(ScrollSpec::default())
            .mask_fade_y(0.02, 0.05)
            .child(
                col()
                    .w_full()
                    .pb(28.)
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        count - k,
                        34.,
                        move |_: &State, i| format!("entry-{}", i + k).into(),
                        move |s: &State, i| entry(s, i + k, room, p),
                    ),
            ),
    )
    .child(toolbar(s, p, w, bar))
}
