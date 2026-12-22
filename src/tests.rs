use super::*;
use rune::{App, Env, Mods, Runtime};
use std::fs;
use tempfile::tempdir;

struct Window(Runtime<State>, f64);
impl Window {
    fn new() -> Self {
        let mut rt = App::new(AppSpec {
            init: || {
                let mut s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s
            },
            ..spec()
        })
        .headless_runtime((800., 560.), Env::new(true, 1.));
        rt.frame(0.);
        Self(rt, 0.)
    }
    fn step(&mut self) {
        self.0.frame(self.1 + 0.025);
        self.1 = 0.;
    }
    fn send(&mut self, k: Key) {
        self.0.key(KeyEvent {
            mods: Mods {
                cmd: matches!(k, Key::Command(_)),
                ..Default::default()
            },
            key: k,
        });
        self.step();
        self.step()
    }
    fn type_keys(&mut self, keys: &str) {
        for c in keys.chars() {
            self.send(match c {
                '\n' => Key::Enter,
                '\x1b' => Key::Escape,
                _ => Key::Text(c.into()),
            })
        }
    }
    fn click(&mut self, key: &str) {
        let (x, y) = self.0.find(key).unwrap_or_else(|| panic!("missing {key}"));
        self.0.pointer_down(x, y);
        self.0.pointer_up(x, y);
        self.step();
        self.step()
    }
}
#[test]
fn headless_finder_to_editor_and_back() {
    let mut win = Window::new();
    // Home searches in its own line. The finder is for when a note is open.
    win.send(Key::Command('k'));
    assert!(win.0.find("home-query").is_some());
    assert!(win.0.find("finder").is_none());
    win.type_keys("kyad");
    assert_eq!(win.0.state.model.query, "kyad");
    assert_eq!(win.0.state.model.notes[0].title, "Kyoto after dark");
    win.send(Key::Enter);
    assert!(win.0.find("editor").is_some());
    win.type_keys("ggI猫\x1b");
    assert!(win.0.state.edit.text.starts_with('猫'));
    win.send(Key::Command('k'));
    assert!(win.0.find("query").is_some());
    win.send(Key::Escape);
    assert!(win.0.find("editor").is_some());
    win.click("all");
    assert!(win.0.find("library").is_some())
}
#[test]
fn headless_modal_focus_and_themes() {
    let mut win = Window::new();
    win.click("theme");
    assert!(win.0.find("dialog-theme").is_some());
    // The current theme is listed first and holds the cursor.
    assert_eq!(win.0.state.pick, 0);
    assert_eq!(win.0.state.picked().as_deref(), Some("fuji"));
    win.type_keys("tokyo");
    win.click("pick-0");
    assert!(win.0.state.panel.is_empty());
    assert_eq!(win.0.state.settings.theme, "tokyo-night");
    win.click("more");
    // Up from the first row wraps to the bottom of the sheet: Shortcuts, then Quick capture.
    win.type_keys("kk\n");
    win.type_keys("書く");
    assert_eq!(win.0.state.capture.text, "書く");
    win.send(Key::Escape);
    assert!(win.0.state.panel.is_empty());
    win.send(Key::Command('n'));
    win.type_keys("Title\nBody");
    assert!(win.0.state.edit.text.starts_with("# Title\nBody"))
}
#[test]
fn headless_finder_wraps_and_creates() {
    let mut win = Window::new();
    win.send(Key::Command('k'));
    win.send(Key::Up);
    assert_eq!(win.0.state.selected, Some(11));
    win.send(Key::Down);
    assert_eq!(win.0.state.selected, Some(0));
    win.type_keys("雪月花\n");
    assert_eq!(win.0.state.edit.text, "# 雪月花\n\n")
}
#[test]
fn headless_save_conflict_and_recovery() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let n = vault::create(root, "", "test", "# Test").unwrap();
    let path = root.join(&n.id);
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo = false;
        s.settings.root = root.into();
        s.library.notes = vec![n];
        s.dispatch("open:test.md", tx).unwrap()
    });
    win.step();
    win.type_keys("A!\x1b");
    win.1 += 1.;
    win.step();
    assert_eq!(fs::read_to_string(&path).unwrap(), "# Test!");
    fs::write(&path, "external").unwrap();
    win.type_keys("A?\x1b");
    win.click("all");
    assert_eq!(win.0.state.model.page, "editor");
    assert!(!win.0.state.error.is_empty());
    win.click("copy");
    assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    assert_eq!(
        fs::read_to_string(root.join("Recovered note.md")).unwrap(),
        "# Test!?"
    );
}
#[test]
fn vault_paths_duplicates_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let sub = vault::folder(root, "", "日本").unwrap();
    let doc = "---\ntags: a\n---\n# 散歩\n\n川沿い";
    let n = vault::create(root, &sub, "A", doc).unwrap();
    assert_eq!(n.title, "A", "a note is called what its file is called");
    assert_eq!(n.excerpt, "散歩");
    let other = vault::create(root, &sub, "A", "two").unwrap();
    assert_ne!(n.id, other.id);
    assert!(vault::rename(root, &other.id, "A").is_err());
    assert_eq!(vault::rename(root, &other.id, "B").unwrap().id, "日本/B.md");
    assert!(vault::create(root, "..", "bad", "test").is_err());
    fs::write(root.join(".private.md"), "hidden").unwrap();
    fs::write(root.join("invalid.md"), [255]).unwrap();
    fs::write(root.join("test.MARKDOWN"), "valid").unwrap();
    std::os::unix::fs::symlink(root, root.join("recursive")).unwrap();
    let lib = Library::load(root).unwrap();
    assert_eq!(lib.notes.len(), 3);
    assert_eq!(lib.skipped, 1);
    assert!(vault::write(root, &n.id, "wrong", "overwrite").is_err());
    assert_eq!(fs::read_to_string(root.join(n.id)).unwrap(), doc);
}
#[test]
fn attachment_paths_stay_relative() {
    let d = tempdir().unwrap();
    let md = vault::attach(d.path(), "A/B/日本.md", b"test", "png").unwrap();
    assert!(md.starts_with("![](../../attachments/image-"));
    assert!(vault::attach(d.path(), "X.md", b"x", "exe").is_err());
}
#[test]
fn pins_are_scoped_to_each_vault() {
    let mut prefs = Settings::default();
    let first = prefs.root.clone();
    prefs.pin("abc");
    prefs.root = "elsewhere".into();
    prefs.pin("other");
    let encoded = serde_json::to_vec(&prefs).unwrap();
    let round: Settings = serde_json::from_slice(&encoded).unwrap();
    assert!(round.pins[&first].contains("abc"));
    assert!(!round.pins[&round.root].contains("abc"))
}
#[test]
fn headless_markdown_and_visual_operators() {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo_editor();
        s.edit = TextEdit::new("alpha beta\ngamma delta\nepsilon");
        s.edit.set_caret(0);
        tx.focus("editor", false)
    });
    win.step();
    win.type_keys("w");
    assert_eq!(win.0.state.edit.focus, 6);
    win.type_keys("02j");
    assert_eq!(win.0.state.edit.focus, 23);
    win.type_keys("ggddp");
    assert_eq!(win.0.state.edit.text, "gamma delta\nalpha beta\nepsilon");
    win.type_keys("ggved");
    assert_eq!(win.0.state.edit.text, " delta\nalpha beta\nepsilon");
    win.type_keys("V>");
    assert!(win.0.state.edit.text.starts_with("   delta"));
    win.type_keys("ggwciw川\x1b");
    assert!(win.0.state.edit.text.starts_with("   川"));
}
#[test]
fn headless_neovim_literal_mappings() {
    let d = tempdir().unwrap();
    fs::write(
        d.path().join("init.lua"),
        r#"keymap.set("i","jk","<Esc>")
keymap.set("n","cw","yiw")
keymap.set("n","cp",'"_ci"<C-r>"<Esc>')"#,
    )
    .unwrap();
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.settings.nvim = d.path().into();
        s.vim = vim::Vim::load(&s.settings);
        s.demo_editor();
        s.edit = TextEdit::new("hush \"old\"");
        s.edit.set_caret(1);
        tx.focus("editor", false)
    });
    win.step();
    win.type_keys("cw/old\ncp");
    assert_eq!(win.0.state.edit.text, "hush \"hush\"");
    win.type_keys("A!jk");
    assert_eq!(win.0.state.edit.text, "hush \"hush\"!");
    assert!(!win.0.state.vim.insert);
    win.type_keys("Aj");
    win.1 += 0.6;
    win.step();
    win.type_keys("k");
    assert!(win.0.state.edit.text.ends_with("jk"));
}
#[test]
fn headless_unicode_and_empty_documents() {
    let mut win = Window::new();
    win.send(Key::Command('n'));
    win.type_keys("\x1bggdd");
    for c in ["", "漢", "👩‍💻a", "a\u{301}\nお茶\n"] {
        win.0.update(|s, _| {
            s.edit = TextEdit::new(c);
            s.edit.set_caret(0);
            s.vim.reset(true)
        });
        win.step();
        win.type_keys("hjklwbe0^$GxXDPJggddvydiw0ci(🗻\x1b");
        let ed = &win.0.state.edit;
        assert!(ed.text.is_char_boundary(ed.focus))
    }
}

