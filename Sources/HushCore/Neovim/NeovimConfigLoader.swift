import Foundation

public struct NeovimKeymap: Identifiable, Hashable, Sendable {
    public var id: String { "\(mode):\(lhs)->\(rhs)" }
    public let mode: String       // "n", "i", "v", "x"
    public let lhs: String        // e.g. "jk", "cw", "<leader>mr"
    public let rhs: String        // e.g. "<Esc>", "yiw", "<HushReadingMode>"
    public let description: String?
    public let sourceFile: String

    public init(mode: String, lhs: String, rhs: String, description: String? = nil, sourceFile: String = "") {
        self.mode = mode
        self.lhs = lhs
        self.rhs = rhs
        self.description = description
        self.sourceFile = sourceFile
    }
}

public struct NeovimConfigSnapshot: Equatable, Sendable {
    public let configDirectory: String
    public let detected: Bool
    public let isLazyVim: Bool
    public let leaderKey: String
    public let keymaps: [NeovimKeymap]
    public let detectedColorscheme: String?
    public let keepNormalModeConcealed: Bool
    public let readingModeShortcut: String?
    public let relativeNumber: Bool
    public let ignoreCase: Bool
    public let smartCase: Bool
    public let loadedFiles: [String]

    public static let empty = NeovimConfigSnapshot(
        configDirectory: AppSettings.defaultNeovimConfigPath,
        detected: false,
        isLazyVim: false,
        leaderKey: " ",
        keymaps: [],
        detectedColorscheme: nil,
        keepNormalModeConcealed: true,
        readingModeShortcut: "<leader>mr",
        relativeNumber: false,
        ignoreCase: true,
        smartCase: true,
        loadedFiles: []
    )
}

/// Reads and parses a user's local `~/.config/nvim` Lua configuration (following symlinks)
/// so Hush's native Vim engine automatically inherits their leader key, insert escape
/// sequences (e.g. `jk` -> `<Esc>`), normal/visual remaps, Markdown reading mode shortcut,
/// and preferred colorscheme.
public struct NeovimConfigLoader: Sendable {
    public init() {}

    public func load(from directoryPath: String = AppSettings.defaultNeovimConfigPath) -> NeovimConfigSnapshot {
        let fm = FileManager.default
        let expanded = (directoryPath as NSString).expandingTildeInPath
        let rootURL = URL(fileURLWithPath: expanded).resolvingSymlinksInPath()

        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: rootURL.path, isDirectory: &isDir), isDir.boolValue else {
            return NeovimConfigSnapshot(
                configDirectory: expanded,
                detected: false,
                isLazyVim: false,
                leaderKey: " ",
                keymaps: [],
                detectedColorscheme: nil,
                keepNormalModeConcealed: true,
                readingModeShortcut: "<leader>mr",
                relativeNumber: false,
                ignoreCase: true,
                smartCase: true,
                loadedFiles: []
            )
        }

        let isLazyVim = fm.fileExists(atPath: rootURL.appendingPathComponent("lazyvim.json").path)
        var leaderKey = isLazyVim ? " " : "\\"
        var keymaps: [NeovimKeymap] = []
        var detectedColorscheme: String?
        var keepNormalModeConcealed = true
        var readingModeShortcut: String?
        var relativeNumber = false
        var ignoreCase = true
        var smartCase = true
        var loadedFiles: [String] = []

