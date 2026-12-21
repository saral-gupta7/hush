import { HUSH_THEMES } from "./themes.js";

const DEMO_NOTES = [
  {
    id: "welcome",
    title: "Welcome to Hush",
    time: "now",
    excerpt: "A calm, native macOS space for your plain Markdown notes.",
    words: 114,
    html: `
      <h1><span class="md-syntax"># </span>Welcome to Hush</h1>
      <p>A calm, native macOS space for your plain Markdown notes. Everything here lives as ordinary <code>.md</code> files in your folder — fast, quiet, and yours forever.</p>
      <h2><span class="md-syntax">## </span>Designed for focus</h2>
      <ul class="check-list">
        <li class="check-item done" data-check="0">
          <span class="check-box">✓</span>
          <span class="check-text"><strong>Live-styled Markdown</strong> — syntax fades out while you read and reveals on your active line</span>
        </li>
        <li class="check-item done" data-check="1">
          <span class="check-box">✓</span>
          <span class="check-text"><strong>Native Vim mode</strong> — reads your <code>~/.config/nvim</code> keymaps automatically</span>
        </li>
        <li class="check-item" data-check="2">
          <span class="check-box"></span>
          <span class="check-text">Click this checkbox or press <strong>⌘K</strong> to try the instant switcher</span>
        </li>
      </ul>
      <blockquote class="editor-quote">Simplicity is about subtracting the obvious and adding the meaningful.</blockquote>
      <pre class="editor-code"><span class="code-lang">swift</span><code><span class="tok-kw">struct</span> <span class="tok-type">Sanctuary</span> {
    <span class="tok-kw">let</span> distraction = <span class="tok-fn">0</span>
    <span class="tok-kw">let</span> format = <span class="tok-str">"plain-markdown"</span>
}</code></pre>
    `
  },
  {
    id: "vim",
    title: "Shortcuts & Vim",
    time: "4m",
    excerpt: "Synced automatically with ~/.config/nvim — jk to escape, <leader>mr to read.",
    words: 92,
    html: `
      <h1><span class="md-syntax"># </span>Shortcuts &amp; Vim</h1>
      <p>Your hands never leave the home row. Hush speaks native Vim motions, operators, text objects, and reads your Neovim Lua config at startup.</p>
      <h2><span class="md-syntax">## </span>Imported from your Neovim</h2>
      <ul class="check-list">
        <li class="check-item done" data-check="3">
          <span class="check-box">✓</span>
          <span class="check-text"><code>jk</code> in Insert mode escapes immediately to Normal mode</span>
        </li>
        <li class="check-item done" data-check="4">
          <span class="check-box">✓</span>
          <span class="check-text"><code>&lt;leader&gt;mr</code> freezes Markdown rendering for Reading Mode</span>
        </li>
        <li class="check-item" data-check="5">
          <span class="check-box"></span>
          <span class="check-text">Press <code>⌘⇧Space</code> anywhere on macOS to append to <code>Inbox.md</code></span>
        </li>
      </ul>
      <pre class="editor-code"><span class="code-lang">lua</span><code><span class="tok-comment">-- Detected from lua/config/keymaps.lua</span>
<span class="tok-kw">keymap.set</span>(<span class="tok-str">"i"</span>, <span class="tok-str">"jk"</span>, <span class="tok-str">"&lt;Esc&gt;"</span>)
<span class="tok-kw">keymap.set</span>(<span class="tok-str">"n"</span>, <span class="tok-str">"cw"</span>, <span class="tok-str">"yiw"</span>)</code></pre>
    `
  },
  {
    id: "reading",
    title: "Evening Journal",
    time: "2h",
    excerpt: "Quiet notes on minimalism, tactile software, and tools that stay out of the way.",
    words: 78,
    html: `
      <h1><span class="md-syntax"># </span>Evening Journal</h1>
      <p>The best writing software feels like a clean sheet of paper in soft morning light. No plugin graphs, no spinning Electron tabs, no chrome competing with your thoughts.</p>
      <blockquote class="editor-quote">Good software disappears the moment you start thinking.</blockquote>
      <h2><span class="md-syntax">## </span>Tomorrow</h2>
      <ul class="check-list">
        <li class="check-item" data-check="6">
          <span class="check-box"></span>
          <span class="check-text">Morning walk before opening the laptop</span>
        </li>
        <li class="check-item" data-check="7">
          <span class="check-box"></span>
          <span class="check-text">Draft architecture notes in Hush Ink</span>
        </li>
      </ul>
    `
  }
];

