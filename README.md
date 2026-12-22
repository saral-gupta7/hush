<p align="center"><img src="web/apple-touch-icon.png" width="88" alt="" /></p>
<h1 align="center">Hush</h1>
<p align="center">A quiet, keyboard-first Markdown notebook for Mac.<br />Your notes stay as plain files in your own folder.</p>
<p align="center"><a href="https://hush.srlgpta.xyz/Hush.dmg"><b>Download for Mac</b></a> · <a href="https://hush.srlgpta.xyz">Website</a> · <a href="#shortcuts">Shortcuts</a> · <a href="#build-from-source">Build</a></p>

![The Hush home page: a painted sky over a list of notes](docs/home.webp)

- **Find by name.** ⌘K, a few letters, Return. If nothing matches, Return creates the note.
- **Markdown without the marks.** Dashes turn into bullets and brackets into checkboxes as you type. The file stays plain Markdown.
- **The day, overhead.** Home opens under a slim painted sky. Each note you touched today is a light at its hour, and a line marks now.
- **The hush.** Keep typing and everything but your words fades. ⌘. leaves only the page until you press it again.
- **Forty-three themes.** Eight classics, and thirty-five drawn from stories: a web over the city, a black hole at sea, a field of blue flowers. Each has its own painting, weather, emblem and words.
- **Vim built in,** with counts, macros, text objects and the Mac clipboard. Or turn it off and just type.
- **Splits.** ⌘D and ⇧⌘D open a pane that asks which note it should hold, up to six, and ⌃H J K L moves between them.
- **Quick capture.** A small sheet over any app, on a shortcut you choose, saving to a folder you choose.
- **Pictures, not their paths.** An image in a note shows as the image alone, and its corners drag to resize it. Your own photo can be a banner, if you want one.
- **Tabs, a sidebar and pinned notes,** out of the way until you want them.
- **Native.** Written in Rust on [Rune](https://github.com/anomalyco/rune). No account, and it works offline.

![Four of the story themes on home](docs/themes.webp)

## Install

1. Download [Hush.dmg](https://hush.srlgpta.xyz/Hush.dmg), open it, and drag Hush to Applications. It runs on Apple Silicon and Intel, on macOS 15 or later.
2. Open Hush. macOS blocks the first launch because the app is not notarized by Apple.
3. Go to **System Settings → Privacy & Security** and choose **Open Anyway**. Or run:

```sh
xattr -dr com.apple.quarantine /Applications/Hush.app
```

## First run

![Choosing a theme during setup](docs/welcome.webp)

On a new Mac, Hush asks where your notes live, which theme you like, which keys open quick capture and where it saves, and whether you want Vim keys. Every step can be skipped. It suggests `~/Documents/Hush` and any Obsidian vaults it finds. A brand new folder gets one `Welcome.md`; a folder you already have is left as it is.

If your notes folder later goes missing, for example because a drive isn't connected, Hush says so and lets you look again, choose another folder, or start a new one.

## Using Hush

![A note open in the editor](docs/editor.webp)

**Home** lists your notes under the theme’s painting. The lights in it are the notes you worked on today, from midnight at the left to midnight at the right; click one to open it. The tabs under the search field are your folders: press a folder’s number to open it, then a number again for what is inside, and Escape to go back up. Turn off *Picture on home* and a meter of days takes its place: rest on a bar to read its date and count, and click it, or press ← and →, to see only that day’s notes.

**Themes.** ⇧⌘T opens them, and moving through the list tries each one on. The story themes can be found by the show as well as by name. Every painting and emblem is original work made for Hush by the scripts in `Scripts/art`; the themes are fan tributes, not connected to or endorsed by the owners of those stories.

**Art, and less of it.** A trace of the painting sits behind the top of a note, with the theme’s emblem in the corner. *Picture on home*, *Art behind notes*, *Weather* and *Blinking cursor* each have a switch in Settings.

**Splits.** ⌘D opens an empty pane on the right and ⇧⌘D one below. Type a few letters in it to choose its note, or Escape to take it away again. You can have up to three across and three down, six in all. ⌃H, ⌃J, ⌃K and ⌃L move between panes in Normal mode, or at any time with Vim off. ⌥⌘ with an arrow always works. ⌘W closes a pane and leaves its note open in a tab.

**Quick capture.** ⇧⌘Space opens a small sheet over whatever you are doing. ⌘Return saves it and Escape puts it down with the words still in it. By default it adds to `Inbox.md`; pick a folder in Settings → Capture and each thought becomes a note there. The shortcut can be changed in the same place. Hush has to be running.

**Pictures.** `![](photo.png)` and `![[photo.png|400]]` show only the picture. Click it, or point at it, and drag any corner to resize it; double-click a corner for its usual size; the width is written into the note as `![Moon|320](moon.png)`. In Normal mode `+` and `-` do the same, `=` resets it, Return shows its text and `x` removes it. They are read in the background, so a long note opens at once.

**Your own banner.** Settings → Appearance → Banner puts your photo on home in place of the painting, or over the open note. Drag it into place, zoom with the slider, and pull its lower edge to change the height; ⇧⌘B does the same for the open note. Hush keeps its own copy, away from your notes.

**The hush.** After a few seconds of steady typing, the sidebar, tabs and status line fade away. Moving the pointer or leaving the note brings them back. Settings → Writing turns this off. ⌘. is the stronger form: only the page, whatever you do, until you press it again.

**The sidebar** holds your folders, joined by pinned and recent notes while a note is open. It starts closed; ⌘\ or ⌃⌘S slides it in and out. It needs a window at least 820 points wide.

**Searching.** ⌘K looks through names. ⇧⌘K looks for your words inside the notes, from anywhere, and switches a search that is already open. With Vim on, typing `jk` quickly in a search goes to Normal mode: `j` `k` move, `g` `G` jump, `l` or Return opens and `i` types again.

**When you ask.** ⇧⌘P also has *Headings in this note* (⇧⌘L), *Notes that link here* and *Today’s note*, which goes into a Journal or Daily folder if you have one.

**Files.** Hush shows `.md` and `.markdown` files only, and skips hidden files, symlinks and attachment folders. A new note goes into the folder you are looking at and takes its file name from its first line. To rename a note, click its title and type; Return saves the new name and Escape keeps the old one. Pasted and dropped images go into `attachments/`.

**Saving** is automatic. If a file changed on disk while you were editing, Hush keeps your text and offers to save a copy. If an open note is deleted elsewhere, it offers to restore it.

**Settings** (⌘,) are grouped under headers down the side: Appearance, Writing, Finding, Capture, Folder, and This note when one is open. Tab moves between them, and `h` `l` change a value. They are stored in `~/Library/Application Support/Hush/preferences.json`.

### Shortcuts

Press ⌘/ in the app for the full list.

| Notes | |
| --- | --- |
| ⌘K | Find a note by name |
| ⇧⌘K | Search the text inside notes |
| ⌘N | New note |
| ⌘P | Pin or unpin |
| ⇧⌘H | Home |
| ⇧⌘Space | Capture a thought from any app; ⌘Return saves it |

| Writing | |
| --- | --- |
| ⌘B / ⌘I | Bold / italic |
| ⌘L | Turn the line, or every selected line, into a checkbox |
| ⌘Return | Tick or untick it |
| Tab / ⇧Tab | Nest a list item in or out |
| ⇧⌘R | Reading mode |
| ⇧⌘B | Picture over this note |
| ⇧⌘L | Headings in this note |

| Window | |
| --- | --- |
| ⌃Tab / ⌃⇧Tab, ⌘1–⌘9 | Move between tabs |
| ⌘D / ⇧⌘D | Split to the right / below |
| ⌃H ⌃J ⌃K ⌃L, or ⌥⌘ and an arrow | Move between panes |
| ⌘W | Close the pane, or the tab |
| ⌘. | Only the page, until pressed again |
| ⌘\ or ⌃⌘S | Show or hide the sidebar (in the finder, its preview) |
| ⌘= / ⌘− / ⌘0 | Zoom the whole app |
| ⌃= / ⌃− / ⌃0 | Size of the note's text |
| ⇧⌘P | Run a command |
| ⇧⌘T / ⇧⌘F | Choose a theme / font |
| ⇧⌘O | Open a folder |

On the home page, bare keys work too: `j` `k` move, Return opens, `/` finds, `n` creates, `p` pins, `r` renames, `1`–`9` open folders, Escape goes up a folder, `s` shows the sidebar, `d` moves a note to the Trash (it asks first), `f` lists folders and `t` opens themes.

### Markdown

Headings, emphasis, highlights, links, wiki links, tags, quotes, code, front matter and callouts such as `> [!TIP]` are drawn as you type. An opening `# Title` is set large at the top of the page. Marks come back when the cursor touches them. Return continues a list, and Return on an empty item ends it. Tables stay as text.

### Vim

Existing notes open in Normal mode and new ones in Insert mode. A block cursor, a thin bar and a coloured word at the foot of the page show the mode.

Hush has normal, insert, replace, visual and visual-line modes, with counts, operators, text objects, registers, marks, macros, the jump list, dot repeat, `/` and `*` search and `:s`. `space t` makes a checkbox and `space x` ticks it. `ZZ`, `:w`, `:q`, `:wq` and `gt` handle files and tabs. Yanks and deletes use the Mac clipboard. Visual block mode, folds and Vimscript are not included.

Hush can also pick up a few simple mappings from your Neovim config: `jk` for Escape, `cw` to yank the inner word, and `cp` to replace the text inside double quotes. It never runs your Lua or loads plugins.

## Build from source

You need the Xcode Command Line Tools and stable Rust. The first build also compiles Rune.

```sh
cargo run --locked               # run a development build
./Scripts/bundle_app.sh          # dist/Hush.app
./Scripts/bundle_app.sh --dmg    # and dist/Hush.dmg
./Scripts/bundle_app.sh --preview  # dist/Hush Preview.app, with its own preferences
```

The script builds for both Apple Silicon and Intel once you have run `rustup target add x86_64-apple-darwin`.

### Try it without touching your settings

`HUSH_VAULT` opens a folder you choose, and neither reads nor writes your preferences. Add `HUSH_WELCOME=1` to see the first run.

```sh
HUSH_VAULT=/tmp/notes HUSH_WELCOME=1 cargo run --locked
```

### Checks

```sh
cargo fmt --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

A development build can also draw any screen to a file without opening a window:

```sh
cargo run --locked -- --scene library --size 1180x780 --scale 2 --settle --snap target/library.png
```

Scenes include `library`, `editor`, `hush`, `titled`, `deep`, `insert`, `tabs`, `finder`, `home-search`, `inside`, `themes`, `fonts`, `settings`, `keys`, `folders`, `welcome`, `welcome-theme`, `welcome-capture`, `welcome-keys`, `day`, `splits`, `six`, `capture`, `outline`, `pictures`, `framing`, `photos`, `missing` and `error`. `HUSH_SCENE_THEME` and `HUSH_SCENE_FONT` change how they look.

### Where things are

| Path | |
| --- | --- |
| `src/lib.rs` | App state, palette and shared controls |
| `src/workspace.rs` | Keys, actions, tabs and saving |
| `src/meter.rs` | The mark, the meter of days and the position track |
| `src/worlds.rs`, `src/weather.wgsl` | Theme paintings, emblems and weather |
| `src/quiet.rs` | The hush |
| `src/library.rs`, `src/sidebar.rs` | Home page and sidebar |
| `src/panes.rs` | Splits |
| `src/pictures.rs` | Pictures in notes, and your own banners |
| `src/jot.rs` | Quick capture and its window |
| `src/lists.rs` | Headings, links, today's note and empty folders |
| `src/editor.rs`, `src/vim.rs` | Markdown drawing and Vim |
| `src/finder.rs`, `src/panels.rs` | Finder, settings, pickers and dialogs |
| `src/welcome.rs` | First run and the missing-folder page |
| `src/vault.rs` | Files and preferences |
| `assets/`, `Scripts/` | Themes, paintings, fonts, icon and bundling |
| `web/` | The website |

## Credits

Built on [Rune](https://github.com/anomalyco/rune). Paper Mono, Geist, Geist Mono, Host Grotesk and Inter are bundled under the SIL Open Font License; see `assets/fonts/`.

Made by [Saral Gupta](https://x.com/srlgpt_a).
