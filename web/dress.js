// Puts the page in a theme's colours. Runs before the first paint, so nothing flashes.
const dress = (t) => {
  const root = document.documentElement;
  ["bg", "panel", "ink", "body", "soft", "accent"].forEach((k, i) => root.style.setProperty(`--${k}`, t.colors[i]));
  root.style.setProperty("--sky", t.sky);
  root.style.colorScheme = t.light ? "light" : "dark";
  root.dataset.theme = t.id;
};
let theme = THEMES.find((t) => t.id === (matchMedia("(prefers-color-scheme: light)").matches ? "flowers" : "comet"));
dress(theme);
