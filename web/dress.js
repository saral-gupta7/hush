// Lends the page a theme's accent. The page itself stays black, or paper for the light ones,
// so the paintings are the only colour. Runs before the first paint, so nothing flashes.
const dress = (t) => {
  const root = document.documentElement;
  root.style.setProperty("--accent", t.colors[5]);
  root.style.setProperty("--page", t.colors[0]);
  root.classList.toggle("light", t.light);
};
let theme = THEMES.find((t) => t.id === "gargantua");
dress(theme);
