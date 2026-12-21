//! All notes: a quiet index that runs to the bottom edge, with a glass dock of key hints.
use super::*;

/// Folder chips shown under the title. Nested folders stay in the full folder list.
fn chips(s: &State, p: Palette) -> El {
    let mut r = row().items_center().gap(6.).key("chips");
    let tops: Vec<&str> = s
        .library
        .folders
        .iter()
        .map(String::as_str)
        .filter(|f| !f.contains('/'))
        .collect();
    let shown = 6;
    for f in std::iter::once("").chain(tops.iter().copied().take(shown)) {
        let on = s.model.folder == f;
        let id = format!("filter:{f}");
        let name = if f.is_empty() { "All" } else { f };
        let mut chip = row()
            .key(id.clone())
            .role("button")
            .label(format!("Show {name}"))
            .h(28.)
            .px(11.)
            .radius(4.)
            .items_center()
            .press_scale(0.96)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(&id));
        chip = if on {
            chip.fill(p.ink)
                .child(label(name, 12.5, 560., p.bg).max_w(150.))
        } else {
            chip.border(1., p.line)
                .hover_fill(p.hover)
                .child(label(name, 12.5, 480., p.body).max_w(150.))
        };
        r = r.child(chip)
    }
    let nested = !s.model.folder.is_empty() && !tops.contains(&s.model.folder.as_str());
    if tops.len() > shown || nested {
        r = r.child(button(
            row()
                .items_center()
                .gap(4.)
                .child(label(
                    if nested {
                        s.model.folder.as_str()
                    } else {
                        "More"
                    },
                    12.5,
                    480.,
                    if nested { p.accent } else { p.body },
                ))
                .child(icon(&DOWN, 13.).color(p.soft)),
            "folder",
            "All folders",
            p,
        ))
    }
    r
}
fn entry(s: &State, i: usize, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = s.selected == Some(i);
    let mut block = col().w_full();
    if i == 0 || s.model.notes[i - 1].group != n.group {
        let count = s.model.notes[i..]
            .iter()
            .take_while(|x| x.group == n.group)
            .count();
        let mut head = row()
            .w_full()
            .items_center()
            .gap(8.)
            .px(14.)
            .pt(if i == 0 { 6. } else { 22. })
            .h(if i == 0 { 30. } else { 46. });
        if n.pinned {
            head = head.child(icon(&PIN, 12.).color(p.accent))
        }
        block = block.child(
            head.child(eyebrow(&n.group, p))
                .child(code(count.to_string(), 10.5, p.soft.alpha(0.7)))
                .child(el().h(1.).grow(1.).fill(p.line)),
        );
    }
    let mut line = row()
        .key(format!("row-{i}"))
        .w_full()
        .h(66.)
        .items_center()
        .px(14.)
        .gap(16.)
        .radius(6.)
        .hover_fill(p.hover)
        .role("button")
        .label(n.title.clone())
        .press_scale(0.99)
        .on_pointer_move(move |s: &mut State, _| {
            if s.selected != Some(i) {
                s.selected = Some(i)
            }
        })
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            s.act("open")
        });
    if chosen {
        line = line
            .fill(p.accent.alpha(if p.light { 0.09 } else { 0.11 }))
            .child(
                el().absolute(0., 22.)
                    .size(3., 22.)
                    .radius(2.)
                    .fill(p.accent),
            )
    }
    let mut meta = col().items_end().gap(5.).child(code(&n.date, 11.5, p.soft));
    if !n.folder.is_empty() && s.model.folder.is_empty() {
        meta = meta.child(
            row()
                .items_center()
                .gap(5.)
                .child(icon(note_icon(n), 12.).color(p.soft.alpha(0.8)))
                .child(label(&n.folder, 11.5, 470., p.soft.alpha(0.85)).max_w(130.)),
        )
    }
    let excerpt = if n.excerpt.is_empty() {
        "Empty note"
    } else {
        &n.excerpt
    };
    block.child(
        line.child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(5.)
                .child(
                    label(
                        &n.title,
                        16.,
                        600.,
                        if chosen { p.ink } else { p.ink.alpha(0.94) },
                    )
                    .w_full(),
                )
                .child(label(excerpt, 13.5, 430., p.soft).w_full()),
        )
        .child(meta),
    )
}
fn dock(p: Palette, w: f32, h: f32) -> El {
    let width = 486f32.min(w - 32.);
    glass(
        row()
            .key("dock")
            .absolute((w - width) * 0.5, h - 58.)
            .size(width, 40.)
            .radius(8.)
            .px(16.)
            .items_center()
            .justify_between()
            .shadow(10., 30., p.shade().alpha(if p.light { 0.10 } else { 0.32 }))
            .child(hint(&["j", "k"], "Move", p))
            .child(hint(&["↵"], "Open", p))
            .child(hint(&["/"], "Find", p))
            .child(hint(&["n"], "New", p))
            .child(hint(&["?"], "Keys", p)),
        p,
        0.7,
    )
}
pub fn view(s: &State, p: Palette, w: f32, h: f32) -> El {
    let m = &s.model;
    let pad = ((w - 780.) * 0.5).max(28.);
    let mut root = col().key("library").w_full().h_full().fill(p.bg);
    let art = m.fuji;
    if art {
        root = root.child(
            el().absolute(0., 0.)
                .w_full()
                .h(210.)
                .pixels(s.art(false))
                .mask_fade_y(0., 0.35),
        )
    }
    let pinned = m.notes.iter().filter(|n| n.pinned).count();
    let mut meta = row().items_center().gap(8.).child(code(
        format!(
            "{} {}",
            m.notes.len(),
            if m.notes.len() == 1 { "note" } else { "notes" }
        ),
        12.,
        p.soft,
    ));
    if pinned > 0 {
        meta =
            meta.child(code("·", 12., p.soft))
                .child(code(format!("{pinned} pinned"), 12., p.soft))
    }
    meta = meta.child(code("·", 12., p.soft)).child(code(
        s.settings
            .root
            .file_name()
            .map_or("Vault".into(), |x| x.to_string_lossy().into_owned()),
        12.,
        p.soft,
    ));
    let header = col()
        .w_full()
        .px(pad)
        .pt(if art { 104. } else { 78. })
        .pb(14.)
        .gap(8.)
        .child(
            text("All notes")
                .font(tok::TextStyle {
                    tracking: -1.2,
                    ..font(38., 700.)
                })
                .color(p.ink),
        )
        .child(meta)
        .child(chips(s, p).mt(10.));
    root = root.child(header);
    if s.loading && m.notes.is_empty() {
        root = root.child(col().w_full().grow(1.).center().child(label(
            "Opening notes…",
            15.,
            460.,
            p.soft,
        )));
    } else if m.notes.is_empty() {
        root = root.child(
            col()
                .w_full()
                .center()
                .grow(1.)
                .gap(10.)
                .pb(80.)
                .child(label(
                    if m.folder.is_empty() {
                        "No notes yet"
                    } else {
                        "This folder is empty"
                    },
                    20.,
                    620.,
                    p.ink,
                ))
                .child(label(
                    "Plain Markdown files, saved as you type.",
                    14.,
                    440.,
                    p.soft,
                ))
                .child(
                    button(
                        row()
                            .gap(8.)
                            .items_center()
                            .child(label("New note", 14., 560., p.accent))
                            .child(keycap("N", p)),
                        "create",
                        "Create a note",
                        p,
                    )
                    .mt(8.),
                ),
        );
    } else {
        root = root.child(
            col()
                .key("entries")
                .grow(1.)
                .min_h(0.)
                .w_full()
                .px(pad - 14.)
                .scroll(ScrollSpec::default())
                .mask_fade_y(0.03, 0.)
                .child(
                    col()
                        .w_full()
                        .pb(84.)
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows(
                            m.notes.len(),
                            66.,
                            |_: &State, i| format!("entry-{i}").into(),
                            move |s: &State, i| entry(s, i, p),
                        ),
                ),
        );
    }
    root = root.child(toolbar(s, p));
    if m.page == "all" && s.panel.is_empty() && s.error.is_empty() {
        root = root.child(dock(p, w, h))
    }
    root
}
