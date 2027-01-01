use super::*;
use rune::{App, Env, Mods, Runtime};
use std::fs;
use tempfile::tempdir;

struct Window(Runtime<State>, f64);
impl Window {
    fn new() -> Self {
        Self::sized(800., 560.)
    }
    fn sized(w: f32, h: f32) -> Self {
        let mut rt = App::new(AppSpec {
            init: || {
                let mut s = State::demo();
                s.model.page = "all".into();
                s.refresh();
                s
            },
            ..spec()
        })
        .headless_runtime((w, h), Env::new(true, 1.));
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
    win.0.update(|s, _| s.act("theme"));
    win.step();
    win.step();
    assert!(win.0.find("dialog-theme").is_some());
    // The current theme is listed first and holds the cursor.
    assert_eq!(win.0.state.pick, 0);
    assert_eq!(win.0.state.picked().as_deref(), Some("hush-dark"));
    win.type_keys("tokyo");
    win.click("pick-0");
    assert!(win.0.state.panel.is_empty());
    assert_eq!(win.0.state.settings.theme, "tokyo-night");
    win.click("foot-more");
    assert_eq!(win.0.state.panel, "more");
    win.0.update(|s, _| s.act("capture"));
    win.step();
    win.step();
    win.type_keys("書く");
    assert_eq!(win.0.state.capture.text, "書く");
    win.send(Key::Escape);
    assert!(win.0.state.panel.is_empty());
    win.send(Key::Command('n'));
    win.send(Key::Enter);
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
    // The name is the file's. The page is for the writer to begin.
    assert_eq!(win.0.state.title.text, "雪月花");
    assert_eq!(win.0.state.edit.text, "")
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
    #[cfg(unix)]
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
/// A window with the keymaps of a file, in a note.
fn mapped(lua: &str, text: &str) -> Window {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.keymaps.take(lua);
        assert_eq!(s.keymaps.problem, None);
        s.demo_editor();
        s.edit = TextEdit::new(text);
        s.edit.set_caret(0);
        tx.focus("editor", false)
    });
    win.step();
    win
}
#[test]
fn keymaps_replace_the_built_in_ones() {
    let d = tempdir().unwrap();
    fs::write(
        d.path().join("init.lua"),
        r#"keymap.set("i","jk","<Esc>")
-- keymap.set("n","x","y")
keymap.set("n","cw","yiw")
keymap.set("n","cp",'"_ci"<C-r>"<Esc>')"#,
    )
    .unwrap();
    // What older versions read from Neovim is written down as keymaps and works the same.
    let lua = keymap::from_neovim(d.path());
    assert_eq!(lua.lines().count(), 3);
    assert!(lua.lines().all(keymap::plain));
    let mut win = mapped(&lua, "hush \"old\"");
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
    // Without keymaps they are Vim's own.
    let mut win = mapped("", "one two");
    win.type_keys("cwsix\x1b");
    assert_eq!(win.0.state.edit.text, "six two");
    win.type_keys("Ajk");
    assert!(win.0.state.edit.text.ends_with("jk"));
}
#[test]
fn keymaps_wait_and_give_keys_back() {
    let lua = r#"
hush.g.mapleader = ","
hush.keymap.set("n", "gz", "dd")
hush.keymap.set("n", "<leader>x", "x")
hush.keymap.set("n", "Q", "x")
hush.keymap.set("n", "Qq", "dd")
hush.keymap.set({ "n", "v" }, "H", "^")
hush.keymap.set("n", "s", "<Nop>")
hush.keymap.set("i", "teh", "the")
hush.keymap.set("i", "<C-l>", "<Right>")
"#;
    let mut win = mapped(lua, "one\ntwo\nthree\nfour");
    win.type_keys("g");
    assert_eq!(win.0.state.keymaps.pending(), "g");
    win.type_keys("z");
    assert_eq!(win.0.state.edit.text, "two\nthree\nfour");
    // `gg` isn't one, so it still goes to the top, and an operator keeps its own keys.
    win.type_keys("Ggg,x");
    assert_eq!(win.0.state.edit.text, "wo\nthree\nfour");
    win.type_keys("dgg");
    assert_eq!(win.0.state.keymaps.pending(), "");
    // The short one runs when nothing follows it.
    let mut win = mapped(lua, "one\ntwo\nthree");
    win.type_keys("Q");
    assert_eq!(win.0.state.edit.text, "one\ntwo\nthree");
    win.1 += 1.2;
    win.step();
    win.step();
    assert_eq!(win.0.state.edit.text, "ne\ntwo\nthree");
    win.type_keys("Qq");
    assert_eq!(win.0.state.edit.text, "two\nthree");
    win.type_keys("Qj");
    assert_eq!(
        win.0.state.edit.text, "wo\nthree",
        "then the next key as usual"
    );
    win.type_keys("sA teh");
    assert_eq!(win.0.state.edit.text, "wo\nthree the");
    // A macro types what the keymap left.
    let mut win = mapped(lua, "a\nb");
    win.type_keys("qqA teh\x1bjq@q");
    assert_eq!(win.0.state.edit.text, "a the\nb the");
    win.type_keys("vH");
    assert_eq!(win.0.state.vim.mode(), vim::Mode::Visual);
}
#[test]
fn keymaps_run_commands_and_functions() {
    let lua = r#"
hush.keymap.set("*", "<D-S-j>", "<Cmd>today<CR>", { desc = "Today" })
hush.keymap.set("h", "gs", "<Cmd>settings<CR>")
hush.keymap.set("n", "<leader>v", ":theme vague<CR>")
for i = 1, 3 do
  hush.keymap.set("n", "<leader>" .. i, i .. "x", { desc = "Cut " .. i })
end
hush.keymap.set("n", "<leader>d", function()
  hush.keys("ggO")
  hush.insert("<b> " .. hush.date("%Y"))
  hush.keys("<Esc>")
  hush.cmd("line-numbers")
end, { desc = "Date" })
"#;
    let mut win = mapped(lua, "abcdef");
    assert_eq!(win.0.state.keymaps.maps.len(), 7);
    win.type_keys(" 3");
    assert_eq!(win.0.state.edit.text, "def");
    win.type_keys(" v");
    assert_eq!(win.0.state.settings.theme, "vague");
    let year = chrono::Local::now().format("%Y").to_string();
    win.type_keys(" d");
    assert_eq!(win.0.state.edit.text, format!("<b> {year}\ndef"));
    assert!(win.0.state.settings.lines && !win.0.state.vim.insert);
    win.0.update(|s, tx| s.goto("all", tx));
    win.step();
    win.type_keys("gs");
    assert_eq!(win.0.state.panel, "more");
}
#[test]
fn a_keymap_file_reaches_nothing_and_always_ends() {
    let mut k = keymap::Keymaps::default();
    k.take("hush.keymap.set('i', 'jk', '<Esc>')");
    for (lua, line, words) in [
        ("\nlocal x = = 2", 2, "unexpected"),
        ("io.open('/etc/passwd')", 1, "nil"),
        ("os.execute('ls')", 1, "nil"),
        ("require('plugins')", 1, "only keymaps.lua"),
        ("while true do end", 1, "never comes"),
        ("local t = 'x'\nwhile true do t = t .. t end", 2, "memory"),
        ("hush.keymap.set('n', 'x', '<Cmd>fly<CR>')", 1, "no command"),
        ("hush.keymap.set('q', 'x', 'y')", 1, "isn’t one of"),
        ("hush.keymap.set('*', 'x', '<Cmd>new<CR>')", 1, "typing"),
        ("hush.keymap.set('h', 'x', 'dd')", 1, "command"),
        ("hush.keymap.set('n', '<Foo>', 'dd')", 1, "isn’t a key"),
    ] {
        k.take(lua);
        let (at, said) = k.problem.clone().unwrap_or_else(|| panic!("{lua}"));
        assert!(said.contains(words), "{lua}: {said}");
        assert!(at == line || words == "memory", "{lua}: line {at}");
    }
    // One bad line doesn't take the others with it.
    k.take("hush.keymap.set('n', 'x', '<Cmd>fly<CR>')\nhush.keymap.set('n', 'X', 'dd')");
    assert_eq!((k.maps.len(), k.problem.unwrap().0), (1, 1));
}
#[test]
fn settings_and_the_file_are_one() {
    let d = tempdir().unwrap();
    let path = d.path().join("hush/keymaps.lua");
    let mut win = Window::new();
    win.0.update(|s, _| s.keymaps.path = Some(path.clone()));
    let read = || fs::read_to_string(&path).unwrap();
    // Press the keys, say what they do.
    win.0.update(|s, _| s.act("keymap-new"));
    win.step();
    win.step();
    assert!(win.0.state.catching());
    let chord = |k: &str, shift| KeyEvent {
        key: Key::Command(k.chars().next().unwrap()),
        mods: Mods {
            cmd: true,
            shift,
            ..Default::default()
        },
    };
    win.0.key(chord("j", true));
    win.step();
    win.step();
    assert!(!win.0.state.catching());
    win.type_keys("today");
    win.send(Key::Enter);
    assert_eq!(win.0.state.panel, "");
    let line = r#"hush.keymap.set("*", "<S-D-j>", "<Cmd>today<CR>", { desc = "Today’s note" })"#;
    assert!(read().starts_with("-- Keymaps for Hush"));
    assert_eq!(read().lines().last(), Some(line));
    assert_eq!(win.0.state.keymaps.maps.len(), 1);
    // A line written by hand is there as soon as the file is looked at.
    let by_hand = read() + "for _, k in ipairs({ 'K' }) do\n  hush.keymap.set('n', k, '5k')\nend\n";
    fs::write(&path, by_hand).unwrap();
    win.0.update(|s, tx| s.check_keymaps(tx));
    assert_eq!(win.0.state.keymaps.maps.len(), 2);
    // Change the first from the list.
    win.0.update(|s, _| s.act("keymaps"));
    win.step();
    win.step();
    win.send(Key::Enter);
    assert_eq!(win.0.state.panel, "keymap");
    win.type_keys("settings");
    win.send(Key::Enter);
    assert_eq!(win.0.state.panel, "keymaps");
    assert!(read().contains("\"<Cmd>settings<CR>\", { desc = \"Settings\" }"));
    assert!(!read().contains("today") && read().contains("'5k'"));
    // Remove both: a plain line goes, and the loop is answered by a line of its own.
    win.press(Key::Backspace, "cmd");
    assert!(!read().contains("settings<CR>"));
    win.press(Key::Backspace, "cmd");
    assert!(win.0.state.keymaps.maps.is_empty());
    assert_eq!(read().lines().last(), Some("hush.keymap.del(\"n\", \"K\")"));
    // While the file is broken the last keymaps stay, and nothing is written over it.
    win.0.update(|s, _| {
        s.keymaps
            .write(None, Some("hush.keymap.set(\"n\", \"X\", \"dd\")"))
            .unwrap()
    });
    let broken = read() + "oops(";
    fs::write(&path, &broken).unwrap();
    win.0.update(|s, tx| s.check_keymaps(tx));
    assert_eq!(win.0.state.keymaps.maps.len(), 1);
    assert!(win.0.state.keymaps.problem.is_some());
    win.0
        .update(|s, _| assert!(s.keymaps.write(None, Some("oops()")).is_err()));
    assert_eq!(read(), broken);
}
#[cfg(unix)]
#[test]
fn a_linked_keymap_file_stays_a_link() {
    let d = tempdir().unwrap();
    let (real, link) = (d.path().join("dotfiles.lua"), d.path().join("keymaps.lua"));
    fs::write(&real, "-- mine\n").unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut k = keymap::Keymaps::default();
    k.path = Some(link.clone());
    k.write(None, Some(&keymap::sentence('i', "jj", "<Esc>", "")))
        .unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .starts_with("-- mine\nhush")
    );
    assert!(k.escapes("aj", "j") && !k.escapes("a", "j"));
}
#[test]
fn keys_are_written_and_read_alike() {
    for (text, sign) in [
        ("<C-S-j>", "⌃⇧J"),
        ("<S-D-j>", "⇧⌘J"),
        ("<A-Left>", "⌥←"),
        ("<Space>", "space"),
        ("<lt>", "<"),
        ("J", "J"),
        ("<F5>", "F5"),
        ("é", "é"),
        ("<C-,>", "⌃,"),
    ] {
        let k = keymap::strokes(text, " ").unwrap();
        assert_eq!(k.len(), 1, "{text}");
        assert_eq!(k[0].sign(), sign);
        assert_eq!(keymap::strokes(&k[0].write(), " ").unwrap(), k, "{text}");
    }
    assert_eq!(keymap::strokes("<leader>ww", ",").unwrap().len(), 3);
    assert_eq!(keymap::strokes("<C-J>", " "), keymap::strokes("<c-j>", " "));
    // On a PC, ⌘ in a shared file is Ctrl.
    os::play(os::Os::Linux);
    assert_eq!(keymap::strokes("<D-j>", " "), keymap::strokes("<C-j>", " "));
    os::play(os::Os::Mac);
    // Every command has one name in the file, and it leads back to the command.
    let all: Vec<_> = keymap::commands().map(|c| c.0).collect();
    let one: std::collections::HashSet<_> = all.iter().collect();
    assert_eq!(all.len(), one.len());
    let mut k = keymap::Keymaps::default();
    for name in all {
        k.take(&keymap::sentence('n', "x", &format!("<Cmd>{name}<CR>"), ""));
        assert_eq!(k.problem, None, "{name}");
    }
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
    win.send(Key::Enter);
    win.type_keys("Hush\x1b mr");
    assert!(win.0.state.reading);
    assert!(win.0.find("editor").is_none());
    win.click("mode");
    win.type_keys("A!");
    assert!(win.0.state.edit.text.contains("Hush!"))
}

#[test]
fn headless_all_palettes_and_long_vault() {
    let mut win = Window::new();
    let list: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../assets/themes.json")).unwrap();
    assert_eq!(list.len(), 43);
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
#[cfg(unix)]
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
        win.0.state.settings.theme, "hush-dark",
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
    win.type_keys("n\n");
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
    assert!(!win.0.state.settings.glass);
    // The theme and the grid, then Glass at the end of Appearance.
    win.type_keys("jjjjjjjjjjjj");
    win.send(Key::Enter);
    assert!(win.0.state.settings.glass);
    // Let the sheet finish scrolling to the highlighted row.
    for i in 1..40 {
        win.0.frame(i as f64 * 0.05);
    }
    win.click("sheet-more/glass");
    assert!(!win.0.state.settings.glass);
    win.type_keys("kkkkkkkkkk");
    win.send(Key::Right);
    assert_eq!(win.0.state.settings.font, "Inter", "h/l steps the font");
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
        s.dispatch("create", tx).unwrap()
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
    win.0.update(|s, tx| s.dispatch("create", tx).unwrap());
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
    // One that holds nothing is new, or waiting for its first note.
    assert_eq!(lib.folders, vec!["Empty", "Notes", "Notes/Deep"]);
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
    chord(&mut win, Key::Command('0'), true, false);
    assert_eq!(win.0.state.settings.zoom, 1.);
    assert_eq!(win.0.state.settings.size, size - 1.);
    chord(&mut win, Key::Text("0".into()), false, true);
    assert_eq!(win.0.state.settings.size, 16.);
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
    // The folder picker moves with the arrows and filters on Enter.
    win.type_keys("f");
    assert_eq!(win.0.state.panel, "folder");
    win.send(Key::Down);
    win.send(Key::Enter);
    assert_eq!(win.0.state.model.folder, win.0.state.library.folders[0]);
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
    assert_eq!(win.0.state.picked().as_deref(), Some("Geist"));
    win.send(Key::Down);
    assert_eq!(win.0.state.face, "Inter", "arrows preview the font");
    assert_eq!(win.0.state.settings.font, "Geist");
    win.send(Key::Escape);
    assert_eq!(win.0.state.face, "Geist", "escape restores it");
    win.0.update(|s, tx| s.dispatch("font", tx).unwrap());
    win.step();
    win.type_keys("host");
    win.send(Key::Enter);
    assert_eq!(win.0.state.settings.font, "Host Grotesk");
    assert!(win.0.state.panel.is_empty());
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
    editing_in(Window::new(), text, at)
}
fn editing_in(mut win: Window, text: &str, at: usize) -> Window {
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
    let other = win.0.state.tab_note(0).id.clone();
    win.click(&format!("shut-{other}"));
    assert_eq!(win.0.state.tabs.len(), 1);
    win.send(Key::Command('w'));
    assert_eq!(win.0.state.model.page, "all");
}
#[test]
fn the_note_keeps_the_keyboard() {
    let mut win = editing("alpha beta", 0);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    for button in ["facts", "mode", "toolbar", "status"] {
        win.click(button);
        assert_eq!(win.focused().as_deref(), Some("editor"), "after {button}");
    }
    // The empty margin beside the text.
    win.0.pointer_down(6., 440.);
    win.0.pointer_up(6., 440.);
    win.step();
    assert_eq!(win.focused().as_deref(), Some("editor"));
    // And the empty page under it.
    win.0.pointer_down(400., 440.);
    win.0.pointer_up(400., 440.);
    win.step();
    // The click puts the cursor on the last letter, never past it.
    win.type_keys("x");
    assert_eq!(win.text(), "alpha bet");
    win.type_keys("0");
    assert_eq!(win.focused().as_deref(), Some("editor"));
    for panel in ["theme", "more"] {
        win.0.update(move |s, _| s.act(panel));
        win.step();
        win.step();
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
    win.0.update(|s, _| s.act("all"));
    win.step();
    win.step();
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
    win.click("deep");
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
        s.welcome()
    });
    win.send(Key::Enter);
    assert_eq!(win.0.state.step, 1);
    // Stands in for the default folder in Documents.
    win.0
        .update(move |s, _| s.act(&format!("setup-root:{}", r.display())));
    win.step();
    win.step();
    assert_eq!(win.0.state.step, 2);
    assert!(!root.exists(), "nothing is written before the last step");
    win.send(Key::Right);
    assert_eq!(win.0.state.settings.theme, "hush-light");
    win.send(Key::Enter);
    assert_eq!(win.0.state.step, 3);
    win.send(Key::Escape);
    assert_eq!(win.0.state.step, 2);
    win.send(Key::Enter);
    // The capture step: a new shortcut is pressed, not typed.
    win.type_keys("j");
    win.send(Key::Command('c'));
    assert_eq!(win.0.state.settings.shortcut, "cmd+shift+space");
    win.press(Key::Text("j".into()), "ctrl alt");
    assert_eq!(win.0.state.settings.shortcut, "ctrl+alt+j");
    win.type_keys("k");
    win.send(Key::Enter);
    assert_eq!(win.0.state.step, 4);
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
    win.type_keys("\n\n\n");
    win.step();
    assert_eq!(win.0.state.model.page, "all");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
#[test]
fn the_sidebar_opens_notes_and_keeps_the_keyboard() {
    let mut win = wide(|s| {
        *s = State::demo();
        s.settings.sidebar = true;
        s.model.page = "all".into();
        s.refresh()
    });
    assert!(win.0.find("side-panel").is_some());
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
    // A heading in the text is the writer's own, so the name stands over it just the same.
    let mut win = editing("# Own\n\ntext", 0);
    assert!(win.0.find("title").is_some());
    win.send(Key::Up);
    assert_eq!(win.focused().as_deref(), Some("title"));
}
#[test]
fn settings_show_one_section_at_a_time() {
    let mut win = Window::new();
    win.send(Key::Command(','));
    assert!(win.0.find("sheet-more/themes").is_some());
    win.click("section-1");
    assert!(win.0.find("sheet-more/glass").is_some());
    assert!(win.0.find("sheet-more/vim").is_none());
    win.click("section-2");
    assert!(win.0.find("sheet-more/vim").is_some());
    assert!(win.0.find("sheet-more/glass").is_none());
    win.send(Key::Tab);
    assert_eq!(panels::section_at(&win.0.state), 3);
    // Moving past the last row goes on to the next section.
    win.type_keys("jjj");
    assert_eq!(panels::section_at(&win.0.state), 4);
}

