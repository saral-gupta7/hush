//! Mount Fuji at any time of day, and the colours the app takes from that light.
//!
//! The land is a drawing kept as three masks: where it is, how near it is, and its snow. The sky,
//! sun, moon, stars and clouds are worked out for an hour from 0 to 24 and painted behind it.
#![forbid(unsafe_code)]
pub mod marks;

pub type Rgb = [f32; 3];

const fn c(v: u32) -> Rgb {
    [
        ((v >> 16) & 255) as f32 / 255.,
        ((v >> 8) & 255) as f32 / 255.,
        (v & 255) as f32 / 255.,
    ]
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// The two entries around an hour, and how far it is between them. Both tables start at 0 and the
/// first entry follows the last.
fn around<T>(table: &[(f32, T)], hour: f32) -> (&T, &T, f32) {
    let h = hour.rem_euclid(24.);
    let i = table.iter().rposition(|k| k.0 <= h).unwrap_or(0);
    let (a, b) = (&table[i], &table[(i + 1) % table.len()]);
    let end = if b.0 > a.0 { b.0 } else { 24. };
    (&a.1, &b.1, smooth(a.0, end, h))
}

/// How the scene looks at one hour.
#[derive(Clone, Copy)]
struct Light {
    /// The sky from the top down to the horizon.
    sky: [Rgb; 3],
    far: Rgb,
    near: Rgb,
    snow: Rgb,
    /// The sun's light in the air around it, and how strong it is.
    glow: Rgb,
    strength: f32,
    stars: f32,
}
#[allow(clippy::too_many_arguments)]
const fn light(
    top: u32,
    mid: u32,
    low: u32,
    far: u32,
    near: u32,
    snow: u32,
    glow: u32,
    strength: f32,
    stars: f32,
) -> Light {
    Light {
        sky: [c(top), c(mid), c(low)],
        far: c(far),
        near: c(near),
        snow: c(snow),
        glow: c(glow),
        strength,
        stars,
    }
}
#[rustfmt::skip]
const DAY: &[(f32, Light)] = &[
    (0.0,  light(0x0a0f22, 0x141d3b, 0x2b3760, 0x2d3760, 0x0d1019, 0x8f9cc8, 0x8fa4e8, 0.25, 1.0)),
    (4.3,  light(0x0f1530, 0x272d58, 0x4d4a78, 0x3a3d68, 0x0f101a, 0x9ea3cc, 0xb48fc0, 0.25, 0.85)),
    (5.5,  light(0x27335f, 0x7d6796, 0xe79d92, 0x625f8e, 0x14121b, 0xe9b9c4, 0xffa98e, 0.70, 0.25)),
    (6.4,  light(0x5273a8, 0xb79db8, 0xffc29b, 0x7b79a6, 0x15131b, 0xffd9cb, 0xffc08c, 0.80, 0.0)),
    (8.5,  light(0x5c94c6, 0xa3c6dd, 0xf3e4cc, 0x8094b8, 0x12161c, 0xfff6ec, 0xfff0cf, 0.55, 0.0)),
    (12.5, light(0x4a8cc2, 0x8dbfdc, 0xd8e9ec, 0x7a9dbc, 0x10161b, 0xffffff, 0xffffff, 0.40, 0.0)),
    (15.8, light(0x5d8cb8, 0xb3c0c8, 0xf4ddb3, 0x8691ad, 0x14151a, 0xfff2dc, 0xffe3a8, 0.60, 0.0)),
    (17.4, light(0x3c4a7a, 0xae788a, 0xf9b06c, 0x635a88, 0x14121a, 0xf6d2c2, 0xffa552, 0.90, 0.0)),
    (18.3, light(0x1b2549, 0x764f73, 0xd67862, 0x4a4470, 0x14111a, 0xc3bddb, 0xff9242, 0.95, 0.35)),
    (19.4, light(0x111833, 0x3a3462, 0x8b5a74, 0x3b3a66, 0x11111b, 0xa3a4cc, 0xc97a7a, 0.45, 0.75)),
    (21.0, light(0x0b1124, 0x18213f, 0x323c66, 0x303962, 0x0e1019, 0x94a0ca, 0x8fa4e8, 0.25, 1.0)),
];
fn light_at(hour: f32) -> Light {
    let (a, b, t) = around(DAY, hour);
    a.toward(b, t)
}
impl Light {
    /// Part of the way to another light.
    fn toward(&self, b: &Self, t: f32) -> Self {
        let a = self;
        let n = |a: f32, b: f32| a + (b - a) * t;
        Self {
            sky: [0, 1, 2].map(|i| mix(a.sky[i], b.sky[i], t)),
            far: mix(a.far, b.far, t),
            near: mix(a.near, b.near, t),
            snow: mix(a.snow, b.snow, t),
            glow: mix(a.glow, b.glow, t),
            strength: n(a.strength, b.strength),
            stars: n(a.stars, b.stars),
        }
    }
}

/// The app's colours: page, raised page, ink, body text, quiet text, accent, second accent.
pub type Tone = [Rgb; 7];
const fn tone7(v: [u32; 7]) -> Tone {
    [
        c(v[0]),
        c(v[1]),
        c(v[2]),
        c(v[3]),
        c(v[4]),
        c(v[5]),
        c(v[6]),
    ]
}
#[rustfmt::skip]
const DARK: &[(f32, Tone)] = &[
    (0.0,  tone7([0x0d1019, 0x171c29, 0xf0f2fb, 0xd0d5e6, 0x98a0ba, 0x9db0f5, 0xf0c08a])),
    (4.3,  tone7([0x0f101a, 0x1a1b29, 0xf2f1fa, 0xd3d3e4, 0x9d9fb8, 0xb3aef2, 0xf2b99a])),
    (5.8,  tone7([0x14121b, 0x201c29, 0xf9f1f3, 0xded4da, 0xab9eab, 0xf4ab9d, 0xadc4f7])),
    (7.5,  tone7([0x13141b, 0x1d1f28, 0xf6f4f6, 0xd9d8de, 0xa3a4b0, 0xf2c39d, 0xa9caf5])),
    (9.5,  tone7([0x11151b, 0x1b2129, 0xf3f6f9, 0xd3dae1, 0x9ba7b3, 0xa6cfec, 0xf2be92])),
    (13.0, tone7([0x10161b, 0x1a232a, 0xf2f7f9, 0xd0dae0, 0x97a7b1, 0x92cde8, 0xf3bd8b])),
    (15.8, tone7([0x13151a, 0x1e2028, 0xf7f5f1, 0xdad8d5, 0xa5a3a4, 0xe9cc94, 0xa3c5ec])),
    (18.0, tone7([0x14111a, 0x201b28, 0xfaf3ef, 0xded4d6, 0xab9da6, 0xf6aa70, 0xb6b7ff])),
    (19.6, tone7([0x11111b, 0x1c1b2a, 0xf5f1f8, 0xd7d2e0, 0xa29eb6, 0xcbabec, 0xf7b58c])),
    (21.5, tone7([0x0e1019, 0x181c29, 0xf1f2fb, 0xd1d5e6, 0x999fba, 0xa3b1f5, 0xf1bd8a])),
];
#[rustfmt::skip]
const PALE: &[(f32, Tone)] = &[
    (0.0,  tone7([0xf6f7fb, 0xffffff, 0x1a1d2c, 0x34384b, 0x626880, 0x46529a, 0xa3501b])),
    (5.8,  tone7([0xfcf6f4, 0xffffff, 0x2a1d22, 0x46353b, 0x77636a, 0xa8453a, 0x3d5fa5])),
    (9.5,  tone7([0xf7f9fb, 0xffffff, 0x18212a, 0x323e4a, 0x5d6c7a, 0x2a6791, 0xa84f1c])),
    (13.0, tone7([0xf6f9fa, 0xffffff, 0x162127, 0x303e46, 0x5b6c75, 0x1b6787, 0xa65019])),
    (15.8, tone7([0xfbf8f2, 0xffffff, 0x26211a, 0x423b31, 0x706658, 0x835710, 0x2f639a])),
    (18.0, tone7([0xfcf6f1, 0xffffff, 0x2a1e1c, 0x473733, 0x78645e, 0xac4c17, 0x5a54a8])),
    (19.6, tone7([0xf9f6fb, 0xffffff, 0x231d2c, 0x3d364a, 0x6b637c, 0x754496, 0xa84b22])),
];
/// The app's colours at an hour, on a dark page or a pale one.
pub fn tone(hour: f32, pale: bool) -> Tone {
    let (a, b, t) = around(if pale { PALE } else { DARK }, hour);
    std::array::from_fn(|i| mix(a[i], b[i], t))
}
/// What people call the light at an hour.
pub fn name(hour: f32) -> &'static str {
    match hour.rem_euclid(24.) {
        ..5. => "night",
        ..7. => "dawn",
        ..11. => "morning",
        ..14. => "midday",
        ..17. => "afternoon",
        ..19.3 => "dusk",
        ..22. => "evening",
        _ => "night",
    }
}