#[test]
fn headless_quick_capture_keeps_the_original_inbox() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo = false;
        s.settings.root = root.into();
        s.library = Library::default();
        s.quick_capture(tx)
    });
    win.step();
    for body in ["one", "二"] {
        win.type_keys(body);
        win.click("capture-save");
        assert!(win.0.state.panel.is_empty());
        assert_eq!(win.0.state.model.notes.len(), 1);
        if body == "one" {
            win.0.update(State::quick_capture);
            win.step()
        }
    }
    assert_eq!(
        fs::read_to_string(root.join("Inbox.md")).unwrap(),
        "# Inbox\n\none\n\n二\n"
    )
}

#[test]
fn watcher_refreshes_changes_and_ignores_hidden_notes() {
    use std::time::Duration;
    let dir = tempdir().unwrap();
    let watcher = vault::Monitor::start(dir.path().to_owned(), Arc::new(|| {}));
    let latest = || {
        watcher
            .rx
            .recv_timeout(Duration::from_secs(6))
            .expect("watcher timed out")
            .1
            .unwrap()
    };
    assert!(latest().notes.is_empty());
    fs::write(dir.path().join(".private.md"), "hidden").unwrap();
    let n = vault::create(dir.path(), "", "a", "# Initial").unwrap();
    let lib = latest();
    assert_eq!(lib.notes.len(), 1);
    assert_eq!(lib.notes[0].id, n.id);
    vault::write(dir.path(), &n.id, &n.content, "# Changed").unwrap();
    let mut lib = latest();
    if lib.notes[0].excerpt == "Initial" {
        lib = latest()
    }
    assert_eq!(lib.notes[0].excerpt, "Changed")
}

#[test]
fn headless_commands_and_reading_mode() {
    let mut win = Window::new();
    win.send(Key::Command('k'));
    win.type_keys(">theme\n");
    assert_eq!(win.0.state.panel, "theme");
    win.send(Key::Escape);
    win.send(Key::Command('n'));
    win.type_keys("Hush\x1b mr");
    assert!(win.0.state.reading);
    assert!(win.0.find("editor").is_none());
    win.click("reading");
    win.type_keys("A!");
    assert!(win.0.state.edit.text.contains("Hush!"))
}

#[test]
fn headless_all_palettes_and_long_vault() {
    let mut win = Window::new();
    let list: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../web/themes.json")).unwrap();
    assert_eq!(list.len(), 16);
    for t in list {
        let id = t["id"].as_str().unwrap();
        win.0
            .update(|s, tx| s.dispatch(&format!("pick:{id}"), tx).unwrap());
        win.step();
        assert_eq!(
            win.0.state.model.colors[0],
            t["colors"][0].as_str().unwrap()
        );
        assert!(win.0.find("library").is_some());
    }
    win.0.update(|s, _| {
        s.library.notes = (0..1500)
            .map(|i| Note {
                id: format!("{i:04}.md"),
                title: format!("Project {i}"),
                ..Default::default()
            })
            .collect();
        s.refresh();
    });
    win.step();
    win.send(Key::Command('k'));
    win.send(Key::Up);
    for _ in 0..24 {
        win.step()
    }
    assert_eq!(win.0.state.selected, Some(1499));
    assert!(win.0.find("entry-1499").is_some());
    win.type_keys("1499\n");
    assert_eq!(win.0.state.current.as_ref().unwrap().id, "1499.md")
}

#[test]
fn unicode_attachments_and_symlinks_cannot_escape_the_vault() {
    let d = tempdir().unwrap();
    let outside = tempdir().unwrap();
    fs::write(outside.path().join("private.md"), "private").unwrap();
    std::os::unix::fs::symlink(outside.path(), d.path().join("attachments")).unwrap();
    assert!(vault::attach(d.path(), "旅.md", b"content", "jpg").is_err());
    assert!(vault::write(d.path(), "attachments/private.md", "private", "replace").is_err());
    assert_eq!(
        fs::read_to_string(outside.path().join("private.md")).unwrap(),
        "private"
    );
}

