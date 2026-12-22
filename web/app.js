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
  document.dispatchEvent(new Event("themed"));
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
  pen.fillStyle = pen.strokeStyle = theme.weather === "snow" ? "#fff" : theme.weather && theme.weather !== "rain" ? theme.colors[5] : "#fff";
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
  label.append(radio, Object.assign(new Image(480, 270), { src: `art/${t.id}-s.webp`, alt: "", loading: "lazy" }));
  tiles.append(label);
}
show(theme);

// Two things follow the scroll: the window standing up, and the hush. --p runs from 0 to 1 across each.
const rise = document.querySelector(".rise");
const quiet = document.querySelector(".quiet");
const part = (e, p) => e.style.setProperty("--p", Math.min(1, Math.max(0, p)).toFixed(4));
let due = false;
const follow = () => {
  due = false;
  part(rise, scrollY / (innerHeight * 0.55));
  const r = quiet.getBoundingClientRect();
  part(quiet, -r.top / (r.height - innerHeight));
};
for (const e of ["scroll", "resize"]) addEventListener(e, () => due || ((due = true), requestAnimationFrame(follow)), { passive: true });
follow();

// ⌘. works here as it does in the app.
addEventListener("keydown", (e) => {
  if (!e.metaKey || e.key !== "." || e.repeat) return;
  e.preventDefault();
  const r = quiet.getBoundingClientRect();
  const top = scrollY + r.top;
  const span = r.height - innerHeight;
  scrollTo({ top: top + span * (scrollY < top + span * 0.5 ? 0.85 : 0.1) });
});

// How many times it has been downloaded, as GitHub counts it. Says nothing until there is something to say.
fetch("https://api.github.com/repos/saral-gupta7/hush/releases?per_page=100")
  .then((r) => (r.ok ? r.json() : []))
  .then((all) => {
    const n = all.flatMap((r) => r.assets).reduce((sum, a) => sum + (a.name.endsWith(".dmg") ? a.download_count : 0), 0);
    if (!n) return;
    const text = n.toLocaleString("en-US");
    const line = document.querySelector("[data-count]");
    line.textContent = `. ${text} ${n === 1 ? "download" : "downloads"} so far.`;
    const row = document.querySelector("[data-count-row]");
    row.lastElementChild.textContent = text;
    line.hidden = row.hidden = false;
  })
  .catch(() => {});

// Gargantua turns. A little light over the painting, drawn only for that theme and only while it shows.
const hole = document.getElementById("hole");
const gl = hole.getContext("webgl", { alpha: false, antialias: false });
if (gl) {
  const make = (type, src) => {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    return s;
  };
  const prog = gl.createProgram();
  gl.attachShader(prog, make(gl.VERTEX_SHADER, "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}"));
  gl.attachShader(prog, make(gl.FRAGMENT_SHADER, `precision highp float;uniform vec3 o;uniform float t;
    float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
    float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
    float ring(vec2 q,float r,float s){float a=atan(q.y,q.x)+t*s;vec2 c=vec2(cos(a),sin(a));return n(c*4.+r*9.)*.6+n(c*9.+r*21.)*.4;}
    void main(){vec2 q=(gl_FragCoord.xy-o.xy)/o.z;float r=length(q);if(r>5.){gl_FragColor=vec4(0,0,0,1);return;}
      float sw=pow(ring(q,r,.5/max(r,.6)),1.6);float band=exp(-pow((r-1.32)/.2,2.))*.9+exp(-pow((r-1.72)/.14,2.))*.35;
      vec3 hot=vec3(1.,.62,.3),wh=vec3(1.,.92,.8);vec3 c=hot*band*sw*.95;c+=wh*(exp(-abs(r-1.)*60.)*.7+exp(-abs(r-1.09)*40.)*.25)*(.7+.5*ring(q,1.,.4));
      float dk=exp(-pow(q.y/.06,2.))*exp(-pow(abs(q.x)/2.9,2.4));c+=mix(hot,wh,.7)*dk*(.3+.55*n(vec2(q.x*2.-t*.8,3.)));
      c+=vec3(1.,.5,.2)*exp(-r*1.1)*step(1.,r)*.16;gl_FragColor=vec4(c,1.);}`));
  gl.linkProgram(prog);
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.bindAttribLocation(prog, 0, "p");
  gl.vertexAttribPointer(gl.getAttribLocation(prog, "p"), 2, gl.FLOAT, false, 0, 0);
  const at = gl.getUniformLocation(prog, "o");
  const when = gl.getUniformLocation(prog, "t");
  let near = true;
  let on = false;
  const turn = (ms) => {
    on = near && theme.id === "gargantua";
    hole.style.opacity = +(theme.id === "gargantua");
    if (!on) return;
    const [w, h] = [hole.clientWidth, hole.clientHeight];
    const d = Math.min(devicePixelRatio, 1.5);
    if (hole.width !== Math.round(w * d) || hole.height !== Math.round(h * d)) {
      hole.width = Math.round(w * d);
      hole.height = Math.round(h * d);
      gl.viewport(0, 0, hole.width, hole.height);
    }
    // Where the painting puts it, once object-fit has had its way.
    const wide = Math.max(w, (h * 16) / 9);
    const x = innerWidth <= 600 ? 0.78 : 0.74;
    gl.uniform3f(at, (0.74 * wide - (wide - w) * x) * d, (h - (0.459 * wide * 9) / 16 + ((wide * 9) / 16 - h) / 2) * d, 0.053 * wide * d);
    gl.uniform1f(when, ms / 1000);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (!still.matches) requestAnimationFrame(turn);
  };
  new IntersectionObserver(([e]) => {
    near = e.isIntersecting;
    if (!on) requestAnimationFrame(turn);
  }).observe(hole);
  document.addEventListener("themed", () => on || requestAnimationFrame(turn));
  addEventListener("resize", () => still.matches && requestAnimationFrame(turn));
}