fn dusk() -> Window {
    editing("Some words", 0)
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
fn the_bars_stay_however_long_you_type() {
    let mut win = dusk();
    win.type_keys("i");
    write_for(&mut win, 30.);
    assert!(!win.0.state.hushed(), "only ⌘. puts them away");
    assert!(win.0.find("status").is_some());
    assert!(win.0.find("toolbar").is_some());
}
#[test]
fn the_page_stands_alone_until_asked_not_to() {
    let mut win = dusk();
    win.type_keys("i");
    assert!(win.0.find("status").is_some());
    win.send(Key::Command('.'));
    assert!(win.0.state.hushed());
    assert!(win.0.find("status").is_none(), "no footer at all");
    // Moving the pointer, a dialog or the finder doesn't end it. Asking again does.
    win.0.pointer_move(300., 300.);
    win.0.pointer_move(500., 500.);
    win.step();
    win.act("keys");
    win.send(Key::Escape);
    win.send(Key::Command('k'));
    win.send(Key::Escape);
    assert!(win.0.state.hushed());
    // Home has its bars, and the note is alone again on the way back.
    win.act("all");
    assert!(!win.0.state.hushed());
    win.act("tab:0");
    assert!(win.0.state.hushed());
    win.send(Key::Command('.'));
    assert!(!win.0.state.hushed());
    assert!(win.0.find("status").is_some());
}
#[test]
#[cfg(any(target_os = "macos", windows))]
fn saving_keeps_the_day_a_note_was_first_written() {
    #[cfg(target_os = "macos")]
    use std::os::macos::fs::FileTimesExt;
    #[cfg(windows)]
    use std::os::windows::fs::FileTimesExt;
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
    assert_eq!(after.made, before.made);
    assert!(after.modified > before.modified);
}

impl Window {
    /// A key with the modifiers named, in one word each.
    fn press(&mut self, key: Key, mods: &str) {
        self.0.key(KeyEvent {
            mods: Mods {
                cmd: mods.contains("cmd"),
                ctrl: mods.contains("ctrl"),
                alt: mods.contains("alt"),
                shift: mods.contains("shift"),
                ..Default::default()
            },
            key,
        });
        self.step();
        self.step()
    }
    fn act(&mut self, what: &str) {
        let what = what.to_owned();
        self.0.update(move |s, _| s.act(&what));
        self.step();
        self.step()
    }
    fn state(&self) -> &State {
        &self.0.state
    }
    fn split(&mut self, below: bool) {
        self.press(Key::Command('d'), if below { "cmd shift" } else { "cmd" });
        // The finder asks which note. These tests want the same one again.
        if self.state().model.page == "finder" {
            let id = self.state().current.as_ref().unwrap().id.clone();
            self.act(&format!("open:{id}"))
        }
    }
}
/// Three notes on disk, the first open, in a window with room for six panes.
fn three(root: &std::path::Path) -> Window {
    for (name, text) in [
        ("a", "# A\n\naaa"),
        ("b", "# B\n\nbbb"),
        ("c", "# C\n\nccc"),
    ] {
        fs::write(root.join(format!("{name}.md")), text).unwrap()
    }
    let root = root.canonicalize().unwrap();
    let mut win = wide(move |s| {
        s.settings.welcomed = true;
        s.settings.root = root;
        s.library = Library::load(&s.settings.root).unwrap();
        s.model.page = "all".into();
        s.refresh();
        s.act("open:a.md")
    });
    win.step();
    win.step();
    win
}
#[test]
fn panes_split_three_across_three_down_and_six_in_all() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.split(false);
    win.split(false);
    assert_eq!(win.state().panes.cols.len(), 3);
    win.split(false);
    assert_eq!(win.state().panes.cols.len(), 3, "three across at most");
    assert!(win.state().toast.is_some());
    win.split(true);
    win.split(true);
    assert_eq!(win.state().panes.cols[2].len(), 3);
    win.split(true);
    assert_eq!(win.state().panes.cols[2].len(), 3, "three down at most");
    win.press(Key::Text("h".into()), "ctrl");
    win.split(true);
    assert_eq!(win.state().panes.count(), 6);
    win.split(true);
    assert_eq!(win.state().panes.count(), 6, "six in all");
    for pane in win.state().panes.cols.iter().flatten() {
        assert!(win.0.find(&format!("pane-{}", pane.uid)).is_some())
    }
    // ⌘W takes them away one by one and leaves the note open.
    for left in (2..6).rev() {
        win.send(Key::Command('w'));
        assert_eq!(win.state().panes.count(), left);
    }
    win.send(Key::Command('w'));
    assert!(!win.state().panes.split());
    assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
    assert_eq!(win.focused().as_deref(), Some("editor"));
}
#[test]
fn panes_hold_their_own_note_cursor_and_words() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.split(false);
    win.act("open:b.md");
    win.split(true);
    win.act("open:c.md");
    let shown = |win: &Window| -> Vec<String> {
        win.state()
            .panes
            .cols
            .iter()
            .flatten()
            .map(|p| p.note.clone())
            .collect()
    };
    assert_eq!(shown(&win), ["a.md", "b.md", "c.md"]);
    let here = |win: &Window| win.state().current.as_ref().unwrap().id.clone();
    // In Normal mode ⌃ with h, j, k and l moves the keyboard; the edges stay put.
    win.ctrl(Key::Text("k".into()), false);
    assert_eq!(here(&win), "b.md");
    win.ctrl(Key::Text("l".into()), false);
    assert_eq!(here(&win), "b.md");
    win.ctrl(Key::Text("h".into()), false);
    assert_eq!(here(&win), "a.md");
    // Typing goes to the live pane alone, and moving away saves it.
    win.type_keys("A!\x1b");
    let at = win.state().edit.focus;
    win.ctrl(Key::Text("l".into()), false);
    assert_ne!(here(&win), "a.md");
    assert!(
        fs::read_to_string(d.path().join("a.md"))
            .unwrap()
            .contains("aaa!")
    );
    assert_eq!(win.state().pane_text("a.md").unwrap().1, "# A\n\naaa!");
    win.ctrl(Key::Text("h".into()), false);
    assert_eq!(win.state().edit.focus, at, "the cursor is where it was");
    // While typing, ⌃H is still a backspace.
    win.type_keys("i");
    win.ctrl(Key::Text("l".into()), false);
    assert_eq!(here(&win), "a.md");
    // ⌥⌘ and an arrow work in every mode.
    win.press(Key::Right, "cmd alt");
    assert_ne!(here(&win), "a.md");
    win.press(Key::Left, "cmd alt");
    // A click moves there as well.
    let uid = win.state().panes.cols[1][1].uid;
    win.click(&format!("pane-{uid}"));
    assert_eq!(here(&win), "c.md");
    assert_eq!(win.focused().as_deref(), Some("editor"));
    // Closing a tab closes its pane.
    win.act("close-tab:1");
    assert_eq!(shown(&win), ["a.md", "c.md"]);
}
#[test]
fn panes_move_with_control_when_vim_is_off() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.0.update(|s, _| s.settings.vim = false);
    win.split(false);
    win.act("open:b.md");
    win.ctrl(Key::Text("h".into()), false);
    assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
}
#[test]
fn a_note_in_two_panes_is_one_note() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.split(false);
    win.type_keys("A!\x1b");
    win.ctrl(Key::Text("h".into()), false);
    assert!(win.text().contains("aaa!"));
    assert_eq!(win.state().tabs.len(), 1);
}
#[test]
fn a_small_window_refuses_to_split_too_far() {
    let mut win = editing("text", 0);
    for _ in 0..4 {
        win.split(false)
    }
    // 800 points hold three columns of 230 and no more.
    assert_eq!(win.state().panes.cols.len(), 3);
    win.0.set_viewport((460., 620.), 1.);
    win.step();
    assert!(win.0.find("status").is_some());
}
#[test]
fn a_dot_marks_only_changes_not_saved_yet() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    assert!(win.0.find("unsaved").is_none());
    win.type_keys("A!");
    assert!(win.0.find("unsaved").is_some());
    win.1 += 1.;
    win.step();
    win.step();
    assert!(win.0.find("unsaved").is_none());
}
#[test]
fn the_sidebar_slides_beside_the_page() {
    let mut win = wide(|s| {
        *s = State::demo();
        s.model.page = "all".into();
        s.refresh()
    });
    // Closed to begin with, so the page has the whole window.
    let edge = |win: &Window| win.0.find("all").unwrap().0;
    let shut = edge(&win);
    win.send(Key::Command('\\'));
    for _ in 0..20 {
        win.step()
    }
    let open = edge(&win);
    assert!(open > shut + 80., "{shut} {open}");
    win.send(Key::Command('\\'));
    for _ in 0..20 {
        win.step()
    }
    for _ in 0..20 {
        win.step()
    }
    assert_eq!(edge(&win), shut);
}
#[test]
fn captures_go_where_they_are_told() {
    let d = tempdir().unwrap();
    let away = tempdir().unwrap();
    fs::create_dir(d.path().join("Ideas")).unwrap();
    fs::write(d.path().join("Ideas/x.md"), "x").unwrap();
    let mut win = three(d.path());
    let there = away.path().to_owned();
    win.0.update(move |s, _| {
        assert_eq!(s.jot_place(), "Inbox");
        s.jot("one").unwrap();
        s.jot("  ").unwrap();
        s.jot("two").unwrap();
        // A folder of the vault gets a note each time, named by its first line.
        let ideas = s.settings.root.join("Ideas");
        assert!(s.jot_places().contains(&ideas));
        s.set_jot(&ideas);
        s.jot("**Bold** plan\nmore").unwrap();
        s.jot("Bold plan").unwrap();
        // Another place altogether is fine too, and never shows among the notes.
        let n = s.library.notes.len();
        s.set_jot(&there);
        s.jot("Elsewhere").unwrap();
        assert_eq!(s.library.notes.len(), n);
        // A folder that went away is an error, not a lost thought.
        s.set_jot(&there.join("gone"));
        assert!(s.jot("lost?").is_err());
    });
    let read = |p: &str| fs::read_to_string(d.path().join(p)).unwrap();
    assert_eq!(read("Inbox.md"), "# Inbox\n\none\n\ntwo\n");
    assert_eq!(read("Ideas/Bold plan.md"), "**Bold** plan\nmore\n");
    assert_eq!(fs::read_dir(d.path().join("Ideas")).unwrap().count(), 3);
    assert!(away.path().join("Elsewhere.md").exists());
}
#[test]
fn a_capture_into_the_open_inbox_keeps_what_was_typed() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("Inbox.md"), "# Inbox\n\nold").unwrap();
    let mut win = on_disk(d.path(), "Inbox.md");
    win.type_keys("A!");
    win.0.update(|s, _| s.jot("new").unwrap());
    win.step();
    assert_eq!(win.text(), "# Inbox\n\nold!\n\nnew\n");
}
#[test]
fn shortcuts_are_read_and_written_as_people_do() {
    let key = |key: Key, mods: Mods| crate::jot::recorded(&KeyEvent { mods, key });
    let m = |cmd, ctrl, alt, shift| Mods {
        cmd,
        ctrl,
        alt,
        shift,
        ..Default::default()
    };
    let text = |t: &str| Key::Text(t.into());
    assert_eq!(key(text("j"), m(false, false, false, false)), None);
    // One modifier would take ⌘C or ⌃C away from every other app.
    assert_eq!(key(Key::Command('c'), m(true, false, false, false)), None);
    assert_eq!(key(text("c"), m(false, true, false, false)), None);
    let alt_space = key(text("\u{a0}"), m(false, false, true, false));
    assert_eq!(alt_space.as_deref(), Some("alt+space"));
    let all = key(Key::Command('j'), m(true, true, true, true)).unwrap();
    assert_eq!(crate::jot::glyphs(&all), "⌃⌥⇧⌘J");
    assert_eq!(crate::jot::glyphs("cmd+shift+space"), "⇧⌘Space");
    // In Settings: Escape leaves it as it was.
    let mut win = Window::new();
    win.act("record");
    assert!(win.state().recording);
    win.send(Key::Escape);
    assert!(!win.state().recording);
    assert_eq!(win.state().settings.shortcut, "cmd+shift+space");
    win.act("record");
    win.press(text("k"), "ctrl alt");
    assert_eq!(win.state().settings.shortcut, "ctrl+alt+k");
}
/// A small picture on disk.
fn png(path: &std::path::Path) {
    fs::write(path, include_bytes!("test.jpg")).unwrap()
}
/// Wait for the thread that decodes pictures.
fn developed(win: &mut Window, file: &str) {
    for _ in 0..200 {
        win.step();
        if matches!(
            win.state().look("", file),
            Some(crate::pictures::Look::Ready(_))
        ) {
            return win.step();
        }
        std::thread::sleep(std::time::Duration::from_millis(20))
    }
    panic!("{file} never showed")
}
#[test]
fn only_the_picture_shows_and_not_its_text() {
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("Shots")).unwrap();
    png(&d.path().join("Shots/moon.jpg"));
    fs::write(d.path().join("p.md"), "ab\n![[moon.jpg|120]]\ncd").unwrap();
    // Found by its name alone, wherever it is, like Obsidian does.
    let mut win = on_disk(d.path(), "p.md");
    developed(&mut win, "moon.jpg");
    assert!(win.0.find("picture-3").is_some());
    let end = 3 + "![[moon.jpg|120]]".len();
    assert_eq!(win.state().picture_at(5), Some(3..end));
    // Going down from the first line lands on the picture, then below it.
    win.type_keys("ggj");
    assert_eq!(win.state().edit.focus, 3);
    assert!(
        win.0.find("picture-3").is_some(),
        "still a picture under the cursor"
    );
    win.type_keys("j");
    assert!(win.state().edit.focus > end);
    // Its text is shown only when asked for; moving away hides it again.
    win.type_keys("k");
    win.act("picture-text");
    assert_eq!(win.state().raw, Some(3));
    assert!(win.state().picture_at(5).is_none());
    win.type_keys("j");
    assert_eq!(win.state().raw, None);
    // It is erased whole.
    win.type_keys("kx");
    assert_eq!(win.text(), "ab\n\ncd");
    win.type_keys("u");
    assert_eq!(win.text(), "ab\n![[moon.jpg|120]]\ncd");
    win.0.update(move |s, tx| {
        s.vim.reset(false);
        s.vim.insert = true;
        s.edit.set_caret(end);
        tx.focus("editor", false)
    });
    win.step();
    win.send(Key::Backspace);
    assert_eq!(win.text(), "ab\n\ncd");
}
#[test]
fn a_picture_that_is_missing_stays_as_text() {
    let d = tempdir().unwrap();
    fs::write(
        d.path().join("p.md"),
        "![x](gone.png)\n![y](https://x.y/z.png)",
    )
    .unwrap();
    let mut win = on_disk(d.path(), "p.md");
    win.step();
    assert!(win.0.find("picture-0").is_none());
    assert!(win.state().picture_at(2).is_none());
}
#[test]
fn pictures_are_read_from_both_kinds_of_link() {
    let all: Vec<_> = crate::pictures::embeds(
        "![A cat|300](my%20cat.png \"Tom\") ![[Dog.JPG|80]] ![[note]] ![](https://a.b/c.png)",
    )
    .map(|e| (e.file, e.alt, e.wide))
    .collect();
    assert_eq!(
        all,
        [
            ("my cat.png".into(), "A cat".into(), Some(300.)),
            ("Dog.JPG".into(), "Dog.JPG".into(), Some(80.)),
        ] as [(String, String, Option<f32>); 2]
    );
}
#[test]
fn your_own_banner_can_be_moved_zoomed_and_made_shorter() {
    let d = tempdir().unwrap();
    png(&d.path().join("me.jpg"));
    let mut win = three(d.path());
    let file = d.path().join("me.jpg");
    win.0
        .update(move |s, _| s.use_banner(&file, false).unwrap());
    let id = win.state().note_banner().unwrap().to_owned();
    for _ in 0..200 {
        win.step();
        if win.state().own_banner(&id).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20))
    }
    win.step();
    assert!(win.0.find("framing").is_some());
    let key = win.state().note_key("a.md");
    let frame = |win: &Window| win.state().frame(&key);
    // Typing moves the picture and never reaches the note.
    win.type_keys("ll++");
    let f = frame(&win);
    assert!(f.x > 0.5 && f.zoom > 1.1);
    assert_eq!(win.text(), "# A\n\naaa");
    let (x, y) = win.0.find("frame-height").unwrap();
    let before = win.state().banner_height(&key);
    win.0.pointer_down(x, y);
    win.0.pointer_move(x, y - 40.);
    win.0.pointer_up(x, y - 40.);
    win.step();
    assert!(win.state().banner_height(&key) < before - 20.);
    // Its edge stays under the pointer when the app is zoomed too.
    win.0.update(|s, _| s.settings.zoom = 1.25);
    win.step();
    let (x, y) = win.0.find("frame-height").unwrap();
    let before = win.state().banner_height(&key);
    win.0.pointer_down(x, y);
    win.0.pointer_move(x, y + 25.);
    win.0.pointer_up(x, y + 25.);
    win.step();
    let now = win.state().banner_height(&key);
    assert!((now - before - 25.).abs() < 1., "{before} to {now}");
    win.0.update(|s, _| s.settings.zoom = 1.);
    win.step();
    win.click("frame-done");
    assert!(win.0.find("framing").is_none());
    let kept = frame(&win);
    // Escape puts it back the way it was.
    win.act("frame");
    win.type_keys("hhh");
    assert_ne!(frame(&win), kept);
    win.send(Key::Escape);
    assert_eq!(frame(&win), kept);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    // ⇧⌘B offers what can be done with a banner, by the arrows or by letter.
    win.press(Key::Command('b'), "cmd shift");
    assert_eq!(win.state().panel, "banner");
    win.type_keys("e");
    assert_eq!(win.state().settings.edge, "mist");
    win.type_keys("h");
    assert_eq!(win.state().settings.edge, "fade");
    win.type_keys("k\n");
    assert!(win.0.find("framing").is_some());
    win.send(Key::Escape);
    win.click("name-banner");
    assert_eq!(win.state().panel, "banner");
    win.type_keys("d");
    assert!(win.state().panel.is_empty());
    assert!(win.state().note_banner().is_none() && win.0.find("banner").is_none());
    let _ = fs::remove_file(vault::banners().join(&id));
}
#[test]
fn a_banner_must_be_a_picture() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("x.txt"), "words").unwrap();
    assert!(vault::keep_banner(&d.path().join("x.txt")).is_err());
}
#[test]
fn a_folder_without_markdown_says_so_kindly() {
    let d = tempdir().unwrap();
    for i in 0..3 {
        png(&d.path().join(format!("{i}.jpg")))
    }
    fs::write(d.path().join("a.pdf"), "").unwrap();
    let c = lists::look_inside(d.path());
    assert_eq!((c.photos, c.papers), (3, 1));
    let (_, line) = lists::quip(&c);
    assert!(line.starts_with("3 photos"), "{line}");
    assert_eq!(lists::quip(&Default::default()).0, "No notes here.");
    let root = d.path().canonicalize().unwrap();
    let mut win = wide(move |s| {
        s.settings.welcomed = true;
        s.wake = Some(Arc::new(|| {}));
        s.switch_root(root)
    });
    for _ in 0..100 {
        win.step();
        if !win.state().loading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20))
    }
    win.step();
    assert!(win.state().library.notes.is_empty());
    assert!(win.0.find("empty").is_some());
    assert!(
        win.state().quip.1.starts_with("3 photos"),
        "{:?}",
        win.state().quip
    );
}
#[test]
fn headings_links_and_today_come_when_asked() {
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("Journal")).unwrap();
    fs::write(d.path().join("Journal/x.md"), "x").unwrap();
    fs::write(
        d.path().join("d.md"),
        "# D\n\nSee [[a|the first]].\n\n## Two\n\n```\n# not one\n```\n### Three\n",
    )
    .unwrap();
    let mut win = three(d.path());
    win.act("links");
    assert_eq!(win.state().lines.len(), 1);
    win.send(Key::Enter);
    assert_eq!(win.state().current.as_ref().unwrap().id, "d.md");
    win.press(Key::Command('l'), "cmd shift");
    let names: Vec<_> = win.state().lines.iter().map(|l| &l.title[..]).collect();
    assert_eq!(names, ["D", "Two", "Three"]);
    win.type_keys("G");
    win.send(Key::Escape);
    win.act("outline");
    win.send(Key::Down);
    win.send(Key::Enter);
    assert!(win.state().panel.is_empty());
    assert_eq!(
        &win.text()[win.state().edit.focus..][..6],
        "## Two",
        "{}",
        win.state().edit.focus
    );
    // Today's note is written once and found again.
    win.act("today");
    let id = win.state().current.as_ref().unwrap().id.clone();
    let day = chrono::Local::now().format("%Y-%m-%d");
    assert_eq!(id, format!("Journal/{day}.md"));
    win.act("all");
    win.act("today");
    assert_eq!(win.state().current.as_ref().unwrap().id, id);
}
#[test]
fn the_meter_counts_days_and_shows_one_at_a_time() {
    use chrono::{Days, NaiveDate};
    let mut n = State::demo().library.notes[0].clone();
    let day = |s: &str| s.parse::<NaiveDate>().unwrap();
    n.content = "---\ncreated: 2024-03-09T05:45\n---\nText".into();
    n.date_made();
    assert_eq!(n.made, Some(day("2024-03-09")));
    // A date in the text isn't the day the note was begun.
    n.content = "created: 2024-03-09".into();
    n.born = None;
    n.date_made();
    assert_eq!(n.made, None);

    let d = tempdir().unwrap();
    let mut win = three(d.path());
    let now = meter::today();
    let old = now - Days::new(3);
    win.0.update(move |s, tx| {
        // The meter is there when the picture isn't.
        s.settings.banner = "none".into();
        s.library.notes[1].made = Some(old);
        s.library.notes[2].made = Some(now);
        s.dispatch("all", tx).unwrap()
    });
    win.step();
    let days = &win.state().days;
    assert_eq!(days[&now], 3, "a note begun and written today counts once");
    assert_eq!(days[&old], 1);
    // A press shows that day's notes, another press all of them.
    win.click("day-3");
    assert_eq!(win.state().only, Some(old));
    assert_eq!(win.state().model.notes.len(), 1);
    win.click("day-3");
    assert_eq!(win.state().model.notes.len(), 3);
    // The arrows go from day to day, over the silent ones, and past today everything is back.
    win.send(Key::Left);
    assert_eq!(win.state().only, Some(now));
    win.send(Key::Left);
    assert_eq!(win.state().only, Some(old));
    win.send(Key::Left);
    assert_eq!(win.state().only, Some(old), "nothing before it");
    win.send(Key::Right);
    win.send(Key::Right);
    assert_eq!(win.state().only, None);
    win.send(Key::Left);
    win.send(Key::Escape);
    assert_eq!(win.state().only, None);
    assert_eq!(win.state().model.page, "all");
}
#[test]
fn older_settings_are_settled() {
    let load = |json: &str| serde_json::from_str::<Settings>(json).unwrap().settle();
    let s = load(
        r#"{"theme":"fuji","banner":"auto","page":"dark","home":"scroll","banners":{"a":"sumi","b":"file:me.jpg"}}"#,
    );
    assert_eq!((&s.theme[..], &s.banner[..]), ("hush-dark", "art"));
    assert_eq!(s.banners.keys().collect::<Vec<_>>(), ["b"]);
    assert_eq!(load(r#"{"theme":"washi"}"#).theme, "hush-light");
    // `none` was everybody's value before the pictures came back. Now it is a choice.
    assert_eq!(load(r#"{"banner":"none"}"#).banner, "art");
    assert_eq!(load(r#"{"banner":"none","arty":true}"#).banner, "none");
    let s = load(r#"{"theme":"tokyo-night","banner":"file:x.png","font":"Inter","size":15.0}"#);
    assert_eq!((&s.theme[..], &s.banner[..]), ("tokyo-night", "file:x.png"));
    assert_eq!((&s.font[..], s.size), ("Inter", 15.));
}
#[test]
fn the_top_bar_leads_everywhere() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    assert!(win.0.find("status").is_some() && win.0.find("far").is_some());
    win.click("bar-find");
    assert_eq!(win.state().model.page, "finder");
    win.send(Key::Escape);
    win.click("all");
    assert_eq!(win.state().model.page, "all");
    win.act("open:b.md");
    win.click("tab-a.md");
    assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
    win.click("bar-new");
    win.send(Key::Enter);
    assert_eq!(win.state().library.notes.len(), 4);
    assert_eq!(win.focused().as_deref(), Some("editor"));
}

fn pane_ids(win: &Window) -> Vec<String> {
    let cols = win.state().panes.cols.iter().flatten();
    cols.map(|p| p.note.clone()).collect()
}
#[test]
fn a_split_opens_at_once_and_asks_inside_itself() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.press(Key::Command('d'), "cmd");
    assert_eq!(pane_ids(&win), ["a.md", ""]);
    assert!(win.0.find("chooser").is_some());
    assert!(win.0.find("finder").is_none(), "not the launcher");
    assert_eq!(win.focused().as_deref(), Some("query"));
    let at = win.state().selected.unwrap();
    assert_ne!(win.state().model.notes[at].id, "a.md");
    // Escape takes the pane away, and the next note opened is not a split.
    win.send(Key::Escape);
    assert_eq!(win.state().model.page, "editor");
    assert!(!win.state().panes.split());
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.send(Key::Command('k'));
    assert!(win.0.find("finder").is_some());
    win.type_keys("c\n");
    assert!(!win.state().panes.split());
    assert_eq!(win.state().current.as_ref().unwrap().id, "c.md");
    // Chosen by name, it opens beside the first and takes the keyboard.
    win.press(Key::Command('d'), "cmd");
    win.type_keys("b\n");
    assert_eq!(pane_ids(&win), ["c.md", "b.md"]);
    assert_eq!(win.state().current.as_ref().unwrap().id, "b.md");
    assert_eq!(win.focused().as_deref(), Some("editor"));
    assert!(win.text().contains("bbb"));
    // A name nobody has yet starts a note in the new pane.
    win.press(Key::Command('d'), "cmd shift");
    assert_eq!(pane_ids(&win), ["c.md", "b.md", ""]);
    win.type_keys("Fresh\n");
    assert_eq!(win.state().panes.cols[1].len(), 2);
    assert_eq!(pane_ids(&win).len(), 3);
    assert_eq!(win.text(), "");
    assert_eq!(win.state().title.text, "Fresh");
    assert_eq!(win.state().pane_text("c.md").unwrap().1, "# C\n\nccc");
}
#[test]
fn leaving_an_empty_pane_leaves_no_trace() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.split(false);
    win.act("open:b.md");
    let two = pane_ids(&win);
    assert_eq!(two, ["a.md", "b.md"]);
    // By going to another pane, home, or the launcher, by splitting twice, and by closing.
    for way in ["pane", "all", "commands", "again", "close-tab"] {
        win.act("tab:0");
        win.press(Key::Command('d'), "cmd shift");
        assert_eq!(pane_ids(&win).len(), 3, "{way}");
        match way {
            "pane" => {
                let other = win.state().panes.cols[0][0].uid;
                win.act(&format!("pane-to:{other}"))
            }
            "again" => {
                win.press(Key::Command('d'), "cmd shift");
                assert_eq!(pane_ids(&win).len(), 3);
                win.send(Key::Escape)
            }
            "close-tab" => win.0.update(|s, tx| s.close(tx)),
            way => win.act(way),
        }
        win.step();
        win.step();
        assert_eq!(pane_ids(&win).len(), 2, "{way}");
        assert!(pane_ids(&win).iter().all(|n| !n.is_empty()), "{way}");
        assert!(win.state().splitting.is_none());
        if win.state().model.page != "editor" {
            win.act("close")
        }
        win.act("pane-go:left");
        win.act("pane-go:up");
    }
    // A note that is already in a tab can be chosen by the tab's number.
    win.press(Key::Command('d'), "cmd shift");
    win.press(Key::Command('1'), "cmd");
    assert_eq!(pane_ids(&win).len(), 3);
    assert_eq!(win.state().model.page, "editor");
}
#[test]
fn search_inside_notes_looks_for_the_words() {
    let d = tempdir().unwrap();
    let root = d.path();
    // The phrase in a text, and its words far apart in another.
    fs::write(root.join("x.md"), "# X\n\nWe took the Lean Oar home").unwrap();
    fs::write(root.join("y.md"), "# Y\n\nAn oar\n\nand something lean").unwrap();
    let mut win = three(root);
    win.press(Key::Command('k'), "cmd shift");
    assert!(win.0.find("finder").is_some());
    assert!(win.state().deep, "from a note it opens reading text");
    let found = |win: &Window| -> Vec<String> {
        let all = win.state().model.notes.iter();
        all.map(|n| n.id.clone()).collect()
    };
    win.type_keys("lean oar");
    let mut ids = found(&win);
    ids.sort();
    assert_eq!(ids, ["x.md", "y.md"]);
    win.press(Key::Command('k'), "cmd shift");
    assert!(!win.state().deep, "again goes back to names");
    assert!(found(&win).is_empty());
    win.send(Key::Escape);
    win.send(Key::Command('k'));
    assert!(!win.state().deep, "⌘K keeps to its own setting");
    win.send(Key::Escape);
    win.act("all");
    win.press(Key::Command('k'), "cmd shift");
    assert!(win.state().finding && win.state().deep);
    win.type_keys("lean oar");
    assert_eq!(found(&win).len(), 2);
}
#[test]
fn r_renames_the_note_under_the_cursor_at_home() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.act("open:b.md");
    win.act("all");
    // One open in a tab behind, one on screen before, one not open at all.
    for (old, new) in [("a", "Ferry"), ("b", "Lantern"), ("c", "Tea")] {
        win.0.update(move |s, _| {
            let id = format!("{old}.md");
            s.settings.pin(&id);
            s.selected = s.model.notes.iter().position(|n| n.id == id)
        });
        win.type_keys("r");
        assert_eq!(win.state().panel, "rename");
        assert_eq!(win.state().prompt.text, old);
        win.type_keys(new);
        win.type_keys("\n");
        assert!(win.state().panel.is_empty(), "{}", win.state().error);
        assert_eq!(win.state().model.page, "all");
        let id = format!("{new}.md");
        assert!(d.path().join(&id).exists() && !d.path().join(format!("{old}.md")).exists());
        let at = win.state().selected.unwrap();
        assert_eq!(win.state().model.notes[at].id, id);
        assert!(win.state().model.notes[at].pinned);
    }
    let tabs: Vec<_> = (0..2).map(|i| win.state().tab_note(i).id.clone()).collect();
    assert_eq!(tabs, ["Ferry.md", "Lantern.md"]);
    // A name that is taken says so and changes nothing.
    win.0
        .update(|s, _| s.selected = s.model.notes.iter().position(|n| n.id == "Tea.md"));
    win.type_keys("r");
    win.type_keys("Ferry\n");
    assert!(win.state().error.contains("already"));
    assert!(d.path().join("Tea.md").exists());
    win.send(Key::Escape);
    win.send(Key::Escape);
    // The note still saves under its new name.
    win.act("open:Lantern.md");
    win.type_keys("A!\x1b");
    win.1 += 1.;
    win.step();
    let text = fs::read_to_string(d.path().join("Lantern.md")).unwrap();
    assert!(text.contains('!'), "{text}");
}
#[test]
fn jk_leaves_the_search_field_for_the_results() {
    let mut win = Window::new();
    win.0
        .update(|s, _| s.keymaps.take("hush.keymap.set('i', 'jk', '<Esc>')"));
    for from in ["home", "note", "pane"] {
        if from != "home" {
            win.0.update(|s, _| s.demo_editor());
            win.step();
        }
        if from == "pane" {
            win.press(Key::Command('d'), "cmd")
        } else {
            win.send(Key::Command('k'))
        }
        win.type_keys("o");
        let n = win.0.state.model.notes.len();
        assert!(n > 3);
        win.type_keys("jk");
        assert!(win.0.state.easy, "{from}");
        assert_eq!(win.0.state.model.query, "o", "the j is taken back");
        assert_eq!(win.0.state.search.text, "o");
        win.type_keys("jj");
        assert_eq!(win.0.state.selected, Some(2));
        win.type_keys("k");
        assert_eq!(win.0.state.selected, Some(1));
        win.type_keys("G");
        assert_eq!(win.0.state.selected, Some(n - 1));
        win.type_keys("gz");
        assert_eq!(win.0.state.selected, Some(0));
        assert_eq!(
            win.0.state.search.text, "o",
            "nothing is typed in Normal mode"
        );
        // Back to typing, where a slow j k is two letters.
        win.type_keys("i");
        assert!(!win.0.state.easy);
        win.type_keys("j");
        win.1 += 1.;
        win.step();
        win.type_keys("k");
        assert_eq!(win.0.state.search.text, "ojk", "{from}");
        win.send(Key::Backspace);
        win.send(Key::Backspace);
        win.type_keys("jk");
        let id = win.0.state.model.notes[0].id.clone();
        win.type_keys("l");
        assert_eq!(win.0.state.model.page, "editor", "{from}");
        assert_eq!(win.0.state.current.as_ref().unwrap().id, id);
        assert!(!win.0.state.easy);
    }
    // Without Vim keys they are letters.
    win.0.update(|s, _| {
        s.settings.vim = false;
        s.vim.reset(false)
    });
    win.send(Key::Command('k'));
    win.type_keys("jk");
    assert_eq!(win.0.state.search.text, "jk");
}
#[test]
fn folders_are_walked_by_the_path_over_the_list() {
    let d = tempdir().unwrap();
    for f in ["Art", "Work/Clients/Old", "Work/Ideas"] {
        fs::create_dir_all(d.path().join(f)).unwrap();
        fs::write(d.path().join(f).join("n.md"), "x").unwrap()
    }
    let mut win = three(d.path());
    win.act("all");
    let at = |win: &Window| win.state().model.folder.clone();
    // Numbers do nothing here.
    win.type_keys("1");
    assert_eq!(at(&win), "");
    // Its own name opens all of them, and one further back goes there.
    win.click("path-here");
    assert_eq!(win.state().panel, "folder");
    win.type_keys("old");
    win.send(Key::Enter);
    assert_eq!(at(&win), "Work/Clients/Old");
    win.click("path-Work");
    assert_eq!(at(&win), "Work");
    for (key, folder) in [("\x1b", ""), ("h", "")] {
        win.type_keys(key);
        assert_eq!(at(&win), folder, "after {key:?}");
    }
    win.act("filter:Work");
    let tab = |win: &mut Window| {
        win.send(Key::Tab);
        win.state().model.folder.clone()
    };
    assert_eq!(tab(&mut win), "Work/Clients");
    win.act("filter:Work");
    // The sidebar shows the same ones in place.
    win.type_keys("s");
    assert!(win.state().settings.sidebar);
    assert!(win.0.find("side-Work/Clients").is_some());
    assert!(win.0.find("side-Work/Clients/Old").is_none());
    win.press(Key::Text("s".into()), "cmd ctrl");
    assert!(!win.state().settings.sidebar);
}
/// Every place that lists folders can delete one. Each asks first, and says what goes along.
#[test]
fn a_folder_is_deleted_from_wherever_it_is_listed() {
    let d = tempdir().unwrap();
    for f in ["Art", "Work/Ideas"] {
        fs::create_dir_all(d.path().join(f)).unwrap();
        fs::write(d.path().join(f).join("n.md"), "x").unwrap()
    }
    fs::write(d.path().join("Work/plan.pdf"), "x").unwrap();
    let mut win = three(d.path());
    let asks = |win: &Window, f: &str| {
        assert_eq!(win.state().panel, "delete", "{f}");
        assert_eq!(win.state().target, Some((true, f.to_owned())))
    };
    let rest = |win: &mut Window, key: &str| {
        let (x, y) = win.0.find(key).unwrap();
        win.0.pointer_move(x, y);
        win.step()
    };
    // From the bar on home, with a press or a key.
    win.act("all");
    assert!(win.0.find("delete-folder").is_none(), "nothing to delete");
    win.act("filter:Work");
    win.click("delete-folder");
    asks(&win, "Work");
    let said: Vec<String> = win.state().doomed().into_iter().map(|d| d.1).collect();
    assert_eq!(said, ["Work  ·  1 note", "and 1 other file"]);
    win.send(Key::Escape);
    assert!(win.state().panel.is_empty());
    win.press(Key::Backspace, "cmd");
    asks(&win, "Work");
    win.send(Key::Escape);
    assert_eq!(win.state().model.folder, "Work");
    // From the list of folders, which comes back for the next one.
    win.type_keys("f");
    rest(&mut win, "trash-Art");
    win.click("trash-Art");
    asks(&win, "Art");
    win.send(Key::Escape);
    assert_eq!(win.state().panel, "folder");
    win.send(Key::Escape);
    assert!(win.state().panel.is_empty());
    // A note is asked about as before, and no list comes up after it.
    win.type_keys("d");
    win.send(Key::Escape);
    assert!(win.state().panel.is_empty());
    // From the sidebar, over an open note that stays where it is.
    win.act("open:a.md");
    win.0.update(|s, _| s.settings.sidebar = true);
    win.step();
    win.step();
    rest(&mut win, "side-trash-Art");
    win.click("side-trash-Art");
    asks(&win, "Art");
    win.send(Key::Escape);
    assert_eq!(win.state().model.page, "editor");
    assert!(d.path().join("Art").exists() && d.path().join("Work").exists());
    // And now for real. The note stays open.
    win.0
        .update(|s, tx| s.dispatch("delete-folder:Art", tx).unwrap());
    win.step();
    win.send(Key::Enter);
    assert!(!d.path().join("Art").exists());
    assert_eq!(win.state().model.page, "editor");
    assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
    assert!(win.state().error.is_empty());
    // One that is open closes to the folder around it.
    win.act("filter:Work/Ideas");
    win.press(Key::Backspace, "cmd");
    win.send(Key::Enter);
    assert_eq!(win.state().model.folder, "Work");
    assert!(d.path().join("Work/plan.pdf").exists());
    // From the list, the list comes back without it.
    win.type_keys("f");
    assert_eq!(win.state().folder_rows().len(), 2);
    win.press(Key::Backspace, "cmd");
    win.send(Key::Enter);
    assert_eq!(win.state().panel, "folder");
    assert_eq!(win.state().folder_rows().len(), 1);
    assert!(!d.path().join("Work").exists() && d.path().join("a.md").exists());
    assert!(win.state().error.is_empty())
}
#[test]
fn a_sidebar_without_room_says_so() {
    let mut win = Window::new();
    win.0.update(|s, _| s.settings.sidebar = false);
    win.send(Key::Command('\\'));
    assert!(win.0.state.toast.as_ref().unwrap().0.contains("wider"));
}
#[test]
fn a_picture_keeps_the_width_it_is_given() {
    use crate::pictures::{embeds, fit, with_width};
    for (md, wide, out) in [
        ("![A](a.png)", Some(320), "![A|320](a.png)"),
        ("![A|320](a.png)", Some(90), "![A|90](a.png)"),
        ("![A|320](a.png)", None, "![A](a.png)"),
        ("![](a.png)", Some(90), "![|90](a.png)"),
        ("![a|b](a.png)", Some(90), "![a|b|90](a.png)"),
        ("![[a.png]]", Some(90), "![[a.png|90]]"),
        ("![[a.png|90]]", None, "![[a.png]]"),
        (
            "![[a.png|By the sea]]",
            Some(90),
            "![[a.png|By the sea|90]]",
        ),
    ] {
        assert_eq!(with_width(md, wide), out);
        let e = embeds(out).next().unwrap();
        assert_eq!(e.wide, wide.map(|w| w as f32), "{out}");
        assert_eq!(e.at, 0..out.len());
        assert_eq!(e.file, "a.png")
    }
    assert_eq!(fit((1000., 2000.), None, 700.), (230., 460.));
    assert_eq!(fit((1000., 2000.), Some(600.), 700.), (600., 1200.));
    assert_eq!(fit((100., 50.), None, 700.), (100., 50.));
    assert_eq!(fit((100., 50.), Some(900.), 700.), (700., 350.));
    use crate::pictures::pull;
    assert_eq!(pull((200., 100.), (20., 10.), 700.), 220.);
    assert_eq!(pull((200., 100.), (-900., -450.), 700.), 60.);
    assert_eq!(pull((200., 100.), (900., 450.), 700.), 700.);
}
#[test]
fn a_picture_is_resized_by_its_corners_and_by_keys() {
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo_editor();
        let file = std::path::PathBuf::from("/sample/moon.jpg");
        s.pics.put(&file, false, sample());
        s.found.insert(("Travel".into(), "moon.jpg".into()), file);
        s.edit = TextEdit::new("Hi\n\n![Moon](moon.jpg)\n\nBye");
        s.edit.set_caret(0);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    let text = |win: &Window| win.0.state.edit.text.clone();
    for (reading, zoom) in [(false, 1.), (true, 1.), (false, 1.25)] {
        win.0.update(move |s, tx| {
            s.reading = reading;
            s.settings.zoom = zoom;
            s.resize_picture(4, Some(300.), tx)
        });
        win.step();
        win.step();
        assert!(text(&win).contains("![Moon|300](moon.jpg)"));
        assert!(win.0.find("picture-4").is_some());
        // Each corner, dragged outwards along the picture's own diagonal, then the last one back in.
        for (n, sx, sy) in [(0, -1., -1.), (1, 1., -1.), (2, -1., 1.), (3, 1., 1.)] {
            win.0.update(|s, tx| s.resize_picture(4, Some(300.), tx));
            win.step();
            win.step();
            let (w, h) = {
                let px = sample().size();
                (300., 300. * px.1 as f32 / px.0 as f32)
            };
            let (x, y) = win.0.find(&format!("corner-4-{n}")).unwrap();
            win.0.pointer_down(x, y);
            win.step();
            for i in 1..=5 {
                let k = i as f32 / 15.;
                win.0.pointer_move(x + sx * w * k, y + sy * h * k);
                win.step();
            }
            assert!(win.0.state.sizing.is_some());
            // The corner stays under the pointer, whichever it is.
            let (cx, cy) = win.0.find(&format!("corner-4-{n}")).unwrap();
            assert!((cx - x - sx * w / 3.).abs() < 1.5, "{n}: {cx} from {x}");
            assert!((cy - y - sy * h / 3.).abs() < 1.5, "{n}: {cy} from {y}");
            assert!(text(&win).contains("|300]"), "written once it is let go");
            win.0.pointer_up(x + sx * w / 3., y + sy * h / 3.);
            win.step();
            assert!(text(&win).contains("|400]"), "{n}: {}", text(&win));
            assert!(win.0.state.sizing.is_none());
            assert_eq!(win.0.state.edit.focus, 0, "the cursor stays where it was");
            assert!(text(&win).ends_with("\n\nBye"));
        }
    }
    win.0.update(|s, _| s.settings.zoom = 1.);
    win.step();
    win.type_keys("jj");
    win.type_keys("-");
    assert!(text(&win).contains("|348]"), "{}", text(&win));
    win.type_keys("+=");
    assert!(text(&win).contains("![Moon](moon.jpg)"));
    win.type_keys("u");
    assert!(text(&win).contains("|400]"), "{}", text(&win));
}
#[test]
fn every_picture_of_a_long_note_stays() {
    let d = tempdir().unwrap();
    let root = d.path();
    // Two by one pixels, as a BMP.
    let mut bmp = b"BM".to_vec();
    for n in [62u32, 0, 54, 40, 2, 1, 0x0018_0001, 0, 8, 0, 0, 0, 0] {
        bmp.extend(n.to_le_bytes())
    }
    bmp.extend([9; 8]);
    let mut text = String::from("# Many\n\n");
    for i in 0..40 {
        fs::write(root.join(format!("{i}.bmp")), &bmp).unwrap();
        text += &format!("![]({i}.bmp)\n\n")
    }
    fs::write(root.join("many.md"), text).unwrap();
    let mut win = three(root);
    win.act("open:many.md");
    let ready = |win: &Window| {
        (0..40)
            .filter(|i| {
                matches!(
                    win.state().look("", &format!("{i}.bmp")),
                    Some(crate::pictures::Look::Ready(_))
                )
            })
            .count()
    };
    for _ in 0..100 {
        win.step();
        if ready(&win) == 40 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20))
    }
    assert_eq!(ready(&win), 40);
    win.act("reading");
    win.0.update(|s, _| s.load_images());
    assert_eq!(ready(&win), 40);
}
#[test]
fn panes_glide_into_place() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    for _ in 0..20 {
        win.step()
    }
    let wide = |win: &Window| {
        win.0
            .presented(&format!("pane-{}", win.state().panes.last))
            .unwrap()
            .0
    };
    let full = wide(&win)[2];
    win.press(Key::Command('d'), "cmd");
    win.0.key(KeyEvent {
        mods: Mods::default(),
        key: Key::Enter,
    });
    let mut seen = vec![];
    for _ in 0..40 {
        win.0.frame(1. / 60.);
        seen.push(wide(&win)[2])
    }
    assert!(
        seen.iter().any(|w| *w < full - 5. && *w > full * 0.5 + 5.),
        "{seen:?}"
    );
    assert!((seen[39] - full * 0.5).abs() < 1.);
}
#[test]
fn lines_become_checkboxes_and_back() {
    let mut win = editing("Buy tea\n- milk\n1. first", 3);
    win.press(Key::Command('l'), "cmd");
    assert_eq!(win.text(), "- [ ] Buy tea\n- milk\n1. first");
    // The cursor stays on its letter, and Return with ⌘ ticks and unticks.
    assert_eq!(win.state().edit.focus, 9);
    win.press(Key::Enter, "cmd");
    assert!(win.text().starts_with("- [x] Buy tea"));
    win.press(Key::Enter, "cmd");
    assert!(win.text().starts_with("- [ ] Buy tea"));
    // The same under the space bar in Normal mode.
    win.type_keys(" x");
    assert!(win.text().starts_with("- [x] Buy tea"));
    win.type_keys(" t");
    assert!(win.text().starts_with("Buy tea"));
    win.type_keys("j t");
    assert!(win.text().contains("\n- [ ] milk\n"));
    // Numbers keep their number both ways.
    win.type_keys("j t");
    assert!(win.text().ends_with("1. [ ] first"));
    win.type_keys(" t");
    assert!(win.text().ends_with("\n1. first"));
    // Several at once: the odd ones out are converted, then all are ticked.
    win.type_keys("ggVG t");
    assert_eq!(win.text(), "- [ ] Buy tea\n- [ ] milk\n1. [ ] first");
    win.type_keys("ggVG x");
    assert_eq!(win.text(), "- [x] Buy tea\n- [x] milk\n1. [x] first");
    win.type_keys("ggVG t");
    assert_eq!(win.text(), "Buy tea\nmilk\n1. first");
    let mut win = editing("", 0);
    win.press(Key::Command('l'), "cmd");
    assert_eq!(win.text(), "- [ ] ");
    let mut win = editing("## Käse kaufen", 0);
    win.press(Key::Command('l'), "cmd");
    assert_eq!(win.text(), "- [ ] Käse kaufen");
}
#[test]
fn the_block_cursor_blinks_only_while_it_waits() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.0.window_focus(true);
    let watch = |win: &mut Window| {
        let mut seen = [false; 2];
        for _ in 0..40 {
            win.0.frame(0.05);
            seen[win.state().dark as usize] = true
        }
        seen
    };
    assert_eq!(watch(&mut win), [true, true]);
    win.act("blink");
    assert!(!win.state().settings.blink);
    assert_eq!(watch(&mut win), [true, false]);
    win.act("blink");
    // While typing, the system's own caret takes over.
    win.type_keys("i");
    assert_eq!(watch(&mut win), [true, false]);
}
#[test]
fn every_story_brings_its_picture_sign_and_words() {
    let mut win = Window::new();
    let stories = || finder::THEMES.iter().filter(|t| !t.of.is_empty());
    assert_eq!(stories().count(), 35);
    for t in stories() {
        assert!(worlds::thumb(t).is_some(), "{} has no picture", t.id);
        assert!(!t.icon.is_empty() && t.said.len() == 2 && t.quip.len() == 2);
        assert!(!t.day.is_empty() && !t.none.is_empty());
        win.act(&format!("pick:{}", t.id));
        assert!(win.0.find("banner").is_some(), "{}", t.id);
        assert!(win.state().tally().contains(&t.day), "{}", t.id);
        // The picker finds it by the story's name.
        assert_eq!(
            finder::THEMES[finder::theme_matches(&t.of, "")[0]].id,
            t.id,
            "{}",
            t.of
        );
    }
    // The picture can go, and the meter takes its place.
    win.act("home-art");
    win.step();
    assert!(win.0.find("banner").is_none() && win.0.find("days").is_some());
    win.act("home-art");
    win.step();
    assert!(win.0.find("banner").is_some() && win.0.find("days").is_none());
    // So can the art behind a note.
    win.act("open");
    win.0.update(|s, _| s.act("open"));
    win.step();
    assert!(win.0.find("page-art").is_some() || win.state().model.page != "editor");
    win.act("art");
    win.step();
    assert!(win.0.find("page-art").is_none());
}