#[test]
fn headless_picker_previews_and_reverts() {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.apply_theme();
        s.dispatch("theme", tx).unwrap()
    });
    win.step();
    assert_eq!(win.0.state.panel, "theme");
    let before = win.0.state.model.colors.clone();
    win.send(Key::Down);
    assert_ne!(win.0.state.model.colors, before, "arrow keys preview live");
    assert_eq!(
        win.0.state.settings.theme, "fuji",
        "nothing is saved while previewing"
    );
    win.send(Key::Escape);
    assert!(win.0.state.panel.is_empty());
    assert_eq!(
        win.0.state.model.colors, before,
        "escape restores the saved theme"
    );
    win.0.update(|s, tx| s.dispatch("theme", tx).unwrap());
    win.step();
    win.type_keys("gruvbox l");
    win.send(Key::Enter);
    assert_eq!(win.0.state.settings.theme, "gruvbox-light");
    assert!(win.0.state.model.light);
}
#[test]
fn headless_finder_matches_titles_only() {
    let mut win = Window::new();
    win.send(Key::Command('k'));
    // "lanterns" only appears inside the body of "Kyoto after dark".
    win.type_keys("lanterns");
    assert!(win.0.state.model.notes.is_empty());
    win.0.update(|s, _| {
        s.search = TextEdit::new("");
        s.model.query.clear();
        s.refresh()
    });
    win.type_keys("ferry");
    assert_eq!(win.0.state.model.notes.len(), 1);
    assert_eq!(win.0.state.model.notes[0].title, "The first ferry");
}
#[test]
fn headless_library_keys_and_new_note_location() {
    let mut win = Window::new();
    assert_eq!(win.0.state.selected, Some(0));
    win.type_keys("jj");
    assert_eq!(win.0.state.selected, Some(2));
    win.type_keys("G");
    assert_eq!(win.0.state.selected, Some(11));
    win.type_keys("g");
    assert_eq!(win.0.state.selected, Some(0));
    win.send(Key::Tab);
    assert_eq!(win.0.state.model.folder, "Journal");
    assert!(
        win.0
            .state
            .model
            .notes
            .iter()
            .all(|n| n.folder == "Journal")
    );
    win.type_keys("?");
    assert_eq!(win.0.state.panel, "keys");
    win.send(Key::Escape);
    win.type_keys("n");
    assert_eq!(win.0.state.model.page, "editor");
    let toast = &win.0.state.toast.as_ref().unwrap().0;
    assert_eq!(toast, "New note in Journal");
    assert!(win.0.find("toolbar").is_some());
}
#[test]
fn headless_settings_keyboard_and_glass() {
    let mut win = Window::new();
    win.send(Key::Command(','));
    assert_eq!(win.0.state.panel, "more");
    assert!(win.0.state.settings.glass);
    // Theme, theme grid, page, font, banner, then Glass.
    win.type_keys("jjjjj");
    win.send(Key::Enter);
    assert!(!win.0.state.settings.glass);
    // Let the sheet finish scrolling to the highlighted row.
    for i in 1..40 {
        win.0.frame(i as f64 * 0.05);
    }
    win.click("sheet-more/glass");
    assert!(win.0.state.settings.glass);
    win.type_keys("k");
    let banner = win.0.state.settings.banner.clone();
    win.send(Key::Right);
    assert_ne!(win.0.state.settings.banner, banner, "h/l steps the banner");
    win.type_keys("k");
    win.send(Key::Right);
    assert_eq!(
        win.0.state.settings.font, "Geist Mono",
        "h/l steps the font"
    );
    win.type_keys("k");
    assert_eq!(win.0.state.settings.page, "dark");
    win.send(Key::Right);
    assert_ne!(win.0.state.settings.page, "dark", "h/l steps the page");
    win.type_keys("k");
    let before = win.0.state.settings.theme.clone();
    win.send(Key::Right);
    assert_ne!(win.0.state.settings.theme, before);
    assert_eq!(
        win.0.state.panel, "more",
        "picking from the grid keeps settings open"
    );
    win.send(Key::Escape);
    assert!(win.0.state.panel.is_empty());
}
#[test]
fn headless_vim_modes_drive_the_status_line() {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo_editor();
        s.edit = TextEdit::new("alpha beta");
        s.edit.set_caret(0);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    assert_eq!(win.0.state.vim.mode(), vim::Mode::Normal);
    win.type_keys("v");
    assert_eq!(win.0.state.vim.mode(), vim::Mode::Visual);
    win.type_keys("\x1bV");
    assert_eq!(win.0.state.vim.mode(), vim::Mode::VisualLine);
    win.type_keys("\x1bi");
    assert_eq!(win.0.state.vim.mode(), vim::Mode::Insert);
    win.type_keys("\x1b2d");
    assert_eq!(win.0.state.vim.pending(), "2d");
    assert!(win.0.find("mode").is_some());
}
#[test]
fn markdown_titles_read_as_plain_text() {
    assert_eq!(
        vault::plain("- New folder: `npm init -y`"),
        "New folder: npm init -y"
    );
    assert_eq!(vault::plain("## **Bold** idea"), "Bold idea");
    assert_eq!(vault::plain("- [ ] buy milk"), "buy milk");
    assert_eq!(
        vault::plain("1) Learning fundamentals"),
        "1) Learning fundamentals"
    );
    assert_eq!(vault::plain("1. [ ] Start docker"), "Start docker");
    assert_eq!(vault::plain("- [c] Queue using Stack"), "Queue using Stack");
    assert_eq!(vault::plain("> [!note]- Remember this"), "Remember this");
    assert_eq!(
        vault::plain("[]()A1: [playlist](https://youtube.com/x) and [[Kyoto|the trip]]"),
        "A1: playlist and the trip"
    );
}
#[test]
fn new_notes_take_their_title_as_file_name() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_owned();
    fs::write(root.join("Morning walk.md"), "# Morning walk\n\nolder").unwrap();
    let mut win = Window::new();
    let r = root.clone();
    win.0.update(move |s, tx| {
        s.demo = false;
        s.settings.root = r;
        s.library = Library::load(&s.settings.root).unwrap();
        s.dispatch("new", tx).unwrap()
    });
    win.step();
    assert_eq!(win.0.state.current.as_ref().unwrap().id, "Untitled.md");
    // Typing the title alone keeps the name until the line is finished.
    win.type_keys("Morning walk");
    win.1 += 1.;
    win.step();
    assert!(root.join("Untitled.md").exists());
    win.type_keys("\nFirst light over the river");
    win.1 += 1.;
    win.step();
    assert!(!root.join("Untitled.md").exists());
    let id = win.0.state.current.as_ref().unwrap().id.clone();
    assert_eq!(id, "Morning walk 2.md", "never overwrites an existing note");
    assert!(
        fs::read_to_string(root.join(&id))
            .unwrap()
            .contains("First light")
    );
    // An empty note leaving the editor stays Untitled.
    win.0.update(|s, tx| s.dispatch("new", tx).unwrap());
    win.step();
    win.0.update(|s, tx| s.dispatch("all", tx).unwrap());
    win.step();
    assert!(root.join("Untitled.md").exists());
    assert!(win.0.state.auto.is_none());
}
#[test]
fn folders_without_markdown_are_hidden() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("Images/2026")).unwrap();
    fs::write(root.join("Images/2026/shot.png"), [0u8; 8]).unwrap();
    fs::create_dir_all(root.join("Empty")).unwrap();
    fs::create_dir_all(root.join("Notes/Deep")).unwrap();
    fs::write(root.join("Notes/Deep/a.md"), "# A").unwrap();
    fs::write(root.join("Notes/b.txt"), "not a note").unwrap();
    let lib = Library::load(root).unwrap();
    assert_eq!(lib.folders, vec!["Notes", "Notes/Deep"]);
    assert_eq!(lib.notes.len(), 1);
}
#[test]
fn headless_shortcuts_for_commands_home_size_and_trash() {
    let mut win = Window::new();
    let chord = |win: &mut Window, key: Key, shift: bool, ctrl: bool| {
        win.0.key(KeyEvent {
            mods: Mods {
                cmd: matches!(key, Key::Command(_)),
                shift,
                ctrl,
                ..Default::default()
            },
            key,
        });
        win.step();
        win.step()
    };
    chord(&mut win, Key::Command('p'), true, false);
    assert_eq!(win.0.state.model.page, "finder");
    assert_eq!(win.0.state.model.query, ">");
    assert!(
        win.0
            .state
            .model
            .notes
            .iter()
            .all(|n| n.folder == "Command")
    );
    win.send(Key::Escape);
    let size = win.0.state.settings.size;
    chord(&mut win, Key::Text("=".into()), false, true);
    assert_eq!(win.0.state.settings.size, size + 1.);
    chord(&mut win, Key::Text("-".into()), false, true);
    chord(&mut win, Key::Text("-".into()), false, true);
    assert_eq!(win.0.state.settings.size, size - 1.);
    // ⌘ zooms the app and leaves the note's own size alone.
    chord(&mut win, Key::Command('='), false, false);
    chord(&mut win, Key::Command('='), false, false);
    assert_eq!(win.0.state.settings.zoom, 1.2);
    chord(&mut win, Key::Command('-'), false, false);
    assert_eq!(win.0.state.settings.zoom, 1.1);
    chord(&mut win, Key::Command('0'), false, false);
    assert_eq!(win.0.state.settings.zoom, 1.);
    assert_eq!(win.0.state.settings.size, size - 1.);
    chord(&mut win, Key::Text("0".into()), false, true);
    assert_eq!(win.0.state.settings.size, 17.);
    // Home clears a folder filter.
    win.0
        .update(|s, tx| s.dispatch("filter:Travel", tx).unwrap());
    win.step();
    chord(&mut win, Key::Command('h'), true, false);
    assert!(win.0.state.model.folder.is_empty());
    // d asks before moving the highlighted note to the Trash; Escape keeps it.
    win.type_keys("j");
    let id = win.0.state.model.notes[1].id.clone();
    win.type_keys("d");
    assert_eq!(win.0.state.panel, "delete");
    assert_eq!(win.0.state.target, Some((false, id)));
    win.send(Key::Escape);
    assert!(win.0.state.panel.is_empty());
    // The folder picker moves with j and k and filters on Enter.
    win.type_keys("f");
    assert_eq!(win.0.state.panel, "folder");
    win.type_keys("j");
    win.send(Key::Enter);
    assert_eq!(win.0.state.model.folder, win.0.state.library.folders[0]);
    // Notes can carry their own banner.
    win.0.update(|s, _| s.demo_editor());
    win.step();
    chord(&mut win, Key::Command('b'), true, false);
    assert_eq!(win.0.state.note_banner(), "fuji-dusk");
}
#[test]
fn headless_removed_note_goes_home_with_a_notice() {
    use std::time::Duration;
    let dir = tempdir().unwrap();
    let root = dir.path().to_owned();
    let n = vault::create(&root, "", "Gone soon", "# Gone soon\n\nwords").unwrap();
    let mut win = Window::new();
    let r = root.clone();
    win.0.update(move |s, tx| {
        s.demo = false;
        s.settings.root = r.clone();
        s.library = Library::load(&r).unwrap();
        s.monitor = Some(vault::Monitor::start(r, Arc::new(|| {})));
        s.dispatch("open:Gone soon.md", tx).unwrap()
    });
    win.step();
    assert_eq!(win.0.state.model.page, "editor");
    std::thread::sleep(Duration::from_millis(400));
    fs::remove_file(root.join(&n.id)).unwrap();
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(100));
        win.step();
        if win.0.state.panel == "gone" {
            break;
        }
    }
    assert_eq!(win.0.state.panel, "gone");
    assert_eq!(win.0.state.model.page, "all");
    assert!(win.0.state.current.is_none());
    win.send(Key::Enter);
    assert!(win.0.state.panel.is_empty());
}
#[test]
fn markdown_styles_render_until_the_cursor_touches_them() {
    let p = Model::default().palette(true);
    let src = "# Title\n> [!warning] Careful\n> body\n- [c] custom\n[link](https://x.y) and `code`\n- one\n  - two\n- [ ] open\n- [x] done\n---\n";
    let (off, faces) = editor::styles_for_test(src, 17., p, None);
    // Callout markers, the task dash, link brackets and backticks hide.
    for hidden in ["> ", "[!", "warning", "- ", "[", "](https://x.y)", "`"] {
        assert!(
            off.iter().any(|r| src[r.clone()] == *hidden),
            "{hidden:?} should hide"
        );
    }
    let face = |at: usize| faces.iter().find(|f| f.0.start == at).map(|f| f.1);
    let find = |s: &str| src.find(s).unwrap();
    assert_eq!(face(find("- one")), Some("Hush Disc"));
    assert_eq!(face(find("- two")), Some("Hush Ring"));
    assert_eq!(face(find("] open")), Some("Hush Task"));
    assert_eq!(face(find("x] done")), Some("Hush Task"));
    assert_eq!(face(find("---")), Some("Hush Rule"));
    // Only the link under the cursor opens up; the code span beside it stays rendered.
    let at = find("[link]") + 2;
    let (on, _) = editor::styles_for_test(src, 17., p, Some(at));
    assert!(!on.iter().any(|r| r.start >= at - 2 && r.end <= at + 18));
    assert!(on.iter().any(|r| src[r.clone()] == *"`"));
    // A bullet never turns back into a dash.
    let at = find("- one");
    let (_, on) = editor::styles_for_test(src, 17., p, Some(at));
    assert!(on.iter().any(|f| f.0.start == at));
}
#[test]
fn headless_return_continues_and_ends_lists() {
    let mut win = Window::new();
    let mut go = |text: &str| {
        win.0.update(|s, tx| {
            s.demo_editor();
            s.edit = TextEdit::new(text);
            s.edit.set_caret(text.len());
            s.vim.reset(false);
            tx.focus("editor", false)
        });
        win.step();
        win.send(Key::Enter);
        win.0.state.edit.text.clone()
    };
    assert_eq!(go("- tea"), "- tea\n- ");
    assert_eq!(go("  - [x] tea"), "  - [x] tea\n  - [ ] ");
    assert_eq!(go("9. tea"), "9. tea\n10. ");
    assert_eq!(go("- tea\n- "), "- tea\n");
    assert_eq!(go("plain"), "plain\n");
    assert_eq!(go("```\n- x"), "```\n- x\n");
}
#[test]
fn headless_font_picker_previews_applies_and_reverts() {
    let mut win = Window::new();
    win.0.update(|s, tx| s.dispatch("font", tx).unwrap());
    win.step();
    assert_eq!(win.0.state.picked().as_deref(), Some("Paper Mono"));
    win.send(Key::Down);
    assert_eq!(win.0.state.face, "Geist Mono", "arrows preview the font");
    assert_eq!(win.0.state.settings.font, "Paper Mono");
    win.send(Key::Escape);
    assert_eq!(win.0.state.face, "Paper Mono", "escape restores it");
    win.0.update(|s, tx| s.dispatch("font", tx).unwrap());
    win.step();
    win.type_keys("host");
    win.send(Key::Enter);
    assert_eq!(win.0.state.settings.font, "Host Grotesk");
    assert!(win.0.state.panel.is_empty());
}
#[test]
fn every_theme_has_its_own_banner() {
    for t in finder::THEMES.iter() {
        assert!(
            t.id == day::LIVE || ART.iter().any(|a| a.0 == t.id),
            "{} has no banner",
            t.id
        );
    }
    let mut s = State::demo();
    s.model.art = day::LIVE.into();
    assert!(s.banner("auto").is_some(), "the living sky should paint");
    for (id, _) in ART {
        s.model.art = (*id).into();
        assert!(s.banner("auto").is_some(), "{id} should decode");
    }
    assert!(s.banner("none").is_none());
    assert!(s.banner("ink").is_some(), "old settings still resolve");
}

