//! Splits: up to three columns, each up to three panes tall, six in all. One pane is live. It is the
//! open note; the others show theirs quietly until the keyboard moves to them.
use super::*;

pub const ACROSS: usize = 3;
pub const DOWN: usize = 3;
pub const MOST: usize = 6;
/// The narrowest and lowest a pane is allowed to start out.
const LEAST: (f32, f32) = (230., 150.);
/// How many times splitting says how to move about.
const HINTS: u8 = 3;

#[derive(Clone, PartialEq, Debug)]
pub struct Pane {
    /// Stays with the pane, so its page keeps its scroll position.
    pub uid: u32,
    pub note: String,
    pub caret: usize,
}
/// Columns of panes. Empty while the window shows one page.
#[derive(Default)]
pub struct Grid {
    pub cols: Vec<Vec<Pane>>,
    pub at: (usize, usize),
    next: u32,
    /// The pane that was left when a split ended, now the whole page.
    pub last: u32,
    /// The newest pane opened below another one, not beside it.
    pub below: bool,
    /// The live pane fills the window, and the others wait behind it.
    pub full: bool,
    /// The room the panes had when they were last drawn.
    pub room: std::cell::Cell<(f32, f32)>,
}
impl Grid {
    pub fn split(&self) -> bool {
        !self.cols.is_empty()
    }
    pub fn count(&self) -> usize {
        self.cols.iter().map(Vec::len).sum()
    }
    pub fn live(&self) -> Option<&Pane> {
        self.cols.get(self.at.0)?.get(self.at.1)
    }
    /// Every pane with where it goes in a page of this size.
    pub fn rects(&self, w: f32, h: f32) -> Vec<(&Pane, bool, [f32; 4])> {
        if self.full
            && let Some(live) = self.live()
        {
            return vec![(live, true, [0., 0., w, h])];
        }
        let wide = w / self.cols.len().max(1) as f32;
        let mut out = vec![];
        for (c, col) in self.cols.iter().enumerate() {
            let tall = h / col.len() as f32;
            for (r, pane) in col.iter().enumerate() {
                let at = [wide * c as f32, tall * r as f32, wide, tall];
                out.push((pane, (c, r) == self.at, at))
            }
        }
        out
    }
    /// The pane on that side of the live one.
    fn beside(&self, side: &str) -> Option<(usize, usize)> {
        let (c, r) = self.at;
        let across = |to: usize| {
            let (from, len) = (self.cols[c].len(), self.cols.get(to)?.len());
            // The one level with the middle of this one.
            Some((to, ((r * 2 + 1) * len / (from * 2)).min(len - 1)))
        };
        match side {
            "left" => across(c.checked_sub(1)?),
            "right" => across(c + 1),
            "up" => Some((c, r.checked_sub(1)?)),
            _ => (r + 1 < self.cols[c].len()).then_some((c, r + 1)),
        }
    }
    /// Is there one on that side?
    pub fn leads(&self, side: &str) -> bool {
        self.beside(side).is_some()
    }
    /// Drop panes that fail the test. One pane left is a page again.
    fn keep(&mut self, mut test: impl FnMut(&Pane) -> bool) {
        let live = self.live().map(|p| p.uid);
        for col in &mut self.cols {
            col.retain(&mut test)
        }
        self.cols.retain(|c| !c.is_empty());
        let spot = |uid| {
            self.cols
                .iter()
                .enumerate()
                .find_map(|(c, col)| Some((c, col.iter().position(|p| Some(p.uid) == uid)?)))
        };
        self.at = spot(live).unwrap_or_else(|| {
            let c = self.at.0.min(self.cols.len().saturating_sub(1));
            let r = self
                .cols
                .get(c)
                .map_or(0, |col| self.at.1.min(col.len() - 1));
            (c, r)
        });
        if self.count() < 2 {
            self.last = self.live().map_or(self.last, |p| p.uid);
            self.cols.clear();
            self.full = false;
            self.at = (0, 0)
        }
    }
}
/// Quick at first and soft at the end, over before anybody waits for it.
pub fn glide() -> rune::Curve {
    rune::Curve::tween(0.24, rune::Easing::cubic(0.23, 1., 0.32, 1.))
}
/// A pane's place. A new one slides in from the side it opens on while the others make room for it.
pub fn arrive(s: &State, uid: u32, w: f32, h: f32, page: El) -> El {
    let from = if s.panes.below { (0., 28.) } else { (28., 0.) };
    el().key(format!("pane-{uid}"))
        .size(w, h)
        .frame_motion(glide())
        .transition(Transition::offset(from.0, from.1).combined(Transition::opacity()))
        .child(page)
}
impl State {
    /// Divide the live pane, and let the new one ask which note it should hold.
    pub fn choose_split(&mut self, below: bool, tx: &mut Tx) -> std::io::Result<()> {
        if self.current.is_none() || self.model.page != "editor" || !self.flush() {
            return Ok(());
        }
        let g = &self.panes;
        let (across, down) = match g.split() {
            true => (g.cols.len(), g.cols[g.at.0].len()),
            false => (1, 1),
        };
        let (w, h) = g.room.get();
        let refuse = if below && down >= DOWN {
            "Three down is the most"
        } else if !below && across >= ACROSS {
            "Three across is the most"
        } else if g.count() >= MOST {
            "Six panes is the most"
        } else if w > 0.
            && (!below && w / (across as f32 + 1.) < LEAST.0
                || below && h / (down as f32 + 1.) < LEAST.1)
        {
            "The window is too small to split again"
        } else {
            ""
        };
        if !refuse.is_empty() {
            self.notify(refuse, tx);
            return Ok(());
        }
        self.dispatch("find", tx)?;
        self.split_pane(below, tx);
        // The note already on screen is the least likely choice.
        let id = self.current.as_ref().map(|n| n.id.as_str());
        if self.model.notes.len() > 1 && Some(self.model.notes[0].id.as_str()) == id {
            self.selected = Some(1)
        }
        Ok(())
    }
    /// A sample page with an empty pane.
    pub fn demo_choose(&mut self, below: bool) {
        self.previous = "editor".into();
        self.model.page = "finder".into();
        self.divide(below);
        self.refresh()
    }
    /// The new pane has its note.
    pub fn fill_split(&mut self, id: &str) {
        if self.splitting.take().is_some() {
            let (c, r) = self.panes.at;
            self.panes.cols[c][r].note = id.to_owned();
            self.reading = false
        }
    }
    /// The new pane was never given a note, so it goes, and the one it came from is live again.
    pub fn drop_split(&mut self) {
        if let Some(from) = self.splitting.take() {
            if self.panes.live().is_some_and(|p| p.note.is_empty()) {
                self.panes.at = from
            }
            self.panes.keep(|p| !p.note.is_empty())
        }
    }
    /// A new column beside the live pane, or a pane below it in its column. It is live, and empty
    /// until a note is chosen for it.
    fn split_pane(&mut self, below: bool, tx: &mut Tx) {
        self.divide(below);
        if self.settings.hints < HINTS {
            self.settings.hints += 1;
            self.persist();
            let due = tx.clock() + 4.;
            self.toast = Some((
                airy(if os::mac() {
                    "Move between panes   ⌃ H  J  K  L"
                } else {
                    "Move between panes   Ctrl  H  J  K  L"
                }),
                due,
            ));
            tx.wake_at(due)
        }
    }
    fn divide(&mut self, below: bool) {
        let Some(id) = self.current.as_ref().map(|n| n.id.clone()) else {
            return;
        };
        let g = &mut self.panes;
        g.below = below;
        g.full = false;
        let caret = self.edit.focus;
        if g.cols.is_empty() {
            let (uid, note) = (g.last, id);
            g.cols = vec![vec![Pane { uid, note, caret }]];
            g.at = (0, 0)
        }
        g.next = g.next.max(g.last) + 1;
        let new = Pane {
            uid: g.next,
            note: String::new(),
            caret: 0,
        };
        let (c, r) = g.at;
        g.cols[c][r].caret = caret;
        if below {
            g.cols[c].insert(r + 1, new);
            g.at = (c, r + 1)
        } else {
            g.cols.insert(c + 1, vec![new]);
            g.at = (c + 1, 0)
        }
        self.splitting = Some((c, r));
    }
    /// Move the keyboard to the pane on one side: left, right, up or down.
    pub fn pane_go(&mut self, side: &str, tx: &mut Tx) {
        if self.panes.split()
            && let Some(to) = self.panes.beside(side)
        {
            self.enter_pane(to, tx)
        }
    }
    /// Move the keyboard to a pane that was pressed.
    pub fn pane_to(&mut self, uid: u32, tx: &mut Tx) {
        let to = self
            .panes
            .cols
            .iter()
            .enumerate()
            .find_map(|(c, col)| Some((c, col.iter().position(|p| p.uid == uid)?)));
        if let Some(to) = to {
            self.enter_pane(to, tx)
        }
    }
    fn enter_pane(&mut self, to: (usize, usize), tx: &mut Tx) {
        if to == self.panes.at || !self.flush() {
            return;
        }
        let caret = self.edit.focus;
        let (c, r) = self.panes.at;
        self.panes.cols[c][r].caret = caret;
        self.panes.full = false;
        self.panes.at = to;
        self.show_pane(tx)
    }
    /// Put the live pane's note and cursor on screen.
    fn show_pane(&mut self, tx: &mut Tx) {
        let Some(pane) = self.panes.live().cloned() else {
            return self.goto("editor", tx);
        };
        if self.current.as_ref().is_none_or(|n| n.id != pane.note)
            && let Some(i) = (0..self.tabs.len()).find(|&i| self.tab_note(i).id == pane.note)
        {
            self.show_tab(i, tx)
        }
        self.vim.reset(self.settings.vim);
        let at = pane.caret.min(self.edit.text.len());
        self.edit.set_caret(self.edit.text.floor_char_boundary(at));
        self.goto("editor", tx)
    }
    /// Let the live pane have the whole window, or give the others their room back.
    pub fn fill_pane(&mut self, tx: &mut Tx) {
        if self.model.page != "editor" || self.splitting.is_some() {
            return;
        }
        if self.panes.split() {
            self.panel.clear();
            self.panes.full = !self.panes.full
        } else {
            self.notify("There is only one pane   ⌘D opens another", tx)
        }
    }
    /// Close the live pane. Its note stays open in its tab.
    pub fn close_pane(&mut self, tx: &mut Tx) {
        let Some(uid) = self.panes.live().map(|p| p.uid) else {
            return;
        };
        if !self.flush() {
            return;
        }
        // The one that takes its room takes the keyboard.
        let (c, r) = self.panes.at;
        let next = if self.panes.cols[c].len() > 1 {
            (c, if r > 0 { r - 1 } else { 1 })
        } else {
            let to = if c > 0 { c - 1 } else { 1 };
            (to, r.min(self.panes.cols[to].len() - 1))
        };
        let pane = self.panes.cols[next.0][next.1].clone();
        self.panes.full = false;
        self.panes.at = next;
        self.panes.keep(|p| p.uid != uid);
        if self.panes.split() {
            return self.show_pane(tx);
        }
        // Back to one page: the pane that was left.
        if let Some(i) = (0..self.tabs.len()).find(|&i| self.tab_note(i).id == pane.note) {
            self.show_tab(i, tx)
        }
        let at = pane.caret.min(self.edit.text.len());
        self.edit.set_caret(self.edit.text.floor_char_boundary(at));
        self.goto("editor", tx)
    }
    /// The live pane shows the open note, and panes whose notes were closed go.
    pub fn check_panes(&mut self) {
        if !self.panes.split() {
            return;
        }
        if let Some(n) = &self.current
            && self.splitting.is_none()
        {
            let (c, r) = self.panes.at;
            self.panes.cols[c][r].note = n.id.clone()
        }
        let open: Vec<String> = (0..self.tabs.len())
            .map(|i| self.tab_note(i).id.clone())
            .collect();
        self.panes
            .keep(|p| p.note.is_empty() || open.contains(&p.note))
    }
    /// A note's text as it stands, saved or not.
    pub(crate) fn pane_text(&self, id: &str) -> Option<(&Note, &str)> {
        let i = (0..self.tabs.len()).find(|&i| self.tab_note(i).id == id)?;
        let live = self.current.as_ref().filter(|n| n.id == id);
        Some(match live {
            Some(n) => (n, self.edit.text.as_str()),
            None => (&self.tabs[i].note, self.tabs[i].edit.text.as_str()),
        })
    }
}

