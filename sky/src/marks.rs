//! Drawing on a picture's own pixels: arrows, boxes, highlights and blurs, turning and cutting, and a
//! line of text kept inside a PNG.

/// Straight RGBA, rows from the top.
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind {
    #[default]
    Arrow,
    Frame,
    Light,
    Blur,
    Text,
    Pen,
}
/// Something drawn on a picture, between two points given as shares of its width and height. An arrow
/// points at the second.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Mark {
    pub kind: Kind,
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// One of `TONES`, or the nearest of them to a colour of its own.
    pub tone: u8,
    pub ink: Option<[u8; 3]>,
    /// How thick its line is beside the usual one. Nothing said is as usual.
    pub wide: f32,
    /// Where a pen went, as shares of the way from `a` to `b`.
    pub path: Vec<[f32; 2]>,
    pub words: String,
    /// How tall the words are, as a share of the picture's longer side.
    pub size: f32,
    /// How the picture was turned and mirrored when the words were put on it, so they stay upright.
    pub turn: u8,
    pub flip: bool,
}
pub const TONES: [[u8; 3]; 5] = [
    [255, 69, 58],
    [255, 204, 0],
    [48, 209, 88],
    [64, 156, 255],
    [255, 255, 255],
];
/// How much of what is under a highlight its colour covers.
pub const COVER: f32 = 0.36;
/// How thick a line is on a picture this large.
pub fn line(w: f32, h: f32) -> f32 {
    (w.max(h) * 0.0045).max(1.5)
}
/// The lines there are to choose from, beside the usual one.
pub const WIDTHS: [f32; 5] = [0.5, 1., 1.8, 3., 5.];
/// The one of `TONES` nearest to a colour.
pub fn nearest(c: [u8; 3]) -> u8 {
    let far = |t: &[u8; 3]| -> i32 {
        let by = |k: usize| (t[k] as i32 - c[k] as i32).pow(2);
        by(0) + by(1) + by(2)
    };
    (0..TONES.len())
        .min_by_key(|i| far(&TONES[*i]))
        .unwrap_or(0) as u8
}
impl Mark {
    pub fn color(&self) -> [u8; 3] {
        self.ink.unwrap_or(TONES[self.tone as usize % TONES.len()])
    }
    pub fn wide(&self) -> f32 {
        if self.wide > 0. { self.wide } else { 1. }
    }
    /// Left, top, right and bottom.
    pub fn bounds(&self) -> [f32; 4] {
        let (a, b) = (self.a, self.b);
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[0].max(b[0]),
            a[1].max(b[1]),
        ]
    }
    /// The places a pen went on the picture itself.
    pub fn track(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let (a, b) = (self.a, self.b);
        let at = move |p: &[f32; 2], k: usize| a[k] + (b[k] - a[k]) * p[k];
        self.path.iter().map(move |p| [at(p, 0), at(p, 1)])
    }
    /// Take a pen's places on the picture, and stand between the corners around them.
    pub fn trace(&mut self, all: &[[f32; 2]]) {
        let side = |k: usize, pick: fn(f32, f32) -> f32, from: f32| {
            all.iter().map(|p| p[k]).fold(from, pick)
        };
        self.a = [0, 1].map(|k| side(k, f32::min, 1.));
        self.b = [0, 1].map(|k| side(k, f32::max, 0.));
        let (a, b) = (self.a, self.b);
        // Four places are finer than a pixel of any picture.
        let share = |p: &[f32; 2], k: usize| {
            ((p[k] - a[k]) / (b[k] - a[k]).max(1e-6) * 10_000.).round() / 10_000.
        };
        self.path = all.iter().map(|p| [share(p, 0), share(p, 1)]).collect()
    }
}
/// A hand's rough line made smooth: it bends towards each place it was at and goes through the middles
/// between them.
pub fn smooth(p: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let [first, .., last] = p else {
        return p.to_vec();
    };
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let mut out = vec![*first];
    for w in p.windows(3) {
        let (a, b) = (mid(w[0], w[1]), mid(w[1], w[2]));
        for i in 0..=4 {
            let t = i as f32 / 4.;
            let at =
                |k: usize| (1. - t) * (1. - t) * a[k] + 2. * t * (1. - t) * w[1][k] + t * t * b[k];
            out.push([at(0), at(1)])
        }
    }
    out.push(*last);
    out
}
/// How thick a pen writes beside other lines.
pub const PEN: f32 = 1.15;
/// Where an arrow's shaft ends, and the three corners of its head. The head grows more slowly than a
/// line that is thicker than `usual`.
pub fn arrow(a: [f32; 2], b: [f32; 2], t: f32, usual: f32) -> ([f32; 2], [[f32; 2]; 3]) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(0.001);
    let (ux, uy) = (dx / len, dy / len);
    let head = (t.min(usual) * 5.6 + (t - usual).max(0.) * 2.6).min(len * 0.6);
    let half = head * 0.52;
    let base = [b[0] - ux * head, b[1] - uy * head];
    let ends = [
        b,
        [base[0] - uy * half, base[1] + ux * half],
        [base[0] + uy * half, base[1] - ux * half],
    ];
    ([b[0] - ux * head * 0.8, b[1] - uy * head * 0.8], ends)
}
/// The average colours of a part of a picture in a few large cells. What was there can't be got back
/// from them. Returns how many across and down, and their pixels.
pub fn cells(px: &[u8], (w, h): (usize, usize), [l, t, r, b]: [f32; 4]) -> (usize, usize, Vec<u8>) {
    let at = |v: f32, n: usize| ((v * n as f32).round().max(0.) as usize).min(n);
    let (x0, x1) = (at(l, w), at(r, w));
    let (y0, y1) = (at(t, h), at(b, h));
    let (wide, tall) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
    let (x0, y0) = (x0.min(w - 1), y0.min(h - 1));
    // Never finer than this share of the whole picture, however small the part.
    let size = (w.max(h) as f32 * 0.022)
        .max(wide.min(tall) as f32 / 5.)
        .max(1.);
    let n = |v: usize| ((v as f32 / size).round() as usize).clamp(1, 48);
    let (nx, ny) = (n(wide), n(tall));
    let mut out = Vec::with_capacity(nx * ny * 4);
    for j in 0..ny {
        for i in 0..nx {
            let span = |k: usize, n: usize, len: usize, from: usize, most: usize| {
                let a = (from + k * len / n).min(most - 1);
                (a, (from + (k + 1) * len / n).clamp(a + 1, most))
            };
            let (xa, xb) = span(i, nx, wide, x0, w);
            let (ya, yb) = span(j, ny, tall, y0, h);
            let mut sum = [0u64; 4];
            for y in ya..yb {
                for p in px[(y * w + xa) * 4..(y * w + xb) * 4].as_chunks::<4>().0 {
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += *v as u64
                    }
                }
            }
            let count = ((xb - xa) * (yb - ya)) as u64;
            out.extend(sum.map(|v| (v / count) as u8))
        }
    }
    (nx, ny, out)
}
fn to_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let k = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6);
    let k = k.clamp(0., 1.);
    (p[0] - a[0] - dx * k).hypot(p[1] - a[1] - dy * k)
}
/// How far outside a triangle a point is; below zero inside.
fn to_triangle(p: [f32; 2], c: [[f32; 2]; 3]) -> f32 {
    let mut near = f32::MAX;
    let (mut left, mut right) = (false, false);
    for i in 0..3 {
        let (a, b) = (c[i], c[(i + 1) % 3]);
        near = near.min(to_line(p, a, b));
        let side = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        left |= side > 0.;
        right |= side < 0.
    }
    if left && right { near } else { -near }
}
impl Image {
    fn blend(&mut self, [l, t, r, b]: [f32; 4], tone: [u8; 3], cover: impl Fn([f32; 2]) -> f32) {
        let x0 = l.floor().max(0.) as usize;
        let y0 = t.floor().max(0.) as usize;
        let x1 = (r.ceil().max(0.) as usize).min(self.w);
        let y1 = (b.ceil().max(0.) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let k = cover([x as f32 + 0.5, y as f32 + 0.5]).clamp(0., 1.);
                if k <= 0. {
                    continue;
                }
                let p = &mut self.px[(y * self.w + x) * 4..][..4];
                for (v, c) in p.iter_mut().zip(tone) {
                    *v = (*v as f32 + (c as f32 - *v as f32) * k).round() as u8
                }
                p[3] = (p[3] as f32 + (255. - p[3] as f32) * k).round() as u8
            }
        }
    }
    fn smear(&mut self, part: [f32; 4]) {
        let (nx, ny, few) = cells(&self.px, (self.w, self.h), part);
        let [l, t, r, b] = part;
        let (l, r) = (l * self.w as f32, r * self.w as f32);
        let (t, b) = (t * self.h as f32, b * self.h as f32);
        let (w, h) = (self.w, self.h);
        let spot = |v: f32, n: usize| {
            let v = (v * n as f32 - 0.5).clamp(0., n as f32 - 1.);
            let i = v as usize;
            (i, (i + 1).min(n - 1), v - i as f32)
        };
        let to = |v: f32, most: usize| (v.round().max(0.) as usize).min(most);
        for y in to(t, h)..to(b, h) {
            let (ya, yb, ky) = spot((y as f32 + 0.5 - t) / (b - t).max(1.), ny);
            for x in to(l, w)..to(r, w) {
                let (xa, xb, kx) = spot((x as f32 + 0.5 - l) / (r - l).max(1.), nx);
                let at = |x: usize, y: usize, c: usize| few[(y * nx + x) * 4 + c] as f32;
                for c in 0..4 {
                    let up = at(xa, ya, c) * (1. - kx) + at(xb, ya, c) * kx;
                    let low = at(xa, yb, c) * (1. - kx) + at(xb, yb, c) * kx;
                    self.px[(y * w + x) * 4 + c] = (up * (1. - ky) + low * ky).round() as u8
                }
            }
        }
    }
    /// A line through these places, `half` thick to each side. It never darkens where it crosses itself.
    fn scribble(&mut self, p: &[[f32; 2]], half: f32, tone: [u8; 3]) {
        let pad = half + 1.;
        let ends = |k: usize| {
            let (lo, hi) = p
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k]), b.max(p[k])));
            (lo - pad, hi + pad)
        };
        let hold = |v: f32, most: usize| (v.max(0.) as usize).min(most);
        let ((l, r), (t, b)) = (ends(0), ends(1));
        let (x0, x1) = (hold(l, self.w), hold(r.ceil(), self.w));
        let (y0, y1) = (hold(t, self.h), hold(b.ceil(), self.h));
        let wide = x1.saturating_sub(x0);
        let mut much = vec![0f32; wide * y1.saturating_sub(y0)];
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1).min(p.len() - 1)]);
            let xs =
                hold(a[0].min(b[0]) - pad, x1).max(x0)..hold((a[0].max(b[0]) + pad).ceil(), x1);
            let ys =
                hold(a[1].min(b[1]) - pad, y1).max(y0)..hold((a[1].max(b[1]) + pad).ceil(), y1);
            for y in ys {
                for x in xs.clone() {
                    let k = half + 0.5 - to_line([x as f32 + 0.5, y as f32 + 0.5], a, b);
                    let v = &mut much[(y - y0) * wide + x - x0];
                    *v = v.max(k)
                }
            }
        }
        let all = [x0 as f32, y0 as f32, x1 as f32, y1 as f32];
        self.blend(all, tone, |p| {
            much[(p[1] as usize - y0) * wide + p[0] as usize - x0]
        })
    }
    /// Another picture laid over this one, from here down and to the right.
    pub fn lay(&mut self, top: &Image, [l, t]: [f32; 2]) {
        let (l, t) = (l.round() as isize, t.round() as isize);
        for y in 0..top.h {
            for x in 0..top.w {
                let (i, j) = (l + x as isize, t + y as isize);
                if i < 0 || j < 0 || i >= self.w as isize || j >= self.h as isize {
                    continue;
                }
                let from = &top.px[(y * top.w + x) * 4..][..4];
                let k = from[3] as f32 / 255.;
                let to = &mut self.px[(j as usize * self.w + i as usize) * 4..][..4];
                for c in 0..3 {
                    to[c] = (to[c] as f32 + (from[c] as f32 - to[c] as f32) * k).round() as u8
                }
                to[3] = (to[3] as f32 + (255. - to[3] as f32) * k).round() as u8
            }
        }
    }
    /// Draw every mark. Blurs go under the rest. `letters` draws a mark's words the way they stand on
    /// this picture.
    pub fn draw(&mut self, marks: &[Mark], letters: impl Fn(&Mark, (f32, f32)) -> Option<Image>) {
        for m in marks.iter().filter(|m| m.kind == Kind::Blur) {
            self.smear(m.bounds())
        }
        let (w, h) = (self.w as f32, self.h as f32);
        let usual = line(w, h);
        for m in marks {
            let tone = m.color();
            let t = usual * m.wide();
            let [l, u, r, d] = m.bounds();
            let [l, u, r, d] = [l * w, u * h, r * w, d * h];
            // How far outside the mark's own box a point is.
            let out = move |p: [f32; 2]| (l - p[0]).max(p[0] - r).max(u - p[1]).max(p[1] - d);
            match m.kind {
                Kind::Blur => {}
                Kind::Text => {
                    if let Some(words) = letters(m, (w, h)) {
                        self.lay(&words, [l, u])
                    }
                }
                Kind::Pen => {
                    let p: Vec<_> = m.track().map(|p| [p[0] * w, p[1] * h]).collect();
                    if !p.is_empty() {
                        self.scribble(&smooth(&p), t * 0.5 * PEN, tone)
                    }
                }
                Kind::Light => self.blend([l, u, r, d], tone, |_| COVER),
                Kind::Frame => {
                    let pad = t * 0.5 + 1.;
                    self.blend([l - pad, u - pad, r + pad, d + pad], tone, |p| {
                        t * 0.5 + 0.5 - out(p).abs()
                    })
                }
                Kind::Arrow => {
                    let (a, b) = ([m.a[0] * w, m.a[1] * h], [m.b[0] * w, m.b[1] * h]);
                    let (end, head) = arrow(a, b, t, usual);
                    let pad = t * 4.;
                    self.blend([l - pad, u - pad, r + pad, d + pad], tone, |p| {
                        (t * 0.6 + 0.5 - to_line(p, a, end)).max(0.5 - to_triangle(p, head))
                    })
                }
            }
        }
    }
    /// A part of the picture, then mirrored, then turned clockwise by quarters.
    pub fn posed(&self, [x, y, w, h]: [f32; 4], flip: bool, turn: u8) -> Self {
        let at = |v: f32, n: usize| ((v * n as f32).round() as usize).min(n - 1);
        let (x0, y0) = (at(x, self.w), at(y, self.h));
        let pw = ((w * self.w as f32).round() as usize).clamp(1, self.w - x0);
        let ph = ((h * self.h as f32).round() as usize).clamp(1, self.h - y0);
        let (ow, oh) = if turn % 2 == 1 { (ph, pw) } else { (pw, ph) };
        let mut px = Vec::with_capacity(ow * oh * 4);
        for j in 0..oh {
            for i in 0..ow {
                // Back from the turned picture to the one it came from.
                let (u, v) = match turn % 4 {
                    1 => (j, ph - 1 - i),
                    2 => (pw - 1 - i, ph - 1 - j),
                    3 => (pw - 1 - j, i),
                    _ => (i, j),
                };
                let u = if flip { pw - 1 - u } else { u };
                let from = ((y0 + v) * self.w + x0 + u) * 4;
                px.extend_from_slice(&self.px[from..from + 4])
            }
        }
        Self { w: ow, h: oh, px }
    }
}
fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ *b as u32, |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}
const KEY: &[u8] = b"hush-marks";
/// Where a PNG's header ends and its other chunks begin.
const HEAD: usize = 33;
/// A PNG with a line of text in it, which other programs pass over.
pub fn inscribe(png: &[u8], words: &str) -> Vec<u8> {
    let mut body = b"iTXt".to_vec();
    body.extend(KEY);
    body.extend([0; 5]);
    body.extend(words.as_bytes());
    let mut out = png[..HEAD.min(png.len())].to_vec();
    out.extend((body.len() as u32 - 4).to_be_bytes());
    out.extend(&body);
    out.extend(crc(&body).to_be_bytes());
    out.extend(&png[HEAD.min(png.len())..]);
    out
}
/// The text `inscribe` put there.
pub fn inscribed(png: &[u8]) -> Option<String> {
    if !png.starts_with(b"\x89PNG") {
        return None;
    }
    let mut at = 8;
    while let Some(head) = png.get(at..at + 8) {
        let len = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        let data = png.get(at + 8..(at + 8).checked_add(len)?)?;
        if &head[4..] == b"iTXt" && data.starts_with(KEY) {
            return String::from_utf8(data.get(KEY.len() + 5..)?.to_vec()).ok();
        }
        at += len + 12
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    fn image(w: usize, h: usize) -> Image {
        let px = (0..w * h)
            .flat_map(|i| [(i % w) as u8, (i / w) as u8, 0, 255])
            .collect();
        Image { w, h, px }
    }
    const ALL: [f32; 4] = [0., 0., 1., 1.];
    #[test]
    fn turning_and_mirroring_move_the_corners() {
        let from = image(4, 3);
        let first = |i: &Image| (i.w, i.h, i.px[0], i.px[1]);
        assert_eq!(
            first(&from.posed(ALL, false, 1)),
            (3, 4, 0, 2),
            "bottom left comes up"
        );
        assert_eq!(first(&from.posed(ALL, false, 2)), (4, 3, 3, 2));
        assert_eq!(first(&from.posed(ALL, false, 3)), (3, 4, 3, 0));
        assert_eq!(first(&from.posed(ALL, true, 0)), (4, 3, 3, 0));
        assert_eq!(
            first(&from.posed([0.5, 0., 0.5, 1.], false, 0)),
            (2, 3, 2, 0)
        );
    }
    #[test]
    fn a_blur_leaves_no_trace_of_fine_detail() {
        // Black and white columns, one pixel each.
        let bar = |i: usize| if i.is_multiple_of(2) { 0 } else { 255 };
        let px = (0..400 * 200)
            .flat_map(|i| [bar(i), bar(i), bar(i), 255])
            .collect();
        let mut i = Image { w: 400, h: 200, px };
        let mark = Mark {
            kind: Kind::Blur,
            a: [0.25, 0.25],
            b: [0.75, 0.75],
            ..Default::default()
        };
        i.draw(&[mark], |_, _| None);
        let row = &i.px[(100 * 400 + 110) * 4..(100 * 400 + 290) * 4];
        let (low, high) = row
            .as_chunks::<4>()
            .0
            .iter()
            .fold((255, 0), |(a, b), p| (p[0].min(a), p[0].max(b)));
        assert!(high - low < 24, "{low}..{high}");
        assert_eq!(i.px[(10 * 400 + 1) * 4], 255, "the rest is as it was")
    }
    #[test]
    fn marks_are_drawn_where_they_are_put() {
        let mut i = Image {
            w: 400,
            h: 200,
            px: vec![0; 400 * 200 * 4],
        };
        let mark = |kind, tone| Mark {
            kind,
            a: [0.25, 0.25],
            b: [0.75, 0.75],
            tone,
            ..Default::default()
        };
        i.draw(&[mark(Kind::Arrow, 0)], |_, _| None);
        assert_eq!(i.px[(100 * 400 + 200) * 4], 255, "on the shaft");
        assert_eq!(i.px[(20 * 400 + 20) * 4 + 3], 0, "nowhere else");
        i.draw(&[mark(Kind::Frame, 2)], |_, _| None);
        assert!(i.px[(50 * 400 + 200) * 4 + 1] > 170, "on the edge");
    }
    #[test]
    fn marks_have_their_own_colour_and_width() {
        let clear = || Image {
            w: 400,
            h: 200,
            px: vec![0; 400 * 200 * 4],
        };
        let mark = |wide| Mark {
            kind: Kind::Frame,
            a: [0.25, 0.25],
            b: [0.75, 0.75],
            ink: Some([10, 20, 200]),
            wide,
            ..Default::default()
        };
        let rows = |wide| {
            let mut i = clear();
            i.draw(&[mark(wide)], |_, _| None);
            let p = &i.px[(50 * 400 + 200) * 4..][..4];
            assert!(p[2] > 170 && p[0] < 11, "{p:?}");
            (0..100)
                .filter(|y| i.px[(y * 400 + 200) * 4 + 3] > 200)
                .count()
        };
        assert_eq!(rows(0.), rows(1.), "nothing said is the usual width");
        assert!(rows(5.) >= rows(1.) + 6);
        assert_eq!((nearest([250, 70, 60]), nearest([240, 240, 250])), (0, 4))
    }
    #[test]
    fn a_pen_draws_where_it_went_and_only_there() {
        let mut m = Mark {
            kind: Kind::Pen,
            ..Default::default()
        };
        m.trace(&[[0.25, 0.5], [0.5, 0.5], [0.75, 0.5]]);
        assert_eq!((m.a, m.b), ([0.25, 0.5], [0.75, 0.5]));
        let mut i = Image {
            w: 400,
            h: 200,
            px: vec![0; 400 * 200 * 4],
        };
        i.draw(std::slice::from_ref(&m), |_, _| None);
        let at = |i: &Image, x: usize, y: usize| i.px[(y * 400 + x) * 4];
        assert_eq!(at(&i, 200, 100), 255);
        assert_eq!((at(&i, 200, 90), at(&i, 80, 100)), (0, 0));
        // Moved by its corners, all of it moves.
        (m.a[1], m.b[1]) = (0.25, 0.25);
        assert!(m.track().all(|p| p[1] == 0.25));
        // A single place is a dot, and one past the edge is no trouble.
        m.trace(&[[1., 1.]]);
        i.draw(&[m], |_, _| None);
        assert!(at(&i, 399, 199) > 150)
    }
    #[test]
    fn one_picture_lies_over_another() {
        let mut i = image(4, 3);
        let top = Image {
            w: 2,
            h: 2,
            px: [[9, 9, 9, 255], [9, 9, 9, 0]].repeat(2).concat(),
        };
        i.lay(&top, [3., 1.]);
        assert_eq!(i.px[(4 + 3) * 4], 9);
        i.lay(&top, [-1., 0.]);
        assert_eq!(i.px[0], 0, "what is clear covers nothing")
    }
    #[test]
    fn a_png_keeps_a_line_of_text() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0; 17]);
        png.extend(b"\0\0\0\0IEND\xae\x42\x60\x82");
        assert_eq!(inscribed(&png), None);
        assert_eq!(
            inscribed(&inscribe(&png, "旅 {}")).as_deref(),
            Some("旅 {}")
        );
        assert_eq!(crc(b"IEND"), 0xae42_6082);
        assert_eq!(inscribed(b"\x89PNG\r\n\x1a\n\xff\xff\xff\xffiTXt"), None)
    }
}
