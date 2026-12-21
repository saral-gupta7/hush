import Foundation
import Testing
@testable import HushCore

@Suite("Neovim Config Loader")
struct NeovimConfigLoaderTests {

    @Test("Parses LazyVim keymaps, active colorscheme, and markdown reading mode")
    func parsesNeovimDirectory() throws {
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("hush-nvim-test-\(UUID().uuidString)")
        let luaConfig = tmp.appendingPathComponent("lua/config", isDirectory: true)
        let luaPlugins = tmp.appendingPathComponent("lua/plugins", isDirectory: true)
        try FileManager.default.createDirectory(at: luaConfig, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: luaPlugins, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmp) }

        try "{}".write(to: tmp.appendingPathComponent("lazyvim.json"), atomically: true, encoding: .utf8)

        let initLua = """
        require("config.lazy")
        vim.keymap.set("n", "<leader>mr", function()
          local saved = vim.b[ev.buf].reading_mode_saved
        end, { desc = "Toggle markdown reading mode" })
        """
        try initLua.write(to: tmp.appendingPathComponent("init.lua"), atomically: true, encoding: .utf8)

        let keymapsLua = """
        local keymap = vim.keymap
        -- keymap.set("i", "jj", "<Esc>") -- commented out, must be ignored
        keymap.set("i", "jk", "<Esc>")
        keymap.set("n", "cw", "yiw", { desc = "Copy word" })
        keymap.set("n", "cp", '"_ci"<C-r>"<Esc>', { desc = "Replace inside quotes" })
        keymap.set({ "n", "v" }, "H", "^", { desc = "Line start" })
        """
        try keymapsLua.write(to: luaConfig.appendingPathComponent("keymaps.lua"), atomically: true, encoding: .utf8)

        let colorschemeLua = """
        -- return { "ribru17/bamboo.nvim" }
        return {
          {
            "folke/tokyonight.nvim",
            opts = { style = "night" }
          },
          {
            "LazyVim/LazyVim",
            opts = { colorscheme = "tokyonight" }
          }
        }
        """
        try colorschemeLua.write(to: luaPlugins.appendingPathComponent("colorscheme.lua"), atomically: true, encoding: .utf8)

        let loader = NeovimConfigLoader()
        let snap = loader.load(from: tmp.path)

        #expect(snap.detected == true)
        #expect(snap.isLazyVim == true)
        #expect(snap.leaderKey == " ")
        #expect(snap.detectedColorscheme == "tokyonight-night")
        #expect(snap.readingModeShortcut == "<leader>mr")
        #expect(snap.keymaps.contains { $0.mode == "i" && $0.lhs == "jk" && $0.rhs == "<Esc>" })
        #expect(!snap.keymaps.contains { $0.lhs == "jj" })
        #expect(snap.keymaps.contains { $0.mode == "n" && $0.lhs == "cw" && $0.rhs == "yiw" })
        #expect(snap.keymaps.contains { $0.mode == "n" && $0.lhs == "cp" && $0.rhs == "\"_ci\"<C-r>\"<Esc>" })
        #expect(snap.keymaps.contains { $0.mode == "n" && $0.lhs == "H" && $0.rhs == "^" })
        #expect(snap.keymaps.contains { $0.mode == "v" && $0.lhs == "H" && $0.rhs == "^" })
    }

    @Test("Handles missing Neovim directory gracefully")
    func missingDirectoryReturnsEmptySnapshot() {
        let loader = NeovimConfigLoader()
        let snap = loader.load(from: "/nonexistent/path/\(UUID().uuidString)")
        #expect(snap.detected == false)
        #expect(snap.keymaps.isEmpty)
        #expect(snap.leaderKey == " ")
    }

    @Test("Maps Neovim colorschemes to Hush themes accurately")
    func matchesNeovimThemes() {
        #expect(HushTheme.matchingNeovimColorscheme("tokyonight-night")?.id == "tokyo-night")
        #expect(HushTheme.matchingNeovimColorscheme("tokyonight-storm")?.id == "tokyo-storm")
        #expect(HushTheme.matchingNeovimColorscheme("tokyonight-day")?.id == "tokyo-day")
        #expect(HushTheme.matchingNeovimColorscheme("bamboo")?.id == "bamboo")
        #expect(HushTheme.matchingNeovimColorscheme("vague")?.id == "vague")
        #expect(HushTheme.matchingNeovimColorscheme("gruvbox")?.id == "gruvbox-dark")
        #expect(HushTheme.matchingNeovimColorscheme("gruvbox-light")?.id == "gruvbox-light")
        #expect(HushTheme.matchingNeovimColorscheme("rose-pine-dawn")?.id == "rose-pine-dawn")
        #expect(HushTheme.matchingNeovimColorscheme("catppuccin-latte")?.id == "catppuccin-latte")
        #expect(HushTheme.allThemes.count == 18)
    }
}
