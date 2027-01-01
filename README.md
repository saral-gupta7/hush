<p align="center"><img src="web/apple-touch-icon.png" width="80" alt="" /></p>
<h1 align="center">Hush</h1>
<p align="center">A quiet place to write.<br />A keyboard-first Markdown notebook for Mac, Windows and Linux.</p>
<p align="center"><b>Download for <a href="https://hush.srlgpta.xyz/Hush.dmg">Mac</a>, <a href="https://hush.srlgpta.xyz/Hush-Setup.exe">Windows</a> or <a href="#linux">Linux</a></b> &nbsp;·&nbsp; <a href="https://hush.srlgpta.xyz">Website</a> &nbsp;·&nbsp; <a href="#shortcuts">Shortcuts</a> &nbsp;·&nbsp; <a href="#build-from-source">Build</a></p>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="web/app/flowers-home.webp" />
  <img src="web/app/vague-home.webp" alt="The Hush home page: a painted sky, a search field, folders and a list of notes" />
</picture>

Your notes stay as plain files in a folder you choose. There is no account, and everything works offline. The only thing Hush asks the internet for is whether there is a newer version, and you can turn that off.

- **Find.** ⌘K and a few letters open any note. ⇧⌘K looks inside all of them, and ⌥⌘K only in the folder of the note you are in. If nothing matches, Return creates the note.
- **Start.** ⌘N asks where the note goes. Two letters and Tab are enough for a folder.
- **Write.** Markdown is drawn as you type, and the file stays plain Markdown. ⇧⌘I puts an untidy note in order.
- **Tables.** They keep their shape while you write in them. Tab goes to the next cell, Return goes down, and a *Done* column has boxes to click.
- **Progress.** ⇧⌘G puts a bar in a note or a table. Drag it, or type its number.
- **Hush.** Keep typing and everything but your words fades. ⌘. leaves only the page until you press it again.
- **Pictures.** Size, crop, turn, write and draw on them, set them side by side, or see one across the window. Your file is never changed.
- **Blocks.** ⇧⌘E puts what matters in a panel with a colour and a small drawing. There are thirty-six kinds, from Idea and Warning to Recipe and Travel.
- **Split.** ⌘D opens a page beside this one and asks which note it should hold, up to six. Drag the line between two to size them. `F` fills the window with one and puts them back.
- **Fold.** `z` closes a heading or a list item over what is under it, and `za` does all of them.
- **Colour.** Give headings a band across the page, and bold and italics a colour, from fourteen that suit the theme you are in.
- **Share.** ⇧⌘S sets a note as a picture, ready to copy or save. Leave out what you don’t want in it, and give it a theme of its own.
- **Capture.** A small sheet over any app takes a thought and puts it away.
- **Vim, built in.** Counts, macros, text objects and the system clipboard, and mappings of your own. Or turn it off and just type.
- **Your own keys.** Press them in Settings or write them in Lua, for anything Hush can do. Both change the same file.

<img src="web/clips/large.webp" alt="A note open in Hush with two pictures side by side" />

## Install

### Mac

Hush runs on Apple silicon and Intel, on macOS 15 or later.

