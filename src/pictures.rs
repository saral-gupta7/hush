//! Pictures: the ones inside notes, decoded off the main thread and kept while they are near, and
//! the user's own banners, which can be moved, zoomed and made shorter.
use super::*;
use regex::Regex;
use std::{
    collections::HashMap,
    ops::Range,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Enough for the widest column on a dense screen, and for a banner across the window.
const PAGE: (u32, u32) = (1400, 900);
const WIDE: (u32, u32) = (2400, 1400);
/// Decoded pictures kept at once, unless the pages on screen hold more.
const KEPT: usize = 24;
/// Bytes of pictures kept from pages that aren't on screen, so going back to one is instant.
const SPARE: usize = 24 << 20;
/// Pictures looked for in one note.
const MANY: usize = 60;
/// Heights a banner can be dragged to.
pub const TALL: std::ops::RangeInclusive<f32> = 110. ..=460.;
pub const CLOSE: f32 = 4.;

static EMBED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"!\[([^\]\n]*)\]\(([^)"\n]+(?:"(?:\\.|[^"\\\n])*"\s*)?|[^)\n]+)\)|!\[\[([^\]\n|#]+(?:#(?:xywh|rotate|flip|align|border|dim)=[^\]\n|]*)?)(?:\|([^\]\n]*))?\]\]"#,
    )
    .unwrap()
});
pub fn is_picture(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    )
}
/// A picture written into a note: where, what file, what it shows in words, the caption under it, and a
/// width if one was given.
pub struct Embed {
    pub at: Range<usize>,
    pub file: String,
    pub alt: String,
    pub cap: Option<String>,
    pub wide: Option<f32>,
    /// The part of it to show, as shares of its width and height.
    pub crop: Option<Part>,
    pub pose: Pose,
}
/// How a picture is turned, where in the column it stands, whether it has a line around it and how dim it
/// is. With nothing said about those two, the settings decide.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pose {
    /// Quarter turns clockwise, after it is mirrored.
    pub turn: u8,
    pub flip: bool,
    pub side: Side,
    pub edge: Option<bool>,
    /// How much of its light is taken away, in hundredths.
    pub dim: Option<u8>,
}
/// A picture is never darker than this, so it can always be made out.
pub const DARKEST: u8 = 60;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    #[default]
    Left,
    Center,
    Right,
}
impl Pose {
    pub fn plain(self) -> bool {
        self.turn == 0 && !self.flip
    }
    pub fn turned(self) -> Self {
        Self {
            turn: (self.turn + 1) % 4,
            ..self
        }
    }
    /// Mirrored left to right the way it is seen now.
    pub fn mirrored(self) -> Self {
        Self {
            turn: (4 - self.turn) % 4,
            flip: !self.flip,
            ..self
        }
    }
    /// Where a part of the picture is once it is turned.
    pub fn seen(self, [x, y, w, h]: Part) -> Part {
        let x = if self.flip { 1. - x - w } else { x };
        (0..self.turn).fold([x, y, w, h], |[x, y, w, h], _| [1. - y - h, x, h, w])
    }
    /// The other way round: from what is seen to the picture itself.
    pub fn source(self, part: Part) -> Part {
        let [x, y, w, h] = (0..self.turn).fold(part, |[x, y, w, h], _| [y, 1. - x - w, h, w]);
        [if self.flip { 1. - x - w } else { x }, y, w, h]
    }
    pub fn size<T>(self, (w, h): (T, T)) -> (T, T) {
        if self.turn % 2 == 1 { (h, w) } else { (w, h) }
    }
}
/// A part of a picture: left, top, width and height, each from 0 to 1.
pub type Part = [f32; 4];
pub const WHOLE: Part = [0., 0., 1., 1.];
/// How a crop is written after a file's name. It is the web's own way to name a part of a picture, and
/// the rest is written in the same manner, so an app that doesn't know them shows the picture whole.
const PART: &str = "xywh=percent:";
const TAGS: [&str; 6] = [
    "#xywh=", "#rotate=", "#flip=", "#align=", "#border=", "#dim=",
];
/// A file's name, the part of it that was asked for, and how it is turned.
fn part(file: &str) -> (&str, Option<Part>, Pose) {
    let Some(at) = TAGS.iter().filter_map(|t| file.find(t)).min() else {
        return (file, None, Pose::default());
    };
    let (mut crop, mut pose) = (None, Pose::default());
    for spec in file[at + 1..].split('&') {
        if let Some(spec) = spec.strip_prefix(PART) {
            let n: Vec<f32> = spec
                .split(',')
                .filter_map(|v| v.trim().parse::<f32>().ok())
                .map(|v| v / 100.)
                .collect();
            if let [x, y, w, h] = n[..] {
                let fits = x >= 0.
                    && y >= 0.
                    && w >= 0.01
                    && h >= 0.01
                    && x + w <= 1.002
                    && y + h <= 1.002;
                crop = fits.then_some([x, y, w, h])
            }
        } else if let Some((key, v)) = spec.split_once('=') {
            match (key, v.trim()) {
                ("rotate", v) => {
                    pose.turn = v
                        .parse::<i32>()
                        .map_or(0, |d| (d.div_euclid(90)).rem_euclid(4) as u8)
                }
                ("flip", "x") => pose.flip = true,
                ("align", "center") => pose.side = Side::Center,
                ("align", "right") => pose.side = Side::Right,
                ("border", v @ ("0" | "1")) => pose.edge = Some(v == "1"),
                ("dim", v) => pose.dim = v.parse().ok().map(|d: u8| d.min(DARKEST)),
                _ => {}
            }
        }
    }
    (&file[..at], crop, pose)
}
/// Where the file's address is in a picture's text, with what follows its name.
fn address(md: &str) -> Range<usize> {
    if md.starts_with("![[") {
        return 3..md.find(['|', ']']).unwrap_or(md.len());
    }
    let from = md.find("](").map_or(md.len(), |x| x + 2);
    let rest = &md[from..];
    // An address in angle brackets ends with one. Another ends at its title, or with the link.
    let end = match rest.starts_with('<') {
        true => rest.find('>'),
        false => rest.find(" \"").or_else(|| rest.rfind(')')),
    };
    from..from + end.unwrap_or(rest.len())
}
/// A picture's text with another part of it on show, and turned another way.
pub fn with_shape(md: &str, crop: Option<Part>, pose: Pose) -> String {
    let mut spec = vec![];
    if let Some(c) = crop {
        let n = c.map(|v| ((v * 1000.).round() / 10.).to_string());
        spec.push(format!("{PART}{}", n.join(",")))
    }
    if pose.turn > 0 {
        spec.push(format!("rotate={}", pose.turn as u32 * 90))
    }
    if pose.flip {
        spec.push("flip=x".into())
    }
    match pose.side {
        Side::Left => {}
        Side::Center => spec.push("align=center".into()),
        Side::Right => spec.push("align=right".into()),
    }
    // A Hush from before these two only knows an address by one of the others at its start.
    if spec.is_empty() && (pose.edge.is_some() || pose.dim.is_some()) {
        spec.push("align=left".into())
    }
    if let Some(edge) = pose.edge {
        spec.push(format!("border={}", edge as u8))
    }
    if let Some(dim) = pose.dim {
        spec.push(format!("dim={dim}"))
    }
    let spec = if spec.is_empty() {
        String::new()
    } else {
        format!("#{}", spec.join("&"))
    };
    let at = address(md);
    let old = &md[at.clone()];
    let name = &old[..TAGS
        .iter()
        .filter_map(|t| old.find(t))
        .min()
        .unwrap_or(old.len())];
    format!("{}{name}{spec}{}", &md[..at.start], &md[at.end..])
}
/// A picture's text naming another file in the same folder.
pub fn with_file(md: &str, file: &str) -> String {
    let at = address(md);
    let old = &md[at.clone()];
    let end = TAGS
        .iter()
        .filter_map(|t| old.find(t))
        .min()
        .unwrap_or(old.len());
    let from = old[..end].rfind('/').map_or(0, |x| x + 1);
    let bracket = old.starts_with('<');
    let mut name = String::new();
    for c in file.chars() {
        match c {
            ' ' | '(' | ')' | '%' if !md.starts_with("![[") && !bracket => {
                name += &format!("%{:02X}", c as u32)
            }
            c => name.push(c),
        }
    }
    let open = if bracket && from == 0 { "<" } else { "" };
    format!(
        "{}{}{open}{name}{}{}",
        &md[..at.start],
        &old[..from],
        &old[end..],
        &md[at.end..]
    )
}
/// Every picture in a piece of text, in Markdown's form and in Obsidian's.
pub fn embeds(text: &str) -> impl Iterator<Item = Embed> + '_ {
    EMBED.captures_iter(text).filter_map(|c| {
        let at = c.get(0)?.range();
        if let Some(file) = c.get(2) {
            let file = file.as_str().trim();
            // A title can follow the address, and angle brackets can hold it.
            let (file, title) = file.split_once(" \"").unwrap_or((file, ""));
            let cap = title.strip_suffix('"').map(unquoted);
            let (file, crop, pose) = part(file.trim_matches(['<', '>']));
            let file = decode(file);
            if file.contains("://") {
                return None;
            }
            let (alt, wide) = match c[1].rsplit_once('|') {
                Some((alt, n)) if n.parse::<f32>().is_ok() => (alt, n.parse().ok()),
                _ => (&c[1], None),
            };
            return Some(Embed {
                at,
                file,
                alt: alt.trim_end_matches('\\').into(),
                cap: cap.filter(|c| !c.trim().is_empty()),
                wide,
                crop,
                pose,
            });
        }
        let (file, crop, pose) = part(c[3].trim());
        let file = file.to_owned();
        // `|320`, `|a caption`, or both.
        let (cap, wide) = c.get(4).map_or((None, None), |w| labels(w.as_str()));
        is_picture(&file).then(|| Embed {
            at,
            alt: file.clone(),
            cap: cap.map(str::to_owned),
            wide: wide.and_then(|w| w.trim().parse().ok()),
            crop,
            pose,
            file,
        })
    })
}
/// The caption and the width that follow a name in Obsidian's form.
fn labels(rest: &str) -> (Option<&str>, Option<&str>) {
    let number = |t: &str| t.trim().parse::<f32>().is_ok();
    let (cap, wide) = match rest.rsplit_once('|') {
        Some((cap, n)) if number(n) => (cap, Some(n)),
        // One that is only a number has a mark after it, so it isn't taken for a width.
        Some((cap, "")) => (cap, None),
        _ if number(rest) => ("", Some(rest)),
        _ => (rest, None),
    };
    (Some(cap).filter(|c| !c.trim().is_empty()), wide)
}
/// Obsidian's form, put together again.
fn wiki(name: &str, cap: Option<&str>, wide: Option<&str>) -> String {
    let mut out = format!("![[{name}");
    if let Some(cap) = cap {
        out += &format!("|{cap}");
        if wide.is_none() && cap.trim().parse::<f32>().is_ok() {
            out.push('|')
        }
    }
    if let Some(w) = wide {
        out += &format!("|{w}")
    }
    out + "]]"
}
fn unwiki(md: &str) -> Option<(&str, &str)> {
    let body = md.strip_prefix("![[")?;
    let body = body.strip_suffix("]]").unwrap_or(body);
    Some(body.split_once('|').unwrap_or((body, "")))
}
fn unquoted(t: &str) -> String {
    let mut out = String::new();
    let mut all = t.chars().peekable();
    while let Some(c) = all.next() {
        match (c, all.peek()) {
            ('\\', Some('"' | '\\')) => out.extend(all.next()),
            _ => out.push(c),
        }
    }
    out
}
/// A picture's text with other words under it, or with none.
pub fn with_caption(md: &str, cap: &str) -> String {
    let cap = cap.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((name, rest)) = unwiki(md) {
        let cap = cap.replace(['|', '[', ']'], "");
        let cap = Some(cap.trim()).filter(|c| !c.is_empty());
        return wiki(name, cap, labels(rest).1);
    }
    let mut end = address(md).end;
    if md[end..].starts_with('>') {
        end += 1
    }
    if cap.is_empty() {
        return format!("{})", &md[..end]);
    }
    let cap = cap.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{} \"{cap}\")", &md[..end])
}
/// A line as it reads, with a picture's caption, or else these words, where its text is.
pub fn worded(line: &str, other: fn(&Embed) -> String) -> std::borrow::Cow<'_, str> {
    if !line.contains("![") {
        return line.into();
    }
    let (mut out, mut from) = (String::new(), 0);
    for e in embeds(line) {
        out += &line[from..e.at.start];
        out += &e.cap.clone().unwrap_or_else(|| other(&e));
        from = e.at.end
    }
    (out + &line[from..]).into()
}
/// A picture's text with another width in it, or with none.
pub fn with_width(md: &str, wide: Option<u32>) -> String {
    if let Some((name, rest)) = unwiki(md) {
        let wide = wide.map(|w| w.to_string());
        return wiki(name, labels(rest).0, wide.as_deref());
    }
    let end = md.find("](").unwrap_or(md.len());
    let (head, body, tail) = ("![", md.get(2..end).unwrap_or(""), &md[end..]);
    let name = match body.rsplit_once('|') {
        Some((name, n)) if n.trim().parse::<f32>().is_ok() => name,
        _ => body,
    };
    match wide {
        Some(w) => format!("{head}{name}|{w}{tail}"),
        None => format!("{head}{name}{tail}"),
    }
}
/// The size a picture is drawn at. One with no width of its own is never made larger than it is or
/// taller than most of a page.
pub fn fit((x, y): (f32, f32), wide: Option<f32>, column: f32) -> (f32, f32) {
    let k = match wide {
        Some(w) => w.clamp(SMALL, column.max(SMALL)) / x,
        None => (column / x).min(460. / y).min(1.),
    };
    (x * k, y * k)
}
/// How large a picture, or the part of it on show, is by itself.
pub fn shape(px: &Pixels, crop: Option<Part>, pose: Pose) -> (f32, f32) {
    let (w, h) = px.size();
    let c = crop.unwrap_or(WHOLE);
    pose.size((w as f32 * c[2], h as f32 * c[3]))
}
/// A picture filling `x` by `y` with the part of it on show, as dim as its pose says.
pub fn show(px: &Pixels, crop: Option<Part>, pose: Pose, size: (f32, f32)) -> El {
    let pic = drawn(px, crop, pose, size, None);
    match pose.dim {
        // Its own shape in black over it, so what is clear stays clear.
        Some(dim) if dim > 0 => {
            let shade = Color::BLACK.alpha(dim as f32 * 0.01);
            let over = drawn(px, crop, pose, size, Some(shade));
            let over = el().absolute(0., 0.).inert().child(over);
            el().size(size.0, size.1).child(pic).child(over)
        }
        _ => pic,
    }
}
fn drawn(
    px: &Pixels,
    crop: Option<Part>,
    pose: Pose,
    (x, y): (f32, f32),
    shade: Option<Color>,
) -> El {
    let fill = |e: El| {
        let e = e.pixels_fit(px, rune::SurfaceFit::Fill);
        match shade {
            Some(c) => e.pixels_tint(c),
            None => e,
        }
    };
    if !pose.plain() {
        // Drawn the way it is, then mirrored and turned about its middle.
        let (w, h) = pose.size((x, y));
        let mut pic = drawn(px, crop, Pose::default(), (w, h), shade);
        if pose.flip {
            pic = pic.scale_xy(-1., 1.)
        }
        return el().size(x, y).child(
            el().absolute((x - w) * 0.5, (y - h) * 0.5)
                .size(w, h)
                .rotate(pose.turn as f32 * std::f32::consts::FRAC_PI_2)
                .child(pic),
        );
    }
    let e = el().size(x, y);
    let Some([left, top, w, h]) = crop else {
        return fill(e.radius(6.));
    };
    let (big_w, big_h) = (x / w, y / h);
    e.clip_rounded(6.).child(fill(
        el().absolute(-left * big_w, -top * big_h)
            .size(big_w, big_h),
    ))
}
/// A very thin line around a picture.
pub fn ringed(pic: El, (x, y): (f32, f32), c: Color) -> El {
    el().size(x, y).child(pic).child(
        el().absolute(0., 0.)
            .size(x, y)
            .radius(6.)
            .inert()
            .border(0.5, c),
    )
}
/// The air between a picture and its caption, and the least room one has under a small picture.
const AIR: f32 = 9.;
const SLIGHT: f32 = 180.;
/// A picture with its caption under it, small and in soft ink, centred on it. It keeps to the picture's
/// width, unless that is slight and there is `room` on both sides of it. The second value is the height of
/// both.
pub fn captioned(
    s: &State,
    start: usize,
    (pic, x, y): (El, f32, f32),
    cap: Option<&str>,
    room: (f32, f32),
    (size, press, p): (f32, bool, Palette),
) -> (El, f32) {
    let typing = press && s.naming == Some(start);
    let words = match cap {
        _ if typing => s.prompt.text.as_str(),
        Some(cap) => cap,
        None => return (pic, y),
    };
    const ASK: &str = "Write a caption";
    let face = font((size * 0.82).max(10.), 420.).lh((size * 0.82).max(10.) * 1.5);
    let most = x.max(SLIGHT.min(x + room.0 + room.1));
    let how = rune::text::RichLayoutOptions::new().wrap_anywhere();
    let seen = if words.is_empty() { ASK } else { words };
    let (w, h) = rune::text::measure_with(seen, &[], face, Some(most), how);
    let wide = (w.ceil() + if typing { 6. } else { 1. }).min(most.max(1.));
    let left = ((x - wide) * 0.5).clamp(-room.0, (room.1 + x - wide).max(-room.0));
    let high = h.max(face.size * 1.5).ceil();
    let under = el().absolute(left, y + AIR).size(wide, high);
    let under = if typing {
        under.child(
            text_input(&s.prompt, face)
                .key("caption")
                .label("Caption")
                .autofocus()
                .placeholder(ASK, p.soft.alpha(0.6))
                .color(p.body)
                .align(rune::Align::Center)
                .caret(p.accent, p.accent.alpha(0.24))
                .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
                .caret_blink(s.settings.blink)
                .on_edit(|s: &mut State| &mut s.prompt)
                .on_input_key(workspace::keys)
                .on_focus_lost(|s: &mut State, tx| s.end_caption(true, tx))
                .w(wide)
                .h(high),
        )
    } else {
        let mut words = text(words.to_owned())
            .font(face)
            .color(p.soft)
            .wrap_anywhere()
            .align(rune::Align::Center)
            .w(wide);
        if press {
            words = words
                .key(format!("caption-of-{start}"))
                .cursor(rune::Cursor::Text)
                .on_press(move |s: &mut State, tx: &mut Tx| s.begin_caption(start, tx))
        }
        under.child(words)
    };
    let tall = y + AIR + high;
    (el().size(x, tall).child(pic).child(under), tall)
}
impl State {
    /// Whether a picture has a line around it.
    pub fn edge_of(&self, e: &Embed) -> bool {
        e.pose.edge.unwrap_or(self.settings.borders)
    }
    /// How a picture is drawn, with what the settings say where it says nothing itself.
    pub fn pose_of(&self, e: &Embed) -> Pose {
        Pose {
            dim: Some(e.pose.dim.unwrap_or(self.settings.dim)),
            ..e.pose
        }
    }
    /// Take a step of a picture's light away, or give all of it back after the last step.
    pub fn dim_picture(&mut self, at: usize, tx: &mut Tx) {
        const STEP: u8 = 20;
        let Some(e) = self.embed_at(at) else { return };
        let now = e.pose.dim.unwrap_or(self.settings.dim);
        let next = if now >= DARKEST {
            0
        } else {
            (now / STEP + 1) * STEP
        };
        let dim = (next != self.settings.dim).then_some(next);
        let r = at..at + e.at.end;
        let md = with_shape(&self.edit.text[r.clone()], e.crop, Pose { dim, ..e.pose });
        self.replace_picture(r, &md, tx)
    }
    /// Write under a picture, where the words will be.
    pub fn begin_caption(&mut self, at: usize, tx: &mut Tx) {
        if self.naming.is_some() {
            self.end_caption(true, tx)
        }
        let Some(e) = self.embed_at(at).filter(|_| !self.reading) else {
            return;
        };
        self.raw = None;
        self.viewing = None;
        self.cropping = None;
        self.edit.set_caret(at);
        self.prompt = TextEdit::new(e.cap.as_deref().unwrap_or(""));
        self.prompt.set_caret(self.prompt.text.len());
        self.naming = Some(at);
        tx.focus_when_shown("caption", false);
        tx.scroll_into_view("caption")
    }
    pub fn end_caption(&mut self, keep: bool, tx: &mut Tx) {
        let Some(at) = self.naming.take() else { return };
        let words = std::mem::take(&mut self.prompt).text.clone();
        let Some(e) = self.embed_at(at).filter(|_| keep) else {
            return;
        };
        if e.cap.as_deref().unwrap_or("") != words.trim() {
            let r = at..at + e.at.end;
            let md = with_caption(&self.edit.text[r.clone()], &words);
            self.replace_picture(r, &md, tx)
        }
    }
    /// Keys while a caption is written.
    pub fn caption_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        match e.key {
            Key::Enter | Key::Tab => self.end_caption(true, tx),
            Key::Escape => self.end_caption(false, tx),
            _ => return false,
        }
        tx.instant();
        true
    }
    /// Give a picture a thin line around it, or take it away.
    pub fn edge_picture(&mut self, at: usize, tx: &mut Tx) {
        let Some(e) = self.embed_at(at) else { return };
        let on = !self.edge_of(&e);
        let edge = (on != self.settings.borders).then_some(on);
        let r = at..at + e.at.end;
        let md = with_shape(&self.edit.text[r.clone()], e.crop, Pose { edge, ..e.pose });
        self.replace_picture(r, &md, tx)
    }
}
/// The narrowest a picture can be dragged.
const SMALL: f32 = 60.;
/// A picture being resized by one of its corners.
#[derive(Clone, Copy)]
pub struct Sizing {
    /// Where the picture is in the text.
    pub at: usize,
    /// The size it had when the corner was taken hold of.
    was: (f32, f32),
    pub now: f32,
    left: bool,
    top: bool,
}
impl Sizing {
    /// How far the picture moves so that the corner opposite the held one stays put, for one that
    /// stands on that side of the column.
    fn shift(&self, (x, y): (f32, f32), side: Side) -> (f32, f32) {
        let by = self.was.0 - x;
        (
            match (side, self.left) {
                (Side::Left, true) => by,
                (Side::Right, false) => -by,
                (Side::Center, true) => by * 0.5,
                (Side::Center, false) => -by * 0.5,
                _ => 0.,
            },
            if self.top { self.was.1 - y } else { 0. },
        )
    }
}
/// The width a corner dragged this far gives, keeping the picture's shape.
pub fn pull((x, y): (f32, f32), (dx, dy): (f32, f32), column: f32) -> f32 {
    let along = (dx * x + dy * y) / (x * x + y * y).max(1.);
    (x * (1. + along)).clamp(SMALL, column.max(SMALL))
}
/// A picture with a round handle on each corner, there when it is `on` or under the pointer. Drag one
/// to resize it, double-click one for the usual size. The second value is the height it takes up.
pub fn framed(
    s: &State,
    at: usize,
    (x, y): (f32, f32),
    column: f32,
    pic: El,
    // The side it stands on, unless it shares its row.
    side: Option<Side>,
    (on, tone, p): (bool, Color, Palette),
) -> (El, f32) {
    const HIT: f32 = 22.;
    const DOT: f32 = 10.;
    let held = s.sizing.filter(|z| z.at == at);
    let (ox, oy) = held
        .zip(side)
        .map_or((0., 0.), |(z, side)| z.shift((x, y), side));
    // A picture held by its top grows upwards, so what is under it waits.
    let tall = held
        .filter(|z| z.top && side.is_some())
        .map_or(y, |z| z.was.1);
    let mut e = el()
        .key(format!("frame-{at}"))
        .size(x, tall)
        .hover_group()
        .child(pic.absolute(ox, oy));
    if on || held.is_some() {
        let ring = el().key("ring").absolute(ox, oy).size(x, y).inert();
        e = e.child(ring.border(1.5, tone))
    }
    if held.is_none() && x > 90. && y > 60. {
        let many = match x {
            x if x > 180. => 4,
            x if x > 150. => 3,
            _ => 1,
        };
        let wide = many as f32 * 28. + 4.;
        e = e.child(
            el().key("tools")
                .absolute(x - wide - 8., 8.)
                .size(wide, 32.)
                .child(tools(at, on, many, p)),
        )
    }
    for (n, (left, top)) in [(true, true), (false, true), (true, false), (false, false)]
        .into_iter()
        .enumerate()
    {
        let dot = el()
            .absolute((HIT - DOT) * 0.5, (HIT - DOT) * 0.5)
            .size(DOT, DOT)
            .radius(DOT * 0.5)
            .fill(p.bg)
            .border(1.5, tone);
        let dot = if on || held.is_some() {
            dot
        } else {
            dot.group_opacity(0., 1.)
        };
        let (cx, cy) = (if left { 0. } else { x }, if top { 0. } else { y });
        e = e.child(
            el().key(format!("corner-{at}-{n}"))
                .absolute(ox + cx - HIT * 0.5, oy + cy - HIT * 0.5)
                .size(HIT, HIT)
                .label("Resize picture")
                .cursor(if left == top {
                    rune::Cursor::ResizeNwse
                } else {
                    rune::Cursor::ResizeNesw
                })
                .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                    if d.phase == rune::Phase::Down {
                        s.hold_row(at);
                        s.sizing = Some(Sizing {
                            at,
                            was: (x, y),
                            now: x,
                            left,
                            top,
                        })
                    }
                    if let Some(z) = &mut s.sizing {
                        let out = |d: f32, back: bool| if back { -d } else { d };
                        z.now = pull(z.was, (out(d.dx, left), out(d.dy, top)), column);
                    }
                    if d.phase == rune::Phase::Up
                        && let Some(z) = s.sizing.take()
                    {
                        let mut row = std::mem::take(&mut s.row);
                        if (z.now - z.was.0).abs() >= 1. && !d.cancelled {
                            match row.iter_mut().find(|r| r.0 == at) {
                                Some(r) => {
                                    r.1 = z.now;
                                    s.size_row(&row, tx)
                                }
                                None => s.resize_picture(at, Some(z.now), tx),
                            }
                        }
                    }
                    tx.instant()
                })
                .on_double_press(move |s: &mut State, tx: &mut Tx| {
                    s.sizing = None;
                    s.row.clear();
                    s.unsize(at, tx)
                })
                .child(dot),
        )
    }
    if held.is_some() {
        let tag = label(
            format!("{} \u{d7} {}", x.round(), y.round()),
            11.5,
            500.,
            p.ink,
        );
        e = e.child(
            row()
                .absolute(ox + (x - 84.) * 0.5, oy + y - 32.)
                .size(84., 22.)
                .radius(5.)
                .center()
                .fill(p.bg.alpha(0.9))
                .child(tag),
        )
    }
    (e, tall)
}
/// `%20` and its kin.
fn decode(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3
            }
            None => {
                out.push(b[i]);
                i += 1
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.into())
}

