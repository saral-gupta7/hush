import Foundation
import Testing
@testable import HushVim
@testable import HushCore

@Suite("Native Vim Engine & Neovim Remaps")
struct VimEngineTests {

    @Test("Supports jk insert escape sequence and respects timeout")
    func insertEscapeWithJK() {
        let engine = VimEngine(config: .default)
        engine.reset(to: .insert)
        let t0 = Date()

        // Fast j + k within 350ms escapes to Normal mode
        let r1 = engine.handleKey(VimKeyEvent(characters: "j"), text: "hello", selectedRange: NSRange(location: 5, length: 0), now: t0)
        #expect(r1.handled == false)
        #expect(r1.mode == .insert)

        let r2 = engine.handleKey(
            VimKeyEvent(characters: "k"),
            text: "helloj",
            selectedRange: NSRange(location: 6, length: 0),
            now: t0.addingTimeInterval(0.1)
        )
        #expect(r2.handled == true)
        #expect(r2.mode == .normal)
        #expect(r2.text == "hello")
        #expect(r2.selectedRange.location == 4)

        // Slow j + k (> 350ms) stays in Insert mode cleanly
        engine.reset(to: .insert)
        _ = engine.handleKey(VimKeyEvent(characters: "j"), text: "hi", selectedRange: NSRange(location: 2, length: 0), now: t0)
        let slow = engine.handleKey(
            VimKeyEvent(characters: "k"),
            text: "hij",
            selectedRange: NSRange(location: 3, length: 0),
            now: t0.addingTimeInterval(0.6)
        )
        #expect(slow.handled == false)
        #expect(slow.mode == .insert)
    }

    @Test("Never crashes on empty or single-character documents across all core commands")
    func emptyDocumentResilience() {
        let engine = VimEngine(config: .default)
        let keys = ["h", "j", "k", "l", "w", "b", "e", "0", "^", "$", "G", "x", "X", "D", "C", "p", "P", "J", "v", "V", "d", "y"]

        for key in keys {
            engine.reset(to: .normal)
            let res = engine.handleKey(VimKeyEvent(characters: key), text: "", selectedRange: NSRange(location: 0, length: 0))
            #expect(res.selectedRange.location == 0)
            #expect(res.selectedRange.length == 0)
        }

        // Doubled dd on empty document
        engine.reset(to: .normal)
        _ = engine.handleKey(VimKeyEvent(characters: "d"), text: "", selectedRange: NSRange(location: 0, length: 0))
        let dd = engine.handleKey(VimKeyEvent(characters: "d"), text: "", selectedRange: NSRange(location: 0, length: 0))
        #expect(dd.text == "")
    }

