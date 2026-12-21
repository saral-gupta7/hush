const $ = (s) => document.querySelector(s);
const icons = {
  split:
    '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M13 4v16"/><path d="M16 8h2m-2 3h2" stroke-width="1.2"/>',
  folder:
    '<path d="M3 7a2 2 0 0 1 2-2h5l2.5 3H19a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>',
  note: '<path d="M5 5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v11l-5 5H7a2 2 0 0 1-2-2Z"/><path d="M14 21v-4a1 1 0 0 1 1-1h4M9 8h6m-6 4h4"/>',
  Travel: '<path d="m3 19 7-14 4 8 3-5 5 11H3ZM8 10l2 2 2-2"/>',
  Work: '<path d="m8 6-6 6 6 6m8 0 6-6-6-6M14 4l-4 16"/>',
  Reading: '<path d="M12 6Q8 3 2 5v14q6-2 10 1 4-3 10-1V5q-6-2-10 1v14"/>',
  Journal:
    '<rect x="5" y="3" width="15" height="18" rx="2"/><path d="M3 8h4m-4 4h4m-4 4h4m4-9h5"/>',
  search: '<circle cx="10.5" cy="10.5" r="7.5"/><path d="m16 16 5 5"/>',
  pen: '<path d="M12 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-6M10 14l1-4L19 2q1-1 2.5.5t.5 2.5l-8 8Z"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  back: '<path d="m14 5-7 7 7 7"/>',
  pin: '<g transform="rotate(35 12 12)"><path d="M6 3h12m-10 0v7l-3 3v2h14v-2l-3-3V3M12 15v7"/></g>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 1v2m0 18v2M1 12h2m18 0h2M4 4l1.5 1.5m13 13L20 20M4 20l1.5-1.5m13-13L20 4"/>',
  moon: '<path d="M21 14a9.5 9.5 0 1 1-11-11 8.5 8.5 0 0 0 11 11Z"/>',
};
const icon = (id) =>
  '<svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" fill="none">' +
  icons[id] +
  "</svg>";