#[test]
fn the_skies_are_painted_ahead_of_time() {
    // A day for each of eight themes, and two pages' worth of hours.
    assert_eq!(worlds::skies(), 8 + 48);
}
#[test]
fn bundled_fonts_are_known_without_listing_every_font() {
    for f in finder::FONTS.iter().filter(|f| f.bundled) {
        let (sans, mono) = finder::families(&f.name);
        assert!(sans.contains(&f.name));
        assert_eq!(mono, "Geist Mono");
    }
    // Each is really in the app: its file carries its name.
    for name in finder::BUNDLED {
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert!(
            FACES
                .iter()
                .any(|f| f.windows(wide.len()).any(|w| w == wide)),
            "{name}"
        );
    }
}
#[test]
fn resting_gives_back_pictures_of_notes_that_are_not_open() {
    let d = tempdir().unwrap();
    png(&d.path().join("moon.jpg"));
    fs::write(d.path().join("p.md"), "ab\n![[moon.jpg|120]]\ncd").unwrap();
    fs::write(d.path().join("q.md"), "no pictures").unwrap();
    let mut win = on_disk(d.path(), "p.md");
    developed(&mut win, "moon.jpg");
    let rest = |win: &mut Window| {
        win.0.update(|s: &mut State, tx| {
            s.rest(tx);
        });
        win.step()
    };
    // The page on screen keeps its own.
    rest(&mut win);
    assert!(win.0.find("picture-3").is_some());
    let other = win.state().library.notes.iter().find(|n| n.id == "q.md");
    let other = other.unwrap().clone();
    win.0.update(move |s: &mut State, _| s.open(other));
    win.step();
    // Going straight back is instant. After a rest the picture is read again.
    assert!(win.state().look("", "moon.jpg").is_some());
    rest(&mut win);
    assert!(win.state().look("", "moon.jpg").is_none());
    let first = win.state().library.notes.iter().find(|n| n.id == "p.md");
    let first = first.unwrap().clone();
    win.0.update(move |s: &mut State, _| s.open(first));
    developed(&mut win, "moon.jpg");
    assert!(win.0.find("picture-3").is_some());
}

