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
    let mut left = room - 160.;
    let shown = tops
        .iter()
        .take_while(|f| {
            left -= f.chars().count().min(16) as f32 * 7.8 + 22.;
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
            .px(9.)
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
            .h(26.),
        )
    }
    r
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
    let title = label(
        &n.title,
        13.5,
        if chosen { 620. } else { 540. },
        if chosen { p.ink } else { p.body },
    );
    line = if wide {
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
    if room < 560. {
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
            .px(14.)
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
            .child(icon(&PIN, 11.).color(p.accent))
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
/// The search line: the way into every note, and into a new one.
fn search(p: Palette, room: f32) -> El {
    let act = |sym: &'static Icon, what: &'static str, keys: &str, id: &'static str| {
        let mut r = row()
            .items_center()
            .gap(8.)
            .child(icon(sym, 15.).color(p.soft));
        if room > 700. {
            r = r.child(label(what, 13., 500., p.body))
        }
        button(r.child(keycap(keys, p)), id, what, p).h(42.).px(12.)
    };
    row()
        .key("actions")
        .w_full()
        .items_center()
        .gap(6.)
        .child(
            row()
                .key("find")
                .grow(1.)
                .min_w(0.)
                .h(42.)
                .px(14.)
                .gap(10.)
                .radius(6.)
                .items_center()
                .role("button")
                .label("Find a note")
                .fill(p.pop.alpha(if p.light { 0.85 } else { 0.7 }))
                .border(1., p.ink.alpha(0.12))
                .hover_fill(p.pop.mix(p.ink, 0.05))
                .motion(tok::motion::SNAPPY)
                .on_press(|s: &mut State| s.act("find"))
                .child(text("❯").font(mono(14., 700.)).color(p.accent))
                .child(label("Find a note", 13.5, 440., p.soft).grow(1.).min_w(0.))
                .child(keycap("⌘K", p)),
        )
        .child(act(&PEN, "New note", "⌘N", "new"))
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
pub fn view(s: &State, p: Palette, w: f32, h: f32) -> El {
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
    let meta = format!(
        "{count} note{} in {vault}",
        if count == 1 { "" } else { "s" }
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
    root = root.child(
        col()
            .w_full()
            .px(pad)
            .pt(top)
            .pb(12.)
            .gap(18.)
            .child(head)
            .child(search(p, room))
            .child(chips(s, p, room).ml(-9.)),
    );
    if s.loading && m.notes.is_empty() {
        return root
            .child(col().w_full().grow(1.).center().child(label(
                "Opening notes…",
                13.5,
                460.,
                p.soft,
            )))
            .child(toolbar(s, p, w));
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
            .child(toolbar(s, p, w));
    }
    let k = cards(s, room);
    if k > 0 {
        let mut shelf = row().w_full().px(pad).pb(18.).gap(10.).key("pinned");
        for i in 0..k {
            shelf = shelf.child(card(s, i, p))
        }
        root = root.child(shelf)
    }
    root.child(
        col()
            .key("entries")
            .grow(1.)
            .min_h(0.)
            .w_full()
            .px(pad - 12.)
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
    .child(toolbar(s, p, w))
}