let currentThemeIndex = 0;
let activeNoteId = "welcome";
let activeFilter = "all";
let isReadingMode = false;
let isInsertMode = false;
let toastTimer = null;

// Elements
const appWindow = document.getElementById("app-window");
const appSidebar = document.getElementById("app-sidebar");
const noteListEl = document.getElementById("demo-note-list");
const editorEl = document.getElementById("demo-editor");
const breadcrumbEl = document.getElementById("demo-breadcrumb");
const wordCountEl = document.getElementById("demo-word-count");
const saveDotEl = document.getElementById("demo-save-dot");
const sidebarFilterEl = document.getElementById("sidebar-filter");
const vimBadgeEl = document.getElementById("demo-vim-badge");
const vimModeTextEl = document.getElementById("demo-vim-mode");
const readingBtnEl = document.getElementById("demo-reading-btn");
const readingPillEl = document.getElementById("demo-reading-pill");
const themeGridEl = document.getElementById("theme-grid");
const paletteBackdropEl = document.getElementById("demo-palette");
const paletteInputEl = document.getElementById("palette-input");
const paletteResultsEl = document.getElementById("palette-results");
const toastEl = document.getElementById("site-toast");

function applyTheme(theme, silent = false) {
  const root = document.documentElement.style;
  root.setProperty("--canvas", theme.canvas);
  root.setProperty("--sidebar", theme.sidebar);
  root.setProperty("--elevated", theme.elevated);
  root.setProperty("--surface", theme.surface);
  root.setProperty("--border", theme.border);
  root.setProperty("--text-primary", theme.textPrimary);
  root.setProperty("--text-secondary", theme.textSecondary);
  root.setProperty("--text-muted", theme.textMuted);
  root.setProperty("--accent", theme.accent);
  root.setProperty("--accent-soft", theme.accentSoft);
  root.setProperty("--heading", theme.heading);
  root.setProperty("--quote-bar", theme.quoteBar);
  root.setProperty("--checkbox-done", theme.checkboxDone);
  root.setProperty("--code-bg", theme.codeBg);
  root.setProperty("--code-border", theme.codeBorder);
  root.setProperty("--code-keyword", theme.codeKeyword);
  root.setProperty("--code-string", theme.codeString);
  root.setProperty("--code-type", theme.codeType);
  root.setProperty("--code-function", theme.codeFunction);
  root.setProperty("--vim-normal", theme.vimNormal);
  root.setProperty("--vim-insert", theme.vimInsert);

  currentThemeIndex = HUSH_THEMES.findIndex((t) => t.id === theme.id);
  document.getElementById("nav-theme-name").textContent = theme.name;
  document.getElementById("demo-theme-label").textContent = theme.name;
  renderThemeGrid();
  if (!silent) showToast(`Theme: ${theme.name}`);
}

function showToast(message) {
  clearTimeout(toastTimer);
  toastEl.textContent = message;
  toastEl.classList.remove("hidden");
  toastTimer = setTimeout(() => {
    toastEl.classList.add("hidden");
  }, 1900);
}

function pulseSave() {
  saveDotEl.classList.add("pulse");
  setTimeout(() => saveDotEl.classList.remove("pulse"), 240);
}

function renderNotes(query = "") {
  const q = query.trim().toLowerCase();
  const filtered = q
    ? DEMO_NOTES.filter(
        (n) => n.title.toLowerCase().includes(q) || n.excerpt.toLowerCase().includes(q)
      )
    : DEMO_NOTES;

  noteListEl.innerHTML = filtered
    .map(
      (note) => `
      <button class="note-row ${note.id === activeNoteId ? "active" : ""}" data-note-id="${note.id}" type="button">
        <div class="note-row-top">
          <span class="note-row-title">${note.title}</span>
          <span class="note-row-time">${note.time}</span>
        </div>
        <div class="note-row-excerpt">${note.excerpt}</div>
      </button>
    `
    )
    .join("");

  noteListEl.querySelectorAll(".note-row").forEach((btn) => {
    btn.addEventListener("click", () => {
      selectNote(btn.dataset.noteId);
    });
  });
}