new IntersectionObserver(([e]) => document.body.classList.toggle("away", !e.isIntersecting)).observe(document.querySelector(".hero h1"));

const film = document.querySelector("video");
const roll = () => {
  film.parentElement.classList.add("playing");
  film.controls = true;
  film.play().catch(() => {});
};
document.getElementById("play").onclick = () => (roll(), film.focus());
document.getElementById("watch").onclick = roll;
film.onended = () => {
  film.controls = false;
  film.parentElement.classList.remove("playing");
  film.load();
};

// A list, and the file it is.
const tasks = document.getElementById("tasks");
const write = () => {
  tasks.lastElementChild.textContent = [...tasks.querySelectorAll("label")].map((l) => `- [${l.firstElementChild.checked ? "x" : " "}] ${l.textContent.trim()}`).join("\n");
};
tasks.onchange = write;
write();

// A picture, pulled by its corner from the middle, so it grows twice as fast as the hand moves.
const pic = document.querySelector(".pic");
const grip = pic.querySelector("button");
let wide = 260;
const size = (w) => {
  wide = Math.round(Math.min(400, Math.max(140, w)));
  pic.style.width = `${wide}px`;
  grip.setAttribute("aria-valuenow", wide);
  pic.nextElementSibling.textContent = `![Evening|${wide}](evening.png)`;
};
grip.onpointerdown = (e) => {
  const from = { x: e.clientX, w: pic.offsetWidth };
  grip.setPointerCapture(e.pointerId);
  grip.onpointermove = (m) => size(Math.min(from.w + (m.clientX - from.x) * 2, pic.parentElement.clientWidth - 48));
};
grip.onpointerup = grip.onpointercancel = () => (grip.onpointermove = null);
grip.onkeydown = (e) => {
  const by = { ArrowRight: 20, ArrowUp: 20, ArrowLeft: -20, ArrowDown: -20 }[e.key];
  if (by) e.preventDefault(), size(wide + by);
};
size(wide);

// Quick capture.
const jot = document.querySelector("#jot form");
const thought = jot.querySelector("textarea");
const said = jot.querySelector("output");
let back;
jot.onsubmit = (e) => {
  e.preventDefault();
  if (!thought.value.trim()) return thought.focus();
  thought.value = "";
  said.innerHTML = "Saved to <b>Inbox</b>";
  clearTimeout(back);
  back = setTimeout(() => (said.innerHTML = "Saves to <b>Inbox</b>"), 2200);
};
thought.onkeydown = (e) => {
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) e.preventDefault(), jot.requestSubmit();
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