const RISE: f32 = 5.6;
const SET: f32 = 18.7;
/// Where the sun stands, in fractions of the picture, while it is up.
fn sun(hour: f32) -> Option<(f32, f32)> {
    let u = (hour.rem_euclid(24.) - RISE) / (SET - RISE);
    (-0.04..=1.04).contains(&u).then(|| {
        let up = (u.clamp(0., 1.) * std::f32::consts::PI).sin().max(0.);
        let down = (-u).max(u - 1.).max(0.) * 1.6;
        (0.17 + 0.58 * u, 0.42 - 0.3 * up.powf(0.85) + down)
    })
}
fn moon(hour: f32) -> Option<(f32, f32)> {
    let u = (hour - SET - 0.4).rem_euclid(24.) / (24. - SET + RISE - 0.8);
    (0. ..=1.).contains(&u).then(|| {
        let up = (u * std::f32::consts::PI).sin().max(0.);
        (0.2 + 0.58 * u, 0.44 - 0.28 * up.powf(0.6))
    })
}
fn hash(x: u32, y: u32, k: u32) -> f32 {
    let mut h = x
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add(y.wrapping_mul(0x85eb_ca77))
        .wrapping_add(k.wrapping_mul(0xc2b2_ae3d));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.
}
/// Smooth noise that repeats every `wrap` cells across.
fn noise(x: f32, y: f32, wrap: u32, k: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let f = |v: f32| v * v * (3. - 2. * v);
    let (u, v) = (f(x - i), f(y - j));
    let at = |a: u32, b: u32| hash((i as u32 + a) % wrap, j as u32 + b, k);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
    top + (low - top) * v
}