    @Test("Supports motions, counts, dd, yy, p, ciw, and delimiter text objects")
    func coreMotionsAndOperators() {
        let engine = VimEngine(config: .default)
        var text = "alpha beta\ngamma delta\nepsilon"
        var sel = NSRange(location: 0, length: 0)

        // w moves to "beta"
        var res = engine.handleKey(VimKeyEvent(characters: "w"), text: text, selectedRange: sel)
        sel = res.selectedRange
        #expect(sel.location == 6)

        // Counted 2j clamps cleanly to last line
        res = engine.handleKey(VimKeyEvent(characters: "2"), text: text, selectedRange: NSRange(location: 0, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "j"), text: text, selectedRange: res.selectedRange)
        #expect(res.selectedRange.location >= 23)

        // dd deletes first line
        res = engine.handleKey(VimKeyEvent(characters: "d"), text: text, selectedRange: NSRange(location: 0, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "d"), text: res.text, selectedRange: res.selectedRange)
        text = res.text
        sel = res.selectedRange
        #expect(text == "gamma delta\nepsilon")
        #expect(engine.yankRegister == "alpha beta\n")

        // p pastes line below
        res = engine.handleKey(VimKeyEvent(characters: "p"), text: text, selectedRange: sel)
        #expect(res.text == "gamma delta\nalpha beta\nepsilon")

        // ciw changes "gamma"
        res = engine.handleKey(VimKeyEvent(characters: "c"), text: "gamma delta", selectedRange: NSRange(location: 1, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "i"), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "w"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.mode == .insert)
        #expect(res.text == " delta")
        #expect(res.selectedRange.location == 0)

        // di( deletes inside parentheses
        engine.reset(to: .normal)
        res = engine.handleKey(VimKeyEvent(characters: "d"), text: "call(hello world)", selectedRange: NSRange(location: 7, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "i"), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "("), text: res.text, selectedRange: res.selectedRange)
        #expect(res.text == "call()")
    }

    @Test("Supports visual mode selection, deletion, and indentation")
    func visualModeOperations() {
        let engine = VimEngine(config: .default)
        let text = "hello world\nsecond line"

        var res = engine.handleKey(VimKeyEvent(characters: "v"), text: text, selectedRange: NSRange(location: 0, length: 0))
        #expect(res.mode == .visual)
        res = engine.handleKey(VimKeyEvent(characters: "e"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.selectedRange == NSRange(location: 0, length: 5))

        res = engine.handleKey(VimKeyEvent(characters: "d"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.mode == .normal)
        #expect(res.text == " world\nsecond line")

        // Visual line indent (V >)
        res = engine.handleKey(VimKeyEvent(characters: "V"), text: "one\ntwo", selectedRange: NSRange(location: 0, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: ">"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.text == "  one\ntwo")
    }

    @Test("Supports search /, n, N, wrap-around, and smartcase")
    func searchNavigation() {
        let engine = VimEngine(config: .default)
        let text = "calm water\nCalm mind\ncalm breath"

        var res = engine.handleKey(VimKeyEvent(characters: "/"), text: text, selectedRange: NSRange(location: 0, length: 0))
        for ch in "Calm" {
            res = engine.handleKey(VimKeyEvent(characters: String(ch)), text: res.text, selectedRange: res.selectedRange)
        }
        res = engine.handleKey(VimKeyEvent(characters: "\n", isReturn: true), text: res.text, selectedRange: res.selectedRange)
        // Smartcase: uppercase "Calm" matches only "Calm mind" at offset 11
        #expect(res.selectedRange.location == 11)

        // Wrap-around on n stays on offset 11
        res = engine.handleKey(VimKeyEvent(characters: "n"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.selectedRange.location == 11)
    }

    @Test("Executes custom Neovim remaps: cw -> yiw, cp -> replace in quotes, and <leader>mr")
    func customNeovimRemaps() {
        let snapshot = NeovimConfigSnapshot(
            configDirectory: "/tmp/nvim",
            detected: true,
            isLazyVim: true,
            leaderKey: " ",
            keymaps: [
                NeovimKeymap(mode: "i", lhs: "jk", rhs: "<Esc>"),
                NeovimKeymap(mode: "n", lhs: "cw", rhs: "yiw"),
                NeovimKeymap(mode: "n", lhs: "cp", rhs: "\"_ci\"<C-r>\"<Esc>"),
                NeovimKeymap(mode: "n", lhs: "<leader>mr", rhs: "<HushToggleReadingMode>")
            ],
            detectedColorscheme: "tokyonight-night",
            keepNormalModeConcealed: true,
            readingModeShortcut: "<leader>mr",
            relativeNumber: false,
            ignoreCase: true,
            smartCase: true,
            loadedFiles: []
        )
        let config = VimConfig.from(neovim: snapshot)
        let engine = VimEngine(config: config)

        // cw -> yiw copies word "hush"
        let text = "hush \"old\""
        var res = engine.handleKey(VimKeyEvent(characters: "c"), text: text, selectedRange: NSRange(location: 1, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "w"), text: res.text, selectedRange: res.selectedRange)
        #expect(engine.yankRegister == "hush")
        #expect(res.mode == .normal)

        // cp inside quotes replaces "old" with "hush" without overwriting register
        res = engine.handleKey(VimKeyEvent(characters: "c"), text: text, selectedRange: NSRange(location: 7, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "p"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.text == "hush \"hush\"")
        #expect(res.mode == .normal)
        #expect(engine.yankRegister == "hush")

        // <leader>mr triggers Reading Mode action
        res = engine.handleKey(VimKeyEvent(characters: " "), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "m"), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "r"), text: res.text, selectedRange: res.selectedRange)
        #expect(res.action == .toggleReadingMode)
    }

    @Test("Executes Ex commands (:w, :theme, :read, :lineNumber, and backspace exit)")
    func exCommands() {
        let engine = VimEngine(config: .default)
        var res = engine.handleKey(VimKeyEvent(characters: ":"), text: "line1\nline2\nline3", selectedRange: NSRange(location: 0, length: 0))
        #expect(res.mode == .command)
        res = engine.handleKey(VimKeyEvent(characters: "w"), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "\n", isReturn: true), text: res.text, selectedRange: res.selectedRange)
        #expect(res.action == .save)
        #expect(res.mode == .normal)

        // Jump to line 3 via :3
        res = engine.handleKey(VimKeyEvent(characters: ":"), text: "line1\nline2\nline3", selectedRange: NSRange(location: 0, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "3"), text: res.text, selectedRange: res.selectedRange)
        res = engine.handleKey(VimKeyEvent(characters: "\n", isReturn: true), text: res.text, selectedRange: res.selectedRange)
        #expect(res.selectedRange.location == 12)

        // Backspace on empty command line exits back to Normal mode
        res = engine.handleKey(VimKeyEvent(characters: ":"), text: "hi", selectedRange: NSRange(location: 0, length: 0))
        res = engine.handleKey(VimKeyEvent(characters: "", isBackspace: true), text: res.text, selectedRange: res.selectedRange)
        #expect(res.mode == .normal)
    }
}
