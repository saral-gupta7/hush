//! Quick capture: a small sheet over whatever app is in front. It holds words and nothing else.
use super::*;
use rune::{App, AppHandle, DisplayTarget, OverlayPlacement, ScreenEdge, Shortcut, WindowOptions};
use std::path::{Path, PathBuf};

pub const SIZE: (f32, f32) = (680., 236.);
/// The line at the foot of the sheet.
const FOOT: f32 = 46.;

/// How the sheet looks and where it saves, sent over from the main window.
#[derive(Clone, PartialEq)]
pub struct Look {
    colors: [Color; 6],
    light: bool,
    place: String,
    font: String,
    blink: bool,
}
/// The sheet's own window. It keeps what was typed until it is saved.
pub struct Jot {
    text: TextEdit,
    look: Option<Look>,
    main: AppHandle<State>,
    me: AppHandle<Jot>,
}
impl Jot {
    /// Bring the sheet up, a little above the middle of the screen.
    pub fn show(&mut self, tx: &mut Tx) {
        self.me.place(
            DisplayTarget::Primary,
            OverlayPlacement::Edge {
                edge: ScreenEdge::Top,
                margin: 210.,
                align: rune::Align::Center,
                inset: 0.,
            },
        );
        if let Some(token) = tx.activation_token() {
            self.me.activate(token)
        } else {
            self.me.open()
        }
        tx.focus_when_shown("capture", false)
    }
    fn save(&mut self, tx: &mut Tx) {
        let text = self.text.text.clone();
        self.text = TextEdit::default();
        tx.close_window();
        if text.trim().is_empty() {
            return;
        }
        self.main.update(move |s, tx| {
            if let Err(e) = s.jot(&text) {
                // Nothing typed is lost: it waits in the main window.
                s.capture = TextEdit::new(&text);
                s.panel = "capture".into();
                s.error = e.to_string();
                if let Some(h) = &s.handle {
                    h.open()
                }
                tx.focus_when_shown("capture", false)
            }
        })
    }
}
fn dress(jot: &AppHandle<Jot>, look: Look) {
    jot.update(move |j, tx| {
        let (sans, mono) = finder::families(&look.font);
        tx.set_font_families(sans, mono);
        j.look = Some(look)
    })
}
/// The words, and one quiet line under them.
fn sheet(field: El, place: &str, save: El, p: Palette) -> El {
    col()
        .w_full()
        .h_full()
        .child(
            col()
                .key("capture-page")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .px(29.)
                .pt(27.)
                .pb(10.)
                .child(field),
        )
        .child(el().w_full().h(1.).fill(p.line))
        .child(
            row()
                .w_full()
                .h(FOOT)
                .pl(29.)
                .pr(20.)
                .gap(8.)
                .items_center()
                .child(label("Saves to", 13., 440., p.soft))
                .child(label(place, 13., 500., p.ink).min_w(0.))
                .child(space())
                .child(save),
        )
}
fn field(edit: &TextEdit, blink: bool, p: Palette) -> El {
    text_input(edit, font(18., 420.).lh(27.))
        .key("capture")
        .label("Quick capture")
        .autofocus()
        .w_full()
        .grow(1.)
        .color(p.ink)
        .placeholder("Write it down", p.soft.alpha(0.75))
        .caret(p.accent, p.accent.alpha(0.28))
        .caret_style(rune::CaretStyle::new().width(2.).radius(0.5))
        .caret_blink(blink)
        .return_inserts_newline(true)
}
fn save(p: Palette) -> El {
    row()
        .key("capture-save")
        .role("button")
        .label("Save")
        .h_full()
        .gap(9.)
        .items_center()
        .child(label("Save", 13., 460., p.soft))
        .child(chord("⌘↩", 12., p.soft))
}
fn view(j: &Jot, _: &mut Cx<Jot>) -> El {
    let Some(look) = &j.look else { return el() };
    let [bg, pop, ink, body, soft, accent] = look.colors;
    let p = Palette {
        veil: 1.,
        bg,
        pop,
        chrome: pop,
        ink,
        body,
        soft,
        accent,
        line: ink.alpha(0.09),
        hover: ink.alpha(0.055),
        match_color: accent,
        light: look.light,
        glass: false,
        framed: false,
        tints: Default::default(),
    };
    let field = field(&j.text, look.blink, p)
        .on_edit(|j: &mut Jot| &mut j.text)
        .on_input_key(|j: &mut Jot, e: &KeyEvent, tx: &mut Tx| {
            let held = e.mods.cmd || matches!(e.key, Key::Command(_));
            match e.key {
                Key::Escape => tx.close_window(),
                Key::Enter if held => j.save(tx),
                _ if e.is_command('w') => tx.close_window(),
                _ => return false,
            }
            true
        });
    let save = save(p).on_press(|j: &mut Jot, tx: &mut Tx| j.save(tx));
    el().w_full()
        .h_full()
        .radius(12.)
        .clip_rounded(12.)
        .fill(p.bg)
        .border(1., p.ink.alpha(if p.light { 0.12 } else { 0.14 }))
        .window_drag()
        .child(sheet(field, &look.place, save, p))
}
/// Make the sheet's window. The app does without one until the first capture. Call it on the main
/// thread; the handle works at once, and what it is asked waits for the window.
fn window(main: AppHandle<State>, look: Look) -> AppHandle<Jot> {
    let sheet = App::new(AppSpec {
        fonts: FACES,
        families: ("Geist", "Geist Mono"),
        ..AppSpec::<Jot>::new("Quick capture", SIZE, || unreachable!(), view)
    })
    .windowless();
    let me = sheet.handle();
    let handle = me.clone();
    let sheet = sheet
        .init(move || Jot {
            text: TextEdit::default(),
            look: Some(look),
            main,
            me,
        })
        // Looking away puts it down. The words are still there next time.
        .on_focus(|_, focused, tx| {
            if !focused {
                tx.close_window()
            }
        });
    rune::open_window(
        rune::WindowSpec::from_app("capture", sheet).options(WindowOptions::launcher_panel()),
    );
    handle
}

