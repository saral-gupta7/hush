// What each film shows.
const VIEWS = {
  home: "Hush at home: a painting, a search field, folders and a list of notes.",
  hush: "The bars go and only the note is left. The paragraph the cursor is in stays bright, and the others are dim.",
  write: "A heading, a bold word and a list of tasks are typed, and the last task is ticked.",
  table: "The cursor leaves a table written in Markdown, and it is set in columns.",
  tidy: "A key is pressed. Lists, numbers, spacing and a table are put in order.",
  code: "A press on the button in the corner of a block of code copies it.",
  place: "A small sheet asks where a new note goes. Two letters and tab choose the Travel folder, and the note is named and begun.",
  size: "A picture is pulled by its corner, then dragged to the middle of the page.",
  crop: "A frame is drawn in and moved over a picture, and the rest of it goes.",
  beside: "A picture is dropped beside another. The gap between them is dragged to change the split.",
  turn: "A picture is turned four times and flipped twice.",
  mark: "An arrow, a box and a blur are put on a picture, which is saved beside the original.",
  words: "Two words are typed on a picture, and a ring is drawn by hand around an island.",
  large: "A picture fills the window, and the arrow keys go to the next one.",
  compact: "Home draws in to a narrow column of names, then opens out again.",
  pick: "Three notes are picked at home, and Hush asks before moving them to the Trash.",
  find: "The letters ferry are typed in the search field, and the note opens.",
  launch: "A small list opens over the note. A few letters narrow it, and the chosen note opens.",
  here: "A small search opens over the note. The chosen note takes its place in the tab.",
  split: "A second note opens beside the first, and a third below it.",
  keymap: "In Settings a new keymap is made: a key is pressed, a note is found by a few letters, and from then on the key opens it.",
  folders: "The sidebar opens, and two folders are visited by their numbers.",
};
const $ = (q, from = document) => from.querySelector(q);
const $$ = (q, from = document) => [...from.querySelectorAll(q)];
const make = (tag, props = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...inside);
  return e;
};
const root = document.documentElement;
root.classList.add("js");
// A new version is a new address, so an old copy isn’t shown.
const V = "?v=290";
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const narrow = matchMedia("(max-width: 820px)");
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const say = (el, words) => {
  if (el.textContent === words) return;
  el.textContent = words;
  el.classList.remove("swap");
  el.offsetWidth;
  el.classList.add("swap");
};

// The reader’s own system: its name, its file and its keys.
const agent = navigator.userAgent;
const phone = /Android|iPhone|iPad/.test(agent) || (/Mac/.test(agent) && navigator.maxTouchPoints > 1);
const system = phone ? "" : /Windows/.test(agent) ? "windows" : /Mac/.test(agent) ? "mac" : /Linux|X11/.test(agent) ? "linux" : "";
const FILES = { mac: ["Mac", "/Hush.dmg"], windows: ["Windows", "/Hush-Setup.exe"], linux: ["Linux", "/Hush-x86_64.AppImage"] };
const PC = { "⌘ D": "Alt D", "⇧ ⌘ D": "Alt Shift D", "⌘ O": "Alt O" };
const keyed = (k) =>
  system === "mac" || !system ? k : (PC[k] ?? k.replace("⇧ ⌘", "Ctrl Shift").replace("⌘", "Ctrl").replace("⇧", "Shift"));
for (const k of $$("kbd")) k.textContent = keyed(k.textContent);