#[test]
fn headless_settings_scroll_follows_the_keyboard() {
    let mut win = Window::new();
    win.send(Key::Command(','));
    let mut now = 1.;
    for _ in 1..panels::setting_rows(&win.0.state).len() {
        win.type_keys("j");
        for _ in 0..30 {
            now += 0.05;
            win.0.frame(now);
        }
        let row = panels::setting_rows(&win.0.state)[win.0.state.cursor];
        let y = win.0.find(&format!("sheet-more/{row}")).unwrap().1;
        assert!((70.0..530.).contains(&y), "{row} is off the sheet at {y}");
    }
}

/// An editor on `text`, Normal mode, cursor at `at`.
fn editing(text: &str, at: usize) -> Window {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo_editor();
        s.edit = TextEdit::new(text);
        s.edit.set_caret(at);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    win
}
impl Window {
    fn ctrl(&mut self, k: Key, shift: bool) {
        self.0.key(KeyEvent {
            mods: Mods {
                ctrl: true,
                shift,
                ..Default::default()
            },
            key: k,
        });
        self.step();
        self.step()
    }
    fn text(&self) -> &str {
        &self.0.state.edit.text
    }
    fn focused(&self) -> Option<String> {
        self.0
            .elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
            .map(|k| k.to_string())
    }
}
#[test]
fn vim_edits() {
    // Start text, cursor, keys, expected text.
    let cases: &[(&str, usize, &str, &str)] = &[
        ("one two three", 4, "dw", "one three"),
        ("one two three", 0, "d2w", "three"),
        ("one two three", 0, "wcwTWO\x1b", "one TWO three"),
        ("one two", 4, "D", "one "),
        ("one two", 5, "diw", "one "),
        ("one two three", 5, "daw", "one three"),
        ("say \"hi there\" ok", 6, "ci\"yo\x1b", "say \"yo\" ok"),
        ("f(a, b) c", 3, "di(", "f() c"),
        ("f(a, b) c", 3, "da(", "f c"),
        ("a\nb\nc", 0, "dj", "c"),
        ("a\nb\nc", 0, "ddjp", "b\nc\na"),
        ("a\nb\nc", 0, "yyjP", "a\na\nb\nc"),
        ("a\nb", 0, "J", "a b"),
        ("abc", 0, "x..", ""),
        ("abc", 0, "xu", "abc"),
        ("abc abc", 0, "rz", "zbc abc"),
        ("abc", 0, "~~", "ABc"),
        ("abc def", 0, "gUiw", "ABC def"),
        ("one,two", 0, "dt,", ",two"),
        ("one,two", 0, "df,", "two"),
        ("foo bar foo", 0, ":s/foo/x/g\n", "x bar x"),
        ("foo\nfoo", 0, ":%s/foo/x/\n", "x\nx"),
        ("one two", 0, "vey$p", "one twoone"),
        ("one two", 0, "ylvp", "one two"),
        ("aXbX", 0, "qqfXrYq@q", "aYbY"),
        ("one\ntwo", 0, "A!\x1bj.", "one!\ntwo!"),
        ("one two one", 0, "*rX", "one two Xne"),
        ("abc", 0, "Rxy\x1b", "xyc"),
        ("a\n\nb", 0, "dG", ""),
        ("one two", 0, "\"ayw\"_dw\"aP", "one two"),
        ("one two", 3, "s-\x1b", "one-two"),
        ("a b\nc d", 0, "SX\x1b", "X\nc d"),
        ("one two", 6, "yiw0P", "twoone two"),
        ("one two", 0, "ea!\x1b", "one! two"),
    ];
    for (from, at, keys, to) in cases {
        let mut win = editing(from, *at);
        win.type_keys(keys);
        assert_eq!(win.text(), *to, "{from:?} with {keys:?}");
    }
}
#[test]
fn vim_counts_up_and_jumps() {
    let mut win = editing("a 1 b\nsecond", 0);
    win.ctrl(Key::Text("a".into()), false);
    assert_eq!(win.text(), "a 2 b\nsecond");
    win.ctrl(Key::Text("x".into()), false);
    assert_eq!(win.text(), "a 1 b\nsecond");
    win.type_keys("maG");
    assert_eq!(win.0.state.edit.focus, 6);
    win.type_keys("`a");
    assert_eq!(win.0.state.edit.focus, 2);
    win.type_keys("u");
    win.ctrl(Key::Text("r".into()), false);
    assert_eq!(win.text(), "a 1 b\nsecond");
}
#[test]
fn vim_zz_saves_and_closes_the_tab() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_owned();
    vault::create(&root, "", "one", "# one\n\nfirst").unwrap();
    vault::create(&root, "", "two", "# two\n\nsecond").unwrap();
    let mut win = Window::new();
    let r = root.clone();
    win.0.update(move |s, tx| {
        s.demo = false;
        s.library = Library::load(&r).unwrap();
        s.settings.root = r;
        s.dispatch("open:one.md", tx).unwrap();
        s.dispatch("open:two.md", tx).unwrap()
    });
    win.step();
    assert_eq!(win.0.state.tabs.len(), 2);
    win.type_keys("A!\x1bZZ");
    assert_eq!(
        fs::read_to_string(root.join("two.md")).unwrap(),
        "# two\n\nsecond!"
    );
    assert_eq!(win.0.state.current.as_ref().unwrap().id, "one.md");
    win.type_keys("A?\x1b:wq\n");
    assert_eq!(
        fs::read_to_string(root.join("one.md")).unwrap(),
        "# one\n\nfirst?"
    );
    assert_eq!(win.0.state.model.page, "all");
    assert!(win.0.state.tabs.is_empty());
}
#[test]
fn tabs_keep_their_text_and_cursor() {
    let mut win = Window::new();
    win.type_keys("\n");
    win.type_keys("Ga");
    win.type_keys("mark\x1b");
    // Yanked text follows from note to note.
    win.type_keys("yiw");
    let (text, at) = (win.text().to_owned(), win.0.state.edit.focus);
    let first = win.0.state.current.as_ref().unwrap().id.clone();
    win.send(Key::Command('k'));
    win.type_keys("ferry\n");
    assert_eq!(win.0.state.tabs.len(), 2);
    assert_ne!(win.0.state.current.as_ref().unwrap().id, first);
    win.type_keys("ggOx\x1bvp");
    assert!(win.text().starts_with("mark\n") || win.text().contains("mark"));
    win.ctrl(Key::Tab, false);
    assert_eq!(win.0.state.current.as_ref().unwrap().id, first);
    assert_eq!(win.text(), text);
    assert_eq!(win.0.state.edit.focus, at);
    win.type_keys("gt");
    assert_ne!(win.0.state.current.as_ref().unwrap().id, first);
    win.send(Key::Command('1'));
    assert_eq!(win.0.state.current.as_ref().unwrap().id, first);
    // Opening a note that is already open goes to its tab.
    win.send(Key::Command('k'));
    win.type_keys("ferry\n");
    assert_eq!(win.0.state.tabs.len(), 2);
    win.click("shut-0");
    assert_eq!(win.0.state.tabs.len(), 1);
    win.send(Key::Command('w'));
    assert_eq!(win.0.state.model.page, "all");
}
#[test]
fn the_note_keeps_the_keyboard() {
    let mut win = editing("alpha beta", 0);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    for button in ["pin", "note-banner", "mode", "toolbar", "status"] {
        win.click(button);
        assert_eq!(win.focused().as_deref(), Some("editor"), "after {button}");
    }
    // The empty margin beside the text.
    win.0.pointer_down(6., 300.);
    win.0.pointer_up(6., 300.);
    // The click puts the cursor on the last letter, never past it, and the next key lands.
    win.type_keys("x");
    assert_eq!(win.text(), "alpha bet");
    win.type_keys("0");
    assert_eq!(win.focused().as_deref(), Some("editor"));
    for panel in ["theme", "more"] {
        win.click(panel);
        assert!(!win.0.state.panel.is_empty());
        win.send(Key::Escape);
        assert_eq!(win.focused().as_deref(), Some("editor"), "after {panel}");
        win.type_keys("x");
    }
    assert_eq!(win.text(), "pha bet");
    // Reading mode and back.
    win.type_keys(" mr");
    win.send(Key::Escape);
    win.type_keys("x");
    assert_eq!(win.text(), "ha bet");
    // Home has its own keys, before and after a click on nothing.
    win.click("all");
    win.0.pointer_down(6., 300.);
    win.0.pointer_up(6., 300.);
    let at = win.0.state.selected;
    win.type_keys("j");
    assert_ne!(win.0.state.selected, at);
}
#[test]
fn normal_mode_stays_off_list_markers() {
    let text = "- [ ] open\n  - nested\n1. first\nplain";
    let mut win = editing(text, 6);
    win.type_keys("0");
    assert_eq!(win.0.state.edit.focus, 6);
    win.type_keys("hh");
    assert_eq!(win.0.state.edit.focus, 6);
    win.type_keys("j0");
    assert_eq!(win.0.state.edit.focus, text.find("nested").unwrap());
    win.type_keys("j0");
    assert_eq!(win.0.state.edit.focus, text.find("first").unwrap());
    win.type_keys("b");
    let at = win.0.state.edit.focus;
    assert_eq!(at, editor::lead(text, at), "b lands on text");
    // Anywhere the cursor is put inside a marker, it moves to the text.
    for i in 0..6 {
        win.0.update(|s, _| s.edit.set_caret(i));
        win.step();
        assert_eq!(win.0.state.edit.focus, 6);
    }
}
#[test]
fn lists_behave_like_an_editor() {
    let mut win = editing("- tea\n- rice", 2);
    win.type_keys("omilk\x1b");
    assert_eq!(win.text(), "- tea\n- milk\n- rice");
    win.type_keys("Oeggs\x1b");
    assert_eq!(win.text(), "- tea\n- eggs\n- milk\n- rice");
    let mut win = editing("1. a\n2. b", 3);
    win.type_keys("ox\x1b");
    assert_eq!(win.text(), "1. a\n2. x\n3. b", "later items renumber");
    // Tab nests, and Backspace right after a marker removes it.
    let mut win = editing("- a\n- b", 6);
    win.type_keys("i");
    win.send(Key::Tab);
    assert_eq!(win.text(), "- a\n  - b");
    win.0.key(KeyEvent {
        mods: Mods {
            shift: true,
            ..Default::default()
        },
        key: Key::Tab,
    });
    win.step();
    assert_eq!(win.text(), "- a\n- b");
    win.send(Key::Backspace);
    assert_eq!(win.text(), "- a\nb");
    // ⌘↩ adds a box, then ticks it.
    let mut win = editing("- a", 2);
    for want in ["- [ ] a", "- [x] a", "- [ ] a"] {
        win.0.key(KeyEvent {
            mods: Mods {
                cmd: true,
                ..Default::default()
            },
            key: Key::Enter,
        });
        win.step();
        assert_eq!(win.text(), want);
        assert_eq!(win.0.state.edit.focus, want.len() - 1);
    }
    let mut win = editing("a word", 3);
    win.send(Key::Command('b'));
    assert_eq!(win.text(), "a **word**");
}
#[test]
fn home_searches_in_place() {
    let mut win = Window::new();
    win.type_keys("/ferry");
    assert_eq!(win.0.state.model.page, "all");
    assert_eq!(win.0.state.model.notes.len(), 1);
    win.send(Key::Escape);
    assert!(!win.0.state.finding);
    assert_eq!(win.0.state.model.notes.len(), 12);
    // Keys drive the list again.
    win.type_keys("j");
    assert_eq!(win.0.state.selected, Some(1));
    win.click("find");
    // Clicking about keeps typing in the line.
    win.0.pointer_down(6., 300.);
    win.0.pointer_up(6., 300.);
    win.step();
    win.step();
    win.type_keys("ferry\n");
    assert_eq!(
        win.0.state.current.as_ref().unwrap().title,
        "The first ferry"
    );
    win.click("all");
    win.send(Key::Command('k'));
    win.type_keys(">zoom in\n");
    assert_eq!(win.0.state.settings.zoom, 1.1);
    assert_eq!(win.0.state.model.page, "all");
}
#[test]
fn searching_inside_notes_is_a_choice() {
    let mut win = Window::new();
    win.send(Key::Command('k'));
    win.type_keys("lanterns");
    assert!(win.0.state.model.notes.is_empty());
    win.0.key(KeyEvent {
        mods: Mods {
            cmd: true,
            shift: true,
            ..Default::default()
        },
        key: Key::Command('k'),
    });
    win.step();
    win.step();
    let n = &win.0.state.model.notes[0];
    assert_eq!(n.title, "Kyoto after dark");
    let [a, b] = n.marks[0];
    assert_eq!(n.line[a..b].to_lowercase(), "lanterns");
    win.click("inside");
    assert!(win.0.state.model.notes.is_empty());
    assert_eq!(win.focused().as_deref(), Some("home-query"));
}
#[test]
fn fuzzy_rejects_scattered_letters() {
    let hit = |t, q| workspace::fuzzy(t, q).is_some();
    assert!(hit("Kyoto after dark", "kyad"));
    assert!(hit("Kyoto after dark", "dark kyo"));
    assert!(hit("Golden hour", "gldn"));
    assert!(hit("散歩の記録", "記録"));
    assert!(!hit(
        "It is an abstract high level general form of module on design",
        "golnd"
    ));
    assert!(!hit("Kyoto after dark", "kyz"));
}
#[test]
fn animations_can_be_switched_off() {
    let mut win = Window::new();
    win.0.update(|s, tx| s.dispatch("motion", tx).unwrap());
    win.step();
    assert!(!win.0.state.settings.motion);
    win.send(Key::Command('k'));
    win.type_keys("ferry\n");
    assert!(win.0.find("editor").is_some());
}
/// Every scene at one size and zoom. One test each, so they run side by side.
fn scenes(size: (f32, f32), zoom: f32) {
    for (name, set) in spec().scenes {
        let mut rt = App::new(spec()).headless_runtime(size, Env::new(true, 1.));
        rt.update(|s, _| {
            set(s);
            s.settings.zoom = zoom
        });
        rt.frame(0.05);
        assert!(
            rt.find("toolbar").is_some() || rt.find("setup").is_some(),
            "{name}"
        );
    }
}
macro_rules! scene_tests {
    ($($name:ident $size:expr, $zoom:expr;)*) => {
        $(#[test]
        fn $name() {
            scenes($size, $zoom)
        })*
    };
}
scene_tests! {
    scenes_small (460., 620.), 1.;
    scenes_small_zoomed_out (460., 620.), 0.7;
    scenes_small_zoomed_in (460., 620.), 1.8;
    scenes_wide (1180., 780.), 1.;
    scenes_wide_zoomed_out (1180., 780.), 0.7;
    scenes_wide_zoomed_in (1180., 780.), 1.8;
}
/// A window wide enough for the sidebar, on a vault in `root`.
fn wide(set: impl FnOnce(&mut State) + 'static) -> Window {
    let mut rt = App::new(AppSpec {
        init: State::default,
        setup: None,
        ..spec()
    })
    .headless_runtime((1180., 780.), Env::new(true, 1.));
    rt.update(|s, _| {
        s.apply_theme();
        set(s)
    });
    rt.frame(0.);
    Window(rt, 0.)
}
#[test]
fn a_missing_folder_offers_ways_on() {
    let dir = tempdir().unwrap();
    let gone = dir.path().join("gone");
    let old = dir.path().join("old");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("kept.md"), "# Kept").unwrap();
    let (g, o) = (gone.clone(), old.clone());
    let mut win = wide(move |s| {
        s.settings.root = g.clone();
        s.settings.welcomed = true;
        s.known = vec![o];
        s.wake = Some(Arc::new(|| {}));
        s.switch_root(g)
    });
    assert_eq!(win.0.state.model.page, "missing");
    assert!(win.0.state.error.is_empty(), "no dead-end dialog");
    // Shortcuts for pages that need notes do nothing yet.
    win.send(Key::Command('n'));
    win.send(Key::Command('k'));
    assert_eq!(win.0.state.model.page, "missing");
    // Choose a folder, Look again, then the folder known from before.
    win.click("place-1");
    assert_eq!(win.0.state.model.page, "missing");
    win.type_keys("j\n");
    win.step();
    assert_eq!(win.0.state.model.page, "all");
    assert_eq!(win.0.state.settings.root, old);
    // A folder that comes back opens on Look again.
    let g = gone.clone();
    win.0.update(move |s, _| {
        s.settings.root = g.clone();
        s.switch_root(g)
    });
    win.step();
    assert_eq!(win.0.state.model.page, "missing");
    fs::create_dir(&gone).unwrap();
    win.click("place-1");
    assert_eq!(win.0.state.model.page, "all");
}
#[test]
fn the_first_run_sets_up_a_folder_theme_and_keys() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Notes");
    let r = root.clone();
    let mut win = wide(move |s| {
        s.wake = Some(Arc::new(|| {}));
        s.known = vec![];
        s.welcome();
        // Stands in for the default folder in Documents.
        s.action = format!("setup-root:{}", r.display())
    });
    win.step();
    win.step();
    assert_eq!(win.0.state.step, 1);
    assert!(!root.exists(), "nothing is written before the last step");
    win.send(Key::Right);
    assert_eq!(win.0.state.settings.theme, finder::THEMES[1].id);
    win.send(Key::Enter);
    assert_eq!(win.0.state.step, 2);
    win.send(Key::Escape);
    assert_eq!(win.0.state.step, 1);
    win.send(Key::Enter);
    win.click("place-0");
    win.step();
    let s = &win.0.state;
    assert_eq!(s.model.page, "all");
    assert!(!s.settings.vim && s.settings.welcomed);
    assert!(root.join("Welcome.md").exists());
}
#[test]
fn an_existing_folder_gets_no_welcome_note() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_owned();
    let mut win = wide(move |s| {
        s.wake = Some(Arc::new(|| {}));
        s.welcome();
        s.action = format!("setup-root:{}", root.display())
    });
    win.step();
    win.type_keys("\n\n");
    win.step();
    assert_eq!(win.0.state.model.page, "all");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
