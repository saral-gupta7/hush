use super::*;
use regex::Regex;
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
};
static IMAGES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[([^\]\n]*)\]\(([^)\n]+)\)").unwrap());
/// Inline Markdown, longest forms first: code, bold-italic, bold, italic, strike, highlight,
/// wiki links, links, bare URLs, tags, footnotes and HTML comments.
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        (?P<code>`{1,3}[^`\n]+?`{1,3})
      | (?P<bi>\*\*\*[^*\n]+\*\*\*)
      | (?P<b>\*\*[^*\n]+\*\*|__[^_\n]+__)
      | (?P<i>\*[^*\s][^*\n]*\*|\b_[^_\s][^_\n]*_\b)
      | (?P<s>~~[^~\n]+~~)
      | (?P<h>==[^=\n]+==)
      | (?P<wiki>!?\[\[[^\]\n]+\]\])
      | (?P<img>!\[[^\]\n]*\]\([^)\n]+\))
      | (?P<link>\[[^\]\n]*\]\([^)\n]*\))
      | (?P<url>https?://[^\s)>\]]+)
      | (?P<tag>(?:^|\s)\#[\p{L}\p{N}_/-]*\p{L}[\p{L}\p{N}_/-]*)
      | (?P<foot>\[\^[^\]\n]+\])
      | (?P<html><!--.*?-->)",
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

fn image_data(path: &Path) -> std::io::Result<Vec<u8>> {
    let meta = path.metadata()?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return Err(std::io::Error::other("Select an image up to 32 MB"));
    }
    fs::read(path)
}
impl State {
    pub fn load_images(&mut self) {
        self.images.clear();
        if self.demo || !self.edit.text.contains("![") {
            return;
        }
        let Some(note) = &self.current else { return };
        let Ok(root) = self.settings.root.canonicalize() else {
            return;
        };
        let dir = root.join(&note.id);
        for cap in IMAGES.captures_iter(&self.edit.text).take(10) {
            let name = &cap[2];
            let Ok(path) = dir.parent().unwrap().join(name).canonicalize() else {
                continue;
            };
            if !path.starts_with(&root) {
                continue;
            }
            if let Ok(bytes) = image_data(&path)
                && let Ok((w, h, data)) =
                    rune::raster_rgba_contain(&bytes, 1100, 700, ImageLimits::new())
            {
                self.images
                    .push((name.into(), Pixels::from_rgba(w, h, data)))
            }
        }
    }
    fn attach(&mut self, data: &[u8], ext: &str, tx: &mut Tx) {
        if self.demo {
            return;
        }
        let Some(n) = &self.current else { return };
        match vault::attach(&self.settings.root, &n.id, data, ext) {
            Ok(md) => {
                self.edit.insert(&md);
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
    strikes: Vec<(usize, usize, Option<Color>)>,
    /// Ranges set in another family: the marker fonts that draw bullets, boxes and rules.
    faces: Vec<Face>,
    /// The `# ` of an opening title, hidden, with an indent that centres the rest.
    title: Option<Range<usize>>,
}
/// Obsidian callout colours, softened toward the theme.
fn callout_color(kind: &str, p: Palette) -> Color {
    let base = match kind {
        "note" | "info" | "todo" => "#7aa2f7",
        "tip" | "hint" | "important" => "#4fc4b6",
        "success" | "check" | "done" => "#86c27a",
        "question" | "help" | "faq" => "#e2bd5f",
        "warning" | "caution" | "attention" => "#e9995a",
        "failure" | "fail" | "missing" | "danger" | "error" | "bug" => "#e5707a",
        "example" => "#b49af0",
        "abstract" | "summary" | "tldr" => "#5cbfd6",
        "quote" | "cite" => return p.soft,
        _ => return p.accent,
    };
    let c = hex(base).unwrap();
    if p.light {
        c.mix(p.ink, 0.38)
    } else {
        c.mix(p.body, 0.12)
    }
}
#[cfg(test)]
pub fn styles_for_test(
    src: &str,
    size: f32,
    p: Palette,
    active: Option<usize>,
) -> (Vec<Range<usize>>, Vec<Face>) {
    let s = styles(src, size, p, active, 1.);
    (s.hidden, s.faces)
}
fn heading_scale(level: usize) -> f32 {
    [1.55, 1.32, 1.16, 1.06, 1., 1.][level.clamp(1, 6) - 1]
}
/// The title's size beside the text, before it shrinks to fit one line.
const TITLE: f32 = 1.65;
fn styles(source: &str, size: f32, p: Palette, active: Option<usize>, fit: f32) -> Styles {
    let mut out = Styles::default();
    let code_bg = p.ink.alpha(if p.light { 0.045 } else { 0.055 });
    let mut start = 0;
    let mut fence: Option<(usize, usize, &str)> = None;
    let mut callout: Option<Color> = None;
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
    }
    for raw in source[start..].split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let a = start;
        let b = a + line.len();
        start += raw.len();
        let show = active.is_some_and(|i| (a..=b).contains(&i));
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        // Fenced code: a tinted block, mono text, light token colours.
        if let Some((open, opened, tick)) = fence {
            if trimmed.starts_with(tick) {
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
        // Block quotes and callouts.
        let mut body = a + indent;
        if trimmed.starts_with('>') {
            let mut rest = trimmed;
            while let Some(r) = rest.strip_prefix('>') {
                rest = r.strip_prefix(' ').unwrap_or(r);
            }
            body = b - rest.len();
            if !show {
                out.hidden.push(a..body)
            } else {
                out.spans.push(Span::new(a, body).color(p.soft.alpha(0.6)))
            }
            if rest.starts_with("[!")
                && let Some(close) = rest.find(']')
            {
                let kind = rest[2..close].to_lowercase();
                let c = callout_color(&kind, p);
                callout = Some(c);
                let label = body + 2..body + close;
                let mut after = body + close + 1;
                if source[after..b].starts_with(['-', '+']) {
                    after += 1
                }
                if source[after..b].starts_with(' ') {
                    after += 1
                }
                if show {
                    out.spans
                        .push(Span::new(body, body + 2).color(p.soft.alpha(0.6)));
                    out.spans
                        .push(Span::new(label.end, after).color(p.soft.alpha(0.6)));
                } else {
                    out.hidden.push(body..body + 2);
                    out.hidden.push(label.end..after);
                }
                // A titled callout shows its title; an untitled one shows its kind.
                if after < b && !source[after..b].trim().is_empty() {
                    if show {
                        out.spans
                            .push(Span::new(label.start, label.end).color(c.alpha(0.7)))
                    } else {
                        out.hidden.push(label.clone())
                    }
                    out.spans.push(Span::new(after, b).weight(650.).color(c))
                } else {
                    out.spans
                        .push(Span::new(label.start, label.end).weight(700.).color(c))
                }
                out.fills.push(
                    rune::LineFill::new(a, b)
                        .bg(c.alpha(if p.light { 0.08 } else { 0.1 }))
                        .left_bar(3., c)
                        .radius(0.)
                        .outset_x(12.),
                );
                continue;
            }
            match callout {
                Some(c) => out.fills.push(
                    rune::LineFill::new(a, b)
                        .bg(c.alpha(if p.light { 0.08 } else { 0.1 }))
                        .left_bar(3., c)
                        .radius(0.)
                        .outset_x(12.),
                ),
                None => {
                    out.fills.push(
                        rune::LineFill::new(a, b)
                            .left_bar(3., p.soft.alpha(0.45))
                            .outset_x(12.),
                    );
                    out.spans.push(Span::new(body, b).color(p.soft))
                }
            }
        } else {
            callout = None
        }
        let text = &source[body..b];
        // Headings.
        let level = text.bytes().take_while(|v| *v == b'#').count();
        if (1..=6).contains(&level) && text[level..].starts_with(' ') {
            let content = body + level + 1;
            if level == 1 && a == 0 && body == 0 {
                out.title = Some(content..b);
                out.hidden.push(0..content);
                if content < b {
                    out.spans.push(
                        Span::new(content, b)
                            .weight(700.)
                            .size(size * TITLE * fit)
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
                        .weight([700., 660., 640., 620., 620., 600.][level - 1])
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
        } else if text.starts_with('|') {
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
        } else if let Some(m) = LIST.captures(text) {
            let mark = m.name("mark").unwrap();
            let bullet = !mark.as_str().as_bytes()[0].is_ascii_digit();
            let at = body + mark.start()..body + mark.end();
            if let Some(bx) = m.name("box") {
                let state = m.name("state").map_or(" ", |s| s.as_str());
                let (i, j) = (body + bx.start(), body + bx.end());
                let done = matches!(state, "x" | "X");
                let cancel = state == "-";
                let tone = match state {
                    " " => p.soft,
                    "x" | "X" | "/" => p.accent,
                    "-" => p.soft,
                    _ => p.violet(),
                };
                if bullet {
                    out.hidden.push(at.start..i)
                } else {
                    out.spans.push(Span::new(at.start, i).color(p.soft))
                }
                if matches!(state, " " | "x" | "X" | "-" | "/") {
                    // One character stays and is drawn as the box.
                    let keep = if state == " " { j - 1..j } else { i + 1..i + 2 };
                    out.hidden.push(i..keep.start);
                    if keep.end < j {
                        out.hidden.push(keep.end..j)
                    }
                    out.spans.push(Span::new(keep.start, keep.end).color(tone));
                    out.faces.push((keep, "Hush Task"));
                } else {
                    out.spans
                        .push(Span::new(i, j).mono().weight(700.).color(tone));
                }
                let rest = body + m.get(0).unwrap().end();
                if (done || cancel) && rest < b {
                    out.spans.push(Span::new(rest, b).color(p.soft));
                    out.strikes.push((rest, b, Some(p.soft.alpha(0.7))));
                }
            } else if bullet {
                // A bullet is always a bullet: disc, ring, then square as lists nest.
                let tabs = line[..indent].matches('\t').count();
                let depth = tabs + (indent - tabs) / 2;
                let face = ["Hush Disc", "Hush Ring", "Hush Square"][depth % 3];
                out.spans.push(Span::new(at.start, at.end).color(p.accent));
                out.faces.push((at, face));
            } else {
                out.spans
                    .push(Span::new(at.start, at.end).weight(600.).color(p.accent))
            }
        }
        inline(&mut out, source, body, b, active, p);
    }
    out
}
/// Inline marks inside one line. Each keeps its syntax hidden until the cursor touches it.
fn inline(out: &mut Styles, source: &str, a: usize, b: usize, active: Option<usize>, p: Palette) {
    let line = &source[a..b];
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
                .push(Span::new(i, j).weight(680.).italic().color(p.ink));
            hide(out, i..i + 3);
            hide(out, j - 3..j);
        } else if cap.name("b").is_some() {
            out.spans.push(Span::new(i, j).weight(680.).color(p.ink));
            hide(out, i..i + 2);
            hide(out, j - 2..j);
        } else if cap.name("i").is_some() {
            out.spans.push(Span::new(i, j).italic());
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
        } else if cap.name("img").is_some() {
            out.spans.push(Span::new(i, j).color(p.soft));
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
fn line_at(text: &str, i: usize) -> (usize, usize) {
    let i = text.floor_char_boundary(i.min(text.len()));
    (
        text[..i].rfind('\n').map_or(0, |x| x + 1),
        text[i..].find('\n').map_or(text.len(), |x| i + x),
    )
}
fn fenced(text: &str, start: usize) -> bool {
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
        _ => a,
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
/// Check or uncheck the task at the cursor; any other line becomes one.
pub fn task(s: &mut State, tx: &mut Tx) {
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
fn mode_color(mode: vim::Mode, p: Palette) -> Color {
    match mode {
        vim::Mode::Normal => p.accent,
        vim::Mode::Insert | vim::Mode::Replace => p.match_color,
        vim::Mode::Visual | vim::Mode::VisualLine => p.violet(),
        vim::Mode::Command => p.ink,
    }
}
/// The grapheme under the cursor, which Normal mode draws as a block.
fn block(text: &str, at: usize) -> Option<std::ops::Range<usize>> {
    use unicode_segmentation::UnicodeSegmentation;
    let g = text.get(at..)?.graphemes(true).next()?;
    (!g.starts_with(['\n', '\r'])).then(|| at..at + g.len())
}
/// Height of the line at the foot of the page, and of the sky at its head.
const LOW: f32 = 34.;
const SKY: f32 = 190.;
/// The mode, then the length of the note and where the cursor is.
fn statusline(s: &State, p: Palette) -> El {
    let src = &s.edit.text;
    // One word for the mode, and it stays through the hush. The rest is quieter still.
    let mut bar = row()
        .key("status")
        .w_full()
        .h(LOW)
        .px(16.)
        .gap(12.)
        .items_center();
    let word = |name: &str, c: Color| {
        row()
            .h_full()
            .items_center()
            .child(label(name.to_lowercase(), 12., 600., c))
    };
    if s.reading {
        bar = bar.child(
            button(word("reading", p.ink), "reading", "Back to editing  ⇧⌘R", p)
                .h(22.)
                .px(8.)
                .ml(-8.),
        )
    } else if s.settings.vim {
        let mode = s.vim.mode();
        bar = bar.child(word(mode.name(), mode_color(mode, p)).key("mode"));
    }
    let pending = s.vim.pending();
    if s.settings.vim && !pending.is_empty() {
        bar = bar.child(code(pending, 11., p.ink))
    }
    bar = bar.child(space());
    let mut facts = row().gap(12.).items_center();
    if s.settings.counts {
        let n = src
            .split_whitespace()
            .filter(|x| x.chars().any(char::is_alphanumeric))
            .count();
        facts = facts.child(code(
            format!("{n} word{}", if n == 1 { "" } else { "s" }),
            11.,
            p.soft,
        ))
    }
    let at = s.edit.focus.min(src.len());
    let before = &src[..src.floor_char_boundary(at)];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    if s.settings.vim {
        facts = facts.child(code(format!("{line}:{column}"), 11., p.soft))
    }
    bar.child(day::quiet(facts.key("facts"), s))
}
/// The folder a note lives in and the light it was written in, set small above its title.
fn path(s: &State, p: Palette) -> El {
    let mut place = s
        .current
        .as_ref()
        .map_or(String::new(), |n| n.folder.replace('/', "  /  "));
    if s.living()
        && let Some(n) = s.current.as_ref().filter(|n| !n.written.is_empty())
    {
        if !place.is_empty() {
            place += "  ·  "
        }
        place += &n.written
    }
    row()
        .w_full()
        .h(18.)
        .justify_center()
        .child(code(place, 12., p.soft).max_w_full())
}
pub fn view(s: &State, cx: &Cx<State>, p: Palette, w: f32, h: f32, bar: f32) -> El {
    let size = s.settings.size;
    // Equal margins left and right, the column never wider than the window allows.
    let gutter = if w < 640. { 28. } else { 56. };
    let width = s.settings.width.min(w - gutter * 2.);
    let style = font(size, 400.).lh(size * 1.55);
    let src = &s.edit.text;
    let mode = s.settings.vim.then(|| s.vim.mode());
    let insert = mode.is_none_or(vim::Mode::typing);
    // Block syntax shows on the cursor's line, inline syntax only where the cursor is.
    let active = (!s.reading).then_some(s.edit.focus);
    // The title is one line, centred: measured at full size, then shrunk to fit.
    let own = src.starts_with("# ");
    let name = if own {
        src[2..].lines().next().unwrap_or("").to_owned()
    } else {
        s.title.text.clone()
    };
    let long = cx.layout_size("title-probe").map_or(0., |s| s[0]);
    let fit = if long > 0. {
        (width * 0.97 / long).clamp(0.6, 1.)
    } else {
        1.
    };
    let mut md = styles(src, size, p, active, fit);
    let tone = mode.map_or(p.accent, |m| mode_color(m, p));
    // Every match of the last search, until it is cleared.
    if s.vim.lit
        && s.settings.vim
        && let Some(re) = vim::pattern(&s.vim.search)
    {
        for m in re.find_iter(src).filter(|m| !m.is_empty()).take(500) {
            md.spans
                .push(Span::new(m.start(), m.end()).bg(p.match_color.alpha(0.3), 1.))
        }
    }
    // Normal mode: a solid block over the character under the cursor, like Neovim.
    let normal = matches!(mode, Some(vim::Mode::Normal | vim::Mode::Command));
    let on_char = normal.then(|| block(src, s.edit.focus)).flatten();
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
            .width(if on_char.is_some() { 0.5 } else { size * 0.48 })
            .radius(1.)
    } else {
        rune::CaretStyle::new().width(2.).radius(0.5)
    };
    let caret_color = if on_char.is_some() {
        tone.alpha(0.)
    } else {
        tone.alpha(0.85)
    };
    // Reading shows the title above the text, so its own line goes.
    if s.reading && own {
        let end = src.find('\n').map_or(src.len(), |x| x + 1);
        md.hidden.push(0..end);
    }
    let mut body = if s.reading {
        rich(src.clone(), md.spans).font(style).selectable(true)
    } else {
        text_input(&s.edit, style)
            .key("editor")
            .label("Note")
            .autofocus()
            .caret(caret_color, tone.alpha(0.24))
            .caret_style(caret)
            .caret_blink(false)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.edit)
            .on_input_change(|s: &mut State, tx| s.changed(tx))
            .on_input_key(workspace::editor_key)
            .on_input_press(|s: &mut State, hit, tx| hit.offset().is_some_and(|i| toggle(s, i, tx)))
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
            .decorations(md.spans)
    };
    body = body
        .conceal(md.hidden)
        .line_fills(md.fills)
        .strikes(md.strikes)
        .span_families(md.faces)
        .color(p.body)
        .wrap_anywhere()
        .hanging_indent_leading_whitespace(0)
        .w(width)
        .min_h(h - 210.);
    if !s.reading {
        // `zz` and its kin scroll to this.
        let at = s.edit.focus.min(src.len());
        body = body.text_highlight(
            rune::TextHighlight::caret(src.floor_char_boundary(at), p.bg.alpha(0.)).key("cursor"),
        );
        if let Some(r) = &md.title {
            let room = ((width - long * fit) * 0.5).max(0.5);
            body = body.text_indent(room).line_widget(r.end, 6., el())
        }
    }
    for cap in IMAGES.captures_iter(src) {
        let range = cap.get(0).unwrap().range();
        if let Some((_, img)) = s.images.iter().find(|(name, _)| name == &cap[2]) {
            let (x, y) = img.size();
            let scale = (width / x as f32).min(330. / y as f32).min(1.);
            let (x, y) = (x as f32 * scale, y as f32 * scale);
            // A field can't hold pictures in its text, so there they sit under their line.
            body = if s.reading {
                body.inline_image(
                    range,
                    rune::InlineImage::new(img.clone(), x, y, 0.).label(&cap[1]),
                )
            } else {
                body.line_widget(
                    range.end,
                    y + 20.,
                    row().w_full().h_full().items_center().child(
                        el().size(x, y)
                            .radius(4.)
                            .label(cap[1].to_owned())
                            .pixels_fit(img, rune::SurfaceFit::Fill),
                    ),
                )
            }
        }
    }
    let art = crate::library::banner(s, s.note_banner(), w, SKY, p);
    let top = if art.is_some() { SKY - 24. } else { bar + 26. };
    let sky = art.is_some();
    let mut page = col().w_full().items_center();
    if let Some(art) = art {
        page = page.child(art);
        // With the sidebar gone, the sky's sides melt into the page as well.
        if p.framed {
            let wide = w * 0.16;
            for (key, x, angle) in [("west", 0., 0.5f32), ("east", w - wide, 1.5)] {
                page = page.child(day::loud(
                    el().key(key)
                        .absolute(x, 0.)
                        .size(wide, SKY)
                        .linear_gradient(
                            angle * std::f32::consts::PI,
                            [(0., p.bg), (1., p.bg.alpha(0.))],
                        ),
                    s,
                ))
            }
        }
    }
    let mut column = col().w(width).pt(top).pb(h * 0.4).child(path(s, p).mb(4.));
    if !own || s.reading {
        let big = size * TITLE * fit;
        let face = font(big, 700.).lh(big * 1.35);
        let head = if s.reading {
            let shown = vault::plain(&name);
            text(if shown.is_empty() {
                name.clone()
            } else {
                shown
            })
            .key("title")
            .font(face)
            .wrap_anywhere()
        } else {
            // The file name, edited where it stands.
            text_input(&s.title, face)
                .key("title")
                .label("Note title")
                .single_line()
                .placeholder("Untitled", p.soft.alpha(0.6))
                .caret(p.accent, p.accent.alpha(0.24))
                .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
                .caret_blink(false)
                .on_edit(|s: &mut State| &mut s.title)
                .on_input_change(|s: &mut State, _| s.titling = true)
                .on_input_key(workspace::title_key)
                .on_focus_lost(|s: &mut State, _| {
                    if let Err(e) = s.commit_title() {
                        s.error = e.to_string()
                    }
                })
                .h(big * 1.35)
        };
        column = column.child(
            head.color(p.ink)
                .align(rune::Align::Center)
                .w_full()
                .mb(size * 1.3),
        )
    }
    let probe = if name.is_empty() { " ".into() } else { name };
    backdrop(col().w_full().h_full(), p)
        .child(
            text(probe)
                .key("title-probe")
                .font(tok::TextStyle {
                    size: size * TITLE,
                    weight: 700.,
                    ..style
                })
                .nowrap()
                .opacity(0.)
                .absolute(0., 0.)
                .inert()
                .a11y_hidden(),
        )
        .child(
            col()
                .key("page")
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .on_scroll_offset({
                    let veil = s.veil.0.clone();
                    // Over plain paper the bar frosts at once; over a sky it waits for the text.
                    let from = if sky { SKY - 24. - bar } else { 0. };
                    move |at| {
                        veil.set(((at.offset[1] - from) / 24.).clamp(0., 1.));
                    }
                })
                .child(page.child(column.child(body))),
        )
        // Text fades out before it reaches the mode.
        .child(
            el().key("floor")
                .absolute(0., h - LOW - 14.)
                .w_full()
                .h(LOW + 14.)
                .inert()
                .linear_gradient(
                    std::f32::consts::PI,
                    [(0., p.bg.alpha(0.)), (0.4, p.bg.alpha(0.94)), (1., p.bg)],
                ),
        )
        .child(day::quiet(toolbar(s, p, w, bar), s))
        .child(statusline(s, p).absolute(0., h - LOW))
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