1. Open [Hush.dmg](https://hush.srlgpta.xyz/Hush.dmg) and drag Hush to Applications.
2. Open Hush once. macOS will say it can’t check the app, because it isn’t notarized by Apple yet. Close that message.
3. In **System Settings → Privacy & Security**, choose **Open Anyway**.

<details>
<summary>Or allow it from the Terminal</summary>

```sh
xattr -dr com.apple.quarantine /Applications/Hush.app
```

</details>

#### With Homebrew

```sh
brew tap saral-gupta7/hush https://github.com/saral-gupta7/hush
brew install --cask saral-gupta7/hush/hush
```

Use the full name, since another app is also called hush there. Steps 2 and 3 above still apply. Hush updates itself; `brew upgrade --greedy` does it too.

### Windows

Open [Hush-Setup.exe](https://hush.srlgpta.xyz/Hush-Setup.exe), on 64-bit Windows 10 or 11. It installs for you alone, with no administrator needed. Windows may say it protected your PC, because Hush isn’t signed yet: choose **More info**, then **Run anyway**. To run it without installing, take [the zip](https://hush.srlgpta.xyz/Hush-windows-x86_64.zip).

### Linux

Ubuntu 22.04, Debian 12, Fedora 36 or anything newer, on Wayland or X11.

| | x86_64 | ARM |
| --- | --- | --- |
| Any distribution | [AppImage](https://hush.srlgpta.xyz/Hush-x86_64.AppImage) | [AppImage](https://hush.srlgpta.xyz/Hush-aarch64.AppImage) |
| Debian and Ubuntu | [deb](https://hush.srlgpta.xyz/hush_amd64.deb) | [deb](https://hush.srlgpta.xyz/hush_arm64.deb) |
| To unpack yourself | [tar.gz](https://hush.srlgpta.xyz/Hush-linux-x86_64.tar.gz) | [tar.gz](https://hush.srlgpta.xyz/Hush-linux-aarch64.tar.gz) |

An AppImage has to be allowed to run first (`chmod +x`). Install a deb with `sudo apt install ./hush_amd64.deb`.

### The first time

Hush asks where your notes live, which theme you like, which keys open quick capture, and whether you want Vim. Every step can be skipped. It suggests `~/Documents/Hush` and any Obsidian vaults it finds. A new folder gets one `Welcome.md`; a folder you already have is left as it is.

## Themes

![Twelve of the paintings that come with the themes](docs/themes.webp)

There are forty-three: eight classics, and thirty-five drawn from stories, each with its own painting, weather, emblem and words. ⇧⌘T opens them, and moving through the list tries each one on.

Every painting is original and drawn by the scripts in `Scripts/art`.

## Shortcuts

Press `?` in Normal mode, on home or while reading, or ⌘/ anywhere, for the full list, written with your system’s keys.

On Windows and Linux, Ctrl takes the place of ⌘. In Vim’s Normal mode the Ctrl keys Vim already uses, such as Ctrl+D and Ctrl+O, stay Vim’s, so Alt does these instead: Alt+D and Alt+Shift+D split, Alt+O opens a note in this tab, Alt+B is bold, Alt with an arrow moves between panes, and Alt with `=`, `−` or `0` sizes the text.

| Notes | |
| --- | --- |
| ⌘K | Find a note by name |
| ⇧⌘K | Search the text inside notes |
| ⌥⌘K | Search the open note’s folder |
| ⌘0 | A small list of notes and commands |
| ⌘O | Open a note in this tab |
| ⌘N / ⇧⌘N | New note / folder, after asking where |
| ⌘P | Pin or unpin |
| ⇧⌘H | Home |
| ⇧⌘Space | Capture a thought from any app; ⌘Return saves it |

| Writing | |
| --- | --- |
| ⌘B / ⌘I | Bold / italic |
| ⌘L | Turn the line, or every selected line, into a checkbox |
| ⌘Return | Tick or untick it |
| Tab / ⇧Tab | Nest a list item in or out |
| ⇧⌘I | Format the note |
| ⇧⌘R | Reading mode |
| ⇧⌘B | Change, size or remove this note’s banner |
| ⇧⌘L | Headings in this note |
| ⇧⌘C | Copy the block of code |
| ⇧⌘E | Insert a block |
| ⌘Y | Enlarge the picture |
| ⇧⌘S | Share the note as a picture |
| `z` / `za` | Fold what the cursor is in / everything, and back |

| Window | |
| --- | --- |
| ⌃Tab / ⌃⇧Tab, ⌘1–⌘9 | Move between tabs |
| ⌘D / ⇧⌘D | Split to the right / below |
| ⌃H ⌃J ⌃K ⌃L, or ⌥⌘ and an arrow | Move between panes |
| F, or ⇧⌘Return | Fill the window with this pane, and back |
| ⇧⌥⌘ and an arrow, or drag the line | Size the pane |
| ⌘W | Close the pane, or the tab |
| Drag a tab onto the page | Open it in that half or quarter |
| ⌘. | Only the page, until pressed again |
| ⌘\ or ⌃⌘S | Show or hide the sidebar (in the finder, its preview) |
| ⌘= / ⌘− / ⇧⌘0 | Zoom the whole app, or put it back |
| ⌃= / ⌃− / ⌃0 | Size of the note's text |
| ⇧⌘P | Run a command |
| ⇧⌘T / ⇧⌘F | Choose a theme / font |
| ⇧⌘O | Open a folder |
| ⇧⌘U | Look for a new version, or install it |

On the home page, bare keys work too: `j` `k` move, Return opens, `/` finds, `n` asks where a new note goes, `p` pins, `r` renames, `f` lists your folders, Tab goes to the next one, Escape goes up, ⌘⌫ deletes the open one (it asks first), `s` shows the sidebar, `c` makes the page compact, `D` hides or shows the dates, `d` moves a note to the Trash (it asks first), `v` picks several and `t` opens themes.

## Your own keys

In Settings, under Keymaps, choose New keymap. Press the keys, then type a few letters of what they should do: a command, a note, a theme, some text, or other keys. The new one is at the top of the shortcuts, on `?`.

The same keymaps are lines of Lua in `~/.config/hush/keymaps.lua`, or `%APPDATA%\Hush\keymaps.lua` on Windows. Hush reads the file again when you save it.

```lua
hush.keymap.set("i", "jk", "<Esc>")
hush.keymap.set("n", "cw", "yiw", { desc = "Copy the word" })
hush.keymap.set("*", "<D-S-j>", "<Cmd>today<CR>")

hush.keymap.set("n", "<leader>d", function()
  hush.insert(hush.date("%Y-%m-%d"))
end, { desc = "Today’s date" })
```

The modes are `n` Normal, `v` Visual, `i` typing, `h` home and `*` anywhere. `<D-…>` is ⌘ on a Mac and Ctrl elsewhere. Lines with `vim.keymap.set` work too. The Lua can’t read files, run programs or use the network. [The guide](https://hush.srlgpta.xyz/docs) has every key, command and function.

## Guide

**Home** lists your notes under the theme’s painting. The lights in it are the notes you worked on today, from midnight at the left to midnight at the right; click one to open it. The line under the search field says which folder you are in. Press its name, or `f`, for all of them: type a few letters or use the arrows, and Return opens one. The folders it is in stand before it, a press away, and Escape goes up too. Turn off *Picture on home* and a meter of days takes its place: rest on a bar to read its date and count, and click it, or press ← and →, to see only that day’s notes.

**Themes.** ⇧⌘T opens them, and moving through the list tries each one on. The story themes can be found by the show as well as by name.

**Art, and less of it.** A trace of the painting sits behind the top of a note, with the theme’s emblem in the corner. *Picture on home*, *Art behind notes*, *Weather* and *Blinking cursor* each have a switch in Settings.

**Picking several notes.** On home, `v` starts Visual mode. Move as usual, Space picks a note and goes to the next, `a` picks all of them, and `d` moves what you picked to the Trash after asking once. Escape leaves. If any of the notes changed on disk, none are moved.

**The compact page.** The *Compact* button at the top right, or `c`, turns home into a tight column of names with the groups at the side, and draws in the search field, the painting and the sidebar with it.

**A new note.** ⌘N opens a small sheet that starts in the folder you are in. Type a name and press Return. To put the note somewhere else, type a few letters of the folder and press Tab, and again for a folder inside it. `travel/ferry` works too. Backspace goes back up. ⇧⌘N makes a folder in the same way.

**In the same tab.** ⌘O opens a small search over the note, with the ones you were in last at the top. Return puts the chosen note in this tab, and ⌘Return opens it in a new one.

**Signs.** The small sign before a note says what is in it: a page, a picture, code, or a ring that fills as its checkboxes are ticked.

**Splits.** Drag a tab onto the page and the place it would take lights up: a side for half the window, then the top or bottom of a pane for a quarter. Drop it on the middle of a pane to swap the two. ⌘D opens an empty pane on the right and ⇧⌘D one below. Type a few letters in it to choose its note, or Escape to take it away again. You can have up to three across and three down, six in all. ⌃H, ⌃J, ⌃K and ⌃L move between panes in Normal mode, or at any time with Vim off. ⌥⌘ with an arrow always works. ⌘W closes a pane and leaves its note open in a tab.

**One pane, the whole window.** `F` in Normal mode fills the window with the pane you are in, and `F` again brings the others back. ⇧⌘Return does it at any time, with Vim off too, and so does the button at the top. With a count, after an operator, or with no split, `F` is still Vim’s.

**Sharing a note.** ⇧⌘S shows the note as a picture: its banner or the theme’s painting at the top, fading into the page, then the words as Hush draws them. Return copies it, `s` saves a PNG, `b` leaves the art out and Escape closes. Very long notes don’t fit in one picture, and Hush says so.

**Dates.** `D` on home, or *Dates on home* in Settings → Appearance, hides the dates beside your notes.

**Names and headings.** A note is called what its file is called. When its first heading says the same, it is shown once. When it says something else, the name stays above it in small type.

**Quick capture.** ⇧⌘Space opens a small sheet over whatever you are doing. ⌘Return saves it and Escape puts it down with the words still in it. By default it adds to `Inbox.md`; pick a folder in Settings → Capture and each thought becomes a note there. The shortcut can be changed in the same place. Hush has to be running. On Windows and Linux the default is shown in the same place, and on Linux it depends on the desktop: Hush says so if yours doesn’t allow it.

**Pictures.** `![](photo.png)` and `![[photo.png|400]]` show only the picture. Everything below is written into the note beside its name, so the file is never changed. With the cursor on a picture in Normal mode:

| Key | | Or |
| --- | --- | --- |
| Return or Space | See it across the window. ← and → go to the next one, Escape closes | Click it, or ⌘Y |
| `+` `-` `=` | Larger, smaller, its usual size | Drag any corner; double-click one for the usual size |
| `c` | Crop it where you see it, on the page or across the window: arrows move the frame, ⇧ with an arrow sizes it | The first button in its corner |
| `r` `f` | Rotate, flip | |
| `<` `>` | To the left, centre or right | Drag it sideways |
| `J` `K` | Put the next picture beside it, or give it its own line | Drag it onto another; drag the gap to change the split |
| `h` `j` `k` `l` | Along a row, and off its ends to the rest of the note | |
| `t` | Write a caption under it | The last button, or click the caption |
| `b` | A thin line around it, or none | |
| `D` | Dim it in three steps, then back | |
| `m` | Mark it up | The second button |
| `y` or ⌘C | Copy it as it is shown | |
| `x` | Remove it | |

With Vim off, ⌘Y opens the picture and the same letters work there, along with `s` to save a copy as it is shown. ⇧⌘P lists all of these by name.

**Captions and borders.** A caption stands under its picture, small and centred, and wraps with it. Return keeps what you typed, Escape drops it, and an empty one goes away. *Picture borders* in Settings → Writing puts a thin line around every picture, and `b` still decides for one. The link behind a picture is never shown while you write; *Show the picture’s text* in ⇧⌘P brings it up when you want to edit it by hand.

**Dimming.** A picture with a white background can be too bright on a dark page. `D` takes one down by 20, 40 or 60 percent, never further, so it can always be made out. *Dim pictures* in Settings → Writing does it for all of them, and `D` still decides for one.

**Marking up.** Each tool answers to its first letter, only while you are marking up: `a` arrow, `r` rectangle, `h` highlight, `b` blur, `t` text and `p` pen. After `t`, type and press Return; ⇧Return starts a new line, and `i`, or a click with the text tool, changes the words later. `c` opens the colours: `1` to `5` for the usual ones, the arrows for any other, or `#` and a hex code. `w` opens five widths for arrows, rectangles and the pen, and `[` `]` go thinner and thicker without it. Colour and width change the mark you picked and stay for the next ones. The arrow keys move what you picked, ⇧ with an arrow sizes it, Tab picks the next, `x` removes it and `u` undoes. Or choose a tool and drag. Return saves the whole thing as a new picture beside the original, such as `photo-marked.png`, and shows that one. Mark it again later and the marks are still separate. A blur is an average of what was under it, so the detail isn’t in the new file. It is still in the original.

**How it is written.** A crop is `photo.png#xywh=percent:10,0,50,50`, and a turn adds `&rotate=90`. A border is `#align=left&border=1`, and dimming is `#align=left&dim=40`. A caption is the link’s title, `![](photo.png "By the river")`, or `![[photo.png|By the river]]`. Pictures in a row are on one line of the note. Other apps show the whole picture.

**Blocks.** ⇧⌘E opens the kinds with their colours and drawings. Type a few letters or use the arrows, and Return puts it in. With lines selected they go inside it, and with the cursor in a block its kind changes; pressing its sign does that too. In the file it is a callout, `> [!idea] A title`, which Obsidian and GitHub also read, and Obsidian’s own names, such as `bug` and `abstract`, work here.

**Tables.** ⇧⌘M starts one, and so does Return after a line such as `| Name | Price |`. Click a cell to write in it. Tab and ⇧Tab go to the next cell and the one before, and Return goes down; at the end both add a row. With the pointer over a table, the strips along its right and lower edges add a column or a row, and the buttons above it do the rest. With Vim on, `h` `j` `k` `l` walk from cell to cell, `o` adds a row, `dd`, `yy` and `p` work on whole rows, and ⌥↑ and ⌥↓ move one. The file keeps an ordinary Markdown table, set in straight columns. ⇧⌘J, or *Tables keep their shape* in Settings → Writing, shows the text of a table instead while the cursor is in it.

**Done, or not.** A column named *Done* has a box in every row. Click it, or press ⌘↵ anywhere in the row. *Table: Done column* in ⇧⌘P adds one. A box is `[x]` in the file, and an empty cell or `[ ]` is not done.

**Progress bars.** ⇧⌘G puts one at the end of the line, or in the cell you are in. Drag it with the mouse, or click its number and type: `60`, `60%` or `3/10`. ↑ and ↓ change it by one while you type, and by ten with ⇧. With Vim on and the cursor on a bar, `+` and `-` step it, Return types its number and `x` removes it. In the file it is `[60%]` or `[3/10]`.

**Formatting.** ⇧⌘I, or `:format`, puts the note in order: even indents, one kind of bullet, numbers that count, a blank line around headings, and tables in straight columns. What it says stays as it was, code and front matter are left alone, and `u` or ⌘Z takes it back. To have it done each time you save with ⌘S or leave a note you changed, turn on *Format on save* in Settings → Writing. It is off to begin with.

**Code.** The button in the corner of a code block copies what is in it, as does ⇧⌘C with the cursor inside.

**Your own banner.** Settings → Appearance → Banner puts your photo on home in place of the painting, or over the open note. Drag it into place, zoom with the slider, and pull its lower edge to change the height; ⇧⌘B does the same for the open note, and so does the button at the end of the line with its name: `c` changes the picture, `r` moves and sizes it, `e` picks how its lower edge ends, `d` removes it. The edges are Fade, Mist, Halo, Dots, Blinds and Straight. Hush keeps its own copy of the picture, away from your notes.

**Glass.** *Translucency* in Settings → Appearance says how much of your desktop shows through.

**Line numbers** are off to begin with. `:set nu` and `:set nonu`, or the switch in Settings → Writing, turn them on and off. `:set rnu` counts them from the line you are on, and `:set nornu` stops.

**Lists.** Each level has a bullet of its own shape, and a line too long for the page goes on under its first word. *Indent* in Settings → Writing sets how far in each level stands. It changes how the note looks, not the file.

**Folds** belong to headings and list items. `z` waits a moment in case it is the start of `zz`, `zt` or `zb`, which do what they do in Vim. `zo` and `zc` open and close one, `zR` and `zM` all of them.

**The name** of the file stands over the page, small and apart from what you write. It is never taken from your first heading, unless the note hasn’t been given a name yet. The button beside it adds or changes the note’s banner.

**The hush.** ⌘. leaves only the page, until you press it again. Nothing hides by itself. The paragraphs you aren’t in are dimmed meanwhile; *Soft paragraphs* in Settings → Writing turns that off.

**Reading.** ⇧⌘R sets the note for reading, with nothing to edit by mistake. Scroll past its heading and it stays in the middle of the bar; click it to go back to the top. It does the same in the hush (⌘.), where the rest of the bar is gone.

**Fonts.** ⇧⌘F lists nine sans-serif faces that come with Hush, then the ones on your computer. Moving through the list tries each one on. Code always keeps a fixed-width face, so its columns line up.

**Deleting a folder.** Rest on one in the list or the sidebar and press the bin, or open it and press the bin at the end of its line. ⌘⌫ does the same from the keyboard. Hush says how many notes and other files are inside, asks, and moves it all to the Trash.

**The sidebar** holds your folders, joined by pinned and recent notes while a note is open. It starts closed; ⌘\ or ⌃⌘S slides it in and out. It needs a window at least 820 points wide.

**Searching.** ⌘0 opens a small list over whatever you are in, with notes and commands together. Return opens, and ⌘Return opens in this tab. ⌘K looks through names. ⇧⌘K looks for your words inside the notes, from anywhere, and switches a search that is already open. ⌥⌘K does the same in the folder of the note you are in and the folders inside it; press it again, or Backspace on an empty search, to look everywhere. With Vim on, a keymap of yours for Escape, such as `jk`, goes from the search to its results: `j` `k` move, `g` `G` jump, `l` or Return opens and `i` types again.

**When you ask.** ⇧⌘P also has *Headings in this note* (⇧⌘L), *Notes that link here* and *Today’s note*, which goes into a Journal or Daily folder if you have one.

**Files.** Hush shows `.md` and `.markdown` files only, and skips hidden files, symlinks and attachment folders. A new note goes into the folder you are looking at and keeps the name you give it, or takes one from its first line if you gave none. To rename a note, click its title and type; Return saves the new name and Escape keeps the old one. Pasted and dropped images go into `attachments/`. One put into a list or a heading takes the line below, so the bullet keeps its words.

**Saving** is automatic. If a file changed on disk while you were editing, Hush keeps your text and offers to save a copy. If an open note is deleted elsewhere, it offers to restore it.

**Settings** (⌘,) are grouped under headers down the side: Themes, Appearance, Writing, Colours, Finding, Keymaps, Capture, Folder, Updates, and This note when one is open. Tab moves between them, and `h` `l` change a value. They are stored in `~/Library/Application Support/Hush` on a Mac, `%APPDATA%\Hush` on Windows and `~/.config/hush` on Linux.

**Updates.** About once a day Hush reads the number of the latest version from hush.srlgpta.xyz. It sends nothing about you or your notes. When there is a new one a small card says so, once. ⇧⌘U downloads it, checks that it is the file that was published, and puts it in place of the old one; it starts the next time you open Hush, or right away if you choose Restart. On Windows and Linux it opens the download page instead. If you leave the card, Hush doesn’t bring that version up again, and the update waits in Settings → Updates. The same place turns the check off.

If your notes folder goes missing, for example because a drive isn’t connected, Hush says so and lets you look again, choose another folder, or start a new one.

<details>
<summary><b>Markdown</b></summary>

Headings, emphasis, highlights, links, wiki links, tags, quotes, code, front matter and [blocks](#guide) are drawn as you type. An opening `# Title` is set large at the top of the page. Marks come back when the cursor touches them. Return continues a list, and Return on an empty item ends it. Tables are set in columns, with the alignment their second line asks for, and `[60%]` or `[3/10]` at the end of a line is a [progress bar](#guide).

</details>

<details>
<summary><b>Vim</b></summary>

Existing notes open in Normal mode and new ones in Insert mode. A block cursor, a thin bar and a coloured word at the foot of the page show the mode.

Hush has normal, insert, replace, visual and visual-line modes, with counts, operators, text objects, registers, marks, macros, the jump list, dot repeat, `/` and `*` search and `:s`. `space t` makes a checkbox and `space x` ticks it. `ZZ`, `:w`, `:q`, `:wq` and `gt` handle files and tabs. Yanks and deletes use the system clipboard. Visual block mode, folds and Vimscript are not included.

Mappings are yours to make: see [Your own keys](#your-own-keys). Neovim plugins don’t run.

</details>

## Build from source

You need stable Rust, and on a Mac the Xcode Command Line Tools, on Windows the Visual Studio C++ build tools, or on Linux `libxkbcommon-dev` and `libwayland-dev`. The first build also compiles Rune.

```sh
cargo run --locked               # run a development build
./Scripts/bundle_app.sh          # dist/Hush.app, on a Mac
./Scripts/bundle_app.sh --dmg    # and dist/Hush.dmg
./Scripts/bundle_app.sh --preview  # dist/Hush Preview.app, with its own preferences
```

The script builds for both Apple Silicon and Intel once you have run `rustup target add x86_64-apple-darwin`.

The packages for Windows and Linux are made, installed and started by `.github/workflows/build.yml`. `HUSH_SCENE_OS=windows` or `linux` draws a scene with that system’s keys.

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

A build with the `scenes` feature can also draw any screen to a file without opening a window:

```sh
cargo run --locked --features scenes -- --scene library --size 1180x780 --scale 2 --settle --snap target/library.png
```

Scenes include `library`, `compact-list`, `visual`, `rename`, `trash-many`, `editor`, `alone`, `reading`, `titled`, `deep`, `insert`, `tabs`, `finder`, `home-search`, `inside`, `themes`, `fonts`, `settings`, `keys`, `folders`, `folder-deep`, `welcome`, `welcome-theme`, `welcome-capture`, `welcome-keys`, `day`, `splits`, `six`, `carry`, `capture`, `outline`, `pictures`, `cropping`, `framing`, `photos`, `missing` and `error`. `row`, `large`, `markup`, `markup-ink`, `markup-width`, `captions`, `captions-read`, `captions-share`, `picture-list`, `cropping-large`, `blocks`, `blocks-read`, `blocks-light`, `block-picker`, `headings`, `folder-search`, `code`, `here`, `launch`, `tables`, `grid`, `grid-type`, `grid-read`, `grid-light`, `update`, `share`, `named`, `full`, `no-dates` and the `shot-` ones for the site are there too. `HUSH_SCENE_THEME` and `HUSH_SCENE_FONT` change how they look.

<details>
<summary><b>Where things are</b></summary>

| Path | |
| --- | --- |
| `src/lib.rs` | App state, palette and shared controls |
| `src/workspace.rs` | Keys, actions, tabs and saving |
| `src/os.rs` | What differs between Mac, Windows and Linux |
| `src/meter.rs` | The mark, the meter of days and the position track |
| `src/worlds.rs`, `src/weather.wgsl` | Theme paintings, emblems and weather |
| `src/quiet.rs` | The hush |
| `src/library.rs`, `src/sidebar.rs` | Home page and sidebar |
| `src/panes.rs` | Splits |
| `src/share.rs` | Notes as pictures to share |
| `src/pictures.rs`, `src/rows.rs` | Pictures in notes, rows of them, and your own banners |
| `src/studio.rs`, `sky/src/marks.rs` | Large pictures, marking up, copying and saving them |
| `src/update.rs` | New versions |
| `src/jot.rs` | Quick capture and its window |
| `src/lists.rs` | Headings, links, today's note and empty folders |
| `src/editor.rs`, `src/tables.rs`, `src/vim.rs` | Markdown drawing, tables and Vim |
| `src/keymap.rs`, `src/binds.rs` | Your own keys: the Lua file, and the windows in Settings |
| `src/blocks.rs`, `src/kinds.rs` | Blocks, and their kinds, colours and drawings |
| `src/grid.rs`, `src/bars.rs` | Writing in tables, boxes to tick, and progress bars |
| `src/tidy.rs` | The formatter |
| `src/finder.rs`, `src/panels.rs` | Finder, settings, pickers and dialogs |
| `src/welcome.rs` | First run and the missing-folder page |
| `src/vault.rs` | Files and preferences |
| `assets/`, `Scripts/` | Themes, paintings, fonts, icon and bundling |
| `Casks/hush.rb` | The Homebrew cask |
| `web/`, `Scripts/site.py`, `Scripts/clips.py` | The website, and the pictures and short films it shows |

</details>

## Contributing

Issues and pull requests are welcome. For anything larger than a fix, open an issue first so we can agree on the shape of it. Please run the checks above before you send a change.

## Licence

[MIT](LICENSE) © 2026 [Saral Gupta](https://x.com/srlgpt_a). It covers the code, paintings and emblems.

Built on [Rune](https://github.com/anomalyco/rune), also MIT. Geist, Geist Mono, Inter, Host Grotesk, Instrument Sans, Figtree, Hanken Grotesk, Onest, Manrope and DM Sans are bundled under the SIL Open Font License; see `assets/fonts/`.

The story themes are fan tributes. They are not connected to or endorsed by the owners of those stories, whose names and marks remain their own.