#[test]
fn the_sidebar_opens_notes_and_keeps_the_keyboard() {
    let mut win = wide(|s| {
        *s = State::demo();
        s.model.page = "all".into();
        s.refresh()
    });
    assert!(win.0.find("sidebar").is_some());
    // Home lists every note itself, so the sidebar keeps to folders there.
    let id = win.0.state.recent[1].id.clone();
    let row = format!("recent-{id}");
    assert!(win.0.find(&row).is_none());
    win.type_keys("\n");
    // Each note is listed once: pinned, or else recent.
    assert!(!win.0.state.shelf.is_empty());
    for n in &win.0.state.shelf {
        assert!(win.0.state.recent.iter().all(|r| r.id != n.id));
    }
    win.click(&row);
    assert_eq!(win.0.state.current.as_ref().unwrap().id, id);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.click("side-Travel");
    assert_eq!(win.0.state.model.folder, "Travel");
    win.send(Key::Command('\\'));
    assert!(win.0.find("sidebar").is_none_or(|(x, _)| x > 60.));
    assert!(!win.0.state.settings.sidebar);
}
#[test]
fn errors_have_buttons() {
    let mut win = editing("text", 0);
    win.0
        .update(|s, _| s.error = "Skipped 2 unreadable files or folders".into());
    win.step();
    win.click("dismiss");
    assert!(win.0.state.error.is_empty());
    win.0.update(|s, _| s.error = "Again".into());
    win.step();
    win.send(Key::Enter);
    assert!(win.0.state.error.is_empty());
}