// Films of the real app. Each fetches itself when it comes near, and runs only while it can be seen.
const windows = $$("[data-film]");
const seen = new Set();
function put(win, name) {
  const v = make("video", { muted: true, loop: true, playsInline: true, preload: "auto", controls: calm.matches });
  v.width = 1800;
  v.height = 1125;
  v.poster = `clips/${name}.webp${V}`;
  v.src = `clips/${name}.mp4${V}`;
  v.setAttribute("aria-label", VIEWS[name]);
  win.dataset.film = name;
  const old = $$("img, video", win);
  win.insertBefore(v, win.typed);
  if (seen.has(win) && !calm.matches) v.play().catch(() => {});
  setTimeout(() => old.forEach((o) => o.remove()), 340);
}
const load = (name) => (new Image().src = `clips/${name}.webp${V}`);
const near = new IntersectionObserver((all) => all.forEach((e) => e.isIntersecting && (near.unobserve(e.target), put(e.target, e.target.dataset.film))), { rootMargin: "60% 60%" });
const watch = new IntersectionObserver((all) => all.forEach((e) => {
  const v = $("video", e.target);
  seen[e.isIntersecting ? "add" : "delete"](e.target);
  if (v && !calm.matches) e.isIntersecting ? v.play().catch(() => {}) : v.pause();
}), { threshold: 0.35 });
for (const win of windows) {
  win.typed = make("div", { className: "typed", ariaHidden: "true" });
  win.append(win.typed);
  near.observe(win);
  watch.observe(win);
}
// The keys pressed in a film, over it as they are pressed.
setInterval(() => {
  for (const win of seen) {
    const v = $("video:last-of-type", win);
    const film = CLIPS[win.dataset.film];
    if (!v || !film) continue;
    const now = film.keys.filter(([t]) => v.currentTime >= t && v.currentTime < t + 0.9).slice(-4);
    const id = win.dataset.film + now.map(([t]) => t);
    if (id === win.last) continue;
    win.last = id;
    win.typed.replaceChildren(...now.map(([, k]) => make("kbd", { textContent: keyed(k) })));
  }
}, 50);
for (const b of $$("[data-show]")) {
  const panel = b.closest(".panel");
  const win = $(".window", panel);
  const mark = () => $$("[data-show]", panel).forEach((x) => x.classList.toggle("on", x.dataset.show === win.dataset.film));
  const go = () => {
    if (win.dataset.film !== b.dataset.show) (near.unobserve(win), put(win, b.dataset.show));
    mark();
  };
  b.onpointerenter = (e) => e.pointerType === "mouse" && go();
  b.onfocus = b.onclick = go;
  mark();
}
near.observe($(".first .window"));

// The room is loud at the top of the page, and goes quiet as you come to the app.
const hum = $("#hum");
const pen = hum.getContext("2d");
let mouse = -9999;
let stir = 0;
let wide = 0;
const fit = () => {
  const k = Math.min(2, devicePixelRatio);
  wide = hum.clientWidth;
  hum.width = wide * k;
  hum.height = hum.clientHeight * k;
  pen.setTransform(k, 0, 0, k, 0, 0);
};
hum.parentElement.addEventListener("pointermove", (e) => {
  mouse = e.clientX;
  const r = hum.getBoundingClientRect();
  if (Math.abs(e.clientY - r.top - r.height / 2) < r.height) stir = Math.min(1, stir + Math.hypot(e.movementX, e.movementY) / 160);
}, { passive: true });
function sound(t) {
  const h = hum.clientHeight;
  const gap = 9;
  const n = Math.floor(wide / gap);
  const loud = clamp(1 - scrollY / Math.max(300, hum.offsetTop - innerHeight * 0.12), 0, 1);
  pen.clearRect(0, 0, wide, h);
  for (let i = 0; i <= n; i++) {
    const x = (wide - n * gap) / 2 + i * gap;
    const from = (x - wide / 2) / (wide / 2);
    const swell = Math.exp(-from * from * 3.4);
    const voice = Math.abs(Math.sin(i * 0.31 + t * 1.3) * Math.sin(i * 0.113 - t * 0.7) + 0.5 * Math.sin(i * 0.77 + t * 2.1));
    const touch = stir * Math.exp(-(((x - mouse) / 90) ** 2)) * (0.5 + 0.5 * Math.sin(i * 1.7 + t * 9));
    const tall = 3 + (h - 12) * clamp(loud * swell * (0.12 + 0.6 * voice) + touch * 0.6, 0, 1);
    // One bar is Hush’s own, as in its emblem.
    const own = i === Math.round(n / 2);
    pen.globalAlpha = own ? 1 : 0.1 + 0.5 * swell * (0.35 + 0.65 * loud);
    pen.fillStyle = own ? "#7e98e8" : "#a6a6ab";
    pen.beginPath();
    pen.roundRect(x - 1.5, (h - tall) / 2, 3, tall, 1.5);
    pen.fill();
  }
  stir *= 0.95;
}

