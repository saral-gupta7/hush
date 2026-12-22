// What each picture shows, and what is said under it.
const VIEWS = {
  home: ["Home", "Hush at home: a painting, a search field, folders and a list of notes."],
  page: ["Only the page", "A note with everything gone but the words."],
  hush: ["Only the page", "The bars go and only the note is left. The paragraph the cursor is in stays bright, and the others are dim."],
  write: ["Markdown, as it is typed", "A heading, a bold word and a list of tasks are typed, and the last task is ticked."],
  table: ["Tables", "The cursor leaves a table written in Markdown, and it is set in columns."],
  tidy: ["Putting a note in order", "A key is pressed. Lists, numbers, spacing and a table are put in order."],
  code: ["Copying a block of code", "A press on the button in the corner of a block of code copies it."],
  size: ["Sizing a picture, and choosing its side", "A picture is pulled by its corner, then dragged to the middle of the page."],
  crop: ["Cropping", "A frame is drawn in and moved over a picture, and the rest of it goes."],
  beside: ["Two in a row", "A picture is dropped beside another. The gap between them is dragged to change the split."],
  turn: ["Rotating and flipping", "A picture is turned four times and flipped twice."],
  mark: ["Marking up", "An arrow, a box and a blur are put on a picture, which is saved beside the original."],
  words: ["Words and a pen", "Two words are typed on a picture, and a ring is drawn by hand around an island."],
  large: ["Across the window", "A picture fills the window, and the arrow keys go to the next one."],
  compact: ["Home, compact and back", "Home draws in to a narrow column of names, then opens out again."],
  pick: ["Picking several", "Three notes are picked at home, and Hush asks before moving them to the Trash."],
  find: ["A few letters of a name", "The letters ferry are typed in the search field, and the note opens."],
  launch: ["Notes and commands", "A small list opens over the note. A few letters narrow it, and the chosen note opens."],
  here: ["Another note, same tab", "A small search opens over the note. The chosen note takes its place in the tab."],
  split: ["Three notes at once", "A second note opens beside the first, and a third below it."],
  vim: ["Normal mode", "A word is changed, a line is cut and brought back, all with Vim’s keys."],
  folders: ["Folders at the side", "The sidebar opens, and two folders are visited by their numbers."],
};
const $ = (q) => document.querySelector(q);
const root = document.documentElement;
root.classList.add("js");
const frame = $(".window");
const said = $("#said");
const steps = [...document.querySelectorAll(".tour [data-view]")];
// A new version is a new address, so an old copy isn’t shown.
const V = "?v=270";
const shot = (t, v) => `app/${t.id}-${v}.webp${V}`;
const load = (src) => Object.assign(new Image(), { src }).decode().catch(() => {});
let theme = THEMES[0];
let view = "home";
let step = steps[0];
let hushed = false;

