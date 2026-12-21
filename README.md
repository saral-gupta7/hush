# Hush

A local Markdown notebook for Mac. Open a folder, find a note by a few letters of its title, and write in a single column with visible Vim modes. [Download for Mac](https://hush.srlgpta.xyz/Hush.dmg) · [Website](https://hush.srlgpta.xyz)

![All notes in Fuji Dusk](web/shots/library.webp)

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

Hush starts in **All notes**. Choose a folder with ⇧⌘O or use the default `~/Documents/Hush`. The app reads UTF-8 Markdown files with the extensions `.md` and `.markdown`. Hidden entries, symlinks, and attachment folders are skipped. The app keeps note contents in memory, so memory use depends on the size of your vault. New notes go into the folder shown in the breadcrumb, and a short notice confirms where each one was created.

| Shortcut | Action |
| --- | --- |
| ⌘K | Find a note by title. Type `>` for commands |
| ↑ / ↓ or Ctrl-K / Ctrl-J | Move the finder selection |
| Return / Escape | Open a match or go back |
| ⌘N | Create a note using the current search as its title |
| ⌘P | Pin or unpin a note |
| ⌘\ | Toggle the finder preview |
| ⇧⌘A | Show all notes |
| ⌘[ | Go back to All notes |
| ⇧⌘R | Toggle reading mode |
| ⇧⌘T | Theme picker: arrows preview, Return applies, Escape reverts |
| ⌘, | Open settings. j/k move, h/l change, Return toggles |
| ⌘/ or ? | Show every shortcut |
| ⇧⌘Space | Capture a thought while Hush is running. ⌘Return appends it to Inbox.md |

Hush saves after a brief pause and flushes edits when you leave a note. If the file changed on disk, **Save a copy** keeps your edits in a separate Markdown file. Pasted and dropped images go into `attachments/` with relative links. File rename and Move to Trash are available from the editor’s **…** menu. Pins and preferences live in `~/Library/Application Support/Hush/preferences.json`. The first run can import vault, pin, and editor settings from the previous macOS version.

In **All notes**, bare keys navigate: `j`/`k` move, Return opens, `/` finds, `n` creates, `p` pins, `t` opens themes, `g`/`G` jump to the top or bottom, and Tab / Shift-Tab step through folders. A dock at the bottom lists the main ones.

Settings hold the theme grid and toggles for glass, Vim, word counts, the finder preview, and more. Turning **Glass** off replaces the frosted surfaces with solid ones.

### Vim

New notes start in Insert mode. Existing notes open in Normal mode when Vim is enabled. Use `i` to write and Escape to return to Normal mode. Normal mode draws a block cursor, Insert a thin bar, and the status line shows a colored pill for NORMAL, INSERT, VISUAL, V-LINE, and COMMAND. Hush implements a subset of Vim, including counts, motions, visual selections, text objects, yank and paste, undo, `/` search, `:w`, `:theme`, and `:read`. Space followed by `mr` opens reading mode.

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

Use the debug build for Rune’s headless CLI. Available scenes are `finder`, `search`, `library`, `library-dawn`, `editor`, `insert`, `themes`, `settings`, `keys`, `compact`, `empty`, `blank`, `solid`, and `dawn`. Set `HUSH_SCENE_THEME` to render a scene in another theme. Scenes use sample notes. To test real file operations separately, set `HUSH_VAULT` to a temporary folder. This bypasses saved preferences and disables preference writes.