// Words that light up as you come to them.
const words = $(".say");
words.replaceChildren(...words.textContent.trim().split(/\s+/).flatMap((w) => [make("span", { textContent: w }), " "]));
const spans = $$("span", words);

// Going down goes sideways.
const walk = $(".walk");
const track = $(".track");
const panels = $$(".panel", track);
const where = $(".where");
const pinned = () => !narrow.matches && !calm.matches;
let far = 0;
let at = 0;
const lay = () => {
  fit();
  far = track.scrollWidth - innerWidth;
  walk.style.height = pinned() ? `${far + innerHeight}px` : "";
  if (!pinned()) track.style.transform = "";
};
const middle = (p) => p.offsetLeft + p.offsetWidth / 2 - innerWidth / 2;
const goTo = (p) =>
  pinned() ? scrollTo({ top: walk.offsetTop + clamp(middle(p), 0, far) }) : track.scrollTo({ left: p.offsetLeft - 22, behavior: calm.matches ? "auto" : "smooth" });
for (const p of panels) {
  const b = make("button", { type: "button" }, make("i"));
  b.setAttribute("aria-label", $("h2, h3", p).textContent);
  b.title = $("h2, h3", p).textContent;
  b.onclick = () => goTo(p);
  where.append(b);
}
// A panel reached with the tab key is brought into view.
track.addEventListener("focusin", (e) => {
  const p = e.target.closest(".panel");
  if (p && pinned() && e.target.matches(":focus-visible")) ($(".stage").scrollLeft = 0, goTo(p));
});

// Themes going by. A hurry pushes them along, and a hand on one holds them.
const belt = $(".belt");
const which = $(".which");
const names = THEMES.map((t) => {
  const b = make("button", { type: "button" }, make("img", { src: `app/${t.id}-home.webp${V}`, width: 1800, height: 1125, alt: "", loading: "lazy" }));
  b.setAttribute("aria-label", t.name);
  b.onpointerenter = b.onfocus = b.onclick = () => say(which, t.name);
  return b;
});
belt.append(...names);
if (!calm.matches && !narrow.matches) {
  belt.append(...names.map((b, i) => {
    const twin = b.cloneNode(true);
    twin.tabIndex = -1;
    twin.ariaHidden = "true";
    twin.onpointerenter = () => say(which, THEMES[i].name);
    return twin;
  }));
} else $(".strip").style.overflowX = "auto";
let drift = 0;
let hold = false;
belt.onpointerenter = () => (hold = true);
belt.onpointerleave = () => (hold = false);
belt.addEventListener("focusin", (e) => {
  if (!e.target.matches(":focus-visible")) return;
  hold = true;
  drift = clamp(e.target.offsetLeft - 80, 0, belt.scrollWidth / 2);
  $(".strip").scrollLeft = 0;
});
belt.addEventListener("focusout", () => (hold = false));