impl Window {
    /// Drag from one place to another in a few steps, and let go unless told to hold on.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), drop: bool) {
        self.0.pointer_down(from.0, from.1);
        self.step();
        for i in 1..=6 {
            let k = i as f32 / 6.;
            self.0
                .pointer_move(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            self.step()
        }
        if drop {
            self.0.pointer_up(to.0, to.1);
            self.step();
            self.step()
        }
    }
    /// Each column's notes, from the left.
    fn layout(&self) -> Vec<Vec<String>> {
        let cols = &self.state().panes.cols;
        cols.iter()
            .map(|c| {
                c.iter()
                    .map(|p| p.note.trim_end_matches(".md").to_owned())
                    .collect()
            })
            .collect()
    }
}
#[test]
fn a_tab_dropped_on_the_page_splits_it_in_halves_then_quarters() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("d.md"), "# D").unwrap();
    for zoom in [1., 1.2] {
        let mut win = three(d.path());
        win.0.update(move |s, _| s.settings.zoom = zoom);
        for id in ["b", "c", "d", "a"] {
            win.act(&format!("open:{id}.md"))
        }
        let (w, h) = win.state().size.get();
        let tab = |win: &Window, id: &str| win.0.find(&format!("tab-{id}.md")).unwrap();
        // A press is still a press, and a wobble too.
        let (x, y) = tab(&win, "b");
        win.drag((x, y), (x + 2., y + 1.), true);
        assert!(!win.state().panes.split());
        assert_eq!(win.state().current.as_ref().unwrap().id, "b.md");
        win.act("open:a.md");
        // Held over the right half it shows where it would go. Back on the bar, nothing happens.
        let at = tab(&win, "b");
        win.drag(at, (w * 0.8, h * 0.5), false);
        assert!(win.state().carried.is_some());
        assert!(win.0.find("aim-1-0-2-1").is_some());
        win.0.pointer_move(w * 0.8, 10.);
        win.step();
        assert!(win.0.find("aim-1-0-2-1").is_none());
        win.0.pointer_up(w * 0.8, 10.);
        win.step();
        assert!(!win.state().panes.split());
        assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
        // The right half, then its lower quarter, then the upper one on the left.
        let at = tab(&win, "b");
        win.drag(at, (w * 0.8, h * 0.5), true);
        assert!(win.state().carried.is_none());
        assert_eq!(win.layout(), [["a"], ["b"]]);
        assert_eq!(win.state().current.as_ref().unwrap().id, "b.md");
        let at = tab(&win, "c");
        win.drag(at, (w * 0.75, h * 0.85), true);
        assert_eq!(win.layout(), [vec!["a"], vec!["b", "c"]]);
        let at = tab(&win, "d");
        win.drag(at, (w * 0.25, h * 0.2), true);
        assert_eq!(win.layout(), [["d", "a"], ["b", "c"]]);
        assert_eq!(win.focused().as_deref(), Some("editor"));
        // One already on the page moves, and on another's middle they change places.
        let at = tab(&win, "c");
        win.drag(at, (w * 0.25, h * 0.27), true);
        assert_eq!(win.layout(), [["c", "a"], ["b", "d"]]);
        win.type_keys("ix\x1b");
        assert!(win.state().edit.text.contains('x'));
        assert_eq!(win.state().current.as_ref().unwrap().id, "c.md");
        // Escape puts it back.
        let at = tab(&win, "a");
        win.drag(at, (w * 0.75, h * 0.2), false);
        win.send(Key::Escape);
        win.0.pointer_up(w * 0.75, h * 0.2);
        win.step();
        assert_eq!(win.layout(), [["c", "a"], ["b", "d"]]);
        assert!(win.state().carried.is_none());
    }
}
#[test]
fn the_open_tab_leaves_the_page_to_its_neighbour() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.act("open:b.md");
    let (w, h) = win.state().size.get();
    let at = win.0.find("tab-b.md").unwrap();
    win.drag(at, (w * 0.8, h * 0.5), true);
    assert_eq!(win.layout(), [["a"], ["b"]]);
    // With only one note there is nothing else to show, so it is on both sides.
    let mut win = three(d.path());
    let at = win.0.find("tab-a.md").unwrap();
    win.drag(at, (w * 0.5, h * 0.95), true);
    assert_eq!(win.layout(), [["a", "a"]]);
}
#[test]
fn a_full_page_takes_no_more_panes() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("d.md"), "# D").unwrap();
    let mut win = three(d.path());
    for _ in 0..2 {
        win.split(false)
    }
    win.act("tab:0");
    let before = win.layout();
    win.0.update(|s, _| {
        let n = s.library.notes.iter().find(|n| n.id == "d.md").unwrap();
        let tab = Tab::new(n.clone());
        s.tabs.push(tab)
    });
    win.step();
    let (w, h) = win.state().size.get();
    let at = win.0.find("tab-d.md").unwrap();
    // Three across is the most, so an outer side gives half of that pane instead.
    win.drag(at, (w * 0.99, h * 0.3), true);
    assert_eq!(win.state().panes.cols.len(), 3);
    assert_ne!(win.layout(), before);
    assert_eq!(win.layout()[2], ["d", "a"]);
}
#[test]
fn visual_mode_on_home_picks_notes_for_the_trash() {
    let mut win = Window::new();
    let id = |win: &Window, i: usize| win.state().model.notes[i].id.clone();
    let picked = |win: &Window| win.state().marked.as_ref().map(|m| m.len());
    win.type_keys("v");
    assert_eq!(picked(&win), Some(0));
    assert!(win.0.find("mode").is_some());
    win.type_keys("d");
    assert!(win.state().panel.is_empty(), "nothing is picked yet");
    // Space picks one and goes on to the next.
    win.type_keys("  j ");
    let all = [id(&win, 0), id(&win, 1), id(&win, 3)];
    assert!(
        all.iter()
            .all(|i| win.state().marked.as_ref().unwrap().contains(i))
    );
    assert_eq!(picked(&win), Some(3));
    win.type_keys("kkk ");
    assert_eq!(picked(&win), Some(2), "and again lets it go");
    // A click picks as well, and doesn't open.
    win.click("row-2");
    assert_eq!(picked(&win), Some(3));
    assert_eq!(win.state().model.page, "all");
    // Keys with other work on home wait.
    win.type_keys("nrpt");
    assert_eq!(win.state().model.page, "all");
    assert!(win.state().panel.is_empty());
    win.type_keys("d");
    assert_eq!(win.state().panel, "delete");
    assert_eq!(win.state().doomed().len(), 3);
    win.send(Key::Escape);
    assert_eq!(
        picked(&win),
        Some(3),
        "changing your mind keeps them picked"
    );
    win.type_keys("a");
    assert_eq!(picked(&win), Some(win.state().model.notes.len()));
    win.type_keys("a");
    assert_eq!(picked(&win), Some(0));
    win.type_keys(" ");
    // Only what is in sight stays picked.
    win.act("filter:Work");
    assert!(win.state().marked.is_none());
    win.type_keys("v");
    win.send(Key::Escape);
    assert!(win.state().marked.is_none());
    assert_eq!(
        win.state().model.folder,
        "Work",
        "escape only leaves the mode"
    );
}
#[test]
fn nothing_goes_when_one_of_the_picked_notes_changed() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.act("all");
    win.type_keys("va");
    fs::write(d.path().join("c.md"), "written elsewhere").unwrap();
    win.type_keys("d");
    win.send(Key::Enter);
    assert!(
        win.state().error.contains("changed on disk"),
        "{}",
        win.state().error
    );
    for f in ["a.md", "b.md", "c.md"] {
        assert!(d.path().join(f).exists())
    }
    win.send(Key::Escape);
    assert_eq!(win.state().marked.as_ref().unwrap().len(), 3);
}
#[test]
fn the_compact_list_is_a_key_away() {
    let mut win = Window::new();
    let tall = |win: &Window| win.0.find("row-1").unwrap().1 - win.0.find("row-0").unwrap().1;
    let roomy = tall(&win);
    win.type_keys("c");
    assert!(win.state().settings.compact);
    for _ in 0..60 {
        win.step()
    }
    assert!(tall(&win) < roomy - 5., "{} from {roomy}", tall(&win));
    win.type_keys("j");
    assert_eq!(win.state().selected, Some(1));
    win.click("compact");
    assert!(!win.state().settings.compact);
}
#[test]
fn small_dialogs_are_as_tall_as_what_is_in_them() {
    let mut win = Window::new();
    win.type_keys("r");
    let mid = |win: &Window, key: &str| win.0.find(key).unwrap_or_else(|| panic!("no {key}")).1;
    // The words are in the middle of the field, and the button is right under it.
    let gap = mid(&win, "confirm") - mid(&win, "prompt");
    assert!((36. ..48.).contains(&gap), "{gap}");
    win.send(Key::Escape);
    win.type_keys("d");
    assert!(win.0.find("dialog-delete").is_some());
    assert_eq!(win.state().doomed().len(), 1);
}
#[test]
fn a_crop_is_written_the_way_the_web_does() {
    use crate::pictures::{Pose, embeds, trim, with_shape, with_width};
    let with_crop = |md: &str, part| with_shape(md, part, Pose::default());
    let share = [0.1, 0.2, 0.5, 0.605];
    let part = Some(share);
    for (md, out) in [
        ("![A](a.png)", "![A](a.png#xywh=percent:10,20,50,60.5)"),
        (
            "![A|320](a.png)",
            "![A|320](a.png#xywh=percent:10,20,50,60.5)",
        ),
        (
            "![A](a.png \"By (me)\")",
            "![A](a.png#xywh=percent:10,20,50,60.5 \"By (me)\")",
        ),
        (
            "![A](<my a.png>)",
            "![A](<my a.png#xywh=percent:10,20,50,60.5>)",
        ),
        (
            "![[a.png|320]]",
            "![[a.png#xywh=percent:10,20,50,60.5|320]]",
        ),
        ("![[a.png]]", "![[a.png#xywh=percent:10,20,50,60.5]]"),
    ] {
        assert_eq!(with_crop(md, part), out);
        assert_eq!(with_crop(out, part), out, "written once");
        assert_eq!(with_crop(out, None), md, "and taken out whole");
        let e = embeds(out).next().unwrap();
        assert!(e.file.ends_with("a.png"), "{}", e.file);
        let crop = e.crop.unwrap();
        assert!(crop.iter().zip(share).all(|(a, b)| (a - b).abs() < 1e-4));
        let sized = with_width(out, Some(90));
        let e = embeds(&sized).next().unwrap();
        assert_eq!((e.wide, e.crop.is_some()), (Some(90.), true), "{sized}");
    }
    // Nonsense shows the whole picture.
    for bad in [
        "1,2,3",
        "0,0,0,0",
        "50,0,80,100",
        "a,b,c,d",
        "-5,0,50,50",
        "NaN,0,1,1",
    ] {
        let md = format!("![](a.png#xywh=percent:{bad})");
        let e = embeds(&md).next().unwrap();
        assert_eq!((e.file.as_str(), e.crop), ("a.png", None), "{bad}");
    }
    assert_eq!(
        trim([0., 0., 1., 1.], (1, 1), (-0.5, -0.25)),
        [0., 0., 0.5, 0.75]
    );
    assert_eq!(
        trim([0.5, 0.5, 0.5, 0.5], (0, 0), (9., -9.)),
        [0.5, 0., 0.5, 0.5]
    );
    assert_eq!(
        trim([0., 0., 1., 1.], (-1, 0), (9., 9.))[2],
        0.05_f32.max(1. - 0.95)
    );
}
#[test]
fn a_picture_is_cropped_by_its_handles_and_by_keys() {
    for (reading, zoom) in [(false, 1.), (true, 1.), (false, 1.25)] {
        let mut win = Window::new();
        win.0.update(move |s, tx| {
            s.demo_picture("![Moon|400](moon.jpg)");
            s.settings.zoom = zoom;
            s.reading = reading;
            tx.focus("editor", false)
        });
        win.step();
        win.step();
        let text = |win: &Window| win.0.state.edit.text.clone();
        let at = text(&win).find("![").unwrap();
        // The button in its corner is the way in.
        win.click(&format!("crop-{at}"));
        let c = win.state().cropping.unwrap();
        assert_eq!((c.now, c.size.0), ([0., 0., 1., 1.], 400.));
        let (x, y) = win.0.find("crop-at-1-1").unwrap();
        win.drag((x, y), (x - 200., y - c.size.1 * 0.5), true);
        let c = win.state().cropping.unwrap();
        assert!(
            (c.now[2] - 0.5).abs() < 0.01 && (c.now[3] - 0.5).abs() < 0.01,
            "{:?}",
            c.now
        );
        assert!(!text(&win).contains("xywh"), "written when it is done");
        // Its middle moves the frame.
        let (x, y) = win.0.find("crop-frame").unwrap();
        win.drag((x, y), (x + 40., y), true);
        win.click("crop-done");
        assert!(win.state().cropping.is_none());
        assert!(
            text(&win).contains("![Moon|200](moon.jpg#xywh=percent:10,0,50,50)"),
            "{}",
            text(&win)
        );
        assert!(win.0.find(&format!("picture-{at}")).is_some());
    }
    let mut win = Window::new();
    win.0.update(|s, tx| {
        s.demo_picture("![[moon.jpg]]");
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    let was = win.state().edit.text.clone();
    win.type_keys("c");
    assert!(win.state().cropping.is_some());
    // Letters shape the frame and never reach the note.
    win.type_keys("HHHHHLLxyz");
    assert_eq!(win.state().edit.text, was);
    win.send(Key::Escape);
    assert!(win.state().cropping.is_none());
    assert_eq!(win.state().edit.text, was);
    win.type_keys("c");
    for _ in 0..10 {
        win.press(Key::Left, "shift")
    }
    win.send(Key::Enter);
    assert!(
        win.state().edit.text.contains("#xywh=percent:0,0,80,100|"),
        "{}",
        win.state().edit.text
    );
    // Back to the whole picture, and undo.
    win.type_keys("c0");
    win.send(Key::Enter);
    assert!(!win.state().edit.text.contains("xywh"));
    win.type_keys("u");
    assert!(win.state().edit.text.contains("xywh"));
}
#[test]
fn the_sign_before_a_note_says_what_it_holds() {
    for (text, kind) in [
        ("Words", Kind::Page),
        ("- [ ] a\n- [ ] b", Kind::Tasks(0)),
        ("- [x] a\n* [ ] b\n- [ ] c\n- [ ] d", Kind::Tasks(1)),
        ("- [x] a\n- [ ] b", Kind::Tasks(2)),
        ("- [x] a\n- [x] b", Kind::Tasks(4)),
        ("- not a box\n![Moon](a.png)", Kind::Photo),
        ("```rust\nfn a() {}\n```", Kind::Code),
        ("- [link](x)", Kind::Page),
    ] {
        assert_eq!(Kind::of(text), kind, "{text}")
    }
}
#[test]
fn the_paragraph_being_written_keeps_its_ink() {
    let t = "One\ntwo\n\nThree\n\n\nFour";
    let at = |i| crate::editor::paragraph(t, i);
    assert_eq!(&t[at(5)], "One\ntwo");
    assert_eq!(&t[at(10)], "Three");
    assert_eq!(&t[at(t.len())], "Four");
    assert_eq!(&t[at(8)], "One\ntwo\n");
    assert_eq!(crate::editor::paragraph("", 0), 0..0);
}

/// The demo's picture in a note of its own, with the cursor on the first.
fn album(md: &str) -> Window {
    // Tall enough to have two pictures in sight, one under the other.
    let mut win = Window::sized(800., 700.);
    let md = md.to_owned();
    win.0.update(move |s, tx| {
        s.demo_picture(&md);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    win.step();
    win
}
fn words(win: &Window) -> String {
    let text = &win.0.state.edit.text;
    let text = &text[text.find("![").unwrap()..];
    text.trim_end_matches("We stayed until the last boat.\n")
        .trim_end()
        .to_owned()
}
#[test]
fn a_pose_is_written_into_the_link() {
    use crate::pictures::{Pose, Side, embeds, with_file, with_shape};
    let turned = Pose {
        turn: 1,
        flip: true,
        side: Side::Center,
        ..Default::default()
    };
    for (md, crop, out) in [
        (
            "![A](a.png)",
            None,
            "![A](a.png#rotate=90&flip=x&align=center)",
        ),
        (
            "![A|90](a.png \"T\")",
            Some([0.1, 0., 0.5, 0.5]),
            "![A|90](a.png#xywh=percent:10,0,50,50&rotate=90&flip=x&align=center \"T\")",
        ),
        (
            "![[a.png|90]]",
            None,
            "![[a.png#rotate=90&flip=x&align=center|90]]",
        ),
    ] {
        assert_eq!(with_shape(md, crop, turned), out);
        let e = embeds(out).next().unwrap();
        assert_eq!((e.file.as_str(), e.crop, e.pose), ("a.png", crop, turned));
        assert_eq!(with_shape(out, None, Pose::default()), md);
    }
    assert_eq!(
        with_file("![A|9](Shots/a%20b.png#rotate=90 \"T\")", "a b-marked.png"),
        "![A|9](Shots/a%20b-marked.png#rotate=90 \"T\")"
    );
    assert_eq!(
        with_file("![[a.png#flip=x|9]]", "a-marked.png"),
        "![[a-marked.png#flip=x|9]]"
    );
    // Four turns, or two flips, are none, whatever came before.
    for start in [Pose::default(), turned] {
        let mut p = start;
        (0..4).for_each(|_| p = p.turned());
        assert_eq!(p, start);
        assert_eq!(start.mirrored().mirrored(), start);
        let part = [0.1, 0.2, 0.3, 0.4];
        let back = p.source(p.seen(part));
        assert!(part.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-5));
    }
}
#[test]
fn pictures_share_a_row_by_keys_and_part_again() {
    let mut win = album("![A](moon.jpg)\n\n![B](moon.jpg)\n\n![C](moon.jpg)");
    win.type_keys("J");
    assert_eq!(
        words(&win),
        "![A](moon.jpg) ![B](moon.jpg)\n\n![C](moon.jpg)"
    );
    let all = win.state().gallery();
    let row = win.state().row_at(all[0]);
    assert_eq!(row.len(), 2);
    let sum = row[0].1 + row[1].1;
    let column = win.state().column.get();
    assert!(
        (sum + crate::rows::GAP - column).abs() < 1.,
        "{sum} of {column}"
    );
    let y = |win: &Window, i: usize| {
        win.0
            .find(&format!("picture-{}", win.state().gallery()[i]))
            .unwrap()
            .1
    };
    assert!((y(&win, 0) - y(&win, 1)).abs() < 1.);
    // Along the row, and out of it.
    win.type_keys("l");
    assert_eq!(win.state().edit.focus, all[1]);
    win.type_keys("K");
    assert_eq!(
        words(&win),
        "![A](moon.jpg)\n\n![B](moon.jpg)\n\n![C](moon.jpg)"
    );
    assert!(win.state().embed_at(win.state().edit.focus).unwrap().alt == "B");
    win.type_keys("u");
    assert_eq!(
        words(&win),
        "![A](moon.jpg) ![B](moon.jpg)\n\n![C](moon.jpg)"
    );
}
#[test]
fn a_picture_is_dragged_beside_another_and_the_gap_trades_width() {
    let mut win = album("![A|200](moon.jpg)\n\n![B|200](moon.jpg)");
    let all = win.state().gallery();
    let from = win.0.find(&format!("picture-{}", all[1])).unwrap();
    let to = win.0.find(&format!("picture-{}", all[0])).unwrap();
    // On the left half of A, so it goes before it.
    win.drag(from, (to.0 - 60., to.1), true);
    assert!(words(&win).starts_with("![B"), "{}", words(&win));
    assert_eq!(words(&win).lines().count(), 1, "{}", words(&win));
    assert!(win.state().viewing.is_none(), "a drag isn't a press");
    let left = win.state().gallery()[0];
    let was = win.state().row_at(left);
    let (x, y) = win.0.find(&format!("gap-{left}")).unwrap();
    win.drag((x, y), (x + 40., y), true);
    let now = win.state().row_at(win.state().gallery()[0]);
    assert!((now[0].1 - was[0].1 - 40.).abs() < 1.5, "{was:?} {now:?}");
    assert!((now[1].1 - was[1].1 + 40.).abs() < 1.5, "{was:?} {now:?}");
}
#[test]
fn a_picture_turns_flips_and_picks_a_side() {
    let mut win = album("![A|200](moon.jpg)");
    let x = |win: &Window| {
        win.0
            .find(&format!("picture-{}", win.state().gallery()[0]))
            .unwrap()
            .0
    };
    let left = x(&win);
    win.type_keys(">");
    let mid = x(&win);
    win.type_keys(">");
    assert!(left + 40. < mid && mid + 40. < x(&win));
    assert_eq!(words(&win), "![A|200](moon.jpg#align=right)");
    win.type_keys("<<<rrrrff");
    assert_eq!(words(&win), "![A|200](moon.jpg)");
    // Sideways it snaps to the nearest of the three.
    let from = win
        .0
        .find(&format!("picture-{}", win.state().gallery()[0]))
        .unwrap();
    win.drag(from, (from.0 + (mid - left) * 0.9, from.1), true);
    (0..60).for_each(|_| win.step());
    assert_eq!(words(&win), "![A|200](moon.jpg#align=center)");
    win.type_keys("r");
    assert!(
        words(&win).contains("rotate=90&align=center"),
        "{}",
        words(&win)
    );
}
#[test]
fn a_picture_fills_the_window_and_the_keys_stay_with_it() {
    let mut win = album("![A](moon.jpg)\n\n![B](moon.jpg)");
    let was = win.state().edit.text.clone();
    let all = win.state().gallery();
    win.click(&format!("picture-{}", all[0]));
    assert_eq!(win.state().viewing, Some(all[0]));
    assert!(win.0.find("viewer").is_some());
    for (key, at) in [(Key::Right, 1), (Key::Right, 0), (Key::Left, 1)] {
        win.send(key);
        assert_eq!(win.state().viewing, Some(all[at]));
    }
    win.type_keys("kzxi");
    assert_eq!(win.state().edit.text, was, "nothing reaches the note");
    win.type_keys("\x1b");
    assert!(win.state().viewing.is_none());
    assert_eq!(
        win.state().edit.focus,
        all[0],
        "the cursor is on the one last seen"
    );
    win.type_keys(" ");
    assert!(win.state().viewing.is_some());
    win.type_keys("r ");
    assert!(win.state().viewing.is_none());
    assert!(words(&win).starts_with("![A](moon.jpg#rotate=90)"));
    // The same without Vim, and while reading.
    win.0.update(|s, _| {
        s.settings.vim = false;
        s.vim.reset(false);
        s.reading = true
    });
    win.send(Key::Command('y'));
    assert!(win.state().viewing.is_some());
    win.send(Key::Command('y'));
    assert!(win.state().viewing.is_none());
}
#[test]
fn marks_make_a_new_picture_and_leave_the_original() {
    let d = tempdir().unwrap();
    png(&d.path().join("a.jpg"));
    fs::write(d.path().join("a-marked.png"), "someone else's").unwrap();
    fs::write(d.path().join("n.md"), "Hi\n\n![A](a.jpg#rotate=90)\n").unwrap();
    let original = fs::read(d.path().join("a.jpg")).unwrap();
    let mut win = on_disk(d.path(), "n.md");
    developed(&mut win, "a.jpg");
    let at = win.state().gallery()[0];
    win.0.update(move |s, tx| {
        s.edit.set_caret(at);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    win.type_keys("m");
    assert!(win.state().marking.is_some());
    // A box by keys: put, moved, sized, coloured, then an arrow by hand.
    win.type_keys("r");
    win.send(Key::Right);
    win.send(Key::Right);
    win.press(Key::Down, "shift");
    win.type_keys("c2c");
    let m = &win.state().marking.as_ref().unwrap().marks;
    assert_eq!((m.len(), m[0].tone), (1, 1));
    win.type_keys("\x1baxunxr");
    let (x, y) = win.0.find("mark-sheet").unwrap();
    win.drag((x - 20., y - 20.), (x + 15., y + 10.), true);
    assert_eq!(win.state().marking.as_ref().unwrap().marks.len(), 2);
    win.send(Key::Enter);
    win.step();
    assert!(win.state().marking.is_none() && win.state().viewing.is_none());
    assert_eq!(win.state().error, "");
    // Someone else's file is left alone, and so is the original.
    assert_eq!(words(&win), "![A](a-marked-2.png#rotate=90)");
    assert_eq!(fs::read(d.path().join("a.jpg")).unwrap(), original);
    assert_eq!(
        fs::read(d.path().join("a-marked.png")).unwrap(),
        b"someone else's"
    );
    let made = d.path().join("a-marked-2.png");
    let first = fs::read(&made).unwrap();
    // It can be drawn on again: the marks are still separate ones, on the original.
    developed(&mut win, "a-marked-2.png");
    win.type_keys("m");
    assert_eq!(win.state().marking.as_ref().unwrap().marks.len(), 2);
    win.type_keys("nx");
    win.send(Key::Enter);
    win.step();
    assert_eq!(words(&win), "![A](a-marked-2.png#rotate=90)");
    assert_ne!(fs::read(&made).unwrap(), first);
    // Leaving takes a second press when something would be lost.
    win.type_keys("mh\x1b\x1b");
    assert!(win.state().marking.is_some());
    win.type_keys("\x1b");
    assert!(win.state().marking.is_none());
    // Without marks the original comes back.
    win.type_keys("\x1bmnx");
    win.send(Key::Enter);
    win.step();
    assert_eq!(words(&win), "![A](a.jpg#rotate=90)");
}
#[test]
fn a_caption_is_written_into_the_link() {
    use crate::pictures::{embeds, with_caption, with_file, with_shape, with_width, worded};
    for (md, cap, out) in [
        (
            "![A](a.png)",
            "By the river",
            "![A](a.png \"By the river\")",
        ),
        (
            "![A|80](a.png#flip=x \"Old\")",
            " He said \"go\" (twice) \\o/ ",
            "![A|80](a.png#flip=x \"He said \\\"go\\\" (twice) \\\\o/\")",
        ),
        ("![A](<a b.png>)", "x", "![A](<a b.png> \"x\")"),
        ("![A](a.png \"Old\")", "", "![A](a.png)"),
        (
            "![[a.png|320]]",
            "By [the] river",
            "![[a.png|By the river|320]]",
        ),
        ("![[a.png]]", "2024", "![[a.png|2024|]]"),
        ("![[a.png|Old|320]]", "", "![[a.png|320]]"),
    ] {
        let new = with_caption(md, cap);
        assert_eq!(new, out);
        // It is read back as it was typed, and nothing else that is done to a picture loses it.
        let read = |md: &str| {
            let e = embeds(md).next().unwrap();
            assert_eq!(e.at, 0..md.len());
            e.cap
        };
        let was = read(&new);
        if !md.starts_with("![[") {
            assert_eq!(was.as_deref().unwrap_or(""), cap.trim())
        }
        let e = embeds(&new).next().unwrap();
        let pose = crate::pictures::Pose {
            edge: Some(true),
            ..e.pose.turned()
        };
        assert_eq!(read(&with_shape(&new, e.crop, pose)), was);
        assert_eq!(read(&with_width(&new, Some(90))), was);
        assert_eq!(read(&with_width(&with_width(&new, Some(90)), None)), was);
        assert_eq!(read(&with_file(&new, "b c.png")), was);
    }
    let line = "see ![A](a.png \"The (old) bridge\") and ![B](b.png)";
    assert_eq!(
        worded(line, |_| "Picture".into()),
        "see The (old) bridge and Picture"
    );
    assert_eq!(vault::plain(line), "see The (old) bridge and B")
}
#[test]
fn captions_are_written_where_they_stand() {
    let mut win = album("![A|300](moon.jpg)\n\n![B|200](moon.jpg)");
    let all = win.state().gallery();
    // By a key on the picture. Letters are words until Return.
    win.type_keys("t");
    assert_eq!(win.focused().as_deref(), Some("caption"));
    win.type_keys("moon (x)");
    assert!(win.0.find(&format!("picture-{}", all[0])).is_some());
    win.send(Key::Enter);
    win.step();
    assert_eq!(
        words(&win).lines().next(),
        Some("![A|300](moon.jpg \"moon (x)\")")
    );
    assert!(win.state().naming.is_none());
    assert_eq!(win.focused().as_deref(), Some("editor"));
    assert_eq!(win.state().raw, None);
    // Escape leaves it as it was, also when it was opened with a press.
    win.click(&format!("caption-of-{}", all[0]));
    assert_eq!(win.focused().as_deref(), Some("caption"));
    win.type_keys(" and more");
    win.send(Key::Escape);
    assert!(words(&win).starts_with("![A|300](moon.jpg \"moon (x)\")"));
    // Anything else keeps it. One step undoes it.
    win.type_keys("t!");
    win.act("reading");
    assert!(words(&win).starts_with("![A|300](moon.jpg \"moon (x)!\")"));
    win.act("reading");
    win.type_keys("u");
    assert!(
        words(&win).starts_with("![A|300](moon.jpg \"moon (x)\")"),
        "{} {:?}",
        words(&win),
        win.focused()
    );
    // Emptied, it is gone.
    win.act("caption");
    win.press(Key::Command('a'), "cmd");
    win.send(Key::Backspace);
    win.send(Key::Enter);
    assert!(words(&win).starts_with("![A|300](moon.jpg)\n"));
}
#[test]
fn a_thin_line_goes_around_one_picture_or_all_of_them() {
    let mut win = album("![A|300](moon.jpg)");
    win.type_keys("b");
    assert_eq!(words(&win), "![A|300](moon.jpg#align=left&border=1)");
    let e = |win: &Window| {
        let s = win.state();
        s.edge_of(&s.embed_at(s.gallery()[0]).unwrap())
    };
    assert!(e(&win));
    win.type_keys("b");
    assert_eq!(words(&win), "![A|300](moon.jpg)");
    win.act("borders");
    assert!(e(&win));
    win.type_keys("b");
    assert_eq!(words(&win), "![A|300](moon.jpg#align=left&border=0)");
    assert!(!e(&win))
}
#[test]
fn a_mark_has_any_colour_and_width() {
    let d = tempdir().unwrap();
    png(&d.path().join("a.jpg"));
    fs::write(d.path().join("n.md"), "Hi\n\n![A](a.jpg)\n").unwrap();
    let mut win = on_disk(d.path(), "n.md");
    developed(&mut win, "a.jpg");
    let at = win.state().gallery()[0];
    win.0.update(move |s, tx| {
        s.edit.set_caret(at);
        s.vim.reset(true);
        tx.focus("editor", false)
    });
    win.step();
    let marks = |win: &Window| win.state().marking.as_ref().unwrap().marks.clone();
    let looks = |all: &[sky::marks::Mark]| -> Vec<_> {
        all.iter()
            .map(|m| (m.kind as u8, m.color(), m.wide()))
            .collect()
    };
    // An arrow in a colour of its own, then thicker. A chooser is one step to undo.
    win.type_keys("mac#12ab9f");
    assert_eq!(marks(&win)[0].ink, Some([0x12, 0xab, 0x9f]));
    win.send(Key::Enter);
    assert!(win.state().marking.as_ref().unwrap().choice.is_none());
    win.type_keys("c");
    win.send(Key::Right);
    win.send(Key::Down);
    assert_ne!(marks(&win)[0].ink, Some([0x12, 0xab, 0x9f]));
    win.type_keys("cu");
    assert_eq!(marks(&win)[0].ink, Some([0x12, 0xab, 0x9f]));
    win.type_keys("n]]");
    assert_eq!(marks(&win)[0].wide, 3.);
    win.type_keys("w4w");
    assert_eq!(marks(&win)[0].wide, 3.);
    // The next one is the same, and a letter in a chooser is that tool.
    win.type_keys("cr");
    let m = win.state().marking.as_ref().unwrap();
    assert!(m.choice.is_none() && m.tool == sky::marks::Kind::Frame);
    assert_eq!((m.marks[1].wide(), m.marks[1].ink), (3., m.pen_for_test()));
    assert!(m.marks[1].ink.is_some());
    // With the pointer.
    win.click("pick-width");
    win.click("width-0");
    win.click("pick-ink");
    win.click("ink-0-0");
    let m = marks(&win);
    assert_eq!((m[1].wide, m[1].tone, m[1].ink), (0.5, 4, None));
    win.send(Key::Escape);
    win.send(Key::Enter);
    win.step();
    assert_eq!(win.state().error, "");
    // All of it is there when it is drawn on again, and the pen is as it was left.
    developed(&mut win, "a-marked.png");
    win.type_keys("m");
    assert_eq!(looks(&marks(&win)), looks(&m));
    win.type_keys("a");
    assert_eq!((marks(&win)[2].wide, marks(&win)[2].tone), (0.5, 4));
}
#[test]
fn a_search_can_keep_to_the_folder_of_the_note() {
    let d = tempdir().unwrap();
    for f in ["Trips/Japan", "Work"] {
        fs::create_dir_all(d.path().join(f)).unwrap();
    }
    for (f, md) in [
        ("Trips/a.md", "lantern"),
        ("Trips/Japan/b.md", "a lantern too"),
        ("Work/c.md", "lantern"),
        (
            "Trips/d.md",
            "![x](lantern.png)\n\n![y](z.png \"a red gate\")",
        ),
    ] {
        fs::write(d.path().join(f), md).unwrap();
    }
    let mut win = on_disk(d.path(), "Trips/a.md");
    let ids = |win: &Window| {
        let mut all: Vec<_> = win
            .state()
            .model
            .notes
            .iter()
            .map(|n| n.id.clone())
            .collect();
        all.sort();
        all
    };
    win.press(Key::Command('k'), "cmd alt");
    assert_eq!(win.state().within.as_deref(), Some("Trips"));
    assert!(win.0.find("within").is_some());
    win.type_keys("lantern");
    // What is written in them counts, but not where a picture's file is.
    assert_eq!(ids(&win), ["Trips/Japan/b.md", "Trips/a.md"]);
    win.press(Key::Command('k'), "cmd alt");
    assert_eq!(ids(&win).len(), 3);
    win.press(Key::Command('k'), "cmd alt");
    (0..7).for_each(|_| win.send(Key::Backspace));
    win.type_keys("red gate");
    assert_eq!(ids(&win), ["Trips/d.md"]);
    // A note begun from it belongs there.
    (0..8).for_each(|_| win.send(Key::Backspace));
    win.type_keys("zebra\n");
    assert_eq!(win.state().current.as_ref().unwrap().id, "Trips/zebra.md");
    assert!(win.state().within.is_none());
    // Backspace on nothing looks everywhere again.
    win.press(Key::Command('k'), "cmd alt");
    win.send(Key::Backspace);
    assert!(win.state().within.is_none() && win.state().model.page == "finder");
    win.send(Key::Escape);
    assert_eq!(win.state().model.page, "editor")
}
#[test]
fn a_table_shows_a_caption_and_not_a_link() {
    let p = State::demo().palette();
    let cell = |src| editor::cell(src, p).0;
    assert_eq!(
        cell("![A](shots/a.png \"The bridge\") **x**"),
        "The bridge x"
    );
    assert_eq!(cell("![A](shots/a.png)"), "a.png")
}
#[test]
fn a_block_of_code_is_copied_by_its_button_and_by_key() {
    let copied = |win: &Window| win.0.state.toast.as_ref().map(|t| t.0.clone());
    for reading in [false, true] {
        let mut win = Window::new();
        win.0.update(move |s, tx| {
            s.demo_editor();
            s.edit = TextEdit::new("Hi\n\n```rust\nfn a() {}\n\nfn b() {}\n```\n\n~~~\nx\n~~~\n");
            s.edit.set_caret(18);
            s.reading = reading;
            tx.focus("editor", false)
        });
        win.step();
        win.step();
        win.click("code-4");
        assert_eq!(copied(&win).as_deref(), Some("Copied 3 lines of code"));
        assert_eq!(win.state().code_here(), Some("fn a() {}\n\nfn b() {}"));
        win.press(Key::Command('c'), "shift");
        assert_eq!(copied(&win).as_deref(), Some("Copied 3 lines of code"));
        let at = win.state().edit.text.find('x').unwrap();
        win.0.update(move |s, _| s.edit.set_caret(at));
        win.act("copy-code");
        assert_eq!(win.state().code_here(), Some("x"));
    }
}
#[test]
fn a_new_version_is_told_about_once() {
    use crate::update::{MINE, Release, Stage};
    let release = |v: &str| Release {
        version: v.into(),
        sha256: "a".repeat(64),
    };
    let json = |v: &str, h: &str| format!("{{\"version\":\"{v}\",\"sha256\":\"{h}\"}}");
    let h = "a".repeat(64);
    assert_eq!(
        Release::read(json("2.5.0", &h).as_bytes()),
        Some(release("2.5.0"))
    );
    for bad in [
        json("2.5", &h),
        json("2.5.0/../x", &h),
        json("2.5.+1", &h),
        json("2..0", &h),
        json("2.5.0", "ab"),
        json("2.5.0", &"g".repeat(64)),
        "<html>".into(),
    ] {
        assert_eq!(Release::read(bad.as_bytes()), None, "{bad}")
    }
    assert!(release("2.10.0").newer("2.9.9") && !release("2.4.0").newer("2.4.0"));
    assert!(!release("2.4.0").newer("2.5.0"));
    let mut win = Window::new();
    let hear = |win: &mut Window, v: &str| {
        let r = release(v);
        win.0.update(move |s, tx| {
            s.easel.front.set(true);
            s.heard(Ok(r), false, tx)
        });
        win.step();
        win.step()
    };
    hear(&mut win, MINE);
    assert!(!win.state().update.card && win.state().toast.is_none());
    hear(&mut win, "9.0.0");
    assert!(win.0.find("update-card").is_some());
    win.send(Key::Escape);
    assert!(win.0.find("update-card").is_none());
    // The same one is never brought up again. The next one is.
    hear(&mut win, "9.0.0");
    assert!(!win.state().update.card);
    assert_eq!(win.state().update_words().1, "Update Hush");
    hear(&mut win, "9.0.1");
    assert!(win.state().update.card);
    win.0.update(|s, _| s.got(Err("No room.".into())));
    assert_eq!(win.state().update.stage, Stage::Idle);
    assert!(win.state().error.contains("nothing was changed"));
}
#[test]
#[cfg(target_os = "macos")]
fn an_update_replaces_the_app_only_when_everything_fits() {
    use crate::update::{Release, install};
    let d = tempdir().unwrap();
    let run = |tool: &str, args: &[&std::path::Path]| {
        let out = std::process::Command::new(tool)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    use std::path::Path as P;
    let make = |app: &P, id: &str, version: &str| {
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/Hush")).unwrap();
        fs::write(app.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleExecutable</key><string>Hush</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>")).unwrap();
        run(
            "/usr/bin/codesign",
            &[P::new("--force"), P::new("--sign"), P::new("-"), app],
        );
    };
    let version = |app: &P| {
        let plist = fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
        plist.contains("<string>2.0.0</string>")
    };
    let app = d.path().join("Apps/Hush.app");
    make(&app, "x.hush", "1.0.0");
    make(&d.path().join("new/Hush.app"), "x.hush", "2.0.0");
    let image = d.path().join("Hush.dmg");
    #[rustfmt::skip]
    run("/usr/bin/hdiutil", &[P::new("create"), P::new("-quiet"), P::new("-srcfolder"), &d.path().join("new"), &image]);
    let sum = run("/usr/bin/shasum", &[P::new("-a"), P::new("256"), &image]);
    let release = |version: &str, sum: &str| Release {
        version: version.into(),
        sha256: sum[..64].into(),
    };
    // The wrong file, then the wrong version. The old app stays, with nothing beside it.
    for bad in [release("2.0.0", &"0".repeat(64)), release("3.0.0", &sum)] {
        assert!(install(&image, &bad, &app).is_err());
        assert!(!version(&app));
        assert_eq!(fs::read_dir(d.path().join("Apps")).unwrap().count(), 1);
    }
    install(&image, &release("2.0.0", &sum), &app).unwrap();
    assert!(version(&app));
    run(
        "/usr/bin/codesign",
        &[P::new("--verify"), P::new("--strict"), &app],
    );
    assert!(!version(&d.path().join("Apps/.Hush-last.app")));
}
#[test]
fn a_note_opens_in_the_same_tab() {
    let mut win = Window::new();
    win.type_keys("\n");
    let first = win.state().current.as_ref().unwrap().id.clone();
    assert_eq!(win.state().tabs.len(), 1);
    win.send(Key::Command('o'));
    assert!(win.0.find("here").is_some());
    win.type_keys("books\n");
    let second = win.state().current.as_ref().unwrap().id.clone();
    assert_ne!(first, second);
    assert_eq!(win.state().tabs.len(), 1, "no new tab");
    // The note that was just left is first in line, so going back is two keys.
    win.send(Key::Command('o'));
    win.send(Key::Enter);
    assert_eq!(win.state().current.as_ref().unwrap().id, first);
    // Escape changes nothing.
    win.send(Key::Command('o'));
    win.type_keys("\x1b\x1b");
    assert!(win.0.find("editor").is_some());
    assert_eq!(win.state().current.as_ref().unwrap().id, first);
}
#[test]
fn a_picture_is_saved_the_way_it_is_shown() {
    use crate::pictures::{Pose, WHOLE};
    let d = tempdir().unwrap();
    let from = d.path().join("a.jpg");
    png(&from);
    let limits = rune::ImageLimits::new;
    let size = |p: &std::path::Path| {
        let data = fs::read(p).unwrap();
        let (w, h, _) = rune::raster_rgba_contain(&data, 9999, 9999, limits()).unwrap();
        (w as f32, h as f32)
    };
    let (w, h) = size(&from);
    let turned = Pose::default().turned();
    let half = [0., 0., 0.5, 1.];
    for (crop, pose, want) in [
        (WHOLE, Pose::default(), (w, h)),
        (WHOLE, turned, (h, w)),
        (half, turned, (h, w * 0.5)),
    ] {
        let mut win = Window::new();
        let (from, to) = (from.clone(), d.path().join("out.png"));
        let out = to.clone();
        win.0
            .update(move |s, tx| s.export_picture(from, None, (crop, pose), to, tx));
        assert_eq!(win.state().error, "");
        let got = size(&out);
        assert!(
            (got.0 - want.0).abs() <= 1. && (got.1 - want.1).abs() <= 1.,
            "{got:?} {want:?}"
        );
    }
}
/// Fetches the real 2.4.0 from GitHub: `cargo test published -- --ignored`.
#[test]
#[ignore = "needs the network"]
fn a_published_version_can_be_fetched_and_installed() {
    let d = tempdir().unwrap();
    let app = d.path().join("Hush.app");
    fs::create_dir_all(app.join("Contents")).unwrap();
    fs::write(app.join("Contents/Info.plist"), "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>xyz.srlgpta.hush</string></dict></plist>").unwrap();
    let release = crate::update::Release {
        version: "2.4.0".into(),
        sha256: "286edb7e09fb34f89daf75a9ccdf044d4509e97c90c3f60b977f6f04539f6699".into(),
    };
    crate::update::get(&release, &app).unwrap();
    assert!(app.join("Contents/MacOS/Hush").is_file());
}

#[test]
fn a_row_of_pictures_is_walked_with_j_and_k() {
    // No space between them: only one is ever the current one.
    let mut win = album("![A](moon.jpg)![B](moon.jpg)![C](moon.jpg)\n\nafter");
    let all = win.state().gallery();
    let here = |win: &Window| {
        win.state()
            .picture_at(win.state().edit.focus)
            .unwrap()
            .start
    };
    win.0.update(move |s, _| s.edit.set_caret(all[0]));
    win.step();
    let all = win.state().gallery();
    for (key, i) in [("j", 1), ("j", 2), ("k", 1), ("l", 2), ("h", 1)] {
        win.type_keys(key);
        assert_eq!(here(&win), all[i], "{key}");
    }
    // The keys of a picture are about that one.
    win.type_keys("r");
    assert!(words(&win).starts_with("![A](moon.jpg)![B](moon.jpg#rotate=90)![C](moon.jpg)"));
    win.type_keys("m");
    assert_eq!(win.state().viewing.unwrap(), all[1]);
    win.type_keys("\x1b\x1b");
    assert_eq!(here(&win), all[1]);
    // Past the end the cursor goes on through the note, and back up.
    win.type_keys("jj");
    assert!(win.state().picture_at(win.state().edit.focus).is_none());
    win.type_keys("kk");
    assert!(win.state().picture_at(win.state().edit.focus).is_some());
}
#[test]
fn a_picture_dropped_in_the_space_beside_another_joins_it() {
    let mut win = album("![A|160](moon.jpg)\n\n![B|200](moon.jpg)");
    let all = win.state().gallery();
    let from = win.0.find(&format!("picture-{}", all[1])).unwrap();
    let to = win.0.find(&format!("picture-{}", all[0])).unwrap();
    win.drag(from, (to.0 + 300., to.1), true);
    assert_eq!(words(&win), "![A](moon.jpg) ![B](moon.jpg)");
}
#[test]
fn words_and_pen_are_drawn_on_a_picture() {
    use sky::marks::Kind;
    let mut win = album("![A|420](moon.jpg)");
    win.type_keys("mt\x1b");
    let (x, y) = win.0.find("mark-sheet").unwrap();
    let press = |win: &mut Window, x: f32, y: f32| {
        win.0.pointer_down(x, y);
        win.step();
        win.0.pointer_up(x, y);
        win.step();
        win.step()
    };
    press(&mut win, x - 60., y - 40.);
    assert_eq!(win.focused().as_deref(), Some("mark-words"));
    // Letters are words here, not tools.
    win.type_keys("moon 1");
    win.send(Key::Enter);
    let m = win.state().marking.as_ref().unwrap();
    assert!(m.writing.is_none());
    assert_eq!(
        (m.marks[0].kind, m.marks[0].words.as_str()),
        (Kind::Text, "moon 1")
    );
    // The pen keeps the way it went, and its lines stay apart.
    win.type_keys("p");
    win.drag((x - 30., y + 20.), (x + 40., y + 50.), true);
    win.drag((x + 10., y - 30.), (x + 60., y - 10.), true);
    let m = win.state().marking.as_ref().unwrap();
    assert_eq!(m.marks.len(), 3);
    assert!(
        m.marks[1..]
            .iter()
            .all(|m| m.kind == Kind::Pen && m.path.len() > 1)
    );
    // Words left empty leave nothing behind.
    win.type_keys("t\x1b");
    press(&mut win, x + 90., y + 60.);
    win.send(Key::Escape);
    assert_eq!(win.state().marking.as_ref().unwrap().marks.len(), 3);
    win.type_keys("u");
    assert_eq!(win.state().marking.as_ref().unwrap().marks.len(), 2);
}
#[test]
fn the_launcher_opens_notes_and_runs_commands() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.act("open:b.md");
    win.press(Key::Command('0'), "cmd");
    assert!(win.0.find("here").is_some());
    assert_eq!(win.state().settings.zoom, 1.);
    // The note that was left last comes first, and the open one isn't listed.
    let ids = |win: &Window| -> Vec<String> {
        win.state()
            .model
            .notes
            .iter()
            .map(|n| n.id.clone())
            .collect()
    };
    assert_eq!(ids(&win), ["a.md", "c.md"]);
    win.send(Key::Enter);
    assert_eq!(win.state().current.as_ref().unwrap().id, "a.md");
    // A new note gets its own tab, or with command the open one.
    win.press(Key::Command('0'), "cmd");
    win.type_keys("c\n");
    assert_eq!(win.state().tabs.len(), 3);
    win.act("close-tab");
    win.press(Key::Command('0'), "cmd");
    win.type_keys("c");
    win.press(Key::Enter, "cmd");
    assert_eq!(win.state().tabs.len(), 2);
    assert_eq!(win.state().current.as_ref().unwrap().id, "c.md");
    // Commands answer to the starts of their words.
    let on = win.state().settings.counts;
    win.press(Key::Command('0'), "cmd");
    win.type_keys("tog reading");
    assert_eq!(ids(&win), [":reading"]);
    win.send(Key::Enter);
    assert!(win.state().reading);
    assert_eq!(win.state().settings.counts, on);
    win.act("reading");
    // From home, the note last open leads. Pressed twice, or Escape, it goes away.
    win.act("home");
    win.press(Key::Command('0'), "cmd");
    assert_eq!(ids(&win)[0], "c.md");
    win.press(Key::Command('0'), "cmd");
    assert_eq!(win.state().model.page, "all");
    assert!(win.0.find("here").is_none());
    win.press(Key::Command('0'), "cmd");
    win.send(Key::Escape);
    assert_eq!(win.state().model.page, "all");
    win.press(Key::Command('0'), "cmd");
    win.type_keys("Fresh");
    win.press(Key::Command('n'), "cmd");
    assert!(win.text().starts_with("# "));
}
#[test]
fn a_note_is_formatted_without_changing_its_words() {
    use crate::tidy::tidy;
    let is = |src: &str, out: &str| {
        let got = tidy(src);
        assert_eq!(got, out, "\n--- from\n{src}\n--- got\n{got}");
        assert_eq!(tidy(&got), got, "again")
    };
    // Lists: one kind of bullet, nested by what they are in, numbered in order.
    is(
        "* a\n   * b\n        + c\n* d\n",
        "- a\n  - b\n    - c\n- d\n",
    );
    is("1. a\n  - x\n1. b\n5. c\n", "1. a\n   - x\n2. b\n3. c\n");
    is("- a\n\t- b\n\t\t- c\n", "- a\n  - b\n    - c\n");
    is("1. a\n2. b\n\n1. c\n2. d\n", "1. a\n2. b\n\n1. c\n2. d\n");
    is("3. May\n7. June\n", "3. May\n7. June\n");
    is(
        "1998. A year\n2003. Another\n",
        "1998. A year\n2003. Another\n",
    );
    is(
        "- [X] a\n- [] b\n- [ ]   c\n- [ ] \n",
        "- [x] a\n- [ ] b\n- [ ] c\n- [ ] \n",
    );
    is(
        "- a\n    more\n\n    still\n- b\n",
        "- a\n  more\n\n  still\n- b\n",
    );
    // Headings, tags and rules.
    is(
        "# T\nx\n##Two\n#tag here\n\n\n\n### Three   \ny",
        "# T\n\nx\n\n## Two\n\n#tag here\n\n### Three\n\ny\n",
    );
    is("Title\n---\nx\n", "Title\n---\nx\n");
    is("a  \nb   \n\nc  \n", "a  \nb\n\nc\n");
    is("# \n\n", "# \n\n");
    is("", "");
    // Quotes, and what is in them.
    is(
        ">a\n>* b\n>    * c\n>\n>> d\n",
        "> a\n> - b\n>   - c\n>\n> > d\n",
    );
    is("> [!note] Hi\n>x\n", "> [!note] Hi\n> x\n");
    // Tables line up, with pipes at both ends.
    is(
        "x\n|a|b `|` c|\n|:-|-:|\n|1 \\| 2|3|\n|long one|\ny",
        "x\n\n| a        | b `|` c |\n| :------- | ------: |\n| 1 \\| 2   |       3 |\n| long one |         |\n\ny\n",
    );
    is(
        "a | b\n--- | ---\n茶 | 1\n",
        "| a   | b   |\n| --- | --- |\n| 茶  | 1   |\n",
    );
    // Left as they are.
    for same in [
        "---\ntags:   [a]\n\n\n* x\n---\n\ntext\n",
        "```\n* a\n\n\n  b   \n```\n",
        "~~~sh\n#x\n```\n~~~\n",
        "x\n\n    * code\n\n\n    more\n\ny\n",
        "<div>\n  * a\n</div>\n",
        "$$\na  *  b\n\n\n$$\n",
        "![A](a.png) ![B](b.png)\n",
        "[^1]: foo\n    more\n",
        "- [link](a.md)\n- a - b\n",
        "- a\n\n  ```\n  x\n    y\n  ```\n",
        "5 > 3 | 2\n",
    ] {
        is(same, same)
    }
}
#[test]
fn formatting_keeps_the_cursor_and_is_one_step_back() {
    let was = "# T\n* one\n* two words\n\n\n\nend";
    let mut win = editing(was, was.find("words").unwrap());
    win.press(Key::Command('i'), "cmd shift");
    assert_eq!(win.text(), "# T\n\n- one\n- two words\n\nend\n");
    let at = win.state().edit.focus;
    assert!(win.text()[at..].starts_with("words"));
    win.type_keys("u");
    assert_eq!(win.text(), was);
    // Saving leaves the note alone, unless it is asked to format as well.
    win.press(Key::Command('s'), "cmd");
    assert_eq!(win.text(), was);
    win.act("tidy");
    win.type_keys(":w\n");
    assert_eq!(win.text(), "# T\n\n- one\n- two words\n\nend\n");
    win.type_keys("u:fmt\n");
    assert_eq!(win.text(), "# T\n\n- one\n- two words\n\nend\n");
}
#[test]
fn a_note_is_formatted_on_the_way_out_only_when_it_was_changed() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("m.md"), "* m\n").unwrap();
    let mut win = on_disk(d.path(), "m.md");
    win.act("tidy");
    win.act("home");
    assert_eq!(fs::read_to_string(d.path().join("m.md")).unwrap(), "* m\n");
    win.act("open:m.md");
    win.type_keys("ox\x1b");
    win.act("all");
    win.0.update(|s, _| {
        s.flush();
    });
    assert_eq!(
        fs::read_to_string(d.path().join("m.md")).unwrap(),
        "- m\n- x\n"
    );
}
#[test]
fn a_table_is_drawn_until_the_cursor_is_in_it() {
    let text = "top\n\n| a | b |\n|---|--:|\n| one | 2 |\n\nend";
    let mut win = editing(text, 0);
    assert!(win.0.find("table-5").is_some());
    let cell = text.find("one").unwrap();
    win.0.update(|s, _| s.settings.tables = false);
    win.click("cell-at-1-0");
    assert_eq!(win.state().edit.focus, cell);
    assert!(win.0.find("table-5").is_none(), "its text, to be edited");
    win.type_keys("G");
    assert!(win.0.find("table-5").is_some());
    // By keys: down into it, and out at the other end.
    win.type_keys("ggjj");
    assert_eq!(win.state().edit.focus, 5);
    assert!(win.0.find("table-5").is_none());
    win.type_keys("jjj");
    assert!(win.0.find("table-5").is_some());
    win.act("reading");
    assert!(win.0.find("table-5").is_some());
    // In a block of code it is code.
    let win = editing("top\n\n```\n| a | b |\n|---|---|\n```\n", 0);
    assert!(win.0.find("table-9").is_none());
    let wide = crate::tables::share(&[40., 500., 300.], 440.);
    assert_eq!(wide, [40., 200., 200.]);
}

/// Run by hand over a folder of notes: `HUSH_NOTES=~/Notes cargo test tidy_holds -- --ignored`.
#[test]
#[ignore = "needs a folder of notes"]
fn tidy_holds_on_real_notes() {
    use crate::tidy::tidy;
    let root = std::path::PathBuf::from(std::env::var("HUSH_NOTES").unwrap());
    let (mut all, mut changed, mut unsettled, mut refused) = (0, 0, 0, 0);
    for n in Library::load(&root).unwrap().notes {
        let once = tidy(&n.content);
        all += 1;
        changed += (once != *n.content) as u32;
        unsettled += (tidy(&once) != once) as u32;
        refused += (once == *n.content && crate::tidy::draft(&once) != once) as u32
    }
    // Counts only: what the notes say is nobody else's business.
    eprintln!("{all} notes, {changed} changed, {unsettled} unsettled, {refused} refused");
    assert_eq!((unsettled, refused), (0, 0))
}

#[test]
fn the_heading_waits_in_the_bar_while_reading() {
    let long = "# On the river\n\n".to_owned() + &"A line about the water.\n\n".repeat(80);
    // A narrow window keeps its bar for the tabs.
    let mut narrow = editing(&long, 0);
    narrow.act("reading");
    narrow.step();
    assert!(narrow.0.find("pinned").is_none());
    let mut win = editing_in(Window::sized(1100., 700.), &long, 0);
    let down = |win: &mut Window, y: f32| {
        win.0
            .update(move |_, tx| tx.scroll_to_instant("page", 0., y));
        win.step();
        win.step();
    };
    // Not while writing.
    down(&mut win, 600.);
    assert!(win.0.find("pinned").is_none());
    down(&mut win, 0.);
    win.act("reading");
    win.step();
    assert!(win.0.find("pinned").is_some() && !win.state().passed);
    down(&mut win, 600.);
    assert!(win.state().passed);
    // It stands in the middle.
    let (w, _) = win.state().size.get();
    let (x, _) = win.0.find("pinned").unwrap();
    assert!((x - w / 2.).abs() < 1., "{x}");
    // A press goes back up.
    win.click("pinned");
    for i in 1..60 {
        win.0.frame(i as f64 * 0.05);
    }
    assert!(!win.state().passed);
    win.act("reading");
    win.step();
    assert!(win.0.find("pinned").is_none());
    // In the hush it is all that is left of the bar, reading or writing, however narrow.
    for win in [&mut win, &mut narrow] {
        if win.state().reading {
            win.act("reading")
        }
        win.act("hush");
        win.step();
        assert!(win.state().hushed() && !win.state().reading);
        down(win, 600.);
        let (w, _) = win.state().size.get();
        let (x, _) = win.0.find("pinned").unwrap();
        assert!(win.state().passed && (x - w / 2.).abs() < 1., "{x}");
    }
    // Pressing it keeps the keyboard in the note.
    win.click("pinned");
    win.step();
    assert_eq!(win.focused().as_deref(), Some("editor"));
}

#[test]
fn a_new_note_asks_for_its_folder_and_a_few_letters_are_enough() {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    for dir in ["Travel/Japan", "Journal", "Work"] {
        fs::create_dir_all(root.join(dir)).unwrap()
    }
    let mut win = three(&root);
    let ask = |win: &mut Window, shift: bool| {
        win.press(Key::Command('n'), if shift { "cmd shift" } else { "cmd" })
    };
    // From a note it starts in that note's folder. Letters find a folder, Tab goes there.
    ask(&mut win, false);
    assert_eq!(
        (win.state().panel.as_str(), &*win.state().place),
        ("new-note", "")
    );
    win.type_keys("jap");
    assert_eq!(
        win.state().spots()[0],
        place::Spot::Folder("Travel/Japan".into(), vec![[7, 8], [8, 9], [9, 10]])
    );
    win.send(Key::Tab);
    assert_eq!(win.state().place, "Travel/Japan");
    win.type_keys("Ferry times\n");
    assert!(root.join("Travel/Japan/Ferry times.md").is_file());
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.send(Key::Escape);
    // The next one starts beside it. Backspace in the empty line goes up.
    ask(&mut win, false);
    assert_eq!(win.state().place, "Travel/Japan");
    win.send(Key::Backspace);
    assert_eq!(win.state().place, "Travel");
    // A slash settles the folder as well, and one that isn't there yet is made.
    win.type_keys("work/Ideas/Lamp\n");
    assert!(root.join("Work/Ideas/Lamp.md").is_file());
    win.send(Key::Escape);
    // The start of a folder's name is enough by itself.
    ask(&mut win, false);
    win.type_keys("jour\n");
    assert_eq!(win.state().current.as_ref().unwrap().folder, "Journal");
    win.send(Key::Escape);
    // A folder, without leaving the note.
    ask(&mut win, true);
    assert_eq!(win.state().panel, "new-folder");
    win.type_keys("\n");
    assert_eq!(win.state().panel, "new-folder", "a folder needs a name");
    win.send(Key::Escape);
    ask(&mut win, true);
    win.type_keys("trav/Korea\n");
    assert!(root.join("Travel/Korea").is_dir());
    assert_eq!(win.state().model.page, "editor");
    // From home it starts at the top.
    win.act("home");
    win.type_keys("n");
    assert_eq!(
        (win.state().panel.as_str(), &*win.state().place),
        ("new-note", "")
    );
    win.send(Key::Escape);
    assert!(win.state().panel.is_empty());
}
#[test]
fn a_place_never_leaves_the_folder_of_notes() {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    let mut win = three(&root);
    win.press(Key::Command('n'), "cmd");
    win.type_keys("../../../Out\n");
    assert!(root.join("Out.md").is_file());
}
#[test]
fn folders_are_found_by_typing() {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    for dir in ["Travel/Japan", "Journal", "Work"] {
        fs::create_dir_all(root.join(dir)).unwrap()
    }
    let mut win = three(&root);
    win.0
        .update(|s, _| s.keymaps.take("hush.keymap.set('i', 'jk', '<Esc>')"));
    win.act("home");
    win.type_keys("f");
    win.type_keys("japan");
    assert_eq!(win.state().folder_rows()[0].0, "Travel/Japan");
    win.send(Key::Enter);
    assert_eq!(win.state().model.folder, "Travel/Japan");
    // `jk` leaves the line, and then single letters work.
    win.act("home");
    win.type_keys("fjkjd");
    assert_eq!(win.state().panel, "delete");
    assert!(matches!(&win.state().target, Some((true, f)) if f == "Journal"));
    win.send(Key::Escape);
    // One that isn't there can be made on the spot.
    assert_eq!(win.state().panel, "folder");
    win.type_keys("iGarden\n");
    assert_eq!(win.state().panel, "new-folder");
    win.send(Key::Enter);
    assert!(root.join("Garden").is_dir());
}
#[test]
fn line_numbers_come_and_go_from_the_command_line() {
    let mut win = editing("# One\n\ntwo\n", 0);
    for (cmd, on) in [
        ("set nu", true),
        ("set nonu", false),
        ("set number", true),
        ("set nu!", false),
        ("set nu!", true),
    ] {
        win.type_keys(&format!(":{cmd}\n"));
        assert_eq!(win.state().settings.lines, on, "{cmd}");
        assert_eq!(win.state().edit.text, "# One\n\ntwo\n")
    }
}
#[test]
fn glass_lets_through_as_much_as_it_is_told_to() {
    let mut s = State::demo();
    s.settings.glass = true;
    let veils = [0., 45., 100.].map(|c| {
        s.settings.clear = c;
        s.palette().veil
    });
    assert!(
        veils[0] > 0.95 && veils[1] < 0.7 && veils[2] < 0.25,
        "{veils:?}"
    );
}

#[test]
#[ignore = "measures time; run by hand in release"]
fn line_numbers_cost_little() {
    for lines in [300, 1000, 3000] {
        for on in [false, true] {
            let text = "A line of words that is long enough to look like one.\n".repeat(lines);
            let mut win = editing(&text, 0);
            win.0.state.settings.lines = on;
            win.type_keys("i");
            let t = std::time::Instant::now();
            for _ in 0..30 {
                win.0.key(KeyEvent {
                    mods: Mods::default(),
                    key: Key::Text("a".into()),
                });
                win.step()
            }
            println!("{lines} lines, numbers {on}: {:?} a key", t.elapsed() / 30)
        }
    }
}
/// A key as Windows and Linux send it: Ctrl counts as the shortcut key and as itself.
fn ctrl(win: &mut Window, c: char, shift: bool) {
    win.0.key(KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            cmd: true,
            ctrl: true,
            shift,
            ..Default::default()
        },
    });
    win.step();
    win.step()
}
fn alt(win: &mut Window, key: Key) {
    win.0.key(KeyEvent {
        key,
        mods: Mods {
            alt: true,
            ..Default::default()
        },
    });
    win.step();
    win.step()
}
#[test]
fn ctrl_is_both_the_shortcut_key_and_vims_off_a_mac() {
    os::play(os::Os::Linux);
    let mut win = Window::new();
    // Shortcuts, on home and in a note.
    ctrl(&mut win, 'k', false);
    assert!(win.0.find("home-query").is_some());
    win.type_keys("kyo");
    // In a list, Ctrl J and K move.
    let at = win.0.state.selected;
    ctrl(&mut win, 'j', false);
    assert_ne!(win.0.state.selected, at);
    ctrl(&mut win, 'k', false);
    assert_eq!(win.0.state.selected, at);
    win.send(Key::Enter);
    assert_eq!(win.0.state.model.page, "editor");
    // Vim's own in Normal mode: half a page down and up, undo and redo, and numbers.
    win.0.state.edit = TextEdit::new("line\n".repeat(60));
    win.0.state.edit.set_caret(0);
    win.step();
    ctrl(&mut win, 'd', false);
    let down = win.0.state.edit.focus;
    assert!(down > 0 && !win.0.state.panes.split(), "Ctrl D scrolls");
    ctrl(&mut win, 'u', false);
    assert!(win.0.state.edit.focus < down);
    win.type_keys("x");
    let cut = win.0.state.edit.text.clone();
    win.type_keys("u");
    ctrl(&mut win, 'r', false);
    assert_eq!(win.0.state.edit.text, cut, "Ctrl R does it over");
    // Alt stands in for what Vim has taken.
    let size = win.0.state.settings.size;
    alt(&mut win, Key::Text("=".into()));
    assert!(win.0.state.settings.size > size);
    alt(&mut win, Key::Text("d".into()));
    assert!(win.0.state.panes.split() || win.0.state.splitting.is_some());
    win.send(Key::Escape);
    // With Shift it is always a shortcut, and typing leaves all but Escape's stand-in alone.
    win.type_keys("i");
    ctrl(&mut win, 'r', true);
    assert!(win.0.state.reading);
    ctrl(&mut win, 'r', true);
    assert!(!win.0.state.reading);
    os::play(os::Os::Mac)
}
#[test]
fn keys_are_called_what_each_system_calls_them() {
    assert_eq!(os::airy("Find  ⇧⌘K"), "Find  ⇧\u{2009}⌘\u{2009}K");
    os::play(os::Os::Windows);
    assert_eq!(os::airy("Find  ⇧⌘K"), "Find  Ctrl+Shift+K");
    assert_eq!(os::airy("⌘⌫ deletes"), "Ctrl+Backspace deletes");
    assert_eq!(os::airy("⌥⇧D"), "Alt+Shift+D");
    assert_eq!(os::bin(), "Recycle Bin");
    let all = crate::jot::glyphs("ctrl+alt+super+j");
    assert_eq!(os::airy(&all), "Ctrl+Win+Alt+J");
    let held = |key: Key, mods: Mods| crate::jot::recorded(&KeyEvent { key, mods });
    let both = Mods {
        cmd: true,
        ctrl: true,
        ..Default::default()
    };
    // Ctrl alone would take a key every app needs, though it arrives as two.
    assert_eq!(held(Key::Command('j'), both), None);
    let three = Mods {
        shift: true,
        ..both
    };
    let keys = held(Key::Command('j'), three);
    assert_eq!(keys.as_deref(), Some("ctrl+shift+j"));
    os::play(os::Os::Mac)
}
#[test]
fn windows_line_ends_and_names_are_kept() {
    let d = tempdir().unwrap();
    let file = d.path().join("a.md");
    fs::write(&file, "# A\r\n\r\none\r\n").unwrap();
    let n = vault::read(d.path(), &file).unwrap();
    assert_eq!(&*n.content, "# A\n\none\n");
    vault::write(d.path(), "a.md", &n.content, "# A\n\none\ntwo\n").unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "# A\r\n\r\none\r\ntwo\r\n"
    );
    // An edit made elsewhere still isn't written over.
    assert!(vault::write(d.path(), "a.md", "# A\n\none\n", "x").is_err());
    for (name, safe) in [
        ("Why? \"so\"", "Why so"),
        ("con", "_con"),
        ("COM3.notes", "_COM3.notes"),
        ("Company", "Company"),
        ("Ends. ", "Ends"),
    ] {
        assert_eq!(vault::portable(name), safe)
    }
}

/// The guide on the site: it has every command by both its names, and its Lua is right.
#[test]
fn the_guide_on_the_site_is_right() {
    let page = include_str!("../web/docs.html")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    for (name, title) in keymap::commands() {
        let row = format!("<li><span>{title}</span><code>{name}</code></li>");
        assert!(page.contains(&row), "{row}")
    }
    let rows = page.matches("<li><span>").count();
    assert_eq!(rows, keymap::commands().count());
    let mut read = 0;
    for part in page.split("<pre class=\"lua\"><code>").skip(1) {
        let lua = part.split("</code>").next().unwrap();
        // The first block names the parts of a call.
        if lua.contains("set(mode, keys, what") {
            continue;
        }
        let mut k = keymap::Keymaps::default();
        k.take(lua);
        assert_eq!(k.problem, None, "{lua}");
        read += 1
    }
    assert_eq!(read, 3);
}
/// What its functions do, as it says.
#[test]
fn the_functions_in_the_guide_work() {
    let page = include_str!("../web/docs.html");
    let lua = page.split("<pre class=\"lua\"><code>").nth(3).unwrap();
    let lua = lua.split("</code>").next().unwrap();
    let lua = lua.replace("&lt;", "<").replace("&gt;", ">");
    let mut win = mapped(&lua, "one");
    win.type_keys(" d");
    win.step();
    let date = chrono::Local::now().format("%A, %d %B");
    assert_eq!(win.0.state.edit.text, format!("one\n\n## {date}\n\n"));
}
/// A save in another editor reaches the app, also when the editor swaps the file for a new one.
#[test]
fn a_save_of_the_keymap_file_is_noticed() {
    use std::sync::atomic::Ordering::Relaxed;
    let (notes, d) = (tempdir().unwrap(), tempdir().unwrap());
    let file = d.path().join("keymaps.lua");
    let mut m = vault::Monitor::start(notes.path().to_owned(), Arc::new(|| {}));
    m.also(&file);
    std::thread::sleep(std::time::Duration::from_millis(300));
    m.keymaps.store(false, Relaxed);
    let told = |m: &vault::Monitor| {
        (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            m.keymaps.swap(false, Relaxed)
        })
    };
    fs::write(&file, "-- one").unwrap();
    assert!(told(&m), "a new file");
    std::thread::sleep(std::time::Duration::from_millis(500));
    m.keymaps.store(false, Relaxed);
    fs::write(d.path().join("k~"), "-- two").unwrap();
    fs::rename(d.path().join("k~"), &file).unwrap();
    assert!(told(&m), "a file put in its place");
}

