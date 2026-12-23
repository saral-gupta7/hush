//! New versions. Hush asks the site for the latest one now and then, says so once, and never again.
//! Nothing about the person or their notes is sent.
use super::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FEED: &str = "https://hush.srlgpta.xyz/latest.json";
const FILES: &str = "https://github.com/saral-gupta7/hush/releases/download";
/// Where a new version is offered to people whose system has no app to put in place of another.
const PAGE: &str = "https://hush.srlgpta.xyz/#install";
const HOUR: u64 = 3600;
/// Names beside the app while one version takes the place of another.
const NEXT: &str = ".Hush-next.app";
const LAST: &str = ".Hush-last.app";
pub const MINE: &str = env!("CARGO_PKG_VERSION");

/// A version as the site tells it.
#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    pub sha256: String,
}
#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Stage {
    #[default]
    Idle,
    Looking,
    Getting,
    /// The new version is in place, and starts the next time.
    Ready,
}
#[derive(Default)]
pub struct Update {
    pub next: Option<Release>,
    pub stage: Stage,
    /// The one card about it is on screen.
    pub card: bool,
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let all: Vec<u32> = v
        .split('.')
        .map(|n| {
            n.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| n.parse().ok())?
        })
        .collect::<Option<_>>()?;
    all.try_into().ok()
}
impl Release {
    /// What the site said, if it is well formed. Both parts end up in commands and addresses.
    pub fn read(data: &[u8]) -> Option<Self> {
        let r: Self = serde_json::from_slice(data).ok()?;
        let hash = r.sha256.len() == 64 && r.sha256.bytes().all(|b| b.is_ascii_hexdigit());
        (hash && parts(&r.version).is_some()).then_some(r)
    }
    pub fn newer(&self, than: &str) -> bool {
        parts(&self.version) > parts(than)
    }
}
fn run(tool: &str, args: &[&std::ffi::OsStr]) -> Result<Vec<u8>, String> {
    let name = Path::new(tool).file_name().unwrap_or_default();
    let name = name.to_string_lossy();
    let mut command = Command::new(tool);
    // Or a black window flashes by.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let out = command
        .args(args)
        .output()
        .map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let why = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "{name}: {}",
        why.lines().last().unwrap_or("failed")
    ))
}
macro_rules! run {
    ($tool:expr, $($arg:expr),*) => {
        run($tool, &[$(std::ffi::OsStr::new($arg)),*])
    };
}
/// Fetch over HTTPS only, to a file or to memory (`-`).
fn fetch(url: &str, to: &Path, seconds: &str, most: &str) -> Result<Vec<u8>, String> {
    // Windows and every Linux desktop come with one too, each in its own place.
    let curl = if cfg!(target_os = "macos") {
        "/usr/bin/curl"
    } else {
        "curl"
    };
    #[rustfmt::skip]
    let out = run!(
        curl, "--proto", "=https", "--proto-redir", "=https", "--fail", "--silent",
        "--show-error", "--location", "--user-agent", "Hush", "--connect-timeout", "15",
        "--max-time", seconds, "--max-filesize", most, "--output", to, url
    );
    out
}
fn latest() -> Result<Release, String> {
    let data = fetch(FEED, Path::new("-"), "30", "4096")?;
    Release::read(&data).ok_or_else(|| "The answer made no sense".into())
}
/// The app this is running from, when it is one that can be replaced.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))?;
    // Opened straight from the disk image, or moved aside by macOS.
    let lent = app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/");
    (!lent).then(|| app.into())
}
fn value(app: &Path, key: &str) -> Result<String, String> {
    let plist = app.join("Contents/Info.plist");
    let out = run!("/usr/bin/plutil", "-extract", key, "raw", "-o", "-", &plist)?;
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}
/// Put the app from a disk image in place of `app`. Until the last step nothing has changed, and if
/// that fails the old one goes back.
pub fn install(image: &Path, release: &Release, app: &Path) -> Result<(), String> {
    let sum = run!("/usr/bin/shasum", "-a", "256", image)?;
    if !String::from_utf8_lossy(&sum)
        .to_lowercase()
        .starts_with(&release.sha256.to_lowercase())
    {
        return Err("The download isn’t the file that was published".into());
    }
    let id = value(app, "CFBundleIdentifier")?;
    let room = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mount = room.path().join("image");
    std::fs::create_dir(&mount).map_err(|e| e.to_string())?;
    #[rustfmt::skip]
    run!(
        "/usr/bin/hdiutil", "attach", "-nobrowse", "-readonly", "-noautoopen", "-quiet",
        "-mountpoint", &mount, image
    )?;
    let next = app.with_file_name(NEXT);
    let copied = (|| {
        let new = mount.join("Hush.app");
        run!("/usr/bin/codesign", "--verify", "--deep", "--strict", &new)?;
        let is = (
            value(&new, "CFBundleIdentifier")?,
            value(&new, "CFBundleShortVersionString")?,
        );
        if is != (id, release.version.clone()) {
            return Err("The download is another app or version".into());
        }
        clear(&next)?;
        run!("/usr/bin/ditto", &new, &next)?;
        run!("/usr/bin/codesign", "--verify", "--deep", "--strict", &next)
    })();
    let _ = run!("/usr/bin/hdiutil", "detach", "-quiet", "-force", &mount);
    if let Err(e) = copied {
        let _ = clear(&next);
        return Err(e);
    }
    let last = app.with_file_name(LAST);
    clear(&last)?;
    std::fs::rename(app, &last).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&next, app) {
        let _ = std::fs::rename(&last, app);
        let _ = clear(&next);
        return Err(e.to_string());
    }
    Ok(())
}
fn clear(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}
pub fn get(release: &Release, app: &Path) -> Result<(), String> {
    let room = tempfile::tempdir().map_err(|e| e.to_string())?;
    let image = room.path().join("Hush.dmg");
    let url = format!("{FILES}/v{}/Hush.dmg", release.version);
    fetch(&url, &image, "1800", "500000000")?;
    install(&image, release, app)
}
fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
impl State {
    /// Look for a new version now and then, for as long as the app runs. Never in a trial or a test.
    pub fn watch_updates(&mut self) {
        let trial = std::env::var_os("HUSH_VAULT").is_some();
        let Some(handle) = self.handle.clone() else {
            return;
        };
        if cfg!(test) || self.demo || PREVIEW || trial {
            return;
        }
        std::thread::spawn(move || {
            // What the last update left behind. This version has started, so it isn't needed.
            if cfg!(target_os = "macos")
                && let Some(app) = bundle()
            {
                let _ = clear(&app.with_file_name(LAST));
            }
            std::thread::sleep(Duration::from_secs(20));
            loop {
                handle.update(|s, tx| {
                    // The clock may have been set back since.
                    let since = today().abs_diff(s.settings.looked);
                    if s.settings.updates && since > 20 * HOUR {
                        s.look_for_update(false, tx)
                    }
                });
                std::thread::sleep(Duration::from_secs(3 * HOUR))
            }
        });
    }
    /// Ask the site. Only someone who asked for it hears that there is nothing new.
    pub fn look_for_update(&mut self, asked: bool, tx: &mut Tx) {
        let Some(handle) = self.handle.clone().filter(|_| !self.demo) else {
            return;
        };
        if self.update.stage != Stage::Idle {
            return;
        }
        self.update.stage = Stage::Looking;
        if asked {
            self.notify("Looking for a new version…", tx)
        }
        std::thread::spawn(move || {
            let found = latest();
            handle.update(move |s, tx| s.heard(found, asked, tx))
        });
    }
    pub fn heard(&mut self, found: Result<Release, String>, asked: bool, tx: &mut Tx) {
        self.update.stage = Stage::Idle;
        match found {
            Ok(r) => {
                self.settings.looked = today();
                self.persist();
                let new = r.newer(MINE);
                self.update.next = new.then_some(r);
                if asked && new {
                    self.toast = None;
                    self.show_update()
                } else if asked {
                    self.notify(format!("Hush {MINE} is the latest"), tx)
                }
            }
            Err(_) if asked => self.notify("The site can’t be reached right now", tx),
            Err(_) => {}
        }
        self.tell_update();
    }
    fn show_update(&mut self) {
        self.update.card = true;
        if let Some(r) = &self.update.next {
            self.settings.asked = r.version.clone();
            self.persist()
        }
    }
    /// Show the card about a new version, once, when there is someone to see it.
    pub fn tell_update(&mut self) -> bool {
        let new = self
            .update
            .next
            .as_ref()
            .is_some_and(|r| r.version != self.settings.asked);
        let clear = self.panel.is_empty() && self.viewing.is_none() && self.error.is_empty();
        let show = new && clear && !self.setting_up() && self.easel.front.get();
        if show {
            self.show_update()
        }
        show
    }
    /// The next step: look, get it, or start it.
    pub fn update_now(&mut self, tx: &mut Tx) {
        match self.update.stage {
            Stage::Looking => {}
            Stage::Getting => self.notify("The new version is on its way", tx),
            Stage::Ready => self.restart(),
            Stage::Idle => {
                let Some(release) = self.update.next.clone() else {
                    return self.look_for_update(true, tx);
                };
                let Some(handle) = self.handle.clone().filter(|_| !self.demo) else {
                    return;
                };
                if !cfg!(target_os = "macos") {
                    self.update.card = false;
                    if tx.open_url(PAGE).is_err() {
                        self.error = "The new version is at hush.srlgpta.xyz.".into()
                    }
                    return;
                }
                let Some(app) = bundle() else {
                    self.update.card = false;
                    self.error = "Hush can’t replace itself where it is now. Move it to Applications, or get the new version from hush.srlgpta.xyz.".into();
                    return;
                };
                self.update.stage = Stage::Getting;
                std::thread::spawn(move || {
                    let done = get(&release, &app);
                    handle.update(move |s, _| s.got(done))
                });
            }
        }
    }
    pub fn got(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => {
                self.update.stage = Stage::Ready;
                self.update.card = true
            }
            Err(e) => {
                self.update.stage = Stage::Idle;
                self.update.card = false;
                self.error = format!("The update didn’t work, and nothing was changed. {e}")
            }
        }
    }
    /// Leave, and come back as the new version. If notes can't be saved, Hush stays open.
    fn restart(&mut self) {
        let (Some(handle), Some(app)) = (self.handle.clone(), bundle()) else {
            return;
        };
        if !self.flush() {
            return;
        }
        // Waits a minute at most for this one to be gone.
        let wait = "for i in $(/usr/bin/seq 300); do /bin/kill -0 \"$1\" 2>/dev/null || exec /usr/bin/open \"$2\"; /bin/sleep 0.2; done";
        let pid = std::process::id().to_string();
        let begun = Command::new("/bin/sh")
            .args(["-c", wait, "sh", &pid])
            .arg(app)
            .spawn();
        match begun {
            Ok(_) => handle.request_quit(),
            Err(e) => self.error = e.to_string(),
        }
    }
    /// What Settings says beside the row, and on it.
    pub fn update_words(&self) -> (String, &'static str) {
        let new = self.update.next.as_ref().map(|r| r.version.as_str());
        match (self.update.stage, new) {
            (Stage::Looking, _) => ("Looking…".into(), "Check for updates"),
            (Stage::Getting, _) => ("on its way…".into(), "Update Hush"),
            (Stage::Ready, Some(v)) => (format!("{v} is ready"), "Restart Hush"),
            (_, Some(v)) if !os::mac() => {
                (format!("{v} is out, you have {MINE}"), "Get the new Hush")
            }
            (_, Some(v)) => (format!("{v} is out, you have {MINE}"), "Update Hush"),
            _ => (format!("you have {MINE}"), "Check for updates"),
        }
    }
}
/// The one card about a new version, in the corner.
pub fn card(s: &State, p: Palette, w: f32, h: f32) -> Option<El> {
    let r = s.update.next.as_ref().filter(|_| s.update.card)?;
    let (title, detail, act) = match s.update.stage {
        Stage::Ready => (
            format!("Hush {} is ready", r.version),
            "It starts the next time you open Hush.",
            Some("Restart now"),
        ),
        Stage::Getting => (
            format!("Getting Hush {}…", r.version),
            "Keep writing. It takes a moment.",
            None,
        ),
        _ => (
            format!("Hush {} is out", r.version),
            "You won’t be asked about it again.",
            Some(if os::mac() { "Update" } else { "Download" }),
        ),
    };
    let button = |id: &'static str, what: &str, keys: &str, main: bool| {
        let mut b = row()
            .key(id)
            .role("button")
            .label(what.to_owned())
            .h(28.)
            .px(10.)
            .gap(7.)
            .radius(6.)
            .items_center()
            .hover_fill(p.hover)
            .press_scale(0.97)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(id));
        if main {
            b = b.fill(p.accent.alpha(0.16))
        }
        b.child(label(what, 12.5, 520., if main { p.ink } else { p.body }))
            .child(chord(keys, 11.5, p.soft))
    };
    let mut foot = row().w_full().gap(4.).justify_end();
    foot = foot.child(button(
        "update-later",
        if act.is_some() { "Later" } else { "Hide" },
        "esc",
        false,
    ));
    if let Some(act) = act {
        foot = foot.child(button("update", act, "⇧⌘U", true))
    }
    let (cw, ch) = (292f32.min(w - 24.), 104.);
    let card = col()
        .key("update-card")
        .absolute(w - cw - 14., h - ch - editor::LOW - 10.)
        .size(cw, ch)
        .radius(10.)
        .py(12.)
        .pr(12.)
        .pl(14.)
        .child(label(title, 13.5, 560., p.ink))
        .child(label(detail, 12.5, 420., p.soft).mt(4.))
        .child(space())
        .child(foot);
    Some(float(glass(card, p, 0.9), p))
}
