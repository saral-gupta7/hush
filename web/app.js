const $ = (q) => [...document.querySelectorAll(q)];
const still = matchMedia("(prefers-reduced-motion: reduce)");
const art = (t) => `art/${t.id}.webp`;
const shot = (t, name) => `app/${t.id}-${name}.webp`;
const load = (src) => Object.assign(new Image(), { src }).decode().catch(() => {});

function show(t) {
  theme = t;
  dress(t);
  for (const e of $("[data-art]")) e.src = art(t);
  for (const e of $("[data-shot]")) e.src = shot(t, e.dataset.shot);
  document.getElementById("theme").textContent = t.name;
}

let wanted = theme;
async function pick(t) {
  wanted = t;
  // Everything on screen is ready before anything changes, so the page turns in one go.
  const seen = $("[data-shot]").filter((e) => {
    const r = e.getBoundingClientRect();
    return r.bottom > 0 && r.top < innerHeight;
  });
  await Promise.all([load(art(t)), ...seen.map((e) => load(shot(t, e.dataset.shot)))]);
  if (wanted !== t || theme === t) return;
  if (document.startViewTransition && !still.matches) document.startViewTransition(() => show(t));
  else show(t);
}

const tiles = document.getElementById("tiles");
for (const t of THEMES) {
  const label = document.createElement("label");
  const radio = Object.assign(document.createElement("input"), { type: "radio", name: "theme", value: t.id, checked: t === theme });
  radio.setAttribute("aria-label", t.name);
  radio.onchange = () => pick(t);
  label.title = t.name;
  label.onpointerenter = () => (load(art(t)), load(shot(t, "home")));
  label.append(radio, Object.assign(new Image(130, 50), { src: `art/${t.id}-s.webp`, alt: "" }));
  tiles.append(label);
}
show(theme);

const hush = document.getElementById("hush");
const toggle = () => {
  const on = hush.getAttribute("aria-pressed") !== "true";
  hush.setAttribute("aria-pressed", on);
  hush.lastElementChild.textContent = on ? "Bring it back" : "Leave only the page";
  hush.closest("section").classList.toggle("bare", on);
};
hush.onclick = toggle;
addEventListener("keydown", (e) => {
  if (e.metaKey && e.key === "." && !e.repeat) {
    e.preventDefault();
    toggle();
  }
});