type File = (PathBuf, bool);
type Decoded = Option<(u32, u32, Vec<u8>)>;
enum Slot {
    Wait,
    Ready(Pixels),
    Bad,
}
/// Decoded pictures, and the thread that decodes them.
#[derive(Default)]
pub struct Shelf {
    kept: HashMap<File, (Slot, Option<SystemTime>, u64)>,
    clock: u64,
    /// The clock when the pictures on screen were last asked for.
    round: u64,
    jobs: Option<mpsc::Sender<File>>,
    done: Option<mpsc::Receiver<(File, Decoded)>>,
}
impl Shelf {
    /// Have a picture ready soon. One that changed on disk is read again.
    pub fn want(&mut self, path: &Path, wide: bool, wake: Option<&rune::Waker>) {
        let key = (path.to_owned(), wide);
        let stamp = path.metadata().and_then(|m| m.modified()).ok();
        self.clock += 1;
        if let Some(slot) = self.kept.get_mut(&key)
            && slot.1 == stamp
        {
            slot.2 = self.clock;
            return;
        }
        if self.jobs.is_none() {
            let (jobs, todo) = mpsc::channel::<File>();
            let (tx, done) = mpsc::channel();
            let wake = wake.cloned();
            std::thread::spawn(move || {
                for key in todo {
                    let (w, h) = if key.1 { WIDE } else { PAGE };
                    let px = crate::editor::image_data(&key.0)
                        .ok()
                        .and_then(|b| rune::raster_rgba_contain(&b, w, h, ImageLimits::new()).ok());
                    if tx.send((key, px)).is_err() {
                        return;
                    }
                    if let Some(wake) = &wake {
                        wake()
                    }
                }
            });
            self.jobs = Some(jobs);
            self.done = Some(done)
        }
        // An older copy stays up until the new one is ready.
        let old = match self.kept.remove(&key) {
            Some((Slot::Ready(px), ..)) => Slot::Ready(px),
            _ => Slot::Wait,
        };
        self.kept.insert(key.clone(), (old, stamp, self.clock));
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(key);
        }
        while self.kept.len() > KEPT {
            let Some(old) = self
                .kept
                .iter()
                // Never one the pages on screen have asked for.
                .filter(|(_, slot)| slot.2 <= self.round)
                .min_by_key(|(_, slot)| slot.2)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.kept.remove(&old);
        }
    }
    /// Let go of pictures nobody has asked for since `load_images` last began, the oldest first, until
    /// the rest of them take no more than `spare` bytes.
    pub fn tidy(&mut self, spare: usize) {
        let mut old: Vec<_> = self
            .kept
            .iter()
            .filter(|(_, slot)| slot.2 <= self.round)
            .map(|(key, slot)| {
                let (w, h) = match &slot.0 {
                    Slot::Ready(px) => px.size(),
                    _ => (0, 0),
                };
                (slot.2, w as usize * h as usize * 4, key.clone())
            })
            .collect();
        old.sort_by_key(|o| std::cmp::Reverse(o.0));
        let mut sum = 0;
        for (_, size, key) in old {
            sum += size;
            if sum > spare {
                self.kept.remove(&key);
            }
        }
    }
    /// Take in what the thread has finished. Returns whether there was any.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Some((key, px)) = self.done.as_ref().and_then(|d| d.try_recv().ok()) {
            if let Some(slot) = self.kept.get_mut(&key) {
                slot.0 = match px {
                    Some((w, h, data)) => Slot::Ready(Pixels::from_rgba(w, h, data)),
                    None => Slot::Bad,
                };
                any = true
            }
        }
        any
    }
    /// Put a finished picture on the shelf, for sample pages.
    pub fn put(&mut self, path: &Path, wide: bool, px: Pixels) {
        self.kept
            .insert((path.to_owned(), wide), (Slot::Ready(px), None, 0));
    }
    /// A picture that has been read, the larger copy of it first.
    pub fn ready(&self, path: &Path) -> Option<Pixels> {
        [true, false]
            .iter()
            .find_map(|big| match self.get(path, *big) {
                Some(Slot::Ready(px)) => Some(px.clone()),
                _ => None,
            })
    }
    fn get(&self, path: &Path, wide: bool) -> Option<&Slot> {
        self.kept.get(&(path.to_owned(), wide)).map(|s| &s.0)
    }
}
/// A picture as the page draws it.
pub enum Look {
    Ready(Pixels),
    /// Still being read.
    Wait,
}
/// How a banner sits in its strip: the point kept in view, how close, and how tall the strip is.
#[derive(serde::Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    /// 0 is the usual height.
    pub height: f32,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.,
            height: 0.,
        }
    }
}
/// A banner being moved: whose it is, how it was, and where the drag began.
pub struct Framing {
    pub key: String,
    was: Option<Frame>,
    from: Frame,
}
/// The settings key of home's banner.
pub const HOME: &str = "home";
impl State {
    /// Find and decode the pictures of every note on screen.
    pub fn load_images(&mut self) {
        if self.demo {
            return;
        }
        self.pics.round = self.pics.clock;
        let mut texts = vec![];
        if let Some(n) = &self.current {
            texts.push((n.folder.clone(), self.edit.text.clone()))
        }
        for pane in self.panes.cols.iter().flatten() {
            if let Some((n, text)) = self.pane_text(&pane.note) {
                texts.push((n.folder.clone(), text.to_owned()))
            }
        }
        for (folder, text) in texts {
            if !text.contains("![") {
                continue;
            }
            for e in embeds(&text).take(MANY) {
                let key = (folder.clone(), e.file);
                if self.found.get(&key).is_none_or(|p| !p.exists()) {
                    match self.find_picture(&key.0, &key.1) {
                        Some(path) => {
                            self.found.insert(key.clone(), path);
                        }
                        None => {
                            self.found.remove(&key);
                            continue;
                        }
                    }
                }
                // A part of a picture is taken from a larger copy, so it stays sharp.
                let large = e.crop.is_some() || self.viewing.is_some();
                self.pics.want(&self.found[&key], large, self.wake.as_ref())
            }
        }
        self.load_banners();
        self.pics.tidy(SPARE)
    }
    /// A picture's file: beside the note, from the top of the vault, or anywhere by its name.
    fn find_picture(&self, folder: &str, file: &str) -> Option<PathBuf> {
        let root = self.settings.root.canonicalize().ok()?;
        let named = || {
            let name = file.rsplit('/').next()?.to_lowercase();
            Some(root.join(self.library.pictures.get(&name)?))
        };
        [
            Some(root.join(folder).join(file)),
            Some(root.join(file)),
            Some(root.join("attachments").join(file)),
            named(),
        ]
        .into_iter()
        .flatten()
        .filter_map(|p| p.canonicalize().ok())
        .find(|p| p.starts_with(&root) && p.is_file())
    }
    /// What to draw for a picture in a note, or `None` when it can't be found or read.
    pub fn look(&self, folder: &str, file: &str) -> Option<Look> {
        let path = self.found.get(&(folder.to_owned(), file.to_owned()))?;
        // Whichever copy there is, the larger one first.
        let copies = [true, false].map(|big| self.pics.get(path, big));
        let ready = copies
            .iter()
            .flatten()
            .find(|s| matches!(s, Slot::Ready(_)));
        match ready.or(copies.iter().flatten().next())? {
            Slot::Ready(px) => Some(Look::Ready(px.clone())),
            Slot::Wait => Some(Look::Wait),
            Slot::Bad => None,
        }
    }
    /// The picture under the cursor of the open note, shown in place of its text.
    pub fn picture_at(&self, i: usize) -> Option<Range<usize>> {
        let folder = &self.current.as_ref()?.folder;
        let text = &self.edit.text;
        let (a, b) = crate::editor::line_at(text, i);
        if !text[a..b].contains("![") || crate::editor::fenced(text, a) {
            return None;
        }
        let all = || embeds(&text[a..b]).map(|e| (a + e.at.start..a + e.at.end, e.file));
        // Where two of them touch, it is the one that begins there.
        all()
            .find(|(r, _)| r.contains(&i))
            .or_else(|| all().find(|(r, _)| r.end == i))
            .filter(|(r, file)| self.raw != Some(r.start) && self.look(folder, file).is_some())
            .map(|(r, _)| r)
    }
    /// The width to draw the picture at this place in the text: the one being dragged, or its own.
    pub fn width_of(&self, at: usize, own: Option<f32>) -> Option<f32> {
        let held = self.row.iter().find(|r| r.0 == at).map(|r| r.1);
        self.sizing
            .filter(|z| z.at == at)
            .map(|z| z.now)
            .or(held)
            .or(own)
    }
    /// Write a picture's width into its text, or take it out.
    pub fn resize_picture(&mut self, at: usize, wide: Option<f32>, tx: &mut Tx) {
        let Some(e) = self.edit.text.get(at..).and_then(|t| embeds(t).next()) else {
            return;
        };
        if e.at.start != 0 {
            return;
        }
        let r = at..at + e.at.end;
        let new = with_width(&self.edit.text[r.clone()], wide.map(|w| w.round() as u32));
        if new == self.edit.text[r.clone()] {
            return;
        }
        self.replace_picture(r, &new, tx)
    }
    /// Put other text where a picture's was, and keep the cursor where it is.
    pub fn replace_picture(&mut self, r: Range<usize>, new: &str, tx: &mut Tx) {
        let caret = self.edit.focus;
        self.edit.set_selection(r.start, r.end);
        self.edit.insert(new);
        let end = r.start + new.len();
        self.edit.set_caret(match caret {
            c if c <= r.start => c,
            c if c < r.end => r.start,
            c => end + (c - r.end),
        });
        self.changed(tx)
    }
    /// Make the picture under the cursor a step larger or smaller. In a row the next one gives way.
    fn step_picture(&mut self, at: usize, k: f32, tx: &mut Tx) {
        let mut row = self.row_at(at);
        let Some(i) = row.iter().position(|r| r.0 == at) else {
            return;
        };
        let x = row[i].1;
        if row.len() == 1 {
            let column = self.column();
            return self.resize_picture(at, Some((x * k).clamp(SMALL, column)), tx);
        }
        let other = if i + 1 < row.len() { i + 1 } else { i - 1 };
        let by = (x * (k - 1.)).clamp(SMALL - x, row[other].1 - SMALL);
        row[i].1 += by;
        row[other].1 -= by;
        self.size_row(&row, tx)
    }
    /// Keys on a picture: each letter does one thing to it, and it is erased whole.
    pub fn picture_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.edit.anchor != self.edit.focus || e.mods.ctrl || e.mods.alt {
            return false;
        }
        let at = self.edit.focus;
        // Backspace takes what is before the cursor, also where two pictures touch.
        let before = (e.key == Key::Backspace && at > 0)
            .then(|| self.picture_at(self.edit.text.floor_char_boundary(at - 1)))
            .flatten()
            .filter(|r| r.end == at);
        let Some(r) = before.or_else(|| self.picture_at(at)) else {
            return false;
        };
        // With nothing selected, copying is about the picture.
        if e.is_command('c') && !e.mods.shift {
            self.copy_picture(r.start, tx);
            return true;
        }
        if e.mods.cmd || matches!(e.key, Key::Command(_)) {
            return false;
        }
        let typing = !self.settings.vim || self.vim.mode().typing();
        let erase = match &e.key {
            Key::Backspace => typing && at == r.end,
            Key::Delete => at == r.start,
            _ if typing || !self.vim.pending().is_empty() => false,
            Key::Enter => return self.picture_do(" ", r.start, tx),
            Key::Left | Key::Up => return self.along_row(r.start, false),
            Key::Right | Key::Down => return self.along_row(r.start, true),
            Key::Text(t) => match t.as_str() {
                "x" => true,
                "+" | "-" => {
                    self.step_picture(r.start, if t == "+" { 1.15 } else { 1. / 1.15 }, tx);
                    return true;
                }
                "=" => {
                    self.unsize(r.start, tx);
                    return true;
                }
                // Past either end of the row these move the way they always do.
                "h" | "k" => return self.along_row(r.start, false),
                "l" | "j" => return self.along_row(r.start, true),
                key => return self.picture_do(key, r.start, tx),
            },
            _ => false,
        };
        if erase {
            self.edit.set_selection(r.start, r.end);
            self.edit.insert("");
            self.changed(tx)
        }
        erase
    }
    /// What a letter does to a picture, on the page and while it is large.
    pub fn picture_do(&mut self, key: &str, at: usize, tx: &mut Tx) -> bool {
        tx.instant();
        match key {
            " " => self.enlarge(at),
            "r" => self.pose_picture(at, Pose::turned, tx),
            "f" => self.pose_picture(at, Pose::mirrored, tx),
            "m" => self.begin_marks(at),
            "t" => self.begin_caption(at, tx),
            "b" => self.edge_picture(at, tx),
            "D" => self.dim_picture(at, tx),
            "y" => self.copy_picture(at, tx),
            "c" => {
                self.begin_crop(at);
                tx.scroll_into_view("crop-foot")
            }
            "<" | ">" => self.align_picture(at, key == ">", tx),
            "J" => self.join_picture(at, tx),
            "K" => self.part_picture(at, tx),
            _ => return false,
        }
        true
    }
    /// Turn or mirror a picture as it is seen. One with a width of its own stays as large as it was.
    pub fn pose_picture(&mut self, at: usize, how: fn(Pose) -> Pose, tx: &mut Tx) {
        let Some(e) = self.embed_at(at) else { return };
        let pose = how(e.pose);
        let r = at..at + e.at.end;
        let mut md = with_shape(&self.edit.text[r.clone()], e.crop, pose);
        if pose.turn % 2 != e.pose.turn % 2
            && let Some(w) = e.wide
            && let Some(Look::Ready(px)) = self.look_here(&e.file)
        {
            let (x, y) = shape(&px, e.crop, e.pose);
            md = with_width(&md, Some((w * y / x).max(SMALL).round() as u32))
        }
        self.replace_picture(r, &md, tx)
    }
    /// What to draw for a picture of the open note.
    pub fn look_here(&self, file: &str) -> Option<Look> {
        self.look(&self.current.as_ref()?.folder, file)
    }
    /// The picture that is meant: the one under the cursor, or else the only one there is.
    pub fn meant(&self) -> Option<usize> {
        self.picture_at(self.edit.focus)
            .map(|r| r.start)
            .or(match self.gallery()[..] {
                [only] => Some(only),
                _ => None,
            })
    }
    /// Keep the cursor out of text that a picture stands for.
    pub fn off_picture(&self, i: usize) -> usize {
        let Some(r) = self.picture_at(i) else {
            return i;
        };
        if i == r.start || i == r.end {
            return i;
        }
        let normal = self.settings.vim && !self.vim.mode().typing();
        let more = !matches!(self.edit.text[r.end..].chars().next(), None | Some('\n'));
        // One step right goes over the picture when there is something after it.
        if normal && !(more && i == r.start + 1) {
            r.start
        } else {
            r.end
        }
    }
    /// The settings key for what is above the page on screen.
    fn frame_key(&self) -> Option<String> {
        if self.base() == "editor" {
            let n = self.current.as_ref()?;
            Some(self.note_key(&n.id))
        } else {
            Some(HOME.into())
        }
    }
    pub fn note_key(&self, id: &str) -> String {
        self.settings.root.join(id).to_string_lossy().into_owned()
    }
    pub fn frame(&self, key: &str) -> Frame {
        self.settings.frames.get(key).copied().unwrap_or_default()
    }
    /// One of the user's own banners.
    pub fn own_banner(&self, name: &str) -> Option<Pixels> {
        match self.pics.get(&vault::banners().join(name), true)? {
            Slot::Ready(px) => Some(px.clone()),
            _ => None,
        }
    }
    /// Ask for the banners in use.
    pub fn load_banners(&mut self) {
        let names = [self.home_banner(), self.note_banner()].map(|n| n.map(str::to_owned));
        if self.demo {
            return;
        }
        for name in names.into_iter().flatten() {
            self.pics
                .want(&vault::banners().join(name), true, self.wake.as_ref())
        }
    }
    /// Use a picture file as home's banner or the open note's, then let it be moved into place.
    pub fn use_banner(&mut self, file: &Path, home: bool) -> std::io::Result<()> {
        let id = format!("file:{}", vault::keep_banner(file)?);
        let key = if home {
            HOME.to_owned()
        } else {
            let Some(n) = &self.current else {
                return Ok(());
            };
            self.note_key(&n.id)
        };
        if home {
            self.settings.banner = id
        } else {
            self.settings.banners.insert(key.clone(), id);
        }
        self.settings.frames.remove(&key);
        self.panel.clear();
        self.persist();
        self.load_banners();
        self.begin_framing();
        Ok(())
    }
    pub fn pick_banner(&mut self, home: bool, tx: &mut Tx) {
        if self.demo || !home && self.current.is_none() {
            return;
        }
        tx.open_file(
            rune::FileDialogOptions::default()
                .filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]),
            move |s: &mut State, res, _| match res {
                Ok(Some(path)) => {
                    if let Err(e) = s.use_banner(&path, home) {
                        s.error = e.to_string()
                    }
                }
                Ok(None) => {}
                Err(e) => s.error = e.to_string(),
            },
        )
    }
    /// Start moving the banner on screen.
    pub fn begin_framing(&mut self) {
        let Some(key) = self.frame_key().filter(|_| self.banner_shown()) else {
            return;
        };
        let was = self.settings.frames.get(&key).copied();
        self.panel.clear();
        self.framing = Some(Framing {
            from: was.unwrap_or_default(),
            key,
            was,
        })
    }
    pub fn end_framing(&mut self, keep: bool) {
        let Some(f) = self.framing.take() else {
            return;
        };
        if !keep {
            match f.was {
                Some(was) => self.settings.frames.insert(f.key, was),
                None => self.settings.frames.remove(&f.key),
            };
        }
        self.persist()
    }
    fn reframe(&mut self, set: impl FnOnce(&mut Frame)) {
        if let Some(f) = &self.framing {
            let frame = self.settings.frames.entry(f.key.clone()).or_default();
            set(frame);
            frame.x = frame.x.clamp(0., 1.);
            frame.y = frame.y.clamp(0., 1.);
            frame.zoom = frame.zoom.clamp(1., CLOSE)
        }
    }
    /// Keys while a banner is being moved.
    pub fn framing_key(&mut self, e: &KeyEvent) -> bool {
        if self.framing.is_none() {
            return false;
        }
        let text = match &e.key {
            Key::Text(t) => t.as_str(),
            _ => "",
        };
        match (&e.key, text) {
            (Key::Enter, _) => self.end_framing(true),
            (Key::Escape, _) => self.end_framing(false),
            (Key::Left, _) | (_, "h") => self.reframe(|f| f.x -= 0.03),
            (Key::Right, _) | (_, "l") => self.reframe(|f| f.x += 0.03),
            (Key::Up, _) | (_, "k") => self.reframe(|f| f.y -= 0.03),
            (Key::Down, _) | (_, "j") => self.reframe(|f| f.y += 0.03),
            (_, "+" | "=") => self.reframe(|f| f.zoom *= 1.08),
            (_, "-" | "_") => self.reframe(|f| f.zoom /= 1.08),
            (_, "c") => {
                self.end_framing(true);
                self.act("banner-change")
            }
            (_, "d" | "x") => self.act("banner-remove"),
            _ => {}
        }
        true
    }
}
/// A picture filling `w` by `h` the way its frame says.
pub fn crop(px: &Pixels, f: Frame, w: f32, h: f32) -> El {
    let (iw, ih) = px.size();
    let k = (w / iw as f32).max(h / ih as f32) * f.zoom.clamp(1., CLOSE);
    let (big_w, big_h) = (iw as f32 * k, ih as f32 * k);
    el().size(w, h).clip_rounded(0.).child(
        el().absolute((w - big_w) * f.x, (h - big_h) * f.y)
            .size(big_w, big_h)
            .pixels_fit(px, rune::SurfaceFit::Fill),
    )
}
/// The ways a banner can end, and what they are called.
pub const EDGES: &[(&str, &str)] = &[
    ("fade", "Fade"),
    ("mist", "Mist"),
    ("halo", "Halo"),
    ("dots", "Dots"),
    ("blinds", "Blinds"),
    ("straight", "Straight"),
];
pub fn edge_name(id: &str) -> &'static str {
    EDGES.iter().find(|e| e.0 == id).unwrap_or(&EDGES[0]).1
}
/// Rows of dots that grow until nothing is left between them. White, to be drawn in the page's colour.
static DOTS: LazyLock<Pixels> = LazyLock::new(|| {
    // One dot wide, and staggered from row to row.
    const CELL: usize = 32;
    let data = (0..CELL * CELL * RANKS)
        .flat_map(|i| {
            let (x, y) = ((i % CELL) as f32 + 0.5, (i / CELL) as f32 + 0.5);
            let cell = CELL as f32;
            let mut seen = 0f32;
            for r in 0..=RANKS as i32 {
                let t = (r as f32 + 1.) / RANKS as f32;
                let size = cell * 0.72 * t.powf(1.25);
                for c in -1..=1 {
                    let odd = if r % 2 == 0 { 0.5 } else { 0. };
                    let (cx, cy) = ((c as f32 + 0.5 + odd) * cell, (r as f32 + 0.5) * cell);
                    let far = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                    seen = seen.max((size - far + 0.7).clamp(0., 1.))
                }
            }
            [255, 255, 255, (seen * 255.) as u8]
        })
        .collect();
    Pixels::from_rgba(CELL as u32, (CELL * RANKS) as u32, data)
});
const RANKS: usize = 9;
/// A banner whose lower edge gives way to the page.
pub fn edged(px: &Pixels, f: Frame, edge: &str, (w, h): (f32, f32), p: Palette) -> El {
    use std::f32::consts::PI;
    // Slow to begin and slow to end, so no line shows where it starts.
    let ease = |from: f32| {
        [1., 0.97, 0.86, 0.66, 0.42, 0.2, 0.06, 0.]
            .iter()
            .enumerate()
            .map(|(i, a)| (from + (1. - from) * i as f32 / 7., *a))
            .collect::<Vec<_>>()
    };
    let whole = || el().size(w, h);
    let picture = crop(px, f, w, h);
    match edge {
        "straight" => picture,
        // The same picture out of focus comes in over the sharp one before both are gone.
        "mist" => whole()
            .child(picture)
            .child(
                el().absolute(0., 0.)
                    .size(w, h)
                    .inert()
                    .child(crop(px, f, w, h).blur(16.))
                    .mask_linear(PI, [(0.1, 0.), (0.35, 0.5), (0.6, 1.)]),
            )
            .mask_linear(PI, ease(0.4)),
        "halo" => {
            let side = (w * 0.24).min(260.) / w;
            let half = ease(0.);
            let sides: Vec<_> = half
                .iter()
                .rev()
                .map(|(at, a)| ((1. - at) * side, *a))
                .chain(half.iter().map(|(at, a)| (1. - side + at * side, *a)))
                .collect();
            whole()
                .child(picture.mask_linear(PI * 0.5, sides))
                .mask_linear(PI, ease(0.3))
        }
        "dots" => {
            let cell = (h * 0.62 / RANKS as f32).clamp(6., 11.);
            let tall = cell * RANKS as f32;
            whole()
                .child(picture)
                .child(
                    el().absolute(0., h - tall)
                        .size(w, tall)
                        .inert()
                        .pixels_tile(&DOTS, [cell, tall])
                        .pixels_tint(p.bg),
                )
                .mask_linear(PI, [(0., 1.), (1. - cell * 2.5 / h, 1.), (1., 0.)])
        }
        "blinds" => {
            // The page shows between slats, a little more after each.
            const SLATS: usize = 9;
            let step = h * 0.6 / SLATS as f32;
            let from = h - step * SLATS as f32;
            whole()
                .child(picture)
                .children((0..SLATS).map(|i| {
                    let open = step * (i + 1) as f32 / SLATS as f32;
                    el().absolute(0., from + step * (i + 1) as f32 - open)
                        .size(w, open + if i + 1 == SLATS { 1. } else { 0. })
                        .inert()
                        .fill(p.bg)
                }))
                .mask_linear(PI, [(0., 1.), (1. - step * 1.6 / h, 1.), (1., 0.)])
        }
        _ => picture.mask_linear(PI, ease(0.3)),
    }
}
/// The small round button on a banner that brings up its menu.
pub fn handle(p: Palette) -> El {
    row()
        .key("banner-menu")
        .role("button")
        .label("Banner options")
        .help(airy("Banner options  ⇧⌘B"))
        .size(28., 28.)
        .radius(14.)
        .center()
        .backdrop_blur(BackdropBlur::new(14.))
        .fill(p.bg.alpha(0.5))
        .press_scale(0.94)
        .motion(tok::motion::SNAPPY)
        .on_press(|s: &mut State| s.act("banner-menu"))
        .child(icon(&PHOTO, 14.).color(p.ink))
}
/// What the menu offers, by its key.
const CHOICES: [(&str, &str, &str); 4] = [
    ("c", "Change picture", "banner-change"),
    ("r", "Move and resize", "frame"),
    ("e", "Lower edge", "edge"),
    ("d", "Remove", "banner-remove"),
];
impl State {
    /// Whether the page has a banner of its own, in sight or not.
    pub fn own_banner_here(&self) -> bool {
        match self.base() {
            "editor" => self.note_banner().is_some(),
            _ => self.home_banner().is_some(),
        }
    }
    pub fn banner_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let n = CHOICES.len() as isize;
        if let Some(d) = workspace::vertical(e, true) {
            self.cursor = (self.cursor as isize + d).rem_euclid(n) as usize;
            tx.instant();
            return true;
        }
        let on = CHOICES[self.cursor.min(CHOICES.len() - 1)].2;
        let letter = workspace::text_key(e);
        match (&e.key, letter) {
            (Key::Escape, _) | (_, Some("q")) => self.act("close"),
            (Key::Left, _) | (_, Some("h")) if on == "edge" => self.act("edge:-1"),
            (Key::Right, _) | (_, Some("l")) if on == "edge" => self.act("edge:1"),
            (Key::Enter, _) | (_, Some(" " | "o")) => self.act(on),
            (Key::Backspace | Key::Delete, _) | (_, Some("x")) => self.act("banner-remove"),
            (_, Some("m")) => self.act("frame"),
            _ if e.is_command('b') && e.mods.shift => self.act("close"),
            (_, Some(k)) => {
                let Some(i) = CHOICES.iter().position(|c| c.0 == k) else {
                    return true;
                };
                self.cursor = i;
                self.act(CHOICES[i].2)
            }
            _ => return false,
        }
        true
    }
}
/// The banner's menu: under its button, out of the way of the picture.
pub fn menu(s: &State, root: El, p: Palette, w: f32, _h: f32) -> El {
    const WIDE: f32 = 248.;
    let mut list = col()
        .key("dialog-banner")
        .absolute(w - WIDE - 14., 44. / s.settings.zoom + 44.)
        .w(WIDE)
        .padding(5.)
        .radius(10.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .backdrop_blur(BackdropBlur::new(26.).saturate(1.5))
        .fill(p.pop.alpha(if p.glass { 0.84 } else { 0.96 }))
        .border(1., p.ink.alpha(0.1));
    for (i, (key, name, act)) in CHOICES.into_iter().enumerate() {
        let sign = [&PHOTO, &GEAR, &ROWS, &TRASH][i];
        let on = s.cursor == i;
        let mut r = row()
            .key(format!("choice-{act}"))
            .role("button")
            .label(name)
            .h(30.)
            .w_full()
            .px(9.)
            .gap(9.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .on_press(move |s: &mut State| {
                s.cursor = i;
                s.act(act)
            })
            .child(icon(sign, 13.).color(if on { p.accent } else { p.soft }))
            .child(
                label(name, 13., 460., if on { p.ink } else { p.body })
                    .grow(1.)
                    .min_w(0.),
            );
        if act == "edge" {
            r = r.child(label(edge_name(&s.settings.edge), 12.5, 400., p.soft))
        }
        if on {
            r = r.fill(p.ink.alpha(0.07))
        }
        list = list.child(r.child(chord(key, 11.5, p.soft)))
    }
    // The picture stays as it is, so a change to its edge can be seen.
    let clear = el()
        .key("scrim")
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .on_press(|s: &mut State| s.act("close"));
    root.child(clear).child(appear(lift(list, p)))
}
/// What lies over a banner while it is moved: the drag, the zoom, and a handle for its height.
pub fn framing(s: &State, px: &Pixels, w: f32, h: f32, p: Palette) -> El {
    let Some(at) = &s.framing else { return el() };
    let f = s.frame(&at.key);
    let (iw, ih) = px.size();
    let k = (w / iw as f32).max(h / ih as f32) * f.zoom;
    let spare = ((iw as f32 * k - w).max(1.), (ih as f32 * k - h).max(1.));
    let sheet = el()
        .key("frame-drag")
        .absolute(0., 0.)
        .size(w, h)
        .cursor(rune::Cursor::Grab)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
            if d.phase == rune::Phase::Down
                && let Some(key) = s.framing.as_ref().map(|f| f.key.clone())
            {
                let now = s.frame(&key);
                if let Some(f) = &mut s.framing {
                    f.from = now
                }
            }
            if let Some(from) = s.framing.as_ref().map(|f| f.from) {
                let (dx, dy) = (d.dx, d.dy);
                s.reframe(|f| {
                    f.x = from.x - dx / spare.0;
                    f.y = from.y - dy / spare.1
                })
            }
            tx.instant()
        });
    // The zoom's track.
    let t = (f.zoom - 1.) / (CLOSE - 1.);
    const TRACK: f32 = 96.;
    let track = row()
        .key("frame-zoom")
        .size(TRACK, 28.)
        .items_center()
        .label("Zoom")
        .on_drag(|s: &mut State, d: &mut rune::Drag, tx| {
            let t = (d.x / TRACK).clamp(0., 1.);
            s.reframe(|f| f.zoom = 1. + t * (CLOSE - 1.));
            tx.instant()
        })
        .child(
            el().absolute(0., 13.)
                .size(TRACK, 2.)
                .radius(1.)
                .fill(p.ink.alpha(0.2)),
        )
        .child(
            el().absolute(0., 13.)
                .size(TRACK * t, 2.)
                .radius(1.)
                .fill(p.ink),
        )
        .child(
            el().absolute((TRACK - 10.) * t, 9.)
                .size(10., 10.)
                .radius(5.)
                .fill(p.ink),
        );
    let slim = w < 420.;
    let mut pill = row()
        .key("frame-pill")
        .h(40.)
        .px(16.)
        .gap(14.)
        .radius(8.)
        .items_center()
        .fill(p.bg.alpha(0.92))
        .border(1., p.ink.alpha(0.1));
    if !slim {
        pill = pill
            .child(label("Drag to move", 13., 480., p.ink))
            .child(label("Zoom", 13., 440., p.soft))
    }
    let small = |act: &'static str, sign, name: &'static str| {
        row()
            .key(act)
            .role("button")
            .label(name)
            .help(airy(name))
            .size(26., 26.)
            .radius(6.)
            .center()
            .hover_fill(p.hover)
            .press_scale(0.94)
            .on_press(move |s: &mut State| s.act(act))
            .child(icon(sign, 14.).color(p.body))
    };
    pill = pill
        .child(track)
        .child(small("banner-change", &PHOTO, "Change picture  c"))
        .child(small("banner-remove", &TRASH, "Remove banner  d"));
    pill = pill.child(
        row()
            .key("frame-done")
            .role("button")
            .label("Done")
            .h_full()
            .gap(8.)
            .items_center()
            .on_press(|s: &mut State| s.act("frame-done"))
            .child(label("Done", 13., 520., p.ink))
            .child(chord("↵", 12., p.soft)),
    );
    el().key("framing")
        .absolute(0., 0.)
        .size(w, h)
        .child(sheet)
        .child(
            row()
                .absolute(0., h * 0.5 - 20.)
                .w(w)
                .justify_center()
                .child(pill),
        )
        .child(
            row()
                .key("frame-height")
                .absolute(w * 0.5 - 40., h - 16.)
                .size(80., 16.)
                .center()
                .label("Banner height")
                .cursor(rune::Cursor::ResizeRow)
                .on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                    if d.phase == rune::Phase::Down
                        && let Some(f) = &mut s.framing
                    {
                        f.from.height = h
                    }
                    if let Some(from) = s.framing.as_ref().map(|f| f.from.height) {
                        let tall = from + d.dy;
                        s.reframe(|f| f.height = tall.clamp(*TALL.start(), *TALL.end()))
                    }
                    tx.instant()
                })
                .child(el().size(34., 4.).radius(2.).fill(p.ink.alpha(0.85))),
        )
}