#[test]
fn a_pane_fills_the_window_and_gives_it_back() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    // On one page F is Vim's, and looks for a letter.
    win.type_keys("$Fa");
    assert!(!win.state().panes.full);
    win.split(false);
    win.act("open:b.md");
    win.split(true);
    win.act("open:c.md");
    let panes = |win: &Window| {
        let all = win.state().panes.cols.iter().flatten();
        all.filter(|p| win.0.find(&format!("pane-{}", p.uid)).is_some())
            .count()
    };
    assert_eq!(panes(&win), 3);
    win.type_keys("F");
    for _ in 0..40 {
        win.step()
    }
    assert!(win.state().panes.full);
    assert_eq!(panes(&win), 1);
    assert_eq!(win.state().current.as_ref().unwrap().id, "c.md");
    win.type_keys("F");
    for _ in 0..40 {
        win.step()
    }
    assert_eq!(panes(&win), 3);
    // After an operator it is Vim's again, and while typing it is only a letter.
    let before = win.text().to_owned();
    win.type_keys("$dFc");
    assert_ne!(win.text(), before);
    assert!(!win.state().panes.full);
    win.type_keys("iF");
    assert!(!win.state().panes.full);
    win.press(Key::Enter, "cmd shift");
    assert!(win.state().panes.full);
    // Moving to another pane brings them all back, and so does closing this one.
    win.send(Key::Escape);
    win.press(Key::Text("h".into()), "ctrl");
    assert!(!win.state().panes.full);
    win.type_keys("F");
    win.send(Key::Command('w'));
    assert!(!win.state().panes.full);
    assert_eq!(win.state().panes.count(), 2);
    win.type_keys("F");
    win.send(Key::Command('w'));
    assert!(!win.state().panes.split() && !win.state().panes.full);
}
#[test]
fn the_name_and_the_heading_go_their_own_ways() {
    let note = |title: &str| Note {
        title: title.into(),
        ..Default::default()
    };
    for (name, text, one) in [
        ("Plan", "# Plan\n\ntext", true),
        ("Plan 2", "# plan\n", true),
        ("Plan", "# **Plan**", true),
        ("AB test", "# A/B test", true),
        ("Plan", "# ", true),
        ("Plan", "# The river\n", false),
        ("Plan B", "# Plan\n", false),
        ("Plan", "Plan\n", false),
        ("Plan", "## Plan\n", false),
    ] {
        assert_eq!(workspace::heads(&note(name), text), one, "{name}: {text}")
    }
    let d = tempdir().unwrap();
    let r = d.path().canonicalize().unwrap();
    fs::write(r.join("Trip.md"), "# Trip\n\nWords").unwrap();
    let root = r.clone();
    let mut win = wide(move |s| {
        s.settings.welcomed = true;
        s.settings.root = root;
        s.library = Library::load(&s.settings.root).unwrap();
        s.act("open:Trip.md")
    });
    win.step();
    win.step();
    assert!(win.0.find("title").is_some());
    // Another heading is only another heading.
    win.type_keys("ggA to the sea");
    assert!(win.0.find("title").is_some());
    win.send(Key::Escape);
    win.type_keys("G");
    win.step();
    assert!(win.0.find("title").is_some());
    assert!(r.join("Trip.md").exists(), "the file keeps its name");
    win.act("rename");
    win.0.update(|s, _| {
        s.title = TextEdit::new("Trip to the sea");
        s.titling = true
    });
    win.send(Key::Enter);
    win.step();
    assert!(r.join("Trip to the sea.md").exists());
    assert!(win.0.find("title").is_some());
}
#[test]
fn dates_on_home_can_be_put_away() {
    let mut win = Window::new();
    win.act("all");
    assert!(win.0.state.settings.dates);
    win.type_keys("D");
    assert!(!win.0.state.settings.dates);
    win.act("dates");
    assert!(win.0.state.settings.dates);
    let old: vault::Settings = serde_json::from_str("{}").unwrap();
    assert!(old.dates, "on for those who had Hush before");
}
#[test]
fn a_note_becomes_a_picture() {
    let d = tempdir().unwrap();
    let to = d.path().join("note.png");
    let mut win = wide(|s| {
        *s = State::demo();
        s.demo_editor()
    });
    win.press(Key::Command('s'), "cmd shift");
    assert_eq!(win.state().panel, "share");
    assert!(win.0.find("share-card").is_some());
    let made = |win: &mut Window, to: &std::path::Path| {
        let file = to.to_owned();
        win.0
            .update(move |s, tx| s.make_picture(share::To::File(file), 2., tx));
        for _ in 0..6 {
            win.step()
        }
        fs::read(to).unwrap()
    };
    let data = made(&mut win, &to);
    let (w, h, px) =
        rune::raster_rgba_contain(&data, 9000, 9000, rune::ImageLimits::new()).unwrap();
    assert_eq!(w, 1280);
    assert!(h > 1400, "all of the note, not only what fits: {h}");
    // Nothing shows through, and there is ink all the way down.
    assert!(px.chunks(4).all(|c| c[3] == 255));
    let ink = |y0: u32, y1: u32| {
        let row = (w * 4) as usize;
        let part = &px[row * y0 as usize..row * y1 as usize];
        part.chunks(4)
            .filter(|c| c[..3].iter().all(|v| *v > 90))
            .count()
    };
    assert!(ink(h / 4, h / 2) > 500 && ink(h - 340, h) > 100);
    assert!(win.state().panel.is_empty(), "it is over once it is saved");
    if let Some(dir) = std::env::var_os("HUSH_KEEP") {
        fs::copy(&to, std::path::Path::new(&dir).join("card.png")).unwrap();
    }
    // A long note is one picture as well.
    let mut win = editing(&"# Long\n\nA line of it.\n".repeat(150), 0);
    win.act("share");
    let data = made(&mut win, &to);
    let h = u32::from_be_bytes(data[20..24].try_into().unwrap());
    assert!(h > 8000, "{h}");
    // It can be copied, and Escape leaves the note as it was.
    win.act("share");
    win.type_keys("bx");
    assert!(win.state().plain);
    win.send(Key::Enter);
    for _ in 0..6 {
        win.step()
    }
    assert!(win.state().toast.as_ref().unwrap().0.contains("copied"));
}

