const $ = (q, from = document) => from.querySelector(q);
const $$ = (q, from = document) => [...from.querySelectorAll(q)];
const make = (tag, props = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...inside);
  return e;
};
const root = document.documentElement;
root.classList.add("js");
const calm = matchMedia("(prefers-reduced-motion: reduce)");

// The reader’s own system: its keys, and where its file is.
const agent = navigator.userAgent;
const system = /Windows/.test(agent) ? "windows" : /Mac|iPhone|iPad/.test(agent) ? "mac" : /Linux|X11/.test(agent) ? "linux" : "";
if (system && system !== "mac")
  for (const k of $$("kbd")) k.textContent = k.textContent.replace("⇧ ⌘", "Ctrl Shift").replace("⌘", "Ctrl").replace("⇧", "Shift").replace("⌫", "Backspace");
$(`[data-for="${system}"]`)?.classList.add("mine");

// In Settings or in Lua. The address remembers which, and a link to a part opens the way it belongs to.
const tabs = $$(".ways [role=tab]");
function way(name) {
  root.dataset.way = name;
  for (const t of tabs) {
    const on = t.getAttribute("aria-controls") === name;
    t.setAttribute("aria-selected", on);
    t.tabIndex = on ? 0 : -1;
    $(`#${t.getAttribute("aria-controls")}`).classList.toggle("shown", on);
  }
}
function follow() {
  const to = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
  const guide = to && to.closest(".guide");
  way(guide ? guide.id : root.dataset.way || "settings");
  if (to && !to.matches(".guide")) to.scrollIntoView({ behavior: "instant" });
}
tabs.forEach((t, i) => {
  t.onclick = () => {
    const name = t.getAttribute("aria-controls");
    way(name);
    history.replaceState(null, "", `#${name}`);
    const top = $(".ways").offsetTop;
    const stuck = $("header").offsetHeight + 60;
    if (scrollY > stuck) scrollTo({ top: stuck, behavior: "instant" });
  };
  t.onkeydown = (e) => {
    if (!["ArrowLeft", "ArrowRight"].includes(e.key)) return;
    const other = tabs[1 - i];
    other.click();
    other.focus();
  };
});
addEventListener("hashchange", follow);
follow();

// Which part is being read.
const parts = $$(".guide section");
let waiting = false;
const read = () => {
  waiting = false;
  for (const guide of $$(".guide.shown")) {
    const mine = parts.filter((p) => guide.contains(p));
    let now = mine.findLast((p) => p.getBoundingClientRect().top < innerHeight * 0.34) ?? mine[0];
    if ($("#list").getBoundingClientRect().top < innerHeight * 0.34) now = $("#list");
    for (const a of $$("aside a", guide)) a.classList.toggle("here", a.hash === `#${now.id}`);
  }
};
const soon = () => waiting || ((waiting = true), requestAnimationFrame(read));
addEventListener("scroll", soon, { passive: true });
new MutationObserver(soon).observe(root, { attributes: true });
read();

// The film plays while it can be seen.
for (const v of $$("video")) {
  if (calm.matches) v.controls = true;
  else new IntersectionObserver(([e]) => (e.isIntersecting ? v.play().catch(() => {}) : v.pause()), { threshold: 0.3 }).observe(v);
}

const copy = (text, el, back) => navigator.clipboard.writeText(text).then(() => "Copied", () => "Couldn’t copy").then((word) => {
  el.textContent = word;
  clearTimeout(el.later);
  el.later = setTimeout(() => (el.textContent = back), 1400);
});
// A little colour: notes, text and Hush’s own words.
for (const box of $$(".lua")) {
  const code = $("code", box);
  const text = code.textContent;
  code.replaceChildren(...text.split(/(--[^\n]*|"[^"\n]*"|\bhush(?:\.\w+)+)/).map((t) =>
    t.startsWith("--") ? make("s", { textContent: t }) : t.startsWith('"') ? make("q", { textContent: t }) : t.startsWith("hush.") ? make("b", { textContent: t }) : t));
  const b = make("button", { type: "button", textContent: "Copy" });
  b.onclick = () => copy(text, b, "Copy");
  box.append(b);
}

// Finding a command, by its name in either way.
const box = $(".asker input");
const items = $$(".set li").map((li) => ({ li, words: $("span", li).textContent, name: $("code", li).textContent }));
box.oninput = () => {
  const q = box.value.trim().toLowerCase();
  for (const { li, words, name } of items) {
    const at = words.toLowerCase().indexOf(q);
    const lua = root.dataset.way === "lua" && name.includes(q);
    li.hidden = at < 0 && !lua;
    $("span", li).replaceChildren(...(q && at >= 0 ? [words.slice(0, at), make("mark", { textContent: words.slice(at, at + q.length) }), words.slice(at + q.length)] : [words]));
  }
  for (const s of $$(".set")) s.hidden = !$("li:not([hidden])", s);
  $(".none").hidden = items.some((i) => !i.li.hidden);
};
box.onkeydown = (e) => {
  if (e.key !== "Escape") return;
  box.value = "";
  box.oninput();
  box.blur();
};
addEventListener("keydown", (e) => {
  if (e.key !== "/" || e.metaKey || e.ctrlKey || e.altKey || e.target.closest("input")) return;
  e.preventDefault();
  box.focus();
});
for (const { li, name } of items) li.onclick = () => root.dataset.way === "lua" && copy(name, $("code", li), name);

fetch("https://api.github.com/repos/saral-gupta7/hush").then((r) => (r.ok ? r.json() : Promise.reject())).then(({ stargazers_count: n }) => {
  if (!n) return;
  $("[data-stars]").textContent = n.toLocaleString("en-US");
  $("[data-stars]").hidden = false;
}).catch(() => {});