const say = (el, words) => {
  if (el.textContent === words) return;
  el.textContent = words;
  el.classList.remove("swap");
  el.offsetWidth;
  el.classList.add("swap");
};
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const typed = $("#typed");
// A film of the real app. Without motion it waits to be played.
function reelOf(name) {
  const v = Object.assign(document.createElement("video"), { muted: true, loop: true, playsInline: true, preload: "auto", controls: calm.matches });
  v.poster = `clips/${name}.webp${V}`;
  v.src = `clips/${name}.mp4${V}`;
  v.setAttribute("aria-label", VIEWS[name][1]);
  return v;
}
// The next picture is ready before it fades in over the last one, so nothing blinks.
let wanted;
async function draw() {
  const name = hushed ? "page" : view;
  // Home is filmed in the first theme. The others have a picture of it.
  const clip = CLIPS[name] && (name !== "home" || theme === THEMES[0]);
  const next = (wanted = clip ? reelOf(name) : Object.assign(new Image(1800, 1125), { src: shot(theme, name), alt: VIEWS[name][1] }));
  await (clip ? load(next.poster) : next.decode().catch(() => {}));
  if (wanted !== next) return;
  say(said, VIEWS[name][0]);
  typed.textContent = "";
  $("#next").hidden = !!clip && name !== "home";
  frame.append(next);
  if (clip && !calm.matches && onScreen) next.play().catch(() => {});
  setTimeout(() => {
    while (next.previousElementSibling) next.previousElementSibling.remove();
  }, 340);
}
// The keys pressed in the film, under it as they are pressed.
let last = "";
function follow() {
  const v = frame.lastElementChild;
  if (v?.tagName !== "VIDEO") return;
  const name = v.src.split("/").pop().split(".")[0];
  const now = CLIPS[name].keys.filter(([t]) => v.currentTime >= t && v.currentTime < t + 0.9).slice(-4);
  const id = name + now.map(([t]) => t);
  if (id === last) return;
  last = id;
  typed.replaceChildren(...now.map(([, k]) => Object.assign(document.createElement("kbd"), { textContent: k })));
}
let onScreen = true;
let beat;
new IntersectionObserver(([e]) => {
  onScreen = e.isIntersecting;
  const v = frame.lastElementChild;
  if (v?.tagName === "VIDEO" && !calm.matches) onScreen ? v.play().catch(() => {}) : v.pause();
  clearInterval(beat);
  if (onScreen) beat = setInterval(follow, 50);
}).observe(frame);
function show(name) {
  for (const b of document.querySelectorAll("[data-show]")) b.classList.toggle("on", step.contains(b) && b.dataset.show === name);
  if (name === view) return;
  view = name;
  draw();
}
// The paragraph in the middle of the page is the one being read. A word in another one takes over.
function read(next) {
  if (next === step || hushed) return;
  step = next;
  for (const s of steps) s.classList.toggle("now", s === step);
  show(step.dataset.view);
  for (const b of step.querySelectorAll("[data-show]")) load(`clips/${b.dataset.show}.webp${V}`);
}
const narrow = matchMedia("(max-width: 820px)");
let eye;
const watch = () => {
  eye?.disconnect();
  eye = new IntersectionObserver((seen) => seen.forEach((e) => e.isIntersecting && read(e.target)), {
    rootMargin: narrow.matches ? "-62% 0px -37%" : "-50% 0px -49%",
  });
  steps.forEach((s) => eye.observe(s));
};
watch();
narrow.onchange = watch;
for (const b of document.querySelectorAll("[data-show]")) {
  const go = () => (read(b.closest("[data-view]")), show(b.dataset.show));
  b.onpointerenter = (e) => e.pointerType === "mouse" && go();
  b.onfocus = b.onclick = go;
}

const wear = (t) => {
  theme = t;
  say($("#next span"), t.name);
  document.querySelector(`#tiles [value="${t.id}"]`).checked = true;
  draw();
  load(shot(t, "page"));
};
for (const t of THEMES) {
  const label = Object.assign(document.createElement("label"), { title: t.name });
  const radio = Object.assign(document.createElement("input"), { type: "radio", name: "theme", value: t.id, checked: t === theme });
  radio.setAttribute("aria-label", t.name);
  radio.onchange = () => wear(t);
  label.onpointerenter = () => load(shot(t, "home"));
  label.append(radio, Object.assign(new Image(240, 135), { src: `art/${t.id}.webp`, alt: "", loading: "lazy" }));
  $("#tiles").append(label);
}
const after = () => THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
$("#next").onpointerenter = () => load(shot(after(), "home"));
$("#next").onclick = () => (wear(after()), load(shot(after(), "home")));

// The hush. The page takes the colour of the note, and all but the words goes.
const back = Object.assign(document.createElement("button"), { type: "button", id: "back", textContent: "Bring it back", hidden: true });
document.body.append(back);
async function hush(on) {
  if (on === hushed) return;
  hushed = on;
  await draw();
  if (on !== hushed) return;
  root.classList.toggle("hushed", on);
  root.style.backgroundColor = on ? theme.page : "";
  root.style.colorScheme = on ? (theme.light ? "light" : "dark") : "";
  $("#hush").setAttribute("aria-pressed", on);
  back.hidden = !on;
  (on ? back : $("#hush")).focus({ preventScroll: true });
}
$("#hush").onclick = () => hush(true);
back.onclick = () => hush(false);
// Scrolling on brings everything back.
let left = 0;
addEventListener("scroll", () => {
  if (!hushed) left = scrollY;
  else if (Math.abs(scrollY - left) > 80) hush(false);
}, { passive: true });

