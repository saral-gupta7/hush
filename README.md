# Hush

A calm, minimalist, Mac-native plain Markdown note taker built in pure **Swift 6** (SwiftUI + AppKit).

- **Tiny & Fast** — ~3.3 MB native Apple Silicon binary, zero Electron or WebView overhead.
- **Plain `.md` Files** — Works with any local folder or existing Obsidian vault, atomic auto-save, live file watching, and `attachments/` image paste & drag-and-drop.
- **Live-Styled Markdown** — Bear/Typora-style inline styling with `render-markdown.nvim`-inspired Normal-mode concealment and Reading Mode (`⌘⇧R` or `<leader>mr`).
- **18 Curated Themes** — Warm alabaster **Hush Paper** & charcoal **Hush Ink** defaults, plus Tokyo Night/Storm/Day, Bamboo, Vague, Deep Ocean, Gruvbox, Rosé Pine, Catppuccin, Everforest, Kanagawa, Nord Frost, and Sepia Linen.
- **Native Vim + Neovim Sync** — Full modal Vim engine (`Normal`, `Insert`, `Visual`, `Command`) that reads `~/.config/nvim` automatically (leader key, `jk` insert escape, custom remaps, reading mode binding, and active colorscheme).
- **Quick Switcher & Global Capture** — `⌘K` fuzzy switcher/command palette and `⌘⇧Space` system-wide menu bar quick capture.

Website: [hush.srlgpta.xyz](https://hush.srlgpta.xyz)

## Build & Run

Requires macOS 15+ and Apple's Swift 6 toolchain (Command Line Tools — no full Xcode IDE needed):

```bash
git clone https://github.com/saral-gupta7/hush.git
cd hush
./Scripts/bundle_app.sh
open dist/Hush.app
```

## Test

```bash
swift test
```

## Architecture

- `Sources/HushCore` — Vault store (`actor`), atomic saves, `FSEvents`/`DispatchSource` watcher, fuzzy search index, 18 themes, and `~/.config/nvim` Lua config parser.
- `Sources/HushMarkdown` — Incremental UTF-16 Markdown block/inline parser and multi-language code block tokenizer.
- `Sources/HushVim` — Pure-Swift modal Vim state machine with Neovim remap execution.
- `Sources/HushApp` — Native SwiftUI + custom AppKit `NSTextView` writing surface, menu bar quick capture, and Carbon global hotkey.
- `web/` — Minimalist interactive landing page deployed to `hush.srlgpta.xyz`.
