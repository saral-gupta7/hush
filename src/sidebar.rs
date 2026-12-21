//! The sidebar: pinned notes as pictures, folders, then what was edited last. Everything else sits
//! beside it on a raised card.
use super::*;

pub const WIDE: f32 = 248.;
/// Notes listed under Recent.
const RECENT: usize = 40;
/// Folder pictures in an order that keeps neighbours apart in colour.
const SCENES: &[&str] = &[
    "fuji-dusk",
    "matcha",
    "yozakura",
    "aizome",
    "momiji",
    "washi",
    "tokyo-night",
    "gruvbox-dark",
    "rose-pine-dawn",
    "kintsugi",
    "yoru",
    "fuji-dawn",
    "rose-pine",
    "gruvbox-light",
];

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
        self.shelf = notes
            .iter()
            .filter(|n| pins.is_some_and(|p| p.contains(&n.id)))
            .take(3)
            .map(|n| (*n).clone())
            .collect();
        self.recent = notes.into_iter().take(RECENT).cloned().collect();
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
    /// Each folder has a scene of its own. Loose notes take the theme's.
    pub fn scene(&self, folder: &str) -> &'static str {
        let top = folder.split('/').next().unwrap_or("");
        match self.counts.iter().position(|(f, _)| f == top) {
            Some(i) => SCENES[i % SCENES.len()],
            None => ART
                .iter()
                .find(|a| a.0 == self.model.art)
                .map_or(ART[0].0, |a| a.0),
        }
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
/// A folder's scene, cropped to a small square.
pub fn picture(s: &State, folder: &str, size: f32, p: Palette) -> El {
    let e = el()
        .size(size, size)
        .radius(match size {
            ..20. => 3.5,
            ..40. => 6.,
            _ => 8.,
        })
        .border(1., p.ink.alpha(0.1));
    match s.thumb(s.scene(folder)) {
        Some(px) => e.pixels_fit(&px, rune::SurfaceFit::Fill),
        None => e.fill(p.accent.alpha(0.3)),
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
fn tile(s: &State, n: &Note, p: Palette) -> El {
    let on = s.model.page == "editor" && s.current.as_ref().is_some_and(|c| c.id == n.id);
    let act = format!("open:{}", n.id);
    let mut t = col()
        .key(format!("tile-{}", n.id))
        .role("button")
        .label(n.title.clone())
        .help(n.title.clone())
        .w((WIDE - 20.) / 3.)
        .py(6.)
        .gap(6.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.act(&act))
        .child(picture(s, &n.folder, 52., p));
    if on {
        t = t.fill(p.ink.alpha(0.09))
    }
    t.child(
        label(
            &n.title,
            11.5,
            if on { 560. } else { 440. },
            if on { p.ink } else { p.soft },
        )
        .max_w((WIDE - 20.) / 3. - 10.),
    )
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
        .h(30.)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(picture(s, name, 16., p))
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
fn recent(s: &State, n: &Note, p: Palette) -> El {
    let on = s.model.page == "editor" && s.current.as_ref().is_some_and(|c| c.id == n.id);
    let act = format!("open:{}", n.id);
    let place = if n.folder.is_empty() {
        "Loose note"
    } else {
        &n.folder
    };
    let mut r = row()
        .key(format!("recent-{}", n.id))
        .role("button")
        .label(n.title.clone())
        .w_full()
        .h(46.)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .items_center()
        .hover_fill(p.hover)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(picture(s, &n.folder, 28., p))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(&n.title, 12.5, 540., if on { p.ink } else { p.body }).w_full())
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .items_center()
                        .child(label(place, 11., 420., p.soft).grow(1.).min_w(0.))
                        .child(code(&n.date, 10., p.soft.alpha(0.8))),
                ),
        );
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
    let mut list = col().w_full().px(8.).pb(16.);
    if !s.shelf.is_empty() {
        let mut tiles = row().w_full().px(2.);
        for n in &s.shelf {
            tiles = tiles.child(tile(s, n, p))
        }
        list = list.child(heading("Pinned", p).mt(0.)).child(tiles)
    }
    if !s.counts.is_empty() {
        list = list
            .child(heading("Folders", p))
            .child(folder(s, "", s.library.notes.len(), p));
        for (name, count) in &s.counts {
            list = list.child(folder(s, name, *count, p))
        }
    }
    if !s.recent.is_empty() {
        list = list.child(heading("Recent", p));
        for n in &s.recent {
            list = list.child(recent(s, n, p))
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
        .child(view(s, p, h, bar))
        .child(
            el().w(w - WIDE - 8.)
                .h(h - 16.)
                .mt(8.)
                .radius(8.)
                .shadow(1., 3., p.shade().alpha(if p.light { 0.08 } else { 0.4 }))
                .border(1., p.ink.alpha(if p.light { 0.12 } else { 0.1 }))
                .child(
                    el().key("card")
                        .w_full()
                        .h_full()
                        .clip_rounded(7.)
                        .child(page),
                ),
        )
}