/// A picture in a note being cropped: where it is in the text, the part to keep, that part when a
/// drag began, and how large the whole picture is drawn meanwhile.
#[derive(Clone, Copy)]
pub struct Cropping {
    pub at: usize,
    pub now: Part,
    from: Part,
    pub size: (f32, f32),
    pub pose: Pose,
}
/// The least of a picture that can be kept, as a share of it.
const LEAST: f32 = 0.05;
/// Move the sides of a part that a handle holds: -1 is the left or top one, 1 the right or bottom one,
/// and 0 neither. With neither held at all, the part moves as it is.
pub fn trim(from: Part, (hx, hy): (i8, i8), (dx, dy): (f32, f32)) -> Part {
    let side = |a: f32, len: f32, hold: i8, d: f32| match hold {
        -1 => {
            let to = (a + d).clamp(0., a + len - LEAST);
            (to, a + len - to)
        }
        1 => (a, (len + d).clamp(LEAST, 1. - a)),
        _ => (a, len),
    };
    if (hx, hy) == (0, 0) {
        return [
            (from[0] + dx).clamp(0., 1. - from[2]),
            (from[1] + dy).clamp(0., 1. - from[3]),
            from[2],
            from[3],
        ];
    }
    let (x, w) = side(from[0], from[2], hx, dx);
    let (y, h) = side(from[1], from[3], hy, dy);
    [x, y, w, h]
}
impl State {
    /// The picture that starts at this place in the open note.
    pub fn embed_at(&self, at: usize) -> Option<Embed> {
        embeds(self.edit.text.get(at..)?)
            .next()
            .filter(|e| e.at.start == 0)
    }
    /// Show all of a picture, with a frame around the part to keep.
    pub fn begin_crop(&mut self, at: usize) {
        let Some(e) = self.embed_at(at) else { return };
        let Some(Look::Ready(px)) = self.look_here(&e.file) else {
            return;
        };
        let column = self.column();
        // What is seen is cropped, however it is turned.
        let now = e.pose.seen(e.crop.unwrap_or(WHOLE));
        // As large as it is on the page now, so nothing jumps, unless the whole wouldn't fit.
        let drawn = self.row_at(at).into_iter().find(|r| r.0 == at);
        let shown = drawn.map_or(column, |r| r.1);
        let (w, h) = shape(&px, None, e.pose);
        let k = (shown / now[2] / w).min(column / w).min(560. / h);
        self.raw = None;
        self.sizing = None;
        // Where it is large it is cropped large.
        self.viewing = self.viewing.filter(|v| *v == at);
        self.cropping = Some(Cropping {
            pose: Pose {
                dim: None,
                ..e.pose
            },
            at,
            now,
            from: now,
            size: (w * k, h * k),
        })
    }
    /// Crop the picture under the cursor, or else the only one there is.
    pub fn crop_picture(&mut self, tx: &mut Tx) {
        match self.meant() {
            Some(at) => {
                self.begin_crop(at);
                tx.scroll_into_view("crop-foot")
            }
            None => self.notify("Put the cursor on a picture first", tx),
        }
    }
    /// Write the part that was kept into the note, or leave the picture as it was.
    pub fn end_crop(&mut self, keep: bool, tx: &mut Tx) {
        let Some(c) = self.cropping.take().filter(|_| keep) else {
            return;
        };
        let Some(e) = self.embed_at(c.at) else { return };
        let whole = c.now[2] > 0.995 && c.now[3] > 0.995;
        let crop = (!whole).then(|| c.pose.source(c.now));
        if crop.is_none() && e.crop.is_none() {
            return;
        }
        let r = c.at..c.at + e.at.end;
        let md = with_shape(&self.edit.text[r.clone()], crop, e.pose);
        // What is kept stays as large as it was in the frame.
        let wide = (c.size.0 * c.now[2]).max(SMALL).round() as u32;
        // In a row it takes what room there is.
        let alone = self.row_at(c.at).len() < 2;
        let md = with_width(&md, (alone && (!whole || e.wide.is_some())).then_some(wide));
        self.replace_picture(r, &md, tx);
        self.load_images()
    }
    pub fn crop_whole(&mut self) {
        if let Some(c) = &mut self.cropping {
            c.now = WHOLE
        }
    }
    /// Keys while a picture is being cropped.
    pub fn crop_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(c) = &mut self.cropping else {
            return false;
        };
        const STEP: f32 = 0.02;
        let by = match (&e.key, text_of(e)) {
            (Key::Enter, _) => {
                self.end_crop(true, tx);
                return true;
            }
            (Key::Escape, _) => {
                self.end_crop(false, tx);
                return true;
            }
            (_, "0" | "=") => {
                self.crop_whole();
                return true;
            }
            (Key::Left, _) | (_, "h" | "H") => (-STEP, 0.),
            (Key::Right, _) | (_, "l" | "L") => (STEP, 0.),
            (Key::Up, _) | (_, "k" | "K") => (0., -STEP),
            (Key::Down, _) | (_, "j" | "J") => (0., STEP),
            // Other shortcuts still work. Letters don't reach the note.
            _ => return !e.mods.cmd && !e.mods.ctrl && !matches!(e.key, Key::Command(_)),
        };
        // The frame moves, or with shift its right and lower sides do.
        let hold = if e.mods.shift { (1, 1) } else { (0, 0) };
        c.now = trim(c.now, hold, by);
        true
    }
}
fn text_of(e: &KeyEvent) -> &str {
    match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl => t,
        _ => "",
    }
}
/// What can be done to a picture under the pointer or the cursor, in its corner.
fn tools(at: usize, on: bool, many: usize, p: Palette) -> El {
    let all: [(&'static Icon, &str, &str, &str); 4] = [
        (&CROP, "crop", "Crop  c", "c"),
        (&PENCIL, "mark", "Mark up  m", "m"),
        (&LARGE, "view", "Enlarge  space", " "),
        (&QUOTE, "caption", "Caption  t", "t"),
    ];
    let mut bar = row()
        .h(32.)
        .padding(2.)
        .radius(8.)
        .backdrop_blur(BackdropBlur::new(14.).saturate(1.4))
        .fill(p.bg.alpha(0.78));
    for (sign, id, title, key) in all.into_iter().take(many) {
        bar = bar.child(
            row()
                .key(format!("{id}-{at}"))
                .role("button")
                .label(title.split("  ").next().unwrap_or("").to_owned())
                .help(airy(title))
                .size(28., 28.)
                .radius(6.)
                .center()
                .hover_fill(p.ink.alpha(0.1))
                .press_scale(0.96)
                .motion(tok::motion::SNAPPY)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.picture_do(key, at, tx);
                })
                .child(icon(sign, 15.).color(p.ink)),
        )
    }
    if on { bar } else { bar.group_opacity(0., 1.) }
}
/// The whole picture with what will go dimmed, the frame around the rest, and its handles.
pub fn cropper(c: Cropping, px: &Pixels) -> El {
    const HIT: f32 = 24.;
    let (x, y) = c.size;
    let [l, t, w, h] = [c.now[0] * x, c.now[1] * y, c.now[2] * x, c.now[3] * y];
    // Black and white, whatever the theme: they have to be seen on any picture.
    let (dark, light) = (hex("#000000").unwrap(), hex("#ffffff").unwrap());
    let shade = |x: f32, y: f32, w: f32, h: f32| {
        el().absolute(x, y)
            .size(w.max(0.), h.max(0.))
            .inert()
            .fill(dark.alpha(0.6))
    };
    let mut e = el()
        .key(format!("cropping-{}", c.at))
        .size(x, y)
        .child(show(px, None, c.pose, (x, y)))
        .child(shade(0., 0., x, t))
        .child(shade(0., t + h, x, y - t - h))
        .child(shade(0., t, l, h))
        .child(shade(l + w, t, x - l - w, h));
    let drag = move |hold: (i8, i8)| {
        move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
            if let Some(c) = &mut s.cropping {
                if d.phase == rune::Phase::Down {
                    c.from = c.now
                }
                c.now = if d.cancelled {
                    c.from
                } else {
                    trim(c.from, hold, (d.dx / x, d.dy / y))
                }
            }
            tx.instant()
        }
    };
    let mut frame = el()
        .key("crop-frame")
        .absolute(l, t)
        .size(w, h)
        .label("Part of the picture to keep")
        .border(1.5, light)
        .cursor(rune::Cursor::Grab)
        .on_drag(drag((0, 0)))
        .on_double_press(|s: &mut State, tx: &mut Tx| s.end_crop(true, tx));
    // Thirds, to compose by.
    for i in 1..3 {
        let k = i as f32 / 3.;
        let thin = light.alpha(0.24);
        frame = frame
            .child(el().absolute(w * k, 0.).size(1., h).inert().fill(thin))
            .child(el().absolute(0., h * k).size(w, 1.).inert().fill(thin))
    }
    e = e.child(frame);
    for hy in [-1i8, 0, 1] {
        for hx in [-1i8, 0, 1] {
            if (hx, hy) == (0, 0) {
                continue;
            }
            // A corner is a dot, a side a short bar.
            let (dw, dh) = match (hx, hy) {
                (0, _) => (22., 4.),
                (_, 0) => (4., 22.),
                _ => (10., 10.),
            };
            let cx = l + w * (hx + 1) as f32 * 0.5;
            let cy = t + h * (hy + 1) as f32 * 0.5;
            e = e.child(
                row()
                    .key(format!("crop-at-{hx}-{hy}"))
                    .absolute(cx - HIT * 0.5, cy - HIT * 0.5)
                    .size(HIT, HIT)
                    .center()
                    .label("Crop handle")
                    .cursor(match (hx, hy) {
                        (0, _) => rune::Cursor::ResizeNs,
                        (_, 0) => rune::Cursor::ResizeEw,
                        _ if hx == hy => rune::Cursor::ResizeNwse,
                        _ => rune::Cursor::ResizeNesw,
                    })
                    .on_drag(drag((hx, hy)))
                    .child(
                        el().size(dw, dh)
                            .radius(dw.min(dh) * 0.5)
                            .fill(light)
                            .shadow(0., 3., dark.alpha(0.5)),
                    ),
            )
        }
    }
    e
}
/// The same on a page, with its buttons under it.
pub fn cropper_here(c: Cropping, px: &Pixels, p: Palette) -> El {
    let y = c.size.1;
    let press = |id: &'static str, what: &'static str, keys: &str, c: Color| {
        row()
            .key(id)
            .role("button")
            .label(what)
            .h(28.)
            .px(10.)
            .gap(7.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
            .child(label(what, 12.5, 520., c))
            .child(chord(keys, 11.5, p.soft))
    };
    el().size(c.size.0, y + CROP_FOOT)
        .child(cropper(c, px))
        .child(
            row()
                .key("crop-foot")
                .absolute(0., y + CROP_FOOT - 34.)
                .w(c.size.0.max(200.))
                .gap(4.)
                .items_center()
                .child(
                    press("crop-done", "Crop", "↵", p.ink)
                        .on_press(|s: &mut State, tx: &mut Tx| s.end_crop(true, tx)),
                )
                .child(
                    press("crop-whole", "Whole", "0", p.soft)
                        .on_press(|s: &mut State| s.crop_whole()),
                )
                .child(
                    press("crop-cancel", "Cancel", "esc", p.soft)
                        .on_press(|s: &mut State, tx: &mut Tx| s.end_crop(false, tx)),
                ),
        )
}
/// Room under a picture for the buttons while it is cropped.
pub const CROP_FOOT: f32 = 40.;