#[test]
fn colours_can_be_read_in_every_theme() {
    for t in finder::THEMES.iter() {
        let p = State::demo().palette_of(t);
        for (id, ..) in tones::TONES {
            let c = tones::tone(id, p).unwrap();
            assert!(tones::contrast(c, p.bg) >= 4.5, "{id} in {}", t.name);
            let set = vault::Settings {
                head_tone: id.into(),
                ..Default::default()
            };
            let band = tones::Tints::of(&set, p).heads[0].unwrap();
            let band = p.bg.mix(band.alpha(1.), band.a);
            assert!(
                tones::contrast(p.ink, band) >= 4.5,
                "a heading on {id} in {}",
                t.name
            );
        }
        // Nobody gets a colour they didn't ask for.
        let none = tones::Tints::of(&vault::Settings::default(), p);
        assert!(none.bold.is_none() && none.italic.is_none());
        assert!(none.heads.iter().all(Option::is_none));
    }
}
#[test]
fn a_heading_has_a_band_once_it_has_a_colour() {
    let s = State::demo();
    let mut p = s.palette();
    let src = "# One\n\n## Two\n\nwords\n\n```\n# not one\n```";
    let plain = editor::bands_for_test(src, p);
    let set = vault::Settings {
        head_tone: "teal".into(),
        ..Default::default()
    };
    p.tints = tones::Tints::of(&set, p);
    assert_eq!(editor::bands_for_test(src, p), plain + 2);
}
#[test]
fn rows_of_an_item_begin_under_its_words() {
    let p = State::demo().palette();
    let src = "- one\n  - two\n    - three\n      - four\n        - five\n10. ten\nwords";
    let lays = editor::lays_for_test(src, 16., 24., p);
    for (i, l) in lays.iter().take(5).enumerate() {
        assert!((l.first_line_x - 24. * i as f32).abs() < 0.01, "{i}: {l:?}");
        assert!(l.wrap_x > l.first_line_x + 12., "{i}: {l:?}");
    }
    assert!(
        lays[5].wrap_x > lays[0].wrap_x,
        "a longer number, a deeper row"
    );
    assert!(lays.get(6).is_none_or(|l| l.wrap_x == 0.));
    // Two spaces, four, or a tab: a level is a level.
    for src in ["- a\n  - b", "- a\n    - b", "- a\n\t- b"] {
        let l = editor::lays_for_test(src, 16., 40., p);
        assert!((l[1].first_line_x - 40.).abs() < 0.01, "{src:?}");
    }
    // Every level has a shape of its own.
    let src = "- one\n  - two\n    - three\n      - four\n        - five";
    let (_, faces) = editor::styles_for_test(src, 16., p, None);
    let shapes: Vec<_> = faces.iter().map(|f| f.1).collect();
    assert_eq!(
        shapes,
        [
            "Hush Disc",
            "Hush Ring",
            "Hush Square",
            "Hush Dash",
            "Hush Disc"
        ]
    );
}
const FOLDING: &str = "# Top\n\n## A\n\none\ntwo\n\n## B\n\n- x\n  - y\n    - z\n- w\n";
#[test]
fn what_can_be_folded() {
    let under = |src: &str| -> Vec<(String, usize)> {
        folds::all(src)
            .into_iter()
            .map(|(at, r)| {
                let line = src[at..].lines().next().unwrap().trim().to_owned();
                (line, src[r].matches('\n').count())
            })
            .collect()
    };
    let want = [
        ("# Top", 12),
        ("## A", 3),
        ("## B", 5),
        ("- x", 2),
        ("- y", 1),
    ];
    let want: Vec<_> = want.iter().map(|(a, b)| (a.to_string(), *b)).collect();
    assert_eq!(under(FOLDING), want);
    // A heading inside code is code.
    assert_eq!(under("```\n# no\nx\n```\n").len(), 0);
    assert_eq!(under("plain\n\nwords").len(), 0);
}
#[test]
fn z_folds_and_za_folds_everything() {
    let at = FOLDING.find("## A").unwrap();
    let mut win = editing(FOLDING, at);
    let closed = |win: &Window| win.state().hidden("sample", FOLDING).len();
    let id = win.state().current.as_ref().unwrap().id.clone();
    let shut = |win: &Window| win.state().hidden(&id, win.text()).len();
    assert_eq!(closed(&win), 0);
    win.type_keys("z");
    assert_eq!(shut(&win), 0, "it waits for another letter first");
    win.0.frame(0.4);
    win.step();
    assert_eq!(shut(&win), 1);
    // The closed part counts as one line.
    win.type_keys("j");
    assert_eq!(
        win.state().edit.focus,
        FOLDING.find("\n## B").unwrap(),
        "past the fold"
    );
    win.type_keys("k");
    assert_eq!(win.state().edit.focus, at);
    win.type_keys("z");
    win.0.frame(0.4);
    win.step();
    assert_eq!(shut(&win), 0);
    // All of it, there and back.
    win.type_keys("za");
    assert_eq!(shut(&win), 2);
    win.type_keys("za");
    assert_eq!(shut(&win), 0);
    // Vim's own are still there and fold nothing.
    for keys in ["zz", "zt", "zb"] {
        win.type_keys(keys);
        win.0.frame(0.4);
        win.step();
        assert_eq!(shut(&win), 0, "{keys}")
    }
    // Deleting a closed heading takes what is under it, and undo brings it back.
    win.act(&format!("fold-at:{at}"));
    assert_eq!(shut(&win), 1);
    win.type_keys("dd");
    assert!(!win.text().contains("two") && win.text().contains("## B"));
    win.type_keys("u");
    assert_eq!(win.text(), FOLDING);
}
#[test]
fn folds_keep_their_line_and_open_for_the_cursor() {
    let mut win = editing(FOLDING, 0);
    let id = win.state().current.as_ref().unwrap().id.clone();
    let b = FOLDING.find("## B").unwrap();
    win.act(&format!("fold-at:{b}"));
    // Something is written above.
    win.type_keys("Onew\x1b");
    let now = win.state().hidden(&id, win.text());
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].0, win.text().find("## B").unwrap());
    // A search that ends inside opens it.
    win.0.update(|s, _| {
        let at = s.edit.text.find("- w").unwrap();
        s.edit.set_caret(at + 1)
    });
    win.step();
    win.step();
    assert!(win.state().hidden(&id, win.text()).is_empty());
}
#[test]
fn numbers_can_count_from_the_cursor() {
    let mut win = editing("a\nb\nc", 0);
    win.type_keys(":set rnu\n");
    assert!(win.state().settings.relative);
    win.type_keys(":set nornu\n");
    assert!(!win.state().settings.relative);
    win.act("relative");
    assert!(win.state().settings.relative);
}
#[test]
fn panes_are_resized_by_their_line_and_by_keys() {
    let d = tempdir().unwrap();
    let mut win = three(d.path());
    win.split(false);
    win.act("open:b.md");
    win.split(true);
    win.act("open:c.md");
    let sizes = |win: &Window| -> Vec<[f32; 4]> {
        let g = &win.state().panes;
        let (w, h) = g.room.get();
        g.rects(w, h).into_iter().map(|r| r.2).collect()
    };
    let was = sizes(&win);
    // Taken hold of above the middle, where the other line meets it.
    let upright = |win: &Window| {
        let (x, y) = win.0.find("seam-0").unwrap();
        (x, y - 200.)
    };
    let at = upright(&win);
    win.drag(at, (at.0 + 120., at.1), true);
    let now = sizes(&win);
    assert!(
        (now[0][2] - was[0][2] - 120.).abs() < 1.5,
        "{was:?} {now:?}"
    );
    assert!((now[1][2] - was[1][2] + 120.).abs() < 1.5);
    assert!(win.state().pulling.is_none());
    let at = win.0.find("seam-1-0").unwrap();
    win.drag(at, (at.0, at.1 - 60.), true);
    assert!((sizes(&win)[1][3] - was[1][3] + 60.).abs() < 1.5);
    // Never so small that nothing fits.
    let at = upright(&win);
    win.drag(at, (1179., at.1), true);
    assert!(sizes(&win)[1][2] >= 160., "{:?}", sizes(&win));
    win.act("pane-even");
    let even = sizes(&win);
    assert!((even[0][2] - even[1][2]).abs() < 1. && (even[1][3] - even[2][3]).abs() < 1.);
    // By keys, the live pane grows on either side of the line.
    win.act("pane-taller");
    assert!(sizes(&win)[2][3] > even[2][3] + 30.);
    win.act("pane-wider");
    assert!(sizes(&win)[2][2] > even[2][2] + 30.);
}
#[test]
fn a_picture_of_a_note_has_only_what_is_wanted() {
    let mut win = wide(|s| {
        *s = State::demo();
        s.demo_editor()
    });
    let app = win.state().theme().id.clone();
    win.act("share");
    for (key, id) in [("n", "name"), ("d", "date"), ("e", "sign")] {
        win.type_keys(key);
        assert!(win.state().cuts.contains(id));
        win.step()
    }
    win.type_keys("d");
    assert!(!win.state().cuts.contains("date"), "and back again");
    assert!(
        win.0.find("part-pictures").is_none(),
        "there are none in it"
    );
    // Its theme is its own.
    win.type_keys("l");
    assert!(win.state().dress.as_ref().is_some_and(|d| *d != app));
    assert_eq!(win.state().theme().id, app);
    win.click("share-theme--1");
    assert!(win.state().dress.is_none(), "with the app again");
    win.click("part-name");
    assert!(!win.state().cuts.contains("name"));
}
#[test]
fn the_banner_is_a_button_on_the_page() {
    let mut win = editing("words", 0);
    assert!(win.0.find("name-banner").is_some());
    win.act("reading");
    assert!(win.0.find("name-banner").is_none(), "reading has no tools");
}

