// Picking a scene recolours the page and swaps every picture of the app.
const root = document.documentElement;
const names = ["bg", "pop", "ink", "body", "soft", "accent", "match"];
const pictures = [...document.querySelectorAll("[data-shot], [data-art]")];
const scenes = document.querySelector(".scenes");
const label = document.querySelector(".scene-name b");
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
let current = matchMedia("(prefers-color-scheme: light)").matches ? "fuji-dawn" : "fuji-dusk";

// The old picture stays until the new one is ready, then fades out on top of it.
async function swap(img, src, id) {
  const next = new Image();
  next.src = src;
  try {
    await next.decode();
  } catch {
    return;
  }
  // A later pick wins.
  if (id !== current) return;
  // From here on the choice, not the system setting, decides the picture.
  img.src = img.currentSrc || img.src;
  img.parentNode.querySelector("source")?.remove();
  const old = img.cloneNode();
  old.removeAttribute("fetchpriority");
  old.alt = "";
  old.classList.add("old");
  img.after(old);
  img.src = src;
  img.loading = "eager";
  old.getBoundingClientRect();
  old.classList.add("fading");
  setTimeout(() => old.remove(), 550);
}

function pick(theme, button) {
  for (const b of scenes.children) {
    const on = b === button;
    b.setAttribute("aria-checked", on);
    b.tabIndex = on ? 0 : -1;
  }
  label.textContent = theme.name;
  if (theme.id === current) return;
  current = theme.id;
  names.forEach((n, i) => root.style.setProperty(`--${n}`, theme.colors[i]));
  root.style.colorScheme = theme.light ? "light" : "dark";
  document.querySelector('meta[name="theme-color"]').content = theme.colors[0];
  for (const img of pictures) {
    const src = "art" in img.dataset ? `art/${theme.id}.webp` : `shots/${img.dataset.shot}-${theme.id}.webp`;
    swap(img, src, theme.id);
  }
}

fetch("themes.json")
  .then((r) => r.json())
  .then((themes) => {
    for (const theme of themes) {
      const b = document.createElement("button");
      b.type = "button";
      b.setAttribute("role", "radio");
      const img = new Image(640, 210);
      img.loading = "lazy";
      img.alt = "";
      img.src = `art/${theme.id}-s.webp`;
      b.title = theme.name;
      b.setAttribute("aria-label", theme.name);
      b.append(img);
      b.onclick = () => pick(theme, b);
      scenes.append(b);
      if (theme.id === current) pick(theme, b);
    }
  });

scenes.addEventListener("keydown", (e) => {
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (!step) return;
  e.preventDefault();
  const all = [...scenes.children];
  const next = all[(all.indexOf(document.activeElement) + step + all.length) % all.length];
  next.focus();
  next.click();
});

// Fonts: the specimen can be edited, so you can try your own words.
const faces = document.querySelector(".faces");
const specimen = document.querySelector(".specimen");
const web = { "Geist Mono": 1, Geist: 1, "Host Grotesk": 0, Inter: 1 };
let loaded = false;
function loadFaces() {
  if (loaded) return;
  loaded = true;
  const link = document.createElement("link");
  link.rel = "stylesheet";
  const family = Object.keys(web).filter((n) => web[n]).map((n) => `family=${n.replace(" ", "+")}`);
  link.href = `https://fonts.googleapis.com/css2?${family.join("&")}&display=swap`;
  document.head.append(link);
}
new IntersectionObserver((seen, watch) => {
  if (seen.some((s) => s.isIntersecting)) {
    loadFaces();
    watch.disconnect();
  }
}, { rootMargin: "600px" }).observe(faces);
for (const name of ["Paper Mono", ...Object.keys(web)]) {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = name;
  b.style.fontFamily = `"${name}", sans-serif`;
  b.setAttribute("aria-pressed", name === "Paper Mono");
  b.onclick = () => {
    for (const x of faces.children) x.setAttribute("aria-pressed", x === b);
    specimen.style.fontFamily = `"${name}", sans-serif`;
  };
  faces.append(b);
}

const wait = (ms) => new Promise((done) => setTimeout(done, still ? 0 : ms));
const onSight = (el, run) =>
  new IntersectionObserver((seen, watch) => {
    if (!seen.some((s) => s.isIntersecting)) return;
    watch.disconnect();
    run();
  }, { threshold: 0.6 }).observe(el);