const notes = [
  [
    "Kyoto after dark",
    "Travel",
    "10:42 PM",
    "Today",
    1,
    "We crossed the Kamo just as the lanterns came on. The river turned into a long ribbon of broken orange light.",
    "## Tomorrow morning",
    "Take the first train to Inari. Walk past the last gate before the shops open.",
  ],
  [
    "Designing for silence",
    "Work",
    "8:20 PM",
    "Today",
    0,
    "The most useful thing we took out of the editor was the line that followed the cursor.",
    "## Next pass",
    "Keep search one keystroke away. Let the page stay still.",
  ],
  [
    "Tokyo listening bars",
    "Travel",
    "5:12 PM",
    "Today",
    0,
    "The place above the record shop in Kichijōji seats eight. Get there just before six.",
    "## On the turntable",
    "Hiroshi Yoshimura, Music for Nine Post Cards.",
  ],
  [
    "The art of noticing",
    "Reading",
    "4:30 PM",
    "Today",
    0,
    "Draw the same street corner every day for a week. Write down the first detail that changed.",
  ],
  [
    "Keyboard shortcuts",
    "Work",
    "11:35 AM",
    "Today",
    0,
    "⌘K   Open the finder",
    "⌃N   Next match",
    "⌃P   Previous match",
    "⌘P   Pin a note",
  ],
  [
    "The first ferry",
    "Journal",
    "9:42 AM",
    "Today",
    1,
    "At six the ticket office was still closed. A man in a blue coat was sweeping the steps, working his way down to the water.",
    "We bought two coffees and watched the lights go out on the far shore.",
    "## On the crossing",
    "Halfway across, the fog lifted just enough to see the hills. For a few minutes we could see both shores at once.",
  ],
  [
    "Books to come back to",
    "Reading",
    "Dec 18",
    "Last week",
    1,
    "The Summer Book, Tove Jansson. Read it again by the sea.",
    "The Peregrine, J. A. Baker. Look for the passage about the afternoon sky.",
  ],
  [
    "Kyoto on foot",
    "Travel",
    "8:15 AM",
    "Today",
    0,
    "Start at the river and follow the canal up to the old aqueduct.",
    "## Before breakfast",
    "Coffee at the corner shop. Pick up film on the way back.",
  ],
  [
    "What makes a good editor?",
    "Work",
    "7:30 AM",
    "Today",
    0,
    "The cursor should be the easiest thing to find on the page.",
    "## Small details",
    "Keep my place when I switch notes. Keep the text still as I type.",
  ],
  [
    "Morning pages",
    "Journal",
    "6:12 AM",
    "Today",
    0,
    "Rain on the balcony, half a pot of tea, the first quiet hour.",
    "I left the windows open and put the kettle back on.",
  ],
  [
    "Studio field recordings",
    "Work",
    "Dec 20",
    "Yesterday",
    0,
    "Layer the gulls over the low hum of the cabin.",
    "Leave a long pause before the bell.",
  ],
  [
    "A longer way home",
    "Journal",
    "Dec 20",
    "Yesterday",
    0,
    "I took the path through the pines instead of the road.",
  ],
  [
    "Winter reading list",
    "Reading",
    "Dec 19",
    "Last week",
    0,
    "A collection of small books for long train journeys.",
    "## Essays",
    "The Book of Tea, Kakuzō Okakura.",
  ],
  [
    "Packing for the hills",
    "Travel",
    "Dec 17",
    "Last week",
    0,
    "Notebook, camera, extra batteries, wool socks.",
  ],
  [
    "Friday review",
    "Work",
    "Dec 16",
    "Last week",
    0,
    "Try a smaller version of the search field in the next prototype.",
  ],
  [
    "Contact sheets",
    "Work",
    "Dec 15",
    "Last week",
    0,
    "Print frames 8, 14 and 21 from the last roll.",
  ],
  [
    "The old tea shop",
    "Travel",
    "Dec 12",
    "Earlier",
    0,
    "Three wooden tables and a radio behind the counter.",
  ],
  [
    "On keeping a notebook",
    "Reading",
    "Dec 8",
    "Earlier",
    0,
    "Joan Didion on remembering the person we used to be.",
  ],
  [
    "Evening walk",
    "Journal",
    "Nov 24",
    "Earlier",
    0,
    "The hills were a different shade of green after the storm.",
  ],
  [
    "Sunday breakfast",
    "Journal",
    "Nov 18",
    "Earlier",
    0,
    "Pears, cardamom, buckwheat pancakes and salted butter.",
  ],
  [
    "Notes from the coast",
    "Travel",
    "Nov 1",
    "Earlier",
    0,
    "The last bus leaves the harbor at five.",
  ],
].map(([title, folder, date, group, pin, ...lines]) => ({
  title,
  folder,
  date,
  group,
  pin,
  lines,
}));
let view = "all",
  active = notes[0],
  selected = -1,
  results = [],
  prev = "all",
  lastScroll = 0;
const scrollArea = $("#scroll"),
  input = $("input"),
  folders = $("#folders"),
  lib = $("#library");
$("#angle").innerHTML = icon("down");
$("#find").insertAdjacentHTML("afterbegin", icon("search"));
for (let f of ["All folders", ...new Set(notes.map((n) => n.folder).sort())])
  folders.add(new Option(f, f));
