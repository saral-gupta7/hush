use super::{Kind, Note, os};
use chrono::{DateTime, Local};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant, SystemTime},
};
use tempfile::NamedTempFile;

#[derive(Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub root: PathBuf,
    pub theme: String,
    pub pins: HashMap<PathBuf, BTreeSet<String>>,
    pub vim: bool,
    pub preview: bool,
    pub size: f32,
    pub width: f32,
    pub counts: bool,
    /// Saving a note, and leaving one that was edited, also formats it.
    pub tidy: bool,
    /// Older versions looked in a Neovim config for three mappings. Until they have been written down as
    /// keymaps, whether that was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync: Option<bool>,
    pub glass: bool,
    /// How much of the desktop comes through it, from 0 to 100.
    pub clear: f32,
    /// Numbers beside the lines of a note.
    pub lines: bool,
    /// They count from the line of the cursor.
    pub relative: bool,
    /// A thin line around every picture that doesn't say otherwise.
    pub borders: bool,
    /// How much light is taken from every picture that doesn't say otherwise, in hundredths.
    pub dim: u8,
    /// Tables keep their shape while the cursor is in them.
    pub tables: bool,
    /// Colours by their names in `tones::TONES`: the band behind headings, and the words in bold and italics.
    pub head_tone: String,
    pub bold_tone: String,
    pub italic_tone: String,
    /// How far in each level of a list stands, in points at a text size of 16.
    pub indent: f32,
    /// Springs, fades and glides.
    pub motion: bool,
    /// Home's notes as a tight list of names.
    pub compact: bool,
    /// Home says which day it is, and when each note was last touched.
    pub dates: bool,
    /// While only the page is on show, the paragraphs you aren't in step back.
    pub soften: bool,
    /// Size of the whole interface.
    pub zoom: f32,
    /// Let the finder look inside notes as well as at their names.
    pub inside: bool,
    /// Folders and recent notes beside the page.
    pub sidebar: bool,
    /// The first run is done.
    pub welcomed: bool,
    /// Family used for the whole app: a bundled font or any installed one.
    pub font: String,
    /// What is over home: the theme's `art`, a picture of your own as `file:` and its name, or `none`.
    pub banner: String,
    /// How a banner ends: one of `pictures::EDGES`.
    pub edge: String,
    /// Per-note banners, keyed by the note's absolute path.
    pub banners: HashMap<String, String>,
    /// How banners that were moved sit in their strip, by note path or `home`.
    pub frames: HashMap<String, crate::pictures::Frame>,
    /// The folder quick captures go to. Empty means the end of Inbox.md.
    pub jot: PathBuf,
    /// The keys that bring up quick capture from any app.
    pub shortcut: String,
    /// How often splitting has explained itself.
    pub hints: u8,
    /// The theme's picture behind the head of a note, and its emblem at the foot.
    pub art: bool,
    /// Rain, snow and petals over home, for the themes that have any.
    pub weather: bool,
    /// The cursor blinks while it waits.
    pub blink: bool,
    /// Look for new versions, when that was last done, and the one that was already told about.
    pub updates: bool,
    pub looked: u64,
    pub asked: String,
    /// Saved by a version that has themes with pictures.
    #[serde(default)]
    pub arty: bool,
}
fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            root: home().join("Documents/Hush"),
            theme: "hush-dark".into(),
            pins: HashMap::new(),
            vim: true,
            preview: true,
            size: 16.,
            width: 680.,
            counts: true,
            tidy: false,
            sync: None,
            glass: false,
            clear: 45.,
            lines: false,
            relative: false,
            borders: false,
            dim: 0,
            tables: true,
            head_tone: "none".into(),
            bold_tone: "none".into(),
            italic_tone: "none".into(),
            indent: 24.,
            motion: true,
            compact: false,
            dates: true,
            soften: true,
            zoom: 1.,
            inside: false,
            sidebar: false,
            welcomed: false,
            font: "Geist".into(),
            banner: "art".into(),
            edge: "fade".into(),
            banners: HashMap::new(),
            frames: HashMap::new(),
            jot: PathBuf::new(),
            shortcut: os::capture().into(),
            hints: 0,
            art: true,
            weather: true,
            blink: true,
            updates: true,
            looked: 0,
            asked: String::new(),
            arty: true,
        }
    }
}
/// A preview build keeps its own preferences, so trying it changes nothing in the real app.
pub const PREVIEW: bool = option_env!("HUSH_PREVIEW").is_some();
fn support(app: &str) -> PathBuf {
    os::data(app).join("preferences.json")
}
fn prefs() -> PathBuf {
    support(if PREVIEW { "Hush Preview" } else { "Hush" })
}
/// Where the user's own banners are kept, away from their notes.
pub fn banners() -> PathBuf {
    if cfg!(test) || std::env::var_os("HUSH_VAULT").is_some() {
        return std::env::temp_dir().join("hush-trial-banners");
    }
    prefs().with_file_name("banners")
}
/// Copy a picture in to be used as a banner. Returns its name there.
pub fn keep_banner(file: &Path) -> io::Result<String> {
    let ext = file
        .extension()
        .map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
    if !crate::pictures::is_picture(&format!("x.{ext}")) {
        return Err(io::Error::other("Choose a PNG, JPEG, WebP or GIF picture"));
    }
    let data = crate::editor::image_data(file)?;
    let dir = banners();
    fs::create_dir_all(&dir)?;
    let name = format!("{}.{ext}", Local::now().format("%Y%m%d-%H%M%S-%f"));
    atomic(&dir.join(&name), &data)?;
    Ok(name)
}
impl Settings {
    /// Settle what older versions saved: themes that are gone become the closest one there is, and
    /// notes keep only pictures of their own as banners.
    pub fn settle(mut self) -> Self {
        if !crate::finder::THEMES.iter().any(|t| t.id == self.theme) {
            let light = matches!(self.theme.as_str(), "fuji-dawn" | "washi");
            self.theme = if light { "hush-light" } else { "hush-dark" }.into()
        }
        // 2.1 had no pictures but your own, and wrote `none` for everybody else.
        if !self.banner.starts_with("file:") && (self.banner != "none" || !self.arty) {
            self.banner = "art".into()
        }
        self.arty = true;
        self.banners.retain(|_, id| id.starts_with("file:"));
        self
    }
    pub fn load() -> Self {
        if let Some(dir) = std::env::var_os("HUSH_VAULT") {
            return Self {
                root: dir.into(),
                welcomed: std::env::var_os("HUSH_WELCOME").is_none(),
                ..Self::default()
            };
        }
        if let Ok(data) = fs::read(prefs())
            && let Ok(settings) = serde_json::from_slice::<Self>(&data)
        {
            // Saved settings mean Hush has run here before.
            return Self {
                welcomed: true,
                ..settings
            }
            .settle();
        }
        // The first preview run starts from the real settings.
        if PREVIEW
            && let Ok(data) = fs::read(support("Hush"))
            && let Ok(settings) = serde_json::from_slice::<Self>(&data)
        {
            return Self {
                welcomed: true,
                ..settings
            }
            .settle();
        }
        #[cfg_attr(not(target_os = "macos"), expect(unused_mut))]
        let mut settings = Self::default();
        // Import existing Hush preferences once. Never write the original plist.
        #[cfg(target_os = "macos")]
        if let Ok(p) =
            plist::Value::from_file(home().join("Library/Preferences/xyz.srlgpta.hush.plist"))
            && let Some(b) = p
                .as_dictionary()
                .and_then(|p| p.get("xyz.srlgpta.hush.settings.v1"))
                .and_then(|v| v.as_data())
            && let Ok(old) = serde_json::from_slice::<serde_json::Value>(b)
        {
            settings.welcomed = true;
            if let Some(path) = old["vaultPath"].as_str() {
                settings.root = path.into()
            }
            if old["followSystemAppearance"] == false
                && let Some(id) = old["themeID"].as_str()
            {
                settings.theme = id.into()
            }
            settings.vim = old["vimEnabled"].as_bool().unwrap_or(true);
            settings.sync = Some(old["syncNeovimConfig"].as_bool().unwrap_or(true));
            settings.counts = old["showWordCount"].as_bool().unwrap_or(true);
            if let Some(ids) = old["pinnedNoteIDs"].as_array() {
                settings.pins.insert(
                    settings.root.clone(),
                    ids.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect(),
                );
            }
        }
        settings.settle()
    }
    pub fn persist(&self) -> io::Result<()> {
        // Tests and trial runs never touch the real settings.
        if cfg!(test) || std::env::var_os("HUSH_VAULT").is_some() {
            return Ok(());
        }
        let p = prefs();
        fs::create_dir_all(p.parent().unwrap())?;
        atomic(&p, &serde_json::to_vec_pretty(self)?)
    }
    pub fn pin(&mut self, id: &str) {
        let pins = self.pins.entry(self.root.clone()).or_default();
        if !pins.remove(id) {
            pins.insert(id.into());
        }
    }
}
/// Folders that already hold notes: ones Hush had open before, then Obsidian's vaults.
pub fn known(settings: &Settings) -> Vec<PathBuf> {
    // On Linux Obsidian may also have come as a Flatpak or a snap.
    let obsidian: Vec<serde_json::Value> = [
        os::data("obsidian"),
        home().join(".var/app/md.obsidian.Obsidian/config/obsidian"),
        home().join("snap/obsidian/current/.config/obsidian"),
    ]
    .iter()
    .filter_map(|dir| fs::read(dir.join("obsidian.json")).ok())
    .filter_map(|d| serde_json::from_slice(&d).ok())
    .collect();
    let vaults = obsidian
        .iter()
        .filter_map(|v| v["vaults"].as_object())
        .flat_map(|v| v.values())
        .filter_map(|v| v["path"].as_str().map(PathBuf::from));
    let mut out: Vec<PathBuf> = vec![];
    for path in settings.pins.keys().cloned().chain(vaults) {
        if path != settings.root && path.is_dir() && !out.contains(&path) {
            out.push(path)
        }
    }
    out
}
pub fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    replace(path, data, None)
}
fn replace(path: &Path, data: &[u8], expected: Option<&str>) -> io::Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().unwrap())?;
    let old = fs::symlink_metadata(path).ok();
    if let Some(meta) = &old {
        if !meta.is_file() || meta.permissions().readonly() {
            return Err(io::Error::other("Not a writable file"));
        }
        tmp.as_file().set_permissions(meta.permissions())?;
    }
    tmp.write_all(data)?;
    // Saving swaps in a new file. It keeps the day the note was first written.
    #[cfg(any(target_os = "macos", windows))]
    if let Some(born) = old.and_then(|m| m.created().ok()) {
        #[cfg(target_os = "macos")]
        use std::os::macos::fs::FileTimesExt;
        #[cfg(windows)]
        use std::os::windows::fs::FileTimesExt;
        let _ = tmp
            .as_file()
            .set_times(fs::FileTimes::new().set_created(born));
    }
    tmp.as_file().sync_all()?;
    if let Some(before) = expected {
        let disk = plainly(fs::read_to_string(path)?);
        if disk.as_bytes() == plainly(String::from_utf8_lossy(data).into()).as_bytes() {
            return Ok(());
        }
        if disk != before {
            return Err(io::Error::other(
                "Edited elsewhere. Use Save a copy to keep both versions.",
            ));
        }
    }
    tmp.persist(path)?;
    Ok(())
}
fn inside(root: &Path, path: &Path) -> io::Result<()> {
    if !path.canonicalize()?.starts_with(root.canonicalize()?) || path.is_symlink() {
        return Err(io::Error::other("Path outside vault"));
    }
    Ok(())
}
pub fn write(root: &Path, id: &str, before: &str, after: &str) -> io::Result<()> {
    let path = root.join(id);
    inside(root, &path)?;
    // A file with Windows line ends keeps them.
    let after = match fs::read_to_string(&path)?.contains("\r\n") {
        true => std::borrow::Cow::Owned(after.replace('\n', "\r\n")),
        false => after.into(),
    };
    replace(&path, after.as_bytes(), Some(before))
}
/// The text with `\n` for every line end, as the editor holds it.
fn plainly(text: String) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n")
    } else {
        text
    }
}
/// A path inside the folder of notes, written the same way on every system.
pub fn rel(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into()
    }
}
pub fn create(root: &Path, folder: &str, name: &str, content: &str) -> io::Result<Note> {
    let dir = root.join(folder);
    inside(root, &dir)?;
    let safe = clean(name);
    for num in 1..10000 {
        let path = dir.join(if num == 1 {
            format!("{safe}.md")
        } else {
            format!("{safe} {num}.md")
        });
        let mut tmp = NamedTempFile::new_in(&dir)?;
        tmp.write_all(content.as_bytes())?;
        match tmp.persist_noclobber(&path) {
            Ok(_) => return read(root, &path),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("Too many files with the same name"))
}
pub fn clean(name: &str) -> String {
    let base: String = name
        .trim()
        .trim_end_matches(".md")
        .trim_matches('.')
        .chars()
        .filter(|c| !c.is_control() && !"/\\:".contains(*c))
        .take(60)
        .collect();
    let base = if cfg!(windows) { portable(&base) } else { base };
    if base.trim().is_empty() {
        "Untitled".into()
    } else {
        base
    }
}
/// A name Windows takes: some signs are its own, names can't end in a dot or a space, and a few
/// belong to devices.
pub fn portable(name: &str) -> String {
    let mut out: String = name.chars().filter(|c| !"<>\"|?*".contains(*c)).collect();
    out.truncate(out.trim_end_matches([' ', '.']).len());
    let stem = out.split('.').next().unwrap_or("").trim().to_uppercase();
    let numbered = (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && stem.ends_with(|c: char| ('1'..='9').contains(&c));
    if numbered || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        out.insert(0, '_')
    }
    out
}
/// Give a file another name, never over one that is there.
fn relink(src: &Path, dest: &Path) -> io::Result<()> {
    match fs::hard_link(src, dest) {
        Ok(()) => return fs::remove_file(src),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
        Err(_) => {}
    }
    // Some drives have no hard links: memory sticks, network folders.
    if fs::symlink_metadata(dest).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(src, dest)
}
#[cfg(unix)]
fn same(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((fs::metadata(a), fs::metadata(b)), (Ok(a), Ok(b)) if (a.dev(), a.ino()) == (b.dev(), b.ino()))
}
#[cfg(not(unix))]
fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
pub fn folder(root: &Path, parent: &str, name: &str) -> io::Result<String> {
    let dir = root.join(parent);
    inside(root, &dir)?;
    let path = dir.join(clean(name));
    fs::create_dir(&path)?;
    Ok(rel(path.strip_prefix(root).unwrap()))
}
pub fn rename(root: &Path, id: &str, name: &str) -> io::Result<Note> {
    let src = root.join(id);
    inside(root, &src)?;
    let dest = src.with_file_name(format!("{}.md", clean(name)));
    let lower = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    if src != dest && lower(&src) == lower(&dest) && same(&src, &dest) {
        // Only the capitals change, so the "other" file is this one.
        fs::rename(&src, &dest)?;
    } else if src != dest {
        // Refuse collisions, including case-insensitive aliases.
        relink(&src, &dest)?;
    }
    read(root, &dest)
}
/// Rename a note to `name.md`, or `name 2.md` and so on when that file exists.
pub fn retitle(root: &Path, id: &str, name: &str) -> io::Result<Note> {
    let src = root.join(id);
    inside(root, &src)?;
    let safe = clean(name);
    for num in 1..1000 {
        let dest = src.with_file_name(if num == 1 {
            format!("{safe}.md")
        } else {
            format!("{safe} {num}.md")
        });
        if dest == src {
            return read(root, &src);
        }
        match relink(&src, &dest) {
            Ok(()) => return read(root, &dest),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("Too many files with the same name"))
}
pub fn attach(root: &Path, note: &str, bytes: &[u8], extension: &str) -> io::Result<String> {
    if !matches!(extension, "png" | "jpg" | "jpeg" | "webp" | "gif")
        || bytes.len() > 32 * 1024 * 1024
    {
        return Err(io::Error::other("Unsupported image or larger than 32 MB"));
    }
    let dir = root.join("attachments");
    if !dir.exists() {
        fs::create_dir(&dir)?
    }
    inside(root, &dir)?;
    let name = format!(
        "image-{}.{}",
        Local::now().format("%Y%m%d-%H%M%S-%f"),
        extension
    );
    let mut tmp = NamedTempFile::new_in(&dir)?;
    tmp.write_all(bytes)?;
    tmp.persist_noclobber(dir.join(&name))?;
    Ok(format!(
        "![]({}attachments/{name})",
        "../".repeat(note.matches('/').count())
    ))
}
/// Write a picture to a file, in place of the one there only when that was meant.
pub fn keep_picture(path: &Path, data: &[u8], over: bool) -> io::Result<()> {
    if over && path.exists() {
        return atomic(path, data);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(data)?;
    // Temporary files are private. A picture is as readable as its neighbours.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    tmp.persist_noclobber(path)?;
    Ok(())
}
/// Keep a marked picture beside its original: over the marked one it changes, or as a new file.
pub fn keep_marked(
    root: &Path,
    base: &Path,
    over: Option<&Path>,
    data: &[u8],
) -> io::Result<PathBuf> {
    if let Some(over) = over {
        inside(root, over)?;
        keep_picture(over, data, true)?;
        return Ok(over.into());
    }
    inside(root, base)?;
    let stem = base.file_stem().unwrap_or_default().to_string_lossy();
    for num in 1..1000 {
        let path = base.with_file_name(match num {
            1 => format!("{stem}-marked.png"),
            n => format!("{stem}-marked-{n}.png"),
        });
        match keep_picture(&path, data, false) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("Too many files with the same name"))
}
pub fn read(root: &Path, path: &Path) -> io::Result<Note> {
    inside(root, path)?;
    let at = path.strip_prefix(root).map_err(io::Error::other)?;
    if at.to_str().is_none() {
        return Err(io::Error::other("Non-UTF8 path"));
    }
    let id = rel(at);
    let folder = rel(at.parent().unwrap_or(Path::new("")));
    let content = plainly(fs::read_to_string(path)?);
    let meta = path.metadata()?;
    let modified = meta.modified()?;
    let mut n = Note {
        id,
        folder,
        size: meta.len(),
        // Copying a file can make it look younger than its last edit.
        born: Some(meta.created().map_or(modified, |c| c.min(modified))),
        ..Default::default()
    };
    n.refresh(content.into(), modified);
    Ok(n)
}
static LIST: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^(?:[-*+]\s+(?:\[.\]\s+)?|(?:\d+[.)]\s+)?\[.\]\s+)").unwrap()
});
static LINK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"!?\[([^\]]*)\]\([^)]*\)|\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap()
});
/// One Markdown line as plain text for titles and excerpts.
pub fn plain(line: &str) -> String {
    let heading = line.trim_start().starts_with('#');
    let mut t = line.trim().trim_start_matches('#').trim_start();
    while let Some(rest) = t.strip_prefix('>') {
        t = rest.trim_start()
    }
    // Callout headers: "[!note]- Title" reads as "Title".
    if t.starts_with("[!")
        && let Some(end) = t.find(']')
    {
        t = t[end + 1..].trim_start_matches(['-', '+']).trim_start()
    }
    // A heading keeps its numbering; a list item loses its marker.
    let t = if heading {
        t.into()
    } else {
        LIST.replace(t, "")
    };
    let t = crate::pictures::worded(&t, |e| {
        // In Obsidian's form there is only the file.
        if e.alt == e.file {
            String::new()
        } else {
            e.alt.clone()
        }
    });
    let t = LINK.replace_all(&t, |c: &regex::Captures| {
        c.get(1).or(c.get(2)).map_or("", |m| m.as_str()).to_owned()
    });
    ["**", "__", "`", "==", "~~"]
        .iter()
        .fold(t.into_owned(), |acc, m| acc.replace(m, ""))
        .trim()
        .to_owned()
}
impl Note {
    pub fn refresh(&mut self, content: Arc<str>, modified: SystemTime) {
        let time: DateTime<Local> = modified.into();
        let days = (Local::now().date_naive() - time.date_naive()).num_days();
        self.modified = Some(modified);
        self.date = time
            .format(if days <= 0 { "%-I:%M %p" } else { "%b %-d" })
            .to_string();
        self.group = match days {
            ..=0 => "Today",
            1 => "Yesterday",
            2..=6 => "Past week",
            _ => "Earlier",
        }
        .into();
        let mut lines = content
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .peekable();
        if lines.peek() == Some(&"---") {
            lines.next();
            lines.by_ref().find(|s| *s == "---");
        }
        // A note is called what its file is called.
        self.title = Path::new(&self.id)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into();
        let mut first = plain(lines.next().unwrap_or(""));
        if first.is_empty() || first.to_lowercase() == self.title.to_lowercase() {
            first = plain(lines.next().unwrap_or(""))
        }
        self.excerpt = first.chars().take(180).collect();
        self.kind = Kind::of(&content);
        self.content = content;
        self.date_made();
    }
}
#[derive(Default)]
pub struct Library {
    pub notes: Vec<Note>,
    pub folders: Vec<String>,
    pub skipped: usize,
    /// Files that aren't notes.
    others: usize,
    /// Every picture in the vault by its file name, for links that give only that.
    pub pictures: HashMap<String, PathBuf>,
}
impl Library {
    #[cfg(test)]
    pub fn load(root: &Path) -> io::Result<Self> {
        Self::rescan(root, &mut HashMap::new())
    }
    fn rescan(root: &Path, cache: &mut HashMap<String, Note>) -> io::Result<Self> {
        let mut lib = Self::default();
        lib.scan(root, root, cache)?;
        *cache = lib
            .notes
            .iter()
            .map(|n| (n.id.clone(), n.clone()))
            .collect();
        lib.folders.sort();
        Ok(lib)
    }
    fn scan(
        &mut self,
        root: &Path,
        dir: &Path,
        cache: &mut HashMap<String, Note>,
    ) -> io::Result<()> {
        for ent in fs::read_dir(dir)? {
            let ent = ent?;
            let path = ent.path();
            let ft = ent.file_type()?;
            if ent.file_name().to_string_lossy().starts_with('.') || ft.is_symlink() {
                continue;
            }
            if !ft.is_dir() && !is_note(&path) {
                self.others += 1
            }
            if ft.is_dir() {
                // Folders with Markdown somewhere inside are listed, and those that hold nothing yet.
                let (notes, others) = (self.notes.len(), self.others);
                let at = self.folders.len();
                self.folders.push(rel(path.strip_prefix(root).unwrap()));
                if self.scan(root, &path, cache).is_err() {
                    self.skipped += 1
                }
                if self.notes.len() == notes && self.others > others {
                    self.folders.truncate(at)
                }
            } else if ft.is_file()
                && crate::pictures::is_picture(&ent.file_name().to_string_lossy())
            {
                if let Ok(rel) = path.strip_prefix(root) {
                    self.pictures
                        .insert(ent.file_name().to_string_lossy().to_lowercase(), rel.into());
                }
            } else if ft.is_file() && is_note(&path) && !within_attachments(root, &path) {
                if let Ok(at) = path.strip_prefix(root)
                    && let Some(old) = cache.remove(&rel(at))
                    && let Ok(meta) = ent.metadata()
                    && old.modified == meta.modified().ok()
                    && old.size == meta.len()
                {
                    self.notes.push(old);
                    continue;
                }
                match read(root, &path) {
                    Ok(n) => self.notes.push(n),
                    Err(_) => self.skipped += 1,
                }
            }
        }
        Ok(())
    }
}
/// Hush keeps pasted pictures in folders of this name. Nothing in them is a note.
fn within_attachments(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root)
        .is_ok_and(|p| p.components().any(|c| c.as_os_str() == "attachments"))
}
pub fn is_note(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("md") || x.eq_ignore_ascii_case("markdown"))
}
pub struct Monitor {
    watcher: Option<RecommendedWatcher>,
    /// `keymaps.lua` was written by something.
    pub keymaps: Arc<std::sync::atomic::AtomicBool>,
    pub rx: mpsc::Receiver<(Instant, io::Result<Library>)>,
}
impl Monitor {
    pub fn start(root: PathBuf, wake: rune::Waker) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let (changes, events) = mpsc::sync_channel(1);
        let keymaps = Arc::<std::sync::atomic::AtomicBool>::default();
        let (told, awake) = (keymaps.clone(), wake.clone());
        let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            if let Ok(ev) = &ev
                && !ev.kind.is_access()
                && ev.paths.iter().any(|p| p.ends_with("keymaps.lua"))
            {
                told.store(true, std::sync::atomic::Ordering::Relaxed);
                return awake();
            }
            if let Ok(ev) = ev
                && !ev.kind.is_access()
                && (ev.kind.is_remove()
                    || ev.paths.iter().any(|p| {
                        is_note(p)
                            || p.is_dir()
                            || crate::pictures::is_picture(&p.to_string_lossy())
                    }))
            {
                let _ = changes.try_send(());
            }
        })
        .ok();
        if let Some(w) = &mut watcher {
            let _ = w.watch(&root, RecursiveMode::Recursive);
        }
        std::thread::spawn(move || {
            let mut cache = HashMap::new();
            loop {
                if tx
                    .send((Instant::now(), Library::rescan(&root, &mut cache)))
                    .is_err()
                {
                    return;
                }
                wake();
                if events.recv().is_err() {
                    return;
                }
                while events.recv_timeout(Duration::from_millis(275)).is_ok() {}
            }
        });
        Self {
            watcher,
            keymaps,
            rx,
        }
    }
    /// Watch `keymaps.lua` as well, where it is and where a link to it leads.
    pub fn also(&mut self, file: &Path) {
        let Some(w) = &mut self.watcher else { return };
        let real = file.canonicalize().unwrap_or_else(|_| file.into());
        for f in [file, &real] {
            if let Some(dir) = f.parent().filter(|d| d.is_dir()) {
                let _ = w.watch(dir, RecursiveMode::NonRecursive);
            }
        }
    }
}