/// A window on a real folder with one note open.
fn on_disk(root: &std::path::Path, open: &str) -> Window {
    let (root, open) = (root.canonicalize().unwrap(), open.to_owned());
    let mut win = Window::new();
    win.0.update(move |s, tx| {
        s.demo = false;
        s.tabs.clear();
        s.current = None;
        s.settings.root = root;
        s.library = Library::load(&s.settings.root).unwrap();
        s.refresh();
        s.dispatch(&format!("open:{open}"), tx).unwrap()
    });
    win.step();
    win.step();
    win
}
#[test]
fn the_header_renames_the_file() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    std::fs::write(r.join("image tests.md"), "First line\nSecond").unwrap();
    std::fs::write(r.join("Taken.md"), "Other").unwrap();
    let mut win = on_disk(r, "image tests.md");
    let names = || {
        let mut v: Vec<_> = std::fs::read_dir(r)
            .unwrap()
            .map(|x| x.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    };
    let set = |win: &mut Window, name: &str| {
        win.click("title");
        assert_eq!(win.focused().as_deref(), Some("title"));
        let len = win.0.state.title.text.len();
        win.0.update(move |s, _| s.title.set_selection(0, len));
        win.type_keys(name)
    };
    // Letters go to the header, not to Vim, and Return hands the keyboard back.
    set(&mut win, "djk notes");
    assert_eq!(win.text(), "First line\nSecond");
    win.send(Key::Enter);
    assert_eq!(names(), ["Taken.md", "djk notes.md"]);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    assert_eq!(win.0.state.tab_note(0).title, "djk notes");
    // Only the capitals.
    set(&mut win, "DJK Notes");
    win.send(Key::Enter);
    assert_eq!(names(), ["DJK Notes.md", "Taken.md"]);
    // Escape keeps the old name.
    set(&mut win, "never");
    win.send(Key::Escape);
    assert_eq!(win.0.state.title.text, "DJK Notes");
    assert_eq!(names(), ["DJK Notes.md", "Taken.md"]);
    // A name in use is refused, and nothing is lost.
    set(&mut win, "Taken");
    win.send(Key::Enter);
    assert!(win.0.state.error.contains("already a note"));
    assert_eq!(names(), ["DJK Notes.md", "Taken.md"]);
    win.send(Key::Escape);
    // Clicking back into the text keeps the name too.
    set(&mut win, "Kept");
    win.click("editor");
    assert_eq!(names(), ["Kept.md", "Taken.md"]);
    // Leaving for home by shortcut also does.
    set(&mut win, "Home");
    win.0.key(KeyEvent {
        mods: rune::Mods {
            cmd: true,
            shift: true,
            ..Default::default()
        },
        key: Key::Command('h'),
    });
    win.step();
    win.step();
    assert_eq!(names(), ["Home.md", "Taken.md"]);
    assert_eq!(
        std::fs::read_to_string(r.join("Home.md")).unwrap(),
        "First line\nSecond"
    );
}
#[test]
fn up_from_the_first_letter_reaches_the_header() {
    let mut win = editing("alpha", 0);
    win.send(Key::Up);
    assert_eq!(win.focused().as_deref(), Some("title"));
    win.send(Key::Down);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    // A note with a heading of its own is titled in its text.
    let mut win = editing("# Own\n\ntext", 0);
    assert!(win.0.find("title").is_none());
    win.send(Key::Up);
    assert_eq!(win.focused().as_deref(), Some("editor"));
}
#[test]
fn settings_show_one_section_at_a_time() {
    let mut win = Window::new();
    win.send(Key::Command(','));
    assert!(win.0.find("sheet-more/glass").is_some());
    assert!(win.0.find("sheet-more/vim").is_none());
    win.click("section-1");
    assert!(win.0.find("sheet-more/vim").is_some());
    assert!(win.0.find("sheet-more/glass").is_none());
    win.send(Key::Tab);
    assert_eq!(panels::section_at(&win.0.state), 2);
    // Moving past the last row goes on to the next section.
    win.type_keys("jjj");
    assert_eq!(panels::section_at(&win.0.state), 3);
}