folders.onchange = () => {
  selected = -1;
  render();
  scrollArea.scrollTop = 0;
};
function fuzzy(n, q) {
  if (!q) return { rank: 0, hits: [] };
  const chars = Array.from(n.title.toLowerCase()),
    term = Array.from(q);
  let best = null;
  for (let i = 0; i < chars.length; i++) {
    if (chars[i] !== term[0]) continue;
    let hits = [i],
      k = i;
    for (const ch of term.slice(1)) {
      k = chars.indexOf(ch, k + 1);
      if (k < 0) break;
      hits.push(k);
    }
    if (hits.length !== term.length) continue;
    let rank =
      (k - i + 1 - hits.length) * 2 +
      i * 0.35 +
      (i && chars[i - 1] !== " " ? 6 : 0);
    if (!best || rank < best.rank) best = { hits, rank };
  }
  return (
    best ||
    (n.lines.join(" ").toLowerCase().includes(q) ||
    n.folder.toLowerCase().includes(q)
      ? { hits: [], rank: 500 }
      : null)
  );
}
function render() {
  let q = view === "finder" ? input.value.trim().toLowerCase() : "";
  let rows = notes
    .filter(
      (n) =>
        view === "finder" ||
        folders.selectedIndex === 0 ||
        n.folder === folders.value,
    )
    .map((n) => ({ n, m: fuzzy(n, q) }))
    .filter((x) => x.m);
  if (view === "finder") {
    fill(
      rows.sort((a, b) => a.m.rank - b.m.rank),
      q,
    );
    return;
  }
  $("#total").textContent =
    rows.length + " note" + (rows.length === 1 ? "" : "s");
  $("#folder").textContent = folders.value;
  lib.replaceChildren();
  results = [];
  let groups =
    view === "finder"
      ? ["Matches"]
      : ["Pinned", "Today", "Yesterday", "Last week", "Earlier"];
  for (let group of groups) {
    let list =
      view === "finder"
        ? rows.sort((a, b) => a.m.rank - b.m.rank)
        : rows.filter(({ n }) => (n.pin ? "Pinned" : n.group) === group);
    if (!list.length) continue;
    let label = document.createElement("div");
    label.className = "group";
    label.innerHTML =
      (group === "Pinned" ? icon("pin") : "") +
      (view === "finder"
        ? q
          ? list.length + (list.length === 1 ? " match" : " matches")
          : "All notes"
        : group);
    lib.append(label);
    for (let { n, m } of list) {
      let index = results.push(n) - 1;
      let b = document.createElement("button");
      b.className = "note";
      b.innerHTML = "<div><strong></strong><small></small></div><time></time>";
      let title = b.querySelector("strong");
      [...(n.title || "Untitled")].forEach((ch, i) => {
        if (m.hits.includes(i)) {
          let u = document.createElement("mark");
          u.textContent = ch;
          title.append(u);
        } else title.append(ch);
      });
      b.querySelector("small").textContent =
        (view === "finder" ? n.folder + "  ·  " : "") +
        (n.lines.find((s) => s.trim()) || "Empty note");
      b.querySelector("time").textContent = n.date;
      b.onclick = () => show("editor", n);
      lib.append(b);
    }
  }
  if (!results.length)
    lib.innerHTML =
      '<div class="empty">No matches. Try fewer letters or a different phrase.</div>';
  highlight(false);
}
function highlight(move = true) {
  if (view === "finder") {
    peek(move);
    return;
  }
  lib.querySelectorAll(".note").forEach((b, i) => {
    b.classList.toggle("selected", i === selected);
    if (move && i === selected) b.scrollIntoView({ block: "nearest" });
  });
}
function toolbar() {
  let editing = view === "editor";
  $("#top").innerHTML =
    '<div class="lights"></div>' +
    (view === "all"
      ? ""
      : '<button class="back" aria-label="All notes" title="All notes (⌘⇧A)">' +
        icon("back") +
        "All notes</button>") +
    '<button class="search" aria-label="Find notes" title="Find notes (⌘K)">' +
    icon("search") +
    "<span>⌘K</span></button>" +
    (editing
      ? '<button id="pin" aria-label="Pin note">' + icon("pin") + "</button>"
      : "") +
    '<button class="write" aria-label="New note" title="New note (⌘N)">' +
    icon("pen") +
    "</button>";
  if ($(".back")) $(".back").onclick = () => show("all");
  $(".search").onclick = () =>
    view === "finder" ? input.focus() : show("finder");
  $(".write").onclick = addNote;
  if (editing) {
    let b = $("#pin");
    b.classList.toggle("pinned", !!active.pin);
    b.title = active.pin ? "Unpin note" : "Pin note";
    b.setAttribute("aria-pressed", !!active.pin);
    b.onclick = () => {
      active.pin = !active.pin;
      toolbar();
    };
  }
}
function addNote() {
  let n = {
    title: "",
    lines: [],
    date: "Now",
    group: "Today",
    folder: folders.selectedIndex ? folders.value : "Journal",
    pin: 0,
  };
  notes.unshift(n);
  lastScroll = 0;
  show("editor", n);
  $("article h1").focus();
}
function count() {
  let k = (
    ($("article h1").innerText + " " + $("#body").innerText).match(/\S+/g) || []
  ).length;
  $("#words").textContent = k + " word" + (k === 1 ? "" : "s");
}
function paragraph(s) {
  let h = s.startsWith("## "),
    el = document.createElement(h ? "h2" : "p");
  el.textContent = h ? s.slice(3) : s;
  return el;
}
let savedRange = null,
  savedTop = 0,
  savedEl = null;