const first = $(".first");
let was = scrollY;
let pace = 0;
let clock = 0;
function tick(ms) {
  const dt = Math.min(0.05, (ms - clock) / 1000 || 0.016);
  clock = ms;
  const y = scrollY;
  const speed = (y - was) / dt;
  was = y;
  const box = hum.getBoundingClientRect();
  if (box.bottom > 0 && box.top < innerHeight) sound(ms / 1000);
  // The window comes forward to meet you.
  const f = first.getBoundingClientRect();
  if (f.top < innerHeight * 1.2 && f.bottom > -200) first.style.scale = 0.9 + 0.1 * clamp((innerHeight - f.top) / (innerHeight * 0.75), 0, 1);
  const w = words.getBoundingClientRect();
  if (w.top < innerHeight && w.bottom > 0) {
    const lit = clamp((innerHeight * 0.82 - w.top) / (innerHeight * 0.36 + w.height), 0, 1) * spans.length;
    spans.forEach((s, i) => s.classList.toggle("lit", i < lit));
  }
  const s = walk.getBoundingClientRect();
  if (s.top < innerHeight && s.bottom > 0) {
    if (pinned()) {
      const to = clamp(-s.top, 0, far);
      at += (to - at) * (1 - Math.exp(-dt * 11));
      if (Math.abs(to - at) < 0.3) at = to;
      track.style.transform = `translate3d(${-at}px,0,0)`;
    } else at = track.scrollLeft;
    let best = 0;
    panels.forEach((p, i) => {
      const off = (p.offsetLeft + p.offsetWidth / 2 - at - innerWidth / 2) / innerWidth;
      if (Math.abs(off) < Math.abs((panels[best].offsetLeft + panels[best].offsetWidth / 2 - at - innerWidth / 2) / innerWidth)) best = i;
      if (!pinned()) return;
      // Far ones stand back and lean away. The words trail the film a little.
      const win = $(".window", p);
      if (!win) return;
      win.style.transform = `perspective(1600px) rotateY(${clamp(off, -1, 1) * -11}deg) scale(${1 - Math.min(0.1, Math.abs(off) * 0.12)})`;
      $(".words", p).style.transform = `translateX(${off * 90}px)`;
    });
    [...where.children].forEach((b, i) => {
      b.classList.toggle("here", i === best);
      b.classList.toggle("near", Math.abs(i - best) === 1);
    });
  }
  const b = belt.getBoundingClientRect();
  if (b.top < innerHeight && b.bottom > 0 && !narrow.matches) {
    pace += ((hold ? 0 : 34) + clamp(speed * 0.22, -500, 500) - pace) * (1 - Math.exp(-dt * 5));
    const half = (belt.scrollWidth + 18) / 2;
    drift = (((drift + pace * dt) % half) + half) % half;
    belt.style.transform = `translate3d(${-drift}px,0,0) skewX(${clamp(pace * -0.006, -3, 3)}deg)`;
  }
  requestAnimationFrame(tick);
}
new ResizeObserver(lay).observe(document.body);
document.fonts?.ready.then(lay);
narrow.onchange = lay;
lay();
if (calm.matches) {
  sound(1.3);
  spans.forEach((s) => s.classList.add("lit"));
} else requestAnimationFrame(tick);

// How a banner ends.
const picks = $(".picks");
const edges = $(".edges");
for (const name of ["Fade", "Mist", "Halo", "Dots", "Blinds", "Straight"]) {
  const b = make("button", { type: "button", textContent: name, ariaPressed: String(name === "Fade") });
  const go = () => {
    edges.dataset.edge = name.toLowerCase();
    for (const x of picks.children) x.ariaPressed = String(x === b);
  };
  b.onpointerenter = (e) => e.pointerType === "mouse" && go();
  b.onfocus = b.onclick = go;
  picks.append(b);
}

