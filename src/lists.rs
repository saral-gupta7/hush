//! Things that stay out of sight until asked for: a note's headings, the notes that link to it,
//! today's note, and what an empty folder has to say for itself.
use super::*;
use std::path::Path;

/// One line of a small list, and what choosing it does.
#[derive(Clone)]
pub struct Item {
    pub title: String,
    pub detail: String,
    pub depth: usize,
    pub act: String,
}
/// The headings of a note, with where each begins.
pub fn headings(text: &str) -> Vec<(usize, usize, String)> {
    let (mut at, mut code) = (0, false);
    let mut out = vec![];
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            code = !code
        }
        let level = t.bytes().take_while(|b| *b == b'#').count();
        if !code && (1..=6).contains(&level) && t[level..].starts_with(' ') {
            let name = vault::plain(t);
            if !name.is_empty() {
                out.push((level, at, name))
            }
        }
        at += line.len()
    }
    out
}
/// Whether a text links to a note of this name.
fn links_to(text: &str, name: &str) -> Option<usize> {
    static LINK: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\[\[([^\]\n|#]+)[^\]\n]*\]\]|\]\(([^)\n]+?)(?:#[^)\n]*)?\)").unwrap()
    });
    LINK.captures_iter(text).find_map(|c| {
        let m = c.get(1).or(c.get(2))?;
        let to = m.as_str().trim().trim_end_matches(".md");
        let to = to.rsplit('/').next()?.replace("%20", " ");
        (to.to_lowercase() == name).then_some(m.start())
    })
}
impl State {
    /// Fill the list for `outline` or `links` from the open note.
    pub fn open_list(&mut self, kind: &str, tx: &mut Tx) {
        let Some(n) = &self.current else {
            return self.notify("Open a note first", tx);
        };
        self.lines = if kind == "outline" {
            let all = headings(&self.edit.text);
            let top = all.iter().map(|h| h.0).min().unwrap_or(1);
            all.into_iter()
                .map(|(level, at, title)| Item {
                    title,
                    detail: String::new(),
                    depth: level - top,
                    act: format!("goto:{at}"),
                })
                .collect()
        } else {
            let name = n.title.to_lowercase();
            self.library
                .notes
                .iter()
                .filter(|x| x.id != n.id)
                .filter_map(|x| {
                    let at = links_to(&x.content, &name)?;
                    let from = x.content[..at].rfind('\n').map_or(0, |i| i + 1);
                    let line = x.content[from..].lines().next().unwrap_or("");
                    Some(Item {
                        title: x.title.clone(),
                        detail: vault::plain(line).chars().take(90).collect(),
                        depth: 0,
                        act: format!("open:{}", x.id),
                    })
                })
                .collect()
        };
        if self.lines.is_empty() {
            return self.notify(
                if kind == "outline" {
                    "No headings in this note"
                } else {
                    "No notes link here yet"
                },
                tx,
            );
        }
        self.cursor = if kind == "outline" {
            // Start on the part being written.
            let at = self.edit.focus;
            self.lines
                .iter()
                .rposition(|l| {
                    l.act
                        .strip_prefix("goto:")
                        .and_then(|x| x.parse::<usize>().ok())
                        .is_some_and(|x| x <= at)
                })
                .unwrap_or(0)
        } else {
            0
        };
        self.panel = kind.into()
    }
    /// Open today's note, writing it first if there isn't one.
    pub fn today(&mut self, tx: &mut Tx) -> std::io::Result<()> {
        let now = chrono::Local::now();
        let folder = self
            .library
            .folders
            .iter()
            .find(|f| {
                matches!(
                    f.to_lowercase().as_str(),
                    "journal" | "daily" | "daily notes" | "diary"
                )
            })
            .cloned()
            .unwrap_or_default();
        let name = now.format("%Y-%m-%d").to_string();
        let found = self
            .library
            .notes
            .iter()
            .find(|n| n.folder == folder && n.title == name)
            .map(|n| n.id.clone());
        if let Some(id) = found {
            return self.dispatch(&format!("open:{id}"), tx);
        }
        let shown = std::mem::replace(&mut self.model.folder, folder);
        let body = format!("# {}\n\n", now.format("%A, %-d %B"));
        let made = self.new_note(&name, &body, tx);
        self.model.folder = shown;
        // Its name is the day. It doesn't follow the first line.
        self.auto = None;
        self.edit.set_caret(self.edit.text.len());
        made
    }
}
/// A small list in the middle of the window.
pub fn panel(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let outline = s.panel == "outline";
    let tall = if outline { 32. } else { 50. };
    let width = 440f32.min(w - 32.);
    let list_h = (s.lines.len() as f32 * tall + 16.).min(h * 0.6);
    let mut list = col().w_full().px(8.).py(8.);
    for (i, item) in s.lines.iter().enumerate() {
        let on = s.cursor == i;
        let act = item.act.clone();
        let mut words = col().grow(1.).min_w(0.).gap(2.).child(
            label(
                &item.title,
                13.5,
                if on { 540. } else { 460. },
                if on { p.ink } else { p.body },
            )
            .w_full(),
        );
        if !item.detail.is_empty() {
            words = words.child(label(&item.detail, 12.5, 420., p.soft).w_full())
        }
        let mut r = row()
            .key(format!("line-{i}"))
            .role("button")
            .label(item.title.clone())
            .w_full()
            .h(tall)
            .pl(12. + item.depth as f32 * 16.)
            .pr(12.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .on_press(move |s: &mut State| s.act(&act))
            .child(words);
        if on {
            r = r.fill(p.ink.alpha(0.08))
        }
        list = list.child(r)
    }
    let name = if outline {
        "In this note"
    } else {
        "Links here"
    };
    let height = list_h + 45.;
    let card = float(
        glass(
            col()
                .key("dialog-list")
                .absolute((w - width) * 0.5, (h - height) * 0.42)
                .size(width, height)
                .radius(10.)
                .modal_tx(true, |s: &mut State, _| s.act("close"))
                .child(
                    row()
                        .h(44.)
                        .w_full()
                        .px(20.)
                        .items_center()
                        .child(label(name, 13., 500., p.soft)),
                )
                .child(el().w_full().h(1.).fill(p.line))
                .child(
                    col()
                        .key("lines")
                        .w_full()
                        .h(list_h)
                        .scroll(ScrollSpec::default())
                        .child(list),
                ),
            p,
            0.9,
        ),
        p,
    );
    root.child(scrim(p, "close")).child(card)
}

/// What a folder holds instead of notes.
#[derive(Default, Debug, PartialEq)]
pub struct Contents {
    pub photos: usize,
    pub papers: usize,
    pub songs: usize,
    pub films: usize,
    pub code: usize,
    pub other: usize,
}
impl Contents {
    fn total(&self) -> usize {
        self.photos + self.papers + self.songs + self.films + self.code + self.other
    }
}
/// Count what is in a folder, giving up politely on a very large one.
pub fn look_inside(dir: &Path) -> Contents {
    let mut out = Contents::default();
    let mut todo = vec![dir.to_owned()];
    let mut seen = 0;
    while let Some(dir) = todo.pop() {
        let Ok(files) = std::fs::read_dir(dir) else {
            continue;
        };
        for f in files.flatten() {
            seen += 1;
            if seen > 5000 {
                return out;
            }
            let Ok(kind) = f.file_type() else { continue };
            let name = f.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                todo.push(f.path());
                continue;
            }
            *match name.rsplit_once('.').map_or("", |x| x.1) {
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "tiff" | "raw" | "svg" => {
                    &mut out.photos
                }
                "pdf" | "doc" | "docx" | "epub" | "pages" => &mut out.papers,
                "mp3" | "m4a" | "wav" | "flac" | "aac" | "ogg" => &mut out.songs,
                "mp4" | "mov" | "mkv" | "avi" | "webm" => &mut out.films,
                "rs" | "js" | "ts" | "tsx" | "py" | "go" | "c" | "cpp" | "h" | "java" | "rb"
                | "swift" | "html" | "css" | "json" | "toml" | "yaml" | "sh" => &mut out.code,
                _ => &mut out.other,
            } += 1
        }
    }
    out
}
/// A heading and a line for a folder without notes.
pub fn quip(c: &Contents) -> (String, String) {
    let total = c.total();
    if total == 0 {
        return (
            "No notes here.".into(),
            "The silence is very on-brand.".into(),
        );
    }
    let n = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("One {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let most = [c.photos, c.papers, c.songs, c.films, c.code, c.other]
        .into_iter()
        .max()
        .unwrap_or(0);
    let line = if most == c.photos {
        let each = if c.photos == 1 { "" } else { " each" };
        format!(
            "{}, not one word. Worth a thousand{each}, though.",
            n(c.photos, "photo", "photos")
        )
    } else if most == c.papers {
        format!(
            "{}, all of them somebody else’s words.",
            n(c.papers, "document", "documents")
        )
    } else if most == c.songs {
        format!(
            "{} and no lyrics. Hum something.",
            n(c.songs, "song", "songs")
        )
    } else if most == c.films {
        format!(
            "{}. Hush is waiting for the book.",
            n(c.films, "film", "films")
        )
    } else if most == c.code {
        format!(
            "{} of code, none of it in plain English.",
            n(c.code, "file", "files")
        )
    } else {
        format!(
            "{}, no Markdown. They’re keeping it to themselves.",
            n(c.other, "file", "files")
        )
    };
    ("Nothing to read here.".into(), line)
}
/// “Five notes today”.
pub fn tally(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "Nothing", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
        "Eleven", "Twelve",
    ];
    match n {
        0 => "Nothing yet today".into(),
        1 => "One note today".into(),
        n => match WORDS.get(n) {
            Some(w) => format!("{w} notes today"),
            None => format!("{n} notes today"),
        },
    }
}