function show(next, n = active) {
  let restore =
    view === "finder" && prev === "editor" && next === "editor" && n === active;
  if (next === "finder" && view === "editor") {
    savedTop = scrollArea.scrollTop;
    let s = getSelection();
    savedRange =
      s.rangeCount && $("article").contains(s.anchorNode)
        ? s.getRangeAt(0).cloneRange()
        : null;
    savedEl = savedRange
      ? s.anchorNode.parentElement.closest("[contenteditable]")
      : null;
  }
  if (view === "all") lastScroll = scrollArea.scrollTop;
  if (next === "finder" && view !== "finder") prev = view;
  active = n;
  view = next;
  toolbar();
  for (let id of ["all", "editor", "finder"])
    $("#" + id).setAttribute("aria-pressed", view === id);
  $("#intro").hidden = view !== "all";
  $("#scene").hidden = view !== "finder";
  $("#top").inert = scrollArea.inert = view === "finder";
  lib.hidden = view !== "all";
  $("article").hidden = $("footer").hidden = view !== "editor";
  selected = view === "finder" ? 0 : -1;
  if (restore) {
    if (savedRange) {
      savedEl?.focus({ preventScroll: true });
      getSelection().removeAllRanges();
      getSelection().addRange(savedRange);
    }
  } else if (view === "editor") {
    $("article h1").textContent = active.title;
    $("#body").replaceChildren(...active.lines.map(paragraph));
    count();
  } else {
    input.value = "";
    render();
    if (view === "finder") {
      if (ready) input.focus({ preventScroll: true });
      $("#matches").scrollTop = 0;
    }
  }
  scrollArea.scrollTop = restore ? savedTop : view === "all" ? lastScroll : 0;
  shade();
}
function shade() {
  $("#top").classList.toggle("solid", scrollArea.scrollTop > 3);
}
scrollArea.onscroll = shade;
input.oninput = () => {
  selected = 0;
  $("#matches").scrollTop = 0;
  render();
};
$("article").oninput = (e) => {
  active.title = $("article h1").textContent;
  active.lines = Array.from($("#body").childNodes).map(
    (el) => (el.nodeName === "H2" ? "## " : "") + el.textContent,
  );
  active.group = "Today";
  active.date = "Now";
  notes.splice(notes.indexOf(active), 1);
  notes.unshift(active);
  count();
};
$("article h1").onkeydown = (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    $("#body").focus();
  }
};
$("#body").onpaste = (e) => {
  e.preventDefault();
  document.execCommand(
    "insertText",
    false,
    e.clipboardData.getData("text/plain"),
  );
};
for (let id of ["all", "editor", "finder"])
  $("#" + id).onclick = () => show(id);
