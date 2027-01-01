use super::*;
use std::path::PathBuf;

pub fn setup(s: &mut State, wake: rune::Waker) {
    if s.demo || std::env::args().any(|x| x == "--scene") {
        return;
    }
    if rune::is_headless() && std::env::var_os("HUSH_VAULT").is_none() {
        s.demo = true;
        s.model.page = "all".into();
        s.apply_theme();
        return;
    }
    s.wake = Some(wake);
    s.settings = Settings::load();
    s.settings.size = s.settings.size.clamp(11., 28.);
    s.settings.dim = s.settings.dim.min(pictures::DARKEST);
    s.settings.width = s.settings.width.clamp(540., 940.);
    // Two that used to come with the app. Code keeps a face of its own.
    if ["Geist Mono", "Paper Mono"].contains(&s.settings.font.as_str()) {
        s.settings.font = "Geist".into()
    }
    s.settings.zoom = s.settings.zoom.clamp(0.7, 1.8);
    s.apply_theme();
    s.load_keymaps();
    s.model.page = "all".into();
    s.known = vault::known(&s.settings);
    if !s.settings.welcomed {
        return s.welcome();
    }
    let path = s.settings.root.clone();
    if path == Settings::default().root && !path.exists() {
        let _ = std::fs::create_dir_all(&path);
    }
    s.switch_root(path);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = s.pics.collect();
    changed |= s.pass(now, tx) | s.blink(now, tx) | s.tell_update();
    s.sync_jot();
    if s.scheme != Some(s.model.light) {
        s.scheme = Some(s.model.light);
        tx.set_color_scheme(if s.model.light {
            rune::ColorScheme::Light
        } else {
            rune::ColorScheme::Dark
        });
    }
    // The font picker previews its highlighted row; closing it restores the saved font.
    let face = (s.panel == "font")
        .then(|| s.picked())
        .flatten()
        .unwrap_or_else(|| s.settings.font.clone());
    if s.face != face {
        let (sans, mono) = crate::finder::families(&face);
        tx.set_font_families(sans, mono);
        s.face = face;
        changed = true
    }
    while let Some((began, data)) = s.monitor.as_ref().and_then(|m| m.rx.try_recv().ok()) {
        if s.last_write.is_some_and(|write| write > began) {
            continue;
        }
        changed = true;
        s.loading = false;
        match data {
            Ok(lib) => {
                if lib.skipped > 0 && lib.skipped != s.library.skipped {
                    s.error = format!("Skipped {} unreadable files or folders", lib.skipped)
                }
                if let Some(note) = s.current.as_ref()
                    && s.dirty.is_none()
                {
                    if let Some(new) = lib.notes.iter().find(|x| x.id == note.id) {
                        if new.content != note.content {
                            let pos = s.edit.focus;
                            s.current = Some(new.clone());
                            s.edit = TextEdit::new(new.content.as_ref());
                            s.vim.reset(s.settings.vim);
                            s.load_images();
                            s.edit.set_caret(
                                s.edit.text.floor_char_boundary(pos.min(s.edit.text.len())),
                            );
                        }
                    } else if s.base() == "editor" {
                        // The open file is gone: say so and go home, keeping its text to restore.
                        let title = note.title.clone();
                        s.drop_current();
                        s.model.page = "all".into();
                        s.panel = "gone".into();
                        s.notice = format!("“{title}” was deleted or moved outside Hush.");
                    }
                }
                let id = s.chosen().map(|n| n.id.clone());
                s.library = lib;
                s.check_tabs();
                s.load_images();
                s.refresh();
                if let Some(id) = id
                    && let Some(i) = s.model.notes.iter().position(|n| n.id == id)
                {
                    s.selected = Some(i)
                }
            }
            // Unsaved text stays on screen; otherwise offer another folder.
            Err(_) if !s.settings.root.is_dir() && s.dirty.is_none() => s.missing(),
            Err(e) => s.error = e.to_string(),
        }
    }
    if s.dirty.is_some_and(|due| now >= due) && s.error.is_empty() {
        s.flush();
        changed = true
    }
    if s.toast.as_ref().is_some_and(|t| now >= t.1) {
        s.toast = None;
        changed = true
    }
    if s.monitor
        .as_ref()
        .is_some_and(|m| m.keymaps.swap(false, std::sync::atomic::Ordering::Relaxed))
    {
        s.check_keymaps(tx);
        changed = true
    }
    changed |= s.keymaps_due(now, tx) | s.bind_due(now, tx) | s.fold_due(now) | s.check_folds();
    s.keymap_steps(tx);
    if !s.action.is_empty() {
        let action = std::mem::take(&mut s.action);
        let cmd = action.split(':').next().unwrap_or("");
        // Pointer toggles get their short spring, and panes glide. Navigation lands at once.
        let panes = match cmd {
            "pane-right" | "pane-down" => true,
            "find" | "close" => s.splitting.is_some(),
            "pane-close" | "close-tab" | "quit" => s.panes.split(),
            _ => false,
        };
        if !s.settings.motion
            || !panes
                && !matches!(
                    cmd,
                    "glass"
                        | "lines"
                        | "motion"
                        | "inside"
                        | "deep"
                        | "hush"
                        | "vim"
                        | "counts"
                        | "tidy"
                        | "split"
                        | "sidebar"
                        | "compact"
                        | "soften"
                        | "tables"
                        | "pick"
                        | "filter"
                        | "larger"
                        | "smaller"
                        | "reset-size"
                )
        {
            tx.instant();
        } else if panes {
            tx.animated()
        }
        if let Err(e) = s.dispatch(&action, tx) {
            s.error = e.to_string()
        }
        changed = true
    }
    s.came_beside();
    changed |= s.settle_cell(tx) | s.rest_in_cell(true);
    // A click on a list marker or an arrow key can leave the cursor inside it.
    if s.cell.is_none() && s.model.page == "editor" && s.edit.anchor == s.edit.focus && !s.reading {
        let i = s.edit.focus;
        let mut to = i.max(crate::editor::lead(&s.edit.text, i));
        // In Normal mode it sits on a letter, not after the last one.
        if s.settings.vim
            && s.vim.mode() == vim::Mode::Normal
            && s.edit.text[to..].chars().next().is_none_or(|c| c == '\n')
        {
            let start = s.edit.text[..to].rfind('\n').map_or(0, |x| x + 1);
            let start = start.max(crate::editor::lead(&s.edit.text, to));
            use unicode_segmentation::UnicodeSegmentation;
            if let Some(g) = s.edit.text[start..to].graphemes(true).next_back() {
                to -= g.len()
            }
        }
        to = s.off_bar(s.off_picture(to));
        if to != i {
            s.edit.set_caret(to);
            changed = true
        }
    }
    // A picture shown as text goes back to being a picture once the cursor leaves it.
    if let Some(from) = s.raw {
        let (a, b) = crate::editor::line_at(&s.edit.text, s.edit.focus);
        if s.model.page != "editor" || !(a..=b).contains(&from) {
            s.raw = None;
            changed = true
        }
    }
    if !s.titling {
        s.reset_title()
    }
    // Buttons and empty margins take the keyboard when clicked. Hand it back to the page.
    let own = s.cell.as_ref().map(crate::grid::Cell::key);
    match s.wants_focus().filter(|_| s.framing.is_none()) {
        Some(key)
            if (key == "editor" || Some(&*key) == own.as_deref())
                && tx.focused() == Some("title")
                && s.named_by_file() => {}
        Some(key) if tx.focused() != Some(&*key) => tx.focus_when_shown(key, false),
        None if (s.panel.is_empty() || s.recording)
            && s.error.is_empty()
            && tx.focused().is_some() =>
        {
            tx.blur()
        }
        _ => {}
    }
    changed
}
/// Match `q` against a name the way fzf does. Letters score for starting a word or following one
/// another, and a match made mostly of stray letters is no match.
pub fn fuzzy(title: &str, q: &str) -> Option<(i32, Vec<[usize; 2]>)> {
    let mut hits = Vec::new();
    let mut score = 0;
    for word in q.split_whitespace() {
        let (points, found) = fuzzy_word(title, word)?;
        score += points;
        hits.extend(found)
    }
    hits.sort_unstable();
    hits.dedup();
    // Prefer shorter titles when the letters fit equally well.
    Some((score * 4 - title.len().min(200) as i32 / 4, hits))
}
fn fuzzy_word(title: &str, word: &str) -> Option<(i32, Vec<[usize; 2]>)> {
    const NO: i32 = i32::MIN / 4;
    let letters: Vec<(usize, char)> = title.char_indices().take(200).collect();
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let starts = |i: usize| {
        i == 0 || {
            let (before, here) = (letters[i - 1].1, letters[i].1);
            !before.is_alphanumeric() || before.is_lowercase() && here.is_uppercase()
        }
    };
    let n = letters.len();
    let want: Vec<char> = word.chars().map(low).collect();
    // best[j][i]: the best score with letter j of the query on letter i of the title.
    let mut best = vec![vec![(NO, 0usize); n]; want.len()];
    for (j, w) in want.iter().enumerate() {
        let mut far = (NO, 0);
        for i in 0..n {
            // Two gap letters cost a point, so the nearer of two equal matches wins.
            if j > 0 && i >= 2 && best[j - 1][i - 2].0 > NO {
                far = far.max((best[j - 1][i - 2].0 * 2 + i as i32 - 2, i - 2))
            }
            if low(letters[i].1) != *w {
                continue;
            }
            let start = starts(i);
            best[j][i] = if j == 0 {
                (
                    if i == 0 {
                        34
                    } else if start {
                        25
                    } else {
                        -5
                    },
                    0,
                )
            } else {
                let near = if i > 0 && best[j - 1][i - 1].0 > NO {
                    (best[j - 1][i - 1].0 + 30, i - 1)
                } else {
                    (NO, 0)
                };
                let jump = if far.0 > NO {
                    (
                        (far.0 - i as i32 + 1) / 2 + if start { 25 } else { -15 },
                        far.1,
                    )
                } else {
                    (NO, 0)
                };
                near.max(jump)
            }
        }
    }
    let row = best.last()?;
    let mut i = (0..n).max_by_key(|i| (row[*i].0, std::cmp::Reverse(*i)))?;
    let score = row[i].0;
    let floor = if want.len() == 1 {
        -100
    } else {
        8 * want.len() as i32
    };
    if score < floor {
        return None;
    }
    let mut hits = Vec::new();
    for j in (0..want.len()).rev() {
        let (at, c) = letters[i];
        hits.push([at, at + c.len_utf8()]);
        i = best[j][i].1
    }
    hits.reverse();
    Some((score, hits))
}
/// The first line of a note that holds the query, cut to fit a row, with the match marked. Where a
/// picture's file is isn't something the note says, but its caption is.
fn inside(content: &str, re: &regex::Regex) -> Option<(String, Vec<[usize; 2]>)> {
    let mut from = 0;
    while let Some(m) = re.find_at(content, from) {
        let (a, b) = around(content, m.range());
        if !content[a..b].contains("![") {
            return Some(excerpt(content, m.range()));
        }
        let line = pictures::worded(&content[a..b], |_| String::new());
        if let Some(m) = re.find(&line) {
            return Some(excerpt(&line, m.range()));
        }
        from = b.max(m.end() + 1);
        if from > content.len() {
            break;
        }
    }
    None
}
/// The start and the end of the lines this is in.
fn around(content: &str, m: std::ops::Range<usize>) -> (usize, usize) {
    (
        content[..m.start].rfind('\n').map_or(0, |x| x + 1),
        content[m.end..]
            .find('\n')
            .map_or(content.len(), |x| m.end + x),
    )
}
fn excerpt(content: &str, m: std::ops::Range<usize>) -> (String, Vec<[usize; 2]>) {
    let (a, b) = around(content, m.clone());
    let from = content.floor_char_boundary(m.start.saturating_sub(14).max(a));
    let from = if from > a {
        content[from..m.start]
            .find(' ')
            .map_or(from, |x| from + x + 1)
    } else {
        a + content[a..m.start].len() - content[a..m.start].trim_start().len()
    };
    let to = content.ceil_char_boundary((m.end + 160).min(b));
    let lead = if from > a { "…" } else { "" };
    let at = m.start - from + lead.len();
    (
        format!("{lead}{}", &content[from..to]),
        vec![[at, at + m.len()]],
    )
}
/// Several words that are all in a note, though not next to each other: the line with the first.
fn scattered(content: &str, words: &[regex::Regex]) -> Option<(String, Vec<[usize; 2]>)> {
    let [first, rest @ ..] = words else {
        return None;
    };
    // The cheap question first. One word was looked for already.
    if rest.is_empty() || !words.iter().all(|re| re.is_match(content)) {
        return None;
    }
    let found = inside(content, first)?;
    rest.iter()
        .all(|re| inside(content, re).is_some())
        .then_some(found)
}
pub const COMMANDS: &[(&str, &str)] = &[
    ("home", "Home"),
    ("new", "New note"),
    ("mkdir", "New folder"),
    ("launch", "Open anything"),
    ("here", "Open a note in this tab"),
    ("today", "Today’s note"),
    ("outline", "Headings in this note"),
    ("links", "Notes that link here"),
    ("pane-right", "Split to the right"),
    ("pane-down", "Split below"),
    ("pane-full", "Fill the window with this pane"),
    ("pane-wider", "Make this pane wider"),
    ("pane-narrower", "Make this pane narrower"),
    ("pane-taller", "Make this pane taller"),
    ("pane-shorter", "Make this pane shorter"),
    ("pane-even", "Make all panes the same size"),
    ("pane-close", "Close pane"),
    ("theme", "Change theme"),
    ("font", "Change font"),
    ("folder", "Folders"),
    ("delete-folder", "Delete a folder"),
    ("banner-menu", "Banner on this page"),
    ("banner", "Change home’s banner"),
    ("no-banner", "Remove home’s banner"),
    ("note-banner", "Change this note’s banner"),
    ("no-note-banner", "Remove this note’s banner"),
    ("frame", "Move or resize the banner"),
    ("zoom-in", "Zoom in"),
    ("zoom-out", "Zoom out"),
    ("zoom-reset", "Actual size"),
    ("larger", "Larger note text"),
    ("smaller", "Smaller note text"),
    ("deep", "Search inside notes"),
    ("near", "Search this note’s folder"),
    ("close-tab", "Close tab"),
    ("only-tab", "Close other tabs"),
    ("next-tab", "Next tab"),
    ("prev-tab", "Previous tab"),
    ("blocks", "Insert a block"),
    ("progress", "Insert a progress bar"),
    ("table", "Insert a table"),
    ("tables", "Toggle tables as text while writing"),
    ("row-under", "Table: row below"),
    ("row-over", "Table: row above"),
    ("row-up", "Table: move row up"),
    ("row-down", "Table: move row down"),
    ("row-delete", "Table: delete row"),
    ("column-done", "Table: Done column"),
    ("column-after", "Table: column to the right"),
    ("column-left", "Table: move column left"),
    ("column-right", "Table: move column right"),
    ("column-align", "Table: align column"),
    ("column-delete", "Table: delete column"),
    ("checkbox", "Turn line into a checkbox"),
    ("task", "Tick the checkbox"),
    ("save", "Save now"),
    ("format", "Format this note"),
    ("tidy", "Toggle formatting on save"),
    ("art", "Toggle art behind notes"),
    ("home-art", "Toggle the banner on home"),
    ("weather", "Toggle weather on home"),
    ("blink", "Toggle the blinking cursor"),
    ("motion", "Toggle animations"),
    ("hush", "Only the page"),
    ("visual", "Pick several notes"),
    ("compact", "Toggle the compact page"),
    ("dates", "Toggle dates on home"),
    ("soften", "Toggle soft paragraphs"),
    ("view", "Enlarge the picture"),
    ("crop", "Crop the picture"),
    ("rotate", "Rotate the picture"),
    ("flip", "Flip the picture"),
    ("markup", "Mark up the picture"),
    ("caption", "Caption the picture"),
    ("border", "Border around the picture"),
    ("borders", "Toggle borders around all pictures"),
    ("dim", "Dim the picture"),
    ("picture-text", "Show the picture’s text"),
    ("copy-picture", "Copy the picture as shown"),
    ("save-picture", "Save the picture as shown"),
    ("join", "Put the next picture beside this one"),
    ("part", "Give the picture its own line"),
    ("align-left", "Picture to the left"),
    ("align-center", "Picture to the centre"),
    ("align-right", "Picture to the right"),
    ("copy-code", "Copy the code block"),
    ("share", "Share this note as a picture"),
    ("update", "Check for updates"),
    ("sidebar", "Toggle sidebar"),
    ("capture", "Quick capture"),
    ("reading", "Toggle reading mode"),
    ("vim", "Toggle Vim"),
    ("keymaps", "Your keymaps"),
    ("vault", "Open vault"),
    ("glass", "Toggle glass"),
    ("lines", "Toggle line numbers"),
    ("relative", "Toggle relative line numbers"),
    ("fold", "Fold or unfold here"),
    ("fold-all", "Fold or unfold everything"),
    ("head-tone", "Next heading colour"),
    ("bold-tone", "Next colour for bold"),
    ("italic-tone", "Next colour for italics"),
    ("keys", "Keyboard shortcuts"),
    ("more", "Settings"),
];
/// A command as a line of a list of notes.
fn command((cmd, name): &(&str, &str)) -> Note {
    Note {
        id: format!(":{cmd}"),
        title: name.to_string(),
        folder: "Command".into(),
        ..Default::default()
    }
}
/// Whether a note begins with a heading that is its name, as far as a file name can hold one.
pub fn heads(n: &Note, src: &str) -> bool {
    let first = src.lines().next().unwrap_or("");
    if !first.starts_with("# ") {
        return false;
    }
    let heading = vault::plain(first);
    if heading.is_empty() {
        return true;
    }
    let (heading, name) = (vault::clean(&heading), n.title.trim());
    let same = |a: &str| a.trim().to_lowercase() == heading.trim().to_lowercase();
    // "Name 2" is what the second "Name" in a folder is called.
    same(name)
        || name
            .rsplit_once(' ')
            .is_some_and(|(a, d)| d.parse::<u32>().is_ok() && same(a))
}
/// What a new note begins with. A name it was given stays the name of its file, and the page is empty.
pub fn first(name: &str) -> String {
    if name.trim().is_empty() {
        "# \n\n".into()
    } else {
        String::new()
    }
}
/// Move something to the system's Trash.
#[cfg(not(test))]
fn bin_it(path: &std::path::Path) -> std::io::Result<()> {
    trash::delete(path).map_err(std::io::Error::other)
}
/// Tests leave the real one alone.
#[cfg(test)]
fn bin_it(path: &std::path::Path) -> std::io::Result<()> {
    assert!(path.starts_with(std::env::temp_dir().canonicalize()?));
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}
/// The folder a folder is in.
pub fn parent(folder: &str) -> &str {
    folder.rsplit_once('/').map_or("", |x| x.0)
}
impl State {
    /// The folders in sight on home: one folder and what is right inside it. That is the open folder,
    /// or the one around it when the open one holds no others.
    pub fn rail(&self) -> (&str, Vec<&str>) {
        let of = |base: &str| -> Vec<&str> {
            self.library
                .folders
                .iter()
                .map(String::as_str)
                .filter(|f| !f.is_empty() && parent(f) == base)
                .collect()
        };
        let open = self.model.folder.as_str();
        let inner = of(open);
        if inner.is_empty() && !open.is_empty() {
            return (parent(open), of(parent(open)));
        }
        (open, inner)
    }
    pub fn open_files(&mut self, paths: &[PathBuf], tx: &mut Tx) {
        if self.demo || !self.flush() {
            return;
        }
        let Some(path) = paths.iter().find(|p| vault::is_note(p)) else {
            return;
        };
        let Some(dir) = path.parent() else { return };
        let outside = !path.starts_with(&self.settings.root);
        match vault::read(if outside { dir } else { &self.settings.root }, path) {
            Ok(n) => {
                if outside {
                    self.switch_root(dir.into())
                }
                self.open(n);
                self.goto("editor", tx)
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    /// Bring the window up again, for a later launch.
    pub fn come_back(&self) {
        if let Some(h) = &self.handle {
            h.open()
        }
    }
    pub fn connect(&mut self, h: rune::AppHandle<State>) {
        self.handle = Some(h);
        self.watch_updates()
    }
    pub fn quick_capture(&mut self, tx: &mut Tx) {
        if self.setting_up() || self.show_jot() {
            return;
        }
        self.panel = "capture".into();
        tx.focus("capture", false)
    }
    pub(crate) fn switch_root(&mut self, path: PathBuf) {
        if !path.is_dir() {
            if path == self.settings.root {
                self.missing()
            } else {
                self.error = format!("{} isn’t a folder Hush can open.", path.display())
            }
            return;
        }
        self.last_write = None;
        self.settings.root = path;
        self.current = None;
        self.tabs.clear();
        self.tab = 0;
        self.panes = Default::default();
        self.trail.clear();
        self.here = false;
        self.launch = false;
        self.found.clear();
        self.finding = false;
        self.model.folder.clear();
        self.only = None;
        self.library = Library::default();
        self.model.page = "all".into();
        self.loading = true;
        if let Some(wake) = self.wake.clone() {
            self.monitor = Some(vault::Monitor::start(self.settings.root.clone(), wake));
            self.watch_keymaps()
        }
        self.refresh()
    }
    fn chosen(&self) -> Option<&Note> {
        self.selected.and_then(|i| self.model.notes.get(i))
    }
    pub fn refresh(&mut self) {
        self.index();
        self.load_banners();
        // The small window lists what was left last, so two notes are a key apart.
        let launch = self.launch && self.model.page == "finder";
        let here = launch || self.here && self.model.page == "finder";
        let mine = self.current.as_ref().map(|n| n.id.clone());
        // From home the note last open is one of those that were left, and the latest.
        let away = self.base() != "editor";
        let left = |id: &str| match mine.as_deref() {
            Some(open) if away && open == id => Some(usize::MAX),
            _ => self.trail.iter().rposition(|x| x == id),
        };
        let m = &mut self.model;
        m.preview = self.settings.preview;
        let pins = self.settings.pins.get(&self.settings.root);
        let pinned = |id: &str| pins.is_some_and(|set| set.contains(id));
        m.pinned = self.current.as_ref().is_some_and(|n| pinned(&n.id));
        m.notes.clear();
        self.selected = None;
        if m.page == "editor" {
            return;
        }
        let finder = m.page == "finder";
        let q = if finder || self.finding {
            m.query.trim().to_lowercase()
        } else {
            String::new()
        };
        if let Some(term) = q.strip_prefix('>') {
            m.notes = COMMANDS
                .iter()
                .filter(|(_, name)| name.to_lowercase().contains(term.trim()))
                .map(command)
                .collect()
        } else {
            let mut found = Vec::new();
            let plain = |words: &str| {
                regex::RegexBuilder::new(&regex::escape(words))
                    .case_insensitive(true)
                    .build()
                    .ok()
            };
            let text = (self.deep && q.chars().count() > 1)
                .then(|| plain(&q))
                .flatten();
            let words: Vec<_> = match text {
                Some(_) => q.split_whitespace().filter_map(plain).collect(),
                None => vec![],
            };
            for n in &self.library.notes {
                if here && !away && Some(&n.id) == mine.as_ref() {
                    continue;
                }
                if finder
                    && let Some(at) = &self.within
                    && !std::path::Path::new(&n.folder).starts_with(at)
                {
                    continue;
                }
                if !finder
                    && !m.folder.is_empty()
                    && !std::path::Path::new(&n.folder).starts_with(&m.folder)
                {
                    continue;
                }
                if !finder
                    && !self.finding
                    && self.only.is_some_and(|day| n.days().all(|d| d != day))
                {
                    continue;
                }
                let mut line = None;
                let (score, hits) = if q.is_empty() {
                    (0, vec![])
                } else {
                    // Names answer to letters in order. When text counts too, they have to hold the
                    // words themselves, or stray letters would bury the notes that do.
                    line = text.as_ref().and_then(|re| {
                        inside(&n.content, re).or_else(|| scattered(&n.content, &words))
                    });
                    let title = n.title.to_lowercase();
                    let named = text.is_none() || q.split_whitespace().all(|w| title.contains(w));
                    match named.then(|| fuzzy(&n.title, &q)).flatten() {
                        Some(found) => found,
                        None if line.is_some() => (i32::MIN, vec![]),
                        None => continue,
                    }
                };
                found.push((n, score, hits, pinned(&n.id), line));
            }
            found.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| {
                        if finder {
                            std::cmp::Ordering::Equal
                        } else {
                            b.3.cmp(&a.3)
                        }
                    })
                    .then_with(|| {
                        if here {
                            left(&b.0.id).cmp(&left(&a.0.id))
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    })
                    .then(b.0.modified.cmp(&a.0.modified))
                    .then(a.0.id.cmp(&b.0.id))
            });
            m.notes = found
                .into_iter()
                .map(|(n, _, hits, pin, line)| {
                    let mut n = n.clone();
                    n.hits = hits;
                    n.pinned = pin;
                    if let Some((line, marks)) = line {
                        n.line = line;
                        n.marks = marks
                    }
                    if !q.is_empty() {
                        n.group = "Results".into()
                    } else if pin {
                        n.group = "Pinned".into()
                    }
                    n
                })
                .collect();
            // Commands come after the notes, and only for what is typed.
            if launch && !q.is_empty() {
                let words: Vec<_> = q.split_whitespace().collect();
                let fits = |name: &str| {
                    let name = name.to_lowercase();
                    words
                        .iter()
                        .all(|w| name.split_whitespace().any(|x| x.starts_with(w)))
                };
                let some = COMMANDS.iter().filter(|(cmd, _)| *cmd != "launch");
                m.notes
                    .extend(some.filter(|(_, name)| fits(name)).take(6).map(command))
            }
        }
        if m.notes.is_empty() && !finder && !self.finding && !self.loading {
            self.quip = crate::lists::quip(&if self.demo {
                Default::default()
            } else {
                crate::lists::look_inside(&self.settings.root.join(&self.model.folder))
            });
            // An empty folder is where a theme gets to say something.
            if let [title, line] = &self.theme().quip[..]
                && self.quip.0 == "No notes here."
            {
                self.quip = (title.clone(), line.clone())
            }
        }
        let m = &mut self.model;
        // Only notes in sight stay picked.
        if let Some(marked) = &mut self.marked {
            marked.retain(|id| m.notes.iter().any(|n| n.id == *id))
        }
        if (finder || self.finding) && !m.notes.is_empty() {
            self.selected = Some(0)
        } else if !m.notes.is_empty() {
            // Keep a cursor in All notes, on the note just closed when there is one.
            let id = self.current.as_ref().map(|n| n.id.as_str());
            self.selected = Some(
                m.notes
                    .iter()
                    .position(|n| Some(n.id.as_str()) == id)
                    .unwrap_or(0),
            )
        }
    }
    pub fn notify(&mut self, msg: impl Into<String>, tx: &mut Tx) {
        let due = tx.clock() + 2.2;
        self.toast = Some((airy(&msg.into()), due));
        tx.wake_at(due)
    }
    /// Normal mode's block is drawn by the page and not by the system, so it blinks here: solid while
    /// it moves, then in step with the other carets, and at rest after a minute. Returns whether the
    /// window needs drawing again.
    fn blink(&mut self, now: f64, tx: &mut Tx) -> bool {
        const HALF: f64 = 0.53;
        // In a table it is the cell's.
        let at = self
            .cell
            .as_ref()
            .map_or(0, |c| c.edit.focus + c.edit.anchor);
        let seen = (self.edit.focus + at, self.edit.text.len());
        if (self.stirred.1, self.stirred.2) != seen {
            self.stirred = (now, seen.0, seen.1)
        }
        let block =
            self.settings.vim && matches!(self.vim.mode(), vim::Mode::Normal | vim::Mode::Command);
        let since = now - self.stirred.0;
        let on = self.settings.blink
            && self.settings.motion
            && !self.demo
            && block
            && self.model.page == "editor"
            && self.panel.is_empty()
            && !self.reading
            && self.easel.front.get()
            && since < 60.;
        let half = (since / HALF) as u64;
        if on {
            tx.wake_at(self.stirred.0 + (half + 1) as f64 * HALF + 0.001)
        }
        let dark = on && half % 2 == 1;
        std::mem::replace(&mut self.dark, dark) != dark
    }
    pub fn persist(&mut self) {
        if !self.demo
            && let Err(e) = self.settings.persist()
        {
            self.error = e.to_string()
        }
    }
    pub fn changed(&mut self, tx: &mut Tx) {
        self.touched = true;
        self.check_folds();
        let due = tx.clock() + 0.35;
        self.dirty = Some(due);
        tx.wake_at(due)
    }
    pub fn flush(&mut self) -> bool {
        if self.dirty.is_none() {
            return true;
        }
        let Some(note) = self.current.as_mut() else {
            return false;
        };
        if !self.demo
            && let Err(e) = vault::write(
                &self.settings.root,
                &note.id,
                &note.content,
                &self.edit.text,
            )
        {
            self.error = format!("Save failed. {e}");
            return false;
        }
        self.last_write = Some(std::time::Instant::now());
        note.refresh(Arc::from(self.edit.text.as_str()), SystemTime::now());
        if let Some(stored) = self.library.notes.iter_mut().find(|n| n.id == note.id) {
            *stored = note.clone()
        }
        self.dirty = None;
        self.error.clear();
        self.load_images();
        // Once the title line is done, a new note takes its name from it.
        let at = self.edit.focus.min(self.edit.text.len());
        if self.edit.text[..self.edit.text.floor_char_boundary(at)].contains('\n') {
            self.retitle()
        }
        true
    }
    /// Rename a note created this session after its first line, or Untitled.
    fn retitle(&mut self) {
        let Some(n) = self.current.clone() else {
            return;
        };
        if self.demo || self.auto.as_deref() != Some(n.id.as_str()) {
            return;
        }
        let first = self
            .edit
            .text
            .lines()
            .map(vault::plain)
            .find(|l| !l.is_empty());
        let name = vault::clean(first.as_deref().unwrap_or(""));
        let stem = std::path::Path::new(&n.id)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        // "Name 2" already belongs to "Name".
        let base = stem
            .rsplit_once(' ')
            .filter(|(_, d)| d.parse::<u32>().is_ok())
            .map_or(stem.as_str(), |(b, _)| b);
        if base == name {
            return;
        }
        match vault::retitle(&self.settings.root, &n.id, &name) {
            Ok(renamed) => {
                let old = n.id.clone();
                self.moved(&old, &renamed.id);
                self.library.notes.retain(|x| x.id != old);
                self.library.notes.push(renamed.clone());
                self.auto = Some(renamed.id.clone());
                self.current = Some(renamed);
                self.last_write = Some(std::time::Instant::now());
            }
            Err(e) => self.error = format!("Rename failed. {e}"),
        }
    }
    /// Carry everything kept under a note's old name over to its new one.
    fn moved(&mut self, old: &str, new: &str) {
        let root = self.settings.root.clone();
        if let Some(pins) = self.settings.pins.get_mut(&root)
            && pins.remove(old)
        {
            pins.insert(new.to_owned());
        }
        let (from, to) = (self.note_key(old), self.note_key(new));
        if let Some(b) = self.settings.banners.remove(&from) {
            self.settings.banners.insert(to.clone(), b);
        }
        if let Some(f) = self.settings.frames.remove(&from) {
            self.settings.frames.insert(to, f);
        }
        for pane in self.panes.cols.iter_mut().flatten() {
            if pane.note == old {
                pane.note = new.to_owned()
            }
        }
        self.move_folds(old, new);
        for id in self.trail.iter_mut().filter(|id| *id == old) {
            *id = new.to_owned()
        }
        self.persist()
    }
    /// Show a note in its own tab, going back to that tab when it is already open.
    pub(crate) fn open(&mut self, n: Note) {
        let here = std::mem::take(&mut self.here) && self.current.is_some();
        self.park();
        let at = self.tabs.iter().position(|t| t.note.id == n.id);
        match at {
            Some(i) => {
                if self.tabs[i].note.content != n.content {
                    self.tabs[i] = Tab::new(n)
                }
                self.tab = i
            }
            // In place of the note that was there, unless another pane still shows it.
            None if here && !self.shared(self.tab) => self.tabs[self.tab] = Tab::new(n),
            None => {
                let i = if self.tabs.is_empty() {
                    0
                } else {
                    self.tab + 1
                };
                self.tabs.insert(i, Tab::new(n));
                self.tab = i
            }
        }
        self.take_tab()
    }
    /// Whether the note in a tab is in more than one pane.
    fn shared(&self, tab: usize) -> bool {
        let id = &self.tabs[tab].note.id;
        let panes = self.panes.cols.iter().flatten();
        panes.filter(|p| p.note == *id).count() > 1
    }
    /// Put the note on screen back into its tab.
    fn park(&mut self) {
        if let Err(e) = self.commit_title() {
            self.error = e.to_string()
        }
        let Some(note) = self.current.take() else {
            return;
        };
        self.auto = None;
        self.trail.retain(|id| *id != note.id);
        self.trail.push(note.id.clone());
        if self.trail.len() > 40 {
            self.trail.remove(0);
        }
        if let Some(t) = self.tabs.get_mut(self.tab) {
            *t = Tab {
                note,
                edit: std::mem::take(&mut self.edit),
                reading: self.reading,
            }
        }
    }
    fn take_tab(&mut self) {
        let Some(t) = self.tabs.get_mut(self.tab) else {
            return;
        };
        self.edit = std::mem::take(&mut t.edit);
        self.reading = t.reading;
        self.touched = false;
        self.current = Some(t.note.clone());
        self.vim.reset(self.settings.vim);
        self.vim.leave_note();
        self.reset_title();
        self.raw = None;
        self.cropping = None;
        self.naming = None;
        self.put_down();
        self.check_panes();
        self.load_images();
        self.load_banners()
    }
    pub(crate) fn show_tab(&mut self, i: usize, tx: &mut Tx) {
        if i >= self.tabs.len() || !self.flush() {
            return;
        }
        if self.current.is_none() || i != self.tab {
            self.retitle();
            self.park();
            self.tab = i;
            self.take_tab()
        }
        self.goto("editor", tx)
    }
    fn close_tab(&mut self, i: usize, tx: &mut Tx) {
        if i >= self.tabs.len() || !self.flush() {
            return;
        }
        let open = i == self.tab && self.current.is_some();
        if open {
            self.retitle();
            self.drop_current()
        } else {
            self.tabs.remove(i);
            if i < self.tab {
                self.tab -= 1
            }
        }
        if open && self.model.page == "editor" {
            if self.tabs.is_empty() {
                self.goto("all", tx)
            } else {
                self.take_tab();
                self.goto("editor", tx)
            }
        } else {
            self.tab = self.tab.min(self.tabs.len().saturating_sub(1));
            self.check_panes();
            self.refresh()
        }
    }
    /// Forget the open note and its tab, leaving its text in the editor to restore.
    fn drop_current(&mut self) {
        if self.current.take().is_some() && self.tab < self.tabs.len() {
            self.tabs.remove(self.tab);
        }
        self.tab = self.tab.min(self.tabs.len().saturating_sub(1));
        self.auto = None;
        self.dirty = None
    }
    /// After a scan: drop tabs whose files are gone and refresh ones edited elsewhere.
    pub(crate) fn check_tabs(&mut self) {
        let live = self.current.is_some().then_some(self.tab);
        for i in (0..self.tabs.len()).rev() {
            if live == Some(i) {
                continue;
            }
            match self
                .library
                .notes
                .iter()
                .find(|n| n.id == self.tabs[i].note.id)
            {
                Some(n) if n.content != self.tabs[i].note.content => {
                    self.tabs[i] = Tab::new(n.clone())
                }
                Some(_) => {}
                None => {
                    self.tabs.remove(i);
                    if i < self.tab {
                        self.tab -= 1
                    }
                }
            }
        }
        self.tab = self.tab.min(self.tabs.len().saturating_sub(1));
        self.check_panes()
    }
    /// The note in a tab.
    pub(crate) fn tab_note(&self, i: usize) -> &Note {
        match &self.current {
            Some(n) if i == self.tab => n,
            _ => &self.tabs[i].note,
        }
    }
    /// Whether the header shows the file name, because the top heading doesn't.
    pub fn named_by_file(&self) -> bool {
        self.model.page == "editor" && !self.reading
    }
    /// Put the open note's name back in the header.
    fn reset_title(&mut self) {
        self.titling = false;
        let name = self.current.as_ref().map_or("", |n| n.title.as_str());
        if self.title.text != name {
            self.title = TextEdit::new(name)
        }
    }
    /// Rename the file after what was typed in the header.
    pub fn commit_title(&mut self) -> std::io::Result<()> {
        if !std::mem::take(&mut self.titling) {
            return Ok(());
        }
        let name = self.title.text.trim().to_owned();
        let same = self.current.as_ref().is_none_or(|n| n.title == name);
        let done = if name.is_empty() || same || !self.flush() {
            Ok(())
        } else {
            let id = self
                .current
                .as_ref()
                .map_or(String::new(), |n| n.id.clone());
            self.rename_note(&id, &name).map(|_| ())
        };
        self.reset_title();
        done
    }
    /// Give a note's file another name, wherever the note is open. Returns its new id.
    fn rename_note(&mut self, id: &str, name: &str) -> std::io::Result<String> {
        let live = self.current.as_ref().is_some_and(|n| n.id == id);
        if self.demo {
            if let Some(n) = self.current.as_mut().filter(|_| live) {
                n.title = name.into()
            }
            return Ok(id.into());
        }
        let root = self.settings.root.clone();
        let renamed = vault::rename(&root, id, name).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                std::io::Error::other(format!("There is already a note called “{name}” here."))
            } else {
                e
            }
        })?;
        self.moved(id, &renamed.id);
        self.library.notes.retain(|x| x.id != id);
        self.library.notes.push(renamed.clone());
        for t in self.tabs.iter_mut().filter(|t| t.note.id == id) {
            t.note = renamed.clone()
        }
        let new = renamed.id.clone();
        if live {
            self.auto = None;
            self.current = Some(renamed)
        }
        self.last_write = Some(std::time::Instant::now());
        self.refresh();
        Ok(new)
    }
    /// The field that takes typing on the page as it stands.
    fn wants_focus(&self) -> Option<std::borrow::Cow<'static, str>> {
        let page = self.model.page == "editor" && self.panel.is_empty() && self.error.is_empty();
        if page && self.viewing.is_none() && !self.captioning() {
            if self.value.is_some() {
                return Some("bar-value".into());
            }
            if let Some(c) = self.cell.as_ref().filter(|_| !self.reading) {
                return Some(c.key().into());
            }
        }
        self.wanted().map(Into::into)
    }
    fn wanted(&self) -> Option<&'static str> {
        if !self.error.is_empty() {
            return None;
        }
        if self.marking.as_ref().is_some_and(|m| m.writing.is_some()) {
            return Some("mark-words");
        }
        match self.panel.as_str() {
            _ if self.recording || self.catching() => None,
            "" if self.captioning() => Some("caption"),
            "" => match self.model.page.as_str() {
                "editor" if !self.reading => Some("editor"),
                "finder" => Some("query"),
                "all" if self.finding => Some("home-query"),
                _ => None,
            },
            "theme" | "font" | "blocks" => Some("pick-query"),
            "capture" => Some("capture"),
            "rename" | "new-note" | "new-folder" | "folder" | "keymaps" | "keymap" => {
                Some("prompt")
            }
            _ => None,
        }
    }
    /// Whether a caption is being written, with nothing over the page.
    fn captioning(&self) -> bool {
        self.naming.is_some()
            && self.model.page == "editor"
            && self.viewing.is_none()
            && self.cropping.is_none()
    }
    /// The folder of the note that is open under the finder.
    pub fn near_folder(&self) -> Option<&str> {
        let n = self.current.as_ref()?;
        (self.base() == "editor").then_some(n.folder.as_str())
    }
    /// How many notes the finder looks through.
    pub fn within_count(&self) -> usize {
        match &self.within {
            Some(at) => {
                let inside = |n: &&Note| std::path::Path::new(&n.folder).starts_with(at);
                self.library.notes.iter().filter(inside).count()
            }
            None => self.library.notes.len(),
        }
    }
    /// Open the web address, or the note, under the cursor.
    fn follow(&mut self, tx: &mut Tx) {
        let Some(to) = crate::editor::link_at(&self.edit.text, self.edit.focus) else {
            return self.notify("No link here", tx);
        };
        if to.contains("://") || to.starts_with("mailto:") {
            if tx.open_url(&to).is_err() {
                self.notify("That link can't be opened", tx)
            }
            return;
        }
        let name = to.trim_end_matches(".md").rsplit('/').next().unwrap_or("");
        let name = name.replace("%20", " ").to_lowercase();
        let found = self
            .library
            .notes
            .iter()
            .find(|n| n.title.to_lowercase() == name)
            .map(|n| n.id.clone());
        match found {
            Some(id) => self.action = format!("open:{id}"),
            None => self.notify(format!("No note called {to}"), tx),
        }
    }
    /// ⌘W: the open tab, or the window from home.
    pub fn close(&mut self, tx: &mut Tx) {
        if self.model.page == "editor" && self.panel.is_empty() {
            self.act("close-tab")
        } else if self.model.page == "finder" || !self.panel.is_empty() {
            self.act("close")
        } else {
            self.tidy_leaving(tx);
            if self.flush() {
                tx.close_window()
            }
        }
    }
    pub fn demo_editor(&mut self) {
        let mut n = self.library.notes[0].clone();
        n.content = format!(
            "# {}\n\nWe crossed the Kamo just as the lanterns came on. The river turned into a long ribbon of **broken orange light**, and somewhere a shop was playing *enka* far too loud.\n\n> [!tip] Tomorrow\n> Take the first train. The gates are empty before seven.\n\n## Plan\n\n- [x] Book the 6:10 train to Inari\n- [ ] Walk past the last gate before the shops open\n- [ ] Find the tofu stall in `Nishiki` market\n- Read [the shrine guide](https://example.com/inari) and [[Tokyo listening bars|the bar list]] #kyoto\n\n```python\ndef budget(days):\n    return days * 12000  # yen\n```\n\n> Leave the camera in the bag for the first hour.\n",
            n.title
        )
        .into();
        self.tabs.clear();
        self.tab = 0;
        self.open(n);
        self.model.page = "editor".into();
        self.refresh()
    }
    /// Let go of whatever was being done to a picture.
    fn put_down(&mut self) {
        self.viewing = None;
        self.marking = None;
        self.haul = None;
        self.sizing = None;
        self.row.clear()
    }
    pub(crate) fn goto(&mut self, page: &str, tx: &mut Tx) {
        if let Err(e) = self.commit_title() {
            self.error = e.to_string()
        }
        if self.model.page == "editor" && page != "editor" {
            self.retitle();
            self.auto = None;
        }
        self.panel.clear();
        self.recording = false;
        self.end_framing(true);
        self.cropping = None;
        self.put_down();
        self.marked = None;
        self.finding = false;
        if page != "finder" {
            self.model.query.clear();
            self.within = None;
            self.here = false;
            self.launch = false
        }
        self.drop_split();
        self.easy = false;
        self.model.page = page.into();
        self.refresh();
        match page {
            "editor" => tx.focus("editor", false),
            "finder" => tx.focus("query", false),
            _ => {}
        }
    }
    pub(crate) fn new_note(
        &mut self,
        folder: &str,
        name: &str,
        body: &str,
        tx: &mut Tx,
    ) -> std::io::Result<()> {
        let n = if self.demo {
            Note {
                id: vault::rel(&std::path::Path::new(folder).join(format!("{name}.md"))),
                title: name.into(),
                folder: folder.into(),
                content: body.into(),
                ..Default::default()
            }
        } else {
            vault::create(&self.settings.root, folder, name, body)?
        };
        self.last_write = Some(std::time::Instant::now());
        self.library.notes.push(n.clone());
        if self.model.page == "editor" {
            self.retitle();
        }
        // Without a name of its own it goes by its first line.
        self.auto = name.trim().is_empty().then(|| n.id.clone());
        self.open(n);
        self.model.page = "editor".into();
        self.goto("editor", tx);
        self.vim.reset(false);
        self.edit.set_caret(body.lines().next().unwrap_or("").len());
        self.edit.clear_history();
        let place = match folder {
            "" => self.vault_name(),
            folder => folder.to_owned(),
        };
        self.notify(format!("New note in {place}"), tx);
        Ok(())
    }
    /// What the delete dialog is about: a sign and a name for each note, or for the one folder.
    pub fn doomed(&self) -> Vec<(&'static Icon, String)> {
        let one = |id: &str| {
            let n = self.library.notes.iter().find(|n| n.id == id);
            (
                n.map_or(&PAGE, |n| n.kind.icon()),
                n.map_or(id.to_owned(), |n| n.title.clone()),
            )
        };
        match &self.target {
            Some((true, id)) => {
                let inside = |n: &&Note| std::path::Path::new(&n.id).starts_with(id);
                let n = self.library.notes.iter().filter(inside).count();
                let s = |n| if n == 1 { "" } else { "s" };
                let mut what = vec![(&FOLDER, format!("{id}  ·  {n} note{}", s(n)))];
                if self.others > 0 {
                    let n = self.others;
                    what.push((&PAGE, format!("and {n} other file{}", s(n))))
                }
                what
            }
            Some((false, id)) => vec![one(id)],
            None => self
                .model
                .notes
                .iter()
                .filter(|n| self.marked.as_ref().is_some_and(|m| m.contains(&n.id)))
                .map(|n| one(&n.id))
                .collect(),
        }
    }
    /// Back to the list of folders, if a folder was to be deleted from there.
    fn sort_on(&mut self, tx: &mut Tx) -> bool {
        let Some(at) = self.sorting.take() else {
            return false;
        };
        if !matches!(self.target, Some((true, _))) {
            return false;
        }
        let easy = self.easy;
        self.open_folders(tx);
        self.easy = easy;
        self.cursor = at.min(self.folder_rows().len().saturating_sub(1));
        tx.scroll_into_view(format!("fd-{}", self.cursor));
        true
    }
    /// Whether something can go to the Trash: it is inside the folder of notes, and a note is still
    /// what Hush last read.
    fn may_trash(&self, folder: bool, id: &str) -> std::io::Result<()> {
        let root = &self.settings.root;
        let path = root.join(id);
        if id.is_empty()
            || !path.exists()
            || !path.canonicalize()?.starts_with(root.canonicalize()?)
            || path.canonicalize()? == root.canonicalize()?
        {
            return Err(std::io::Error::other("Nothing to delete there"));
        }
        if !folder
            && let Some(n) = self.library.notes.iter().find(|n| n.id == id)
            && vault::read(root, &path)?.content != n.content
        {
            return Err(std::io::Error::other(format!(
                "“{}” changed on disk",
                n.title
            )));
        }
        Ok(())
    }
    /// Move a note, or a folder, to the Trash and forget it.
    fn trash(&mut self, folder: bool, id: &str) -> std::io::Result<()> {
        let root = self.settings.root.clone();
        bin_it(&root.join(id))?;
        let gone = |n: &str| {
            if folder {
                std::path::Path::new(n).starts_with(id)
            } else {
                n == id
            }
        };
        if let Some(pins) = self.settings.pins.get_mut(&root) {
            pins.retain(|p| !gone(p));
        }
        self.library.notes.retain(|x| !gone(&x.id));
        if folder {
            self.library
                .folders
                .retain(|f| !std::path::Path::new(f).starts_with(id));
            if std::path::Path::new(&self.model.folder).starts_with(id) {
                self.model.folder = parent(id).to_owned()
            }
        }
        if self.current.as_ref().is_some_and(|n| gone(&n.id)) {
            self.drop_current()
        }
        Ok(())
    }
    /// Keys of Visual mode on home. Moving about is as it always is.
    fn visual_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(marked) = &mut self.marked else {
            return false;
        };
        match (&e.key, text_key(e)) {
            (Key::Escape, _) | (_, Some("v" | "q")) => self.marked = None,
            (_, Some(" ")) | (Key::Enter, _) => {
                let Some(i) = self.selected else { return true };
                let id = self.model.notes[i].id.clone();
                if !marked.remove(&id) {
                    marked.insert(id);
                }
                // On to the next, so a run of notes is a run of taps.
                if i + 1 < self.model.notes.len() {
                    self.selected = Some(i + 1);
                    tx.scroll_into_view(format!("entry-{}", i + 1))
                }
            }
            (_, Some("a")) => {
                let all: std::collections::BTreeSet<_> =
                    self.model.notes.iter().map(|n| n.id.clone()).collect();
                *marked = if *marked == all {
                    Default::default()
                } else {
                    all
                }
            }
            (_, Some("d" | "x")) | (Key::Backspace | Key::Delete, _) => self.act("delete-marked"),
            _ => {
                // Letters with other work on home wait until the mode is over.
                return matches!(text_key(e), Some(k) if !matches!(k, "j" | "k" | "g" | "G" | "?" | "c"));
            }
        }
        tx.instant();
        true
    }
    pub fn dispatch(&mut self, action: &str, tx: &mut Tx) -> std::io::Result<()> {
        let (cmd, id) = action.split_once(':').unwrap_or((action, ""));
        self.end_caption(true, tx);
        self.end_bar(true, tx);
        if matches!(
            cmd,
            "all"
                | "home"
                | "back"
                | "new"
                | "create"
                | "open"
                | "tab"
                | "next-tab"
                | "prev-tab"
                | "quit"
                | "quit-all"
                | "close-tab"
        ) {
            self.tidy_leaving(tx)
        }
        if matches!(
            cmd,
            "all"
                | "find"
                | "new"
                | "create"
                | "open"
                | "vault"
                | "rename"
                | "delete"
                | "confirm"
                | "capture-save"
                | "quit"
                | "quit-all"
                | "close-tab"
                | "only-tab"
        ) && !self.flush()
        {
            return Ok(());
        }
        if self.setup_action(cmd, id, tx) {
            return Ok(());
        }
        match cmd {
            "sidebar" => {
                self.settings.sidebar = !self.settings.sidebar;
                self.persist();
                if self.settings.sidebar && self.size.get().0 < crate::sidebar::WINDOW {
                    self.notify("The sidebar needs a wider window", tx)
                }
            }
            "pane-right" | "pane-down" => self.choose_split(cmd == "pane-down", tx)?,
            "pane-full" => self.fill_pane(tx),
            "pane-close" => self.close_pane(tx),
            "pane-wider" | "pane-narrower" | "pane-taller" | "pane-shorter" | "pane-even" => {
                self.grow_pane(&cmd[5..], tx)
            }
            "share" | "share-copy" | "share-save" => self.share(cmd, tx),
            "share-part" => self.share_part(id),
            "share-theme" => self.share_theme(if id == "-1" { -1 } else { 1 }),
            "pane-go" => self.pane_go(id, tx),
            "pane-to" => {
                if let Ok(uid) = id.parse() {
                    self.pane_to(uid, tx)
                }
            }
            "today" => self.today(tx)?,
            "blocks" => self.open_blocks(tx),
            "block" => self.insert_block(id, tx),
            "table" => self.insert_table(tx),
            "progress" => self.insert_bar(tx),
            "tables" => {
                self.settings.tables = !self.settings.tables;
                self.persist();
                if self.model.page == "editor" && self.panel.is_empty() {
                    self.notify(
                        if self.settings.tables {
                            "Tables keep their shape while you write"
                        } else {
                            "Tables show their text while you write"
                        },
                        tx,
                    )
                }
            }
            "row-under" | "row-over" | "row-end" | "row-delete" | "row-up" | "row-down"
            | "column-after" | "column-end" | "column-done" | "column-delete" | "column-left"
            | "column-right" | "column-align"
                if self.model.page == "editor" && !self.reading =>
            {
                self.panel.clear();
                self.table_do(cmd, tx)
            }
            "outline" | "links" => self.open_list(cmd, tx),
            "goto" => {
                self.panel.clear();
                let at = id.parse::<usize>().unwrap_or(0).min(self.edit.text.len());
                let at = self.edit.text.floor_char_boundary(at);
                self.edit
                    .set_caret(crate::editor::lead(&self.edit.text, at).max(at));
                tx.focus("editor", false);
                tx.scroll_key_to("cursor", 110.)
            }
            "banner" => self.pick_banner(true, tx),
            // What can be done with the banner on screen, or a first one for the page.
            "banner-menu" => {
                if self.panel == "banner" {
                    self.panel.clear()
                } else if self.own_banner_here() {
                    self.end_framing(true);
                    self.panel = "banner".into();
                    self.cursor = 0
                } else {
                    self.pick_banner(self.base() != "editor", tx)
                }
            }
            "banner-change" => {
                self.panel.clear();
                self.pick_banner(self.base() != "editor", tx)
            }
            "banner-remove" => {
                self.panel.clear();
                self.end_framing(true);
                let home = self.base() != "editor";
                self.dispatch(if home { "no-banner" } else { "no-note-banner" }, tx)?;
                self.notify("Banner removed", tx)
            }
            "edge" => {
                let all = pictures::EDGES;
                let i = all.iter().position(|e| e.0 == self.settings.edge);
                let step = if id == "-1" { all.len() - 1 } else { 1 };
                self.settings.edge = all[(i.unwrap_or(0) + step) % all.len()].0.into();
                self.persist()
            }
            "clear" => {
                let step = if id == "-1" { -5. } else { 5. };
                self.settings.clear = (self.settings.clear + step).clamp(0., 100.);
                self.persist()
            }
            "lines" => {
                self.settings.lines = match id {
                    "on" => true,
                    "off" => false,
                    _ => !self.settings.lines,
                };
                self.persist()
            }
            "borders" => {
                self.settings.borders = !self.settings.borders;
                self.persist()
            }
            "dim-all" => {
                let now = self.settings.dim as i32 + if id == "-1" { -10 } else { 10 };
                self.settings.dim = now.clamp(0, pictures::DARKEST as i32) as u8;
                self.persist()
            }
            "relative" => {
                let on = match id {
                    "on" => true,
                    "off" => false,
                    _ => !(self.settings.lines && self.settings.relative),
                };
                self.settings.relative = on;
                // They can only be relative when they are there.
                self.settings.lines |= on;
                self.persist()
            }
            "fold" | "fold-open" | "fold-close" | "fold-all" | "folds-open" | "folds-close" => {
                self.fold(cmd, None, tx)
            }
            "fold-at" => self.fold("fold", id.parse().ok(), tx),
            "head-tone" | "bold-tone" | "italic-tone" => {
                self.set_tone(cmd, if id.is_empty() { "1" } else { id })
            }
            "indent" => {
                let step = if id == "-1" { -4. } else { 4. };
                self.settings.indent = (self.settings.indent + step).clamp(12., 64.);
                self.persist()
            }
            "note-banner" => self.pick_banner(false, tx),
            "no-banner" | "no-note-banner" => {
                let key = if cmd == "no-banner" {
                    self.settings.banner = worlds::ART.into();
                    pictures::HOME.to_owned()
                } else {
                    let Some(n) = &self.current else {
                        return Ok(());
                    };
                    let key = self.note_key(&n.id);
                    self.settings.banners.remove(&key);
                    key
                };
                self.settings.frames.remove(&key);
                self.cursor = self
                    .cursor
                    .min(crate::panels::setting_rows(self).len().saturating_sub(1));
                self.persist()
            }
            "frame" => {
                if self.banner_shown() {
                    self.begin_framing()
                } else {
                    self.panel.clear();
                    self.notify("There is no banner here to move", tx)
                }
            }
            "crop" if self.model.page == "editor" => {
                self.panel.clear();
                self.crop_picture(tx)
            }
            "view" if self.model.page == "editor" => {
                self.panel.clear();
                self.enlarge_near(tx)
            }
            "rotate" | "flip" | "markup" | "caption" | "border" | "dim" | "picture-text"
            | "join" | "part" | "copy-picture" | "save-picture" | "align-left" | "align-center"
            | "align-right"
                if self.model.page == "editor" =>
            {
                self.panel.clear();
                let Some(at) = self.meant() else {
                    self.notify("Put the cursor on a picture first", tx);
                    return Ok(());
                };
                use pictures::Side;
                match cmd {
                    "save-picture" => self.save_picture(at, tx),
                    "picture-text" => {
                        self.edit.set_caret(at);
                        self.raw = Some(at)
                    }
                    "align-left" => self.stand(at, Side::Left, tx),
                    "align-center" => self.stand(at, Side::Center, tx),
                    "align-right" => self.stand(at, Side::Right, tx),
                    _ => {
                        let key = match cmd {
                            "rotate" => "r",
                            "flip" => "f",
                            "markup" => "m",
                            "caption" => "t",
                            "border" => "b",
                            "dim" => "D",
                            "join" => "J",
                            "part" => "K",
                            _ => "y",
                        };
                        self.picture_do(key, at, tx);
                    }
                }
            }
            "update" => self.update_now(tx),
            "update-later" => self.update.card = false,
            "updates" => {
                self.settings.updates = !self.settings.updates;
                self.persist()
            }
            "copy-code" if self.model.page == "editor" => self.copy_block(tx),
            "frame-done" => self.end_framing(true),
            "record" => self.recording = !self.recording,
            "jot-pick" => self.pick_jot(tx),
            "jot-to" => {
                let all = self.jot_places();
                let i = all
                    .iter()
                    .position(|p| *p == self.settings.jot)
                    .unwrap_or(0) as isize;
                let step = if id == "-1" { -1 } else { 1 };
                let next = all[(i + step).rem_euclid(all.len() as isize) as usize].clone();
                self.set_jot(&next)
            }
            "all" => self.goto("all", tx),
            "home" => {
                self.model.folder.clear();
                self.only = None;
                self.goto("all", tx)
            }
            "commands" => {
                if self.model.page != "finder" {
                    self.previous = self.model.page.clone();
                }
                self.search = TextEdit::new(">");
                self.search.set_caret(1);
                self.model.query = ">".into();
                self.goto("finder", tx)
            }
            "close-tab" | "quit"
                if id.is_empty() && self.panes.split() && self.model.page == "editor" =>
            {
                self.close_pane(tx)
            }
            "close-tab" | "quit" => {
                if self.model.page == "editor" || !id.is_empty() {
                    let i = id.parse().unwrap_or(self.tab);
                    self.close_tab(i, tx)
                }
            }
            "quit-all" => {
                self.retitle();
                self.drop_current();
                self.tabs.clear();
                self.goto("all", tx)
            }
            "only-tab" => {
                if self.current.is_some() {
                    self.retitle();
                    let keep = self.tabs.swap_remove(self.tab);
                    self.tabs = vec![keep];
                    self.tab = 0;
                    self.check_panes()
                }
            }
            "tab" => {
                if let Ok(i) = id.parse::<usize>() {
                    let i = i.min(self.tabs.len().saturating_sub(1));
                    // While a new pane is choosing, a tab is a choice.
                    if self.splitting.is_some() {
                        let id = self.tab_note(i).id.clone();
                        return self.dispatch(&format!("open:{id}"), tx);
                    }
                    self.show_tab(i, tx)
                }
            }
            "next-tab" | "prev-tab" => {
                let n = self.tabs.len();
                if n > 0 {
                    // From home, the note last open comes first.
                    let i = if self.model.page != "editor" {
                        self.tab
                    } else if cmd == "next-tab" {
                        (self.tab + 1) % n
                    } else {
                        (self.tab + n - 1) % n
                    };
                    self.show_tab(i, tx)
                }
            }
            "say" => self.notify(id, tx),
            "follow" => self.follow(tx),
            "task" | "checkbox" => {
                if self.model.page == "editor" && !self.reading {
                    if cmd == "task" {
                        crate::editor::task(self, tx)
                    } else {
                        crate::editor::checkbox(self, tx)
                    }
                    if matches!(self.vim.mode(), vim::Mode::Visual | vim::Mode::VisualLine) {
                        self.vim.reset(self.settings.vim)
                    }
                }
            }
            "art" | "weather" | "blink" => {
                let set = &mut self.settings;
                let on = match cmd {
                    "art" => &mut set.art,
                    "weather" => &mut set.weather,
                    _ => &mut set.blink,
                };
                *on = !*on;
                self.persist()
            }
            "home-art" => {
                self.settings.banner = if self.settings.banner == worlds::NONE {
                    worlds::ART
                } else {
                    worlds::NONE
                }
                .into();
                self.persist()
            }
            "view-center" => tx.scroll_center("cursor"),
            "view-top" => tx.scroll_key_to("cursor", 110.),
            "view-bottom" => tx.scroll_key_to("cursor", 560.),
            "zoom-in" | "zoom-out" | "zoom-reset" => {
                let z = self.settings.zoom
                    + match cmd {
                        "zoom-in" => 0.1,
                        "zoom-out" => -0.1,
                        _ => 1. - self.settings.zoom,
                    };
                self.settings.zoom = ((z * 10.).round() / 10.).clamp(0.7, 1.8);
                self.persist();
                let z = (self.settings.zoom * 100.).round();
                self.notify(format!("Zoom {z}%"), tx)
            }
            "day" => self.show_day(id.parse().ok()),
            "hush" => {
                if self.model.page == "editor" {
                    self.bare = !self.bare;
                    if self.bare {
                        self.notify("Only the page   ⌘. brings the rest back", tx)
                    }
                }
            }
            "compact" => {
                self.settings.compact = !self.settings.compact;
                self.persist()
            }
            "dates" => {
                self.settings.dates = !self.settings.dates;
                self.persist()
            }
            "soften" => {
                self.settings.soften = !self.settings.soften;
                self.persist()
            }
            "motion" => {
                self.settings.motion = !self.settings.motion;
                self.persist()
            }
            // The setting is what ⌘K does. ⇧⌘K always reads the text, and switches a search over.
            "inside" => {
                self.settings.inside = !self.settings.inside;
                self.persist()
            }
            "deep" => {
                if self.model.page == "finder" || self.finding {
                    self.deep = !self.deep;
                    self.refresh()
                } else {
                    self.panel.clear();
                    self.dispatch("find", tx)?;
                    self.deep = true
                }
            }
            // Names and text, in the folder of the open note.
            "near" => match self.near_folder().map(str::to_owned) {
                Some(at) if self.model.page == "finder" => {
                    self.within = match self.within {
                        Some(_) => None,
                        None => Some(at),
                    };
                    self.refresh()
                }
                Some(at) => {
                    self.panel.clear();
                    self.within = Some(at);
                    self.dispatch("find", tx)?;
                    self.deep = true
                }
                // Home looks through its folder as it is.
                None if self.model.page == "all" && !self.finding => self.dispatch("deep", tx)?,
                None => self.dispatch("deep", tx)?,
            },
            "unfind" => {
                self.finding = false;
                self.easy = false;
                self.model.query.clear();
                self.refresh()
            }
            "reset-size" => {
                self.settings.size = 16.;
                self.persist();
                self.notify("Note text 16 pt", tx)
            }
            "restore" => {
                let text = self.edit.text.clone();
                self.panel.clear();
                self.model.folder.clear();
                self.new_note("", "Restored note", &text, tx)?
            }
            "delete-note" => {
                if let Some(n) = self.chosen() {
                    self.target = Some((false, n.id.clone()));
                    self.panel = "delete".into()
                }
            }
            "visual" => {
                if self.model.page != "all" {
                    self.goto("all", tx)
                }
                self.marked = Some(Default::default())
            }
            "unvisual" => self.marked = None,
            // A press on a row while picking.
            "mark" => {
                if let Some(marked) = &mut self.marked
                    && !marked.remove(id)
                {
                    marked.insert(id.to_owned());
                }
            }
            "delete-marked" => {
                self.target = None;
                match &self.marked {
                    Some(m) if m.is_empty() => {
                        self.notify("Nothing picked yet   space picks a note", tx)
                    }
                    Some(_) => self.panel = "delete".into(),
                    None => {}
                }
            }
            "delete-folder" => {
                let home = self.base() == "all" && self.panel != "folder";
                let id = match id {
                    "" if home => self.model.folder.clone(),
                    id => id.to_owned(),
                };
                if id.is_empty() {
                    return self.dispatch("folder", tx);
                }
                if !self.flush() {
                    return Ok(());
                }
                // What else is in there goes along, so it is said.
                let inside = |n: &&Note| std::path::Path::new(&n.id).starts_with(&id);
                let notes = self.library.notes.iter().filter(inside).count();
                self.others = if self.demo {
                    0
                } else {
                    let all = crate::lists::look_inside(&self.settings.root.join(&id)).total();
                    all.saturating_sub(notes)
                };
                // From the list of folders it goes back there, for the next one.
                self.sorting = (self.panel == "folder").then_some(self.cursor);
                self.target = Some((true, id));
                self.panel = "delete".into()
            }
            // Home searches in place. Over an open note the finder comes up.
            "find" if self.model.page == "all" && self.panel.is_empty() => {
                if self.finding && id.is_empty() {
                    return self.dispatch("unfind", tx);
                }
                self.marked = None;
                self.finding = true;
                self.deep = self.settings.inside;
                self.easy = false;
                self.search = TextEdit::new(id);
                self.search.set_caret(id.len());
                self.model.query = id.into();
                self.refresh();
                tx.scroll_to_instant("entries", 0., 0.)
            }
            // A small window over the page, for another note in this tab.
            "here" => {
                if self.base() != "editor" {
                    return self.dispatch("find", tx);
                }
                if self.here || !self.flush() {
                    return self.dispatch("close", tx);
                }
                self.panel.clear();
                self.here = true;
                self.launch = false;
                self.deep = self.settings.inside;
                if self.model.page != "finder" {
                    self.previous = "editor".into();
                    self.search = TextEdit::default();
                    self.model.query.clear()
                }
                self.goto("finder", tx)
            }
            // The same window over any page, for notes and commands alike.
            "launch" => {
                if self.launch || !self.flush() {
                    return self.dispatch("close", tx);
                }
                self.panel.clear();
                if self.model.page != "finder" {
                    self.previous = self.model.page.clone()
                }
                self.here = false;
                self.launch = true;
                self.deep = self.settings.inside;
                self.search = TextEdit::default();
                self.model.query.clear();
                self.goto("finder", tx)
            }
            "find" if self.model.page != "finder" => {
                self.deep = self.settings.inside;
                self.previous = self.model.page.clone();
                self.search = TextEdit::new(id);
                self.search.set_caret(id.len());
                self.model.query = id.into();
                self.goto("finder", tx)
            }
            "find" | "close" => {
                self.recording = false;
                if self.panel == "theme" {
                    self.apply_theme()
                }
                if !self.panel.is_empty() {
                    if self.panel == "delete" && self.sort_on(tx) {
                        return Ok(());
                    }
                    self.panel.clear();
                    if self.model.page == "editor" {
                        tx.focus("editor", false)
                    } else if self.model.page == "finder" {
                        tx.focus("query", false)
                    }
                } else {
                    let page = if self.previous == "editor" && self.current.is_some() {
                        "editor"
                    } else {
                        "all"
                    };
                    self.goto(page, tx)
                }
            }
            "open" => {
                if let Some(command) = id.strip_prefix(':')
                    && (self.launch || self.model.query.starts_with('>'))
                {
                    self.dispatch(if self.finding { "unfind" } else { "close" }, tx)?;
                    return self.dispatch(command, tx);
                }
                if let Some(n) = self.library.notes.iter().find(|n| n.id == id).cloned() {
                    self.fill_split(id);
                    if self
                        .current
                        .as_ref()
                        .is_none_or(|c| c.id != id || c.content != n.content)
                    {
                        self.retitle();
                        self.open(n)
                    }
                    self.goto("editor", tx)
                }
            }
            // Return on a search without results makes the note at once. ⌘N asks where first.
            "new" | "create" => {
                let searched = self.model.page == "finder" || self.finding;
                if searched && self.model.query.starts_with('>') {
                    return Ok(());
                }
                let title = if searched && (cmd == "create" || self.model.notes.is_empty()) {
                    self.model.query.trim().to_owned()
                } else {
                    String::new()
                };
                if cmd == "new" {
                    self.ask_place(false, &title, tx);
                    return Ok(());
                }
                // A note begun in a new pane belongs there.
                self.fill_split("new");
                let at = match self.within.take() {
                    Some(at) if searched => at,
                    _ => self.model.folder.clone(),
                };
                self.new_note(&at, &title, &first(&title), tx)?;
            }
            "mkdir" => self.ask_place(true, id, tx),
            "place-pick" => self.place_pick(id.parse().unwrap_or(0), tx)?,
            "pinNote" | "pin" => {
                let id = if cmd == "pin" {
                    self.current.as_ref().map(|n| n.id.as_str()).unwrap_or("")
                } else {
                    id
                };
                if id.is_empty() || !self.library.notes.iter().any(|n| n.id == id) {
                    return Ok(());
                }
                let id = id.to_owned();
                self.settings.pin(&id);
                self.persist();
                let on = self
                    .settings
                    .pins
                    .get(&self.settings.root)
                    .is_some_and(|p| p.contains(&id));
                self.refresh();
                self.selected = self.model.notes.iter().position(|n| n.id == id);
                self.notify(if on { "Pinned" } else { "Unpinned" }, tx)
            }
            "split" => {
                self.settings.preview = !self.settings.preview;
                self.model.preview = self.settings.preview;
                self.persist()
            }
            "save" => {
                if self.settings.tidy && self.model.page == "editor" && !self.reading {
                    self.tidy_up(tx);
                }
                self.flush();
            }
            "copy" => {
                if self
                    .current
                    .as_ref()
                    .is_some_and(|n| !self.settings.root.join(&n.folder).is_dir())
                {
                    self.model.folder.clear()
                }
                let at = self.model.folder.clone();
                self.new_note(&at, "Recovered note", &self.edit.text.clone(), tx)?;
                self.dirty = None;
                self.error.clear()
            }
            "dismiss" => self.error.clear(),
            "vault" => {
                self.panel.clear();
                self.error.clear();
                if !self.demo {
                    tx.open_folder(
                        rune::FileDialogOptions::default(),
                        |s: &mut Self, res, _| match res {
                            Ok(Some(path)) => {
                                if s.flush() {
                                    s.switch_root(path);
                                    s.persist()
                                }
                            }
                            Err(e) => s.error = e.to_string(),
                            _ => {}
                        },
                    )
                }
            }
            "capture" => self.quick_capture(tx),
            "capture-save" => {
                let body = self.capture.text.clone();
                if body.trim().is_empty() {
                    return Ok(());
                }
                self.jot(&body)?;
                self.capture = TextEdit::default();
                self.dispatch("close", tx)?
            }
            "theme" | "font" => self.open_picker(cmd),
            "font-apply" => {
                if let Some(name) = self.picked() {
                    self.settings.font = name;
                    self.persist();
                    self.dispatch("close", tx)?
                }
            }
            "theme-apply" => {
                if let Some(id) = self.picked() {
                    return self.dispatch(&format!("pick:{id}"), tx);
                }
            }
            "section" => self.cursor = crate::panels::section_start(self, id.parse().unwrap_or(0)),
            "more" | "keys" if self.panel == cmd => self.panel.clear(),
            "more" => {
                self.panel = cmd.into();
                self.cursor = 0
            }
            "folder" => self.open_folders(tx),
            "delete" => {
                if let Some(n) = &self.current {
                    self.target = Some((false, n.id.clone()));
                    self.panel = cmd.into()
                }
            }
            "keys" => self.panel = cmd.into(),
            "glass" => {
                self.settings.glass = !self.settings.glass;
                self.persist()
            }
            "back" => {
                if self.model.page == "editor" {
                    self.goto("all", tx)
                }
            }
            "top" | "bottom" => {
                if !self.model.notes.is_empty() {
                    let i = if cmd == "top" {
                        0
                    } else {
                        self.model.notes.len() - 1
                    };
                    self.selected = Some(i);
                    tx.scroll_into_view(format!("entry-{i}"))
                }
            }
            "folder-up" => {
                self.model.folder = parent(&self.model.folder).to_owned();
                self.refresh()
            }
            "next-folder" | "prev-folder" => {
                let (base, inner) = self.rail();
                let mut all = vec![base.to_owned()];
                all.extend(inner.into_iter().map(str::to_owned));
                let i = all
                    .iter()
                    .position(|f| *f == self.model.folder)
                    .unwrap_or(0) as isize;
                let d = if cmd == "next-folder" { 1 } else { -1 };
                self.model.folder = all[(i + d).rem_euclid(all.len() as isize) as usize].clone();
                self.refresh()
            }
            // The header is the file name, so it is edited right there.
            "rename" if self.named_by_file() => {
                self.panel.clear();
                self.title.set_selection(0, self.title.text.len());
                tx.focus("title", false)
            }
            "rename" | "rename-note" => {
                // From home it is the chosen note, whether or not it is open.
                let id = match cmd {
                    "rename" => self.current.as_ref(),
                    _ => self.chosen().filter(|n| !n.id.starts_with(':')),
                }
                .map(|n| n.id.clone());
                if id.is_none() {
                    return Ok(());
                }
                let name = id.as_deref().unwrap_or("");
                let name = name.rsplit('/').next().unwrap().trim_end_matches(".md");
                self.prompt = TextEdit::new(name);
                self.panel = "rename".into();
                self.target = id.map(|id| (false, id));
                self.prompt.set_selection(0, self.prompt.text.len());
                tx.focus("prompt", false)
            }
            "confirm" => {
                if self.demo {
                    self.panel.clear();
                    return Ok(());
                }
                let name = self.prompt.text.trim();
                match self.panel.as_str() {
                    "rename" if !name.is_empty() => {
                        let name = name.to_owned();
                        let Some((_, id)) = self.target.take() else {
                            self.panel.clear();
                            return Ok(());
                        };
                        let new = match self.rename_note(&id, &name) {
                            Ok(new) => new,
                            Err(e) => {
                                // The panel stays, so another name can be tried.
                                self.target = Some((false, id));
                                return Err(e);
                            }
                        };
                        if self.model.page == "editor" {
                            self.goto("editor", tx);
                            return Ok(());
                        }
                        self.panel.clear();
                        self.refresh();
                        self.selected = self.model.notes.iter().position(|n| n.id == new);
                        if let Some(i) = self.selected {
                            tx.scroll_into_view(format!("entry-{i}"))
                        }
                    }
                    "delete" => {
                        let picked = self.marked.clone().unwrap_or_default();
                        let doomed: Vec<(bool, String)> = match self.target.take() {
                            Some(one) => vec![one],
                            None => picked.into_iter().map(|id| (false, id)).collect(),
                        };
                        if doomed.is_empty() {
                            self.panel.clear();
                            return Ok(());
                        }
                        self.panel.clear();
                        // Look at all of them before the first one goes.
                        for (folder, id) in &doomed {
                            self.may_trash(*folder, id)?
                        }
                        let count = doomed.len();
                        let folder = doomed[0].0;
                        let mut failed = Ok(());
                        for (folder, id) in doomed {
                            failed = self.trash(folder, &id);
                            if failed.is_err() {
                                break;
                            }
                        }
                        self.check_tabs();
                        self.last_write = Some(std::time::Instant::now());
                        self.persist();
                        // A folder can go from beside an open note, which stays.
                        if folder && self.model.page == "editor" && self.current.is_some() {
                            self.refresh();
                            tx.focus("editor", false)
                        } else {
                            self.model.page = "all".into();
                            self.goto("all", tx)
                        }
                        failed?;
                        if folder {
                            self.target = Some((true, String::new()));
                            self.sort_on(tx);
                        }
                        self.notify(
                            match count {
                                _ if folder => format!("Folder moved to {}", bin()),
                                1 => format!("Moved to {}", bin()),
                                n => format!("{n} notes moved to {}", bin()),
                            },
                            tx,
                        )
                    }
                    _ => {}
                }
            }
            "reading" => {
                self.reading = !self.reading;
                self.panel.clear();
                if self.reading {
                    self.load_images()
                } else {
                    tx.focus("editor", false)
                }
            }
            "vim" => {
                self.settings.vim = !self.settings.vim;
                self.vim.reset(self.settings.vim);
                self.persist()
            }
            "keymaps" => self.open_keymaps(tx),
            "keymap-new" => self.bind(None, tx),
            "keymap-file" => self.edit_keymaps(tx)?,
            "keymap-pick" => self.bind_pick(id.parse().unwrap_or(0), tx),
            "keymap-edit" => self.bind(id.parse().ok(), tx),
            "open-named" => {
                let low = id.to_lowercase();
                let found = self
                    .library
                    .notes
                    .iter()
                    .find(|n| n.title.to_lowercase() == low);
                match found.map(|n| n.id.clone()) {
                    Some(id) => self.action = format!("open:{id}"),
                    None => self.notify(format!("There is no note called {id}"), tx),
                }
            }
            "undo" => {
                self.edit.undo();
                self.changed(tx)
            }
            "redo" => {
                self.edit.redo();
                self.changed(tx)
            }
            "counts" => {
                self.settings.counts = !self.settings.counts;
                self.persist()
            }
            "tidy" => {
                self.settings.tidy = !self.settings.tidy;
                self.persist()
            }
            "format" => self.format_note(tx),
            "larger" | "smaller" => {
                self.settings.size =
                    (self.settings.size + if cmd == "larger" { 1. } else { -1. }).clamp(11., 28.);
                self.persist();
                let size = self.settings.size;
                self.notify(format!("Note text {size} pt"), tx)
            }
            "pick" => {
                self.settings.theme = id.to_owned();
                self.apply_theme();
                self.persist();
                if self.panel == "theme" {
                    self.panel.clear();
                    let page = self.model.page.clone();
                    match page.as_str() {
                        "editor" => tx.focus("editor", false),
                        "finder" => tx.focus("query", false),
                        _ => {}
                    }
                }
            }
            "filter" => {
                self.model.folder = id.to_owned();
                self.goto("all", tx)
            }
            _ => {}
        }
        Ok(())
    }
}
/// Keys in the header: Return keeps the new name, Escape drops it, and both go to the text.
pub fn title_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let e = &os::settle(s, e);
    let held = e.mods.cmd || matches!(e.key, Key::Command(_));
    match e.key {
        Key::Escape => s.reset_title(),
        Key::Enter | Key::Down | Key::Tab if !e.mods.ctrl => {
            if let Err(e) = s.commit_title() {
                s.error = e.to_string()
            }
        }
        // Text styles belong to the note.
        _ if held && ['b', 'i', 'e'].iter().any(|c| e.is_command(*c)) && !e.mods.shift => {
            return true;
        }
        _ if held || e.mods.ctrl => return keys(s, e, tx),
        _ => return false,
    }
    tx.focus("editor", false);
    true
}
/// What the whole page does with a key pressed in one of its smaller fields.
pub fn note_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let busy = s.cropping.is_some() || s.viewing.is_some();
    !busy && (fill_key(s, e) || pane_key(s, e)) || keys(s, e, tx)
}
/// Keys in the note: shortcuts, then Vim, then list keys while typing.
pub fn editor_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.cell.is_some() {
        return s.cell_key(e, tx);
    }
    let done = editor_keys(s, e, tx);
    s.loose = !done && !matches!(e.key, Key::Text(_));
    if s.settle_cell(tx) {
        s.show_cell(tx)
    }
    done
}
fn editor_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.mapped(e, true, tx) {
        return true;
    }
    let e = &os::settle(s, e);
    if note_keys(s, e, tx) || s.picture_key(e, tx) || s.bar_key(e, tx) {
        return true;
    }
    // Up from the very start of the text goes to the header.
    if e.key == Key::Up
        && !e.mods.shift
        && s.edit.range().1 <= crate::editor::lead(&s.edit.text, 0)
        && s.named_by_file()
        && s.vim.pending().is_empty()
    {
        tx.focus("title", false);
        return true;
    }
    if s.settings.vim {
        let lone = s.vim.mode() == vim::Mode::Normal && s.vim.pending().is_empty();
        s.disarm_fold();
        s.show_folds();
        if vim::key(s, e, tx) {
            if lone && text_key(e) == Some("z") {
                s.arm_fold(tx)
            }
            return true;
        }
    }
    let typing = !s.settings.vim || s.vim.mode().typing();
    if typing && s.near_table(e, tx) {
        return true;
    }
    if typing && crate::editor::typing_key(&mut s.edit, e) {
        s.changed(tx);
        return true;
    }
    false
}
/// `F` lets one pane fill the window, and brings the others back. While typing it is ⇧⌘↵. On a page
/// without panes, and after a number or an operator, `F` is still Vim's.
fn fill_key(s: &mut State, e: &KeyEvent) -> bool {
    if !s.panes.split() || s.model.page != "editor" || !s.panel.is_empty() {
        return false;
    }
    let idle = s.reading
        || s.settings.vim && s.vim.mode() == vim::Mode::Normal && s.vim.pending().is_empty();
    let chord = e.key == Key::Enter && e.mods.cmd && e.mods.shift;
    if chord || idle && text_key(e) == Some("F") {
        s.act("pane-full");
        return true;
    }
    false
}
/// Moving between panes: ⌃ with h, j, k or l as in Vim, when they aren't busy typing, and ⌥⌘ with
/// the arrows at any time.
fn pane_key(s: &mut State, e: &KeyEvent) -> bool {
    if !s.panes.split() || s.model.page != "editor" || !s.panel.is_empty() {
        return false;
    }
    let typing = s.settings.vim && s.vim.mode().typing() && !s.reading;
    if e.mods.cmd && e.mods.alt && e.mods.shift {
        let how = match &e.key {
            Key::Left => "narrower",
            Key::Right => "wider",
            Key::Up => "taller",
            Key::Down => "shorter",
            _ => return false,
        };
        s.act(&format!("pane-{how}"));
        return true;
    }
    let side = match &e.key {
        Key::Left if e.mods.cmd && e.mods.alt => "left",
        Key::Right if e.mods.cmd && e.mods.alt => "right",
        Key::Up if e.mods.cmd && e.mods.alt => "up",
        Key::Down if e.mods.cmd && e.mods.alt => "down",
        Key::Text(t) if e.mods.ctrl && !e.mods.cmd && !typing => match t.as_str() {
            "h" | "\u{8}" => "left",
            "j" | "\n" => "down",
            "k" | "\u{b}" => "up",
            "l" | "\u{c}" => "right",
            _ => return false,
        },
        Key::Backspace if e.mods.ctrl && !typing => "left",
        _ => return false,
    };
    s.act(&format!("pane-go:{side}"));
    true
}
/// The lists of headings and links.
fn list_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(d) = vertical(e, true) {
        let n = s.lines.len().max(1) as isize;
        s.cursor = (s.cursor as isize + d).rem_euclid(n) as usize;
        tx.instant();
        tx.scroll_into_view(format!("line-{}", s.cursor));
        return true;
    }
    match (&e.key, text_key(e)) {
        (Key::Enter, _) | (_, Some("l" | "o")) => {
            if let Some(line) = s.lines.get(s.cursor) {
                s.action = line.act.clone()
            }
        }
        _ if e.key == Key::Escape || text_key(e) == Some("q") => s.act("close"),
        _ => return false,
    }
    true
}
pub fn text_key(e: &KeyEvent) -> Option<&str> {
    match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl && !e.mods.alt => Some(t.as_str()),
        _ => None,
    }
}
/// Up/Down plus the Vim and Emacs chords pickers accept.
pub fn vertical(e: &KeyEvent, bare_jk: bool) -> Option<isize> {
    match &e.key {
        Key::Down => Some(1),
        Key::Up => Some(-1),
        Key::Text(t) if e.mods.ctrl && (t == "j" || t == "n") => Some(1),
        Key::Text(t) if e.mods.ctrl && (t == "k" || t == "p") => Some(-1),
        Key::Text(t) if bare_jk && !e.mods.cmd && !e.mods.ctrl && t == "j" => Some(1),
        Key::Text(t) if bare_jk && !e.mods.cmd && !e.mods.ctrl && t == "k" => Some(-1),
        _ => None,
    }
}
/// Keys shared by the theme and font pickers.
fn picker_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    use crate::finder::{font_matches, theme_matches};
    let font = s.panel == "font";
    if let Some(d) = vertical(e, false) {
        let q = &s.pick_query.text;
        let len = if font {
            font_matches(q, &s.settings.font).len()
        } else {
            theme_matches(q, &s.settings.theme).len()
        };
        if len > 0 {
            s.pick = (s.pick as isize + d).rem_euclid(len as isize) as usize;
            s.preview_pick();
            tx.instant();
            tx.scroll_into_view(format!("pk-{}", s.pick));
        }
        return true;
    }
    match e.key {
        Key::Enter => s.act(if font { "font-apply" } else { "theme-apply" }),
        Key::Escape => s.act("close"),
        _ => {
            return e.is_command(if font { 'f' } else { 't' }) && e.mods.shift && {
                s.act("close");
                true
            };
        }
    }
    true
}
fn settings_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let rows = crate::panels::setting_rows(s);
    if e.key == Key::Escape || e.is_command(',') {
        s.act("close");
        return true;
    }
    if let Some(d) = vertical(e, true) {
        s.cursor = (s.cursor as isize + d).rem_euclid(rows.len() as isize) as usize;
        tx.instant();
        // The home page behind the sheet uses some of the same names.
        tx.scroll_into_view_in("sheet-more", rows[s.cursor]);
        return true;
    }
    if e.key == Key::Tab {
        let n = crate::panels::sections(s).len();
        let step = if e.mods.shift { n - 1 } else { 1 };
        s.cursor = crate::panels::section_start(s, (crate::panels::section_at(s) + step) % n);
        return true;
    }
    let row = rows.get(s.cursor).copied().unwrap_or("");
    let side = match (&e.key, text_key(e)) {
        (Key::Left, _) | (_, Some("h")) => -1,
        (Key::Right, _) | (_, Some("l")) => 1,
        _ => 0,
    };
    if side != 0 {
        match row {
            "theme" | "themes" => s.cycle_theme(side),
            "font" => s.cycle_font(side),
            "jot-to" | "edge" | "clear" | "indent" | "dim-all" | "head-tone" | "bold-tone"
            | "italic-tone" => s.act(&format!("{row}:{}", if side > 0 { 1 } else { -1 })),
            "size" => s.act(if side > 0 { "larger" } else { "smaller" }),
            "zoom" => s.act(if side > 0 { "zoom-in" } else { "zoom-out" }),
            _ => return false,
        }
        return true;
    }
    if e.key == Key::Enter || text_key(e) == Some(" ") {
        match row {
            "themes" | "size" | "zoom" | "clear" | "indent" | "dim-all" => {}
            // Return opens the folder dialog; the arrows go through the vault's own folders.
            "jot-to" => s.act("jot-pick"),
            _ => s.act(row),
        }
        return true;
    }
    false
}
/// Vim in the search field: a keymap for Escape, such as `jk`, leaves the text for the results, which then move with
/// the usual keys. `i` goes back to typing.
fn easy_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let list = if s.finding { "entry" } else { "match" };
    let half = match (&e.key, e.mods.ctrl && !e.mods.cmd) {
        (Key::Text(t), true) if t == "d" => 8,
        (Key::Text(t), true) if t == "u" => -8,
        _ => 0,
    };
    let last = s.model.notes.len().saturating_sub(1);
    let mut jump = |s: &mut State, i: usize| {
        if !s.model.notes.is_empty() {
            s.selected = Some(i);
            tx.instant();
            tx.scroll_into_view(format!("{list}-{i}"))
        }
        true
    };
    if half != 0 {
        let at = s.selected.unwrap_or(0) as isize + half;
        return jump(s, at.clamp(0, last as isize) as usize);
    }
    let Some(key) = text_key(e) else {
        return false;
    };
    if !s.easy {
        let now = tx.clock();
        let quick = s
            .last_j
            .take()
            .is_some_and(|t| now - t <= s.keymaps.quick());
        let at = s.search.focus;
        let before = s.search.text[..at].chars().next_back();
        if quick && s.keymaps.escapes(&s.search.text[..at], key) {
            s.search
                .set_selection(at - before.map_or(0, char::len_utf8), at);
            s.search.insert("");
            s.model.query = s.search.text.clone();
            s.refresh();
            s.easy = true;
            tx.instant();
            return true;
        }
        s.last_j = Some(now);
        return false;
    }
    let at = s.selected.unwrap_or(0);
    match key {
        "j" => return jump(s, if at >= last { 0 } else { at + 1 }),
        "k" => return jump(s, if at == 0 { last } else { at - 1 }),
        "g" => return jump(s, 0),
        "G" => return jump(s, last),
        "l" | "o" => s.act("open"),
        "p" => s.act("pinNote"),
        "q" => s.act(if s.finding { "unfind" } else { "close" }),
        "?" => s.act("keys"),
        "i" | "a" | "A" | "I" | "/" => s.easy = false,
        _ => {}
    }
    true
}
pub fn keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.catching() {
        return s.catch(e, tx);
    }
    if s.mapped(e, false, tx) {
        return true;
    }
    let e = &os::settle(s, e);
    let key = &e.key;
    // Letters typed on a picture are words, not shortcuts.
    if s.marking.as_ref().is_some_and(|m| m.writing.is_some()) {
        return s.mark_key(e, tx);
    }
    if s.captioning() && s.panel.is_empty() && s.error.is_empty() {
        if s.caption_key(e, tx) {
            return true;
        }
        // Letters are words. Shortcuts still work, and keep what was written.
        if !e.mods.cmd && !e.mods.ctrl && !matches!(key, Key::Command(_)) {
            return false;
        }
    }
    if s.record(e, tx)
        || s.error.is_empty()
            && (s.framing_key(e)
                || s.crop_key(e, tx)
                || s.mark_key(e, tx)
                || s.view_key(e, tx)
                || fill_key(s, e)
                || pane_key(s, e))
    {
        return true;
    }
    let shift = e.mods.shift;
    // A menu does these on a Mac.
    if !os::mac() && !shift && !e.mods.alt {
        if e.is_command('q') {
            if let Some(h) = &s.handle {
                h.request_quit()
            }
            return true;
        }
        if e.is_command('w') {
            s.close(tx);
            return true;
        }
    }
    if !s.error.is_empty() {
        match key {
            Key::Escape => s.act("dismiss"),
            // Return takes the filled button.
            Key::Enter => s.act(if crate::panels::keepable(s) {
                "copy"
            } else {
                "dismiss"
            }),
            _ => return false,
        }
        return true;
    }
    // ⌘ zooms the whole app, whatever is on screen. ⌃ changes only the note's text.
    if let Key::Command(c) = key
        && !e.mods.ctrl
        && let Some(act) = match c {
            '=' | '+' => Some("zoom-in"),
            '-' | '_' => Some("zoom-out"),
            ')' => Some("zoom-reset"),
            '0' if e.mods.shift => Some("zoom-reset"),
            _ => None,
        }
    {
        s.act(act);
        return true;
    }
    if s.setting_up() && s.panel.is_empty() {
        return crate::welcome::keys(s, e, tx);
    }
    if e.is_command('u') && shift && !e.mods.ctrl && !e.mods.alt {
        s.act("update");
        return true;
    }
    // Escape puts the card away once it has nothing else to do.
    let idle = s.model.page != "editor"
        || !s.settings.vim
        || s.vim.mode() == vim::Mode::Normal && s.vim.pending().is_empty();
    if s.update.card && *key == Key::Escape && s.panel.is_empty() && idle {
        s.act("update-later");
        return true;
    }
    // Past the start of the query is the folder it is kept to.
    if *key == Key::Backspace
        && s.model.page == "finder"
        && s.panel.is_empty()
        && s.within.is_some()
        && s.search.text.is_empty()
    {
        s.within = None;
        s.refresh();
        return true;
    }
    match s.panel.as_str() {
        "" => {}
        "theme" | "font" => return picker_keys(s, e, tx),
        "more" => return settings_keys(s, e, tx),
        "folder" => return s.folder_key(e, tx),
        "keymaps" => return s.keymaps_key(e, tx),
        "keymap" => return s.bind_key(e, tx),
        "new-note" | "new-folder" => return s.place_key(e, tx),
        "outline" | "links" => return list_keys(s, e, tx),
        "banner" => return s.banner_key(e, tx),
        "blocks" => return s.blocks_key(e, tx),
        "share" => return s.share_key(e, tx),
        "delete" | "gone" if *key == Key::Enter || text_key(e) == Some("y") => {
            s.act(if s.panel == "delete" {
                "confirm"
            } else {
                "close"
            });
            return true;
        }
        panel => {
            if *key == Key::Escape
                || panel == "keys" && (e.is_command('/') || text_key(e) == Some("?"))
            {
                s.act("close");
                return true;
            }
            if panel == "capture" && e.mods.cmd && *key == Key::Enter {
                s.act("capture-save");
                return true;
            }
            return false;
        }
    }
    let finder = s.model.page == "finder";
    let finding = s.model.page == "all" && s.finding;
    let all = s.model.page == "all" && !finding;
    let editor = s.model.page == "editor";
    if all && s.visual_key(e, tx) {
        return true;
    }
    if (finder || finding) && s.settings.vim && easy_keys(s, e, tx) {
        return true;
    }
    // ⌘ zooms the whole app, ⌃ only the note's text.
    let (size_key, whole) = match key {
        Key::Command(c) => (c.to_string(), !e.mods.ctrl),
        Key::Text(t) if (e.mods.ctrl || e.mods.cmd) && !e.mods.alt => (t.clone(), e.mods.cmd),
        _ => (String::new(), false),
    };
    let size_key = size_key.as_str();
    let held = e.mods.cmd || matches!(key, Key::Command(_));
    if held && editor && !s.reading {
        let mark = match size_key {
            "b" if !shift => "**",
            "i" if !shift => "*",
            "e" if !shift => "`",
            _ => "",
        };
        if !mark.is_empty() {
            crate::editor::wrap(&mut s.edit, mark);
            if s.settings.vim && !s.vim.insert {
                s.vim.reset(false)
            }
            s.changed(tx);
            return true;
        }
        if *key == Key::Enter {
            s.act("task");
            return true;
        }
    }
    if held && let Some(n) = size_key.parse::<usize>().ok().filter(|n| *n > 0) {
        s.act(&format!("tab:{}", if n == 9 { 98 } else { n - 1 }));
        return true;
    }
    let cmd = if editor && e.is_command('d') {
        if shift { "pane-down" } else { "pane-right" }
    } else if editor && e.is_command('l') {
        if shift { "outline" } else { "checkbox" }
    } else if e.is_command('k') && shift {
        "deep"
    } else if e.mods.cmd && e.mods.alt && matches!(size_key, "k" | "˚") {
        "near"
    } else if e.is_command('k') || e.is_command('t') && !shift {
        "find"
    } else if *key == Key::Tab && e.mods.ctrl
        || held && matches!(size_key, "]" | "}" | "{") && (shift || size_key != "]")
        || held && size_key == "[" && shift
    {
        if shift && *key == Key::Tab || matches!(size_key, "[" | "{") {
            "prev-tab"
        } else {
            "next-tab"
        }
    } else if e.is_command('c') && shift && editor {
        "copy-code"
    } else if e.is_command('i') && shift && editor {
        "format"
    } else if e.is_command('e') && shift && editor {
        "blocks"
    } else if e.is_command('g') && shift && editor {
        "progress"
    } else if e.is_command('m') && shift && editor {
        "table"
    } else if e.is_command('j') && shift && editor {
        "tables"
    } else if e.is_command('y') && editor {
        "view"
    } else if e.is_command('w') && editor {
        "close-tab"
    } else if e.is_command('p') && shift {
        "commands"
    } else if e.is_command('h') && shift {
        "home"
    } else if e.is_command('.') && editor {
        "hush"
    } else if e.is_command('b') && shift {
        "banner-menu"
    } else if matches!(size_key, "=" | "+") {
        if whole { "zoom-in" } else { "larger" }
    } else if matches!(size_key, "-" | "_") {
        if whole { "zoom-out" } else { "smaller" }
    } else if size_key == ")" || size_key == "0" && shift && whole {
        "zoom-reset"
    } else if size_key == "0" {
        if whole { "launch" } else { "reset-size" }
    } else if e.is_command('n') {
        if shift { "mkdir" } else { "new" }
    } else if e.mods.ctrl && (e.is_command('s') || held && size_key == "s") {
        "sidebar"
    } else if e.is_command('s') && shift && editor {
        "share"
    } else if e.is_command('s') {
        "save"
    } else if e.is_command('t') && shift {
        "theme"
    } else if e.is_command('f') && shift {
        "font"
    } else if e.is_command('a') && shift {
        "all"
    } else if e.is_command('r') && shift && editor {
        "reading"
    } else if e.is_command('o') {
        if shift { "vault" } else { "here" }
    } else if e.is_command(',') {
        "more"
    } else if e.is_command('/') {
        "keys"
    } else if e.is_command('[') && editor {
        "back"
    } else if e.is_command('p') {
        if editor { "pin" } else { "pinNote" }
    } else if finder && e.is_command('\\') {
        "split"
    } else if e.is_command('\\') {
        "sidebar"
    } else if finder && *key == Key::Escape {
        "close"
    } else if finding && *key == Key::Escape {
        "unfind"
    } else if finding && *key == Key::Tab {
        return true;
    } else if !editor && *key == Key::Enter {
        // With ⌘ it gets a tab of its own after all, and from the launcher the open one.
        if held {
            s.here = s.launch && s.previous == "editor"
        }
        if s.selected.is_some() {
            "open"
        } else if finder || finding {
            "create"
        } else {
            return false;
        }
    } else if all && matches!(key, Key::Left | Key::Right) {
        s.step_day(*key == Key::Left);
        tx.instant();
        return true;
    } else if all {
        match (key, text_key(e)) {
            (_, Some("/" | "i")) => "find",
            (_, Some(":")) => "commands",
            (_, Some("?")) => "keys",
            (_, Some("n")) => "new",
            (_, Some("p")) => "pinNote",
            (_, Some("t")) => "theme",
            (_, Some("f")) => "folder",
            (_, Some("d")) => "delete-note",
            (_, Some("v")) => "visual",
            (_, Some("c")) => "compact",
            (_, Some("D")) => "dates",
            (_, Some("r")) => "rename-note",
            (_, Some("s")) => "sidebar",
            (_, Some("o" | "l")) => "open",
            (_, Some("g")) => "top",
            (_, Some("G")) => "bottom",
            (Key::Home, _) => "top",
            (Key::End, _) => "bottom",
            (Key::Tab, _) => {
                if shift {
                    "prev-folder"
                } else {
                    "next-folder"
                }
            }
            (Key::Backspace | Key::Delete, _) if held => "delete-folder",
            (Key::Escape, _) if s.only.is_some() => "day",
            (Key::Escape | Key::Backspace, _) | (_, Some("h" | "0"))
                if !s.model.folder.is_empty() =>
            {
                "folder-up"
            }
            _ => "",
        }
    } else if editor && *key == Key::Escape && s.reading {
        "reading"
    } else if editor && s.reading && text_key(e) == Some("?") {
        "keys"
    } else {
        ""
    };
    if !cmd.is_empty() {
        s.act(cmd);
        return true;
    }
    if !editor {
        let Some(d) = vertical(e, all) else {
            return false;
        };
        s.choose(d);
        tx.instant();
        if let Some(i) = s.selected {
            tx.scroll_into_view(format!("{}-{i}", if finder { "match" } else { "entry" }))
        }
        return true;
    }
    // A cell has the keyboard, or it will in a moment.
    if s.nested || s.value.is_some() {
        return false;
    }
    if s.cell.is_some() && !s.reading {
        return s.cell_key(e, tx);
    }
    // The note lost the keyboard for a moment: this key still belongs to it.
    if !matches!(tx.focused(), Some("editor" | "title")) && !s.reading && !held {
        tx.focus_when_shown("editor", false);
        if s.settings.vim && vim::key(s, e, tx) {
            return true;
        }
        vim::type_into(&mut s.edit, e);
        s.changed(tx);
        return true;
    }
    false
}