/// The drawing, and what never changes from one hour to the next.
pub struct Scene {
    w: usize,
    h: usize,
    /// Land, nearness and snow for every pixel, 0 to 255.
    land: Vec<[u8; 3]>,
    /// Thin clouds for the rows above the skyline. The picture repeats sideways, so they drift.
    clouds: Vec<u8>,
    stars: Vec<(f32, f32, f32, f32)>,
    grain: Vec<i8>,
}
/// Rows that can hold sky, as a share of the height.
const SKY: f32 = 0.48;
const GRAIN: usize = 512;

impl Scene {
    /// From the land drawing's RGBA pixels. `None` when the size doesn't fit them.
    pub fn new(w: usize, h: usize, rgba: &[u8]) -> Option<Self> {
        if w == 0 || h == 0 || rgba.len() != w * h * 4 {
            return None;
        }
        let land = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        let rows = (h as f32 * SKY) as usize;
        let mut clouds = Vec::with_capacity(rows * w);
        for y in 0..rows {
            let v = y as f32 / h as f32;
            for x in 0..w {
                let u = x as f32 / w as f32;
                let mut n = 0.;
                for (o, a) in [(1u32, 0.5), (2, 0.27), (4, 0.15), (8, 0.08)] {
                    n += a * noise(u * (5 * o) as f32, v * (34 * o) as f32, 5 * o, o)
                }
                let band = smooth(0.0, 0.16, v) * (1. - smooth(0.36, 0.48, v));
                clouds.push((smooth(0.52, 0.78, n) * band * 255.) as u8)
            }
        }
        let stars = (0..260)
            .map(|i| {
                let r = |k| hash(i, 7, k);
                let big = r(3);
                (
                    r(1),
                    r(2).powf(1.25) * 0.42,
                    if big > 0.93 {
                        1.35
                    } else if big > 0.6 {
                        0.95
                    } else {
                        0.7
                    },
                    0.3 + 0.7 * r(4),
                )
            })
            .collect();
        // Fine print grain: soft noise with a few darker and lighter specks.
        let grain = (0..GRAIN * GRAIN)
            .map(|i| {
                let (x, y) = ((i % GRAIN) as u32, (i / GRAIN) as u32);
                let n = (hash(x, y, 21) + hash(x, y, 22) - 1.) * 7.;
                let speck = hash(x / 2, y / 2, 23);
                (n + if speck > 0.975 {
                    9.
                } else if speck < 0.05 {
                    -9.
                } else {
                    0.
                }) as i8
            })
            .collect();
        Some(Self {
            w,
            h,
            land,
            clouds,
            stars,
            grain,
        })
    }
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }
    /// The scene at `hour` as RGBA, every `step`th pixel. A `pale` page gets mist instead of dark
    /// woods in front.
    pub fn paint(&self, hour: f32, pale: bool, step: usize) -> (usize, usize, Vec<u8>) {
        let step = step.max(1);
        let (w, h) = (self.w / step, self.h / step);
        let view = View::new(self, hour, pale);
        let out = bands(w, h, |y, line| view.row(y * step, step, line));
        (w, h, out)
    }
    /// A whole day in one picture: midnight at both sides, noon in the middle. `span` is the share of
    /// the land that is in view, and `paper` the page it fades into.
    pub fn whole_day(&self, pale: bool, paper: Rgb, span: f32) -> (usize, usize, Vec<u8>) {
        let w = ((self.w as f32 * span) as usize).clamp(1, self.w);
        let left = ((self.w - w) as f32 * PEAK) as usize;
        let views: Vec<View> = (0..w)
            .map(|x| {
                let mut view = View::new(self, 12., pale);
                // The light of an hour and a half either side, so no hour has an edge.
                let at = (x as f32 + 0.5) / w as f32 * 24.;
                view.l = blend((-6..=6).map(|i| {
                    let off = i as f32 / 4.;
                    (light_at(at + off), 1.6 - off.abs())
                }));
                (view.sun, view.moon, view.low, view.birds) = (None, None, 0., 0.);
                view.paper = paper;
                view
            })
            .collect();
        let ratio = self.w as f32 / self.h as f32;
        let out = bands(w, self.h, |y, line| {
            let v = y as f32 / self.h as f32;
            for (x, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let view = &views[x];
                let px = view.pixel(view.base(v), left + x, y, v, ratio);
                view.print(px, x, y, v, out)
            }
            let stars = self
                .stars
                .iter()
                .map(|&(u, v, r, a)| (u * self.w as f32 - left as f32, v * self.h as f32, r, a));
            self.star_row(line, y, 1, stars, |x| {
                let covered = self.land[y * self.w + left + x][0] > 40;
                if covered { 0. } else { views[x].l.stars }
            })
        });
        (w, self.h, out)
    }
    /// The scene as a tall sheet: `ratio` wide to high, with the land over the lowest `land` of it and
    /// open sky above. The sun and moon keep to the part in view.
    pub fn hang(&self, hour: f32, pale: bool, ratio: f32, land: f32) -> (usize, usize, Vec<u8>) {
        let land = land.clamp(0.2, 1.);
        let h = (self.h as f32 / land) as usize;
        let w = ((h as f32 * ratio) as usize).clamp(1, self.w);
        let top = h - self.h;
        let left = ((self.w as f32 * PEAK - w as f32 * 0.5).max(0.) as usize).min(self.w - w);
        let mut view = View::new(self, hour, pale);
        // The skyline, and how much taller the sky above it is than in the drawing.
        let line_y = top as f32 + 0.42 * self.h as f32;
        let taller = line_y / (0.42 * self.h as f32);
        let (u0, span) = (left as f32 / self.w as f32, w as f32 / self.w as f32);
        let place = |(x, y): (f32, f32)| {
            (
                u0 + span * (0.16 + 0.68 * (x - 0.17) / 0.58),
                0.42 - (0.42 - y) * (1. + (taller - 1.) * 0.7),
            )
        };
        view.sun = view.sun.map(place);
        view.moon = view.moon.map(place);
        view.birds = 0.;
        let wide = self.w as f32 / self.h as f32;
        let out = bands(w, h, |y, line| {
            let v = (y as f32 - top as f32) / self.h as f32;
            let base = view.base(if v < 0.42 {
                0.42 * y as f32 / line_y
            } else {
                v
            });
            for (x, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let px = if y < top {
                    let u = (left + x) as f32 / self.w as f32;
                    view.sky(base, 0., u, v, wide)
                } else {
                    view.pixel(base, left + x, y - top, v, wide)
                };
                view.print(px, x, y, v.max(0.), out)
            }
            let (sw, sh) = (self.w as f32, self.h as f32);
            let stars = self.stars.iter().flat_map(|&(u, v, r, a)| {
                let x = u * sw - left as f32;
                let over = (sw - u * sw) - left as f32;
                [
                    (x, top as f32 + v * sh, r, a),
                    (over, top as f32 * (1. - v / 0.42), r, a),
                ]
            });
            self.star_row(line, y, 1, stars, |x| {
                if y >= top && self.land[(y - top) * self.w + left + x][0] > 40 {
                    0.
                } else {
                    view.l.stars
                }
            })
        });
        (w, h, out)
    }
    /// Draw the stars that touch one row. `lit` says how clear the sky is at each pixel.
    fn star_row(
        &self,
        line: &mut [u8],
        y: usize,
        step: usize,
        stars: impl Iterator<Item = (f32, f32, f32, f32)>,
        lit: impl Fn(usize) -> f32,
    ) {
        let px = line.as_chunks_mut::<4>().0;
        for (cx, cy, r, a) in stars {
            let dy = y as f32 - cy;
            if dy.abs() > r + 1. || cx + r + 1. < 0. {
                continue;
            }
            let first = ((cx - r - 1.).max(0.) as usize).div_ceil(step) * step;
            for x in (first..=(cx + r + 1.) as usize).step_by(step) {
                let Some(px) = px.get_mut(x / step) else {
                    break;
                };
                let d = (x as f32 - cx).hypot(dy);
                let a = (r + 0.5 - d).clamp(0., 1.) * a * lit(x);
                over(px, a, [0.93, 0.94, 1.])
            }
        }
    }
}
/// Lay a colour over a finished pixel.
fn over(px: &mut [u8; 4], a: f32, col: Rgb) {
    if a > 0. {
        for (o, c) in px.iter_mut().zip(col) {
            *o = (*o as f32 + (c * 255. - *o as f32) * a.min(1.)) as u8
        }
    }
}
/// Fill a picture row by row, sharing the rows between threads.
fn bands(w: usize, h: usize, row: impl Fn(usize, &mut [u8]) + Sync) -> Vec<u8> {
    let mut out = vec![0; w * h * 4];
    // The website's build has no threads.
    if cfg!(target_family = "wasm") {
        for (i, line) in out.chunks_mut(w * 4).enumerate() {
            row(i, line)
        }
        return out;
    }
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    let rows = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (i, band) in out.chunks_mut(rows * w * 4).enumerate() {
            let row = &row;
            s.spawn(move || {
                for (j, line) in band.chunks_mut(w * 4).enumerate() {
                    row(i * rows + j, line)
                }
            });
        }
    });
    out
}
/// The weighted middle of several lights.
fn blend(all: impl Iterator<Item = (Light, f32)>) -> Light {
    let mut sum = 0.;
    let mut out: Option<Light> = None;
    for (l, w) in all {
        sum += w;
        let t = w / sum;
        out = Some(match out {
            None => l,
            Some(o) => o.toward(&l, t),
        })
    }
    out.expect("at least one light")
}