$("#close").onclick = () => show(prev);
$("#demo").addEventListener("keydown", (e) => {
  let k = e.key;
  if (e.isComposing || e.target.tagName === "SELECT") return;
  if (e.metaKey && k.toLowerCase() === "n") {
    e.preventDefault();
    addNote();
    return;
  }
  if (e.metaKey && k.toLowerCase() === "k") {
    e.preventDefault();
    show(view === "finder" ? prev : "finder");
    return;
  }
  if (view === "finder" && e.metaKey && k.toLowerCase() === "p") {
    e.preventDefault();
    $("#hotpin").click();
    return;
  }
  if (view === "finder" && e.metaKey && k === "\\") {
    e.preventDefault();
    $("#split").click();
    return;
  }
  if (e.metaKey && e.shiftKey && k.toLowerCase() === "a") {
    e.preventDefault();
    show("all");
    return;
  }
  if (k === "Escape") {
    if (e.target.isContentEditable) e.target.blur();
    else show(view === "finder" ? prev : "all");
    return;
  }
  if (view === "editor" || e.target === folders) return;
  if (k === "/" && view === "all") {
    e.preventDefault();
    show("finder");
    return;
  }
  let d =
    (e.ctrlKey && k === "j") ||
    k === "ArrowDown" ||
    (k === "j" && view === "all") ||
    (e.ctrlKey && k === "n")
      ? 1
      : (e.ctrlKey && k === "k") ||
          k === "ArrowUp" ||
          (k === "k" && view === "all") ||
          (e.ctrlKey && k === "p")
        ? -1
        : 0;
  if (d && results.length) {
    e.preventDefault();
    if (view === "all") scrollArea.focus({ preventScroll: true });
    else input.focus({ preventScroll: true });
    selected =
      selected === -1
        ? d > 0
          ? 0
          : results.length - 1
        : (selected + d + results.length) % results.length;
    highlight();
  }
  if (
    k === "Enter" &&
    results[selected] &&
    (!e.target.closest("button") ||
      (d === 0 && selected >= 0 && view === "all" && e.target.id === "all"))
  ) {
    e.preventDefault();
    show("editor", results[selected]);
  }
});
const matches = $("#matches"),
  peekPane = $("aside");
