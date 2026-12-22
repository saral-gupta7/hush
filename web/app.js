// The sky over Fuji at the visitor's own hour. The painter is the one in the app, built for the
// web (see sky/wasm); it draws a small picture while the day moves and a full one when it rests.
const canvas = document.getElementById("sky");
const slider = document.getElementById("hour");
const output = document.querySelector("output");
const ticks = document.querySelector(".ticks");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const RATIO = 1.52, LAND = 0.5; // the picture's shape, and the share of it that is land
const COUNT = 49;

for (let i = 0; i < COUNT; i++) ticks.append(document.createElement("i"));
const marks = [...ticks.querySelectorAll("i")];
const clock = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

const wrap = (h) => ((h % 24) + 24) % 24;
const now = () => {
  const d = new Date();
  return d.getHours() + d.getMinutes() / 60;
};
function name(h) {
  const until = [[5, "Night"], [7, "Dawn"], [11, "Morning"], [14, "Midday"], [17, "Afternoon"], [19.3, "Dusk"], [22, "Evening"]];
  return (until.find((x) => h < x[0]) || [0, "Night"])[1];
}

let hour = now(), held = false, frame = 0, rest = 0, painter = null;

// The words and ticks, which work with or without the painter.
function say() {
  const h = wrap(hour);
  const at = new Date();
  at.setHours(Math.floor(h), Math.round((h % 1) * 60), 0);
  output.textContent = `${name(h)}, ${clock.format(at)}`;
  slider.setAttribute("aria-valuetext", output.textContent);
  if (!held) slider.value = h;
  const spot = held ? +slider.value : h;
  marks.forEach((m, i) => {
    const away = Math.abs(i - spot * 2);
    m.style.setProperty("--tall", (0.27 + 0.73 * Math.exp(-((away / 1.6) ** 2))).toFixed(3));
    m.classList.toggle("now", away <= 0.5);
  });
}

async function load() {
  const land = new Image();
  land.src = "land.webp";
  const [wasm] = await Promise.all([
    WebAssembly.instantiateStreaming(fetch("sky.wasm")),
    land.decode(),
  ]);
  const p = wasm.instance.exports;
  const scene = (w) => {
    const h = Math.round((w * land.height) / land.width);
    const pen = new OffscreenCanvas(w, h).getContext("2d");
    pen.imageSmoothingQuality = "high";
    pen.drawImage(land, 0, 0, w, h);
    const { data } = pen.getImageData(0, 0, w, h);
    const to = p.land(data.length);
    new Uint8Array(p.memory.buffer, to, data.length).set(data);
    return p.scene(w, h);
  };
  return { p, small: scene(800), full: scene(land.width) };
}

function paint(full) {
  if (!painter) return;
  const { p } = painter;
  const at = p.paint(full ? painter.full : painter.small, wrap(hour), RATIO, LAND);
  const w = p.width(), h = p.height();
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const px = new Uint8ClampedArray(p.memory.buffer, at, w * h * 4);
  canvas.getContext("2d", { alpha: false }).putImageData(new ImageData(px, w, h), 0, 0);
  const paper = "#" + p.paper(wrap(hour)).toString(16).padStart(6, "0");
  document.documentElement.style.setProperty("--paper", paper);
}
// Something moved: a quick picture on the next frame, a careful one when it stops.
function move() {
  if (!frame) frame = requestAnimationFrame(() => {
    frame = 0;
    say();
    paint(false);
  });
  clearTimeout(rest);
  rest = setTimeout(() => paint(true), 160);
}

slider.addEventListener("input", () => {
  held = true;
  hour = +slider.value;
  move();
});
// Every minute the sky follows the clock, unless someone has picked an hour.
setInterval(() => {
  if (held || document.hidden) return;
  hour = now();
  say();
  paint(true);
}, 60_000);
document.addEventListener("visibilitychange", () => {
  if (document.hidden || held) return;
  hour = now();
  say();
  paint(true);
});

// Once, on arrival: the last few hours go by and settle on this one.
function arrive() {
  const end = now(), from = end - 4, took = 3600, began = performance.now();
  const step = (t) => {
    if (held) return;
    const x = Math.min(1, (t - began) / took);
    hour = from + 4 * (1 - (1 - x) ** 3);
    if (x < 1) {
      say();
      paint(false);
      requestAnimationFrame(step);
    } else {
      hour = end;
      say();
      paint(true);
    }
  };
  requestAnimationFrame(step);
}

say();
load().then((p) => {
  painter = p;
  if (still.matches || held) paint(true);
  else arrive();
}).catch((e) => console.warn("The sky stays at dusk:", e));