/// A long note with everything whose lines are drawn in a way of their own.
fn motley(name: &str) -> String {
    let long = "words that go on for long enough to be set in more than one row of a narrow pane ";
    let mut out = format!("# {name}\n\nIntro\n\n- One\n    - Two\n\n");
    for i in 0..6 {
        out += &format!(
            "## Part {i}\n\n- **Bold** {long}\n\n![{name}{i}](moon.jpg \"A caption\")\n- Under it\n\n\
             > Quoted {long}\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n```rust\nlet a = 1;\n```\n\n\
             - [ ] To do\n- [ ] More, with `code`\n\n---\n\n{long}\n\n"
        )
    }
    out
}
/// Two of those side by side, the second one live.
fn steady() -> (tempfile::TempDir, Window) {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    let moon = root.join("moon.jpg");
    png(&moon);
    for name in ["left", "right"] {
        fs::write(root.join(format!("{name}.md")), motley(name)).unwrap()
    }
    let mut win = wide(move |s| {
        s.settings.welcomed = true;
        s.settings.lines = true;
        s.settings.hints = 9;
        s.settings.root = root;
        s.library = Library::load(&s.settings.root).unwrap();
        s.model.page = "all".into();
        s.refresh();
        s.act("open:left.md")
    });
    for _ in 0..3 {
        win.step()
    }
    win.press(Key::Command('d'), "cmd");
    win.act("open:right.md");
    developed(&mut win, "moon.jpg");
    settle(&mut win);
    (d, win)
}
/// Long enough for anything that glides to have arrived.
fn settle(win: &mut Window) {
    for _ in 0..40 {
        win.step()
    }
}
/// Where the pages, their pictures and their numbers are.
fn places(win: &Window) -> Vec<(String, [i32; 4])> {
    let whole = |r: [f32; 4]| r.map(|v| (v * 2.).round() as i32);
    let mut out = vec![];
    for e in win.0.elements() {
        // What is in a table is a field while the cursor is in it.
        if e.exiting || e.rect[0] < 0. || e.path.contains("/table-") {
            continue;
        }
        let number = |t: &String| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        let side = if e.rect[0] < 590. { "left" } else { "right" };
        if e.key.as_deref() == Some("page") {
            out.push((
                format!("{side} page"),
                whole([0., 0., e.scrolled[0], e.scrolled[1]]),
            ))
        } else if let Some(l) = e.label.as_ref().filter(|l| {
            l.strip_prefix("left")
                .or(l.strip_prefix("right"))
                .is_some_and(|n| n.parse::<u32>().is_ok())
        }) {
            out.push((format!("picture {l}"), whole(e.rect)))
        } else if let Some(t) = e.text.as_ref().filter(|t| number(t)) {
            out.push((format!("{side} line {t}"), whole(e.rect)))
        }
    }
    out.sort();
    out.dedup();
    out
}
#[test]
fn panes_stand_still_when_the_keyboard_moves() {
    let (_d, mut win) = steady();
    // Wherever the cursor is, in sight or scrolled away from.
    for (at, wheel) in [
        ("Intro", 0.),
        ("To do", 0.),
        ("| 1 |", 0.),
        ("let a", 0.),
        ("Under", 900.),
    ] {
        for side in ["h", "l"] {
            win.press(Key::Text(side.into()), "ctrl");
            win.0.update(move |s, tx| {
                let i = s.edit.text.rfind(at).unwrap();
                s.edit.set_caret(i);
                tx.scroll_center("cursor")
            });
            settle(&mut win);
            if wheel > 0. {
                win.0
                    .wheel(if side == "h" { 300. } else { 900. }, 400., wheel);
                settle(&mut win)
            }
        }
        let before = places(&win);
        assert!(before.iter().any(|x| x.0 == "picture left5"));
        // The pages really are scrolled, all but the first time.
        let top = |side: &str| {
            let name = format!("picture {side}0");
            before.iter().find(|x| x.0 == name).unwrap().1[1]
        };
        assert!(at == "Intro" || top("left") < 0 && top("right") < 0);
        for way in ["h", "l", "click left", "click right"] {
            match way {
                "click left" => {
                    win.0.pointer_down(300., 400.);
                    win.0.pointer_up(300., 400.)
                }
                "click right" => {
                    win.0.pointer_down(900., 400.);
                    win.0.pointer_up(900., 400.)
                }
                _ => win.press(Key::Text(way.into()), "ctrl"),
            }
            // In the frames that follow, and once everything is still.
            for frames in [1, 1, 40] {
                for _ in 0..frames {
                    win.step()
                }
                let after = places(&win);
                let moved: Vec<_> = before
                    .iter()
                    .filter(|b| !after.contains(b))
                    .map(|b| (b, after.iter().find(|a| a.0 == b.0)))
                    .take(6)
                    .collect();
                assert!(
                    moved.is_empty(),
                    "cursor at {at}, wheel {wheel}, {way}: {moved:#?}"
                );
            }
            let left = way == "h" || way == "click left";
            let id = &win.state().current.as_ref().unwrap().id;
            assert_eq!(id, if left { "left.md" } else { "right.md" });
        }
    }
}
#[test]
fn a_pane_being_read_stands_still_too() {
    let (_d, mut win) = steady();
    win.act("reading");
    settle(&mut win);
    assert!(win.state().reading);
    // As far down as it goes, where a page of another length would have to move.
    win.0.wheel(900., 400., 90000.);
    settle(&mut win);
    let before = places(&win);
    assert!(before.iter().any(|x| x.0 == "picture right5"));
    for side in ["h", "l"] {
        win.press(Key::Text(side.into()), "ctrl");
        settle(&mut win);
        assert_eq!(before, places(&win), "went {side}");
    }
}
#[test]
fn return_opens_a_picture_and_it_is_cropped_there() {
    let mut win = album("![A|300](moon.jpg)\n\n![B|200](moon.jpg)");
    let at = win.state().gallery()[0];
    win.send(Key::Enter);
    assert_eq!(win.state().viewing, Some(at));
    // The frame comes up where the picture is, on the same frame, and the page behind has none.
    win.type_keys("c");
    assert_eq!(win.state().viewing, Some(at));
    assert!(win.0.find("crop-frame").is_some() && win.0.find("viewer").is_some());
    assert!(win.0.find("crop-foot").is_none());
    // Escape ends the cropping first and the large picture after it.
    win.send(Key::Escape);
    assert!(win.state().cropping.is_none());
    assert_eq!(win.state().viewing, Some(at));
    win.type_keys("cL");
    win.type_keys("LL");
    win.0.key(KeyEvent {
        key: Key::Text("H".into()),
        mods: Mods {
            shift: true,
            ..Default::default()
        },
    });
    win.step();
    win.send(Key::Enter);
    assert!(words(&win).starts_with("![A|"), "{}", words(&win));
    assert!(
        words(&win).contains("#xywh=percent:0,0,98,100"),
        "{}",
        words(&win)
    );
    assert_eq!(win.state().viewing, Some(at));
    win.send(Key::Escape);
    assert_eq!(win.state().viewing, None);
    // On the page it is cropped on the page.
    win.type_keys("c");
    assert_eq!(win.state().viewing, None);
    assert!(win.0.find("crop-foot").is_some())
}
#[test]
fn a_picture_dims_to_a_limit() {
    use crate::pictures::embeds;
    let mut win = album("![A|300](moon.jpg)");
    for dim in ["&dim=20", "&dim=40", "&dim=60", ""] {
        win.type_keys("D");
        let tag = if dim.is_empty() { "" } else { "#align=left" };
        assert_eq!(words(&win), format!("![A|300](moon.jpg{tag}{dim})"))
    }
    // All of them, and one that doesn't follow.
    for _ in 0..9 {
        win.act("dim-all:1")
    }
    assert_eq!(win.state().settings.dim, crate::pictures::DARKEST);
    win.type_keys("D");
    assert_eq!(words(&win), "![A|300](moon.jpg#align=left&dim=0)");
    let e = embeds("![](a.png#align=left&dim=99)").next().unwrap();
    assert_eq!(e.pose.dim, Some(crate::pictures::DARKEST));
    let e = embeds("![[a.png#align=left&dim=40|320]]").next().unwrap();
    assert_eq!(
        (e.file.as_str(), e.pose.dim, e.wide),
        ("a.png", Some(40), Some(320.))
    )
}
#[test]
fn a_picture_is_never_tied_to_a_bullet() {
    let put = |text: &str, at: usize| {
        let mut ed = TextEdit::new(text);
        ed.set_caret(at);
        crate::editor::put_picture(&mut ed, "![](a.png)");
        (ed.text.to_string(), ed.focus)
    };
    assert_eq!(put("- ", 2).0, "- \n![](a.png)");
    assert_eq!(put("- one\n- two", 2).0, "- one\n![](a.png)\n- two");
    assert_eq!(put("  1. one", 8).0, "  1. one\n![](a.png)");
    assert_eq!(put("- [ ] a", 6).0, "- [ ] a\n![](a.png)");
    assert_eq!(put("## Part", 3).0, "## Part\n![](a.png)");
    // The cursor is after it, so a second one stands beside it.
    assert_eq!(put("- one", 5).1, "- one\n![](a.png)".len());
    assert_eq!(put("words", 5).0, "words![](a.png)");
    assert_eq!(put("```\n- x\n```", 7).0, "```\n- x![](a.png)\n```")
}
#[test]
fn a_question_mark_brings_up_the_shortcuts() {
    let mut win = editing("one two", 0);
    win.type_keys("?");
    assert_eq!(win.state().panel, "keys");
    win.type_keys("?");
    assert_eq!(win.state().panel, "");
    win.act("reading");
    win.type_keys("?");
    assert_eq!(win.state().panel, "keys");
    win.send(Key::Escape);
    win.act("reading");
    // While typing it is a letter.
    win.type_keys("i?");
    assert_eq!(win.text(), "?one two")
}
#[test]
fn closing_a_tab_leaves_the_others_where_they_are() {
    let d = tempdir().unwrap();
    for id in "abcdefgh".chars() {
        fs::write(d.path().join(format!("{id}.md")), format!("# {id}")).unwrap()
    }
    let mut win = three(d.path());
    for id in "bcdefgh".chars() {
        win.act(&format!("open:{id}.md"))
    }
    let tabs = |win: &Window| -> Vec<(String, [i32; 4])> {
        let mut out: Vec<_> = win
            .0
            .elements()
            .iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| {
                let id = e.key.as_ref()?.strip_prefix("tab-")?;
                Some((id.to_string(), e.rect.map(|v| v.round() as i32)))
            })
            .collect();
        out.sort_by_key(|t| t.1[0]);
        out
    };
    win.act("open:a.md");
    settle(&mut win);
    // Going from one to the next moves none of those on show.
    let all = tabs(&win);
    let first = all[1].0.clone();
    win.click(&format!("tab-{first}"));
    settle(&mut win);
    assert_eq!(tabs(&win), all);
    // One that closes takes itself away. Those before it stay, in the order they were.
    let gone = all[2].0.clone();
    win.click(&format!("shut-{gone}"));
    settle(&mut win);
    let left = tabs(&win);
    assert_eq!(left[0], all[0]);
    assert_eq!(left[1], all[1]);
    let order = |t: &[(String, [i32; 4])]| t.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    let kept: Vec<_> = order(&all).into_iter().filter(|x| *x != gone).collect();
    let now: Vec<_> = order(&left)
        .into_iter()
        .filter(|x| kept.contains(x))
        .collect();
    assert_eq!(now, kept)
}
#[test]
fn blocks_are_written_changed_and_wrapped() {
    let put = |text: &str, (a, b): (usize, usize), id: &str| {
        let mut ed = TextEdit::new(text);
        ed.set_selection(a, b);
        crate::blocks::write(&mut ed, crate::blocks::find(id).unwrap());
        let mut out = ed.text.to_string();
        out.insert(ed.focus, '^');
        out
    };
    assert_eq!(put("", (0, 0), "idea"), "> [!idea] Idea\n> ^");
    assert_eq!(
        put("one\ntwo", (1, 1), "tip"),
        "one\n\n> [!tip] Tip\n> ^\n\ntwo"
    );
    assert_eq!(
        put("one\n\n\n\ntwo", (5, 5), "tip"),
        "one\n\n> [!tip] Tip\n> ^\n\ntwo"
    );
    assert_eq!(
        put("a\nb\n\nc", (0, 3), "key"),
        "> [!key] Key point\n> a\n> b^\n\nc"
    );
    // The kind changes, and the title only when it was the kind's name.
    assert_eq!(
        put("> [!tip] Tip\n> x", (16, 16), "goal"),
        "> [!goal] Goal\n> x^"
    );
    assert_eq!(
        put("> [!hint] Mine\n> x", (18, 18), "goal"),
        "> [!goal] Mine\n> x^"
    );
    // From the page: the letters of a name, then Return, and the words go into it.
    let mut win = editing("one\n", 0);
    win.act("blocks");
    win.step();
    assert_eq!(win.focused().as_deref(), Some("pick-query"));
    win.type_keys("recip\n");
    win.type_keys("Rice");
    assert_eq!(win.text(), "one\n\n> [!food] Recipe\n> Rice\n");
    // The arrows go over the whole of them and come back.
    win.type_keys("\x1b");
    win.act("blocks");
    win.step();
    let was = win.state().pick;
    for k in [Key::Right, Key::Down, Key::Up, Key::Left] {
        win.send(k)
    }
    assert_eq!(win.state().pick, was);
    for _ in 0..30 {
        win.send(Key::Down)
    }
    win.send(Key::Enter);
    assert!(win.state().panel.is_empty())
}
#[test]
fn every_kind_of_block_can_be_told_apart() {
    let mut seen = std::collections::HashSet::new();
    for k in &crate::kinds::KINDS {
        assert!(seen.insert(k.id.to_string()), "{}", k.id);
        for o in k.other {
            assert!(seen.insert(o.to_string()), "{o}")
        }
        assert_eq!(crate::blocks::find(&k.id.to_uppercase()).unwrap().id, k.id);
        assert!(k.tone.is_empty() || hex(k.tone).is_some())
    }
}
/// Walks the cursor down a page with everything on it, and looks for anything that moves.
#[test]
fn nothing_moves_when_the_cursor_goes_down_the_page() {
    let (_d, mut win) = steady();
    win.0.update(|s, _| {
        let text = s
            .edit
            .text
            .replace("> Quoted", "> [!tip] A title\n> Quoted");
        s.edit = TextEdit::new(text);
        s.settings.lines = true
    });
    win.type_keys("gg");
    settle(&mut win);
    let look = |win: &Window| -> std::collections::BTreeMap<String, i32> {
        let all = places(win);
        // Against the first of them, as the page itself scrolls along.
        let top = all.iter().find(|p| p.0 == "picture right0").unwrap().1[1];
        all.into_iter()
            .filter(|p| p.0.starts_with("right line") || p.0.starts_with("picture right"))
            .map(|p| (p.0, p.1[1] - top))
            .collect()
    };
    let mut was = look(&win);
    let mut odd = vec![];
    for _ in 0..40 {
        win.type_keys("j");
        settle(&mut win);
        let now = look(&win);
        let line = crate::editor::line_at(win.text(), win.state().edit.focus);
        let line = win.text()[line.0..line.1].to_owned();
        let moved = now
            .iter()
            .find(|(k, y)| was.get(*k).is_some_and(|w| (w - **y).abs() > 1));
        if let Some((k, y)) = moved {
            odd.push(format!("{line:?}: {k} {} to {y}", was[k]))
        }
        was = now
    }
    assert!(odd.is_empty(), "{odd:#?}")
}
/// A long note with some of everything in it.
fn everything(parts: usize) -> String {
    let part = "## Part\n\nA line of words that is long enough to look like one, with **bold** and *slanted* ones and a [[link]].\n\n- one item\n  - under it\n- [ ] a box to tick\n- [x] one that is\n\n> [!tip] Tomorrow\n> Take the first train.\n\n```rust\nfn main() { let a = 1; }\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nAnother line of words, and then one more, so that it wraps once on the page as most of them do.\n\n";
    format!("# Long\n\n{}", part.repeat(parts))
}
/// `cargo test --release speed -- --ignored --nocapture`
#[test]
#[ignore = "measures time; run by hand in release"]
fn speed() {
    let mid = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        (all[all.len() / 2], all[all.len() * 95 / 100])
    };
    let time = |name: &str, n: usize, f: &mut dyn FnMut(usize)| {
        let all = (0..n)
            .map(|i| {
                let t = std::time::Instant::now();
                f(i);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let (half, most) = mid(all);
        println!("{name:<34} {half:8.3} ms   p95 {most:8.3} ms")
    };
    let press = |win: &mut Window, k: &str| {
        win.0.key(KeyEvent {
            mods: Mods::default(),
            key: Key::Text(k.into()),
        });
        win.step()
    };
    for parts in [4, 40, 160] {
        let text = everything(parts);
        let lines = text.lines().count();
        let mut win = editing(&text, 0);
        time(&format!("{lines} lines: move down"), 60, &mut |_| {
            press(&mut win, "j")
        });
        for (what, at) in [("a letter", "\n\nAnother"), ("in a table", "| 1 |")] {
            let i = win.0.state.edit.text.find(at).unwrap_or(0) + 2;
            win.0.update(|s, _| {
                s.cell = None;
                s.edit.set_caret(i)
            });
            win.step();
            win.type_keys("i");
            assert_eq!(win.0.state.cell.is_some(), what == "in a table", "{what}");
            time(&format!("{lines} lines: type {what}"), 60, &mut |_| {
                press(&mut win, "a")
            });
            win.type_keys("\x1b")
        }
        time(&format!("{lines} lines: a still frame"), 60, &mut |_| {
            win.step()
        });
        win.type_keys("\x1b");
        time(&format!("{lines} lines: scroll"), 60, &mut |_| {
            win.0.wheel(400., 300., 40.);
            win.step()
        });
    }
    let mut win = Window::new();
    let one = win.0.state.library.notes[0].clone();
    win.0.state.library.notes = (0..3000)
        .map(|i| {
            let mut n = one.clone();
            n.id = format!("{i}.md");
            n.title = format!("Note {i} about the river");
            n.content = format!("{}\nneedle{i}\n", everything(1)).into();
            n
        })
        .collect();
    win.0.update(|s, _| s.refresh());
    win.step();
    time("3000 notes: home, move down", 40, &mut |_| {
        press(&mut win, "j")
    });
    win.0.update(|s, _| s.act("deep"));
    win.step();
    win.step();
    time("3000 notes: search the text", 20, &mut |i| {
        press(&mut win, ["n", "e", "e", "d"][i % 4])
    });
}
/// Lines that go, or come, take what is under them along in one frame. What is over them stays.
#[test]
fn deleted_lines_move_nothing_that_is_over_them() {
    for (at, keys) in [
        ("- Words 5", "dd"),
        ("- Words 5", "jdd"),
        ("- Words 5", "d8j"),
        ("- Words 5", "dap"),
        ("- Words 5", "ddu"),
        ("- Words 5", "ddp"),
        ("- Words 5", "o\x08"),
        ("> Quote 5", "Vjjd"),
        ("![5", "x"),
        ("| x5 |", "dd"),
        ("- Words 9", "dd"),
        // At the end of the page there is less and less under it.
        ("the end", "dddddddd"),
        ("the end", "d3k"),
        ("the end", "i\x08\x08"),
    ] {
        let mut text = String::from("# T\n\n");
        for i in 0..10 {
            text += &format!(
                "- Words {i}\n\n![{i}|400](moon.jpg)\n\n> [!tip] Tip\n> Quote {i}\n\n\
                 | A |\n| - |\n| x{i} |\n\n```\nlet {i}\n```\n\n"
            );
        }
        text += "one\n\ntwo\n\nthree\n\nthe end";
        let mut win = album(&text);
        win.0.update(move |s, tx| {
            s.settings.lines = true;
            let i = s.edit.text.find(at).unwrap();
            s.edit.set_caret(i);
            tx.scroll_center("cursor")
        });
        settle(&mut win);
        // Pictures by their names, and everything else that hangs in the text by its number.
        let look = |win: &Window| -> std::collections::BTreeMap<String, f32> {
            let all = win.0.elements();
            let named = |e: &rune::ElementInfo| e.label.as_ref().is_some_and(|l| l.len() == 1);
            assert!(!all.iter().any(|e| e.exiting && named(e)), "{at} {keys}");
            all.iter()
                .filter_map(|e| {
                    let name = match (&e.label, &e.text) {
                        (Some(l), _) if l.len() == 1 => format!("picture {l}"),
                        (_, Some(t)) if e.rect[0] < 400. && t.parse::<u32>().is_ok() => {
                            format!("line {t}")
                        }
                        _ => return None,
                    };
                    Some((name, e.rect[1]))
                })
                .collect()
        };
        let was = look(&win);
        // The first line that can move.
        let cut = win.text()[..win.state().edit.focus].matches('\n').count();
        let cut = cut - if keys == "d3k" { 3 } else { 0 };
        for k in keys.chars() {
            win.type_keys(&k.to_string());
            let now = look(&win);
            // Something that glides is still on its way two frames later.
            win.step();
            win.step();
            assert_eq!(look(&win), now, "{at} {keys}: it lands at once")
        }
        let now = look(&win);
        let cut = cut - keys.matches("dd").count().saturating_sub(1).min(cut);
        for n in 1..=cut {
            let name = format!("line {n}");
            if let (Some(a), Some(b)) = (was.get(&name), now.get(&name)) {
                assert!(
                    (a - b).abs() < 1.,
                    "{at} {keys}: {name} went from {a} to {b}"
                )
            }
        }
    }
}
#[test]
fn the_page_follows_the_cursor_when_most_of_a_note_goes() {
    let mut win = album(&format!("start\n\n{}", everything(12)));
    win.type_keys("G");
    settle(&mut win);
    win.type_keys("dgg");
    settle(&mut win);
    win.type_keys("iback");
    settle(&mut win);
    let at = win
        .0
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("editor"));
    assert!(at.unwrap().rect[1] > 0.)
}
const SHEET: &str = "Before\n\n| Name | Notes  | Done |\n| ---- | ------ | :--: |\n| Tofu | silken |      |\n| Rice | brown  |      |\n\nAfter";
/// The table of a note, as its cells.
fn cells_of(win: &Window) -> Vec<Vec<String>> {
    let text = win.text();
    let r = crate::grid::at(text, text.find('|').expect("a table"))
        .expect("a table")
        .0;
    crate::grid::Sheet::read(text, r).rows
}
/// Which cell is open, and what it says.
fn open_cell(win: &Window) -> Option<(usize, usize, String)> {
    let c = win.state().cell.as_ref()?;
    Some((c.row, c.col, c.edit.text.clone()))
}
fn sheet(find: &str) -> Window {
    let mut win = editing(SHEET, SHEET.find(find).unwrap());
    win.step();
    win
}
#[test]
fn a_table_is_written_in_while_it_is_drawn() {
    // Where the cursor is, the keys, the row and column it ends in, and what the table says then.
    for (find, keys, (row, col), at, says) in [
        ("Tofu", "x", (1, 0), (1, 0), "ofu"),
        ("Tofu", "ea!", (1, 0), (1, 0), "Tofu!"),
        ("Tofu", "ciwMiso", (1, 0), (1, 0), "Miso"),
        ("Tofu", "D", (1, 0), (1, 0), ""),
        ("Tofu", "ccx", (1, 0), (1, 0), "x"),
        ("Tofu", "jx", (2, 0), (2, 0), "ice"),
        ("Tofu", "wx", (1, 1), (1, 1), "ilken"),
        ("silken", "hx", (1, 0), (1, 0), "Tof"),
        ("Rice", "ox", (3, 0), (3, 0), "x"),
        ("Rice", "Ox", (2, 0), (2, 0), "x"),
        ("Tofu", "dd", (1, 0), (1, 0), "Rice"),
        ("Tofu", "yyp", (2, 0), (2, 0), "Tofu"),
        ("Tofu", "ddp", (2, 0), (2, 0), "Tofu"),
        ("Tofu", "xu", (1, 0), (1, 0), "Tofu"),
        ("Tofu", "A\x1b..", (1, 0), (1, 0), "Tofu"),
        ("Tofu", "Aa|b", (1, 0), (1, 1), "Tofua"),
        ("Tofu", "Aa\\|b", (1, 0), (1, 0), "Tofua\\|b"),
        ("Tofu", "vly$p", (1, 0), (1, 0), "TofuTo"),
        ("Name", "x", (0, 0), (0, 0), "ame"),
    ] {
        let mut win = sheet(find);
        win.type_keys(keys);
        assert_eq!(
            cells_of(&win)[row][col],
            says,
            "{find} {keys:?}\n{}",
            win.text()
        );
        let c = open_cell(&win).unwrap_or_else(|| panic!("{find} {keys:?}: no cell"));
        assert_eq!((c.0, c.1), at, "{find} {keys:?}");
        assert!(win.text().starts_with("Before\n\n|"), "{keys:?}");
        assert!(win.text().ends_with("|\n\nAfter"), "{keys:?}");
        let key = win.state().cell.as_ref().unwrap().key();
        assert_eq!(win.focused(), Some(key), "{keys:?}: it has the keyboard");
        // Its columns are straight in the file too.
        let lines = win.text().lines().filter(|l| l.starts_with('|'));
        let long: std::collections::BTreeSet<_> = lines.map(|l| l.chars().count()).collect();
        assert_eq!(long.len(), 1, "{keys:?}\n{}", win.text())
    }
}
#[test]
fn a_table_is_gone_into_and_out_of() {
    let mut win = editing(SHEET, 0);
    win.type_keys("jj");
    assert_eq!(open_cell(&win).unwrap().0, 0);
    win.type_keys("jjj");
    assert!(open_cell(&win).is_none());
    assert_eq!(win.state().edit.focus, SHEET.find("\n\nAfter").unwrap() + 1);
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.type_keys("k");
    assert_eq!(open_cell(&win).unwrap().0, 2);
    win.type_keys("gg");
    assert!(open_cell(&win).is_none());
    win.type_keys("G");
    assert_eq!(&win.text()[win.state().edit.focus..], "After");
    win.type_keys("/ofu\n");
    assert_eq!(open_cell(&win).unwrap().2, "Tofu");
    assert_eq!(win.state().cell.as_ref().unwrap().edit.focus, 1);
    // Without Vim, with the arrows alone.
    win.0.update(|s, _| {
        s.settings.vim = false;
        s.edit.set_caret(6)
    });
    win.step();
    win.send(Key::Down);
    win.send(Key::Down);
    assert_eq!(open_cell(&win).unwrap().0, 0);
    for _ in 0..3 {
        win.send(Key::Down)
    }
    assert!(open_cell(&win).is_none());
    win.send(Key::Up);
    assert_eq!(open_cell(&win).unwrap().0, 2);
    win.send(Key::Escape);
    assert!(open_cell(&win).is_none());
    win.type_keys("x");
    assert!(win.text().contains("|\nx\nAfter"), "{}", win.text());
    // The empty line under it goes, and the cursor into the table.
    win.send(Key::Backspace);
    win.send(Key::Backspace);
    assert!(open_cell(&win).is_some());
    assert!(win.text().contains("|\nAfter"));
}
#[test]
fn typing_goes_through_a_table_with_tab_and_return() {
    let mut win = sheet("Rice");
    win.type_keys("i");
    win.send(Key::End);
    win.type_keys(" cake");
    assert_eq!(cells_of(&win)[2][0], "Rice cake");
    win.send(Key::Tab);
    win.type_keys("not ");
    assert_eq!(cells_of(&win)[2][1], "not brown");
    win.send(Key::Tab);
    // On a box, space ticks it.
    win.type_keys(" ");
    assert_eq!(cells_of(&win)[2][2], "[x]");
    win.send(Key::Tab);
    assert_eq!(open_cell(&win), Some((3, 0, "".into())), "a new row");
    win.type_keys("Uji");
    win.send(Key::Enter);
    assert_eq!(open_cell(&win), Some((4, 0, "".into())));
    win.send(Key::Enter);
    // From an empty last row, out of the table.
    assert!(open_cell(&win).is_none());
    assert_eq!(cells_of(&win).len(), 4);
    win.type_keys("on");
    assert!(win.text().contains("|\non\nAfter"), "{}", win.text());
    // All that was typed in one visit is one step.
    let mut win = sheet("Tofu");
    win.type_keys("Aabc\x1bu");
    assert_eq!(win.text(), SHEET);
    win.ctrl(Key::Text("r".into()), false);
    assert_eq!(cells_of(&win)[1][0], "Tofuabc");
}
#[test]
fn a_table_begins_with_its_first_line() {
    let mut win = editing("", 0);
    win.type_keys("i| Day | Spent |");
    assert!(open_cell(&win).is_none());
    win.type_keys("\n");
    assert_eq!(open_cell(&win), Some((1, 0, "".into())), "{}", win.text());
    // Somebody who writes the second line anyway loses nothing by it.
    win.type_keys("|---|---|\n");
    assert_eq!(open_cell(&win), Some((1, 0, "".into())), "{}", win.text());
    win.type_keys("Monday|300\n\n");
    assert_eq!(
        win.text(),
        "| Day    | Spent |\n| ------ | ----- |\n| Monday | 300   |\n"
    );
    win.type_keys("done");
    assert!(win.text().ends_with("|\ndone"));
    // One from the menu, with its first name ready to be typed over.
    let mut win = editing("Words\n\nMore", 0);
    win.0.update(|s, _| s.act("table"));
    win.step();
    win.step();
    win.type_keys("Stall");
    assert_eq!(cells_of(&win)[0], ["Stall", "Notes", "Done"]);
    assert!(
        win.text().starts_with("Words\n\n| Stall |"),
        "{}",
        win.text()
    );
    assert!(win.text().ends_with("|\n\nMore"), "{}", win.text());
}
#[test]
fn boxes_in_a_table_are_ticked_by_a_press_a_key_and_while_reading() {
    let mut win = sheet("Before");
    let find = |win: &Window, name: &str| {
        let all = win.0.elements();
        let e = all.iter().filter(|e| e.label.as_deref() == Some(name));
        e.map(|e| [e.rect[0] + e.rect[2] * 0.5, e.rect[1] + e.rect[3] * 0.5])
            .next()
    };
    let press = |win: &mut Window, at: [f32; 2]| {
        win.0.pointer_down(at[0], at[1]);
        win.0.pointer_up(at[0], at[1]);
        win.step();
        win.step()
    };
    let at = find(&win, "Not done").expect("a box in an empty Done column");
    press(&mut win, at);
    assert_eq!(cells_of(&win)[1][2], "[x]");
    assert_eq!(win.state().edit.focus, 0, "the cursor stays");
    press(&mut win, at);
    assert_eq!(cells_of(&win)[1][2], "[ ]");
    win.0.update(|s, _| s.act("reading"));
    settle(&mut win);
    let at = find(&win, "Not done").unwrap();
    press(&mut win, at);
    assert_eq!(cells_of(&win)[1][2], "[x]");
    assert!(win.state().dirty.is_some(), "it is saved");
    // From anywhere in the row.
    let mut win = sheet("Rice");
    win.press(Key::Enter, "cmd");
    assert_eq!(cells_of(&win)[2][2], "[x]");
    assert_eq!(open_cell(&win).unwrap().2, "Rice");
    win.type_keys("llllllll");
    win.type_keys("$ll");
    // A column of its own for a table that has none.
    let text = "| A | B |\n| - | - |\n| 1 | 2 |\n";
    let mut win = editing(text, text.find('1').unwrap());
    win.step();
    win.0.update(|s, _| s.act("column-done"));
    win.step();
    win.step();
    assert_eq!(cells_of(&win)[0], ["A", "B", "Done"]);
    win.type_keys(" ");
    win.type_keys("x");
    win.type_keys("x");
    assert_eq!(cells_of(&win)[1][2], "[x]");
}
#[test]
fn rows_and_columns_move_and_go() {
    let run = |find: &str, what: &str| {
        let mut win = sheet(find);
        let what = what.to_owned();
        win.0.update(move |s, _| s.act(&what));
        win.step();
        win.step();
        win
    };
    let names = |win: &Window, c: usize| -> Vec<String> {
        cells_of(win).iter().map(|r| r[c].clone()).collect()
    };
    assert_eq!(names(&run("Tofu", "row-down"), 0), ["Name", "Rice", "Tofu"]);
    assert_eq!(names(&run("Rice", "row-up"), 0), ["Name", "Rice", "Tofu"]);
    assert_eq!(names(&run("Tofu", "row-delete"), 0), ["Name", "Rice"]);
    assert_eq!(
        names(&run("Name", "row-delete"), 0).len(),
        3,
        "the head stays"
    );
    assert_eq!(
        names(&run("Tofu", "column-right"), 0),
        ["Notes", "silken", "brown"]
    );
    assert_eq!(
        names(&run("silken", "column-left"), 1),
        ["Name", "Tofu", "Rice"]
    );
    assert_eq!(
        names(&run("Tofu", "column-delete"), 0),
        ["Notes", "silken", "brown"]
    );
    assert_eq!(names(&run("Tofu", "column-after"), 1), ["", "", ""]);
    let win = run("Tofu", "column-align");
    assert!(win.text().contains("| :--: |"), "{}", win.text());
    // The buttons around it.
    let mut win = sheet("Tofu");
    let table = SHEET.find('|').unwrap();
    // They are there while the pointer is.
    let (x, y) = win.0.find("cell-at-1-0").unwrap();
    win.0.pointer_move(x, y);
    settle(&mut win);
    win.click(&format!("more-rows-{table}"));
    assert_eq!(cells_of(&win).len(), 4);
    assert_eq!(open_cell(&win).unwrap().0, 3);
    win.click(&format!("more-columns-{table}"));
    assert_eq!(cells_of(&win)[0].len(), 4);
    win.click("row-delete");
    assert_eq!(
        cells_of(&win).len(),
        4,
        "the head was where the cursor went"
    );
    // Cells of a spreadsheet.
    let mut win = sheet("silken");
    win.0
        .update(|s, tx| assert!(s.paste_cells("a\tb\tc\nd\te|f\n", tx)));
    win.step();
    let all = cells_of(&win);
    assert_eq!(all[1], ["Tofu", "a", "b", "c"]);
    assert_eq!(all[2], ["Rice", "d", "e\\|f", ""]);
}
#[test]
fn a_press_puts_the_cursor_on_the_letter_under_it() {
    let text = "| A | Long |\n| - | - |\n| one | **bold** and [a link](https://example.com/that/is/long) after |\n\nEnd";
    let mut win = editing(text, text.len());
    win.step();
    let place = win.0.elements();
    let place = place
        .iter()
        .find(|e| e.key.as_deref() == Some("cell-at-1-1"))
        .unwrap()
        .rect;
    win.0.pointer_down(place[0] + 1., place[1] + 18.);
    win.0.pointer_up(place[0] + 1., place[1] + 18.);
    win.step();
    win.step();
    let c = open_cell(&win).unwrap();
    assert_eq!((c.0, c.1), (1, 1));
    assert_eq!(
        win.state().cell.as_ref().unwrap().edit.focus,
        2,
        "past its marks"
    );
    // Steps go over what is hidden, a letter at a time.
    win.type_keys("0");
    for want in "bold and a link after".chars().skip(1) {
        win.type_keys("l");
        let c = win.state().cell.as_ref().unwrap();
        assert_eq!(c.edit.text[c.edit.focus..].chars().next(), Some(want))
    }
}
#[test]
fn a_table_can_show_its_text() {
    let mut win = sheet("Tofu");
    assert!(win.0.find("in-cell-8-1-0").is_some());
    win.0.update(|s, _| s.act("tables"));
    win.step();
    win.step();
    assert!(open_cell(&win).is_none());
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.type_keys("x");
    assert!(win.text().contains("| ofu | silken |"), "{}", win.text());
    win.0.update(|s, _| s.act("tables"));
    win.step();
    win.step();
    assert!(open_cell(&win).is_some());
    // Rows picked with V are cut like any lines.
    win.type_keys("jVd");
    assert_eq!(cells_of(&win).len(), 2);
}
/// Whatever is typed, the keyboard has somewhere to go, the rest of the note stays, and undo brings all back.
#[test]
fn any_keys_in_a_table_leave_the_note_whole() {
    let keys: Vec<char> = "hjklwbe0$xXDrsoOiaAIpPuyydvV\x1b\x1b\x1b\n .|[]%5gGJ~cR\t:/n"
        .chars()
        .collect();
    let text = "# T\n\nStart [30%]\n\n| # | Näme | Watched | Done |\n|:-:|---|---|:-:|\n| 1 | [a](https://b.c) `x` | [3/8] | [x] |\n| 2 | **ü** \\| 日本 | [40%] | |\n| 3 | | | |\n\nEnd [2/5]\n";
    let mut seed = 7u64;
    for round in 0..20 {
        let from = text
            .find(["Näme", "[a]", "[3/8]", "日本", "End"][round % 5])
            .unwrap();
        let mut win = editing(text, from);
        // Every fourth one without Vim.
        if round % 4 == 3 {
            win.0.update(|s, _| s.settings.vim = false)
        }
        let mut typed = String::new();
        for _ in 0..40 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let k = keys[(seed >> 33) as usize % keys.len()];
            typed.push(k);
            win.send(match k {
                '\t' => Key::Tab,
                '\n' => Key::Enter,
                '\x1b' => Key::Escape,
                k => Key::Text(k.into()),
            });
            let s = win.state();
            assert!(s.edit.focus <= s.edit.text.len());
            if s.model.page != "editor" || !s.panel.is_empty() {
                break;
            }
            let has = win.focused();
            let want = match (&s.value, &s.cell) {
                (Some(_), _) => "bar-value".to_owned(),
                (_, Some(c)) => c.key(),
                _ => "editor".to_owned(),
            };
            assert_eq!(
                has.as_deref(),
                Some(&*want),
                "{round}: {typed:?}\n{}",
                s.edit.text
            )
        }
        win.0.update(|s, tx| {
            s.end_bar(false, tx);
            for _ in 0..200 {
                s.edit.undo()
            }
        });
        assert_eq!(win.text(), text, "{round}: {typed:?}")
    }
}
#[test]
fn bars_are_read_and_written() {
    use crate::bars::{ends, read};
    for (words, share) in [
        ("[0%]", 0.),
        ("[60%]", 0.6),
        ("[250%]", 1.),
        ("[3/12]", 0.25),
        ("[12/3]", 1.),
    ] {
        assert_eq!(read(words).unwrap().share(), share, "{words}")
    }
    for words in [
        "[60]", "[x]", "[%]", "[1/0]", "[-3%]", "[a/b]", "[1/2/3]", "60%",
    ] {
        assert!(read(words).is_none(), "{words}")
    }
    assert!(ends("Words [60%]  ").is_some());
    for line in ["[60%](link)", "[[1/2]]", "a[60%]", "[60%] after", "\\[60%]"] {
        assert!(ends(line).is_none(), "{line}")
    }
}
#[test]
fn bars_are_dragged_typed_and_stepped() {
    let text =
        "Reading [60%]\n\n[3/10]\n\n| Book | How far |\n| --- | --- |\n| One | [20%] |\n\nEnd";
    let at = |s: &str| text.find(s).unwrap();
    let drag = |win: &mut Window, i: usize, to: f32| {
        let all = win.0.elements();
        let key = format!("bar-{i}");
        let r = all
            .iter()
            .find(|e| e.key.as_deref() == Some(&*key))
            .unwrap();
        let (x, y) = (r.rect[0], r.rect[1] + r.rect[3] * 0.5);
        let wide = r.rect[2];
        win.0.pointer_down(x + 2., y);
        win.step();
        win.0.pointer_move(x + wide * 0.4, y);
        win.step();
        win.0.pointer_move(x + wide * to, y);
        win.step();
        win.0.pointer_up(x + wide * to, y);
        win.step();
        win.step()
    };
    let mut win = editing(text, text.len());
    win.step();
    drag(&mut win, at("[60%]"), 0.25);
    assert!(win.text().starts_with("Reading [25%]\n"), "{}", win.text());
    drag(&mut win, at("[3/10]"), 0.81);
    assert!(win.text().contains("\n[8/10]\n"));
    let i = win.text().find("[20%]").unwrap();
    drag(&mut win, i, 1.);
    assert_eq!(cells_of(&win)[1][1], "[100%]");
    assert!(win.text().ends_with("\n\nEnd"));
    assert_eq!(
        win.state().edit.focus,
        win.text().len() - 1,
        "the cursor stays"
    );
    // One drag is one step.
    win.type_keys("uuu");
    assert_eq!(win.text(), text);
    // A press on the number, and then a number.
    win.click(&format!("bar-number-{}", at("[60%]")));
    assert_eq!(win.focused().as_deref(), Some("bar-value"));
    win.type_keys("7x5\n");
    assert!(win.text().starts_with("Reading [75%]\n"), "{}", win.text());
    assert_eq!(win.focused().as_deref(), Some("editor"));
    win.click(&format!("bar-number-{}", at("[60%]")));
    win.type_keys("4/8");
    win.send(Key::Up);
    win.type_keys("\n");
    assert!(win.text().starts_with("Reading [5/8]\n"), "{}", win.text());
    // With the cursor on it: a step, a number, and away with it.
    let mut win = editing(text, at("[3/10]"));
    win.step();
    win.type_keys("++-");
    assert!(win.text().contains("\n[4/10]\n"));
    win.type_keys("\n9\n");
    assert!(win.text().contains("\n[9/10]\n"));
    win.type_keys("x");
    assert!(win.text().starts_with("Reading [60%]\n\n\n\n|"));
    // The same in a cell.
    let mut win = editing(text, at("[20%]"));
    win.step();
    win.type_keys("+\n42\n");
    assert_eq!(cells_of(&win)[1][1], "[42%]");
    assert_eq!(open_cell(&win).unwrap().2, "[42%]");
    // A new one, after the words of the line.
    let mut win = editing("Words\n\nMore", 0);
    win.0.update(|s, _| s.act("progress"));
    win.step();
    win.step();
    win.type_keys("30\n");
    assert_eq!(win.text(), "Words [30%]\n\nMore");
    // Backspace after one takes all of it.
    win.type_keys("A");
    win.send(Key::Backspace);
    assert_eq!(win.text(), "Words \n\nMore");
}