// Two letters are enough for a folder.
const FOLDERS = [["Journal", 14], ["Travel", 9], ["Reading", 21], ["Work", 32]];
const box = $(".ask input");
const chip = $(".chip");
const list = $(".places");
const found = () => {
  const q = box.value.trim().toLowerCase();
  return FOLDERS.filter(([f]) => f !== chip.textContent && f.toLowerCase().includes(q)).sort((a, b) => b[0].toLowerCase().startsWith(q) - a[0].toLowerCase().startsWith(q));
};
const offer = () => {
  const q = box.value.trim();
  list.replaceChildren(...found().map(([f, n]) => {
    const i = f.toLowerCase().indexOf(q.toLowerCase());
    return make("li", {}, make("div", {}, f.slice(0, i), make("mark", { textContent: f.slice(i, i + q.length) }), f.slice(i + q.length)), make("span", { textContent: n }));
  }));
  if (!list.children.length) list.append(make("li", {}, make("div", { textContent: q }), make("span", { textContent: chip.textContent ? `in ${chip.textContent}` : "new note" })));
};
box.oninput = offer;
box.onkeydown = (e) => {
  if (e.key === "Tab" && !e.shiftKey && box.value.trim() && found().length) {
    e.preventDefault();
    chip.textContent = found()[0][0];
    chip.hidden = false;
    box.value = "";
    box.placeholder = "Name it";
  } else if (e.key === "Enter" && box.value.trim()) {
    const name = box.value.trim();
    list.replaceChildren(make("li", {}, make("div", { textContent: `${name}.md` }), make("span", { textContent: chip.textContent || "Hush" })));
    return;
  } else if (e.key === "Backspace" && !box.value && !chip.hidden) {
    chip.hidden = true;
    chip.textContent = "";
    box.placeholder = "Try tr, then tab";
  } else return;
  offer();
};
offer();

const range = $(".glass input");
range.oninput = () => $(".glass").style.setProperty("--clear", range.value / 100);

$$(".lines li").forEach((li, i) => li.style.setProperty("--i", i));
$$(".files li").forEach((li, i) => li.style.setProperty("--i", i));
$(".cmd").onclick = (e) => {
  const on = $(".lines").classList.toggle("on");
  e.currentTarget.ariaPressed = String(on);
  $(".cmd kbd").textContent = on ? ":set nonu" : ":set nu";
};

// The capture sheet comes up as you do, and something is written on it.
const jot = $(".jot");
const THOUGHT = "Ask Mei about the ferry times";
let typing;
const jotting = (on) => {
  clearInterval(typing);
  jot.classList.toggle("up", on);
  const line = $(".sheet span");
  line.textContent = on && calm.matches ? THOUGHT : "";
  let n = 0;
  if (on && !calm.matches) typing = setInterval(() => ((line.textContent = THOUGHT.slice(0, ++n)), n >= THOUGHT.length && clearInterval(typing)), 62);
};
new IntersectionObserver(([e]) => jotting(e.isIntersecting), { threshold: 0.6 }).observe(jot);

