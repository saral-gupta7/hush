//! Telescope-style pickers over a blurred page: notes (⌘K) and themes (⇧⌘T).
use super::*;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Theme {
    pub name: String,
    pub id: String,
    pub light: bool,
    pub colors: Vec<String>,
}
pub static THEMES: LazyLock<Vec<Theme>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../web/themes.json")).unwrap());

/// A Telescope pane: a hairline box with its title set into the top border.
fn pane(title: &str, right: Option<El>, body: El, p: Palette) -> El {
    let fill = if p.glass { p.pop.alpha(0.9) } else { p.pop };
    let mut head = row()
        .absolute(10., -8.)
        .h(16.)
        .px(6.)
        .gap(8.)
        .items_center()
        .fill(fill)
        .child(text(title.to_owned()).font(mono(11., 600.)).color(p.accent));
    if let Some(r) = right {
        head = head.child(r)
    }
    let mut c = col()
        .radius(4.)
        .border(1., p.ink.alpha(if p.light { 0.16 } else { 0.14 }))
        .fill(fill)
        .child(col().w_full().h_full().clip_rounded(4.).child(body))
        .child(head);
    if p.glass {
        c = c.backdrop_blur(BackdropBlur::new(24.).saturate(1.5))
    }
    lift(c, p)
}
fn result(s: &State, i: usize, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = Some(i) == s.selected;
    let mut r = row()
        .h(26.)
        .w_full()
        .items_center()
        .px(8.)
        .gap(6.)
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
    let spans = n
        .hits
        .iter()
        .filter(|[a, b]| n.title.get(*a..*b).is_some())
        .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(700.))
        .collect();
    let command = n.folder == "Command";
    r = r.child(
        text(if chosen { "›" } else { " " })
            .font(mono(13., 700.))
            .color(p.accent)
            .w(10.),
    );
    if command {
        r = r.child(code(":", 12., p.soft))
    } else if !n.folder.is_empty() {
        r = r.child(code(format!("{}/", n.folder), 11.5, p.soft.alpha(0.75)).max_w(170.))
    }
    r = r.child(
        rich(n.title.clone(), spans)
            .font(font(13.5, if chosen { 560. } else { 440. }))
            .color(if chosen { p.ink } else { p.body })
            .truncate()
            .min_w(0.)
            .grow(1.),
    );
    if n.pinned {
        r = r.child(icon(&PIN, 11.).color(p.accent))
    }
    if !command {
        r = r.child(code(&n.date, 10.5, p.soft.alpha(0.7)))
    }
    r
}
/// The highlighted note as Neovim would show it: numbered lines, lightly coloured, wrapped.
fn preview(n: &Note, p: Palette) -> El {
    let mut content = col().w_full().pt(14.).pb(14.).pr(14.);
    let mut fence = false;
    for (i, line) in n.content.lines().take(240).enumerate() {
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
        content = content.child(
            row()
                .w_full()
                .gap(12.)
                .child(
                    text(format!("{:>3}", i + 1))
                        .font(mono(11., 400.))
                        .color(p.soft.alpha(0.55))
                        .w(26.)
                        .pt(2.),
                )
                .child(
                    text(if line.is_empty() {
                        " ".to_owned()
                    } else {
                        line.to_owned()
                    })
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
pub fn notes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let m = &s.model;
    let command = m.query.starts_with('>');
    let width = (w - 48.).min(1000.);
    let y = (h * 0.09).clamp(48., 84.);
    let height = (h - y - 64.).clamp(240., 540.);
    let show = m.preview && width > 700. && !m.notes.is_empty() && !command;
    let left = if show { width * 0.46 } else { width };
    let total = s.library.notes.len();
    let count = if command {
        format!("{}", m.notes.len())
    } else {
        format!("{}/{}", m.notes.len(), total)
    };
    let field = text_input(&s.search, mono(14., 450.))
        .label("Find a note")
        .autofocus()
        .single_line()
        .placeholder(
            if command {
                "command…"
            } else {
                "note title…"
            },
            p.soft.alpha(0.7),
        )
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
                tx.scroll_into_view("match-0")
            }
        })
        .on_submit(|s: &mut State, _| s.act("open"));
    let prompt = row()
        .h(36.)
        .w_full()
        .px(10.)
        .gap(8.)
        .items_center()
        .child(text("❯").font(mono(14., 700.)).color(p.accent))
        .child(field.key("query").grow(1.).h(22.))
        .child(code(count, 11.5, p.soft))
        .child(
            button(
                icon(&SPLIT, 15.).color(if m.preview { p.accent } else { p.soft }),
                "split",
                "Toggle preview  ⌘\\",
                p,
            )
            .h(24.)
            .px(4.),
        );
    let list = if m.notes.is_empty() {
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
                    "no note with that title"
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
                    "new",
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
            .py(4.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        m.notes.len(),
                        26.,
                        |_: &State, i| format!("match-{i}").into(),
                        move |s: &State, i| result(s, i, p),
                    ),
            )
    };
    let caption = if command { "Commands" } else { "Notes" };
    let results = pane(
        caption,
        None,
        col()
            .w_full()
            .h_full()
            .pt(4.)
            .child(prompt)
            .child(el().w_full().h(1.).fill(p.accent.alpha(0.45)))
            .child(list),
        p,
    )
    .w(left)
    .h_full();
    let mut panes = row().w_full().h(height).gap(10.).child(results);
    if show && let Some(n) = s.selected.and_then(|i| m.notes.get(i)) {
        let file = n.id.rsplit('/').next().unwrap_or(&n.id).to_owned();
        panes = panes.child(
            pane(
                &file,
                Some(code(
                    format!("{}w", n.content.split_whitespace().count()),
                    10.5,
                    p.soft,
                )),
                preview(n, p),
                p,
            )
            .grow(1.)
            .min_w(0.)
            .h_full(),
        )
    }
    let hint = |k: &str, what: &str| {
        row()
            .gap(5.)
            .items_center()
            .child(code(k, 11., p.accent))
            .child(code(what, 11., p.soft))
    };
    let mut keys = row()
        .w_full()
        .h(22.)
        .items_center()
        .justify_center()
        .gap(16.)
        .child(hint("↑↓", "move"))
        .child(hint("↵", if command { "run" } else { "open" }));
    if !command {
        keys = keys
            .child(hint("⌘N", "create"))
            .child(hint("⌘P", "pin"))
            .child(hint("⇧⌘P", "commands"))
    }
    keys = keys.child(hint("esc", "close"));
    let panel = appear(
        col()
            .key("finder")
            .absolute((w - width) * 0.5, y)
            .w(width)
            .gap(10.)
            .modal_tx(true, |s: &mut State, _| s.act("close"))
            .child(panes)
            .child(keys),
    );
    base.child(scrim(p, "close")).child(panel)
}

