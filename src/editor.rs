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
            if done {
                out.spans.push(Span::new(a + 5, b).color(p.soft))
            }
        } else if line.starts_with("> ") {
            out.spans.push(Span::new(a, b).italic().color(p.soft))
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
pub fn view(s: &State, p: Palette, w: f32, h: f32) -> El {
    let size = s.settings.size;
    let width = s.settings.width.min(w - 96.);
    let style = font(size, 400.).lh(size * 1.62);
    let src = &s.edit.text;
    let active = (!s.reading && (!s.settings.vim || s.vim.insert)).then_some(s.edit.focus);
    let md = styles(src, size, p, active);
    let mut body = if s.reading {
        rich(src.clone(), md.spans).font(style).selectable(true)
    } else {
        text_input(&s.edit, style)
            .key("editor")
            .label("Note")
            .autofocus()
            .caret(p.accent, p.accent.alpha(0.25))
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
        .min_h(h - 190.);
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
    let mut footer = row().w_full().h(39.).px(23.).items_center().gap(10.);
    if s.reading {
        footer = footer.child(button(
            label("Reading", 13., 530., p.accent),
            "reading",
            "Return to editing",
            p,
        ))
    } else if s.settings.vim {
        footer = footer.child(label(s.vim.status(), 13., 550., p.accent))
    }
    footer = footer.child(space());
    if s.settings.counts {
        let n = src
            .split_whitespace()
            .filter(|x| x.chars().any(char::is_alphanumeric))
            .count();
        footer = footer.child(label(
            format!("{n} word{}", if n == 1 { "" } else { "s" }),
            12.5,
            450.,
            p.soft,
        ))
    }
    col()
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(toolbar(s, p))
        .child(
            col()
                .key("page")
                .grow(1.)
                .min_h(0.)
                .w_full()
                .items_center()
                .scroll(ScrollSpec::default())
                .child(col().w(width).pt(45.).pb(75.).child(body)),
        )
        .child(footer)
}
