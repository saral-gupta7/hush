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

/// A bordered box with a small mono title row, Telescope's prompt/results/preview panes.
fn pane(title: &str, right: El, body: El, p: Palette) -> El {
    lift(
        glass(
            col()
                .radius(8.)
                .child(
                    row()
                        .h(32.)
                        .w_full()
                        .px(14.)
                        .items_center()
                        .gap(8.)
                        .child(eyebrow(title, p))
                        .child(space())
                        .child(right),
                )
                .child(body),
            p,
            0.74,
        ),
        p,
    )
}
fn result(s: &State, i: usize, p: Palette) -> El {
    let n = &s.model.notes[i];
    let chosen = Some(i) == s.selected;
    let mut r = row()
        .h(38.)
        .w_full()
        .items_center()
        .px(12.)
        .gap(11.)
        .radius(5.)
        .label(n.title.clone())
        .role("button")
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
        r = r.fill(p.accent.alpha(0.16)).child(
            el().absolute(0., 10.)
                .size(3., 18.)
                .radius(2.)
                .fill(p.accent),
        )
    }
    let spans = n
        .hits
        .iter()
        .filter(|[a, b]| n.title.get(*a..*b).is_some())
        .map(|[a, b]| Span::new(*a, *b).color(p.match_color).weight(680.))
        .collect();
    let command = n.folder == "Command";
    r = r
        .child(
            icon(if command { &PROMPT } else { note_icon(n) }, 16.).color(if chosen {
                p.accent
            } else {
                p.soft
            }),
        )
        .child(
            rich(n.title.clone(), spans)
                .font(font(14.5, if chosen { 560. } else { 430. }))
                .color(if chosen { p.ink } else { p.body })
                .truncate()
                .min_w(0.)
                .grow(1.),
        );
    if n.pinned {
        r = r.child(icon(&PIN, 12.).color(if chosen { p.accent } else { p.soft }))
    }
    if !n.folder.is_empty() && !command {
        r = r.child(code(&n.folder, 11., p.soft).max_w(120.))
    }
    r
}
fn preview(n: &Note, p: Palette) -> El {
    let file = n.id.rsplit('/').next().unwrap_or(&n.id);
    let crumb = row()
        .w_full()
        .gap(6.)
        .items_center()
        .child(code(
            if n.folder.is_empty() {
                "Vault"
            } else {
                &n.folder
            },
            11.5,
            p.soft,
        ))
        .child(code("/", 11.5, p.soft.alpha(0.6)))
        .child(code(file, 11.5, p.body).min_w(0.).grow(1.))
        .child(code(&n.date, 11.5, p.soft));
    let mut content = col()
        .w_full()
        .gap(11.)
        .px(22.)
        .pt(6.)
        .pb(24.)
        .child(crumb)
        .child(
            text(n.title.clone())
                .font(font(24., 680.))
                .color(p.ink)
                .wrap()
                .w_full()
                .mt(4.),
        );
    for line in n
        .content
        .lines()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .take(80)
    {
        let clean = line.trim_start_matches('#').trim_start();
        if clean == n.title {
            continue;
        }
        let heading = line.starts_with('#');
        let style = if heading {
            font(16., 640.)
        } else {
            tok::TextStyle {
                line_height: 22.,
                ..font(14., 420.)
            }
        };
        content = content.child(
            text(clean.to_owned())
                .w_full()
                .wrap()
                .font(style)
                .color(if heading { p.ink } else { p.body }),
        );
    }
    col()
        .key(format!("preview-{}", n.id))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(content)
        .scroll(ScrollSpec::default())
        .mask_fade_y(0., 0.08)
}
fn prompt_icon(p: Palette) -> El {
    icon(&PROMPT, 18.).color(p.accent)
}
pub fn notes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let m = &s.model;
    let command = m.query.starts_with('>');
    let width = (w - 64.).min(980.);
    let y = (h * 0.11).clamp(56., 96.);
    let height = (h - y - 64.).min(560.);
    let show = m.preview && width > 700. && !m.notes.is_empty() && !command;
    let left = if show { width * 0.47 } else { width };
    let total = s.library.notes.len();
    let count = if command {
        format!("{}", m.notes.len())
    } else {
        format!("{}/{}", m.notes.len(), total)
    };
    let field = text_input(&s.search, font(18., 420.))
        .label("Find a note")
        .autofocus()
        .single_line()
        .placeholder(
            if command {
                "Run a command…"
            } else {
                "Find a note by title…"
            },
            p.soft,
        )
        .color(p.ink)
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(1.))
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
    let prompt = lift(
        glass(
            row()
                .h(54.)
                .w_full()
                .radius(8.)
                .px(16.)
                .gap(10.)
                .items_center()
                .child(prompt_icon(p))
                .child(field.key("query").grow(1.).h(28.))
                .child(code(count, 12., p.soft))
                .child(button(
                    icon(&SPLIT, 17.).color(if m.preview { p.accent } else { p.soft }),
                    "split",
                    "Toggle preview  ⌘\\",
                    p,
                )),
            p,
            0.8,
        ),
        p,
    );
    let list = if m.notes.is_empty() {
        let q = m.query.trim();
        col()
            .w_full()
            .grow(1.)
            .center()
            .gap(8.)
            .pb(20.)
            .child(label(
                if command {
                    "No matching command"
                } else {
                    "No note with that title"
                },
                15.,
                560.,
                p.body,
            ))
            .child(if command || q.is_empty() {
                el()
            } else {
                button(
                    row()
                        .gap(8.)
                        .items_center()
                        .child(label(format!("Create “{q}”"), 13.5, 560., p.accent))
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
            .px(6.)
            .pb(6.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        m.notes.len(),
                        38.,
                        |_: &State, i| format!("match-{i}").into(),
                        move |s: &State, i| result(s, i, p),
                    ),
            )
    };
    let caption = if command {
        "Commands"
    } else if m.query.is_empty() {
        "Recent"
    } else {
        "Matches"
    };
    let results = pane(
        caption,
        code(
            if command { "> " } else { "title" }.to_owned(),
            10.5,
            p.soft.alpha(0.7),
        ),
        list,
        p,
    )
    .w_full()
    .grow(1.)
    .min_h(0.);
    let mut panes = row()
        .w_full()
        .h(height)
        .gap(10.)
        .child(col().w(left).h_full().gap(10.).child(prompt).child(results));
    if show && let Some(n) = s.selected.and_then(|i| m.notes.get(i)) {
        panes = panes.child(
            pane(
                "Preview",
                code(
                    format!("{} words", n.content.split_whitespace().count()),
                    10.5,
                    p.soft.alpha(0.7),
                ),
                preview(n, p),
                p,
            )
            .grow(1.)
            .min_w(0.)
            .h_full(),
        )
    }
    let mut keys = row()
        .w_full()
        .h(30.)
        .items_center()
        .justify_center()
        .gap(18.)
        .child(hint(&["↑", "↓"], "Move", p))
        .child(hint(&["↵"], if command { "Run" } else { "Open" }, p));
    if !command {
        keys = keys
            .child(hint(&["⌘N"], "Create", p))
            .child(hint(&["⌘P"], "Pin", p))
            .child(hint(&[">"], "Commands", p))
    }
    keys = keys.child(hint(&["esc"], "Close", p));
    let panel = appear(
        col()
            .key("finder")
            .absolute((w - width) * 0.5, y)
            .w(width)
            .gap(12.)
            .modal_tx(true, |s: &mut State, _| s.act("close"))
            .child(panes)
            .child(keys),
    );
    base.child(scrim(p, "close")).child(panel)
}

/// Fuzzy theme names, keeping the curated order for an empty query.
pub fn theme_matches(q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    let mut found: Vec<(i32, usize)> = THEMES
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            if q.is_empty() {
                return Some((0, i));
            }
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
    let mut r = row().h(22.).w(58.).radius(3.).clip_rounded(3.);
    for i in [0, 1, 3, 5, 6] {
        r = r.child(el().h_full().grow(1.).fill(hex(&t.colors[i]).unwrap()))
    }
    r
}
pub fn themes(s: &State, base: El, p: Palette, w: f32, h: f32) -> El {
    let matches = theme_matches(&s.theme_query.text);
    let width = 460f32.min(w - 40.);
    let y = (h * 0.12).clamp(52., 110.);
    let rows = matches.len().clamp(1, 9) as f32;
    let list_h = rows * 44. + 12.;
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
        let mut r = row()
            .key(format!("tm-{row_i}"))
            .h(42.)
            .w_full()
            .px(10.)
            .gap(12.)
            .radius(5.)
            .items_center()
            .role("button")
            .label(t.name.clone())
            .on_pointer_move(move |s: &mut State, _| {
                if s.theme_pick != row_i {
                    s.theme_pick = row_i;
                    s.preview_theme()
                }
            })
            .on_press(move |s: &mut State| {
                s.theme_pick = row_i;
                s.act("theme-apply")
            });
        if chosen {
            r = r.fill(p.ink.alpha(0.08)).border(1., p.ink.alpha(0.12))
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
        list = list.child(r.child(code(if t.light { "light" } else { "dark" }, 11., p.soft)))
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
                .radius(10.)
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
