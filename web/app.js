// The meter: a string of bars. It starts loud and falls quiet from its ends inward, until only
// the five bars of the mark are left standing. Moving, tapping and typing pluck the string.
const canvas = document.getElementById("meter");
const pen = canvas.getContext("2d");
const state = document.querySelector(".state");
const track = document.querySelector(".track");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const MARK = [0.32, 0.68, 1, 0.68, 0.32];
const NOTCHES = 14;
const STEP = 1 / 120;
const LOUD = 0.7; // seconds at full volume
const FALL = 2.6; // seconds for the last bar to fall quiet

track.innerHTML = "<i></i>".repeat(NOTCHES);
const notches = [...track.children];

let w, h, n, gap, thick, ink;
let at = new Float32Array(0); // how far each bar is pulled
let go = new Float32Array(0); // and how fast it is moving
let time = 0, last = 0, spare = 0, frame = 0, shown = -1;

const clamp = (x) => Math.min(1, Math.max(0, x));
const smooth = (x) => x * x * (3 - 2 * x);

function size() {
  const box = canvas.getBoundingClientRect();
  const dpr = Math.min(devicePixelRatio || 1, 2);
  w = box.width;
  h = box.height;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  pen.setTransform(dpr, 0, 0, dpr, 0, 0);
  gap = w < 640 ? 11 : 16;
  thick = w < 640 ? 4 : 6;
  // An odd number, so one bar stands exactly in the middle.
  const next = Math.ceil(w / gap / 2) * 2 + 1;
  if (next !== n) {
    n = next;
    at = new Float32Array(n);
    go = new Float32Array(n);
  }
  ink = getComputedStyle(document.documentElement).getPropertyValue("--ink");
  draw();
}

// How much of the opening noise is left in a bar.
function din(i) {
  const out = Math.abs(i - (n - 1) / 2) / (n / 2);
  return 1 - smooth(clamp((time - LOUD - (1 - out) * FALL * 0.5) / (FALL * 0.5)));
}
// Something like a crowd: slow swells with quick ones on top.
function crowd(i) {
  const swell = 0.5 + 0.5 * Math.sin(i * 0.17 - time * 2.1) * Math.sin(i * 0.061 + time * 1.3);
  const chatter = Math.abs(Math.sin(i * 2.399 + time * 5.2) * Math.cos(i * 0.83 - time * 3.7));
  return 0.12 + 0.88 * swell * chatter;
}

function draw() {
  pen.clearRect(0, 0, w, h);
  pen.fillStyle = ink;
  const mid = (n - 1) / 2;
  const tallest = Math.min(h * 0.94, 620);
  const mark = Math.min(h * 0.42, w < 640 ? 96 : 150);
  let sum = 0;
  pen.beginPath();
  for (let i = 0; i < n; i++) {
    const left = still.matches ? 0 : din(i);
    const noise = left > 0 ? left * crowd(i) : 0;
    const pull = 1 - Math.exp(-Math.abs(at[i]) * 1.5);
    const level = Math.max(noise, pull);
    sum += level;
    const rest = (MARK[i - mid + 2] || 0) * mark * (1 - left);
    const tall = Math.max(thick, rest, level * tallest);
    pen.roundRect(w / 2 + (i - mid) * gap - thick / 2, (h - tall) / 2, thick, tall, thick / 2);
  }
  pen.fill();
  read(sum / n);
  return sum / n;
}

function read(level) {
  const on = level < 0.004 ? 0 : Math.min(NOTCHES, Math.ceil(level * 2.6 * NOTCHES));
  if (on === shown) return;
  shown = on;
  notches.forEach((x, i) => x.classList.toggle("on", i < on));
  state.textContent = on > 6 ? "Loud" : on > 0 ? "Hush…" : "Quiet";
}

// One step of a damped string.
function step() {
  for (let i = 0; i < n; i++) {
    const l = i ? at[i - 1] : 0;
    const r = i < n - 1 ? at[i + 1] : 0;
    go[i] += ((l + r - 2 * at[i]) * 1500 - at[i] * 60 - go[i] * 3.4) * STEP;
  }
  for (let i = 0; i < n; i++) at[i] += go[i] * STEP;
}

function tick(now) {
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  time += dt;
  for (spare += dt; spare >= STEP; spare -= STEP) step();
  const level = draw();
  // Once it is quiet, nothing runs until it is disturbed.
  if (time > LOUD + FALL && level < 0.002) {
    at.fill(0);
    go.fill(0);
    draw();
    frame = 0;
  } else frame = requestAnimationFrame(tick);
}
function wake() {
  if (frame || still.matches) return;
  last = performance.now();
  frame = requestAnimationFrame(tick);
}

function pluck(x, force, wide) {
  if (still.matches) return;
  const c = (x - w / 2) / gap + (n - 1) / 2;
  for (let i = Math.max(0, Math.floor(c - wide * 3)); i < Math.min(n, c + wide * 3); i++) {
    const next = at[i] + force * Math.exp(-(((i - c) / wide) ** 2));
    at[i] = Math.max(-2, Math.min(2, next));
  }
  wake();
}

let px = null, py = 0;
addEventListener("pointermove", (e) => {
  if (px !== null) pluck(e.clientX, Math.min(0.5, Math.hypot(e.clientX - px, e.clientY - py) / 90), 2);
  px = e.clientX;
  py = e.clientY;
}, { passive: true });
addEventListener("pointerdown", (e) => {
  px = e.clientX;
  py = e.clientY;
  pluck(e.clientX, 1.6, 2.5);
});
document.addEventListener("pointerleave", () => (px = null));
// Each key has its own place along the string.
addEventListener("keydown", (e) => {
  if (e.key.length !== 1 || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
  pluck((((e.key.charCodeAt(0) * 0.618034) % 1) * 0.8 + 0.1) * w, 1.3, 2);
});

new ResizeObserver(size).observe(canvas);
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", size);
still.addEventListener("change", () => { at.fill(0); go.fill(0); draw(); });
size();
wake();
