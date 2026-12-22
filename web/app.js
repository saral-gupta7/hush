const VIEWS = {
  home: ["Home", "Hush at home: a painting, a search field, folders and a list of notes."],
  note: ["Write", "A note open in Hush, with its tabs, painting and status line."],
  find: ["Find", "Searching for the word tea inside every note, with a preview."],
  split: ["Split", "A note on the left and an empty pane on the right, asking which note to open."],
  page: ["", "The same note with everything gone but the words."],
};
const root = document.documentElement;
const frame = document.querySelector(".window");
const views = document.querySelector(".views");
const tiles = document.getElementById("tiles");
const key = document.getElementById("hush");
const shot = (t, v) => `app/${t.id}-${v}.webp`;
const load = (src) => Object.assign(new Image(), { src }).decode().catch(() => {});
let theme = THEMES[0];
let view = "note";
let hushed = false;

// The next picture is ready before it fades in over the last one, so nothing blinks.
let wanted;
async function draw() {
  const name = hushed ? "page" : view;
  const next = (wanted = Object.assign(new Image(1680, 1120), { src: shot(theme, name), alt: VIEWS[name][1] }));
  await next.decode().catch(() => {});
  if (wanted !== next) return;
  frame.append(next);
  setTimeout(() => {
    while (next.previousElementSibling) next.previousElementSibling.remove();
  }, 240);
}

for (const [name, [label]] of Object.entries(VIEWS)) {
  if (!label) continue;
  const b = Object.assign(document.createElement("button"), { type: "button", textContent: label });
  b.setAttribute("aria-pressed", name === view);
  b.onpointerenter = () => load(shot(theme, name));
  b.onclick = () => {
    view = name;
    for (const o of views.children) o.setAttribute("aria-pressed", o === b);
    draw();
  };
  views.append(b);
}
for (const t of THEMES) {
  const label = Object.assign(document.createElement("label"), { title: t.name });
  const radio = Object.assign(document.createElement("input"), { type: "radio", name: "theme", value: t.id, checked: t === theme });
  radio.setAttribute("aria-label", t.name);
  radio.onchange = () => ((theme = t), draw(), load(shot(t, "page")));
  label.onpointerenter = () => load(shot(t, view));
  label.append(radio, Object.assign(new Image(240, 135), { src: `art/${t.id}.webp`, alt: "" }));
  tiles.append(label);
}

// The hush. The page takes the colour of the note, and all but the words goes.
async function hush(on) {
  if (on === hushed) return;
  hushed = on;
  await draw();
  if (on !== hushed) return;
  root.classList.toggle("hushed", on);
  root.style.backgroundColor = on ? theme.page : "";
  root.style.colorScheme = on ? (theme.light ? "light" : "dark") : "";
  key.setAttribute("aria-pressed", on);
  key.firstElementChild.textContent = on ? "Bring it back" : "Hush";
}
key.onclick = () => hush(!hushed);
addEventListener("keydown", (e) => {
  if (e.key === "Escape") return hush(false);
  if (!(e.metaKey || e.ctrlKey) || e.key !== "." || e.repeat) return;
  e.preventDefault();
  if (!hushed) frame.scrollIntoView({ block: "center" });
  hush(!hushed);
});
// Scrolling away from it brings everything back.
new IntersectionObserver(([e]) => e.isIntersecting || hush(false)).observe(key);
load(shot(theme, "page"));

// How many times it has been downloaded, as GitHub counts it. Says nothing until there is something to say.
fetch("https://api.github.com/repos/saral-gupta7/hush/releases?per_page=100")
  .then((r) => (r.ok ? r.json() : []))
  .then((all) => {
    const n = all.flatMap((r) => r.assets).reduce((sum, a) => sum + (a.name.endsWith(".dmg") ? a.download_count : 0), 0);
    if (!n) return;
    const line = document.querySelector("[data-count]");
    line.textContent = `. ${n.toLocaleString("en-US")} ${n === 1 ? "download" : "downloads"} so far.`;
    line.hidden = false;
  })
  .catch(() => {});

const film = document.querySelector("video");
const roll = () => {
  film.parentElement.classList.add("playing");
  film.controls = true;
  film.play().catch(() => {});
};
document.getElementById("play").onclick = () => (roll(), film.focus());
film.onended = () => {
  film.controls = false;
  film.parentElement.classList.remove("playing");
  film.load();
};

// A little of Normal mode.
const line = document.querySelector(".line");
const keys = document.querySelector(".keys");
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