// The headline writes itself once.
const title = document.querySelector("h1");
if (!still) {
  const text = title.textContent;
  const typed = document.createElement("span");
  const caret = document.createElement("span");
  const rest = document.createElement("span");
  caret.className = "caret";
  // A word joiner gives the cursor a place on the line it follows, even where the line wraps.
  caret.textContent = "\u2060";
  rest.className = "rest";
  title.setAttribute("aria-label", text);
  title.replaceChildren(typed, caret, rest);
  (async () => {
    for (let i = 0; i <= text.length; i++) {
      typed.textContent = text.slice(0, i);
      rest.textContent = text.slice(i);
      await wait(i ? 42 : 350);
    }
  })();
}

// A note being written, drawn the way the editor draws it.
const page = document.querySelector(".page");
const note = ["# Sunday market", "Things for **the week**, before noon.", "", "- Tea from Uji", "- Washi, two sheets", "- [ ] Bring cash", "- [ ] Call the framer"];
function draw(lines) {
  page.innerHTML = lines
    .map((raw, i) => {
      const last = i === lines.length - 1;
      const line = raw.replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>");
      const end = last ? '<span class="caret"></span>' : "";
      if (/^# /.test(line)) return `<div class="title">${line.slice(2)}${end}</div>`;
      const task = line.match(/^- \[([ x])\] (.*)/);
      if (task) return `<div class="${task[1] === "x" ? "done" : ""}"><span class="box"></span><s>${task[2]}</s>${end}</div>`;
      if (/^- (?!\[)/.test(line)) return `<div><span class="dot"></span>${line.slice(2)}${end}</div>`;
      return `<div>${line}${end}</div>`;
    })
    .join("");
}
async function write() {
  const lines = [];
  for (const raw of still ? [] : note) {
    lines.push("");
    for (const letter of raw) {
      lines[lines.length - 1] += letter;
      draw(lines);
      await wait(36);
    }
    await wait(160);
  }
  await wait(500);
  draw(note.map((raw) => raw.replace("[ ] Bring", "[x] Bring")));
}
draw([""]);
onSight(page, write);

// The finder works: letters match in order, arrows move, and a new name offers a new note.
const box = document.querySelector(".finder input");
const list = document.querySelector(".finder ul");
const count = document.querySelector(".finder output");
const notes = [["Travel", "Kyoto after dark"], ["Travel", "Tokyo listening bars"], ["Reading", "The art of noticing"], ["Journal", "The first ferry"], ["Travel", "Kyoto on foot"], ["Journal", "Morning pages"]];
let at = 0;
function match(name, query) {
  const out = [];
  let from = 0;
  const whole = name.toLowerCase().indexOf(query);
  if (whole >= 0) from = whole;
  for (const letter of query) {
    const i = name.toLowerCase().indexOf(letter, from);
    if (i < 0) return null;
    out.push(i);
    from = i + 1;
  }
  return out;
}
function search() {
  const query = box.value.trim().toLowerCase();
  const hits = notes.map(([folder, name]) => ({ folder, name, on: match(name, query) })).filter((n) => n.on);
  at = Math.max(0, Math.min(at, hits.length - 1));
  count.textContent = `${hits.length}/${notes.length}`;
  list.replaceChildren(
    ...(hits.length ? hits : [{ folder: "New", name: box.value.trim(), on: [] }]).map((hit, i) => {
      const li = document.createElement("li");
      const folder = document.createElement("span");
      const name = document.createElement("div");
      folder.textContent = hits.length ? `${hit.folder}/` : "New note";
      [...hit.name].forEach((letter, k) => {
        if (!hit.on.includes(k)) return name.append(letter);
        const mark = document.createElement("mark");
        mark.textContent = letter;
        name.append(mark);
      });
      li.append(name, folder);
      if (i === at) li.setAttribute("aria-current", "true");
      return li;
    }),
  );
}
let mine = false;
box.addEventListener("focus", () => {
  if (mine) return;
  mine = true;
  box.value = "";
  search();
});
box.addEventListener("input", () => { at = 0; search(); });
box.addEventListener("keydown", (e) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (!step) return;
  e.preventDefault();
  at += step;
  search();
});
search();
onSight(list, async () => {
  await wait(500);
  for (const letter of "kyo") {
    if (mine) return;
    box.value += letter;
    search();
    await wait(260);
  }
});
