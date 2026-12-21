// Theme preview: one screenshot, swapped from the swatches.
const shown = ["fuji-dusk", "sumi", "aizome", "momiji", "yozakura", "tokyo-night", "fuji-dawn", "washi"];
const list = document.querySelector(".swatches");
const shot = document.querySelector("#theme-shot");
const caption = document.querySelector("#theme-name");

function select(button, theme) {
  for (const b of list.children) {
    const on = b === button;
    b.setAttribute("aria-selected", on);
    b.tabIndex = on ? 0 : -1;
  }
  const next = new Image();
  next.src = `shots/theme-${theme.id}.webp`;
  shot.style.opacity = 0.35;
  const show = () => {
    if (button.getAttribute("aria-selected") !== "true") return;
    shot.src = next.src;
    shot.alt = `A note in the ${theme.name} theme`;
    caption.textContent = theme.name;
    shot.style.opacity = 1;
  };
  next.decode().then(show, show);
}

fetch("themes.json")
  .then((r) => r.json())
  .then((all) => {
    for (const id of shown) {
      const theme = all.find((t) => t.id === id);
      if (!theme) continue;
      const [bg, , ink, , , accent, match] = theme.colors;
      const b = document.createElement("button");
      b.type = "button";
      b.role = "tab";
      b.setAttribute("aria-controls", "theme-panel");
      b.style.background = bg;
      b.style.color = ink;
      const name = document.createElement("span");
      name.textContent = theme.name;
      const dots = document.createElement("span");
      for (const c of [accent, match]) {
        const dot = document.createElement("i");
        dot.style.background = c;
        dots.append(dot);
      }
      b.append(name, dots);
      b.onclick = () => select(b, theme);
      list.append(b);
    }
    const first = list.firstElementChild;
    for (const b of list.children) {
      b.setAttribute("aria-selected", b === first);
      b.tabIndex = b === first ? 0 : -1;
    }
  });

list.addEventListener("keydown", (e) => {
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (!step) return;
  e.preventDefault();
  const tabs = [...list.children];
  const next = tabs[(tabs.indexOf(document.activeElement) + step + tabs.length) % tabs.length];
  next.focus();
  next.click();
});