function selectNote(id) {
  const note = DEMO_NOTES.find((n) => n.id === id);
  if (!note) return;
  activeNoteId = note.id;
  breadcrumbEl.textContent = note.title;
  editorEl.innerHTML = note.html;
  wordCountEl.textContent = `${note.words} words · 1 min`;
  renderNotes(sidebarFilterEl.value);

  editorEl.querySelectorAll(".check-item").forEach((item) => {
    item.addEventListener("click", () => {
      const done = item.classList.toggle("done");
      item.querySelector(".check-box").textContent = done ? "✓" : "";
      pulseSave();
      showToast(done ? "Completed task" : "Unchecked task");
    });
  });
}

function renderThemeGrid() {
  const list =
    activeFilter === "all"
      ? HUSH_THEMES
      : HUSH_THEMES.filter((t) => t.appearance === activeFilter);
  const currentId = HUSH_THEMES[currentThemeIndex].id;

  themeGridEl.innerHTML = list
    .map(
      (t) => `
      <button class="theme-card ${t.id === currentId ? "active" : ""}" data-theme-id="${t.id}" type="button">
        <div class="theme-preview">
          <div class="tp-side" style="background:${t.sidebar}">
            <div class="tp-bar" style="width:72%;background:${t.accent}"></div>
            <div class="tp-bar" style="width:60%;background:${t.textMuted};opacity:.5"></div>
            <div class="tp-bar" style="width:45%;background:${t.textMuted};opacity:.35"></div>
          </div>
          <div class="tp-main" style="background:${t.canvas}">
            <div class="tp-bar" style="width:55%;height:5px;background:${t.heading}"></div>
            <div class="tp-bar" style="width:82%;background:${t.textPrimary};opacity:.7"></div>
            <div class="tp-bar" style="width:66%;background:${t.textSecondary};opacity:.55"></div>
            <div class="tp-code" style="background:${t.codeBg}">
              <div class="tp-bar" style="width:20%;background:${t.codeKeyword}"></div>
              <div class="tp-bar" style="width:32%;background:${t.codeString}"></div>
              <div class="tp-bar" style="width:18%;background:${t.codeFunction}"></div>
            </div>
          </div>
        </div>
        <div class="theme-card-meta">
          <div>
            <div class="theme-card-name">${t.name}</div>
            <div class="theme-card-sub">${t.subtitle}</div>
          </div>
          <div class="theme-swatches">
            <span style="background:${t.canvas}"></span>
            <span style="background:${t.accent}"></span>
            <span style="background:${t.codeKeyword}"></span>
          </div>
        </div>
      </button>
    `
    )
    .join("");

  themeGridEl.querySelectorAll(".theme-card").forEach((card) => {
    card.addEventListener("click", () => {
      const theme = HUSH_THEMES.find((t) => t.id === card.dataset.themeId);
      if (theme) applyTheme(theme);
    });
  });
}

function openPalette() {
  paletteBackdropEl.classList.remove("hidden");
  paletteInputEl.value = "";
  renderPaletteResults("");
  setTimeout(() => paletteInputEl.focus(), 20);
}

function closePalette() {
  paletteBackdropEl.classList.add("hidden");
}