#[test]
fn presses_beside_a_table_stay_beside_it() {
    let text = "Before\n\n| A | B |\n| - | - |\n| 1 | 2 |";
    let mut win = editing(text, 0);
    win.step();
    let table = win.0.elements();
    let table = table.iter().find(|e| e.key.as_deref() == Some("table-8"));
    let [x, y, _, h] = table.unwrap().rect;
    let press = |win: &mut Window, y: f32| {
        win.0.pointer_down(x + 5., y);
        win.0.pointer_up(x + 5., y);
        settle(win)
    };
    press(&mut win, y - 10.);
    assert_eq!((win.state().edit.focus, open_cell(&win)), (7, None));
    assert_eq!(win.text(), text);
    press(&mut win, y + h + 40.);
    assert_eq!(win.text(), format!("{text}\n"));
    assert_eq!(win.state().edit.focus, win.text().len());
    assert_eq!(open_cell(&win), None);
    win.type_keys("iMore");
    assert!(win.text().ends_with("| 1 | 2 |\nMore"), "{}", win.text());
}

/// The cursor goes through a table, and nothing in it moves. Typing in a link shows its address, which may
/// take more lines, but never a wider column.
#[test]
fn a_table_stands_still_while_the_cursor_goes_through_it() {
    let text = "# T\n\n| # | Video | How far | Done |\n|:-:|---|---|:-:|\n| 1 | [Roadmap for the whole of the backend, from the first line to the last](https://example.com/a/long/address/to/it) | [20%] | [x] |\n| 2 | **Bold** and `code` | [3/8] | |\n| 3 | | | |\n\nUnder\n";
    for vim in [true, false] {
        let mut win = editing(text, 0);
        win.0.update(move |s, _| s.settings.vim = vim);
        settle(&mut win);
        let look = |win: &Window| -> Vec<(String, [i32; 4])> {
            let all = win.0.elements();
            let cell = |e: &rune::ElementInfo| {
                let key = e.key.as_ref().filter(|k| k.starts_with("cell-at-"))?;
                let [x, y, w, h] = e.rect.map(|v| (v * 2.).round() as i32);
                // What typing may change is left out.
                let at = if vim { [x, y, w, h] } else { [x, 0, w, 0] };
                Some((key.to_string(), at))
            };
            all.iter().filter(|e| !e.exiting).filter_map(cell).collect()
        };
        let was = look(&win);
        assert_eq!(was.len(), 16);
        for (row, col) in (0..4).flat_map(|r| (0..4).map(move |c| (r, c))) {
            win.0.update(move |s, tx| {
                let at = s.edit.text.find('|').unwrap();
                s.open_cell(at, row, col, crate::grid::Edge::Start, tx)
            });
            win.step();
            win.step();
            assert_eq!(look(&win), was, "vim {vim}, row {row}, column {col}")
        }
    }
}
