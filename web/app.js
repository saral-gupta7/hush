// What each picture shows, and what is said under it.
const VIEWS = {
  home: ["Home", "Hush at home: a painting, a search field, folders and a list of notes."],
  compact: ["Home, compact", "The same home as a tight column of names, with the groups at the side."],
  pick: ["Visual mode, three picked", "Home in Visual mode, with ticked boxes beside three notes."],
  note: ["A note", "A note open in Hush, with its tabs, painting and status line."],
  crop: ["Cropping a picture", "A picture inside a note with a crop frame over it. What will go is dimmed."],
  find: ["Three letters of a name", "Home’s search field with kyo typed in it, and the notes whose names match."],
  inside: ["A word inside every note", "Searching for the word tea inside every note, with a preview."],
  half: ["A tab over the right half", "A tab held over the page, with the right half lit up where it would go."],
  quarter: ["And one over a quarter", "Two notes side by side, and a tab held over the lower right quarter."],
  folders: ["Folders at the side", "Home with the sidebar open, listing four folders."],
  page: ["Only the page", "A note with everything gone but the words. The paragraph being written is the clearest."],
};
const $ = (q) => document.querySelector(q);
const root = document.documentElement;
root.classList.add("js");
const frame = $(".window");
const said = $("#said");
const steps = [...document.querySelectorAll(".tour [data-view]")];
const shot = (t, v) => `app/${t.id}-${v}.webp`;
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
// The next picture is ready before it fades in over the last one, so nothing blinks.
let wanted;
async function draw() {
  const name = hushed ? "page" : view;
  const next = (wanted = Object.assign(new Image(1680, 1120), { src: shot(theme, name), alt: VIEWS[name][1] }));
  await next.decode().catch(() => {});
  if (wanted !== next) return;
  say(said, VIEWS[name][0]);
  frame.append(next);
  setTimeout(() => {
    while (next.previousElementSibling) next.previousElementSibling.remove();
  }, 340);
}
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
  for (const b of step.querySelectorAll("[data-show]")) load(shot(theme, b.dataset.show));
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
  label.onpointerenter = () => load(shot(t, view));
  label.append(radio, Object.assign(new Image(240, 135), { src: `art/${t.id}.webp`, alt: "", loading: "lazy" }));
  $("#tiles").append(label);
}
const after = () => THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
$("#next").onpointerenter = () => load(shot(after(), view));
$("#next").onclick = () => (wear(after()), load(shot(after(), view)));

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
