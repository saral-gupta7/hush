//! The sidebar: folders on home, joined by pinned and recent notes while one is open. Everything else
//! sits beside it on a raised card.
use super::*;

pub const WIDE: f32 = 224.;
/// Notes listed under Recent.
const RECENT: usize = 40;
const PINNED: usize = 12;
impl State {
    /// Whether the sidebar is on screen in a window this wide.
    pub fn framed(&self, w: f32) -> bool {
        self.settings.sidebar && w >= 820. && matches!(self.base(), "all" | "editor")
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
            .filter(|f| !f.contains('/'))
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
    }
    /// A small copy of a banner, decoded once.
    pub fn thumb(&self, id: &'static str) -> Option<Pixels> {
        if let Some(px) = self.thumbs.borrow().get(id) {
            return Some(px.clone());
        }
        let bytes = SMALL.iter().find(|a| a.0 == id)?.1;
        let (w, h, data) = rune::raster_rgba_contain(bytes, 200, 200, ImageLimits::new()).ok()?;
        let px = Pixels::from_rgba(w, h, data);
        self.thumbs.borrow_mut().insert(id, px.clone());
        Some(px)
    }
}
fn heading(name: &str, p: Palette) -> El {
    row()
        .w_full()
        .h(28.)
        .px(10.)
        .mt(18.)
        .items_center()
        .child(eyebrow(name, p))
}
fn folder(s: &State, name: &str, count: usize, p: Palette) -> El {
    let on = s.base() == "all" && s.model.folder == name;
    let act = format!("filter:{name}");
    let shown = if name.is_empty() { "All notes" } else { name };
    let mut r = row()
        .key(format!("side-{name}"))
        .role("button")
        .label(format!("Show {shown}"))
        .w_full()
        .h(28.)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(
            label(shown, 12.5, 460., if on { p.ink } else { p.body })
                .grow(1.)
                .min_w(0.),
        )
        .child(code(count.to_string(), 10.5, p.soft.alpha(0.8)));
    if on {
        r = r.fill(p.ink.alpha(0.09))
    }
    r
}
/// A note by name, with the light it was written in.
fn note(s: &State, kind: &str, n: &Note, p: Palette) -> El {
    let on = s.model.page == "editor" && s.current.as_ref().is_some_and(|c| c.id == n.id);
    let act = format!("open:{}", n.id);
    let mut r = row()
        .key(format!("{kind}-{}", n.id))
        .role("button")
        .label(n.title.clone())
        .w_full()
        .h(28.)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(
            label(&n.title, 12.5, 460., if on { p.ink } else { p.body })
                .grow(1.)
                .min_w(0.),
        )
        .child(day::mark(n, p));
    if on {
        r = r.fill(p.ink.alpha(0.09))
    }
    r
}
pub fn view(s: &State, p: Palette, h: f32, bar: f32) -> El {
    let head = row()
        .h(bar + 6.)
        .w_full()
        .pr(8.)
        .items_center()
        .child(space().h_full().window_drag())
        .child(tool(&SEARCH, "find", "Find a note  ⌘K", p))
        .child(tool(&PEN, "new", "New note  ⌘N", p))
        .child(tool(&SIDE, "sidebar", "Hide sidebar  ⌘\\", p));
    // Home already lists every note, so the sidebar only narrows it down.
    let open = s.base() == "editor";
    let mut list = col()
        .w_full()
        .px(8.)
        .pb(16.)
        .child(heading("Folders", p).mt(0.))
        .child(folder(s, "", s.library.notes.len(), p));
    for (name, count) in &s.counts {
        list = list.child(folder(s, name, *count, p))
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
    let vault = s
        .settings
        .root
        .file_name()
        .map_or("Vault".into(), |x| x.to_string_lossy().into_owned());
    let foot = row()
        .w_full()
        .h(44.)
        .pl(8.)
        .pr(8.)
        .items_center()
        .child(
            row()
                .key("vault-name")
                .role("button")
                .label("Open another folder")
                .help(airy("Open another folder  ⇧⌘O"))
                .h(30.)
                .px(10.)
                .gap(8.)
                .grow(1.)
                .min_w(0.)
                .radius(5.)
                .items_center()
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.act("vault"))
                .child(icon(&OPEN, 14.).color(p.soft))
                .child(label(vault, 12.5, 480., p.body).min_w(0.)),
        )
        .child(tool(&THEME, "theme", "Themes  ⇧⌘T", p))
        .child(tool(&MORE, "more", "Settings  ⌘,", p));
    col()
        .key("sidebar")
        .w(WIDE)
        .h(h)
        .child(head)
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
}
/// Sidebar and page, side by side. The page is a card raised off the sidebar's ground.
pub fn frame(s: &State, page: El, p: Palette, (w, h): (f32, f32), bar: f32) -> El {
    let ground = Palette {
        bg: if p.light {
            p.bg.mix(p.ink, 0.055)
        } else {
            p.bg.mix(p.shade(), 0.5)
        },
        framed: false,
        ..p
    };
    backdrop(row().w_full().h_full(), ground)
        // In the hush the whole window becomes the page.
        .child(day::loud(
            el().key("still").absolute(0., 0.).size(w, h).fill(p.bg),
            s,
        ))
        .child(day::quiet(view(s, p, h, bar), s))
        .child(
            el().w(w - WIDE - 8.)
                .h(h - 16.)
                .mt(8.)
                .child(day::quiet(
                    el().key("edge")
                        .absolute(0., 0.)
                        .w_full()
                        .h_full()
                        .radius(8.)
                        .shadow(1., 3., p.shade().alpha(if p.light { 0.08 } else { 0.4 }))
                        .border(1., p.ink.alpha(if p.light { 0.12 } else { 0.1 })),
                    s,
                ))
                .child(
                    el().key("card")
                        .w_full()
                        .h_full()
                        .clip_rounded(7.)
                        .child(page),
                ),
        )
}