// A little of Normal mode.
const line = $(".line");
const keys = $(".keys");
let text = "We crossed the river just as the lanterns came on.";
let caret = 11;
const undo = [];
const starts = () => [...text.matchAll(/\w+|[^\w\s]+/g)].map((m) => m.index);
const cut = (a, b) => (undo.push([text, caret]), (text = text.slice(0, a) + text.slice(b)));
const NORMAL = {
  h: () => caret--,
  l: () => caret++,
  w: () => (caret = starts().find((i) => i > caret) ?? text.length - 1),
  b: () => (caret = starts().findLast((i) => i < caret) ?? 0),
  0: () => (caret = 0),
  $: () => (caret = text.length - 1),
  x: () => text && cut(caret, caret + 1),
  D: () => text && cut(caret, text.length),
  u: () => undo.length && ([text, caret] = undo.pop()),
};
const set = () => {
  caret = Math.max(0, Math.min(caret, text.length - 1));
  line.replaceChildren(text.slice(0, caret), make("i", { textContent: text[caret] ?? "\u00a0" }), text.slice(caret + 1));
};
const press = (k) => {
  NORMAL[k]();
  set();
  const b = keys.querySelector(`[data-key="${CSS.escape(k)}"]`);
  b?.classList.add("down");
  setTimeout(() => b?.classList.remove("down"), 110);
};
for (const [k, does] of [["b", "Back a word"], ["w", "On a word"], ["x", "Cut a letter"], ["u", "Undo"]]) {
  const b = make("button", { type: "button", textContent: k, title: does });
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

// The hush. All but the page goes.
let hushed = false;
let left = 0;
const back = make("button", { type: "button", id: "back", textContent: "Bring it back", hidden: true });
document.body.append(back);
function hush(on) {
  if (on === hushed) return;
  hushed = on;
  const win = $(".quiet .window");
  if (on) {
    const r = win.getBoundingClientRect();
    left = scrollY + r.top + r.height / 2 - innerHeight / 2;
    scrollTo({ top: left, behavior: "instant" });
    left = scrollY;
    const v = $("video", win);
    if (v) v.currentTime = 0;
  }
  root.classList.toggle("hushed", on);
  $("#hush").setAttribute("aria-pressed", on);
  back.hidden = !on;
  (on ? back : $("#hush")).focus({ preventScroll: true });
}
$("#hush").onclick = () => hush(true);
back.onclick = () => hush(false);
// Scrolling on brings everything back.
addEventListener("scroll", () => hushed && Math.abs(scrollY - left) > 80 && hush(false), { passive: true });

// Keys written on the page sink with the real ones.
const NAMES = { Meta: "⌘", Shift: system === "mac" ? "⇧" : "SHIFT", Control: "CTRL", Alt: "ALT" };
const sink = (e, on) => {
  const name = NAMES[e.key] ?? e.key.toUpperCase();
  for (const k of $$("main kbd")) if (k.textContent.toUpperCase().split(" ").includes(name)) k.classList.toggle("down", on);
};
const lift = () => $$("kbd.down").forEach((k) => k.classList.remove("down"));
addEventListener("keydown", (e) => {
  sink(e, true);
  if (e.key === "Escape") return hush(false);
  if (!(e.metaKey || e.ctrlKey) || e.key !== "." || e.repeat) return;
  e.preventDefault();
  hush(!hushed);
});
addEventListener("keyup", (e) => {
  // macOS never says a letter was let go while ⌘ is down.
  if (e.key === "Meta") lift();
  sink(e, false);
});
addEventListener("blur", lift);

// Install: the reader’s system first.
const tabs = $$("[role=tab]");
const choose = (tab, focus) => {
  for (const t of tabs) {
    const on = t === tab;
    t.setAttribute("aria-selected", on);
    t.tabIndex = on ? 0 : -1;
    $(`#${t.getAttribute("aria-controls")}`).hidden = !on;
  }
  tab.parentElement.style.setProperty("--x", `${tab.offsetLeft}px`);
  tab.parentElement.style.setProperty("--w", tab.offsetWidth);
  if (focus) tab.focus();
};
tabs.forEach((t, i) => {
  t.onclick = () => choose(t);
  t.onkeydown = (e) => {
    const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (d) choose(tabs[(i + d + tabs.length) % tabs.length], true);
  };
});
const mine = $(`#t-${system || "mac"}`);
choose(mine);
document.fonts?.ready.then(() => choose($("[role=tab][aria-selected=true]")));
if (system) {
  const get = $("[data-get]");
  get.firstElementChild.textContent = `Download for ${FILES[system][0]}`;
  get.href = FILES[system][1];
  get.dataset.file = "";
}
for (const a of $$("[data-file]")) {
  const words = a.firstElementChild.textContent;
  a.addEventListener("click", () => {
    a.classList.add("going");
    say(a.firstElementChild, "On its way");
    setTimeout(() => (a.classList.remove("going"), say(a.firstElementChild, words)), 3200);
  });
}
$(".copy").onclick = (e) => {
  const b = e.currentTarget;
  const done = (words) => (say(b, words), setTimeout(() => say(b, "Copy both"), 1800));
  navigator.clipboard.writeText($("#p-mac pre code").textContent).then(() => done("Copied"), () => done("Couldn’t copy"));
};

// Downloads and stars, as GitHub counts them. Says nothing until there is something to say.
const API = "https://api.github.com/repos/saral-gupta7/hush";
const ask = (path) => fetch(API + path).then((r) => (r.ok ? r.json() : Promise.reject()));
ask("/releases?per_page=100").then((all) => {
  const n = all.flatMap((r) => r.assets).reduce((sum, a) => sum + (/\.(dmg|exe|zip|deb|AppImage|gz)$/.test(a.name) ? a.download_count : 0), 0);
  if (!n) return;
  const line = $("[data-count]");
  line.textContent = `${n.toLocaleString("en-US")} ${n === 1 ? "download" : "downloads"} so far`;
  line.hidden = false;
}).catch(() => {});
ask("").then(({ stargazers_count: n }) => {
  if (!n) return;
  $("[data-stars]").textContent = n.toLocaleString("en-US");
  $("[data-stars]").hidden = false;
}).catch(() => {});
// A few small stars fly off the one that is pressed.
for (const a of $$(".starred, .big-star")) {
  a.addEventListener("click", () => {
    if (calm.matches) return;
    const r = $(".star", a).getBoundingClientRect();
    for (let i = 0; i < 7; i++) {
      const bit = $(".star", a).cloneNode(true);
      bit.setAttribute("class", "bit");
      bit.firstElementChild.setAttribute("fill", "currentColor");
      bit.style.cssText = `left:${r.left + r.width / 2 - 4}px;top:${r.top + r.height / 2 - 4}px`;
      document.body.append(bit);
      const way = (i / 7) * Math.PI * 2 - 1.2;
      const d = 30 + (i % 3) * 12;
      bit.animate([{ opacity: 1 }, { opacity: 0, transform: `translate(${Math.cos(way) * d}px, ${Math.sin(way) * d}px) rotate(140deg) scale(0.4)` }], { duration: 700, easing: "cubic-bezier(0.23,1,0.32,1)" }).onfinish = () => bit.remove();
    }
  });
}

// The cat wakes when you come close, and looks where you are.
const cat = $(".cat");
let nap;
const wake = () => (cat.classList.add("up"), clearTimeout(nap), (nap = setTimeout(() => cat.classList.remove("up"), 2600)));
cat.onclick = wake;
cat.onfocus = wake;
$("footer").addEventListener("pointermove", (e) => {
  const r = cat.getBoundingClientRect();
  const dx = e.clientX - r.left - 30;
  if (Math.hypot(dx, e.clientY - r.top - 36) > 230) return;
  cat.style.setProperty("--look", `${clamp(dx / 22, -7, 7)}deg`);
  wake();
}, { passive: true });

// The film, and a player that is its own sound: a bar for each half second, and a blue one where you are.
const film = $("#film");
const reel = $(".reel");
const tape = $("video", reel);
const seek = $(".sound input");
const wave = $(".sound canvas");
const part = $(".part");
const clock2 = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const partAt = (s) => FILM.parts.findLast(([t]) => s >= t - 0.05)[1];
let over = -1;
let rolling = 0;
const smooth = FILM.loud.map(() => 0);
function drawWave() {
  const k = Math.min(2, devicePixelRatio);
  const w = wave.clientWidth;
  const h = wave.clientHeight;
  if (!w) return;
  if (wave.width !== Math.round(w * k)) (wave.width = Math.round(w * k)), (wave.height = Math.round(h * k));
  const c = wave.getContext("2d");
  c.setTransform(k, 0, 0, k, 0, 0);
  c.clearRect(0, 0, w, h);
  const n = Math.min(FILM.loud.length, Math.floor(w / 6));
  const gap = w / n;
  const here = (tape.currentTime / FILM.long) * n;
  for (let i = 0; i < n; i++) {
    const loud = Math.max(...FILM.loud.slice(Math.floor((i * FILM.loud.length) / n), Math.floor(((i + 1) * FILM.loud.length) / n))) / 100;
    const mine = Math.floor(here) === i;
    // The ones you point at rise to meet you.
    const near = over < 0 ? 0 : Math.exp(-(((i + 0.5) * gap - over) ** 2) / 900);
    const to = 3 + (h - 14) * loud * 0.8 + near * 7 + (mine ? 8 : 0);
    smooth[i] += (to - smooth[i]) * (calm.matches ? 1 : 0.22);
    c.globalAlpha = mine ? 1 : i < here ? 0.85 : 0.26 + near * 0.3;
    c.fillStyle = mine ? "#7e98e8" : "#ececea";
    c.beginPath();
    c.roundRect((i + 0.5) * gap - 1.25, (h - smooth[i]) / 2, 2.5, smooth[i], 1.25);
    c.fill();
  }
}
const roll = () => {
  if (!film.open) return (rolling = 0);
  drawWave();
  if (!seek.matches(":active")) seek.value = tape.currentTime;
  $("time", reel).textContent = `${clock2(tape.currentTime)} / ${clock2(FILM.long)}`;
  seek.setAttribute("aria-valuetext", `${clock2(tape.currentTime)}, ${partAt(tape.currentTime)}`);
  rolling = requestAnimationFrame(roll);
};
const state = () => {
  reel.classList.toggle("still", tape.paused);
  $("#go").setAttribute("aria-label", tape.paused ? "Play" : "Pause");
};
const flip = () => {
  if (!tape.paused) return tape.pause();
  tape.play().catch(() => {});
};
const jump = (by) => (tape.currentTime = clamp(tape.currentTime + by, 0, FILM.long - 0.1));
const hop = (by) => {
  const i = FILM.parts.findLastIndex(([t]) => tape.currentTime >= t - 0.05);
  tape.currentTime = FILM.parts[clamp(i + by, 0, FILM.parts.length - 1)][0];
};
const quiet = () => {
  tape.muted = !tape.muted;
  $("#mute").setAttribute("aria-pressed", !tape.muted);
};
const large = () => (document.fullscreenElement ? document.exitFullscreen() : reel.requestFullscreen?.().catch(() => {}));
tape.onplay = tape.onpause = state;
tape.onclick = $("#go").onclick = flip;
$("#mute").onclick = quiet;
$("#wide").onclick = large;
$("#wide").hidden = !document.fullscreenEnabled;
$("#shut").onclick = () => film.close();
seek.oninput = () => (tape.currentTime = +seek.value);
seek.onpointermove = (e) => {
  const r = seek.getBoundingClientRect();
  over = clamp(e.clientX - r.left, 0, r.width);
  part.textContent = partAt((over / r.width) * FILM.long);
  part.style.left = `${over}px`;
  part.classList.add("on");
};
seek.onpointerleave = () => ((over = -1), part.classList.remove("on"));
let idle;
reel.onpointermove = () => {
  reel.classList.remove("idle");
  clearTimeout(idle);
  idle = setTimeout(() => !tape.paused && reel.classList.add("idle"), 1800);
};
// Its keys are the ones hands know from other players.
film.onkeydown = (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  const act = { " ": flip, k: flip, ArrowLeft: () => jump(-5), ArrowRight: () => jump(5), j: () => jump(-5), l: () => jump(5), ArrowUp: () => hop(-1), ArrowDown: () => hop(1), m: quiet, f: large }[e.key];
  if (!act || (e.key === " " && e.target.closest("button"))) return;
  e.preventDefault();
  e.stopPropagation();
  act();
};
$("#play").onclick = () => {
  film.showModal();
  if (tape.ended) tape.currentTime = 0;
  tape.play().catch(() => {});
  $("#go").focus({ focusVisible: false });
  state();
  rolling ||= requestAnimationFrame(roll);
};
film.onclose = () => tape.pause();
film.onclick = (e) => e.target === film && film.close();