/// Themes for the picker. With no query: the current theme, then dark, then light.
pub fn theme_matches(q: &str, current: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        let now = THEMES.iter().position(|t| t.id == current);
        let mut out: Vec<usize> = now.into_iter().collect();
        for light in [false, true] {
            out.extend((0..THEMES.len()).filter(|&i| THEMES[i].light == light && Some(i) != now))
        }
        return out;
    }
    let mut found: Vec<(i32, usize)> = THEMES
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let kind = if t.light { "light" } else { "dark" };
            workspace::fuzzy(&t.name, &q)
                .map(|x| x.0)
                .or_else(|| kind.starts_with(&q).then_some(1))
                .map(|score| (score, i))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|x| x.1).collect()
}
fn strip(t: &Theme) -> El {
    let mut r = row().h(16.).w(48.).radius(2.).clip_rounded(2.);
    for i in [0, 1, 3, 5, 6] {
        r = r.child(el().h_full().grow(1.).fill(hex(&t.colors[i]).unwrap()))
    }
    r
}
pub fn themes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let matches = theme_matches(&s.theme_query.text, &s.settings.theme);
    let grouped = s.theme_query.text.trim().is_empty();
    let width = 460f32.min(w - 40.);
    let y = (h * 0.12).clamp(52., 110.);
    let rows = matches.len().clamp(1, 10) as f32;
    let list_h = rows * 34. + if grouped { 3. * 28. } else { 0. } + 12.;
    let field = text_input(&s.theme_query, font(16., 420.))
        .label("Search themes")
        .autofocus()
        .single_line()
        .placeholder("colorscheme…", p.soft)
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(1.))
        .on_edit(|s: &mut State| &mut s.theme_query)
        .on_input_key(workspace::keys)
        .on_input_change(|s: &mut State, tx| {
            s.theme_pick = 0;
            s.preview_theme();
            tx.instant();
            tx.scroll_into_view("tm-0")
        })
        .on_submit(|s: &mut State, _| s.act("theme-apply"));
    let mut list = col().w_full().px(6.).py(6.).gap(2.);
    for (row_i, &ti) in matches.iter().enumerate() {
        let t = &THEMES[ti];
        let chosen = row_i == s.theme_pick;
        let saved = s.settings.theme == t.id;
        if grouped {
            let prev = row_i.checked_sub(1).map(|j| THEMES[matches[j]].light);
            let head = match (row_i, prev) {
                (0, _) => Some("Current"),
                (1, _) => Some(if t.light { "Light" } else { "Dark" }),
                (_, Some(false)) if t.light => Some("Light"),
                _ => None,
            };
            if let Some(head) = head {
                list = list.child(
                    row()
                        .h(28.)
                        .w_full()
                        .px(10.)
                        .pt(8.)
                        .items_center()
                        .child(eyebrow(head, p)),
                )
            }
        }
        let mut r = row()
            .key(format!("tm-{row_i}"))
            .h(32.)
            .w_full()
            .px(10.)
            .gap(12.)
            .radius(3.)
            .items_center()
            .role("button")
            .label(t.name.clone())
            .on_press(move |s: &mut State| {
                s.theme_pick = row_i;
                s.act("theme-apply")
            });
        if chosen {
            r = r.fill(p.accent.alpha(if p.light { 0.12 } else { 0.15 }))
        } else {
            r = r.hover_fill(p.hover)
        }
        r = r.child(strip(t)).child(
            label(
                &t.name,
                14.,
                if chosen { 580. } else { 470. },
                if chosen { p.ink } else { p.body },
            )
            .grow(1.)
            .min_w(0.),
        );
        if saved {
            r = r.child(icon(&CHECK, 15.).color(p.accent))
        }
        list = list.child(r)
    }
    if matches.is_empty() {
        list = list.child(row().h(42.).w_full().center().child(label(
            "No theme by that name",
            13.5,
            480.,
            p.soft,
        )))
    }
    let panel = float(
        glass(
            col()
                .key("dialog-theme")
                .absolute((w - width) * 0.5, y)
                .w(width)
                .radius(6.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(
                    row()
                        .h(52.)
                        .w_full()
                        .px(16.)
                        .gap(10.)
                        .items_center()
                        .child(icon(&THEME, 17.).color(p.accent))
                        .child(field.key("theme-query").grow(1.).h(26.))
                        .child(code(
                            format!("{}/{}", matches.len(), THEMES.len()),
                            12.,
                            p.soft,
                        )),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    col()
                        .key("theme-list")
                        .w_full()
                        .h(list_h.min(h - y - 150.))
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
            0.8,
        ),
        p,
    );
    base.child(scrim(p, "close")).child(panel)
}
