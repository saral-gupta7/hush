//! All notes: a quiet index under a full-width banner.
use super::*;

/// Folder tabs under the title. Nested folders live in the folder picker.
fn chips(s: &State, p: Palette) -> El {
    let mut r = row().items_center().gap(2.).key("chips");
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
            .px(12.)
            .pt(if i == 0 { 4. } else { 18. })
            .h(if i == 0 { 26. } else { 40. });
        if n.pinned {
            head = head.child(icon(&PIN, 11.).color(p.accent))
        }
        block = block.child(
            head.child(eyebrow(&n.group, p))
                .child(code(count.to_string(), 10.5, p.soft.alpha(0.7)))
                .child(el().h(1.).grow(1.).fill(p.line)),
        );
    }
    // Hover is a quiet fill. The keyboard cursor adds a thin bar and never follows the pointer.
    let mut line = row()
        .key(format!("row-{i}"))
        .w_full()
        .h(56.)
        .items_center()
        .px(12.)
        .gap(16.)
        .radius(4.)
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .role("button")
        .label(n.title.clone())
        .on_press(move |s: &mut State| {
            s.selected = Some(i);
            s.act("open")
        });
    if chosen {
        line = line.fill(p.ink.alpha(0.06)).child(
            el().absolute(0., 18.)
                .size(2., 20.)
                .radius(1.)
                .fill(p.accent),
        )
    }
    let mut meta = col().items_end().gap(4.).child(code(&n.date, 11., p.soft));
    if !n.folder.is_empty() && s.model.folder.is_empty() {
        meta = meta.child(code(&n.folder, 11., p.soft.alpha(0.75)).max_w(150.))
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
                .gap(4.)
                .child(label(&n.title, 15., 600., p.ink).w_full())
                .child(label(excerpt, 13., 430., p.soft).w_full()),
        )
        .child(meta),
    )
}
/// A borderless action with its shortcut, for the header and empty states.
fn action(sym: &'static Icon, what: &'static str, keys: &str, id: &'static str, p: Palette) -> El {
    button(
        row()
            .items_center()
            .gap(7.)
            .child(icon(sym, 15.).color(p.soft))
            .child(label(what, 13., 500., p.body))
            .child(keycap(keys, p).ml(2.)),
        id,
        what,
        p,
    )
    .h(30.)
    .px(9.)
}
fn actions(p: Palette) -> El {
    row()
        .key("actions")
        .items_center()
        .gap(4.)
        .ml(-9.)
        .child(action(&SEARCH, "Open note", "⌘K", "find", p))
        .child(action(&OPEN, "Open folder", "⇧⌘O", "vault", p))
        .child(action(&PEN, "New note", "⌘N", "new", p))
}
pub fn banner(s: &State, id: &str, w: f32, h: f32, p: Palette) -> Option<El> {
    let px = s.banner(id)?;
    Some(
        el().key("banner")
            .absolute(0., 0.)
            .size(w, h)
            .pixels_fit(&px, rune::SurfaceFit::Fill)
            .mask_fade_y(0., if p.light { 0.5 } else { 0.42 }),
    )
}
pub fn view(s: &State, p: Palette, w: f32, _h: f32) -> El {
    let m = &s.model;
    let pad = ((w - 760.) * 0.5).max(28.);
    let mut root = backdrop(col().key("library").w_full().h_full(), p);
    let art = banner(s, &s.settings.banner, w, 210., p);
    let tall = art.is_some();
    if let Some(art) = art {
        root = root.child(art)
    }
    let mut meta = row().items_center().gap(8.).child(code(
        format!(
            "{} {}",
            m.notes.len(),
            if m.notes.len() == 1 { "note" } else { "notes" }
        ),
        11.5,
        p.soft,
    ));
    meta = meta.child(code("·", 11.5, p.soft)).child(code(
        s.settings
            .root
            .file_name()
            .map_or("Vault".into(), |x| x.to_string_lossy().into_owned()),
        11.5,
        p.soft,
    ));
    let title = if m.folder.is_empty() {
        "All notes".to_owned()
    } else {
        m.folder.rsplit('/').next().unwrap_or(&m.folder).to_owned()
    };
    let header = col()
        .w_full()
        .px(pad)
        .pt(if tall { 112. } else { 72. })
        .pb(10.)
        .gap(6.)
        .child(
            text(title)
                .font(tok::TextStyle {
                    tracking: -1.,
                    ..font(32., 700.)
                })
                .color(p.ink)
                .truncate(),
        )
        .child(meta)
        .child(actions(p).mt(10.))
        .child(chips(s, p).mt(6.).ml(-9.));
    root = root.child(header);
    if s.loading && m.notes.is_empty() {
        root = root.child(col().w_full().grow(1.).center().child(label(
            "Opening notes…",
            14.,
            460.,
            p.soft,
        )));
    } else if m.notes.is_empty() {
        root = root.child(
            col()
                .key("empty")
                .w_full()
                .center()
                .grow(1.)
                .gap(6.)
                .pb(60.)
                .child(label(
                    if m.folder.is_empty() {
                        "Nothing here yet"
                    } else {
                        "This folder is empty"
                    },
                    16.,
                    600.,
                    p.ink,
                ))
                .child(label(
                    "Plain Markdown files, saved as you type.",
                    13.,
                    440.,
                    p.soft,
                )),
        );
    } else {
        root = root.child(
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
                            m.notes.len(),
                            56.,
                            |_: &State, i| format!("entry-{i}").into(),
                            move |s: &State, i| entry(s, i, p),
                        ),
                ),
        );
    }
    root.child(toolbar(s, p, w))
}
