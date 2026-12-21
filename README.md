# Hush

A local Markdown notebook for Mac. Open a folder, find a note by a few letters of its name, and write in a single column with visible Vim modes. [Download for Mac](https://hush.srlgpta.xyz/Hush.dmg) · [Website](https://hush.srlgpta.xyz)

![All notes in Fuji Dusk](web/shots/home-fuji-dusk.webp)

## Install

Download `Hush.dmg`, open it, and drag Hush to Applications. The build is universal (Apple Silicon and Intel) and needs macOS 15 or later. It is ad-hoc signed, not notarized, so the first launch is blocked: open **System Settings → Privacy & Security** and choose **Open Anyway**, or run `xattr -dr com.apple.quarantine /Applications/Hush.app`.

## Build on macOS

Use Xcode Command Line Tools and stable Rust with Cargo. The first build downloads and compiles Rune and its dependencies.

```sh
./Scripts/bundle_app.sh          # dist/Hush.app
./Scripts/bundle_app.sh --dmg    # also dist/Hush.dmg
open dist/Hush.app
```

The script builds a universal binary when the `x86_64-apple-darwin` target is installed (`rustup target add x86_64-apple-darwin`) and ad-hoc signs the bundle. For development, run `cargo run --locked`.

## Working with notes

Hush opens on a home page with the day, a search line, up to three pinned notes as cards, and every other note on one line each. The strokes beside the date count the notes last edited on each of the past 30 days. Choose a folder with ⇧⌘O or use the default `~/Documents/Hush`. The app reads UTF-8 Markdown files with the extensions `.md` and `.markdown`. Hidden entries, symlinks, and attachment folders are skipped. The app keeps note contents in memory, so memory use depends on the size of your vault. Folders with no Markdown inside are hidden. New notes go into the folder shown in the breadcrumb, and the file is named after the note's first line, or `Untitled.md` until it has one.

| Shortcut | Action |
| --- | --- |
| ⌘K | Find a note by name. Home searches in place; over an open note the finder comes up |
| ⇧⌘K | Also search the text inside notes, or stop |
| ⌃Tab / ⌃⇧Tab, ⌘1–⌘9 | Move between tabs |
| ⌘W | Close the tab, or the window from home |
| ⇧⌘P | Run a command. Typing `>` in the finder does the same |
| ↑ / ↓ or Ctrl-K / Ctrl-J | Move the finder selection |
| Return / Escape | Open a match or go back |
| ⌘N | Create a note using the current search as its title |
| ⌘P | Pin or unpin a note |
| ⌘\ | Toggle the finder preview |
| ⇧⌘H or ⌘[ | Go home to All notes |
| ⇧⌘O | Open a folder |
| ⇧⌘B | Change the banner on this note |
| ⌘= / ⌘− / ⌘0 | Zoom the whole app |
| ⌃= / ⌃− / ⌃0 | Size of the note's text only |
| ⌘B / ⌘I | Bold or italic |
| ⌘Return | Add or tick a checkbox |
| ⇧⌘R | Toggle reading mode |
| ⇧⌘T | Theme picker: arrows preview, Return applies, Escape reverts |
| ⇧⌘F | Font picker, with the same keys |
| ⌘, | Open settings. j/k move, h/l change, Return toggles |
| ⌘/ or ? | Show every shortcut |
| ⇧⌘Space | Capture a thought while Hush is running. ⌘Return appends it to Inbox.md |

Hush saves after a brief pause and flushes edits when you leave a note. If an open note is deleted outside Hush, the app returns home and offers to restore the text as a new note. If the file changed on disk, **Save a copy** keeps your edits in a separate Markdown file. Pasted and dropped images go into `attachments/` with relative links. File rename and Move to Trash are available from the editor’s **…** menu. Pins and preferences live in `~/Library/Application Support/Hush/preferences.json`. The first run can import vault, pin, and editor settings from the previous macOS version.

On the home page, bare keys navigate: `j`/`k` move, Return opens, `/` finds, `n` creates, `p` pins, `d` moves a note to the Trash, `f` lists folders, `t` opens themes, `g`/`G` jump to the top or bottom, and Tab / Shift-Tab step through folders. In the folder list, `d` moves a folder to the Trash. Both ask first.

Settings hold the theme, the font, the home banner, text size, and app zoom, and toggles for glass, animations, Vim, word counts, the finder preview, and more. Turning **Glass** off makes the window and panels solid.

### Markdown

A note is listed under its file name. An opening `# Title` is centred at the top of the page. Notes render as you type. Dashes become bullets (disc, ring, then square as lists nest), `[ ]`, `[x]`, `[/]` and `[-]` become checkboxes, and `---` becomes a line. Headings, emphasis, highlights, links, wiki links, tags, quotes, code, front matter and callouts such as `> [!TIP]` are styled too. Heading and quote marks return on the cursor's line, and inline marks return when the cursor touches them. The cursor skips bullets, numbers and checkboxes. The file always keeps plain Markdown. Tables stay as text.

Return continues a list, and Return on an empty item ends it. Tab and Shift-Tab nest an item, Backspace after a marker removes it, and numbered lists renumber themselves.

### Themes and icons

There are 16 themes, 12 dark and 4 light, defined in `web/themes.json`. Each has its own banner in `assets/art/`, painted by `Scripts/art/paint.py` except for the two Fuji illustrations. Paper Mono is the default font. Geist Mono, Geist, Host Grotesk and Inter are bundled (all under the SIL Open Font License, in `assets/fonts/`), and the picker lists every installed font. The bullets and checkboxes are small fonts built by `Scripts/fonts/marks.py`. The app icon comes from `Scripts/icons/`, which holds three designs. Run `Scripts/icons/make_icns.sh enso` (or `dusk`, `cursor`) and rebuild to switch. It needs `rsvg-convert`.

### Vim

New notes start in Insert mode. Existing notes open in Normal mode when Vim is enabled. Use `i` to write and Escape to return to Normal mode. Normal mode draws a block cursor, Insert a thin bar, and the status line shows a colored pill for the mode. Hush implements Vim's normal, insert, replace, visual and visual-line modes with counts, operators, text objects, registers, marks, macros, the jump list, dot repeat, `/` and `*` search, `:s`, and `ZZ`, `:w`, `:q`, `:wq`, `gt` for files and tabs. Yanks and deletes use the Mac clipboard, like Neovim with `clipboard=unnamedplus`. Visual block mode, folds, windows and Vimscript are not there. Space followed by `mr` opens reading mode.

The optional Neovim setting reads supported literal mappings from `init.lua`, `lua/config/keymaps.lua`, and `lua/keymaps.lua` under the configured Neovim directory. Supported mappings are `jk` to Escape, `cw` to yank the inner word, and `cp` to replace text inside double quotes with the yank register. Hush never runs Lua or loads Neovim plugins.

## Implementation and checks

The desktop app is Rust throughout. It starts from [Rune’s hello example](https://github.com/anomalyco/rune/tree/1e5d03304502a6ab1e0d1896f06fcc160400852f/examples/hello). The native window, text editor, virtual lists, dialogs, tray, shortcuts, and headless test runtime all use Rune. Cargo pins the same Rune revision for the UI and image decoding. The static website under `web/` shares the artwork and theme definitions.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo run --locked -- --scene finder --snap target/finder.png --tree target/finder.json
```

Use the debug build for Rune’s headless CLI. Available scenes are `finder`, `search`, `home-search`, `inside`, `tabs`, `dawn`, `blank`, `library`, `library-dawn`, `editor`, `insert`, `themes`, `fonts`, `settings`, `keys`, `compact`, `empty`, `solid`, `folders`, `trash`, `gone`, `banner-note`, `long`, `marks`, and `solid-editor`. Set `HUSH_SCENE_THEME` or `HUSH_SCENE_FONT` to render a scene in another theme or font. Scenes use sample notes. To test real file operations separately, set `HUSH_VAULT` to a temporary folder. This bypasses saved preferences and disables preference writes.
