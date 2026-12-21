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
    s.settings.size = s.settings.size.clamp(13., 23.);
    s.settings.width = s.settings.width.clamp(540., 940.);
    s.apply_theme();
    s.vim = vim::Vim::load(&s.settings);
    s.model.page = "all".into();
    let path = s.settings.root.clone();
    if path == Settings::default().root && !path.exists() {
        let _ = std::fs::create_dir_all(&path);
    }
    s.switch_root(path);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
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
                            let reading = s.reading;
                            s.open(new.clone());
                            s.reading = reading;
                            s.edit.set_caret(
                                s.edit.text.floor_char_boundary(pos.min(s.edit.text.len())),
                            );
                        }
                    } else if s.model.page == "editor" {
                        s.error = "File removed externally. Save a copy to keep this note.".into();
                    }
                }
                let id = s.chosen().map(|n| n.id.clone());
                s.library = lib;
                s.refresh();
                if let Some(id) = id
                    && let Some(i) = s.model.notes.iter().position(|n| n.id == id)
                {
                    s.selected = Some(i)
                }
            }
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
    if !s.action.is_empty() {
        let action = std::mem::take(&mut s.action);
        let cmd = action.split(':').next().unwrap_or("");
        // Pointer toggles get their short spring. Navigation lands at once.
        if !matches!(
            cmd,
            "glass"
                | "vim"
                | "sync"
                | "counts"
                | "split"
                | "pick"
                | "filter"
                | "larger"
                | "smaller"
        ) {
            tx.instant();
        }
        if let Err(e) = s.dispatch(&action, tx) {
            s.error = e.to_string()
        }
        changed = true
    }
    changed
}
pub fn fuzzy(title: &str, q: &str) -> Option<(i32, Vec<[usize; 2]>)> {
    let mut chars = title.char_indices();
    let mut hits = Vec::new();
    let mut score = 0;
    let mut end = 0;
    for c in q.chars() {
        let (pos, ch) = chars.find(|(_, v)| v.to_lowercase().next() == Some(c))?;
        score += if pos == 0 {
            45
        } else if pos == end {
            30
        } else if title[..pos].ends_with([' ', '/', '-']) {
            17
        } else {
            1
        };
        end = pos + ch.len_utf8();
        hits.push([pos, end])
    }
    // Prefer shorter titles when the letters fit equally well.
    Some((score * 4 - title.len().min(200) as i32 / 8, hits))
}
const COMMANDS: &[(&str, &str)] = &[
    ("all", "All notes"),
    ("new", "New note"),
    ("theme", "Change theme"),
    ("capture", "Quick capture"),
    ("reading", "Toggle reading mode"),
    ("vim", "Toggle Vim"),
    ("sync", "Toggle Neovim sync"),
    ("vault", "Open vault"),
    ("glass", "Toggle glass"),
    ("keys", "Keyboard shortcuts"),
    ("more", "Settings"),
];
impl State {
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
    pub fn connect(&mut self, h: rune::AppHandle<State>) {
        self.handle = Some(h)
    }
    pub fn quick_capture(&mut self, tx: &mut Tx) {
        if let Some(h) = &self.handle {
            h.open()
        }
        self.panel = "capture".into();
        tx.focus("capture", false)
    }
    fn switch_root(&mut self, path: PathBuf) {
        if !path.is_dir() {
            self.error = "Cannot open vault. Choose an existing folder.".into();
            return;
        }
        self.last_write = None;
        self.settings.root = path;
        self.current = None;
        self.model.folder.clear();
        self.library = Library::default();
        self.model.page = "all".into();
        self.loading = true;
        if let Some(wake) = self.wake.clone() {
            self.monitor = Some(vault::Monitor::start(self.settings.root.clone(), wake))
        }
        self.refresh()
    }
    fn chosen(&self) -> Option<&Note> {
        self.selected.and_then(|i| self.model.notes.get(i))
    }
    pub fn refresh(&mut self) {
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
        let q = if finder {
            m.query.trim().to_lowercase()
        } else {
            String::new()
        };
        if let Some(term) = q.strip_prefix('>') {
            m.notes = COMMANDS
                .iter()
                .filter(|(_, name)| name.to_lowercase().contains(term.trim()))
                .map(|(cmd, name)| Note {
                    id: format!(":{cmd}"),
                    title: name.to_string(),
                    folder: "Command".into(),
                    ..Default::default()
                })
                .collect()
        } else {
            let mut found = Vec::new();
            for n in &self.library.notes {
                if !finder
                    && !m.folder.is_empty()
                    && !std::path::Path::new(&n.folder).starts_with(&m.folder)
                {
                    continue;
                }
                let (score, hits) = if q.is_empty() {
                    (0, vec![])
                } else if let Some(found) = fuzzy(&n.title, &q) {
                    // Titles only: the finder never matches words inside a note.
                    found
                } else {
                    continue;
                };
                found.push((n, score, hits, pinned(&n.id)));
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
                    .then(b.0.modified.cmp(&a.0.modified))
                    .then(a.0.id.cmp(&b.0.id))
            });
            m.notes = found
                .into_iter()
                .map(|(n, _, hits, pin)| {
                    let mut n = n.clone();
                    n.hits = hits;
                    n.pinned = pin;
                    if pin {
                        n.group = "Pinned".into()
                    }
                    n
                })
                .collect()
        }
        if finder && !m.notes.is_empty() {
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
        self.toast = Some((msg.into(), due));
        tx.wake_at(due)
    }
    pub fn persist(&mut self) {
        if !self.demo
            && let Err(e) = self.settings.persist()
        {
            self.error = e.to_string()
        }
    }
    pub fn changed(&mut self, tx: &mut Tx) {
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
        true
    }
    fn open(&mut self, n: Note) {
        self.edit = TextEdit::new(n.content.as_ref());
        self.edit
            .set_caret(if n.content.starts_with("# ") { 2 } else { 0 });
        self.current = Some(n);
        self.reading = false;
        self.vim.reset(self.settings.vim);
        self.load_images();
    }
    pub fn demo_editor(&mut self) {
        let mut n = self.library.notes[0].clone();
        n.content = format!(
            "# {}\n\nWe crossed the Kamo just as the lanterns came on. The river turned into a long ribbon of **broken orange light**.\n\n## Tomorrow morning\n\n- [x] Book the 6:10 train to Inari\n- [ ] Walk past the last gate before the shops open\n- [ ] Find the tofu stall in `Nishiki` market\n\n> Leave the camera in the bag for the first hour.\n",
            n.title
        )
        .into();
        self.open(n);
        self.model.page = "editor".into();
        self.refresh()
    }
    fn goto(&mut self, page: &str, tx: &mut Tx) {
        self.panel.clear();
        self.model.page = page.into();
        self.refresh();
        match page {
            "editor" => tx.focus("editor", false),
            "finder" => tx.focus("query", false),
            _ => {}
        }
    }
    fn new_note(&mut self, name: &str, body: &str, tx: &mut Tx) -> std::io::Result<()> {
        let n = if self.demo {
            Note {
                id: "example".into(),
                title: name.into(),
                content: body.into(),
                ..Default::default()
            }
        } else {
            vault::create(&self.settings.root, &self.model.folder, name, body)?
        };
        self.last_write = Some(std::time::Instant::now());
        self.library.notes.push(n.clone());
        self.open(n);
        self.goto("editor", tx);
        self.vim.reset(false);
        self.edit.set_caret(body.lines().next().unwrap_or("").len());
        let place = if self.model.folder.is_empty() {
            "your vault".to_owned()
        } else {
            self.model.folder.clone()
        };
        self.notify(format!("New note in {place}"), tx);
        Ok(())
    }
    pub fn dispatch(&mut self, action: &str, tx: &mut Tx) -> std::io::Result<()> {
        let (cmd, id) = action.split_once(':').unwrap_or((action, ""));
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
        ) && !self.flush()
        {
            return Ok(());
        }
        match cmd {
            "all" => self.goto("all", tx),
            "find" if self.model.page != "finder" => {
                self.previous = self.model.page.clone();
                self.search = TextEdit::default();
                self.model.query.clear();
                self.goto("finder", tx)
            }
            "find" | "close" => {
                if self.panel == "theme" {
                    self.apply_theme()
                }
                if !self.panel.is_empty() {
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
                    && self.model.query.starts_with('>')
                {
                    self.dispatch("close", tx)?;
                    return self.dispatch(command, tx);
                }
                if let Some(n) = self.library.notes.iter().find(|n| n.id == id).cloned() {
                    if self
                        .current
                        .as_ref()
                        .is_none_or(|c| c.id != id || c.content != n.content)
                    {
                        self.open(n)
                    }
                    self.goto("editor", tx)
                }
            }
            "new" | "create" => {
                if self.model.page == "finder" && self.model.query.starts_with('>') {
                    return Ok(());
                }
                let title = if self.model.page == "finder" && !self.model.query.starts_with('>') {
                    self.model.query.trim().to_owned()
                } else {
                    String::new()
                };
                self.new_note(&title, &format!("# {title}\n\n"), tx)?
            }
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
                self.new_note("Recovered note", &self.edit.text.clone(), tx)?;
                self.dirty = None;
                self.error.clear()
            }
            "dismiss" => self.error.clear(),
            "vault" => {
                self.panel.clear();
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
                let body = self.capture.text.trim().to_owned();
                if body.is_empty() {
                    return Ok(());
                }
                if !self.demo {
                    let root = &self.settings.root;
                    let inbox = if root.join("Inbox.md").exists() {
                        let old = vault::read(root, &root.join("Inbox.md"))?;
                        let after = format!("{}\n\n{}\n", old.content.trim_end(), body);
                        vault::write(root, "Inbox.md", &old.content, &after)?;
                        vault::read(root, &root.join("Inbox.md"))?
                    } else {
                        vault::create(root, "", "Inbox", &format!("# Inbox\n\n{body}\n"))?
                    };
                    self.last_write = Some(std::time::Instant::now());
                    if self.current.as_ref().is_some_and(|n| n.id == inbox.id) {
                        self.open(inbox.clone())
                    }
                    self.library.notes.retain(|x| x.id != inbox.id);
                    self.library.notes.push(inbox);
                    self.refresh();
                }
                self.capture = TextEdit::default();
                self.dispatch("close", tx)?
            }
            "theme" => self.open_themes(),
            "theme-apply" => {
                if let Some(id) = self.picked_theme() {
                    return self.dispatch(&format!("pick:{id}"), tx);
                }
            }
            "more" | "keys" if self.panel == cmd => self.panel.clear(),
            "more" => {
                self.panel = cmd.into();
                self.cursor = 0
            }
            "folder" | "keys" | "delete" => self.panel = cmd.into(),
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
            "next-folder" | "prev-folder" => {
                let mut all = vec![String::new()];
                all.extend(
                    self.library
                        .folders
                        .iter()
                        .filter(|f| !f.contains('/'))
                        .cloned(),
                );
                let i = all
                    .iter()
                    .position(|f| *f == self.model.folder)
                    .unwrap_or(0) as isize;
                let d = if cmd == "next-folder" { 1 } else { -1 };
                self.model.folder = all[(i + d).rem_euclid(all.len() as isize) as usize].clone();
                self.refresh()
            }
            "rename" | "mkdir" => {
                self.panel = cmd.into();
                self.prompt = TextEdit::new(if cmd == "rename" {
                    self.current
                        .as_ref()
                        .map(|n| n.id.rsplit('/').next().unwrap().trim_end_matches(".md"))
                        .unwrap_or("")
                } else {
                    ""
                });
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
                    "mkdir" if !name.is_empty() => {
                        let path = vault::folder(&self.settings.root, &self.model.folder, name)?;
                        self.library.folders.push(path.clone());
                        self.last_write = Some(std::time::Instant::now());
                        self.model.folder = path;
                        self.goto("all", tx)
                    }
                    "rename" if !name.is_empty() => {
                        if let Some(n) = &self.current {
                            let old = n.id.clone();
                            let renamed = vault::rename(&self.settings.root, &old, name)?;
                            if let Some(pins) = self.settings.pins.get_mut(&self.settings.root)
                                && pins.remove(&old)
                            {
                                pins.insert(renamed.id.clone());
                                self.persist()
                            }
                            self.library.notes.retain(|n| n.id != old);
                            self.library.notes.push(renamed.clone());
                            self.current = Some(renamed);
                            self.last_write = Some(std::time::Instant::now());
                            self.goto("editor", tx)
                        }
                    }
                    "delete" => {
                        if let Some(n) = &self.current {
                            let path = self.settings.root.join(&n.id);
                            if vault::read(&self.settings.root, &path)?.content != n.content {
                                return Err(std::io::Error::other("This note changed on disk"));
                            }
                            trash::delete(path).map_err(std::io::Error::other)?;
                            if let Some(pins) = self.settings.pins.get_mut(&self.settings.root) {
                                pins.remove(&n.id);
                            }
                            self.library.notes.retain(|x| x.id != n.id);
                            self.current = None;
                            self.last_write = Some(std::time::Instant::now());
                            self.persist();
                            self.goto("all", tx)
                        }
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
            "sync" => {
                self.settings.sync = !self.settings.sync;
                self.vim = vim::Vim::load(&self.settings);
                self.persist()
            }
            "counts" => {
                self.settings.counts = !self.settings.counts;
                self.persist()
            }
            "larger" | "smaller" => {
                self.settings.size =
                    (self.settings.size + if cmd == "larger" { 1. } else { -1. }).clamp(13., 23.);
                self.persist()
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
fn text_key(e: &KeyEvent) -> Option<&str> {
    match &e.key {
        Key::Text(t) if !e.mods.cmd && !e.mods.ctrl && !e.mods.alt => Some(t.as_str()),
        _ => None,
    }
}
/// Up/Down plus the Vim and Emacs chords pickers accept.
fn vertical(e: &KeyEvent, bare_jk: bool) -> Option<isize> {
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
fn theme_keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(d) = vertical(e, false) {
        let len = crate::finder::theme_matches(&s.theme_query.text).len();
        if len > 0 {
            s.theme_pick = (s.theme_pick as isize + d).rem_euclid(len as isize) as usize;
            s.preview_theme();
            tx.instant();
            tx.scroll_into_view(format!("tm-{}", s.theme_pick));
        }
        return true;
    }
    match e.key {
        Key::Enter => s.act("theme-apply"),
        Key::Escape => s.act("close"),
        _ => {
            return e.is_command('t') && e.mods.shift && {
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
        tx.scroll_into_view(rows[s.cursor]);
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
            "size" => s.act(if side > 0 { "larger" } else { "smaller" }),
            _ => return false,
        }
        return true;
    }
    if e.key == Key::Enter || text_key(e) == Some(" ") {
        if !matches!(row, "themes" | "size") {
            s.act(row)
        }
        return true;
    }
    false
}
pub fn keys(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    let key = &e.key;
    let shift = e.mods.shift;
    if !s.error.is_empty() {
        if *key == Key::Escape {
            s.act("dismiss");
            return true;
        }
        return false;
    }
    match s.panel.as_str() {
        "" => {}
        "theme" => return theme_keys(s, e, tx),
        "more" => return settings_keys(s, e, tx),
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
    let all = s.model.page == "all";
    let editor = s.model.page == "editor";
    let cmd = if e.is_command('k') {
        "find"
    } else if e.is_command('n') {
        "new"
    } else if e.is_command('s') {
        "save"
    } else if e.is_command('t') && shift {
        "theme"
    } else if e.is_command('a') && shift {
        "all"
    } else if e.is_command('r') && shift && editor {
        "reading"
    } else if e.is_command('o') && shift {
        "vault"
    } else if e.is_command(',') {
        "more"
    } else if e.is_command('/') {
        "keys"
    } else if e.is_command('[') && editor {
        "back"
    } else if e.is_command('p') {
        if all || finder { "pinNote" } else { "pin" }
    } else if finder && e.is_command('\\') {
        "split"
    } else if finder && *key == Key::Escape {
        "close"
    } else if (finder || all) && *key == Key::Enter {
        if s.selected.is_some() {
            "open"
        } else if finder {
            "new"
        } else {
            return false;
        }
    } else if all {
        match (key, text_key(e)) {
            (_, Some("/")) => "find",
            (_, Some("?")) => "keys",
            (_, Some("n")) => "new",
            (_, Some("p")) => "pinNote",
            (_, Some("t")) => "theme",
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
            (Key::Escape, _) if !s.model.folder.is_empty() => "filter:",
            _ => "",
        }
    } else {
        ""
    };
    if !cmd.is_empty() {
        s.act(cmd);
        return true;
    }
    if finder || all {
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
    false
}
