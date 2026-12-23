//! What differs between macOS, Windows and Linux: the keys that are held, what they and a few other
//! things are called, and where an app keeps its files.
use super::*;
use std::{cell::Cell, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}
const HERE: Os = if cfg!(target_os = "macos") {
    Os::Mac
} else if cfg!(windows) {
    Os::Windows
} else {
    Os::Linux
};
thread_local! {
    // The tests were written on a Mac, and each starts there.
    static AS: Cell<Os> = const { Cell::new(if cfg!(test) { Os::Mac } else { HERE }) };
}
/// The system this runs on, or the one a test or a render plays.
pub fn os() -> Os {
    AS.get()
}
pub fn mac() -> bool {
    os() == Os::Mac
}
/// Look and act as on another system. Only tests and renders do this.
pub fn play(os: Os) {
    AS.set(os)
}
/// `HUSH_SCENE_OS` for renders.
pub fn play_env() {
    match std::env::var("HUSH_SCENE_OS").as_deref() {
        Ok("mac") => play(Os::Mac),
        Ok("windows") => play(Os::Windows),
        Ok("linux") => play(Os::Linux),
        _ => {}
    }
}
/// Where deleted things go.
pub fn bin() -> &'static str {
    if os() == Os::Windows {
        "Recycle Bin"
    } else {
        "Trash"
    }
}
/// Where an app's own files go, by its name in lower case on Linux.
pub fn data(app: &str) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let var = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    match HERE {
        Os::Mac => home.join("Library/Application Support").join(app),
        Os::Windows => var("APPDATA")
            .unwrap_or_else(|| home.join("AppData/Roaming"))
            .join(app),
        Os::Linux => var("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join(app.to_lowercase().replace(' ', "-")),
    }
}
/// Where a file people write themselves goes: with the rest of a Mac's dotfiles, and beside the app's own
/// elsewhere.
pub fn config(app: &str) -> PathBuf {
    if HERE != Os::Mac {
        return data(app);
    }
    std::env::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join(app.to_lowercase().replace(' ', "-"))
}
/// Whether a window can be see-through. Without a graphics card Linux draws in software, and on X11 Mesa
/// 22 and older leaves such a window blank.
pub fn see_through() -> bool {
    HERE != Os::Linux
        || std::fs::read_dir("/dev/dri").is_ok_and(|all| {
            all.flatten()
                .any(|f| f.file_name().to_string_lossy().starts_with("renderD"))
        })
}
/// Where Neovim looks for its config.
pub fn nvim() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    if HERE == Os::Windows {
        return std::env::var_os("LOCALAPPDATA")
            .map_or_else(|| home.join("AppData/Local"), PathBuf::from)
            .join("nvim");
    }
    home.join(".config/nvim")
}
/// The keys for quick capture until others are chosen.
pub fn capture() -> &'static str {
    if mac() {
        "cmd+shift+space"
    } else {
        "ctrl+shift+space"
    }
}
/// A modifier key by its Mac sign, as it is called here.
fn word(c: char) -> &'static str {
    match c {
        '⌃' | '⌘' => "Ctrl",
        '⌥' => "Alt",
        '⇧' => "Shift",
        '⊞' if os() == Os::Windows => "Win",
        '⊞' => "Super",
        '⌫' => "Backspace",
        _ => "",
    }
}
/// The names of the keys in a run of Mac signs, in the order they are said in.
pub fn held(run: &str) -> Vec<String> {
    if mac() {
        return run.chars().map(String::from).collect();
    }
    let mut out: Vec<String> = vec![];
    for sign in ["⌃⌘", "⊞", "⌥", "⇧", "⌫"] {
        if let Some(c) = run.chars().find(|c| sign.contains(*c)) {
            out.push(word(c).into())
        }
    }
    out
}
/// Is this one of the signs `held` puts into words?
pub fn sign(c: char) -> bool {
    matches!(c, '⌘' | '⇧' | '⌃' | '⌥' | '⊞') || !mac() && c == '⌫'
}
/// A line of text with the keys in it as this system writes them: `⇧⌘K` with air on a Mac,
/// `Ctrl+Shift+K` elsewhere.
pub fn airy(v: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while let Some(c) = rest.chars().next() {
        if !sign(c) {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let after = rest.trim_start_matches(sign);
        let keys = held(&rest[..rest.len() - after.len()]);
        if mac() {
            for k in keys {
                out += &k;
                out.push('\u{2009}')
            }
        } else {
            out += &keys.join("+");
            if after.starts_with(|c: char| !c.is_whitespace()) {
                out.push('+')
            }
        }
        rest = after
    }
    out
}
/// Off macOS one key, Ctrl, is both ⌘ and ⌃, and Rune says so by setting both. Here a key becomes the
/// one it stands for, so the rest of the app knows only ⌘ for its shortcuts and ⌃ for Vim's:
/// Vim keeps the few it needs while it is listening, and everything else is a shortcut.
pub fn settle(s: &State, e: &KeyEvent) -> KeyEvent {
    let mut e = e.clone();
    if mac() {
        return e;
    }
    let editor = s.model.page == "editor" && s.panel.is_empty();
    let m = e.mods;
    // Alt stands in where Ctrl is taken: the note's text size, panes, and shortcuts Vim covers.
    if m.alt && !m.cmd && !m.ctrl && !s.recording {
        match &e.key {
            Key::Text(t) if matches!(t.as_str(), "=" | "+" | "-" | "_" | "0") => {
                (e.mods.alt, e.mods.ctrl) = (false, true)
            }
            Key::Text(t) if editor && matches!(t.to_lowercase().as_str(), "d" | "o" | "b") => {
                e.key = Key::Command(t.to_lowercase().chars().next().unwrap_or(' '));
                (e.mods.alt, e.mods.cmd) = (false, true)
            }
            Key::Left | Key::Right | Key::Up | Key::Down if editor && s.panes.split() => {
                e.mods.cmd = true
            }
            _ => {}
        }
        return e;
    }
    if !(m.cmd && m.ctrl) || s.recording {
        return e;
    }
    // Ctrl alone, as on a Mac.
    let bare = |e: &mut KeyEvent| {
        if let Key::Command(c) = e.key {
            e.key = Key::Text(c.to_string())
        }
        e.mods.cmd = false
    };
    if e.key == Key::Tab {
        bare(&mut e);
        return e;
    }
    let letter = match &e.key {
        Key::Command(c) if !m.shift && !m.alt => *c,
        _ => ' ',
    };
    let vim = s.settings.vim;
    let typing = vim && s.vim.mode().typing() && !s.reading;
    let free = s.viewing.is_none() && s.cropping.is_none() && s.marking.is_none();
    let vims = if editor && free {
        let to = match letter {
            'h' => "left",
            'j' => "down",
            'k' => "up",
            'l' => "right",
            _ => "",
        };
        // Ctrl K also finds a note, so it moves up only when there is a pane up there.
        let pane =
            !to.is_empty() && !typing && s.panes.split() && (to != "up" || s.panes.leads(to));
        pane || vim
            && match s.vim.mode() {
                _ if s.reading => matches!(letter, 'd' | 'u' | 'f' | 'b'),
                m if m.typing() => letter == '[',
                vim::Mode::Normal => {
                    matches!(letter, 'a' | 'b' | 'd' | 'f' | 'o' | 'r' | 'u')
                        || letter == 'x' && s.edit.range().0 == s.edit.range().1
                }
                _ => matches!(letter, 'd' | 'u'),
            }
    } else {
        let list = s.model.page == "finder" || s.model.page == "all" && s.finding;
        // From home Ctrl K looks for a note. Once there is something to move through, it moves.
        (list || !s.panel.is_empty()) && matches!(letter, 'j' | 'k')
            || list && s.panel.is_empty() && vim && matches!(letter, 'd' | 'u')
    };
    if vims {
        bare(&mut e)
    } else {
        e.mods.ctrl = false
    }
    e
}
