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
  gather();
}

// The weather of the first screen: a few slow marks, drawn only while they can be seen.
const canvas = document.getElementById("weather");
const pen = canvas.getContext("2d");
const KINDS = {
  "": { n: 46, r: [0.5, 1.3], fall: 0, sway: 0 },
  petals: { n: 22, r: [2, 3.6], fall: 20, sway: 26, flat: 0.55 },
  leaves: { n: 14, r: [2, 3.6], fall: 16, sway: 34, flat: 0.4 },
  spores: { n: 26, r: [0.8, 1.8], fall: -7, sway: 14 },
  snow: { n: 60, r: [0.9, 2.4], fall: 24, sway: 12 },
  rain: { n: 44, r: [9, 18], fall: 420, sway: 0 },
  code: { n: 26, r: [0.8, 1.6], fall: 26, sway: 0 },
};
let marks = [];
let seen = true;
let last = 0;
const between = (a, b) => a + Math.random() * (b - a);
function gather() {
  const k = KINDS[theme.weather] ?? KINDS[""];
  const few = innerWidth < 600 ? 0.5 : 1;
  // Stars belong to dark skies.
  const n = !theme.weather && theme.light ? 0 : Math.round(k.n * few);
  marks = Array.from({ length: n }, () => ({ x: Math.random(), y: Math.random(), r: between(...k.r), at: between(0, 7), pace: between(0.6, 1.2) }));
  pen.clearRect(0, 0, canvas.width, canvas.height);
  if (still.matches && !theme.weather) draw(0, 0);
}
function draw(now, dt) {
  const k = KINDS[theme.weather] ?? KINDS[""];
  const [w, h] = [canvas.clientWidth, canvas.clientHeight];
  const dpr = Math.min(devicePixelRatio, 2);
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  pen.setTransform(dpr, 0, 0, dpr, 0, 0);
  pen.clearRect(0, 0, w, h);
  pen.fillStyle = pen.strokeStyle = theme.weather === "snow" ? "#fff" : theme.weather && theme.weather !== "rain" ? theme.colors[5] : theme.colors[2];
  for (const m of marks) {
    m.y = (((m.y + (k.fall * m.pace * dt) / h) % 1) + 1) % 1;
    const y = m.y * h;
    const x = m.x * w + Math.sin(now * 0.4 * m.pace + m.at) * k.sway;
    // Each one comes and goes at the edges, and stars breathe.
    const edge = Math.min(1, m.y * 6, (1 - m.y) * 4);
    pen.globalAlpha = k.fall ? edge * (theme.weather === "rain" ? 0.16 : 0.62) : (1 - m.y) * (0.35 + 0.3 * Math.sin(now * 0.7 * m.pace + m.at));
    pen.beginPath();
    if (theme.weather === "rain") {
      pen.moveTo(x, y);
      pen.lineTo(x - 1.5, y + m.r);
      pen.stroke();
    } else {
      pen.ellipse(x, y, m.r, m.r * (k.flat ?? 1), now * 0.5 * m.pace + m.at, 0, 7);
      pen.fill();
    }
  }
}
function tick(ms) {
  if (!seen || still.matches) return (last = 0);
  if (last) draw(ms / 1000, Math.min((ms - last) / 1000, 0.05));
  last = ms;
  requestAnimationFrame(tick);
}
new IntersectionObserver(([e]) => {
  const was = seen && last;
  seen = e.isIntersecting;
  if (seen && !was) requestAnimationFrame(tick);
}).observe(canvas);

// Sit still for a while and everything but the words goes, as it does in the app.
let wait;
const stir = () => {
  document.body.classList.remove("hushed");
  clearTimeout(wait);
  wait = setTimeout(() => document.body.classList.add("hushed"), 6000);
};
if (matchMedia("(hover: hover) and (pointer: fine)").matches) {
  for (const e of ["pointermove", "pointerdown", "keydown", "wheel", "focusin"]) addEventListener(e, stir, { passive: true });
  stir();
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