        let candidateFiles = collectLuaFiles(in: rootURL)
        for fileURL in candidateFiles {
            guard let raw = try? String(contentsOf: fileURL, encoding: .utf8) else { continue }
            let relativeName = fileURL.path.replacingOccurrences(of: rootURL.path + "/", with: "")
            loadedFiles.append(relativeName)

            let stripped = stripLuaLineComments(raw)

            // Leader key detection: vim.g.mapleader = " "
            if let leader = matchFirst(in: stripped, pattern: #"vim\.g\.mapleader\s*=\s*["']([^"']+)["']"#) {
                leaderKey = leader
            }

            // Options detection
            if stripped.contains("relativenumber = true") || stripped.contains("relativenumber=true") {
                relativeNumber = true
            }
            if stripped.contains("ignorecase = false") {
                ignoreCase = false
            }
            if stripped.contains("smartcase = false") {
                smartCase = false
            }

            // Markdown conceal & reading mode detection
            if stripped.contains("anti_conceal") && stripped.contains("enabled = false") {
                keepNormalModeConcealed = true
            }
            if stripped.contains("reading_mode") {
                if let lhs = matchFirst(
                    in: stripped,
                    pattern: #"keymap\.set\(\s*["']n["']\s*,\s*["']([^"']+)["']\s*,\s*function\("#
                ) {
                    readingModeShortcut = lhs
                    keymaps.append(NeovimKeymap(
                        mode: "n",
                        lhs: lhs,
                        rhs: "<HushToggleReadingMode>",
                        description: "Toggle Markdown reading mode",
                        sourceFile: relativeName
                    ))
                }
            }

            // Colorscheme detection (prefer plugins/colorscheme.lua over example.lua)
            if !relativeName.contains("example") {
                if let cs = detectColorscheme(in: stripped) {
                    detectedColorscheme = cs
                }
            }

            // Parse string-to-string keymaps:
            // keymap.set("i", "jk", "<Esc>")
            // vim.keymap.set("n", "cw", "yiw", { desc = "..." })
            // vim.keymap.set({ "n", "v" }, "H", "^")
            let parsed = parseKeymaps(in: stripped, sourceFile: relativeName)
            keymaps.append(contentsOf: parsed)
        }

        // Deduplicate preserving latest definition
        var seen = Set<String>()
        var deduped: [NeovimKeymap] = []
        for map in keymaps.reversed() {
            let key = "\(map.mode):\(map.lhs)"
            if !seen.contains(key) {
                seen.insert(key)
                deduped.append(map)
            }
        }
        deduped.reverse()