let details = true;
function fill(rows, q) {
  results = rows.map((o) => o.n);
  matches.innerHTML =
    '<div class="caption"><span>' +
    (q ? "Matches" : "Recently edited") +
    "</span><span>" +
    rows.length +
    "</span></div>";
  if (!rows.length) {
    matches.innerHTML =
      '<div class="empty">No matching notes. Try another phrase.</div>';
  }
  rows.forEach(({ n, m }, i) => {
    let a = document.createElement("button");
    a.className = "result";
    a.id = "row" + i;
    a.setAttribute("role", "option");
    a.tabIndex = -1;
    a.innerHTML = icon(n.folder in icons ? n.folder : "note") + "<span></span>";
    let title = a.querySelector("span");
    Array.from(n.title || "Untitled").forEach((c, j) => {
      if (m.hits.includes(j)) {
        let u = document.createElement("mark");
        u.textContent = c;
        title.append(u);
      } else title.append(c);
    });
    if (!details) {
      let folder = document.createElement("small");
      folder.textContent = n.folder;
      a.append(folder);
    }
    if (n.pin) {
      a.insertAdjacentHTML("beforeend", icon("pin"));
      a.lastElementChild.classList.add("flag");
    }
    a.onpointermove = (e) => {
      if (
        e.pointerType === "mouse" &&
        (e.movementX || e.movementY) &&
        selected !== i
      ) {
        selected = i;
        peek(false);
      }
    };
    a.onclick = () => show("editor", n);
    matches.append(a);
  });
  peek(false);
}
function peek(move) {
  let n = results[selected];
  matches.querySelectorAll(".result").forEach((a, i) => {
    a.classList.toggle("pick", i === selected);
    a.setAttribute("aria-selected", i === selected);
    if (move && i === selected) {
      let box = a.getBoundingClientRect(),
        outer = matches.getBoundingClientRect();
      if (box.bottom > outer.bottom - 4)
        matches.scrollTop += box.bottom - outer.bottom + 5;
      else if (box.top < outer.top + 4)
        matches.scrollTop =
          i === 0 ? 0 : matches.scrollTop + box.top - outer.top - 5;
    }
  });
  input.setAttribute("aria-activedescendant", n ? "row" + selected : "");
  $("#go").disabled = $("#hotpin").disabled = !n;
  $("#hotpin").innerHTML = (n?.pin ? "Unpin" : "Pin") + " <kbd>⌘ P</kbd>";
  peekPane.replaceChildren();
  $("#panes").classList.toggle("solo", !details || !n);
  if (!n || !details) return;
  peekPane.innerHTML =
    '<div id="crumb">' +
    icon("folder") +
    "<span></span><time></time></div><h2></h2>";
  $("#crumb span").textContent = n.folder;
  $("#crumb time").textContent = n.date;
  $("aside h2").textContent = n.title || "Untitled";
  let query = input.value.trim().toLowerCase(),
    first = null;
  for (let s of n.lines) {
    let heading = s.startsWith("## "),
      line = document.createElement(heading ? "h3" : "p"),
      t = heading ? s.slice(3) : s,
      k = query ? t.toLowerCase().indexOf(query) : -1;
    if (k >= 0) {
      let match = document.createElement("mark");
      match.textContent = t.slice(k, k + query.length);
      line.append(t.slice(0, k), match, t.slice(k + query.length));
      if (!first) first = line;
    } else line.textContent = t;
    peekPane.append(line);
  }
  peekPane.scrollTop = 0;
  if (
    first &&
    first.getBoundingClientRect().bottom >
      peekPane.getBoundingClientRect().bottom
  )
    peekPane.scrollTop =
      first.getBoundingClientRect().top -
      peekPane.getBoundingClientRect().top -
      38;
}
$("#go").onclick = () => {
  if (results[selected]) show("editor", results[selected]);
};
$("#hotpin").onclick = () => {
  let n = results[selected];
  if (n) {
    n.pin = !n.pin;
    let scroll = matches.scrollTop;
    render();
    matches.scrollTop = scroll;
    input.focus({ preventScroll: true });
  }
};
$("#split").innerHTML = icon("split");
function split() {
  $("#split").classList.toggle("lit", details);
  $("#split").setAttribute("aria-pressed", details);
}
$("#split").onclick = () => {
  details = !details;
  split();
  render();
  peek(true);
  input.focus({ preventScroll: true });
};
$("#top").addEventListener("mousedown", (e) => {
  if (e.target.closest(".search")) e.preventDefault();
});
$("#scene").onclick = (e) => {
  if (e.target === $("#scene") || e.target.id === "sky") show(prev);
};

let ready = false;
split();
show("finder");
ready = true;
$("#sample").onclick = () => {
  show("finder");
  input.value = "kyto";
  input.oninput();
  input.focus();
};
const select = $("#themes");
let palettes = [];
function theme() {
  const t = palettes.find((t) => t.id === select.value),
    light = t?.light ?? select.value === "fuji-dawn";
  const app = $("#app");
  document.documentElement.classList.toggle("light", light);
  app.classList.toggle("day", light);
  app.classList.toggle("plain", !select.value.startsWith("fuji"));
  $("#tone-icon").innerHTML = icon(light ? "sun" : "moon");
  if (t)
    ["bg", "pop", "ink", "body", "soft", "accent", "hi"].forEach((key, i) =>
      app.style.setProperty("--" + key, t.colors[i]),
    );
}
select.onchange = theme;
theme();
fetch("themes.json")
  .then((r) => r.json())
  .then((data) => {
    palettes = data;
    for (const t of data.slice(2)) select.add(new Option(t.name, t.id));
    theme();
  })
  .catch(() => {});
$("#copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText($("#commands").innerText);
    $("#copy").textContent = "Copied";
  } catch {
    const r = document.createRange();
    r.selectNodeContents($("#commands"));
    getSelection().removeAllRanges();
    getSelection().addRange(r);
    $("#copy").textContent = "Selected";
  }
  setTimeout(() => ($("#copy").textContent = "Copy"), 1600);
};