// Keys written on the page sink with the real ones.
const NAMES = { Meta: "⌘", Shift: "⇧" };
const sink = (e, on) => {
  const name = NAMES[e.key] ?? e.key.toUpperCase();
  for (const k of step.querySelectorAll("kbd")) if (k.textContent.toUpperCase().split(" ").includes(name)) k.classList.toggle("down", on);
};
addEventListener("keydown", (e) => {
  sink(e, true);
  if (e.key === "Escape") return hush(false);
  if (!(e.metaKey || e.ctrlKey) || e.key !== "." || e.repeat) return;
  e.preventDefault();
  hush(!hushed);
});
addEventListener("keyup", (e) => {
  // macOS never says a letter was let go while ⌘ is down.
  if (e.key === "Meta") document.querySelectorAll("kbd.down").forEach((k) => k.classList.remove("down"));
  sink(e, false);
});
addEventListener("blur", () => document.querySelectorAll("kbd.down").forEach((k) => k.classList.remove("down")));

for (const a of document.querySelectorAll("[download]")) {
  a.addEventListener("click", () => {
    const get = $(".get");
    get.classList.add("going");
    say(get.firstElementChild, "On its way");
    setTimeout(() => (get.classList.remove("going"), say(get.firstElementChild, "Download for Mac")), 3200);
  });
}

$("#copy").onclick = (e) => {
  const b = e.currentTarget;
  const done = (words) => (say(b, words), setTimeout(() => say(b, "Copy both"), 1800));
  navigator.clipboard.writeText($("pre code").textContent).then(() => done("Copied"), () => done("Couldn’t copy"));
};

// How many times it has been downloaded, as GitHub counts it. Says nothing until there is something to say.
fetch("https://api.github.com/repos/saral-gupta7/hush/releases?per_page=100")
  .then((r) => (r.ok ? r.json() : []))
  .then((all) => {
    const n = all.flatMap((r) => r.assets).reduce((sum, a) => sum + (a.name.endsWith(".dmg") ? a.download_count : 0), 0);
    if (!n) return;
    const line = document.querySelector("[data-count]");
    line.textContent = ` ${n.toLocaleString("en-US")} ${n === 1 ? "download" : "downloads"} so far.`;
    line.hidden = false;
  })
  .catch(() => {});

const film = $("#film");
const reel = film.querySelector("video");
$("#play").onclick = () => (film.showModal(), reel.play().catch(() => {}));
film.onclose = () => reel.pause();
film.onclick = (e) => e.target === film && film.close();

// A little of Normal mode.
const line = $(".line");
const keys = $(".keys");
let text = "We crossed the river just as the lanterns came on.";
let at = 11;
const undo = [];
const starts = () => [...text.matchAll(/\w+|[^\w\s]+/g)].map((m) => m.index);
const cut = (a, b) => (undo.push([text, at]), (text = text.slice(0, a) + text.slice(b)));
const NORMAL = {
  h: () => at--,
  l: () => at++,
  w: () => (at = starts().find((i) => i > at) ?? text.length - 1),
  b: () => (at = starts().findLast((i) => i < at) ?? 0),
  0: () => (at = 0),
  $: () => (at = text.length - 1),
  x: () => text && cut(at, at + 1),
  D: () => text && cut(at, text.length),
  u: () => undo.length && ([text, at] = undo.pop()),
};
const set = () => {
  at = Math.max(0, Math.min(at, text.length - 1));
  const mark = Object.assign(document.createElement("i"), { textContent: text[at] ?? "\u00a0" });
  line.replaceChildren(text.slice(0, at), mark, text.slice(at + 1));
};
const press = (k) => {
  NORMAL[k]();
  set();
  const b = keys.querySelector(`[data-key="${CSS.escape(k)}"]`);
  b?.classList.add("down");
  setTimeout(() => b?.classList.remove("down"), 110);
};
for (const [k, does] of [["b", "Back a word"], ["w", "On a word"], ["x", "Cut a letter"], ["u", "Undo"]]) {
  const b = Object.assign(document.createElement("button"), { type: "button", textContent: k, title: does });
  b.dataset.key = k;
  b.setAttribute("aria-label", `${k}: ${does}`);
  b.onclick = () => press(k);
  keys.append(b);
}
line.onkeydown = (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey || !Object.hasOwn(NORMAL, e.key)) return;
  e.preventDefault();
  press(e.key);
};
set();
draw();