/// Everything one picture needs, worked out before its first pixel.
struct View<'a> {
    scene: &'a Scene,
    l: Light,
    pale: bool,
    paper: Rgb,
    sun: Option<(f32, f32)>,
    moon: Option<(f32, f32)>,
    drift: usize,
    /// How low the sun is: 1 at the horizon.
    low: f32,
    birds: f32,
}
/// The gate on the hill, where a lantern burns at night.
const GATE: (f32, f32) = (1512. / 1800., 288. / 592.);
const PEAK: f32 = 0.39;
const FLOCK: [(f32, f32, f32); 6] = [
    (1072., 146., 7.),
    (1090., 153., 7.),
    (1108., 164., 7.),
    (1126., 154., 7.),
    (1144., 172., 7.),
    (1162., 170., 7.),
];

impl<'a> View<'a> {
    fn new(scene: &'a Scene, hour: f32, pale: bool) -> Self {
        let hour = hour.rem_euclid(24.);
        let sun = sun(hour);
        let low = sun.map_or(0., |s| smooth(0.16, 0.36, s.1));
        Self {
            scene,
            l: light_at(hour),
            pale,
            paper: tone(hour, pale)[0],
            sun,
            moon: moon(hour),
            drift: (hour / 24. * scene.w as f32) as usize,
            low,
            birds: (smooth(5.9, 6.6, hour) * (1. - smooth(8.5, 9.5, hour)))
                .max(smooth(15.8, 16.8, hour) * (1. - smooth(18.4, 19., hour))),
        }
    }
    /// The sky's own colour, which only changes with height.
    fn base(&self, v: f32) -> Rgb {
        let l = &self.l;
        if v < 0.21 {
            mix(l.sky[0], l.sky[1], smooth(-0.02, 0.21, v))
        } else {
            mix(l.sky[1], l.sky[2], smooth(0.21, 0.42, v))
        }
    }
    /// The colour at a pixel of the drawing, over the sky's `base`.
    fn pixel(&self, base: Rgb, x: usize, y: usize, v: f32, ratio: f32) -> Rgb {
        let s = self.scene;
        let u = x as f32 / s.w as f32;
        let [land, near, snow] = s.land[y * s.w + x].map(|b| b as f32 / 255.);
        let mut px = base;
        if land < 0.999 && v < SKY && (y + 1) * s.w <= s.clouds.len() {
            let cloud = s.clouds[y * s.w + (x + self.drift) % s.w] as f32 / 255.;
            px = self.sky(px, cloud, u, v, ratio)
        }
        if land > 0.001 {
            px = mix(px, self.ground(u, v, near, snow, ratio), land)
        }
        px
    }
    /// Put a colour down with the grain of the print.
    fn print(&self, px: Rgb, x: usize, y: usize, v: f32, out: &mut [u8; 4]) {
        let g = self.scene.grain[(y % GRAIN) * GRAIN + x % GRAIN] as f32 / 255.;
        // Grain fades with the picture, so the page under it stays clean.
        let g = g * (1. - smooth(0.6, 0.85, v)) * if self.pale { 0.8 } else { 1. };
        for (o, c) in out.iter_mut().zip(px) {
            *o = ((c + g).clamp(0., 1.) * 255. + 0.5) as u8
        }
        out[3] = 255
    }
    fn row(&self, y: usize, step: usize, line: &mut [u8]) {
        let s = self.scene;
        let v = y as f32 / s.h as f32;
        let ratio = s.w as f32 / s.h as f32;
        let base = self.base(v);
        for (i, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = i * step;
            self.print(self.pixel(base, x, y, v, ratio), x, y, v, out)
        }
        self.stamps(y, step, line)
    }
    fn sky(&self, mut px: Rgb, cloud: f32, u: f32, v: f32, ratio: f32) -> Rgb {
        let l = &self.l;
        if let Some((sx, sy)) = self.sun {
            let d2 = (u - sx).powi(2) * 0.62 + ((v - sy) / ratio).powi(2) * 1.6;
            let reach = 0.012 + 0.032 * self.low;
            let halo = (-d2 / reach).exp() * l.strength;
            px = mix(px, l.glow, halo * 0.85);
            // Low sun burns the far edge of the sky cooler.
            px = mix(
                px,
                l.sky[0],
                (smooth(0.35, 0.75, (u - sx).abs())) * 0.55 * self.low,
            );
        }
        if cloud > 0. {
            let lit = mix(l.sky[2], [1.; 3], 0.35 * (1. - l.stars));
            px = mix(px, lit, cloud * (0.5 - 0.36 * l.stars))
        }
        if let Some((sx, sy)) = self.sun {
            let d = ((u - sx) * ratio).hypot(v - sy);
            let r = 0.052 + 0.026 * self.low;
            let disc = mix(
                [1., 0.99, 0.93],
                mix([1., 0.93, 0.78], l.glow, 0.32),
                self.low,
            );
            px = mix(px, disc, 1. - smooth(r - 0.003, r + 0.001, d));
        }
        if let Some((mx, my)) = self.moon {
            let d = ((u - mx) * ratio).hypot(v - my);
            px = mix(
                px,
                [0.62, 0.68, 0.92],
                (-d * d / 0.03).exp() * 0.28 * l.stars,
            );
            let bite = ((u - mx) * ratio + 0.021).hypot(v - my + 0.012);
            let lit = (1. - smooth(0.0425, 0.0455, d)) * smooth(0.038, 0.042, bite);
            px = mix(px, [0.97, 0.94, 0.86], lit * smooth(0.1, 0.5, l.stars));
        }
        px
    }
    fn ground(&self, u: f32, v: f32, near: f32, snow: f32, ratio: f32) -> Rgb {
        let l = &self.l;
        // Every ridge takes a step from the far colour to the near one.
        let (far, front) = if self.pale {
            // Near woods stay a deep blue at the skyline and dissolve into mist below it.
            let deep = mix(mix(l.near, l.far, 0.3), [0.17, 0.2, 0.33], 0.55);
            (mix(l.far, [0.72, 0.71, 0.82], 0.45), deep)
        } else {
            (l.far, l.near)
        };
        let t = near * (1.35 - 0.35 * near);
        let mut px = mix(far, front, t);
        // Air between the ridges carries some of the horizon.
        px = mix(
            px,
            l.sky[2],
            (1. - near).powi(2) * 0.16 * (1. - 0.6 * l.stars),
        );
        // The side of the mountain that faces the sun.
        let side = self
            .sun
            .map_or(0., |(sx, _)| ((sx - PEAK) * 6.).clamp(-1., 1.));
        let facing = smooth(-0.012, 0.03, (u - PEAK) * side.signum()) * side.abs();
        let high = 1. - smooth(0.28, 0.46, v);
        px = mix(
            px,
            l.glow,
            facing * (1. - near).powi(3) * high * 0.2 * self.low,
        );
        if snow > 0. {
            let lit = mix(l.snow, mix(l.glow, [1.; 3], 0.42), facing * self.low * 0.8);
            px = mix(px, lit, snow)
        }
        // A lantern in the gate.
        let d2 = ((u - GATE.0) * ratio).powi(2) + (v - GATE.1).powi(2);
        px = mix(px, [1., 0.68, 0.34], (-d2 / 0.0016).exp() * 0.5 * l.stars);
        px = mix(px, [1., 0.88, 0.62], (-d2 / 0.00003).exp() * l.stars);
        // The foot of the picture is the page.
        mix(
            px,
            self.paper,
            if self.pale {
                smooth(0.5, 0.9, v)
            } else {
                smooth(0.6, 0.85, v)
            },
        )
    }
    /// Stars and birds: small marks drawn only where they are.
    fn stamps(&self, y: usize, step: usize, line: &mut [u8]) {
        let s = self.scene;
        // Marks sit behind the land.
        let open = |x: usize| x < s.w && s.land[y * s.w + x][0] <= 40;
        if self.l.stars > 0.02 {
            let stars = s
                .stars
                .iter()
                .map(|&(u, v, r, a)| (u * s.w as f32, v * s.h as f32, r, a));
            s.star_row(line, y, step, stars, |x| {
                // Sunlight still in the sky hides the stars near it.
                let u = x as f32 / s.w as f32;
                let near = self
                    .sun
                    .map_or(1., |(sx, _)| smooth(0.15, 0.6, (u - sx).abs()));
                if open(x) { self.l.stars * near } else { 0. }
            })
        }
        if self.birds > 0.02 {
            let k = s.w as f32 / 1800.;
            for (cx, cy, r) in FLOCK {
                let (cx, cy, r) = (cx * k, cy * k, r * k);
                if (y as f32 - cy).abs() > r {
                    continue;
                }
                let first = ((cx - r).max(0.) as usize).div_ceil(step) * step;
                for x in (first..=(cx + r) as usize).step_by(step) {
                    let t = (x as f32 - cx) / r;
                    // Two wings, each a shallow arc rising from the body.
                    let wing = cy - (t.abs() * 2.5).sin() * r * 0.4;
                    let d = (y as f32 - wing).abs();
                    if let Some(px) = line.as_chunks_mut::<4>().0.get_mut(x / step)
                        && open(x)
                    {
                        over(
                            px,
                            (1.7 - d).clamp(0., 1.) * self.birds * (1.1 - t.abs() * 0.5),
                            mix(self.l.near, self.l.far, 0.15),
                        )
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Rgb) -> f32 {
        let f = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    }
    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    fn hours() -> impl Iterator<Item = f32> {
        (0..24 * 12).map(|i| i as f32 / 12.)
    }
    /// A hill across the lower half.
    fn hill() -> Scene {
        let (w, h) = (360, 120);
        let px = (0..w * h).flat_map(|i| {
            if i / w > 60 {
                [255, 128, 0, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        Scene::new(w, h, &px.collect::<Vec<u8>>()).unwrap()
    }
    #[test]
    fn text_is_readable_at_every_hour() {
        for pale in [false, true] {
            for h in hours() {
                let t = tone(h, pale);
                for (i, least) in [(2, 11.), (3, 7.), (4, 4.5), (5, 4.5), (6, 4.5)] {
                    let got = contrast(t[i], t[0]);
                    assert!(got >= least, "colour {i} at {h} pale {pale}: {got:.2}");
                }
            }
        }
    }
    #[test]
    fn the_day_has_no_jumps() {
        let far = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0., f32::max);
        for h in hours() {
            let next = h + 1. / 30.;
            for pale in [false, true] {
                let (a, b) = (tone(h, pale), tone(next, pale));
                assert!((0..7).all(|i| far(a[i], b[i]) < 0.03), "tone jumps at {h}");
            }
            let (a, b) = (light_at(h), light_at(next));
            assert!(
                (0..3).all(|i| far(a.sky[i], b.sky[i]) < 0.04),
                "sky jumps at {h}"
            );
        }
    }
    #[test]
    fn the_sun_and_moon_take_turns() {
        assert!(sun(12.).is_some() && moon(12.).is_none());
        assert!(sun(0.).is_none() && moon(0.).is_some());
        assert!(
            sun(12.).unwrap().1 < sun(17.).unwrap().1,
            "highest at midday"
        );
        assert!(
            sun(8.).unwrap().0 < sun(16.).unwrap().0,
            "crosses from left to right"
        );
    }
    #[test]
    fn no_hour_paints_black() {
        let s = hill();
        for i in 0..24 * 20 {
            let h = i as f32 / 20.;
            for (x, y) in [sun(h), moon(h)].into_iter().flatten() {
                assert!(x.is_finite() && y.is_finite(), "{h}")
            }
            let px = s.paint(h, false, 4).2;
            let bright = px.as_chunks::<4>().0.iter().filter(|p| p[2] > 20).count();
            assert!(bright > px.len() / 4 / 3, "{h}")
        }
    }
    #[test]
    fn paints_at_any_hour_and_size() {
        let s = hill();
        let sum = |h: f32| {
            let (_, _, px) = s.paint(h, false, 1);
            px[..360 * 4 * 40].iter().map(|v| *v as u64).sum::<u64>()
        };
        assert!(sum(12.) > sum(0.) * 2, "noon is brighter than midnight");
        let (w, h, px) = s.paint(18., true, 2);
        assert_eq!((w, h, px.len()), (180, 60, 180 * 60 * 4));
        assert!(px.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        assert_eq!(
            s.paint(-1., false, 1).2,
            s.paint(23., false, 1).2,
            "hours wrap"
        );
        assert!(Scene::new(10, 10, &[0; 12]).is_none());
    }
    #[test]
    fn a_whole_day_runs_from_midnight_to_midnight() {
        let s = hill();
        let page = tone(18., false)[0];
        for span in [1., 0.5, 0.01] {
            let (w, h, px) = s.whole_day(false, page, span);
            assert_eq!(px.len(), w * h * 4);
            assert!((w as f32 - 360. * span).abs() <= 1.);
            let bright = |x: usize| (0..30).map(|y| px[(y * w + x) * 4 + 2] as u32).sum::<u32>();
            if w > 20 {
                assert!(bright(w / 2) > bright(2) * 2, "noon is in the middle");
                assert!(bright(w / 2) > bright(w - 3) * 2);
            }
            let last = &px[(h - 1) * w * 4..][..3];
            let want = page.map(|v| (v * 255. + 0.5) as u8);
            assert!(last.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1));
        }
    }
    #[test]
    fn a_tall_sheet_keeps_the_sun_in_view() {
        let s = hill();
        for (ratio, land) in [(0.52, 0.72), (1.6, 0.7), (9., 1.)] {
            let (w, h, px) = s.hang(12., false, ratio, land);
            assert_eq!(px.len(), w * h * 4);
            assert!(w <= 360);
            let white = |p: &&[u8; 4]| p[0] > 245 && p[1] > 240;
            assert!(px.as_chunks::<4>().0.iter().filter(white).count() > 20)
        }
    }
    #[test]
    fn the_foot_of_the_picture_is_the_page() {
        let s = hill();
        for pale in [false, true] {
            for h in [0., 6., 12., 18.] {
                let (w, high, px) = s.paint(h, pale, 1);
                let last = &px[(high - 1) * w * 4..][..3];
                let page = tone(h, pale)[0].map(|v| (v * 255. + 0.5) as u8);
                assert!(
                    last.iter().zip(page).all(|(a, b)| a.abs_diff(b) <= 1),
                    "{h} {pale}"
                );
            }
        }
    }
}