/// `cmd+shift+space` as people read it: `⇧⌘Space`.
pub fn glyphs(keys: &str) -> String {
    let mut out = String::new();
    let parts: Vec<&str> = keys.split('+').collect();
    for (names, glyph) in [
        (["ctrl", "control"], '⌃'),
        (["alt", "option"], '⌥'),
        (["shift", "shift"], '⇧'),
        (["cmd", "super"], if os::mac() { '⌘' } else { '⊞' }),
    ] {
        if parts.iter().any(|p| names.contains(p)) {
            out.push(glyph)
        }
    }
    let last = parts.last().copied().unwrap_or("");
    let mut letters = last.chars();
    let name = match last {
        "enter" => "↩".into(),
        "tab" => "⇥".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        _ => letters.next().map_or(String::new(), |c| {
            c.to_uppercase().collect::<String>() + letters.as_str()
        }),
    };
    out + &name
}
/// A pressed key as a shortcut. It works in every app, so it needs two modifier keys, or one with
/// Space: ⌘C alone would take copying away everywhere.
pub fn recorded(e: &KeyEvent) -> Option<String> {
    let mut out = String::new();
    // Off macOS `cmd` says Ctrl once more.
    let cmd = if os::mac() {
        e.mods.cmd || matches!(e.key, Key::Command(_))
    } else {
        e.mods.logo
    };
    if !(cmd || e.mods.ctrl || e.mods.alt) {
        return None;
    }
    for (on, name) in [
        (e.mods.ctrl, "ctrl+"),
        (e.mods.alt, "alt+"),
        (e.mods.shift, "shift+"),
        (cmd, "cmd+"),
    ] {
        if on {
            out += name
        }
    }
    out += &match &e.key {
        Key::Text(t) if t.chars().all(|c| c == ' ' || c == '\u{a0}') => "space".into(),
        Key::Command(' ') => "space".into(),
        Key::Command(c) => c.to_string(),
        Key::Text(t) => t.to_lowercase(),
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        _ => return None,
    };
    let held = [cmd, e.mods.ctrl, e.mods.alt, e.mods.shift];
    if held.iter().filter(|x| **x).count() < 2 && !out.ends_with("space") {
        return None;
    }
    out.parse::<Shortcut>().ok()?;
    Some(out)
}
impl State {
    fn jot_look(&self) -> Look {
        let p = self.palette();
        Look {
            colors: [p.bg, p.pop, p.ink, p.body, p.soft, p.accent],
            light: p.light,
            place: self.jot_place(),
            font: self.settings.font.clone(),
            blink: self.settings.blink,
        }
    }
    /// Bring up the sheet, making its window the first time. False when there is no app to float over.
    pub fn show_jot(&mut self) -> bool {
        let Some(main) = self.handle.clone() else {
            return false;
        };
        if self.jotter.is_none() {
            let look = self.jot_look();
            let jot = window(main, look.clone());
            dress(&jot, look.clone());
            self.look = Some(look);
            self.jotter = Some(jot)
        }
        if let Some(jot) = &self.jotter {
            jot.update(|j, tx| j.show(tx))
        }
        true
    }
    /// Where captures go, by name.
    pub fn jot_place(&self) -> String {
        if self.settings.jot.as_os_str().is_empty() {
            return "Inbox".into();
        }
        self.settings
            .jot
            .file_name()
            .map_or("Folder".into(), |n| n.to_string_lossy().into_owned())
    }
    /// The folders a capture can go to: the running Inbox, then each folder of the vault.
    pub fn jot_places(&self) -> Vec<PathBuf> {
        let mut out = vec![PathBuf::new()];
        out.extend(
            self.library
                .folders
                .iter()
                .filter(|f| !f.contains('/'))
                .map(|f| self.settings.root.join(f)),
        );
        if !out.contains(&self.settings.jot) {
            out.push(self.settings.jot.clone())
        }
        out
    }
    /// Save a captured thought: onto the end of Inbox.md, or as a note of its own in a folder.
    pub fn jot(&mut self, text: &str) -> std::io::Result<()> {
        let body = text.trim();
        if body.is_empty() || self.demo {
            return Ok(());
        }
        let root = self.settings.root.clone();
        let folder = self.settings.jot.clone();
        let note = if folder.as_os_str().is_empty() {
            if self.current.as_ref().is_some_and(|n| n.id == "Inbox.md") && !self.flush() {
                return Err(std::io::Error::other("The open Inbox couldn’t be saved"));
            }
            if root.join("Inbox.md").exists() {
                let old = vault::read(&root, &root.join("Inbox.md"))?;
                let after = format!("{}\n\n{}\n", old.content.trim_end(), body);
                vault::write(&root, "Inbox.md", &old.content, &after)?;
                vault::read(&root, &root.join("Inbox.md"))?
            } else {
                vault::create(&root, "", "Inbox", &format!("# Inbox\n\n{body}\n"))?
            }
        } else {
            if !folder.is_dir() {
                return Err(std::io::Error::other(format!(
                    "The folder for quick captures, “{}”, isn’t there. Choose another in Settings.",
                    self.jot_place()
                )));
            }
            let first = body.lines().map(vault::plain).find(|l| !l.is_empty());
            let name = vault::clean(first.as_deref().unwrap_or(""));
            let text = format!("{body}\n");
            match folder.strip_prefix(&root) {
                Ok(at) => vault::create(&root, &vault::rel(at), &name, &text)?,
                // Another place altogether. It isn't one of the notes on show.
                Err(_) => {
                    vault::create(&folder, "", &name, &text)?;
                    return Ok(());
                }
            }
        };
        self.last_write = Some(std::time::Instant::now());
        self.library.notes.retain(|x| x.id != note.id);
        self.library.notes.push(note.clone());
        if self.current.as_ref().is_some_and(|n| n.id == note.id) {
            let at = self.edit.focus;
            self.open(note);
            self.edit.set_caret(at.min(self.edit.text.len()))
        } else {
            self.check_tabs()
        }
        self.refresh();
        Ok(())
    }
    pub fn pick_jot(&mut self, tx: &mut Tx) {
        if self.demo {
            return;
        }
        tx.open_folder(
            rune::FileDialogOptions::default(),
            |s: &mut State, res, _| match res {
                Ok(Some(path)) => s.set_jot(&path),
                Ok(None) => {}
                Err(e) => s.error = e.to_string(),
            },
        )
    }
    pub fn set_jot(&mut self, path: &Path) {
        self.settings.jot = path.into();
        self.persist()
    }
    /// The key pressed while a shortcut is being set.
    pub fn record(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if !self.recording {
            return false;
        }
        if let Some(keys) = recorded(e) {
            self.settings.shortcut = keys;
            self.recording = false;
            self.persist()
        } else if e.key == Key::Escape {
            self.recording = false
        } else if matches!(e.key, Key::Text(_) | Key::Command(_)) {
            self.notify(
                match os::os() {
                    os::Os::Mac => "Hold two of  ⌃ ⌥ ⇧ ⌘  with it",
                    os::Os::Windows => "Hold two of Ctrl, Alt, Shift and Win with it",
                    os::Os::Linux => "Hold two of Ctrl, Alt, Shift and Super with it",
                },
                tx,
            )
        }
        true
    }
    /// Keep the capture window and its shortcut in step with the settings.
    pub fn sync_jot(&mut self) {
        let Some(main) = self.handle.clone().filter(|_| !self.demo) else {
            return;
        };
        if let Some(jot) = self.jotter.clone() {
            let look = self.jot_look();
            if self.look.as_ref() != Some(&look) {
                dress(&jot, look.clone());
                self.look = Some(look)
            }
        }
        // While a new one is being pressed, the old one stays out of the way.
        let want = if self.recording || self.model.page == "welcome" {
            ""
        } else {
            self.settings.shortcut.as_str()
        };
        if self.bound.0 == want {
            return;
        }
        if let Some(id) = self.bound.1.take() {
            let _ = main.unregister_shortcut(id);
        }
        self.bound.0 = want.to_owned();
        let Ok(keys) = want.parse::<Shortcut>() else {
            return;
        };
        let want = want.to_owned();
        let bind = move |main: &AppHandle<State>| {
            main.register_shortcut_named(keys, "quick-capture", "Quick capture", |s, tx| {
                s.quick_capture(tx)
            })
        };
        if cfg!(target_os = "linux") {
            // On Wayland the desktop asks the person first, and this waits for the answer.
            std::thread::spawn(move || {
                let done = bind(&main);
                main.update(move |s, _| s.bound_to(want, done))
            });
        } else {
            let done = bind(&main);
            self.bound_to(want, done)
        }
    }
    fn bound_to(&mut self, want: String, done: Result<rune::ShortcutId, rune::ShortcutError>) {
        if self.bound.0 != want {
            // Another one was set in the meantime.
            if let (Ok(id), Some(main)) = (done, &self.handle) {
                let _ = main.unregister_shortcut(id);
            }
            return;
        }
        self.uncaught = done.is_err();
        match done {
            Ok(id) => self.bound.1 = Some(id),
            // Not every Linux desktop has shortcuts for apps. Settings says so.
            Err(e) if cfg!(target_os = "linux") && e != rune::ShortcutError::Conflict => {}
            Err(_) => {
                self.error = format!(
                    "{} is taken by another app. Set a different shortcut for quick capture in Settings.",
                    airy(&glyphs(&want))
                )
            }
        }
    }
}
/// The same sheet inside the main window, for when there is no window of its own.
pub fn panel(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let width = SIZE.0.min(w - 32.);
    let field = field(&s.capture, s.settings.blink, p)
        .on_edit(|s: &mut State| &mut s.capture)
        .on_input_key(workspace::keys);
    let save = save(p).on_press(|s: &mut State| s.act("capture-save"));
    let card = lift(
        el().key("dialog-capture")
            .absolute((w - width) * 0.5, (h - SIZE.1) * 0.4)
            .size(width, SIZE.1)
            .radius(12.)
            .clip_rounded(12.)
            .fill(p.bg)
            .border(1., p.ink.alpha(0.13))
            .modal_tx(true, |s: &mut State, _| s.act("close"))
            .child(sheet(field, &s.jot_place(), save, p)),
        p,
    );
    root.child(still(p, "close")).child(card)
}