/// A sample note open in the living theme at a fixed hour.
fn dusk() -> Window {
    let mut win = editing("Some words", 0);
    win.0.update(|s, _| s.day.fixed = Some(17.9));
    win.step();
    win
}
/// Type letters a quarter of a second apart.
fn write_for(win: &mut Window, seconds: f64) {
    for _ in 0..(seconds * 4.) as usize {
        win.0.frame(0.25);
        win.0.key(KeyEvent {
            mods: Mods::default(),
            key: Key::Text("a".into()),
        });
    }
    win.0.frame(0.);
}
#[test]
fn steady_typing_brings_the_hush_and_the_pointer_lifts_it() {
    let mut win = dusk();
    win.type_keys("i");
    write_for(&mut win, 1.5);
    assert!(!win.0.state.hushed(), "a few letters change nothing");
    // A long pause starts the count again.
    win.0.frame(5.);
    write_for(&mut win, 1.5);
    assert!(!win.0.state.hushed());
    write_for(&mut win, 2.);
    assert!(win.0.state.hushed());
    // A nudge of the desk isn't a wish to leave.
    win.0.update(|s, _| {
        s.stir(300., 300.);
        s.stir(303., 302.)
    });
    assert!(win.0.state.hushed());
    win.0.update(|s, _| s.stir(330., 300.));
    assert!(!win.0.state.hushed());
    // Going somewhere ends it too.
    win.0.frame(5.);
    write_for(&mut win, 3.5);
    assert!(win.0.state.hushed());
    win.0.update(|s, _| s.act("all"));
    win.step();
    win.step();
    assert_eq!(win.0.state.model.page, "all");
    assert!(!win.0.state.hushed());
}
#[test]
fn the_hush_can_be_called_and_turned_off() {
    let mut win = dusk();
    win.send(Key::Command('.'));
    assert!(win.0.state.hushed());
    win.send(Key::Command('.'));
    assert!(!win.0.state.hushed());
    win.0.update(|s, _| s.settings.hush = false);
    win.type_keys("i");
    write_for(&mut win, 5.);
    assert!(!win.0.state.hushed(), "it never comes by itself when off");
    win.send(Key::Command('.'));
    assert!(win.0.state.hushed(), "but it can still be called");
    // A dialog needs the window back.
    win.0.update(|s, tx| s.dispatch("more", tx).unwrap());
    assert!(!win.0.state.hushed());
}
#[test]
fn a_note_is_shown_in_the_light_it_was_written_in() {
    let mut n = State::demo().library.notes[0].clone();
    n.content = "---\ncreated: 2024-03-09T05:45\n---\nText".into();
    n.light();
    assert_eq!(n.hour, 5.75);
    assert!(n.written.ends_with("9 Mar 2024"), "{}", n.written);
    n.content = "---\ndate: \"2024-03-09 22:30\"\n---\n".into();
    n.light();
    assert_eq!(n.hour, 22.5);
    // A date in the text, or one without a time, isn't the note's own hour.
    use chrono::TimeZone;
    let born = chrono::Local
        .with_ymd_and_hms(2025, 6, 1, 14, 30, 0)
        .unwrap();
    for text in ["date: 2024-03-09 22:30", "---\ndate: 2024-03-09\n---\n"] {
        n.content = text.into();
        n.born = Some(born.into());
        n.light();
        assert_eq!(n.hour, 14.5, "{text}");
        assert!(n.written.ends_with("1 Jun 2025"), "{}", n.written);
    }

    let mut win = dusk();
    win.0.update(|s, _| s.current.as_mut().unwrap().hour = 5.75);
    assert_eq!(win.0.state.light(), 5.75);
    let dawn = win.0.state.palette().bg;
    win.0.update(|s, tx| s.dispatch("all", tx).unwrap());
    assert_eq!(win.0.state.light(), 17.9, "home keeps the real hour");
    assert_ne!(win.0.state.palette().bg, dawn);
}
#[test]
fn saving_keeps_the_day_a_note_was_first_written() {
    use std::os::macos::fs::FileTimesExt;
    let d = tempdir().unwrap();
    let r = d.path().canonicalize().unwrap();
    let path = r.join("old.md");
    fs::write(&path, "Before").unwrap();
    let born = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_created(born))
        .unwrap();
    let before = Library::load(&r).unwrap().notes[0].clone();
    for (was, text) in [("Before", "Once"), ("Once", "Twice")] {
        vault::write(&r, "old.md", was, text).unwrap();
    }
    assert_eq!(fs::metadata(&path).unwrap().created().unwrap(), born);
    let after = Library::load(&r).unwrap().notes[0].clone();
    assert_eq!(after.content.as_ref(), "Twice");
    assert_eq!(after.born, Some(born));
    assert_eq!((after.hour, &after.written), (before.hour, &before.written));
    assert!(after.modified > before.modified);
}
#[test]
fn a_played_day_returns_to_now_and_any_key_ends_it() {
    let mut win = dusk();
    win.0.update(|s, tx| {
        s.dispatch("all", tx).unwrap();
        s.dispatch("day", tx).unwrap()
    });
    win.step();
    let mut hours = vec![];
    for _ in 0..8 {
        win.0.frame(1.);
        hours.push(win.0.state.hour())
    }
    assert!(hours.windows(2).all(|h| h[0] != h[1]), "{hours:?}");
    win.0.frame(9.);
    win.step();
    assert_eq!(win.0.state.hour(), 17.9);
    // Escape ends it early and does nothing else.
    win.0.update(|s, tx| s.dispatch("day", tx).unwrap());
    win.step();
    win.0.frame(3.);
    assert_ne!(win.0.state.hour(), 17.9);
    win.0.key(KeyEvent {
        mods: Mods::default(),
        key: Key::Escape,
    });
    win.step();
    assert_eq!(win.0.state.hour(), 17.9);
    assert_eq!(win.0.state.model.page, "all");
}
#[test]
fn the_page_under_the_sky_can_be_dark_pale_or_follow_the_day() {
    let mut win = dusk();
    let mut look = |page: &str, hour: f32| {
        let page = page.to_owned();
        win.0.update(move |s, _| {
            s.settings.page = page;
            s.day.fixed = Some(hour)
        });
        win.step();
        win.step();
        win.0.state.model.light
    };
    for hour in [0., 6., 12., 20.] {
        assert!(!look("dark", hour));
        assert!(look("light", hour));
    }
    assert!(look("day", 12.));
    assert!(!look("day", 23.));
}
#[test]
fn a_note_can_leave_its_own_light_and_come_back() {
    let mut win = dusk();
    assert_eq!(win.0.state.note_banner(), day::OWN);
    win.0
        .update(|s, tx| s.dispatch("note-banner:1", tx).unwrap());
    assert_ne!(win.0.state.note_banner(), day::OWN);
    win.0
        .update(|s, tx| s.dispatch("note-banner:-1", tx).unwrap());
    assert_eq!(win.0.state.note_banner(), day::OWN);
    // The painted themes have no hours of their own.
    win.0.update(|s, _| {
        s.settings.theme = "washi".into();
        s.apply_theme()
    });
    assert_ne!(win.0.state.note_banner(), day::OWN);
}