        return NeovimConfigSnapshot(
            configDirectory: expanded,
            detected: true,
            isLazyVim: isLazyVim,
            leaderKey: leaderKey,
            keymaps: deduped,
            detectedColorscheme: detectedColorscheme,
            keepNormalModeConcealed: keepNormalModeConcealed,
            readingModeShortcut: readingModeShortcut ?? "<leader>mr",
            relativeNumber: relativeNumber,
            ignoreCase: ignoreCase,
            smartCase: smartCase,
            loadedFiles: loadedFiles
        )
    }

    private func collectLuaFiles(in rootURL: URL) -> [URL] {
        let fm = FileManager.default
        var results: [URL] = []
        let initURL = rootURL.appendingPathComponent("init.lua").resolvingSymlinksInPath()
        if fm.fileExists(atPath: initURL.path) {
            results.append(initURL)
        }

        let luaDir = rootURL.appendingPathComponent("lua").resolvingSymlinksInPath()
        if let enumerator = fm.enumerator(at: luaDir, includingPropertiesForKeys: [.isRegularFileKey]) {
            var nested: [URL] = []
            while let item = enumerator.nextObject() as? URL {
                let resolved = item.resolvingSymlinksInPath()
                if resolved.pathExtension == "lua" && !resolved.lastPathComponent.hasPrefix("example") {
                    nested.append(resolved)
                }
            }
            nested.sort { $0.path < $1.path }
            results.append(contentsOf: nested)
        }
        return results
    }

    public func stripLuaLineComments(_ source: String) -> String {
        var output: [String] = []
        for line in source.split(separator: "\n", omittingEmptySubsequences: false) {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("--") {
                continue
            }
            output.append(String(line))
        }
        return output.joined(separator: "\n")
    }

    private func detectColorscheme(in stripped: String) -> String? {
        let patterns = [
            #"colorscheme\s*=\s*["']([^"']+)["']"#,
            #"vim\.cmd\.colorscheme\(\s*["']([^"']+)["']\s*\)"#,
            #"colorscheme\s+([a-zA-Z0-9_-]+)"#
        ]
        for pattern in patterns {
            if let scheme = matchFirst(in: stripped, pattern: pattern) {
                if scheme.lowercased() == "tokyonight",
                   let style = matchFirst(in: stripped, pattern: #"style\s*=\s*["']([^"']+)["']"#) {
                    return "tokyonight-\(style.lowercased())"
                }
                return scheme
            }
        }
        return nil
    }

    private func parseKeymaps(in stripped: String, sourceFile: String) -> [NeovimKeymap] {
        var maps: [NeovimKeymap] = []

        // Single mode: keymap.set("i", "jk", "<Esc>" ...)
        // Supports single-quoted or double-quoted rhs cleanly (like '"_ci"<C-r>"<Esc>')
        let singleModePattern = #"(?:vim\.)?keymap\.set\(\s*["']([nivxsc])["']\s*,\s*(?:"([^"]+)"|'([^']+)')\s*,\s*(?:"([^"]+)"|'([^']+)')([^\)]*)\)"#
        if let regex = try? NSRegularExpression(pattern: singleModePattern) {
            let ns = stripped as NSString
            let matches = regex.matches(in: stripped, range: NSRange(location: 0, length: ns.length))
            for m in matches {
                let mode = ns.substring(with: m.range(at: 1))
                let lhs = m.range(at: 2).location != NSNotFound
                    ? ns.substring(with: m.range(at: 2))
                    : ns.substring(with: m.range(at: 3))
                let rhs = m.range(at: 4).location != NSNotFound
                    ? ns.substring(with: m.range(at: 4))
                    : ns.substring(with: m.range(at: 5))
                let tail = m.range(at: 6).location != NSNotFound ? ns.substring(with: m.range(at: 6)) : ""
                let desc = matchFirst(in: tail, pattern: #"desc\s*=\s*["']([^"']+)["']"#)
                maps.append(NeovimKeymap(mode: mode, lhs: lhs, rhs: rhs, description: desc, sourceFile: sourceFile))
            }
        }

        // Multi-mode table: keymap.set({ "n", "v" }, "lhs", "rhs")
        let multiModePattern = #"(?:vim\.)?keymap\.set\(\s*\{([^\}]+)\}\s*,\s*(?:"([^"]+)"|'([^']+)')\s*,\s*(?:"([^"]+)"|'([^']+)')([^\)]*)\)"#
        if let regex = try? NSRegularExpression(pattern: multiModePattern) {
            let ns = stripped as NSString
            let matches = regex.matches(in: stripped, range: NSRange(location: 0, length: ns.length))
            for m in matches {
                let modeList = ns.substring(with: m.range(at: 1))
                let lhs = m.range(at: 2).location != NSNotFound
                    ? ns.substring(with: m.range(at: 2))
                    : ns.substring(with: m.range(at: 3))
                let rhs = m.range(at: 4).location != NSNotFound
                    ? ns.substring(with: m.range(at: 4))
                    : ns.substring(with: m.range(at: 5))
                let tail = m.range(at: 6).location != NSNotFound ? ns.substring(with: m.range(at: 6)) : ""
                let desc = matchFirst(in: tail, pattern: #"desc\s*=\s*["']([^"']+)["']"#)

                let modes = ["n", "i", "v", "x"].filter { modeList.contains("\"\($0)\"") || modeList.contains("'\($0)'") }
                for mode in modes {
                    maps.append(NeovimKeymap(mode: mode, lhs: lhs, rhs: rhs, description: desc, sourceFile: sourceFile))
                }
            }
        }

        return maps
    }

    private func matchFirst(in text: String, pattern: String) -> String? {
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return nil }
        let ns = text as NSString
        guard let match = regex.firstMatch(in: text, range: NSRange(location: 0, length: ns.length)),
              match.numberOfRanges > 1,
              match.range(at: 1).location != NSNotFound else {
            return nil
        }
        return ns.substring(with: match.range(at: 1))
    }
}
