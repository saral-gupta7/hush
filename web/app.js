// Small enhancements: frosted nav on scroll, reveals, the theme stage and a `?` shortcut.
(() => {
  document.documentElement.classList.remove("no-js");
  const $ = (s, el = document) => el.querySelector(s);

  const nav = $(".nav");
  const onScroll = () => nav.classList.toggle("scrolled", scrollY > 24);
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  // One entrance per block, staggered within a row.
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add("in");
        io.unobserve(e.target);
      }
    },
    { rootMargin: "0px 0px -8% 0px", threshold: 0.08 },
  );
  document.querySelectorAll(".reveal").forEach((el) => {
    const siblings = [...el.parentElement.children].filter((c) => c.classList.contains("reveal"));
    el.style.setProperty("--delay", `${Math.min(siblings.indexOf(el), 5) * 60}ms`);
    io.observe(el);
  });

  // Theme stage: real screenshots of the app in six palettes.
  const shown = ["fuji-dusk", "fuji-dawn", "tokyo-night", "rose-pine", "kanagawa", "everforest", "catppuccin-latte"];
  const tabs = $(".tabs");
  const img = $("#theme-shot");
  const swatches = $(".swatches");
  fetch("themes.json")
    .then((r) => r.json())
    .then((themes) => {
      const byId = Object.fromEntries(themes.map((t) => [t.id, t]));
      for (const t of themes) {
        const s = document.createElement("span");
        s.title = t.name;
        s.style.background = t.colors[0];
        s.style.setProperty("--c", t.colors[5]);
        swatches.append(s);
      }
      shown.forEach((id, i) => {
        const t = byId[id];
        const b = document.createElement("button");
        b.className = "tab";
        b.role = "tab";
        b.type = "button";
        b.dataset.id = id;
        b.setAttribute("aria-selected", String(i === 0));
        b.tabIndex = i === 0 ? 0 : -1;
        b.innerHTML = `<span class="chip" style="background:${t.colors[0]};outline:2px solid ${t.colors[5]};outline-offset:-5px"></span>${t.name}`;
        tabs.append(b);
        // Warm the cache so switching is instant.
        new Image().src = `shots/theme-${id}.webp`;
      });
      const select = (b, focus) => {
        if (b.getAttribute("aria-selected") === "true") return;
        tabs.querySelectorAll(".tab").forEach((x) => {
          x.setAttribute("aria-selected", String(x === b));
          x.tabIndex = x === b ? 0 : -1;
        });
        if (focus) b.focus();
        const id = b.dataset.id;
        img.classList.add("swap");
        setTimeout(() => {
          img.src = `shots/theme-${id}.webp`;
          img.alt = `Hush in the ${byId[id].name} theme`;
          img.decode().finally(() => img.classList.remove("swap"));
        }, 140);
      };
      tabs.addEventListener("click", (e) => {
        const b = e.target.closest(".tab");
        if (b) select(b, false);
      });
      tabs.addEventListener("keydown", (e) => {
        const list = [...tabs.querySelectorAll(".tab")];
        const i = list.indexOf(document.activeElement);
        const d = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 1, ArrowUp: -1 }[e.key];
        if (d && i >= 0) {
          e.preventDefault();
          select(list[(i + d + list.length) % list.length], true);
        }
      });
    })
    .catch(() => {});

  // `?` jumps to the shortcuts, as it does in the app.
  addEventListener("keydown", (e) => {
    if (e.key !== "?" || e.metaKey || e.ctrlKey) return;
    if (e.target.closest("input, textarea, [contenteditable]")) return;
    $("#keys").scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  });
})();
