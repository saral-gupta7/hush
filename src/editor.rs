use super::*;
use crate::pictures::{Look, Side};
use regex::Regex;
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
};
/// Inline Markdown, longest forms first: code, bold-italic, bold, italic, strike, highlight,
/// wiki links, links, bare URLs, tags, footnotes and HTML comments.
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?P<code>`{1,3}[^`\n]+?`{1,3})
      | (?P<bi>\*\*\*[^*\n]+\*\*\*)
      | (?P<b>\*\*[^*\n]+\*\*|__[^_\n]+__)
      | (?P<i>\*[^*\s][^*\n]*\*|\b_[^_\s][^_\n]*_\b)
      | (?P<s>~~[^~\n]+~~)
      | (?P<h>==[^=\n]+==)
      | (?P<wiki>!?\[\[[^\]\n]+\]\])
      | (?P<img>!\[[^\]\n]*\]\((?:[^)"\n]+(?:"(?:\\.|[^"\\\n])*"\s*)?|[^)\n]+)\))
      | (?P<link>\[[^\]\n]*\]\([^)\n]*\))
      | (?P<url>https?://[^\s)>\]]+)
      | (?P<tag>(?:^|\s)\#[\p{L}\p{N}_/-]*\p{L}[\p{L}\p{N}_/-]*)
      | (?P<foot>\[\^[^\]\n]+\])
      | (?P<html><!--.*?-->)"#,
    )
    .unwrap()
});
/// List items: indent, marker, and an optional task box with its state character.
static LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<ind>\s*)(?P<mark>[-*+]|\d+[.)])\s+(?:(?P<box>\[(?P<state>.)\])(?:\s|$))?")
        .unwrap()
});
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""[^"]*"|'[^'\n]*'|\b(fn|function|const|let|var|def|return|if|else|elif|for|while|in|import|from|use|pub|struct|enum|impl|class|interface|type|true|false|null|None|nil|mut|async|await|match|package|func|go|select|case|switch|break|continue|try|catch|throw|new|self|this)\b|//.*|#.*|\b\d+(\.\d+)?\b"#).unwrap()
});

pub fn image_data(path: &Path) -> std::io::Result<Vec<u8>> {
    let meta = path.metadata()?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return Err(std::io::Error::other("Select an image up to 32 MB"));
    }
    fs::read(path)
}
/// Write a picture at the cursor. In a list or a heading it goes on a line of its own under the item, which
/// keeps its mark and its words.
pub fn put_picture(ed: &mut TextEdit, md: &str) {
    let (lo, hi) = ed.range();
    let (a, b) = line_at(&ed.text, lo);
    let line = &ed.text[a..b];
    if lo == hi && !fenced(&ed.text, a) && (item(line) || level(line).is_some()) {
        ed.set_caret(b);
        ed.insert(&format!("\n{md}"))
    } else {
        ed.insert(md)
    }
}
impl State {
    fn attach(&mut self, data: &[u8], ext: &str, tx: &mut Tx) {
        if self.demo {
            return;
        }
        let Some(n) = &self.current else { return };
        match vault::attach(&self.settings.root, &n.id, data, ext) {
            Ok(md) => {
                put_picture(&mut self.edit, &md);
                self.changed(tx);
                self.load_images()
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn files(&mut self, files: &[PathBuf], tx: &mut Tx) {
        for path in files {
            match image_data(path) {
                Ok(data) => self.attach(
                    &data,
                    &path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase(),
                    tx,
                ),
                Err(e) => self.error = e.to_string(),
            }
        }
    }
}
/// A range and the font family that draws it.
type Face = (Range<usize>, &'static str);
#[derive(Default)]
struct Styles {
    spans: Vec<Span>,
    hidden: Vec<Range<usize>>,
    fills: Vec<rune::LineFill>,
    /// Headings with a colour behind them.
    washes: Vec<Wash>,
    strikes: Vec<Strike>,
    /// Ranges set in another family: the marker fonts that draw bullets, boxes and rules.
    faces: Vec<Face>,
    /// Pictures written into the text, outside code.
    embeds: Vec<Range<usize>>,
    /// Blocks of code: their first line, and what is in them.
    codes: Vec<(Range<usize>, Range<usize>)>,
    /// Quotes with a kind, which have a panel and a sign.
    blocks: Vec<blocks::Spot>,
    /// Tables, from their first line to the end of their last.
    tables: Vec<Range<usize>>,
    /// Progress bars.
    bars: Vec<Progress>,
    /// How far in each line stands, and the rows it wraps to.
    lays: Vec<rune::LineLayout>,
}
/// A bar at the end of a line: where the line, its words and what stands for the bar begin, the bar, and how
/// far in and how large the words are.
struct Progress {
    from: usize,
    words: usize,
    at: Range<usize>,
    bar: bars::Bar,
    x: f32,
    scale: f32,
    weight: f32,
}
/// The colour behind a heading: where its line and its words begin, where they end, and how large they are.
struct Wash {
    from: usize,
    words: Range<usize>,
    tone: Color,
    scale: f32,
    weight: f32,
}
/// Something that hangs in a text: under the line that this place is in, or among its words.
struct Hung {
    at: usize,
    how: Hold,
    what: El,
}
enum Hold {
    Under(f32),
    Among(rune::InlineBox),
}
impl Hung {
    fn under(at: usize, tall: f32, what: El) -> Self {
        let how = Hold::Under(tall);
        Self { at, how, what }
    }
    fn among(at: usize, slot: rune::InlineBox, what: El) -> Self {
        let how = Hold::Among(slot);
        Self { at, how, what }
    }
    /// It takes no room, but what is in it can be drawn anywhere around it.
    fn point(at: usize, what: El) -> Self {
        let slot = rune::InlineBox::new(0.01, 1.).align(rune::InlineAlign::Baseline);
        Self::among(at, slot, what)
    }
}
/// Hang everything in a text. A field takes all of it before its colours and hidden marks: it sets the whole
/// text again for each thing it is given, and does that quickly only while there is nothing else.
fn hang(body: El, all: Vec<Hung>) -> El {
    all.into_iter().fold(body, |body, h| {
        // The words around it are in their new place at once, so it has to be as well.
        let what = h.what.instant_changes().transition(Transition::none());
        match h.how {
            Hold::Under(tall) => body.line_widget(h.at, tall, what),
            Hold::Among(slot) => body.inline(h.at, slot, what),
        }
    })
}
/// How far down its row a line of words stands.
const REST: f32 = 0.72;
/// Colour that is strongest where a heading begins and gone before its line ends. Behind every row it
/// wraps to it is one piece. A field and a page being read hold it in different ways.
fn washed(
    out: &mut Vec<Hung>,
    washes: &[Wash],
    src: &str,
    (size, width): (f32, f32),
    // The cursor, in a field. Its line shows the marks as well.
    at: Option<usize>,
    p: Palette,
) {
    for w in washes {
        // Measured the way it is set: as large words in the text's own face.
        let face = font(size, 400.).lh(size * 1.6);
        let how = rune::text::RichLayoutOptions::new().wrap_anywhere();
        let (words, mut spans) = match at {
            Some(at) if (w.from..=w.words.end).contains(&at) => {
                (src[w.from..w.words.end].to_owned(), vec![])
            }
            _ => {
                let (words, spans, _) = cell(&src[w.words.clone()], p);
                (words, spans)
            }
        };
        let all = Span::new(0, words.len());
        spans.insert(0, all.weight(w.weight).size(size * w.scale));
        let high = rune::text::measure_with(&words, &spans, face, Some(width - 0.5), how).1;
        let line = size * w.scale * 1.6;
        let rows = (high / line).round().max(1.);
        let fade = [
            (0., 1.),
            (0.2, 0.94),
            (0.38, 0.78),
            (0.56, 0.53),
            (0.74, 0.27),
            (0.89, 0.08),
            (1., 0.),
        ];
        let long = width + BAND;
        let paint = |top: f32| {
            el().absolute(-BAND, top)
                .size(long, line * rows)
                .radius(6.)
                .inert()
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    fade.map(|(at, k)| (at, w.tone.alpha(w.tone.a * k))),
                )
        };
        out.push(if at.is_some() {
            Hung::under(w.from, 0.01, el().child(paint(-line)))
        } else {
            Hung::point(w.words.start, el().child(paint(1. - line * REST)))
        })
    }
}
/// A line through a range, in a colour of its own if it has one.
pub type Strike = (usize, usize, Option<Color>);
/// The words of a table's cell: as they are written, with what is hidden of them, and as they are read.
pub struct Said {
    pub words: String,
    pub spans: Vec<Span>,
    pub strikes: Vec<Strike>,
    /// The same looks on the text as it is written.
    pub own: (Vec<Span>, Vec<Strike>, Vec<Range<usize>>),
    /// Where each byte of it went.
    pub to: Vec<usize>,
}
pub fn cell(src: &str, p: Palette) -> (String, Vec<Span>, Vec<Strike>) {
    // A cell has no room for a picture, so its caption or its name stands for it.
    let src = &*crate::pictures::worded(src, |e| {
        e.file.rsplit('/').next().unwrap_or(&e.file).to_owned()
    });
    let said = said(src, None, p);
    (said.words, said.spans, said.strikes)
}
/// What is hidden of a line while the cursor is somewhere else.
pub fn hidden(src: &str, p: Palette) -> Vec<Range<usize>> {
    said(src, None, p).own.2
}
/// Marks show while the cursor is among what they mark. Beside it, they don't.
pub fn said(src: &str, cursor: Option<usize>, p: Palette) -> Said {
    let mut md = Styles::default();
    let cursor = cursor.filter(|c| {
        let mut all = INLINE.find_iter(src);
        all.any(|m| m.start() < *c && *c < m.end())
    });
    inline(&mut md, src, 0, src.len(), cursor, p);
    for (i, _) in src.match_indices("\\|") {
        md.hidden.push(i..i + 1)
    }
    let kept = |i: usize| !md.hidden.iter().any(|r| r.contains(&i));
    let mut words = String::new();
    // Where each byte went.
    let mut to = Vec::with_capacity(src.len() + 1);
    for (i, c) in src.char_indices() {
        to.extend(std::iter::repeat_n(words.len(), c.len_utf8()));
        if kept(i) {
            words.push(c)
        }
    }
    to.push(words.len());
    let mut spans = md.spans.clone();
    for s in &mut spans {
        s.start = to[s.start as usize] as u32;
        s.end = to[s.end as usize] as u32
    }
    spans.retain(|s| s.start < s.end);
    let strikes = md.strikes.iter().map(|(a, b, c)| (to[*a], to[*b], *c));
    Said {
        words,
        spans,
        strikes: strikes.collect(),
        own: (md.spans, md.strikes, md.hidden),
        to,
    }
}
#[cfg(test)]
pub fn styles_for_test(
    src: &str,
    size: f32,
    p: Palette,
    active: Option<usize>,
) -> (Vec<Range<usize>>, Vec<Face>) {
    let s = styles(src, size, 24., p, active);
    (s.hidden, s.faces)
}
#[cfg(test)]
pub fn lays_for_test(src: &str, size: f32, step: f32, p: Palette) -> Vec<rune::LineLayout> {
    styles(src, size, step, p, None).lays
}
#[cfg(test)]
pub fn bands_for_test(src: &str, p: Palette) -> usize {
    let md = styles(src, 16., 24., p, None);
    md.fills.len() + md.washes.len()
}
/// How far the band behind a heading stands out past its words.
pub const BAND: f32 = 12.;
/// The panel behind a block.
fn panel(from: usize, to: usize, c: Color) -> rune::LineFill {
    rune::LineFill::new(from, to)
        .bg(c.alpha(0.09))
        .radius(9.)
        .outset_x(14.)
        .outset_y(9.)
}
fn heading_scale(level: usize) -> f32 {
    [1.55, 1.32, 1.16, 1.06, 1., 1.][level.clamp(1, 6) - 1]
}
/// How heavy each of them is.
const WEIGHTS: [f32; 6] = [520., 510., 500., 500., 500., 490.];
/// The title's size beside the text.
const TITLE: f32 = 1.7;
/// How wide the blank at the start of a line is, in columns. A tab is four of them.
pub fn columns(line: &str) -> usize {
    line.chars()
        .map_while(|c| match c {
            ' ' => Some(1),
            '\t' => Some(4),
            _ => None,
        })
        .sum()
}
/// The level of a heading, from 1 to 6.
pub fn level(line: &str) -> Option<usize> {
    let n = line.bytes().take_while(|b| *b == b'#').count();
    ((1..=6).contains(&n) && line[n..].starts_with(' ')).then_some(n)
}
/// Whether a line is an item of a list.
pub fn item(line: &str) -> bool {
    LIST.is_match(line) && !rule(line)
}
/// Shapes for bullets, one for each level of a list, over and over.
const BULLETS: [&str; 4] = ["Hush Disc", "Hush Ring", "Hush Square", "Hush Dash"];
/// How wide the mark of a list item is with the space after it, so that the rows its words wrap to begin
/// right under the first one. The marks are drawn with fonts of a known width: Hush's own, and Geist for
/// numbers. `Scripts/fonts/marks.py` has the first two.
fn mark_width(mark: &str, boxed: bool, size: f32) -> f32 {
    const AIR: f32 = 0.3;
    const BULLET: f32 = 0.606;
    const BOX: f32 = 0.82;
    let figure = |c: char| match c {
        '0' => 0.673,
        '1' => 0.406,
        '2' => 0.63,
        '3' => 0.625,
        '4' => 0.629,
        '5' => 0.641,
        '6' => 0.604,
        '7' => 0.531,
        '8' => 0.624,
        '9' => 0.606,
        '.' => 0.213,
        _ => 0.29,
    };
    let numbered = mark.as_bytes()[0].is_ascii_digit();
    let (wide, letters) = match (numbered, boxed) {
        (false, false) => (BULLET + AIR, 2),
        (false, true) => (BOX + AIR, 2),
        (true, _) => {
            let n: f32 = mark.chars().map(figure).sum();
            let own = n + GEIST_SPACE;
            if boxed {
                (own + BOX + AIR, mark.len() + 3)
            } else {
                (own, mark.len() + 1)
            }
        }
    };
    wide * size + font(size, 400.).tracking * letters as f32
}
const GEIST_SPACE: f32 = 0.243;
fn styles(source: &str, size: f32, step: f32, p: Palette, active: Option<usize>) -> Styles {
    let mut out = Styles::default();
    // The items a line can be nested in: how far in they are in the file, and where their words begin.
    let mut nest: Vec<(usize, f32)> = vec![];
    let mut row = 0;
    let code_bg = p.ink.alpha(if p.light { 0.045 } else { 0.055 });
    let mut start = 0;
    let mut fence: Option<(usize, usize, &str)> = None;
    let mut callout: Option<(Color, usize)> = None;
    // YAML front matter reads as a quiet block of metadata.
    if let Some(rest) = source.strip_prefix("---\n")
        && let Some(close) = rest.find("\n---")
    {
        let b = 4 + close + 4;
        out.spans.push(
            Span::new(0, b.min(source.len()))
                .mono()
                .size(size * 0.82)
                .color(p.soft),
        );
        start = source[..b.min(source.len())].len();
        row = source[..start].matches('\n').count()
    }
    let mut table = 0;
    for raw in source[start..].split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let a = start;
        let at_row = row;
        row += 1;
        let lay = |out: &mut Styles, first: f32, rest: f32| {
            out.lays.resize(at_row + 1, Default::default());
            out.lays[at_row] = rune::LineLayout {
                first_line_x: first,
                wrap_x: rest,
                nowrap: false,
            }
        };
        if fence.is_none() && a >= table && line.contains('|') {
            let near = source[a..].split('\n').take_while(|l| l.contains('|'));
            let near: Vec<_> = near.collect();
            if let Some(n) = crate::tidy::table(&near, 0) {
                table = a + near[..n].iter().map(|l| l.len() + 1).sum::<usize>();
                out.tables.push(a..table - 1)
            }
        }
        let b = a + line.len();
        start += raw.len();
        let show = active.is_some_and(|i| (a..=b).contains(&i));
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        // Fenced code: a tinted block, mono text, light token colours.
        if let Some((open, opened, tick)) = fence {
            if trimmed.starts_with(tick) {
                let body = (opened + 1).min(a)..a.saturating_sub(1).max((opened + 1).min(a));
                out.codes.push((open..opened, body));
                // The fences show only while the cursor is somewhere in the block.
                if !active.is_some_and(|i| (open..=b).contains(&i)) {
                    let ticks = source[open..opened].len()
                        - source[open..opened]
                            .trim_start_matches([' ', '`', '~'])
                            .len();
                    out.hidden.push(open..open + ticks);
                    // Kept but clear, so the block still has its last line.
                    out.spans
                        .push(Span::new(a, b).size(size * 0.8).color(p.soft.alpha(0.)));
                } else {
                    out.spans.push(
                        Span::new(a, b)
                            .mono()
                            .size(size * 0.8)
                            .color(p.soft.alpha(0.8)),
                    );
                }
                out.fills.push(
                    rune::LineFill::new(open, b)
                        .bg(code_bg)
                        .radius(4.)
                        .outset_x(10.),
                );
                fence = None;
            } else {
                out.spans
                    .push(Span::new(a, b).mono().size(size * 0.88).color(p.body));
                for tok in CODE.find_iter(line) {
                    let t = tok.as_str();
                    let c = if t.starts_with(['"', '\'']) {
                        p.match_color
                    } else if t.starts_with("//") || t.starts_with('#') {
                        p.soft
                    } else if t.as_bytes()[0].is_ascii_digit() {
                        p.violet()
                    } else {
                        p.accent
                    };
                    out.spans
                        .push(Span::new(a + tok.start(), a + tok.end()).color(c))
                }
            }
            continue;
        }
        for tick in ["```", "~~~"] {
            if trimmed.starts_with(tick) && !trimmed[3..].contains(tick) {
                fence = Some((a, b, tick));
            }
        }
        if fence.is_some_and(|f| f.0 == a) {
            out.spans.push(
                Span::new(a, b)
                    .mono()
                    .size(size * 0.8)
                    .color(p.soft.alpha(0.8)),
            );
            continue;
        }
        if line.is_empty() {
            callout = None;
            continue;
        }
        if a >= table
            && let Some((r, bar)) = bars::ends(line)
        {
            out.hidden.push(a + r.start..a + r.end);
            let words = lead(source, a).max(a + indent).min(a + r.start);
            let marks = level(&line[words - a..r.start]).map(|n| n + 1);
            let first = a == 0 && line.starts_with("# ");
            let head = level(&line[indent..]);
            out.bars.push(Progress {
                from: a,
                words: words + marks.unwrap_or(0),
                at: a + r.start..a + r.end,
                bar,
                x: at_row as f32,
                scale: match head {
                    _ if first => TITLE,
                    Some(n) => heading_scale(n),
                    None => 1.,
                },
                weight: if head.is_some() { 510. } else { 400. },
            })
        }
        // Block quotes and callouts.
        let mut body = a + indent;
        if let Some(q) = blocks::quoted(line) {
            // Its marks never show, so a line is as wide with the cursor in it as without.
            body = a + q.body;
            out.hidden.push(a..body);
            if let Some((name, after)) = q.head {
                let name = a + name.start..a + name.end;
                let after = a + after;
                let kind = blocks::find(&source[name.clone()]);
                let c = blocks::tone(kind, p);
                out.hidden.push(body..body + 2);
                out.hidden.push(name.end..after);
                // A titled block shows its title; an untitled one shows its kind.
                let titled = !source[after..b].trim().is_empty();
                let words = if titled {
                    out.hidden.push(name.clone());
                    after..b
                } else {
                    name.clone()
                };
                out.spans
                    .push(Span::new(words.start, words.end).weight(560.).color(c));
                out.blocks.push(blocks::Spot {
                    from: a,
                    words: words.start,
                    kind,
                });
                callout = Some((c, a));
                lay(&mut out, blocks::INSET, blocks::INSET);
                out.fills.push(panel(a, b, c));
                continue;
            }
            match callout {
                // One panel behind the whole block, grown line by line.
                Some((c, open)) => {
                    out.fills.pop();
                    out.fills.push(panel(open, b, c));
                    lay(&mut out, blocks::INSET, blocks::INSET)
                }
                None => {
                    out.fills.push(
                        rune::LineFill::new(a, b)
                            .left_bar(2., p.ink.alpha(0.2))
                            .outset_x(12.),
                    );
                    out.spans.push(Span::new(body, b).color(p.soft))
                }
            }
        } else {
            callout = None
        }
        let text = &source[body..b];
        // What isn't part of a list ends it, unless it stands under the words of an item.
        let wide = columns(line);
        let listed = LIST.captures(text).filter(|_| !rule(text));
        if listed.is_none() {
            while nest.last().is_some_and(|n| n.0 >= wide) {
                nest.pop();
            }
            if let Some((_, x)) = nest.last()
                && indent > 0
                && body == a + indent
            {
                out.hidden.push(a..body);
                lay(&mut out, *x, *x)
            }
        }
        // Headings.
        let level = text.bytes().take_while(|v| *v == b'#').count();
        if (1..=6).contains(&level) && text[level..].starts_with(' ') {
            let content = body + level + 1;
            let first = level == 1 && a == 0 && body == 0;
            if let Some(tone) = p.tints.heads[level - 1].filter(|_| content < b) {
                out.washes.push(Wash {
                    from: a,
                    words: content..b,
                    tone,
                    scale: if first { TITLE } else { heading_scale(level) },
                    weight: if first { 500. } else { WEIGHTS[level - 1] },
                })
            }
            if first {
                out.hidden.push(0..content);
                if content < b {
                    out.spans.push(
                        Span::new(content, b)
                            .weight(500.)
                            .size(size * TITLE)
                            .color(p.ink),
                    )
                }
                inline(&mut out, source, body, b, active, p);
                continue;
            }
            if show || content == b {
                out.spans
                    .push(Span::new(body, content).color(p.soft.alpha(0.6)))
            } else {
                out.hidden.push(body..content)
            }
            if content < b {
                out.spans.push(
                    Span::new(content, b)
                        .weight(WEIGHTS[level - 1])
                        .size(size * heading_scale(level))
                        .color(if level >= 5 { p.soft } else { p.ink }),
                )
            }
        } else if text.len() >= 3
            && text
                .chars()
                .all(|c| c == text.as_bytes()[0] as char || c == ' ')
            && matches!(text.as_bytes()[0], b'-' | b'*' | b'_')
        {
            // A horizontal rule: the first three marks draw one thin line.
            if show {
                out.spans.push(Span::new(body, b).color(p.soft));
            } else {
                out.spans.push(Span::new(body, b).color(p.ink.alpha(0.22)));
                let mut kept = 0;
                for (i, c) in text.char_indices() {
                    if c != ' ' && kept < 3 {
                        kept += 1;
                        out.faces.push((body + i..body + i + 1, "Hush Rule"))
                    } else {
                        out.hidden.push(body + i..body + i + 1)
                    }
                }
            }
            continue;
        } else if text.starts_with('|') || a < table {
            // Tables: mono with quiet pipes.
            out.spans
                .push(Span::new(body, b).mono().size(size * 0.86).color(p.body));
            for (i, ch) in text.char_indices() {
                if matches!(ch, '|' | ':')
                    || (ch == '-' && text.trim_matches(['|', '-', ':', ' ']).is_empty())
                {
                    out.spans
                        .push(Span::new(body + i, body + i + 1).color(p.soft.alpha(0.6)))
                }
            }
            continue;
        } else if let Some(m) = listed {
            let mark = m.name("mark").unwrap();
            // Nested means further in than the item before by a mark and its space. How much further is up
            // to whoever wrote the file, and doesn't change how far in it is drawn.
            let quoted = body > a + indent;
            if quoted {
                nest.clear()
            }
            while nest.last().is_some_and(|n| n.0 > wide) {
                nest.pop();
            }
            let held = nest.last().is_some_and(|n| n.0 + 2 > wide);
            if held {
                nest.pop();
            }
            let depth = nest.len();
            let from = depth as f32 * step * size / 16.;
            let boxed = m.name("box").is_some();
            let words = from + mark_width(mark.as_str(), boxed, size);
            nest.push((wide, words));
            if !quoted && indent > 0 {
                out.hidden.push(a..body)
            }
            let inset = if quoted && callout.is_some() {
                blocks::INSET
            } else {
                0.
            };
            lay(&mut out, from + inset, words + inset);
            if !boxed && body + mark.end() + 1 < body + m.get(0).unwrap().end() {
                out.hidden
                    .push(body + mark.end() + 1..body + m.get(0).unwrap().end())
            }
            let bullet = !mark.as_str().as_bytes()[0].is_ascii_digit();
            let at = body + mark.start()..body + mark.end();
            if let Some(bx) = m.name("box") {
                let state = m.name("state").map_or(" ", |s| s.as_str());
                let (i, j) = (body + bx.start(), body + bx.end());
                let done = matches!(state, "x" | "X");
                let cancel = state == "-";
                let tone = match state {
                    " " | "-" => p.soft,
                    "x" | "X" | "/" => p.accent,
                    _ => p.violet(),
                };
                if bullet {
                    out.hidden.push(at.start..i)
                } else {
                    out.spans
                        .push(Span::new(at.start, i).weight(500.).color(p.soft));
                    out.faces.push((at.start..i, "Geist"))
                }
                if matches!(state, " " | "x" | "X" | "-" | "/") {
                    // One character stays and is drawn as the box.
                    let keep = if state == " " { j - 1..j } else { i + 1..i + 2 };
                    out.hidden.push(i..keep.start);
                    if keep.end < j {
                        out.hidden.push(keep.end..j)
                    }
                    out.spans.push(Span::new(keep.start, keep.end).color(tone));
                    // With the space after it, whose width is known.
                    let past = keep.end.max(j);
                    let end = (past + 1).min(b);
                    out.faces.push((keep, "Hush Task"));
                    if past < end {
                        out.faces.push((past..end, "Hush Task"))
                    }
                } else {
                    out.spans
                        .push(Span::new(i, j).mono().weight(560.).color(tone));
                }
                let rest = body + m.get(0).unwrap().end();
                // The line through them ends where they do, before a bar.
                let b = match out.bars.last() {
                    Some(bar) if bar.from == a => a + source[a..bar.at.start].trim_end().len(),
                    _ => b,
                };
                if (done || cancel) && rest < b {
                    out.spans.push(Span::new(rest, b).color(p.soft));
                    out.strikes.push((rest, b, Some(p.soft.alpha(0.7))));
                }
            } else if bullet {
                // A bullet is always a bullet, with a shape and a colour for each level.
                let c = [p.accent, p.violet(), p.match_color, p.soft][depth % 4];
                out.spans.push(Span::new(at.start, at.end).color(c));
                let end = (at.end + 1).min(b);
                out.faces.push((at.start..end, BULLETS[depth % 4]));
            } else {
                out.spans
                    .push(Span::new(at.start, at.end).weight(500.).color(p.accent));
                out.faces.push((at.start..(at.end + 1).min(b), "Geist"))
            }
        }
        inline(&mut out, source, body, b, active, p);
    }
    // How far in they are is known once their lines have been laid.
    for b in &mut out.bars {
        b.x = out.lays.get(b.x as usize).map_or(0., |l| l.wrap_x)
    }
    out
}
/// Inline marks inside one line. Each keeps its syntax hidden until the cursor touches it.
fn inline(out: &mut Styles, source: &str, a: usize, b: usize, active: Option<usize>, p: Palette) {
    let line = &source[a..b];
    let bold = p.tints.bold.unwrap_or(p.ink);
    for cap in INLINE.captures_iter(line) {
        let m = cap.get(0).unwrap();
        let (i, j) = (a + m.start(), a + m.end());
        let t = m.as_str();
        let show = active.is_some_and(|c| (i..=j).contains(&c));
        let hide = |out: &mut Styles, r: Range<usize>| {
            if show {
                out.spans
                    .push(Span::new(r.start, r.end).color(p.soft.alpha(0.55)))
            } else {
                out.hidden.push(r)
            }
        };
        if cap.name("code").is_some() {
            let n = t.bytes().take_while(|c| *c == b'`').count();
            let k = t.bytes().rev().take_while(|c| *c == b'`').count().min(n);
            out.spans.push(
                Span::new(i + n, j - k)
                    .mono()
                    .bg(p.ink.alpha(0.07), 2.)
                    .color(p.match_color),
            );
            hide(out, i..i + n);
            hide(out, j - k..j);
        } else if cap.name("bi").is_some() {
            out.spans
                .push(Span::new(i, j).weight(560.).italic().color(bold));
            hide(out, i..i + 3);
            hide(out, j - 3..j);
        } else if cap.name("b").is_some() {
            out.spans.push(Span::new(i, j).weight(560.).color(bold));
            hide(out, i..i + 2);
            hide(out, j - 2..j);
        } else if cap.name("i").is_some() {
            let e = Span::new(i, j).italic();
            out.spans.push(match p.tints.italic {
                Some(c) => e.color(c),
                None => e,
            });
            hide(out, i..i + 1);
            hide(out, j - 1..j);
        } else if cap.name("s").is_some() {
            out.strikes.push((i + 2, j - 2, None));
            out.spans.push(Span::new(i, j).color(p.soft));
            hide(out, i..i + 2);
            hide(out, j - 2..j);
        } else if cap.name("h").is_some() {
            out.spans.push(
                Span::new(i + 2, j - 2)
                    .bg(p.match_color.alpha(0.22), 1.)
                    .color(p.ink),
            );
            hide(out, i..i + 2);
            hide(out, j - 2..j);
        } else if cap.name("img").is_some()
            || cap.name("wiki").is_some() && crate::pictures::embeds(t).next().is_some()
        {
            out.embeds.push(i..j);
            out.spans.push(Span::new(i, j).color(p.soft));
        } else if cap.name("wiki").is_some() {
            let open = if t.starts_with('!') { 3 } else { 2 };
            let inner = &t[open..t.len() - 2];
            let shown = inner.rfind('|').map_or(open, |x| open + x + 1);
            out.spans.push(
                Span::new(i + shown, j - 2)
                    .color(p.accent)
                    .underline(p.accent.alpha(0.35)),
            );
            hide(out, i..i + shown);
            hide(out, j - 2..j);
        } else if cap.name("link").is_some() {
            let close = t.find("](").unwrap_or(t.len() - 1);
            out.spans.push(
                Span::new(i + 1, i + close)
                    .color(p.accent)
                    .underline(p.accent.alpha(0.35)),
            );
            hide(out, i..i + 1);
            hide(out, i + close..j);
        } else if cap.name("url").is_some() {
            out.spans.push(
                Span::new(i, j)
                    .color(p.accent)
                    .underline(p.accent.alpha(0.3)),
            );
        } else if cap.name("tag").is_some() {
            let at = i + t.find('#').unwrap_or(0);
            out.spans.push(
                Span::new(at, j)
                    .color(p.accent)
                    .bg(p.accent.alpha(0.12), 2.),
            );
        } else {
            out.spans.push(Span::new(i, j).color(p.soft));
        }
    }
}
fn check(line: &str) -> Option<bool> {
    let m = LIST.captures(line)?;
    m.name("box")?;
    Some(matches!(
        m.name("state").map(|s| s.as_str()),
        Some("x" | "X")
    ))
}
fn toggle(s: &mut State, offset: usize, tx: &mut Tx) -> bool {
    let Some(before) = s.edit.text.get(..offset) else {
        return false;
    };
    let start = before.rfind('\n').map_or(0, |x| x + 1);
    let line = s.edit.text[start..].lines().next().unwrap_or("");
    if let Some(m) = LIST.captures(line)
        && let Some(bx) = m.name("box")
        && (start + bx.start()..=start + bx.end()).contains(&offset)
    {
        let done = check(line) == Some(true);
        let (a, b) = (start + bx.start() + 1, start + bx.end() - 1);
        let grown = 1 - (b - a) as isize;
        let at = s.edit.focus;
        s.edit.set_selection(a, b);
        s.edit.insert(if done { " " } else { "x" });
        // The cursor stays where it was.
        let at = if at >= b {
            at.saturating_add_signed(grown)
        } else {
            at
        };
        s.edit.set_caret(at.max(lead(&s.edit.text, at)));
        s.changed(tx);
        return true;
    }
    false
}
pub fn line_at(text: &str, i: usize) -> (usize, usize) {
    let i = text.floor_char_boundary(i.min(text.len()));
    (
        text[..i].rfind('\n').map_or(0, |x| x + 1),
        text[i..].find('\n').map_or(text.len(), |x| i + x),
    )
}
pub fn fenced(text: &str, start: usize) -> bool {
    text[..start]
        .lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count()
        % 2
        == 1
}
fn rule(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3
        && t.starts_with(['-', '*', '_'])
        && t.chars().all(|c| c == ' ' || t.starts_with(c))
        && t.chars().filter(|c| *c != ' ').count() >= 3
}
/// Where the text of the line holding `i` begins: past a list marker, a checkbox or the title's
/// `# `. The cursor never rests before it.
pub fn lead(text: &str, i: usize) -> usize {
    let (a, b) = line_at(text, i);
    let line = &text[a..b];
    if a == 0 && line.starts_with("# ") {
        return 2;
    }
    match LIST.captures(line) {
        Some(m) if !rule(line) && !fenced(text, a) => a + m.get(0).unwrap().end(),
        _ => match blocks::quoted(line) {
            Some(q) if !fenced(text, a) => a + q.head.map_or(q.body, |h| h.1),
            _ => a,
        },
    }
}
/// The marker the line after this one starts with, when this one is a list item or a quote.
pub fn continuation(text: &str, i: usize) -> Option<String> {
    let (a, b) = line_at(text, i);
    let line = &text[a..b];
    if fenced(text, a) || rule(line) {
        return None;
    }
    if let Some(m) = LIST.captures(line) {
        let mark = &m["mark"];
        let mark = match mark[..mark.len() - 1].parse::<u64>() {
            Ok(n) => format!("{}{}", n + 1, &mark[mark.len() - 1..]),
            Err(_) => mark.to_owned(),
        };
        let task = if m.name("box").is_some() { "[ ] " } else { "" };
        return Some(format!("{}{mark} {task}", &m["ind"]));
    }
    let rest = line.trim_start_matches(['>', ' ']);
    line.trim_start()
        .starts_with('>')
        .then(|| line[..line.len() - rest.len()].trim_end().to_owned() + " ")
}
/// Count on from the numbered item at the cursor, so inserting one keeps the rest in order.
pub fn renumber(ed: &mut TextEdit) {
    let caret = ed.focus;
    let (_, b) = line_at(&ed.text, caret);
    let item = |line: &str| {
        let m = LIST.captures(line)?;
        let mark = m.name("mark")?;
        let n = mark.as_str()[..mark.len() - 1].parse::<u64>().ok();
        Some((m["ind"].len(), n, mark.range()))
    };
    let (a, _) = line_at(&ed.text, caret);
    let Some((indent, Some(mut n), _)) = item(&ed.text[a..b]) else {
        return;
    };
    let mut out = String::new();
    let mut at = (b + 1).min(ed.text.len());
    let from = at;
    for raw in ed.text[from..].split_inclusive('\n') {
        let line = raw.trim_end_matches('\n');
        match item(line) {
            Some((i, Some(_), mark)) if i == indent => {
                n += 1;
                out += &format!("{}{n}{}", &raw[..mark.start], &raw[mark.end - 1..])
            }
            Some((i, _, _)) if i > indent => out += raw,
            _ if line.len() - line.trim_start().len() > indent => out += raw,
            _ => break,
        }
        at += raw.len()
    }
    if ed.text[from..at] != out {
        ed.set_selection(from, at);
        ed.insert(&out);
        ed.set_caret(caret)
    }
}
/// Indent or outdent the lines the selection touches by one level.
pub fn shift(ed: &mut TextEdit, right: bool) {
    let (lo, hi) = ed.range();
    let caret = ed.focus;
    let one = lo == hi;
    let a = line_at(&ed.text, lo).0;
    let b = line_at(
        &ed.text,
        if hi > lo && ed.text[..hi].ends_with('\n') {
            hi - 1
        } else {
            hi
        },
    )
    .1;
    let mut head = 0isize;
    let moved: Vec<String> = ed.text[a..b]
        .split('\n')
        .enumerate()
        .map(|(i, l)| {
            let new = if right {
                format!("  {l}")
            } else {
                l.strip_prefix('\t')
                    .or_else(|| l.strip_prefix("  "))
                    .or_else(|| l.strip_prefix(' '))
                    .unwrap_or(l)
                    .to_owned()
            };
            if i == 0 {
                head = new.len() as isize - l.len() as isize
            }
            new
        })
        .collect();
    let moved = moved.join("\n");
    let end = a + moved.len();
    ed.set_selection(a, b);
    ed.insert(&moved);
    if one {
        ed.set_caret(caret.saturating_add_signed(head).max(a))
    } else {
        ed.set_selection(a, end)
    }
}
/// List keys while typing: Return goes on with the list, Tab nests an item, Backspace at its
/// start removes the marker, and Left steps over it.
pub fn typing_key(ed: &mut TextEdit, e: &KeyEvent) -> bool {
    if e.mods.cmd || e.mods.alt || e.mods.ctrl {
        return false;
    }
    let (lo, hi) = ed.range();
    let (a, b) = line_at(&ed.text, lo);
    let edge = lead(&ed.text, lo);
    let list = LIST.is_match(&ed.text[a..b]) && edge > a;
    match e.key {
        Key::Tab if list => {
            shift(ed, !e.mods.shift);
            true
        }
        Key::Tab if lo != hi && ed.text[lo..hi].contains('\n') => {
            shift(ed, !e.mods.shift);
            true
        }
        Key::Tab => {
            if !e.mods.shift {
                ed.insert("  ")
            }
            true
        }
        _ if lo != hi || e.mods.shift => false,
        Key::Left if lo == edge && edge > a => {
            if a > 0 {
                ed.set_caret(a - 1)
            }
            true
        }
        Key::Backspace if lo == edge && edge > a => {
            if list && ed.text[a..].starts_with([' ', '\t']) {
                shift(ed, false)
            } else {
                ed.set_selection(a, edge);
                ed.insert("")
            }
            true
        }
        Key::Enter if lo >= edge => {
            let Some(mark) = continuation(&ed.text, lo) else {
                return false;
            };
            let line = &ed.text[a..b];
            let bare = if list {
                ed.text[edge..b].trim().is_empty()
            } else {
                line.trim_matches(['>', ' ']).is_empty()
            };
            ed.undo_group(|ed| {
                if bare && list && ed.text[a..].starts_with([' ', '\t']) {
                    // An empty nested item steps out one level, an empty top one ends the list.
                    shift(ed, false)
                } else if bare {
                    ed.set_selection(a, b);
                    ed.insert("")
                } else {
                    ed.insert(&format!("\n{mark}"));
                    renumber(ed)
                }
            });
            true
        }
        _ => false,
    }
}
/// Put a mark such as `**` around the selection, or take it off again.
pub fn wrap(ed: &mut TextEdit, mark: &str) {
    let (mut a, mut b) = ed.range();
    let n = mark.len();
    let t = &ed.text;
    let at = a;
    if a == b {
        // With nothing selected, the word under the cursor.
        let word = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '’');
        a -= t[..a]
            .chars()
            .rev()
            .take_while(word)
            .map(char::len_utf8)
            .sum::<usize>();
        b += t[b..]
            .chars()
            .take_while(word)
            .map(char::len_utf8)
            .sum::<usize>();
        if a < b {
            ed.set_selection(a, b);
            wrap(ed, mark);
            let from = ed.range().0;
            return ed.set_caret(from + at - a);
        }
        ed.insert(&format!("{mark}{mark}"));
        return ed.set_caret(a + n);
    }
    if t[..a].ends_with(mark) && t[b..].starts_with(mark) {
        let inner = t[a..b].to_owned();
        ed.set_selection(a - n, b + n);
        ed.insert(&inner);
        return ed.set_selection(a - n, b - n);
    }
    let inner = format!("{mark}{}{mark}", &t[a..b]);
    ed.insert(&inner);
    ed.set_selection(a + n, b + n)
}
/// The lines the selection touches, or the cursor's own.
fn lines_at(ed: &TextEdit) -> (usize, usize) {
    let (a, b) = ed.range();
    let last = if b > a && ed.text[..b].ends_with('\n') {
        b - 1
    } else {
        b
    };
    (line_at(&ed.text, a).0, line_at(&ed.text, last).1)
}
fn boxed(line: &str) -> bool {
    LIST.captures(line).is_some_and(|m| m.name("box").is_some())
}
/// Make the lines at the cursor into checkboxes, or plain lines again when they all are.
pub fn checkbox(s: &mut State, tx: &mut Tx) {
    let (from, to) = lines_at(&s.edit);
    let text = &s.edit.text[from..to];
    let full = |l: &&str| !l.trim().is_empty();
    let some = text.split('\n').any(|l| full(&l));
    let off = some && text.split('\n').filter(full).all(boxed);
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| {
            if some && !full(&l) {
                return l.to_owned();
            }
            let (ind, rest) = l.split_at(l.len() - l.trim_start().len());
            let marker = LIST.captures(l);
            let Some(m) = marker else {
                // A heading's marks would only show up as text.
                let rest = rest.trim_start_matches('#').trim_start();
                return format!("{ind}- [ ] {rest}");
            };
            let mark = &m["mark"];
            let words = &l[m.get(0).unwrap().end()..];
            let number = mark.len() > 1;
            match (off, m.name("box").is_some()) {
                (true, _) if number => format!("{ind}{mark} {words}"),
                (true, _) => format!("{ind}{words}"),
                (_, true) => l.to_owned(),
                _ => format!("{ind}{mark} [ ] {words}"),
            }
        })
        .collect();
    let new = lines.join("\n");
    if new == text {
        return;
    }
    // The cursor keeps its distance to the end of its line.
    let one = s.edit.range().0 == s.edit.range().1;
    let left = if one { to - s.edit.focus } else { 0 };
    let end = from + new.len();
    s.edit.set_selection(from, to);
    s.edit.insert(&new);
    let at = s
        .edit
        .text
        .floor_char_boundary(end.saturating_sub(left).max(from));
    s.edit.set_caret(at.max(lead(&s.edit.text, at)));
    s.changed(tx)
}
/// Check or uncheck the task at the cursor; any other line becomes one.
pub fn task(s: &mut State, tx: &mut Tx) {
    if s.tick_row(tx) {
        return;
    }
    let (from, to) = lines_at(&s.edit);
    if s.edit.text[from..to].contains('\n') {
        // Several at once: all ticked, unless they already are.
        let done = |l: &str| check(l) == Some(true);
        let text = &s.edit.text[from..to];
        let all = text.split('\n').filter(|l| boxed(l)).all(done);
        let new: Vec<String> = text
            .split('\n')
            .map(|l| match LIST.captures(l).and_then(|m| m.name("state")) {
                Some(state) => {
                    let tick = if all { " " } else { "x" };
                    format!("{}{tick}{}", &l[..state.start()], &l[state.end()..])
                }
                None => l.to_owned(),
            })
            .collect();
        let new = new.join("\n");
        if new != text {
            s.edit.set_selection(from, to);
            s.edit.insert(&new);
            s.edit.set_caret(from + new.len());
            s.changed(tx)
        }
        return;
    }
    let at = s.edit.focus;
    let (a, b) = line_at(&s.edit.text, at);
    let line = &s.edit.text[a..b];
    let before = s.edit.text.len();
    if let Some(m) = LIST.captures(line) {
        if let Some(bx) = m.name("box") {
            toggle(s, a + bx.start(), tx);
            return;
        }
        let edge = a + m.get(0).unwrap().end();
        s.edit.set_caret(edge);
        s.edit.insert("[ ] ")
    } else {
        s.edit.set_caret(a + line.len() - line.trim_start().len());
        s.edit.insert("- [ ] ")
    }
    s.edit.set_caret(at + s.edit.text.len() - before);
    s.changed(tx)
}
/// The link, wiki link or address under the cursor.
pub fn link_at(text: &str, i: usize) -> Option<String> {
    let (a, b) = line_at(text, i);
    INLINE.captures_iter(&text[a..b]).find_map(|c| {
        let m = c.get(0)?;
        if !(a + m.start()..=a + m.end()).contains(&i) {
            return None;
        }
        let t = m.as_str();
        if c.name("wiki").is_some() {
            let inner = t.trim_matches(['!', '[', ']']);
            Some(inner.split(['|', '#']).next()?.to_owned())
        } else if c.name("link").is_some() {
            Some(t[t.find("](")? + 2..t.len() - 1].to_owned())
        } else {
            c.name("url").map(|u| u.as_str().to_owned())
        }
    })
}
pub fn mode_color(mode: vim::Mode, p: Palette) -> Color {
    match mode {
        vim::Mode::Normal => p.accent,
        vim::Mode::Insert | vim::Mode::Replace => p.match_color,
        vim::Mode::Visual | vim::Mode::VisualLine => p.violet(),
        vim::Mode::Command => p.ink,
    }
}
/// The grapheme under the cursor, which Normal mode draws as a block.
pub fn block(text: &str, at: usize) -> Option<std::ops::Range<usize>> {
    use unicode_segmentation::UnicodeSegmentation;
    let g = text.get(at..)?.graphemes(true).next()?;
    (!g.starts_with(['\n', '\r'])).then(|| at..at + g.len())
}
/// Height of the bar at the foot of every page, and of a picture over it until it is changed.
pub const LOW: f32 = 34.;
const PICTURE: f32 = 150.;
/// The bar along the foot of a page. It has no ground, only a hairline that is gone at both ends.
pub fn foot(s: &State, p: Palette, w: f32, h: f32, tall: f32) -> El {
    row()
        .key("status")
        .absolute(0., h - tall)
        .size(w, tall)
        .items_center()
        .child(quiet::quiet(whisper(w, p), s))
}
/// The mode in its own colour, where the note lives and what it is called, then whether it is saved,
/// its length, and how far down it you are.
fn statusline(s: &State, p: Palette, w: f32, h: f32) -> El {
    let src = &s.edit.text;
    let at = s.edit.focus.min(src.len());
    let before = &src[..src.floor_char_boundary(at)];
    let line = before.matches('\n').count() + 1;
    let lines = src.matches('\n').count() + 1;
    let slim = w < 560.;
    let mut bar = foot(s, p, w, h, LOW).pl(12.).pr(16.).gap(8.);
    let pill = || row().key("mode").h(20.).px(9.).radius(6.).center();
    // A page asked to stand alone has none of it.
    if s.hushed() {
        return el().absolute(0., 0.).size(w, 44.).window_drag();
    }
    if s.splitting.is_some() {
        // The keyboard is in the empty pane, not in the note.
    } else if s.reading {
        bar = bar.child(
            pill()
                .role("button")
                .label("Back to editing")
                .help(airy("Back to editing  ⇧⌘R"))
                .fill(p.ink.alpha(0.12))
                .on_press(|s: &mut State| s.act("reading"))
                .child(label("Reading", 11.5, 560., p.ink)),
        )
    } else if s.settings.vim {
        let mode = s.vim.mode();
        let name = mode.name().to_lowercase();
        let name = name[..1].to_uppercase() + &name[1..];
        bar = bar.child(
            pill()
                .min_w(62.)
                .fill(mode_color(mode, p))
                .child(label(name, 11.5, 620., p.bg)),
        );
        let pending = s.vim.pending() + &s.keymaps.pending();
        if !pending.is_empty() {
            bar = bar.child(code(pending, 12.5, p.ink).pl(4.))
        }
    }
    let mut place = row().h_full().items_center().min_w(0.).shrink();
    if let Some(n) = &s.current {
        if !slim {
            let (name, act) = if n.folder.is_empty() {
                (s.vault_name(), "home".to_owned())
            } else {
                let last = n.folder.rsplit('/').next().unwrap_or(&n.folder);
                (last.to_owned(), format!("filter:{}", n.folder))
            };
            place = place
                .child(
                    row()
                        .key("place")
                        .role("button")
                        .label(format!("Show {name}"))
                        .help(format!("Show {name}"))
                        .h(24.)
                        .px(8.)
                        .radius(6.)
                        .items_center()
                        .hover_fill(p.hover)
                        .on_press(move |s: &mut State| s.act(&act))
                        .child(label(name, 12., 440., p.soft).max_w(180.)),
                )
                .child(label("/", 12., 440., p.soft.alpha(0.5)).pr(8.))
        }
        place = place.child(label(&n.title, 12., 500., p.body).min_w(0.).shrink())
    }
    let mut facts = row().key("facts").h_full().gap(18.).items_center();
    if !slim && !s.reading {
        facts = facts.child(
            code(
                s.said(),
                12.,
                if s.dirty.is_some() {
                    p.match_color
                } else {
                    p.soft
                },
            )
            .help(if s.dirty.is_some() {
                "Not saved yet"
            } else {
                "Saved"
            }),
        )
    }
    if s.settings.counts {
        let n = src
            .split_whitespace()
            .filter(|x| x.chars().any(char::is_alphanumeric))
            .count();
        facts = facts.child(code(
            format!("{n} word{}", if n == 1 { "" } else { "s" }),
            12.,
            p.soft,
        ))
    }
    if !s.reading {
        facts = facts.child(
            row()
                .gap(10.)
                .items_center()
                .child(crate::meter::track(
                    line as f32 / lines as f32,
                    p.accent.alpha(0.9),
                    p,
                ))
                .child(code(format!("Line {line}"), 12., p.soft)),
        )
    }
    bar.child(quiet::quiet(place, s))
        .child(space())
        .child(quiet::quiet(facts, s))
}
/// The lines around the cursor up to the nearest empty ones. An empty line still belongs to the
/// paragraph right over it.
pub fn paragraph(text: &str, at: usize) -> Range<usize> {
    let at = text.floor_char_boundary(at.min(text.len()));
    let mut a = line_at(text, at).0;
    while a > 0 {
        let (from, to) = line_at(text, a - 1);
        if text[from..to].trim().is_empty() {
            break;
        }
        a = from
    }
    let (from, mut b) = line_at(text, at);
    let blank = text[from..b].trim().is_empty();
    while b < text.len() && !blank {
        let (from, to) = line_at(text, b + 1);
        if text[from..to].trim().is_empty() {
            break;
        }
        b = to
    }
    a..b
}
/// One page: the open note, or in a split one of the others. Those take no keys, but are set exactly like
/// the open one, so nothing moves when the keyboard comes or goes.
struct Leaf<'a> {
    uid: u32,
    live: bool,
    /// It is read, not written in.
    reading: bool,
    /// The cursor, and the other end of what is selected.
    at: (usize, usize),
    note: &'a Note,
    src: &'a str,
    w: f32,
    h: f32,
    /// Space above the title, and the picture there if there is one.
    top: f32,
    art: Option<El>,
    /// Only the title and the text, for a picture of the note.
    sheet: bool,
}
/// A note as it reads, that wide and as tall as it is, with nothing of the page around it.
pub fn sheet(s: &State, p: Palette, w: f32) -> Option<El> {
    let at = Leaf {
        uid: u32::MAX,
        live: false,
        reading: true,
        at: (0, 0),
        note: s.current.as_ref()?,
        src: &s.edit.text,
        w,
        h: 0.,
        top: 0.,
        art: None,
        sheet: true,
    };
    Some(leaf(s, p, at))
}
/// A few lines as a note would have them.
pub fn excerpt(src: &str, (size, step): (f32, f32), width: f32, p: Palette) -> El {
    let md = styles(src, size, step, p, None);
    let body = rich(src.to_owned(), md.spans)
        .font(font(size, 400.).lh(size * 1.6))
        .color(p.body)
        .conceal(md.hidden)
        .line_fills(md.fills)
        .line_layouts(md.lays)
        .span_families(md.faces)
        .wrap_anywhere()
        .w_full();
    let mut hung = vec![];
    washed(&mut hung, &md.washes, src, (size, width), None, p);
    hang(body, hung)
}
/// Copies what is in a block of code.
fn copy_code(at: usize, words: String, p: Palette) -> El {
    row()
        .key(format!("code-{at}"))
        .role("button")
        .label("Copy code")
        .help(airy("Copy code  ⇧⌘C"))
        .size(26., 26.)
        .radius(6.)
        .center()
        .hover_fill(p.ink.alpha(0.08))
        .press_scale(0.94)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State, tx: &mut Tx| s.copy_words(&words, tx))
        .child(icon(&COPY, 14.).color(p.soft))
}
impl State {
    fn copy_words(&mut self, words: &str, tx: &mut Tx) {
        tx.copy(words);
        let n = words.lines().count();
        let s = if n == 1 { "" } else { "s" };
        self.notify(format!("Copied {n} line{s} of code"), tx)
    }
    /// What is in the block of code the cursor is in, or in the only one there is.
    pub fn code_here(&self) -> Option<&str> {
        let src = &self.edit.text;
        let all = styles(src, 16., 24., self.palette(), None).codes;
        let at = self.edit.focus;
        let here = all
            .iter()
            .find(|(first, words)| {
                at >= first.start && at <= line_at(src, (words.end + 1).min(src.len())).1
            })
            .or(if all.len() == 1 { all.first() } else { None })?;
        Some(&src[here.1.clone()])
    }
    pub fn copy_block(&mut self, tx: &mut Tx) {
        match self.code_here().map(str::to_owned) {
            Some(words) => self.copy_words(&words, tx),
            None => self.notify("Put the cursor in a block of code first", tx),
        }
    }
}
/// How wide the numbers of a note this long are.
fn figures(src: &str, size: f32) -> f32 {
    let digits = (src.matches('\n').count() + 1).ilog10() + 1;
    digits.max(2) as f32 * size * 0.46
}
/// Between the text and what is beside it: room for the mark of a fold.
const MARGIN: f32 = 32.;
/// What stands beside the text: numbers, small and faint, with the cursor's line in the ink of the text, and
/// a mark where something can be folded. Each hangs on the first row of its line, so wrapped lines and
/// pictures keep one.
fn beside(
    out: &mut Vec<Hung>,
    s: &State,
    src: &str,
    (size, width, spare): (f32, f32, f32),
    at: usize,
    (tables, folded): (&[Range<usize>], &[folds::Fold]),
    p: Palette,
) {
    let wide = figures(src, size);
    let can: std::collections::HashMap<_, _> = folds::all(src).into_iter().collect();
    // Lines and tables are both in order, so the next table is all there is to look at.
    let mut ahead = tables.iter().peekable();
    let mut lines = vec![];
    let (mut start, mut here) = (0, 0);
    for (i, line) in src.split('\n').enumerate() {
        let end = start + line.len();
        // A table drawn as one has no lines of its own, and neither has what is folded away.
        let gone = folded.iter().any(|f| start > f.1.start && start <= f.1.end);
        if !gone {
            if (start..=end).contains(&at) {
                here = lines.len()
            }
            while ahead.next_if(|t| t.end <= start).is_some() {}
            let drawn = ahead.peek().is_some_and(|t| t.contains(&start));
            lines.push((i, start, (!drawn).then_some(line)))
        }
        start = end + 1
    }
    for (n, (i, start, line)) in lines.into_iter().enumerate() {
        let Some(line) = line else { continue };
        let on = n == here;
        let head = level(line);
        let k = match head {
            Some(1) if i == 0 => TITLE,
            Some(n) => heading_scale(n),
            None => 1.,
        };
        let tall = size * 1.6 * k;
        let mut e = el();
        let mut any = false;
        if s.settings.lines {
            any = true;
            let ink = if on { p.body } else { p.soft.alpha(0.45) };
            let number = if s.settings.relative && !on {
                n.abs_diff(here)
            } else {
                i + 1
            };
            e = e.child(
                row()
                    .absolute(-MARGIN - wide, -tall)
                    .size(wide, tall)
                    .justify_end()
                    .items_center()
                    .inert()
                    .child(code(number.to_string(), size * 0.7, ink)),
            )
        }
        if let Some(under) = can.get(&start) {
            let closed = folded.iter().any(|f| f.0 == start);
            // Items keep theirs to themselves until the cursor is there.
            if closed || on || head.is_some() {
                any = true;
                let ink = match (closed, on) {
                    (true, _) => p.accent,
                    (_, true) => p.soft,
                    _ => p.soft.alpha(0.4),
                };
                e = e.child(
                    folds::mark(start, closed, ink, p).absolute(-MARGIN + 3., -tall * 0.5 - 9.),
                )
            }
            // How much is under it stands at the end of a heading's band. Words that reach that far, as an
            // item's often do, have it outside the column, if there is an outside.
            let words = line.chars().count() as f32 * size * k * 0.56;
            let inside = head.is_some() && words < width - 100.;
            if closed && (inside || spare > 100.) {
                let x = if inside {
                    width - 90.
                } else {
                    width + BAND + 6.
                };
                let n = src[under.clone()].matches('\n').count();
                e = e.child(
                    row()
                        .absolute(x, -tall)
                        .size(90., tall)
                        .items_center()
                        .children(inside.then(space))
                        .child(folds::count(start, n, p)),
                )
            }
        }
        if any {
            out.push(Hung::under(start, 0.01, e))
        }
    }
}
/// The air a picture has over it and under it.
const OVER: f32 = 8.;
const UNDER: f32 = 26.;
/// The line above a note that says which file it is, and how high that is with the air under it.
const NAME: f32 = 58.;
/// The name of the file. It isn't part of the text, and is set apart from it: small, beside a page's sign,
/// over a hairline, with the banner's button at its other end.
fn name_line(s: &State, note: &Note, (live, reading): (bool, bool), p: Palette) -> El {
    const TALL: f32 = 26.;
    let face = font(13., 440.).lh(TALL);
    let name = if live && !reading {
        // Edited where it stands.
        text_input(&s.title, face)
            .key("title")
            .label("Name of the file")
            .single_line()
            .placeholder("Untitled", p.soft.alpha(0.6))
            .caret(p.accent, p.accent.alpha(0.24))
            .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
            .caret_blink(s.settings.blink)
            .on_edit(|s: &mut State| &mut s.title)
            .on_input_change(|s: &mut State, _| s.titling = true)
            .on_input_key(workspace::title_key)
            .on_focus_lost(|s: &mut State, _| {
                if let Err(e) = s.commit_title() {
                    s.error = e.to_string()
                }
            })
            .h(TALL)
    } else {
        text(note.title.clone()).key("title").font(face).truncate()
    };
    let mut line = row()
        .w_full()
        .h(TALL)
        .gap(8.)
        .items_center()
        .child(icon(&PAGE, 13.).color(p.soft.alpha(0.8)))
        .child(name.color(p.soft).grow(1.).min_w(0.));
    // Panes have no room for a banner, so theirs has nothing to change.
    if live && !reading && !s.panes.split() {
        let some = s.note_banner().is_some();
        line = line.child(
            row()
                .key("name-banner")
                .role("button")
                .label(if some { "Change banner" } else { "Add banner" })
                .help(airy("Banner on this note  ⇧⌘B"))
                .h(24.)
                .px(8.)
                .gap(6.)
                .radius(6.)
                .items_center()
                .hover_fill(p.hover)
                .press_scale(0.97)
                .motion(tok::motion::SNAPPY)
                .on_press(|s: &mut State| s.act("banner-menu"))
                .child(icon(&PHOTO, 13.).color(p.soft))
                .child(label(
                    if some { "Banner" } else { "Add banner" },
                    12.,
                    440.,
                    p.soft,
                )),
        )
    }
    col()
        .w_full()
        .h(NAME)
        .child(line)
        .child(el().w_full().h(1.).mt(7.).fill(p.line))
}
fn leaf(s: &State, p: Palette, at: Leaf) -> El {
    let Leaf {
        uid,
        live,
        reading,
        at: (focus, anchor),
        note,
        src,
        w,
        h,
        top,
        art,
        sheet,
    } = at;
    let size = s.settings.size;
    // Equal margins left and right, the column never wider than the window allows.
    // What stands beside the text has room of its own, so none of it comes near an edge.
    let numbered = s.settings.lines && !reading;
    let near = MARGIN + 16. + if numbered { figures(src, size) } else { 0. };
    let narrow = w < s.settings.width + near * 2.;
    let far = if narrow { MARGIN + 4. } else { near };
    let width = if sheet {
        w
    } else {
        s.settings.width.min(w - near - far).max(80.)
    };
    // What is left on the right of the text.
    let spare = if narrow { far } else { (w - width) * 0.5 };
    if live {
        s.column.set(width)
    }
    let style = font(size, 400.).lh(size * 1.6);
    let mode = s.settings.vim.then(|| s.vim.mode());
    let insert = mode.is_none_or(vim::Mode::typing);
    // Block syntax shows on the cursor's line, inline syntax only where the cursor is.
    let active = (!reading).then_some(focus);
    // In a picture of the note, a top heading that is its name stands for both.
    let own = sheet && src.starts_with("# ") && workspace::heads(note, src);
    let folded = s.hidden(&note.id, src);
    let gone = |i: usize| folded.iter().any(|f| i > f.1.start && i <= f.1.end);
    let mut md = styles(src, size, s.settings.indent, p, active);
    let tone = mode.map_or(p.accent, |m| mode_color(m, p));
    // Every match of the last search, until it is cleared.
    if live
        && s.vim.lit
        && s.settings.vim
        && let Some(re) = vim::pattern(&s.vim.search)
    {
        for m in re.find_iter(src).filter(|m| !m.is_empty()).take(500) {
            md.spans
                .push(Span::new(m.start(), m.end()).bg(p.match_color.alpha(0.3), 1.))
        }
    }
    // On a page by itself, the paragraph being written keeps its ink and the others step back.
    if live && !reading && s.hushed() && s.settings.soften {
        let r = paragraph(src, s.edit.focus);
        let far = p.body.alpha(0.42);
        for (a, b) in [(0, r.start), (r.end, src.len())] {
            if a < b {
                md.spans.push(Span::new(a, b).color(far))
            }
        }
    }
    // What is folded away takes everything drawn over it along.
    if !folded.is_empty() {
        md.fills.retain(|f| !gone(f.start as usize));
        md.washes.retain(|w| !gone(w.from));
        md.embeds.retain(|r| !gone(r.start));
        md.codes.retain(|c| !gone(c.0.start));
        md.blocks.retain(|b| !gone(b.from));
        md.tables.retain(|r| !gone(r.start));
        md.bars.retain(|b| !gone(b.from));
        md.strikes.retain(|x| !gone(x.0))
    }
    if sheet && s.cuts.contains("pictures") {
        md.hidden.append(&mut md.embeds)
    }
    // Pictures stand in for their text. One that can't be found stays as text.
    let mut pictures = vec![];
    let held = live
        .then(|| s.picture_at(s.edit.focus))
        .flatten()
        .map(|r| r.start);
    for range in std::mem::take(&mut md.embeds) {
        let Some(e) = crate::pictures::embeds(&src[range.clone()]).next() else {
            continue;
        };
        let Some(look) = s.look(&note.folder, &e.file) else {
            continue;
        };
        let raw = live && !reading && s.raw == Some(range.start);
        let on = !reading && !raw && held == Some(range.start);
        if !raw {
            md.hidden.push(range.clone())
        }
        pictures.push((range, e, look, on))
    }
    // Normal mode: a solid block over the character under the cursor, like Neovim.
    let normal = matches!(mode, Some(vim::Mode::Normal | vim::Mode::Command));
    let spots: Vec<_> = pictures.iter().map(|x| x.0.clone()).collect();
    let runs = rows::runs(src, &spots);
    // Pictures of a row stand together, so the space between them goes.
    for run in runs.iter().filter(|r| r.len() > 1) {
        let whole = !pictures[run.clone()]
            .iter()
            .any(|x| live && !reading && s.raw == Some(x.0.start));
        for pair in spots[run.clone()].windows(2).filter(|_| whole) {
            md.hidden.push(pair[0].end..pair[1].start)
        }
    }
    let on_picture = pictures.iter().any(|x| x.3);
    let on_bar = if live && normal {
        s.bar_at(s.edit.focus).map(|r| r.start)
    } else {
        None
    };
    let on_picture = on_picture || on_bar.is_some();
    let on_char = (live && normal && !on_picture && !s.dark)
        .then(|| block(src, s.edit.focus))
        .flatten();
    if let Some(r) = on_char.clone() {
        md.spans.push(
            Span::new(r.start, r.end)
                .bg(tone.alpha(0.85), 0.5)
                .color(p.bg),
        )
    }
    let caret = if !insert {
        // Hidden behind the block, or a narrow block on an empty line.
        rune::CaretStyle::new()
            .width(if on_char.is_some() || on_picture || s.dark {
                0.5
            } else {
                size * 0.48
            })
            .radius(1.)
    } else {
        rune::CaretStyle::new().width(2.).radius(0.5)
    };
    let caret_color = if on_char.is_some() || (on_picture || s.dark) && normal {
        tone.alpha(0.)
    } else {
        tone.alpha(0.85)
    };
    // The title of a picture can be left out of it.
    if own && s.cuts.contains("name") {
        let end = src.find('\n').map_or(src.len(), |x| x + 1);
        md.hidden.push(0..end);
        md.fills.retain(|f| f.start > 0);
        md.washes.retain(|w| w.from > 0)
    }
    md.hidden.extend(folded.iter().map(|f| f.1.clone()));
    // A code block being read begins with a line of its own: its language, and a way to copy it.
    if reading {
        for (first, _) in &md.codes {
            md.hidden.push(first.clone())
        }
    }
    let codes = std::mem::take(&mut md.codes);
    // A table is drawn as one. With the setting off, it isn't while the cursor or the selection is in it.
    let (mut tables, mut drawn) = (vec![], vec![]);
    for r in std::mem::take(&mut md.tables) {
        let (lo, hi) = (focus.min(anchor), focus.max(anchor));
        let within = !reading && lo <= r.end && hi >= r.start;
        if within && !s.settings.tables {
            continue;
        }
        let how = crate::tables::How {
            live,
            reading,
            picked: (within && lo < hi).then_some(lo..hi),
        };
        let Some((table, high)) = crate::tables::draw(s, src, r.clone(), (size, width), how, p)
        else {
            continue;
        };
        // While editing, it hangs under the line before it.
        let from = if reading {
            r.start
        } else {
            r.start.saturating_sub(1)
        };
        md.hidden.push(from..r.end);
        drawn.push(r);
        tables.push((from, table, high))
    }
    let mut hung = vec![];
    let mut body = if reading {
        rich(src.to_owned(), vec![]).font(style).selectable(live)
    } else if !live {
        // The same field without the keyboard: any other kind of text has lines of other heights.
        s.panes
            .idle(uid, src, |edit| text_input(edit, style))
            .key("idle")
            .inert()
    } else {
        text_input(&s.edit, style)
            .key("editor")
            .label("Note")
            .autofocus()
            .caret(caret_color, tone.alpha(0.24))
            .caret_style(caret)
            .caret_blink(s.settings.blink)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.edit)
            .on_input_change(|s: &mut State, tx| {
                s.changed(tx);
                s.settle_cell(tx);
            })
            .on_input_key(workspace::editor_key)
            .on_input_press(|s: &mut State, hit, tx| {
                let y = hit.pointer().window_y;
                hit.offset()
                    .is_some_and(|i| s.beside_table(i, y, tx) || toggle(s, i, tx))
            })
            .on_input_paste(|s: &mut State, c, tx| {
                if let Some(img) = c.image() {
                    s.attach(img.png(), "png", tx);
                    true
                } else if !c.files().is_empty() {
                    s.files(c.files(), tx);
                    true
                } else {
                    false
                }
            })
            .on_drop_files(State::files)
    };
    // A note being read ends with the theme's sign, the way a story in a magazine does.
    let ended = reading && !sheet;
    body = body
        .color(p.body)
        .wrap_anywhere()
        .hanging_indent_leading_whitespace(0)
        .w(width)
        // The text reaches the foot of the page, so a click anywhere under it lands in it.
        .min_h(if ended { 0. } else { (h - top - NAME).max(0.) })
        .pb(if ended { size * 3. } else { h * 0.4 });
    if live && !reading {
        // `zz` and its kin scroll to this.
        let at = focus.min(src.len());
        body = body.text_highlight(
            rune::TextHighlight::caret(src.floor_char_boundary(at), p.bg.alpha(0.)).key("cursor"),
        );
    }
    washed(&mut hung, &md.washes, src, (size, width), active, p);
    for b in &md.blocks {
        let tall = size * 1.6;
        let dress = blocks::dress(b, (size, tall, width), live && !reading, p);
        hung.push(if reading {
            let at = el().absolute(-blocks::INSET, 1. - tall * REST).child(dress);
            Hung::point(b.words, el().child(at))
        } else {
            let at = el().absolute(0., -tall).child(dress);
            Hung::under(b.from, 0.01, el().child(at))
        })
    }
    for b in &md.bars {
        const GAP: f32 = 24.;
        let tall = size * 1.6 * b.scale;
        let room = width - b.x;
        let label = src[b.words..b.at.start].trim_end();
        let own = if label.is_empty() {
            0.
        } else {
            let (words, mut spans, _) = cell(label, p);
            let all = Span::new(0, words.len());
            spans.insert(0, all.weight(b.weight).size(size * b.scale));
            let how = rune::text::RichLayoutOptions::new();
            rune::text::measure_with(&words, &spans, style, None, how).0
        };
        // Bars with words before them line up with each other on the right.
        let wide = if label.is_empty() {
            room
        } else {
            (width * 0.46).clamp(bars::LEAST, 320.)
        };
        let beside = own == 0. || own + GAP + wide <= room;
        let look = (live, on_bar == Some(b.at.start));
        let wide = if beside { wide } else { room };
        let high = if beside { tall } else { size * 1.6 };
        let bar = bars::draw(s, (b.at.start, b.bar), (wide, high), size, look, p);
        hung.push(match (reading, beside) {
            (true, true) if own > 0. => {
                let at = el()
                    .absolute(width - wide - b.x, 1. - tall * REST)
                    .child(bar);
                Hung::point(b.words, el().child(at))
            }
            (true, _) => {
                let slot = rune::InlineBox::new(room, high).align(rune::InlineAlign::TextTop);
                Hung::among(b.at.start, slot, bar)
            }
            (false, true) => {
                let at = el().absolute(width - wide, -tall).child(bar);
                Hung::under(b.from, 0.01, el().child(at))
            }
            (false, false) => Hung::under(b.at.end, high, row().pl(b.x).child(bar)),
        })
    }
    if !reading {
        beside(
            &mut hung,
            s,
            src,
            (size, width, spare),
            focus,
            (&drawn, &folded),
            p,
        )
    }
    for (first, words) in codes {
        let copy = live.then(|| copy_code(first.start, src[words].to_owned(), p));
        if reading {
            let name = src[first.clone()].trim().trim_start_matches(['`', '~']);
            let line = row()
                .w_full()
                .h_full()
                .items_center()
                .child(code(name, size * 0.8, p.soft).grow(1.).min_w(0.))
                .children(copy);
            let slot = rune::InlineBox::new(width, size * 1.5).align(rune::InlineAlign::TextTop);
            hung.push(Hung::among(first.start, slot, line))
        } else {
            // It hangs on the block's first line, over which it is drawn.
            let line = size * 1.6;
            let copy = copy.map(|c| c.absolute(width - 26., 0.25 - line * 0.5 - 13.));
            hung.push(Hung::under(
                first.end,
                0.5,
                el().size(width, 0.5).children(copy),
            ))
        }
    }
    for (at, table, high) in tables {
        let table = row().w_full().child(table);
        hung.push(if reading {
            let slot = rune::InlineBox::new(width, high).align(rune::InlineAlign::TextTop);
            Hung::among(at, slot, table)
        } else {
            Hung::under(at, high, table)
        })
    }
    let mut pictures: Vec<_> = pictures.into_iter().map(Some).collect();
    for run in runs {
        let set: Vec<_> = pictures[run].iter_mut().filter_map(Option::take).collect();
        // Until it is read, a picture holds a quiet space of the usual shape.
        let shapes: Vec<_> = set
            .iter()
            .map(|(range, e, look, _)| {
                let shape = match look {
                    Look::Ready(px) => crate::pictures::shape(px, e.crop, e.pose),
                    Look::Wait => (width, width * 0.5),
                };
                let wide = if live {
                    s.width_of(range.start, e.wide)
                } else {
                    e.wide
                };
                (shape, wide)
            })
            .collect();
        let sizes = rows::sizes(&shapes, width);
        let (head, foot) = (set[0].0.start, set[set.len() - 1].0.end);
        let side = set[0].1.pose.side;
        let alone = set.len() == 1;
        // Only a picture with nothing else on its line can stand on a side of it.
        let (a, b) = line_at(src, head);
        let bare = src[a..head].trim().is_empty() && src[foot..b].trim().is_empty();
        let mut line = row().items_start();
        let (mut tall, mut wide) = (0f32, 0f32);
        for (i, ((range, e, look, on), (x, y))) in set.into_iter().zip(sizes).enumerate() {
            let (start, end) = (range.start, range.end);
            if i > 0 && live {
                let before = spots
                    .iter()
                    .rfind(|r| r.start < start)
                    .map_or(0, |r| r.start);
                line = line.child(rows::gap(before, start, y.min(tall.max(1.)), p));
                wide += rows::GAP
            } else if i > 0 {
                line = line.child(el().size(rows::GAP, 1.));
                wide += rows::GAP
            }
            let mut pic = match &look {
                Look::Ready(px) => {
                    let pic = crate::pictures::show(px, e.crop, s.pose_of(&e), (x, y));
                    if s.edge_of(&e) {
                        crate::pictures::ringed(pic, (x, y), p.ink.alpha(0.42))
                    } else {
                        pic
                    }
                }
                Look::Wait => el().size(x, y).radius(6.).fill(p.ink.alpha(0.05)),
            }
            .key(if live {
                format!("picture-{start}")
            } else {
                format!("picture-{uid}-{start}")
            })
            .label(e.alt);
            if live {
                // A press makes it as large as the window. A drag takes it somewhere else.
                pic = pic
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.end_caption(true, tx);
                        s.enlarge(start)
                    })
                    .cursor(rune::Cursor::ZoomIn);
                if !reading {
                    pic = pic.on_drag(move |s: &mut State, d: &mut rune::Drag, tx| {
                        s.haul_picture(start, (x, y), d, tx)
                    });
                    if s.haul.as_ref().is_some_and(|h| h.at == start) {
                        pic = pic.opacity(0.4)
                    }
                }
            }
            // One that is large is cropped there.
            let cut = s
                .cropping
                .filter(|c| live && c.at == start && s.viewing.is_none());
            let cropped = cut.is_some();
            let cut = cut.map(|mut c| {
                // A pane can be narrower than the window was thought to be.
                let k = (width / c.size.0).min(1.);
                c.size = (c.size.0 * k, c.size.1 * k);
                c
            });
            let ready = matches!(look, Look::Ready(_));
            let (pic, high, broad) = match (&look, cut) {
                (Look::Ready(px), Some(c)) => {
                    let high = c.size.1 + crate::pictures::CROP_FOOT;
                    (crate::pictures::cropper_here(c, px, p), high, c.size.0)
                }
                _ if ready && live => {
                    let side = alone.then_some(if bare { side } else { Side::Left });
                    let look = (on, tone, p);
                    let (pic, high) =
                        crate::pictures::framed(s, start, (x, y), width, pic, side, look);
                    (pic, high, x)
                }
                _ if on => (pic.border(1.5, tone), y, x),
                _ => (pic, y, x),
            };
            debug_assert!(end <= foot);
            // The caption of a picture that has its line to itself can be wider than it is.
            let free = if alone && bare {
                (width - broad).max(0.)
            } else {
                0.
            };
            let room = match side {
                Side::Left => (0., free),
                Side::Center => (free * 0.5, free * 0.5),
                Side::Right => (free, 0.),
            };
            let (pic, high) = if cropped {
                (pic, high)
            } else {
                let look = (size, live && !reading, p);
                let cap = e.cap.as_deref();
                crate::pictures::captioned(s, start, (pic, broad, high), cap, room, look)
            };
            tall = tall.max(high);
            wide += broad;
            line = line.child(pic)
        }
        if bare {
            line = line.w_full();
            line = match side {
                Side::Left => line,
                Side::Center => line.justify_center(),
                Side::Right => line.justify_end(),
            }
        }
        if live {
            line = line.key(format!("line-of-{head}"))
        }
        // Air over and under it. In a field the line it was written on is over it already.
        let (over, under) = if reading {
            (OVER + 8., UNDER)
        } else {
            (OVER, UNDER)
        };
        tall += over + under;
        let line = col().w_full().pt(over).child(line);
        if reading {
            // A real element, not `inline_image`: those are dropped after a second and a half of slow
            // scrolling, since the framework keeps the text's drawing without keeping its pictures.
            let slot = rune::InlineBox::new(if bare { width } else { wide }, tall)
                .align(rune::InlineAlign::TextTop);
            hung.push(Hung::among(head, slot, line));
            continue;
        }
        // A field can't hold pictures in its text, so they sit under their own, now empty, line.
        hung.push(Hung::under(foot, tall, line))
    }
    // The marks that are hidden come last, since everything after them has to be told where it went.
    let dressed = |body: El| {
        body.line_fills(md.fills)
            .strikes(md.strikes)
            .span_families(md.faces)
            .line_layouts(md.lays)
            .decorations(md.spans)
            .conceal(md.hidden)
    };
    body = if reading {
        hang(dressed(body), hung)
    } else {
        dressed(hang(body, hung))
    };
    // In a narrow page there is no middle to speak of: the room goes to the side that needs it.
    let mut page = if narrow && !sheet {
        col().w_full().pl(near).items_start()
    } else {
        col().w_full().items_center()
    };
    if let Some(art) = art {
        page = page.child(art);
    }
    let mut column = col().w(width).pt(top);
    let away = top + NAME + size * TITLE * 1.3 - 44. / s.settings.zoom;
    if sheet {
        if !own && !s.cuts.contains("name") {
            let small = src.starts_with("# ");
            let face = if small {
                font((size * 0.84).round(), 440.)
            } else {
                font(size * TITLE, 640.)
            };
            let big = face.size;
            column = column.child(
                text(note.title.clone())
                    .font(face.lh(big * 1.6))
                    .wrap_anywhere()
                    .color(if small { p.soft } else { p.ink })
                    .w_full()
                    .mb(size * if small { 0.8 } else { 0.65 }),
            )
        }
    } else {
        column = column.child(name_line(s, note, (live, reading), p))
    }
    column = column.child(body);
    if ended {
        column = column.child(
            row()
                .key("end")
                .w_full()
                .justify_center()
                .pb(h * 0.3)
                .child(worlds::emblem(s.theme(), 18., p.soft.alpha(0.55))),
        )
    }
    if sheet {
        return column;
    }
    // The page never ends above the foot of the window. When lines at its end are deleted, what is over
    // them stays where it is until the page is scrolled.
    let folds = folded.len();
    if live && !reading {
        let foot = s.foot.borrow();
        if foot.0 == note.id && foot.1 == folds {
            page = page.min_h(foot.2)
        }
    }
    let id = note.id.clone();
    let view = col()
        .key("page")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(move |s: &mut State, at: rune::ScrollPos, tx| {
            // Once the heading has gone up under the bar, the bar shows it.
            let gone = live && at.offset[1] > away;
            if live {
                let seen = at.offset[1].min(at.max[1]) + at.viewport[1];
                *s.foot.borrow_mut() = (id.clone(), folds, seen)
            }
            if live && s.passed != gone {
                s.passed = gone
            } else {
                tx.live_only()
            }
        });
    let out = panes::arrive(s, uid, w, h, view.child(page.child(column)));
    if live {
        return out;
    }
    out.opacity(0.5)
        .role("button")
        .label(format!("Go to {}", note.title))
        .on_press(move |s: &mut State| s.act(&format!("pane-to:{uid}")))
}
pub fn view(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let mut root = el().w_full().h_full();
    let Some(note) = &s.current else { return root };
    let tall = h - LOW - bar;
    s.panes.room.set((w, tall));
    let split = s.panes.split();
    let behind = worlds::over_note(s, w, bar, split, p);
    let pictured = behind.is_some();
    if let Some(art) = behind {
        root = root.child(quiet::quiet(art, s))
    }
    if split {
        for (pane, live, [x, y, wide, high]) in s.panes.rects(w, tall) {
            let rule = |side: &str, w: f32, h: f32| {
                el().key(format!("{side}-{}", pane.uid))
                    .absolute(x, bar + y)
                    .size(w, h)
                    .fill(p.line)
                    .frame_motion(panes::glide())
                    .transition(Transition::opacity())
            };
            if live && s.splitting.is_some() {
                let page = crate::finder::chooser(s, p, wide, high);
                root = root.child(panes::arrive(s, pane.uid, wide, high, page).absolute(x, bar + y))
            }
            if let Some((note, src)) = s.pane_text(&pane.note) {
                let caret = src.floor_char_boundary(pane.caret.min(src.len()));
                let at = Leaf {
                    uid: pane.uid,
                    live,
                    reading: s.pane_reads(&pane.note),
                    at: if live {
                        (s.edit.focus, s.edit.anchor)
                    } else {
                        (caret, caret)
                    },
                    note,
                    src,
                    w: wide,
                    h: high,
                    top: 24.,
                    art: None,
                    sheet: false,
                };
                root = root.child(leaf(s, p, at).absolute(x, bar + y))
            }
            if x > 0. {
                root = root.child(rule("left", 1., high))
            }
            if y > 0. {
                root = root.child(rule("over", wide, 1.))
            }
        }
        root = root.children(panes::seams(s, w, tall, bar, p))
    } else {
        let key = s.note_key(&note.id);
        let high = s.banner_height(&key);
        let art = crate::library::banner(s, w, high, p, true);
        if let Some(mark) = worlds::watermark(s, w, h - LOW, p) {
            root = root.child(quiet::quiet(mark, s))
        }
        let at = Leaf {
            uid: s.panes.last,
            live: true,
            reading: s.reading,
            at: (s.edit.focus, s.edit.anchor),
            note,
            src: &s.edit.text,
            w,
            h: tall,
            top: if s.banner_shown() {
                high + if s.settings.edge == "straight" {
                    36.
                } else {
                    12.
                }
            } else if pictured {
                60.
            } else {
                44.
            },
            art,
            sheet: false,
        };
        root = root.child(leaf(s, p, at).absolute(0., bar))
    }
    root = root
        .child(quiet::quiet(toolbar(s, p, w, bar), s))
        .children(
            s.hushed()
                .then(|| {
                    heading(
                        s,
                        p,
                        (w, bar, Rail::new(bar, p).k),
                        s.ends.get().0.max(s.ends.get().1),
                    )
                })
                .flatten(),
        )
        .child(statusline(s, p, w, h));
    match panes::carried(s, p, w, tall, bar) {
        Some(tab) => root.child(tab),
        None => root,
    }
}
impl State {
    /// How tall the picture over home or a note is, by its settings key.
    pub fn banner_height(&self, key: &str) -> f32 {
        let set = self.frame(key).height;
        if set > 0. { set } else { PICTURE }
    }
    pub fn vault_name(&self) -> String {
        self.settings
            .root
            .file_name()
            .map_or("Vault".into(), |x| x.to_string_lossy().into_owned())
    }
}

/// Where the cursor starts in a note: its first line of text under the title.
pub fn first_line(text: &str) -> usize {
    if !text.starts_with("# ") {
        return lead(text, 0);
    }
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if at > 0 && !line.trim().is_empty() {
            return lead(text, at);
        }
        at += line.len()
    }
    text.lines().next().map_or(0, str::len)
}
