//! A note as a picture, for sending to somebody: its title and text on the theme's page, with the art at
//! its head and room all round. Any part can be left out, and it can have a theme of its own. What is shown before it is copied or saved is the picture itself.
use super::*;
use crate::panels::quieter;
use rune::SubtreeCaptureOptions;

/// How wide the picture is, and the air at its sides.
const WIDE: f32 = 640.;
const SIDE: f32 = 64.;
/// How tall the art at its head is.
const ART: f32 = 190.;
/// Dots for every point, so that letters stay sharp on any screen.
const DENSE: f32 = 2.;

/// Where the picture goes once it is made.
pub enum To {
    Clipboard,
    File(std::path::PathBuf),
}
/// The art at the head: the note's own banner, or the theme's painting. The page comes up over it, and
/// has covered it before the title. A mask would do the same, but not in every way a picture is made.
fn art(s: &State, w: f32, p: Palette) -> Option<El> {
    let t = s.dressed();
    if s.plain {
        return None;
    }
    let note = s.current.as_ref()?;
    let (px, frame) = match s.note_banner() {
        Some(name) => (s.own_banner(name)?, s.frame(&s.note_key(&note.id))),
        None => worlds::painting_for(s, t, (w, ART), p)?,
    };
    // Slow to begin and slow to end, so no line shows where it starts.
    let page = [0.12, 0.14, 0.22, 0.4, 0.63, 0.83, 0.95, 1.]
        .iter()
        .enumerate()
        .map(|(i, a)| (0.3 + 0.66 * i as f32 / 7., p.bg.alpha(*a)));
    let page: Vec<_> = std::iter::once((0., p.bg.alpha(0.12)))
        .chain(page)
        .chain([(1., p.bg)])
        .collect();
    Some(
        el().size(w, ART)
            .child(pictures::crop(&px, frame, w, ART))
            .child(
                el().absolute(0., 0.)
                    .size(w, ART + 1.)
                    .linear_gradient(std::f32::consts::PI, page),
            ),
    )
}
/// The picture.
fn card(s: &State, w: f32, p: Palette) -> Option<El> {
    let side = if w < 520. { 36. } else { SIDE };
    let note = s.current.as_ref()?;
    let art = art(s, w, p);
    let top = if art.is_some() { ART - 26. } else { SIDE };
    let day = note
        .made
        .unwrap_or_else(|| chrono::Local::now().date_naive())
        .format("%-d %B %Y")
        .to_string();
    let with = |part: &str| !s.cuts.contains(part);
    let foot = (with("sign") || with("date")).then(|| {
        row()
            .w_full()
            .items_center()
            .pt(44.)
            .children(with("sign").then(|| worlds::emblem(s.dressed(), 17., p.soft.alpha(0.8))))
            .child(space())
            .children(with("date").then(|| code(day, 12.5, p.soft)))
    });
    Some(
        el().key("share-card")
            .w(w)
            .fill(p.bg)
            .children(art.map(|a| a.absolute(0., 0.)))
            .child(
                col()
                    .w_full()
                    .px(side)
                    .pt(top)
                    .pb(if foot.is_some() { 40. } else { side })
                    .child(editor::sheet(s, p, w - side * 2.)?)
                    .children(foot),
            ),
    )
}
/// What can be left out: its name in the code, the key for it, and what it is called.
const PARTS: [(&str, &str, &str); 5] = [
    ("art", "b", "Art"),
    ("name", "n", "Name"),
    ("date", "d", "Date"),
    ("sign", "e", "Sign"),
    ("pictures", "p", "Pictures"),
];
/// A part of the picture, with a tick when it is there.
fn part(s: &State, (id, key, name): (&'static str, &str, &str), p: Palette) -> El {
    let on = s.has_part(id);
    let act = format!("share-part:{id}");
    row()
        .key(format!("part-{id}"))
        .role("checkbox")
        .label(name.to_owned())
        .help(airy(&format!(
            "{}  {}",
            if on { "Leave out" } else { "Put back" },
            key.to_uppercase()
        )))
        .h(26.)
        .px(9.)
        .gap(6.)
        .radius(6.)
        .items_center()
        .fill(p.ink.alpha(if on { 0.08 } else { 0. }))
        .hover_fill(p.ink.alpha(0.12))
        .press_scale(0.97)
        .motion(tok::motion::SNAPPY)
        .on_press(move |s: &mut State| s.act(&act))
        .child(icon(if on { &CHECK } else { &PLUS }, 11.).color(if on { p.accent } else { p.soft }))
        .child(label(name, 12.5, 460., if on { p.ink } else { p.soft }))
}
/// The theme of the picture, between the one before it and the one after.
fn dress(s: &State, p: Palette) -> El {
    let end = |sign: &'static Icon, what: &'static str, act: &'static str| {
        row()
            .key(act.replace(':', "-"))
            .role("button")
            .label(what)
            .size(26., 26.)
            .radius(6.)
            .center()
            .hover_fill(p.ink.alpha(0.1))
            .press_scale(0.94)
            .motion(tok::motion::SNAPPY)
            .on_press(move |s: &mut State| s.act(act))
            .child(icon(sign, 12.).color(p.body))
    };
    row()
        .h(26.)
        .radius(6.)
        .items_center()
        .fill(p.ink.alpha(0.08))
        .child(end(&LESS, "Theme before", "share-theme:-1"))
        .child(
            row()
                .key("share-theme")
                .w(126.)
                .center()
                .help(airy("Theme of this picture only  H  L"))
                .child(label(s.dressed().name.clone(), 12.5, 460., p.ink)),
        )
        .child(end(&MORE, "Next theme", "share-theme:1"))
}
/// The picture as it will be, and what can be done with it.
pub fn panel(s: &State, root: El, p: Palette, w: f32, h: f32) -> El {
    let wide = WIDE.min(w - 32.);
    let Some(card) = card(s, wide, s.palette_of(s.dressed())) else {
        return root;
    };
    let small =
        |name: &str, id: &'static str, key: &str| quieter(name, id, key, p).h(28.).px(10.).gap(7.);
    let bar = row()
        .key("share-bar")
        .w_full()
        .h(28.)
        .gap(4.)
        .items_center()
        .child(dress(s, p))
        .child(space())
        .child(small("Save…", "share-save", "s"))
        .child(solid("Copy", "share-copy", "↵", p).h(28.).px(10.).gap(7.));
    // Pictures are only offered to a note that has any.
    let any = pictures::embeds(&s.edit.text).next().is_some();
    let parts = PARTS.into_iter().filter(|x| any || x.0 != "pictures");
    let parts = row()
        .key("share-parts")
        .w_full()
        .h(26.)
        .gap(6.)
        .items_center()
        .children(parts.map(|x| part(s, x, p)));
    let sheet = col()
        .key("dialog-share")
        .w(wide)
        .max_h(h - 64.)
        .gap(12.)
        .modal_tx(true, |s: &mut State, _| s.act("close"))
        .child(lift(
            col()
                .key("share-page")
                .w_full()
                .min_h(0.)
                .shrink()
                .clip_rounded(10.)
                .border(1., p.ink.alpha(0.1))
                .scroll(ScrollSpec::default())
                .child(card),
            p,
        ))
        .child(lift(
            col()
                .key("share-controls")
                .w_full()
                .px(10.)
                .py(10.)
                .gap(10.)
                .radius(10.)
                .border(1., p.ink.alpha(0.1))
                .fill(p.pop)
                .child(parts)
                .child(bar),
            p,
        ));
    root.child(scrim(p, "close")).child(
        col()
            .absolute(0., 0.)
            .size(w, h)
            .items_center()
            .justify_center()
            .child(appear(sheet)),
    )
}
impl State {
    /// The theme the picture has.
    fn dressed(&self) -> &'static finder::Theme {
        self.dress
            .as_ref()
            .and_then(|id| finder::THEMES.iter().find(|t| t.id == *id))
            .unwrap_or_else(|| self.theme())
    }
    fn has_part(&self, id: &str) -> bool {
        match id {
            "art" => !self.plain,
            _ => !self.cuts.contains(id),
        }
    }
    /// Leave a part out, or put it back.
    pub fn share_part(&mut self, id: &str) {
        match PARTS.iter().find(|x| x.0 == id) {
            Some(("art", ..)) => self.plain = !self.plain,
            Some((id, ..)) if self.cuts.remove(id) => {}
            Some((id, ..)) => {
                self.cuts.insert(id);
            }
            None => {}
        }
    }
    /// Step to another theme. On the app's own it follows the app again.
    pub fn share_theme(&mut self, step: isize) {
        let all = &finder::THEMES;
        let at = self.dressed().id.as_str();
        let i = all.iter().position(|t| t.id == at).unwrap_or(0) as isize;
        let next = &all[(i + step).rem_euclid(all.len() as isize) as usize];
        self.dress = (next.id != self.theme().id).then(|| next.id.clone())
    }
    pub fn share(&mut self, what: &str, tx: &mut Tx) {
        if self.model.page != "editor" || self.current.is_none() {
            return self.notify("Open a note first", tx);
        }
        match what {
            "share-copy" => self.make_picture(To::Clipboard, DENSE, tx),
            "share-save" => self.ask_picture(tx),
            _ if self.panel == "share" => self.act("close"),
            _ => {
                self.load_images();
                self.panel = "share".into()
            }
        }
    }
    pub fn share_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        match (&e.key, workspace::text_key(e)) {
            (Key::Escape, _) | (_, Some("q")) => self.act("close"),
            (Key::Enter, _) | (_, Some("y" | "c")) => self.act("share-copy"),
            (Key::Left, _) | (_, Some("h")) => self.act("share-theme:-1"),
            (Key::Right, _) | (_, Some("l")) => self.act("share-theme:1"),
            (_, Some("s")) => self.act("share-save"),
            (Key::Down, _) | (_, Some("j")) => tx.scroll_page("share-page", 1),
            (Key::Up, _) | (_, Some("k")) => tx.scroll_page("share-page", -1),
            _ if e.is_command('c') => self.act("share-copy"),
            _ if e.is_command('s') => self.act(if e.mods.shift { "close" } else { "share-save" }),
            (_, Some(k)) if PARTS.iter().any(|x| x.1 == k) => {
                let id = PARTS.iter().find(|x| x.1 == k).unwrap().0;
                self.act(&format!("share-part:{id}"))
            }
            // Nothing typed here belongs to the note behind it.
            (_, Some(_)) => {}
            _ => return false,
        }
        true
    }
    /// Ask where to, then make the picture.
    fn ask_picture(&mut self, tx: &mut Tx) {
        let Some(n) = self.current.as_ref().filter(|_| !self.demo) else {
            return;
        };
        let options = rune::FileDialogOptions {
            file_name: Some(format!("{}.png", vault::clean(&n.title))),
            ..rune::FileDialogOptions::default().filter("PNG picture", &["png"])
        };
        tx.save_file(options, |s: &mut State, res, tx| match res {
            Ok(Some(to)) => s.make_picture(To::File(to), DENSE, tx),
            Ok(None) => {}
            Err(e) => s.error = e.to_string(),
        })
    }
    /// Take the picture off the screen's own drawing of it. A very long note is made less dense.
    pub fn make_picture(&mut self, to: To, dense: f32, tx: &mut Tx) {
        if self.panel != "share" || std::mem::replace(&mut self.making, true) {
            return;
        }
        if self.opening() {
            self.making = false;
            return self.notify("Its pictures are still opening. Try again in a moment", tx);
        }
        let how = SubtreeCaptureOptions::new().scale(dense);
        tx.capture_subtree_with("share-card", how, move |s: &mut State, made, tx| {
            s.making = false;
            match made {
                Ok(px) => s.hand_over(px, to, tx),
                Err(_) if dense > 1. => s.make_picture(to, 1., tx),
                Err(_) => s.notify("This note is too long for one picture", tx),
            }
        })
    }
    /// Whether a picture in the note isn't there yet.
    fn opening(&self) -> bool {
        self.has_part("pictures")
            && pictures::embeds(&self.edit.text)
                .any(|e| matches!(self.look_here(&e.file), Some(pictures::Look::Wait)))
    }
    fn hand_over(&mut self, px: Pixels, to: To, tx: &mut Tx) {
        let png = move || {
            let (w, h, data) = px.to_rgba()?;
            rune::encode_png_rgba8(w, h, &data).ok()
        };
        let sorry = || std::io::Error::other("The picture couldn’t be made");
        match to {
            To::Clipboard => self.aside(
                tx,
                move || rune::ClipboardImage::from_png(png()?),
                |s, image, tx| match image {
                    Some(image) => {
                        tx.copy_rich(rune::ClipboardContent::default().with_image(image));
                        s.handed("Picture of the note copied", tx)
                    }
                    None => s.notify("The picture couldn’t be made", tx),
                },
            ),
            To::File(to) => self.aside(
                tx,
                move || {
                    vault::keep_picture(&to, &png().ok_or_else(sorry)?, true)?;
                    Ok(to)
                },
                |s, done: std::io::Result<std::path::PathBuf>, tx| match done {
                    Ok(to) => {
                        let name = to.file_name().unwrap_or_default().to_string_lossy();
                        s.handed(&format!("Saved {name}"), tx)
                    }
                    Err(e) => s.error = e.to_string(),
                },
            ),
        }
    }
    fn handed(&mut self, words: &str, tx: &mut Tx) {
        if self.panel == "share" {
            self.act("close")
        }
        self.notify(words, tx)
    }
}
