//! Colours for headings, bold and italics. Each is one hue that is turned toward the theme on show, so it
//! belongs there and can always be read.
use super::*;

/// By the name it is saved under, what it is called, and its hue before a theme has its say.
pub const TONES: [(&str, &str, &str); 14] = [
    ("theme", "Theme", ""),
    ("second", "Theme’s second", ""),
    ("rose", "Rose", "#f0798a"),
    ("coral", "Coral", "#f08a6c"),
    ("amber", "Amber", "#eaa656"),
    ("honey", "Honey", "#e2c25f"),
    ("lime", "Lime", "#b0cf66"),
    ("green", "Green", "#7cc686"),
    ("teal", "Teal", "#56c7b2"),
    ("sky", "Sky", "#62bfe0"),
    ("blue", "Blue", "#7ba5f5"),
    ("violet", "Violet", "#a896f2"),
    ("orchid", "Orchid", "#d28ce0"),
    ("stone", "Stone", ""),
];
/// No colour, and for headings a different one on every level.
pub const NONE: &str = "none";
pub const LEVELS: &str = "levels";
const STEPS: [&str; 6] = ["theme", "teal", "amber", "violet", "rose", "stone"];
/// How much of its colour a heading's band has.
const BAND: (f32, f32) = (0.2, 0.17);

/// How far apart two colours are to the eye, from 1 to 21.
pub fn contrast(a: Color, b: Color) -> f32 {
    let light = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// A colour as this theme has it.
pub fn tone(id: &str, p: Palette) -> Option<Color> {
    let (_, _, hue) = TONES.iter().find(|t| t.0 == id)?;
    let mut c = match id {
        "theme" => p.accent,
        "second" => p.match_color,
        "stone" => p.soft,
        _ if p.light => hex(hue)?.mix(p.ink, 0.3),
        _ => hex(hue)?.mix(p.body, 0.1),
    };
    // Words in it are never harder to read than small print may be.
    for _ in 0..10 {
        if contrast(c, p.bg) >= 4.5 {
            break;
        }
        c = c.mix(p.ink, 0.15)
    }
    Some(c)
}
/// The colours chosen in Settings, made for one theme.
#[derive(Clone, Copy, Default)]
pub struct Tints {
    pub heads: [Option<Color>; 6],
    pub bold: Option<Color>,
    pub italic: Option<Color>,
}
impl Tints {
    pub fn of(set: &Settings, p: Palette) -> Self {
        let band = |i: usize| {
            let id = if set.head_tone == LEVELS {
                STEPS[i]
            } else {
                &set.head_tone
            };
            let c = tone(id, p)?;
            Some(c.alpha(if p.light { BAND.1 } else { BAND.0 }))
        };
        Self {
            heads: std::array::from_fn(band),
            bold: tone(&set.bold_tone, p),
            italic: tone(&set.italic_tone, p),
        }
    }
}
/// What can be chosen in one of the three rows.
pub fn choices(row: &str) -> Vec<&'static str> {
    let own = TONES.iter().map(|t| t.0);
    let each = (row == "head-tone").then_some(LEVELS);
    std::iter::once(NONE).chain(each).chain(own).collect()
}
pub fn name(id: &str) -> &'static str {
    match id {
        LEVELS => "By level",
        _ => TONES.iter().find(|t| t.0 == id).map_or("None", |t| t.1),
    }
}
impl State {
    /// What a row is set to.
    pub fn toned(&mut self, row: &str) -> &mut String {
        match row {
            "head-tone" => &mut self.settings.head_tone,
            "bold-tone" => &mut self.settings.bold_tone,
            _ => &mut self.settings.italic_tone,
        }
    }
    /// Take a colour by its name, or step to the one beside it.
    pub fn set_tone(&mut self, row: &str, to: &str) {
        let all = choices(row);
        let now = self.toned(row);
        let next = match to.parse::<isize>() {
            Ok(step) => {
                let i = all.iter().position(|t| t == now).unwrap_or(0) as isize;
                all[(i + step).rem_euclid(all.len() as isize) as usize]
            }
            Err(_) => all.into_iter().find(|t| *t == to).unwrap_or(NONE),
        };
        *now = next.into();
        self.persist()
    }
}
/// A row of dots to choose from: an empty one for no colour, then the colours.
pub fn dots(row_id: &'static str, now: &str, p: Palette) -> El {
    const DOT: f32 = 11.;
    let mut line = row().items_center();
    for id in choices(row_id) {
        let on = id == now;
        let act = format!("{row_id}:{id}");
        let look = el().size(DOT, DOT).radius(DOT * 0.5);
        let look = match id {
            NONE => look.border(1.3, p.soft),
            LEVELS => {
                let half = |x: f32, id: &str| {
                    el().absolute(x, 0.)
                        .size(DOT * 0.5, DOT)
                        .fill(tone(id, p).unwrap_or(p.soft))
                };
                look.clip_rounded(DOT * 0.5)
                    .child(half(0., "amber"))
                    .child(half(DOT * 0.5, "teal"))
            }
            _ => look.fill(tone(id, p).unwrap_or(p.soft)),
        };
        line = line.child(
            row()
                .key(act.replace(':', "-"))
                .role("radio")
                .label(name(id))
                .help(name(id))
                .size(19., 22.)
                .center()
                .press_scale(0.9)
                .motion(tok::motion::SNAPPY)
                .on_press(move |s: &mut State| s.act(&act))
                .child(
                    row()
                        .size(DOT + 6., DOT + 6.)
                        .radius(DOT)
                        .center()
                        .border(1.3, p.ink.alpha(if on { 0.8 } else { 0. }))
                        .child(look),
                ),
        )
    }
    line
}
