# Hush

A local Markdown notebook for Mac. Open a folder, search by a few letters, and write in a single column. [Try the interactive demo](https://hush.srlgpta.xyz).

![Hush in Fuji Dusk](web/fuji-dusk.png)

## Build on macOS

Use macOS 15 or later, Xcode Command Line Tools, and stable Rust with Cargo. The release build has been tested on Apple Silicon. The first build downloads and compiles Rune and its dependencies.

```sh
git clone https://github.com/saral-gupta7/hush.git
cd hush
./Scripts/bundle_app.sh
open dist/Hush.app
```

The script builds for the local Mac and ad-hoc signs the bundle. You can move it to Applications. For development, run `cargo run --locked`.

## Working with notes

Hush starts in **All notes**. Choose a folder with ⇧⌘O or use the default `~/Documents/Hush`. The app reads UTF-8 Markdown files with the extensions `.md` and `.markdown`. Hidden entries, symlinks, and attachment folders are skipped. The app keeps note contents in memory for search, so memory use depends on the size of your vault.

| Shortcut | Action |
| --- | --- |
| ⌘K | Find a note by title, path, or contents. Type `>` for commands |
| ↑ / ↓ or Ctrl-K / Ctrl-J | Move the finder selection |
| Return / Escape | Open a match or go back |
| ⌘N | Create a note using the current search as its title |
| ⌘P | Pin or unpin a note |
| ⌘\ | Toggle the finder preview |
| ⇧⌘A | Show all notes |
| ⇧⌘R | Toggle reading mode |
| ⇧⌘T | Choose among 20 themes including Fuji Dusk and Fuji Dawn |
| ⌘, | Open settings |
| ⇧⌘Space | Capture a thought while Hush is running. ⌘Return appends it to Inbox.md |

Hush saves after a brief pause and flushes edits when you leave a note. If the file changed on disk, **Save a copy** keeps your edits in a separate Markdown file. Pasted and dropped images go into `attachments/` with relative links. File rename and Move to Trash are available from the editor’s **…** menu. Pins and preferences live in `~/Library/Application Support/Hush/preferences.json`. The first run can import vault, pin, and editor settings from the previous macOS version.

### Vim

New notes start in Insert mode. Existing notes open in Normal mode when Vim is enabled. Use `i` to write and Escape to return to Normal mode. Hush implements a subset of Vim, including counts, motions, visual selections, text objects, yank and paste, undo, `/` search, `:w`, `:theme`, and `:read`. Space followed by `mr` opens reading mode.

The optional Neovim setting reads supported literal mappings from `init.lua`, `lua/config/keymaps.lua`, and `lua/keymaps.lua` under the configured Neovim directory. Supported mappings are `jk` to Escape, `cw` to yank the inner word, and `cp` to replace text inside double quotes with the yank register. Hush never runs Lua or loads Neovim plugins.

## Implementation and checks

The desktop app is Rust throughout. It starts from [Rune’s hello example](https://github.com/anomalyco/rune/tree/1e5d03304502a6ab1e0d1896f06fcc160400852f/examples/hello). The native window, text editor, virtual lists, dialogs, tray, shortcuts, and headless test runtime all use Rune. Cargo pins the same Rune revision for the UI and the build-time landscape decoder. The static website under `web/` shares the artwork and theme definitions.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo run --locked -- --scene finder --snap target/finder.png --tree target/finder.json
```

Use the debug build for Rune’s headless CLI. Available scenes are `finder`, `compact`, `empty`, `library`, `blank`, `editor`, `themes`, and `dawn`. Scenes use sample notes. To test real file operations separately, set `HUSH_VAULT` to a temporary folder. This bypasses saved preferences and disables preference writes.
