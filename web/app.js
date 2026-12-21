// Picking a scene recolours the page and swaps every picture of the app.
const root = document.documentElement;
const names = ["bg", "pop", "ink", "body", "soft", "accent", "match"];
const pictures = [...document.querySelectorAll("[data-shot], [data-art]")];
const scenes = document.querySelector(".scenes");
let current = "fuji-dusk";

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
      b.append(img, theme.name);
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
