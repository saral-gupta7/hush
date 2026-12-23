//! The sidebar: folders on home, joined by pinned and recent notes while one is open. Everything else
//! sits beside it on a raised card.
use super::*;

pub const WIDE: f32 = 224.;
/// The narrowest window with room for it.
pub const WINDOW: f32 = 820.;
/// Notes listed under Recent.
const RECENT: usize = 40;
const PINNED: usize = 12;
impl State {
    /// Whether the sidebar is on screen in a window this wide.
    pub fn framed(&self, w: f32) -> bool {
        self.settings.sidebar && w >= WINDOW && !self.hushed()
    }
    /// Collect what the sidebar lists. Runs with every refresh, not every frame.
    pub fn index(&mut self) {
        let pins = self.settings.pins.get(&self.settings.root);
        let mut notes: Vec<&Note> = self.library.notes.iter().collect();
        notes.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.id.cmp(&b.id)));
        // A note is listed once: pinned, or else recent.
        let (pinned, rest): (Vec<&Note>, Vec<&Note>) = notes
            .into_iter()
            .partition(|n| pins.is_some_and(|p| p.contains(&n.id)));
        self.shelf = pinned.into_iter().take(PINNED).cloned().collect();
        self.recent = rest.into_iter().take(RECENT).cloned().collect();
        self.counts = self
            .library
            .folders
            .iter()
            .filter(|f| !f.is_empty())
            .map(|f| {
                let n = self
                    .library
                    .notes
                    .iter()
                    .filter(|n| std::path::Path::new(&n.folder).starts_with(f))
                    .count();
                (f.clone(), n)
            })
            .collect();
        self.count_days()
    }
}
/// How tall a line is. A compact page has a compact sidebar.
fn tall(s: &State) -> f32 {
    if s.settings.compact { 26. } else { 30. }
}
fn heading(name: &str, p: Palette) -> El {
    row()
        .w_full()
        .h(28.)
        .px(12.)
        .mt(16.)
        .items_center()
        .child(eyebrow(name, p))
}
/// A folder, as far in as it is deep, with its number when home can go there by one.
fn folder(s: &State, name: &str, count: usize, key: Option<usize>, p: Palette) -> El {
    let on = s.base() == "all" && s.model.folder == name;
    let act = format!("filter:{name}");
    let shown = match name {
        "" => "All notes",
        name => name.rsplit('/').next().unwrap_or(name),
    };
    let deep = name.matches('/').count().min(4) as f32;
    let mut r = row()
        .key(format!("side-{name}"))
        .role("button")
        .label(format!("Show {shown}"))
        .w_full()
        .h(tall(s))
        .pl(12. + deep * 14.)
        .pr(12.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act));
    if let Some(key) = key {
        r = r.child(code(key.to_string(), 11., p.soft.alpha(0.6)).w(8.))
    }
    let sign = if name.is_empty() { &NOTES } else { &FOLDER };
    r = r
        .child(icon(sign, 14.).color(if on { p.accent } else { p.soft.alpha(0.8) }))
        .child(
            label(shown, 13., 460., if on { p.ink } else { p.body })
                .grow(1.)
                .min_w(0.),
        )
        .child(code(count.to_string(), 12., p.soft.alpha(0.8)));

    if on {
        r = r.fill(p.ink.alpha(0.07))
    }
    r
}
/// The folders to list: those at the top, and under each one on the way to the open folder, its own.
fn tree<'a>(s: &'a State, open: &str) -> Vec<&'a (String, usize)> {
    fn under<'a>(s: &'a State, base: &str, open: &str, out: &mut Vec<&'a (String, usize)>) {
        for f in s.counts.iter().filter(|f| workspace::parent(&f.0) == base) {
            out.push(f);
            if std::path::Path::new(open).starts_with(&f.0) {
                under(s, &f.0, open, out)
            }
        }
    }
    let mut out = vec![];
    under(s, "", open, &mut out);
    out
}
/// A note by name.
fn note(s: &State, kind: &str, n: &Note, p: Palette) -> El {
    let on = s.model.page == "editor" && s.current.as_ref().is_some_and(|c| c.id == n.id);
    let act = format!("open:{}", n.id);
    let mut r = row()
        .key(format!("{kind}-{}", n.id))
        .role("button")
        .label(n.title.clone())
        .w_full()
        .h(tall(s))
        .px(12.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(
            icon(
                if kind == "pinned" {
                    &PIN
                } else {
                    n.kind.icon()
                },
                14.,
            )
            .color(if on { p.accent } else { p.soft.alpha(0.8) }),
        )
        .child(
            label(&n.title, 13., 460., if on { p.ink } else { p.body })
                .grow(1.)
                .min_w(0.),
        );
    if on {
        r = r.fill(p.ink.alpha(0.07))
    }
    r
}
pub fn view(s: &State, p: Palette, h: f32, bar: f32) -> El {
    // Home already lists every note, so there the sidebar only narrows it down.
    let open = s.base() == "editor";
    let mut list =
        col()
            .w_full()
            .px(8.)
            .pt(10.)
            .pb(16.)
            .child(folder(s, "", s.library.notes.len(), None, p));
    let near = if open { vec![] } else { s.rail().1 };
    let at = if open { "" } else { s.model.folder.as_str() };
    for (name, count) in tree(s, at) {
        let key = near.iter().position(|f| f == name).map(|i| i + 1);
        list = list.child(folder(s, name, *count, key.filter(|k| *k < 10), p))
    }
    for (kind, title, notes) in [
        ("pinned", "Pinned", &s.shelf),
        ("recent", "Recent", &s.recent),
    ] {
        if open && !notes.is_empty() {
            list = list.child(heading(title, p));
            for n in notes {
                list = list.child(note(s, kind, n, p))
            }
        }
    }
    let foot = row()
        .w_full()
        .h(editor::LOW)
        .pr(4.)
        .items_center()
        .child(
            row()
                .key("vault-name")
                .role("button")
                .label("Open another folder")
                .help(airy("Open another folder  ⇧⌘O"))
                .h_full()
                .px(20.)
                .grow(1.)
                .min_w(0.)
                .items_center()
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.act("vault"))
                .child(label(s.vault_name(), 12., 440., p.soft).min_w(0.)),
        )
        .child(
            tool(&PEN, "side-new", "New note  ⌘N", p)
                .h(24.)
                .on_press(|s: &mut State| s.act("new")),
        )
        .child(
            tool(&GEAR, "side-more", "Settings  ⌘,", p)
                .h(24.)
                .on_press(|s: &mut State| s.act("more")),
        );
    col()
        .key("side-panel")
        .size(WIDE, h)
        .fill(if p.glass {
            p.chrome.alpha(p.veil * 0.6)
        } else {
            p.chrome
        })
        .child(row().h(bar).w_full().window_drag())
        .child(
            col()
                .key("side-list")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .mask_fade_y(0.0, 0.05)
                .child(list),
        )
        .child(foot)
        .child(el().absolute(WIDE - 1., 0.).size(1., h).fill(p.line))
}
/// Quick in the middle, soft at both ends. Nothing fades: the page is pushed aside and pulled back.
fn slide() -> rune::Curve {
    rune::Curve::tween(0.22, rune::Easing::cubic(0.45, 0., 0.15, 1.))
}
/// The page, and the sidebar just outside the window until it is asked for.
pub fn frame(s: &State, p: Palette, (w, h): (f32, f32), bar: f32) -> El {
    let open = s.framed(w);
    let on = Palette { framed: open, ..p };
    let left = if open { WIDE } else { 0. };
    let page = match s.base() {
        "editor" => editor::view(s, on, w - left, h, bar),
        _ => library::view(s, on, w - left, h, bar),
    };
    let mut side = el()
        .key("side")
        .absolute(0., 0.)
        .size(WIDE, h)
        .offset(if open { 0. } else { -WIDE }, 0.)
        .offset_motion(slide());
    if !open {
        side = side.inert().a11y_hidden()
    }
    backdrop(el().w_full().h_full(), p)
        .child(side.child(quiet::quiet(view(s, p, h, bar), s)))
        .child(
            el().key("card")
                .absolute(left, 0.)
                .size(w - left, h)
                .frame_motion(slide())
                .hold_landing_width()
                .child(page),
        )
}
