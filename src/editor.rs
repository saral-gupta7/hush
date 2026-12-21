use super::*;
use regex::Regex;
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
};
static IMAGES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[([^\]\n]*)\]\(([^)\n]+)\)").unwrap());
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\*\*[^*\n]+\*\*|\*[^*\n]+\*|\x60[^\x60]+\x60|\[[^\]]+\]\([^)]+\)|https?://\S+")
        .unwrap()
});
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""[^"]*"|\b(fn|function|const|let|def|return|if|else|import|use|pub|struct|class|for|true|false|null|mut|async|await)\b|//.*"#).unwrap()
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
#[derive(Default)]
struct Styles {
    spans: Vec<Span>,
    hidden: Vec<Range<usize>>,
}
fn styles(source: &str, size: f32, p: Palette, active: Option<usize>) -> Styles {
    let mut out = Styles::default();
    let mut start = 0;
    let mut fence = false;
    for raw in source.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let a = start;
        let b = a + line.len();
        start += raw.len();
        if line.is_empty() {
            continue;
        }
        let show = active.is_some_and(|i| (a..=b).contains(&i));
        if line.starts_with("\x60\x60\x60") {
            fence = !fence;
            out.spans
                .push(Span::new(a, b).size(size * 0.8).color(p.soft));
            continue;
        }
        if fence {
            out.spans
                .push(Span::new(a, b).color(p.body).bg(p.hover, 3.));
            for tok in CODE.find_iter(line) {
                out.spans
                    .push(Span::new(a + tok.start(), a + tok.end()).color(
                        if tok.as_str().starts_with('"') {
                            p.match_color
                        } else {
                            p.accent
                        },
                    ))
            }
            continue;
        }
        let level = line.bytes().take_while(|v| *v == b'#').count();
        if (1..=6).contains(&level) && line[level..].starts_with(' ') {
            let content = a + level + 1;
            if show || content == b {
                out.spans.push(Span::new(a, content).color(p.soft))
            } else {
                out.hidden.push(a..content)
            }
            if content < b {
                out.spans.push(
                    Span::new(content, b)
                        .weight(660.)
                        .size(
                            size * match level {
                                1 => 2.1,
                                2 => 1.43,
                                _ => 1.18,
                            },
                        )
                        .color(p.ink),
                )
            }
            continue;
        }
        if a == 0 && level == 0 && line.len() < 110 && !line.starts_with(['-', '>', '!', '*']) {
            out.spans
                .push(Span::new(a, b).size(size * 2.).weight(650.).color(p.ink));
            continue;
        }
        if let Some(done) = check(line) {
            out.spans
                .push(Span::new(a, a + 5).color(p.accent).weight(600.));
            if !show {
                out.hidden.push(a..a + 2)
            }
            if done {
                out.spans.push(Span::new(a + 5, b).color(p.soft))
            }
        } else if line.starts_with("> ") {
            out.spans.push(Span::new(a, b).italic().color(p.soft));
            if !show {
                out.hidden.push(a..a + 2)
            }
        }
        for tok in INLINE.find_iter(line) {
            let i = a + tok.start();
            let j = a + tok.end();
            let len = if tok.as_str().starts_with("**") { 2 } else { 1 };
            let style = match tok.as_str().as_bytes()[0] {
                b'*' if len == 2 => Span::new(i, j).color(p.ink).weight(650.),
                b'*' => Span::new(i, j).italic(),
                96 => Span::new(i, j).bg(p.hover, 2.).color(p.match_color),
                _ => {
                    out.spans.push(Span::new(i, j).color(p.accent));
                    continue;
                }
            };
            out.spans.push(style);
            if !show {
                out.hidden.extend([i..i + len, j - len..j])
            }
        }
    }
    out
}
fn check(line: &str) -> Option<bool> {
    match line.get(..5)? {
        "- [ ]" | "* [ ]" => Some(false),
        "- [x]" | "* [x]" | "- [X]" | "* [X]" => Some(true),
        _ => None,
    }
}
fn toggle(s: &mut State, offset: usize, tx: &mut Tx) -> bool {
    let Some(before) = s.edit.text.get(..offset) else {
        return false;
    };
    let start = before.rfind('\n').map_or(0, |x| x + 1);
    if offset - start <= 5
        && let Some(done) = check(&s.edit.text[start..])
    {
        s.edit.set_selection(start + 3, start + 4);
        s.edit.insert(if done { " " } else { "x" });
        s.changed(tx);
        return true;
    }
    false
}
fn mode_color(mode: vim::Mode, p: Palette) -> Color {
    match mode {
        vim::Mode::Normal => p.accent,
        vim::Mode::Insert => p.match_color,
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
fn statusline(s: &State, p: Palette) -> El {
    let src = &s.edit.text;
    let mut bar = row()
        .key("status")
        .w_full()
        .h(34.)
        .px(14.)
        .gap(10.)
        .items_center();
    bar = if p.glass {
        bar.backdrop_blur(BackdropBlur::new(22.).saturate(1.6))
            .fill(p.bg.alpha(0.62))
    } else {
        bar.fill(p.bg)
    }
    .border_sides([1., 0., 0., 0.], p.line);
    let pill = |name: &str, c: Color| {
        row()
            .h(20.)
            .px(8.)
            .radius(3.)
            .items_center()
            .fill(c)
            .motion(tok::motion::SNAPPY)
            .child(
                text(name.to_owned())
                    .font(tok::TextStyle {
                        tracking: 0.6,
                        ..mono(10.5, 700.)
                    })
                    .color(p.bg),
            )
    };
    if s.reading {
        bar = bar.child(button(pill("READ", p.ink), "reading", "Back to editing  ⇧⌘R", p).px(0.))
    } else if s.settings.vim {
        let mode = s.vim.mode();
        bar = bar.child(pill(mode.name(), mode_color(mode, p)).key("mode"));
        let pending = s.vim.pending();
        if !pending.is_empty() {
            bar = bar.child(code(pending, 12., p.ink))
        }
    }
    bar = bar.child(space());
    if s.settings.counts {
        let n = src
            .split_whitespace()
            .filter(|x| x.chars().any(char::is_alphanumeric))
            .count();
        bar = bar.child(code(
            format!("{n} word{}", if n == 1 { "" } else { "s" }),
            11.5,
            p.soft,
        ))
    }
    let at = s.edit.focus.min(src.len());
    let before = &src[..src.floor_char_boundary(at)];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    bar.child(code(format!("Ln {line}, Col {column}"), 11.5, p.soft))
        .child(code("md", 11.5, p.soft.alpha(0.7)))
}
pub fn view(s: &State, p: Palette, w: f32, h: f32) -> El {
    let size = s.settings.size;
    let width = s.settings.width.min(w - 96.);
    let style = font(size, 400.).lh(size * 1.62);
    let src = &s.edit.text;
    let mode = s.settings.vim.then(|| s.vim.mode());
    let insert = mode.is_none_or(|m| m == vim::Mode::Insert);
    let active = (!s.reading && insert).then_some(s.edit.focus);
    let mut md = styles(src, size, p, active);
    let tone = mode.map_or(p.accent, |m| mode_color(m, p));
    // Normal mode: a solid block over the character under the cursor, like Neovim.
    let normal = matches!(mode, Some(vim::Mode::Normal | vim::Mode::Command));
    let on_char = normal.then(|| block(src, s.edit.focus)).flatten();
    if let Some(r) = on_char.clone() {
        md.spans.push(
            Span::new(r.start, r.end)
                .bg(tone.alpha(0.9), 2.)
                .color(p.bg),
        )
    }
    let caret = if !insert {
        // Hidden behind the block, or a wide bar on an empty line.
        rune::CaretStyle::new()
            .width(if on_char.is_some() { 0.5 } else { size * 0.55 })
            .radius(2.)
    } else {
        rune::CaretStyle::new()
            .width(2.)
            .radius(1.)
            .pulse(std::time::Duration::from_millis(1100))
    };
    let caret_color = if on_char.is_some() {
        tone.alpha(0.)
    } else if insert {
        tone
    } else {
        tone.alpha(0.85)
    };
    let mut body = if s.reading {
        rich(src.clone(), md.spans).font(style).selectable(true)
    } else {
        text_input(&s.edit, style)
            .key("editor")
            .label("Note")
            .autofocus()
            .caret(caret_color, tone.alpha(0.26))
            .caret_style(caret)
            .caret_blink(insert)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.edit)
            .on_input_change(|s: &mut State, tx| s.changed(tx))
            .on_input_key(|s: &mut State, e, tx| {
                workspace::keys(s, e, tx) || s.settings.vim && vim::key(s, e, tx)
            })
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
        .color(p.body)
        .wrap()
        .w(width)
        .min_h(h - 220.);
    for cap in IMAGES.captures_iter(src) {
        let range = cap.get(0).unwrap().range();
        if active.is_some_and(|i| range.contains(&i)) {
            continue;
        }
        if let Some((_, img)) = s.images.iter().find(|(name, _)| name == &cap[2]) {
            let (x, y) = img.size();
            let scale = (width / x as f32).min(330. / y as f32).min(1.);
            body = body.inline_image(
                range,
                rune::InlineImage::new(img.clone(), x as f32 * scale, y as f32 * scale, 0.)
                    .label(&cap[1]),
            )
        }
    }
    col()
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(
            col()
                .key("page")
                .w_full()
                .h_full()
                .items_center()
                .scroll(ScrollSpec::default())
                .child(col().w(width).pt(104.).pb(120.).child(body)),
        )
        .child(toolbar(s, p))
        .child(statusline(s, p).absolute(0., h - 34.))
}
