// One sentence whose words change where you are. The paintings are by Scripts/art/places.py; the
// weather over them is drawn here.
const root = document.documentElement;
const places = document.getElementById("places");
const canvas = document.getElementById("weather");
const pen = canvas.getContext("2d");
const words = [...document.querySelectorAll("[data-to]")];
const theme = document.querySelector('meta[name="theme-color"]');
const still = matchMedia("(prefers-reduced-motion: reduce)");
const small = matchMedia("(max-width: 600px) and (orientation: portrait)");
const ids = words.map((w) => w.dataset.to);

// Where the day finds you: a field in the morning, snow at noon, the sea at dusk, rain at night.
function byHour(h = new Date().getHours()) {
  return h < 5 || h >= 20 ? "rain" : h < 10 ? "field" : h < 16 ? "snow" : "sea";
}

let place = null;
function go(to, sudden) {
  if (to === place) return;
  place = to;
  root.dataset.place = to;
  words.forEach((w) => w.setAttribute("aria-pressed", w.dataset.to === to));
  theme.content = getComputedStyle(root).getPropertyValue("--top").trim();
  const img = new Image();
  img.alt = "";
  img.src = `${to}${small.matches ? "-s" : ""}.webp`;
  // It fades in over whatever is showing, so changing your mind halfway never jumps.
  img.decode().catch(() => {}).then(() => {
    if (place !== to) return;
    places.append(img);
    const fade = img.animate({ opacity: [0, 1] }, {
      duration: still.matches ? 200 : sudden ? 600 : 900,
      easing: "cubic-bezier(0.23, 1, 0.32, 1)",
    });
    fade.finished.then(() => {
      while (places.firstChild && places.firstChild !== img && img.parentNode) places.firstChild.remove();
    }, () => {});
  });
  weather(to);
}
words.forEach((w) => w.addEventListener("click", () => go(w.dataset.to)));
small.addEventListener("change", () => {
  const to = place;
  place = null;
  go(to, true);
});

// Weather. What is falling thins out as what comes next thickens.
const KINDS = {
  rain: { count: 150, make: () => ({ z: 0.4 + Math.random() * 0.6 }), draw(d, t, w, h) {
    const len = 26 * d.z, y = ((d.y + t * (0.55 + d.z * 0.5)) % 1.1) * h - 30;
    const x = (((d.x - (t * 0.02) % 1 + 1) % 1) * (w + 60)) - 30;
    pen.strokeStyle = `rgba(200,216,214,${0.24 * d.z * d.a})`;
    pen.lineWidth = d.z;
    pen.beginPath();
    pen.moveTo(x, y);
    pen.lineTo(x - len * 0.05, y + len);
    pen.stroke();
  } },
  snow: { count: 110, make: () => ({ z: 0.3 + Math.random() * 0.7, s: Math.random() * 6 }), draw(d, t, w, h) {
    const y = ((d.y + t * (0.022 + d.z * 0.03)) % 1.04) * h - 12;
    const x = d.x * w + Math.sin(t * 0.5 + d.s) * 22 * d.z;
    dot(x, y, 0.8 + d.z * 2.1, `rgba(255,255,255,${0.95 * d.a})`, `rgba(120,146,168,${0.3 * d.a})`);
  } },
  // Seeds from the long grass, going wherever the wind is.
  field: { count: 26, make: () => ({ z: 0.4 + Math.random() * 0.6, s: Math.random() * 6 }), draw(d, t, w, h) {
    const x = ((d.x + t * (0.008 + d.z * 0.012)) % 1.06) * w - 20;
    const y = h * (0.5 + d.y * 0.46) + Math.sin(t * 0.6 + d.s) * 16 - Math.sin(t * 0.17 + d.s * 2) * 30;
    dot(x, y, 0.9 + d.z * 1.3, `rgba(255,250,232,${0.9 * d.a})`);
  } },
  // Stars, and light catching the water.
  sea: { count: 54, make: () => ({ z: Math.random(), s: Math.random() * 6 }), draw(d, t, w, h) {
    const on = Math.max(0, Math.sin(t * (0.5 + d.z * 0.7) + d.s)) ** 4;
    dot(d.x * w, d.y * h * 0.36, 0.6 + d.z * 0.7, `rgba(255,246,236,${0.75 * on * d.a})`);
  } },
};
function dot(x, y, r, c, edge) {
  pen.fillStyle = c;
  pen.beginPath();
  pen.arc(x, y, r, 0, 7);
  pen.fill();
  if (edge) {
    pen.strokeStyle = edge;
    pen.lineWidth = 0.6;
    pen.stroke();
  }
}
let falling = [], frame = 0, last = 0, time = 40;
function weather(kind) {
  falling.forEach((f) => (f.to = 0));
  const k = KINDS[kind];
  const wide = Math.min(1.2, Math.max(0.45, innerWidth / 1440));
  const dots = Array.from({ length: Math.round(k.count * wide) }, () => ({ x: Math.random(), y: Math.random(), ...k.make() }));
  falling.push({ k, dots, a: 0, to: 1 });
  run();
}
function size() {
  const k = Math.min(2, devicePixelRatio);
  canvas.width = innerWidth * k;
  canvas.height = innerHeight * k;
  pen.setTransform(k, 0, 0, k, 0, 0);
}
function run() {
  if (still.matches || document.hidden) {
    pen.clearRect(0, 0, innerWidth, innerHeight);
  } else if (!frame) {
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }
}
function tick(now) {
  frame = 0;
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  time += dt;
  pen.clearRect(0, 0, innerWidth, innerHeight);
  for (const f of falling) {
    f.a += Math.sign(f.to - f.a) * Math.min(Math.abs(f.to - f.a), dt / 0.9);
    for (const d of f.dots) {
      d.a = f.a;
      f.k.draw(d, time, innerWidth, innerHeight);
    }
  }
  falling = falling.filter((f) => f.to || f.a > 0);
  if (!still.matches && !document.hidden) frame = requestAnimationFrame(tick);
}
addEventListener("resize", size);
document.addEventListener("visibilitychange", run);
still.addEventListener("change", run);

size();
go(ids.includes(location.hash.slice(1)) ? location.hash.slice(1) : byHour(), true);
// The other places are fetched once this one is up, so going there is immediate.
addEventListener("load", () => setTimeout(() => ids.forEach((id) => {
  new Image().src = `${id}${small.matches ? "-s" : ""}.webp`;
}), 400));
