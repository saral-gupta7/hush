//! Hush's own mark: a level meter. Five bars stand for the app, a row of notches for how far down a
//! note you are, and on home one bar for every day. A silent day is a dot.
use super::*;
use chrono::{DateTime, Datelike, Days, Local, NaiveDate};

/// The mark's bars, as shares of its height.
pub const MARK: [f32; 5] = [0.32, 0.68, 1., 0.68, 0.32];
/// Notches in the track.
const NOTCHES: usize = 12;
/// A day's bar, how close days stand, and how tall the meter is.
const BAR: f32 = 3.;
const PITCH: f32 = 8.;
const TALL: f32 = 40.;
pub const HIGH: f32 = TALL + 22.;

/// The five bars, each in its own colour.
pub fn bars(size: f32, colors: [Color; 5]) -> El {
    let thick = size * 0.125;
    let mut r = row().size(size, size).items_center().justify_between();
    for (h, c) in MARK.into_iter().zip(colors) {
        r = r.child(el().size(thick, size * h).radius(thick * 0.5).fill(c))
    }
    r
}
pub fn mark(size: f32, c: Color) -> El {
    bars(size, [c; 5])
}
/// How far through something you are, in notches.
pub fn track(far: f32, on: Color, p: Palette) -> El {
    let lit = (far.clamp(0., 1.) * NOTCHES as f32).ceil().max(1.) as usize;
    let mut r = row().key("far").h(9.).gap(2.).items_center();
    for i in 0..NOTCHES {
        r = r.child(
            el().size(2., 9.)
                .radius(1.)
                .fill(if i < lit { on } else { p.ink.alpha(0.16) }),
        )
    }
    r
}
fn day_of(t: SystemTime) -> NaiveDate {
    DateTime::<Local>::from(t).date_naive()
}
impl Note {
    /// The days a note was begun and last written in.
    pub fn days(&self) -> impl Iterator<Item = NaiveDate> {
        let last = self.modified.map(day_of);
        let first = self.made.filter(|d| Some(*d) != last);
        last.into_iter().chain(first)
    }
    /// Work out the day the note was begun, from its front matter or else from `born`.
    pub fn date_made(&mut self) {
        static STAMP: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r#"(?m)^(?:created|date)\s*:\s*["']?(\d{4}-\d\d-\d\d)"#).unwrap()
        });
        self.made = self
            .content
            .strip_prefix("---\n")
            .and_then(|t| t.split_once("\n---"))
            .and_then(|(head, _)| STAMP.captures(head))
            .and_then(|m| m[1].parse().ok())
            .or_else(|| self.born.map(day_of))
    }
}
impl State {
    /// Count the notes of each day.
    pub fn count_days(&mut self) {
        self.days.clear();
        for day in self.library.notes.iter().flat_map(Note::days) {
            *self.days.entry(day).or_default() += 1
        }
        if self.demo {
            // Sample notes are all from today, so the days before get some of their own.
            for back in 1..200u64 {
                let n = (back * 7919 + back * back * 31) % 11;
                if n < 7 && back % 13 > 2 {
                    self.days
                        .insert(today() - Days::new(back), (n / 2 + 1) as u32);
                }
            }
        }
    }
    /// Show one day's notes, or everything again when it is already the one on show.
    pub fn show_day(&mut self, day: Option<NaiveDate>) {
        self.only = day.filter(|d| self.only != Some(*d));
        self.refresh()
    }
    /// Go to the nearest day before or after with something written.
    pub fn step_day(&mut self, back: bool) {
        let from = self.only.unwrap_or(today() + Days::new(1));
        let days = self.days.keys().copied().filter(|d| *d <= today());
        let next = if back {
            days.filter(|d| *d < from).max()
        } else {
            days.filter(|d| *d > from).min()
        };
        if back && next.is_none() {
            return;
        }
        // Past today there is no day left to show, so all of them come back.
        self.only = next;
        self.refresh()
    }
    /// What the meter says: the day under the pointer, the day on show, or today.
    fn reading_of_days(&self) -> String {
        let Some(day) = self.at_day.or(self.only) else {
            return lists::tally(self.days.get(&today()).copied().unwrap_or(0) as usize);
        };
        let year = if day.year() == today().year() {
            ""
        } else {
            " %Y"
        };
        let name = day.format(&format!("%a %-d %b{year}")).to_string();
        match self.days.get(&day).copied().unwrap_or(0) {
            0 => format!("Nothing on {name}"),
            1 => format!("1 note on {name}"),
            n => format!("{n} notes on {name}"),
        }
    }
}
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}
pub fn reading(s: &State, p: Palette) -> El {
    let on = s.at_day.or(s.only).is_some();
    code(s.reading_of_days(), 13., if on { p.ink } else { p.soft }).key("day-reading")
}
/// One bar for each of the last days, today at the right end, and the months under them.
pub fn days(s: &State, room: f32, p: Palette) -> El {
    let count = ((room / PITCH) as usize).clamp(28, 183);
    let step = (room - BAR) / (count - 1) as f32;
    let now = today();
    let near = s.at_day.or(s.only);
    let chosen: Vec<NaiveDate> = s
        .selected
        .and_then(|i| s.model.notes.get(i))
        .map_or(vec![], |n| n.days().collect());
    let mut out = el().key("days").size(room, HIGH);
    let mut last_name = -100.;
    for i in 0..count {
        let day = now - Days::new((count - 1 - i) as u64);
        let n = s.days.get(&day).copied().unwrap_or(0);
        let x = i as f32 * step;
        // Six notes fill the meter. A day a whole folder was copied in doesn't dwarf the rest.
        let level = ((1 + n) as f32).ln() / 7f32.ln();
        let tall = if n == 0 {
            BAR
        } else {
            (TALL * level.min(1.)).max(9.)
        };
        let tone = if near == Some(day) {
            p.ink
        } else {
            let c = if day == now {
                p.accent
            } else if n == 0 {
                p.ink.alpha(0.2)
            } else if near.is_none() && chosen.contains(&day) {
                p.ink.alpha(0.85)
            } else {
                p.ink.alpha(0.42)
            };
            // The others step back while one is being read.
            if near.is_some() {
                c.alpha(c.a * 0.45)
            } else {
                c
            }
        };
        out = out.child(
            row()
                .key(format!("day-{}", count - 1 - i))
                .absolute(x + BAR * 0.5 - step * 0.5, 0.)
                .size(step, TALL)
                .center()
                .role("button")
                .label(day.format("%-d %B").to_string())
                .on_hover_change(move |s: &mut State, on, tx| {
                    if on {
                        s.at_day = Some(day)
                    } else if s.at_day == Some(day) {
                        s.at_day = None
                    }
                    tx.instant()
                })
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.show_day(Some(day));
                    tx.instant()
                })
                .child(el().size(BAR, tall).radius(BAR * 0.5).fill(tone)),
        );
        // A month is named where it begins, if its name has room.
        if day.day() == 1 && x - last_name > 40. && x < room - 26. {
            last_name = x;
            out = out.child(
                code(day.format("%b").to_string(), 11., p.soft.alpha(0.8))
                    .absolute(x, TALL + 6.)
                    .w(30.),
            )
        }
    }
    out
}