/// A tab being dragged over the page.
pub struct Carry {
    pub tab: usize,
    /// The pointer, from the corner of the page under the bar.
    at: (f32, f32),
    aim: Option<Aim>,
}
/// Where in a pane a tab would land.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Left,
    Right,
    Above,
    Below,
    /// In place of what is there.
    Here,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Aim {
    uid: u32,
    edge: Edge,
}
/// The panes as they would be after a drop, and the one that holds the tab.
type Plan = (Vec<Vec<Pane>>, (usize, usize));
impl State {
    /// A tab is being dragged. Off the bar it looks for a place on the page, and lands there when it
    /// is let go.
    pub fn carry(&mut self, tab: usize, d: &rune::Drag, tx: &mut Tx) {
        const FAR: f32 = 8.;
        if self.model.page != "editor" || !self.panel.is_empty() || tab >= self.tabs.len() {
            self.carried = None;
            return;
        }
        if d.phase == rune::Phase::Up {
            let Some(c) = self.carried.take() else {
                return;
            };
            if let Some(aim) = c.aim.filter(|_| !d.cancelled) {
                tx.animated();
                self.land(c.tab, aim, tx)
            }
            return;
        }
        if self.carried.is_none() && d.dx.hypot(d.dy) < FAR {
            return;
        }
        let left = if self.framed(self.size.get().0) {
            sidebar::WIDE
        } else {
            0.
        };
        let bar = (44. / self.settings.zoom).max(34.);
        // A place can only be picked with all of them in sight.
        self.panes.full = false;
        let at = (d.window[0] - left, d.window[1] - bar);
        let aim = self.aim(tab, at);
        self.carried = Some(Carry { tab, at, aim });
        tx.instant()
    }
    /// The panes as they stand. One page counts as one pane.
    fn laid(&self) -> Vec<Vec<Pane>> {
        let mut cols = self.panes.cols.clone();
        let caret = self.edit.focus;
        if let Some(live) = cols
            .get_mut(self.panes.at.0)
            .and_then(|c| c.get_mut(self.panes.at.1))
        {
            live.caret = caret
        }
        if cols.is_empty()
            && let Some(n) = &self.current
        {
            let (uid, note) = (self.panes.last, n.id.clone());
            cols = vec![vec![Pane { uid, note, caret }]]
        }
        cols
    }
    /// What the page would look like with a tab let go at `aim`, or `None` if it can't or nothing
    /// would change.
    fn plan(&self, tab: usize, aim: Aim) -> Option<Plan> {
        const LEAVING: u32 = u32::MAX;
        let id = self.tab_note(tab).id.clone();
        let mut cols = self.laid();
        let was: Vec<Vec<String>> = cols
            .iter()
            .map(|c| c.iter().map(|p| p.note.clone()).collect())
            .collect();
        let spot = |uid: u32| {
            cols.iter()
                .enumerate()
                .find_map(|(c, col)| Some((c, col.iter().position(|p| p.uid == uid)?)))
        };
        let (c, r) = spot(aim.uid)?;
        let split = self.panes.split();
        // A note already in a pane moves. It isn't shown twice.
        let from = split
            .then(|| cols.iter().flatten().find(|p| p.note == id))
            .flatten()
            .map(|p| p.uid);
        let caret = if self.current.is_some() && tab == self.tab {
            self.edit.focus
        } else {
            self.tabs[tab].edit.focus
        };
        let top = cols.iter().flatten().map(|p| p.uid).max().unwrap_or(0);
        let uid = from.unwrap_or(top.max(self.panes.next).max(self.panes.last) + 1);
        if aim.edge == Edge::Here {
            if cols[c][r].note == id {
                return None;
            }
            // Two panes change places. A tab from the bar takes the pane over.
            if let Some((a, b)) = from.and_then(spot) {
                let other = cols[c][r].clone();
                cols[c][r] = std::mem::replace(&mut cols[a][b], other)
            } else {
                cols[c][r].note = id;
                cols[c][r].caret = caret
            }
            return Some((cols, (c, r)));
        }
        if let Some(old) = cols.iter_mut().flatten().find(|p| Some(p.uid) == from) {
            old.uid = LEAVING
        }
        // The page's own tab leaves the page to the tab beside it.
        if !split && cols[c][r].note == id && self.tabs.len() > 1 {
            let next = if tab > 0 { tab - 1 } else { 1 };
            cols[c][r].note = self.tab_note(next).id.clone();
            cols[c][r].caret = self.tabs[next].edit.focus
        }
        let new = Pane {
            uid,
            note: id,
            caret,
        };
        match aim.edge {
            Edge::Left => cols.insert(c, vec![new]),
            Edge::Right => cols.insert(c + 1, vec![new]),
            Edge::Above => cols[c].insert(r, new),
            _ => cols[c].insert(r + 1, new),
        }
        for col in &mut cols {
            col.retain(|p| p.uid != LEAVING)
        }
        cols.retain(|c| !c.is_empty());
        let (w, h) = self.panes.room.get();
        let across = cols.len();
        let down = cols.iter().map(Vec::len).max()?;
        let fits = across <= ACROSS
            && down <= DOWN
            && cols.iter().map(Vec::len).sum::<usize>() <= MOST
            && (across == 1 || w / across as f32 >= LEAST.0)
            && (down == 1 || h / down as f32 >= LEAST.1);
        let same = cols.len() == was.len()
            && cols
                .iter()
                .zip(&was)
                .all(|(a, b)| a.iter().map(|p| &p.note).eq(b.iter()));
        if !fits || same && split {
            return None;
        }
        let at = cols
            .iter()
            .enumerate()
            .find_map(|(c, col)| Some((c, col.iter().position(|p| p.uid == uid)?)))?;
        Some((cols, at))
    }
    /// The place under the pointer that a tab can take. A whole page is halved: by its sides, or by
    /// its top and bottom near the middle of those. A pane is halved again, into quarters. Its outer
    /// sides make a new column, and its middle takes it over.
    fn aim(&self, tab: usize, (x, y): (f32, f32)) -> Option<Aim> {
        use Edge::*;
        let (w, h) = self.panes.room.get();
        if x < 0. || y < 0. || x > w || y > h || self.splitting.is_some() {
            return None;
        }
        let cols = self.laid();
        let c = ((x / w * cols.len() as f32) as usize).min(cols.len().checked_sub(1)?);
        let r = ((y / h * cols[c].len() as f32) as usize).min(cols[c].len() - 1);
        let fx = (x / w * cols.len() as f32 - c as f32).clamp(0., 1.);
        let fy = (y / h * cols[c].len() as f32 - r as f32).clamp(0., 1.);
        let side = if fx < 0.5 { Left } else { Right };
        let level = if fy < 0.5 { Above } else { Below };
        let near = |v: f32, by: f32| (v - 0.5).abs() < by;
        let order = if !self.panes.split() {
            if near(fx, 0.2) && !near(fy, 0.28) {
                [level, side, Here]
            } else {
                [side, level, Here]
            }
        } else if !near(fx, 0.32) {
            [side, level, Here]
        } else if near(fx, 0.14) && near(fy, 0.14) {
            [Here, level, side]
        } else {
            [level, Here, side]
        };
        let uid = cols[c][r].uid;
        order
            .into_iter()
            .map(|edge| Aim { uid, edge })
            .find(|aim| self.plan(tab, *aim).is_some())
    }
    fn land(&mut self, tab: usize, aim: Aim, tx: &mut Tx) {
        if !self.flush() {
            return;
        }
        let Some((cols, at)) = self.plan(tab, aim) else {
            return;
        };
        if cols.iter().map(Vec::len).sum::<usize>() < 2 {
            return self.show_tab(tab, tx);
        }
        let g = &mut self.panes;
        g.next = cols
            .iter()
            .flatten()
            .map(|p| p.uid)
            .max()
            .unwrap_or(0)
            .max(g.next);
        g.below = matches!(aim.edge, Edge::Above | Edge::Below);
        g.cols = cols;
        g.at = at;
        self.show_pane(tx)
    }
}
/// The place a dragged tab would take, and the tab itself under the pointer.
pub fn carried(s: &State, p: Palette, w: f32, h: f32, bar: f32) -> Option<El> {
    const EDGE: f32 = 6.;
    let c = s.carried.as_ref()?;
    let mut out = el().key("carried").absolute(0., bar).size(w, h).inert();
    if let Some(aim) = c.aim
        && let Some((cols, (at, row))) = s.plan(c.tab, aim)
    {
        let wide = w / cols.len() as f32;
        let tall = h / cols[at].len() as f32;
        let place = el()
            .key(format!("aim-{at}-{row}-{}-{}", cols.len(), cols[at].len()))
            .absolute(wide * at as f32 + EDGE, tall * row as f32 + EDGE)
            .size(wide - EDGE * 2., tall - EDGE * 2.)
            .radius(9.)
            .fill(p.bg.mix(p.accent, 0.035).alpha(0.72))
            .border(1.5, p.accent.alpha(0.55));
        out = out.child(appear(place))
    }
    let n = s.tab_note(c.tab);
    Some(
        out.child(lift(
            row()
                .key("carried-tab")
                .absolute(c.at.0 + 10., c.at.1 + 12.)
                .h(28.)
                .max_w(220.)
                .px(10.)
                .gap(8.)
                .radius(7.)
                .items_center()
                .fill(p.pop)
                .border(1., p.ink.alpha(0.16))
                .child(icon(n.kind.icon(), 13.).color(p.accent))
                .child(label(&n.title, 13., 520., p.ink).min_w(0.)),
            p,
        )),
    )
}
impl State {
    /// A sample tab held over the page, that far across and down it.
    pub fn demo_carry(&mut self, tab: usize, (x, y): (f32, f32)) {
        // The scene is set before there is a window, so its size comes from the command line.
        let size = std::env::args()
            .skip_while(|a| a != "--size")
            .nth(1)
            .and_then(|a| {
                let (w, h) = a.split_once('x')?;
                Some((w.parse().ok()?, h.parse().ok()?))
            });
        let (w, h): (f32, f32) = size.unwrap_or((1180., 780.));
        let room = (w, h - 78.);
        self.panes.room.set(room);
        let at = (room.0 * x, room.1 * y);
        let aim = self.aim(tab, at);
        self.carried = Some(Carry { tab, at, aim })
    }
}