function renderPaletteResults(query) {
  const q = query.trim().toLowerCase();
  const items = [
    ...DEMO_NOTES.map((n) => ({
      label: n.title,
      sub: "Note",
      action: () => selectNote(n.id)
    })),
    ...HUSH_THEMES.slice(0, 8).map((t) => ({
      label: `Theme: ${t.name}`,
      sub: t.subtitle,
      action: () => applyTheme(t)
    })),
    {
      label: isReadingMode ? "Disable Reading Mode" : "Enable Reading Mode",
      sub: "<leader>mr",
      action: () => toggleReadingMode()
    }
  ].filter((item) => !q || item.label.toLowerCase().includes(q) || item.sub.toLowerCase().includes(q));

  paletteResultsEl.innerHTML = items
    .slice(0, 8)
    .map(
      (item, i) => `
      <button class="palette-item ${i === 0 ? "selected" : ""}" data-idx="${i}" type="button">
        <span>${item.label}</span>
        <span class="palette-item-sub">${item.sub}</span>
      </button>
    `
    )
    .join("");

  paletteResultsEl.querySelectorAll(".palette-item").forEach((btn, i) => {
    btn.addEventListener("click", () => {
      items[i].action();
      closePalette();
    });
  });
}

function toggleReadingMode() {
  isReadingMode = !isReadingMode;
  readingBtnEl.classList.toggle("active", isReadingMode);
  readingPillEl.classList.toggle("hidden", !isReadingMode);
  if (isReadingMode) {
    isInsertMode = false;
    syncVimUI();
  }
  showToast(isReadingMode ? "Reading Mode on (<leader>mr)" : "Reading Mode off");
}

function syncVimUI() {
  vimBadgeEl.classList.toggle("insert", isInsertMode);
  vimModeTextEl.textContent = isInsertMode ? "INSERT" : "NORMAL";
  appWindow.classList.toggle("insert-reveal", isInsertMode && !isReadingMode);
}

// Event Listeners
document.getElementById("nav-theme-cycle").addEventListener("click", () => {
  const next = HUSH_THEMES[(currentThemeIndex + 1) % HUSH_THEMES.length];
  applyTheme(next);
});

document.getElementById("demo-theme-btn").addEventListener("click", () => {
  const next = HUSH_THEMES[(currentThemeIndex + 1) % HUSH_THEMES.length];
  applyTheme(next);
});

document.getElementById("toggle-sidebar-btn").addEventListener("click", () => {
  appSidebar.classList.toggle("collapsed");
});

document.getElementById("demo-jump-btn").addEventListener("click", openPalette);
document.getElementById("open-palette-btn").addEventListener("click", () => {
  appWindow.scrollIntoView({ behavior: "smooth", block: "center" });
  setTimeout(openPalette, 280);
});

readingBtnEl.addEventListener("click", toggleReadingMode);

vimBadgeEl.addEventListener("click", () => {
  if (isReadingMode) toggleReadingMode();
  isInsertMode = !isInsertMode;
  syncVimUI();
  showToast(isInsertMode ? "INSERT mode — syntax revealed" : "NORMAL mode — syntax concealed");
});

document.getElementById("demo-new-note").addEventListener("click", () => {
  const nextIdx = (DEMO_NOTES.findIndex((n) => n.id === activeNoteId) + 1) % DEMO_NOTES.length;
  selectNote(DEMO_NOTES[nextIdx].id);
  pulseSave();
});

sidebarFilterEl.addEventListener("input", (e) => renderNotes(e.target.value));
paletteInputEl.addEventListener("input", (e) => renderPaletteResults(e.target.value));
paletteBackdropEl.addEventListener("click", (e) => {
  if (e.target === paletteBackdropEl) closePalette();
});

document.querySelectorAll(".filter-pill").forEach((pill) => {
  pill.addEventListener("click", () => {
    document.querySelectorAll(".filter-pill").forEach((p) => p.classList.remove("active"));
    pill.classList.add("active");
    activeFilter = pill.dataset.filter;
    renderThemeGrid();
  });
});

document.getElementById("copy-install-btn").addEventListener("click", async () => {
  const text = document.getElementById("install-cmd").textContent;
  try {
    await navigator.clipboard.writeText(text);
    showToast("Install command copied");
  } catch {
    showToast("Copied");
  }
});

// Global Cmd+K / Esc shortcuts on landing page
window.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (paletteBackdropEl.classList.contains("hidden")) {
      openPalette();
    } else {
      closePalette();
    }
  } else if (e.key === "Escape" && !paletteBackdropEl.classList.contains("hidden")) {
    closePalette();
  }
});

// Initialize
applyTheme(HUSH_THEMES[0], true);
selectNote("welcome");
syncVimUI();
