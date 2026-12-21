import Foundation

public struct VaultLoadResult: Sendable {
    public let notes: [Note]
    public let folders: [String]
}

public enum VaultError: Error, LocalizedError, Sendable {
    case invalidVaultPath(String)
    case fileAlreadyExists(String)
    case noteNotFound(String)
    case ioFailure(String)

    public var errorDescription: String? {
        switch self {
        case .invalidVaultPath(let path): "Invalid vault folder: \(path)"
        case .fileAlreadyExists(let name): "A note named \"\(name)\" already exists."
        case .noteNotFound(let id): "Could not find note: \(id)"
        case .ioFailure(let reason): reason
        }
    }
}

public actor VaultStore {
    public private(set) var rootURL: URL
    private let fileManager = FileManager.default
    private let ignoredDirectoryNames: Set<String> = [
        ".git", ".obsidian", ".trash", ".DS_Store", "attachments", "node_modules"
    ]

    public init(rootURL: URL) {
        self.rootURL = rootURL.standardizedFileURL
    }

    public func setRootURL(_ url: URL) {
        self.rootURL = url.standardizedFileURL
    }

    public func ensureVaultExists(seedWelcomeIfEmpty: Bool = true) throws {
        var isDir: ObjCBool = false
        let exists = fileManager.fileExists(atPath: rootURL.path, isDirectory: &isDir)
        if !exists {
            try fileManager.createDirectory(at: rootURL, withIntermediateDirectories: true)
        } else if !isDir.boolValue {
            throw VaultError.invalidVaultPath(rootURL.path)
        }

        if seedWelcomeIfEmpty {
            let contents = (try? fileManager.contentsOfDirectory(atPath: rootURL.path)) ?? []
            let visible = contents.filter { !$0.hasPrefix(".") }
            if visible.isEmpty {
                try seedStarterNotes()
            }
        }
    }

    public func loadAll(pinnedIDs: Set<String>) throws -> VaultLoadResult {
        try ensureVaultExists(seedWelcomeIfEmpty: true)

        var notes: [Note] = []
        var folders: [String] = []

        let keys: [URLResourceKey] = [
            .isDirectoryKey,
            .contentModificationDateKey,
            .creationDateKey,
            .isHiddenKey
        ]

        guard let enumerator = fileManager.enumerator(
            at: rootURL,
            includingPropertiesForKeys: keys,
            options: [.skipsHiddenFiles]
        ) else {
            return VaultLoadResult(notes: [], folders: [])
        }

        let rootPath = rootURL.path.hasSuffix("/") ? rootURL.path : rootURL.path + "/"

        while let itemURL = enumerator.nextObject() as? URL {
            let name = itemURL.lastPathComponent
            let values = try? itemURL.resourceValues(forKeys: Set(keys))
            let isDir = values?.isDirectory ?? false

            if isDir {
                if ignoredDirectoryNames.contains(name) {
                    enumerator.skipDescendants()
                    continue
                }
                let rel = relativePath(for: itemURL, rootPrefix: rootPath)
                if !rel.isEmpty {
                    folders.append(rel)
                }
                continue
            }

            guard itemURL.pathExtension.lowercased() == "md" else { continue }
            let rel = relativePath(for: itemURL, rootPrefix: rootPath)
            guard let content = try? String(contentsOf: itemURL, encoding: .utf8) else { continue }

            let modified = values?.contentModificationDate ?? Date()
            let created = values?.creationDate ?? modified
            let note = Note(
                url: itemURL,
                relativePath: rel,
                content: content,
                modifiedAt: modified,
                createdAt: created,
                isPinned: pinnedIDs.contains(rel)
            )
            notes.append(note)
        }

        notes.sort { lhs, rhs in
            if lhs.isPinned != rhs.isPinned { return lhs.isPinned && !rhs.isPinned }
            return lhs.modifiedAt > rhs.modifiedAt
        }

        return VaultLoadResult(notes: notes, folders: folders.sorted())
    }

    public func saveNote(_ note: Note) throws {
        let parent = note.url.deletingLastPathComponent()
        if !fileManager.fileExists(atPath: parent.path) {
            try fileManager.createDirectory(at: parent, withIntermediateDirectories: true)
        }
        guard let data = note.content.data(using: .utf8) else {
            throw VaultError.ioFailure("Failed to encode UTF-8 text.")
        }
        try data.write(to: note.url, options: .atomic)
    }

    public func createNote(title: String = "Untitled", inFolder folderPath: String = "", initialContent: String? = nil) throws -> Note {
        let cleanTitle = sanitizeFileName(title.isEmpty ? "Untitled" : title)
        let targetDir = folderPath.isEmpty
            ? rootURL
            : rootURL.appendingPathComponent(folderPath, isDirectory: true)

        if !fileManager.fileExists(atPath: targetDir.path) {
            try fileManager.createDirectory(at: targetDir, withIntermediateDirectories: true)
        }

        var candidateName = "\(cleanTitle).md"
        var candidateURL = targetDir.appendingPathComponent(candidateName)
        var counter = 2
        while fileManager.fileExists(atPath: candidateURL.path) {
            candidateName = "\(cleanTitle) \(counter).md"
            candidateURL = targetDir.appendingPathComponent(candidateName)
            counter += 1
        }

        let body = initialContent ?? "# \(title == "Untitled" ? "" : title)\n\n"
        try body.write(to: candidateURL, atomically: true, encoding: .utf8)

        let rootPrefix = rootURL.path.hasSuffix("/") ? rootURL.path : rootURL.path + "/"
        let rel = relativePath(for: candidateURL, rootPrefix: rootPrefix)
        let now = Date()
        return Note(url: candidateURL, relativePath: rel, content: body, modifiedAt: now, createdAt: now)
    }

    public func createFolder(named name: String, inside parentFolder: String = "") throws -> String {
        let sanitized = sanitizeFileName(name)
        let relative = parentFolder.isEmpty ? sanitized : "\(parentFolder)/\(sanitized)"
        let url = rootURL.appendingPathComponent(relative, isDirectory: true)
        try fileManager.createDirectory(at: url, withIntermediateDirectories: true)
        return relative
    }

    public func renameNote(_ note: Note, newFileName: String) throws -> Note {
        var clean = sanitizeFileName(newFileName)
        if !clean.lowercased().hasSuffix(".md") {
            clean += ".md"
        }
        let destination = note.url.deletingLastPathComponent().appendingPathComponent(clean)
        if destination.standardizedFileURL == note.url.standardizedFileURL {
            return note
        }
        if fileManager.fileExists(atPath: destination.path) {
            throw VaultError.fileAlreadyExists(clean)
        }
        try fileManager.moveItem(at: note.url, to: destination)
        let rootPrefix = rootURL.path.hasSuffix("/") ? rootURL.path : rootURL.path + "/"
        let rel = relativePath(for: destination, rootPrefix: rootPrefix)
        return Note(
            url: destination,
            relativePath: rel,
            content: note.content,
            modifiedAt: Date(),
            createdAt: note.createdAt,
            isPinned: note.isPinned
        )
    }

    public func deleteNote(_ note: Note) throws {
        if fileManager.fileExists(atPath: note.url.path) {
            try fileManager.trashItem(at: note.url, resultingItemURL: nil)
        }
    }

    public func saveAttachment(data: Data, fileExtension: String = "png", prefix: String = "image") throws -> String {
        let attachmentsDir = rootURL.appendingPathComponent("attachments", isDirectory: true)
        if !fileManager.fileExists(atPath: attachmentsDir.path) {
            try fileManager.createDirectory(at: attachmentsDir, withIntermediateDirectories: true)
        }
        let formatter = DateFormatter()
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        let stamp = formatter.string(from: Date())
        let suffix = String(UUID().uuidString.prefix(6)).lowercased()
        let ext = fileExtension.trimmingCharacters(in: CharacterSet.alphanumerics.inverted).lowercased()
        let safeExt = ext.isEmpty ? "png" : ext
        let fileName = "\(sanitizeFileName(prefix))-\(stamp)-\(suffix).\(safeExt)"
        let destination = attachmentsDir.appendingPathComponent(fileName)
        try data.write(to: destination, options: .atomic)
        return "attachments/\(fileName)"
    }

    public func appendQuickCapture(_ text: String, target: String = "Inbox.md") throws -> Note {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let url = rootURL.appendingPathComponent(target)
        let timestampFormatter = DateFormatter()
        timestampFormatter.dateFormat = "MMM d, HH:mm"
        let stamp = timestampFormatter.string(from: Date())

        let entry = "- **\(stamp)** — \(trimmed)\n"
        var content: String
        if fileManager.fileExists(atPath: url.path),
           let existing = try? String(contentsOf: url, encoding: .utf8) {
            content = existing.hasSuffix("\n") ? existing + entry : existing + "\n" + entry
        } else {
            content = "# Inbox\n\nQuick captures from anywhere on your Mac.\n\n" + entry
        }

        try content.write(to: url, atomically: true, encoding: .utf8)
        let now = Date()
        return Note(url: url, relativePath: target, content: content, modifiedAt: now, createdAt: now)
    }

    private func relativePath(for url: URL, rootPrefix: String) -> String {
        let standardized = url.standardizedFileURL.path
        if standardized.hasPrefix(rootPrefix) {
            return String(standardized.dropFirst(rootPrefix.count))
        }
        return url.lastPathComponent
    }

    private func sanitizeFileName(_ raw: String) -> String {
        let invalid = CharacterSet(charactersIn: "/:\\?%*|\"<>")
        let parts = raw.components(separatedBy: invalid)
        let joined = parts.joined(separator: "-").trimmingCharacters(in: .whitespacesAndNewlines)
        return joined.isEmpty ? "Untitled" : joined
    }

    private func seedStarterNotes() throws {
        let welcome = """
        # Welcome to Hush

        A calm, native macOS space for your plain Markdown notes. Everything here lives as ordinary `.md` files in your folder — fast, quiet, and yours forever.

        ## Designed for focus

        - [x] **Live-styled Markdown** — formatting stays quiet while you read and gently reveals syntax as you type
        - [x] **Native Vim mode** — reads your `~/.config/nvim` keymaps automatically (including `jk` to escape and `<leader>mr` for Reading Mode)
        - [x] **18 curated themes** — press `⌘⇧T` to preview warm editorial paper, charcoal ink, Tokyo Night, Bamboo, Rosé Pine, and more
        - [ ] Press `⌘K` to open the instant quick switcher
        - [ ] Press `⌘⇧Space` anywhere on your Mac for quick capture

        > Simplicity is about subtracting the obvious and adding the meaningful.

        ## Code blocks & notes

        ```swift
        struct Sanctuary {
            let distraction = 0
            let format = "plain-markdown"
        }
        ```

        Drag or paste any image directly into a note — Hush stores it cleanly inside `attachments/` with a relative Markdown link.
        """

        let shortcuts = """
        # Shortcuts & Vim

        Hush stays keyboard-first so your hands never leave the home row.

        ## Essentials

        - `⌘K` — Quick switcher & command palette
        - `⌘N` — New note
        - `⌘\\` — Toggle sidebar
        - `⌘⇧T` — Theme gallery
        - `⌘⇧R` or `<leader>mr` — Toggle Reading Mode (freezes Markdown rendering)
        - `⌘⇧Space` — Global quick capture from anywhere

        ## Native Vim

        Hush supports Normal, Insert, Visual, and Command (`:`) modes natively:

        - Motions: `h j k l`, `w b e`, `0 ^ $`, `gg G`, `f / t`, `{ }`, counts like `5j`
        - Operators & text objects: `d`, `c`, `y` with `iw`, `i"`, `i(`, `dd`, `yy`, `ciw`
        - Search: `/query`, `n`, `N`, `*`
        - Commands: `:w`, `:theme`, `:read`, `:vim`
        - Syncs your `~/.config/nvim` remaps automatically (see **Settings → Vim & Neovim**).
        """

        let welcomeURL = rootURL.appendingPathComponent("Welcome to Hush.md")
        let guidesDir = rootURL.appendingPathComponent("Guides", isDirectory: true)
        try fileManager.createDirectory(at: guidesDir, withIntermediateDirectories: true)
        let shortcutsURL = guidesDir.appendingPathComponent("Shortcuts & Vim.md")

        try welcome.write(to: welcomeURL, atomically: true, encoding: .utf8)
        try shortcuts.write(to: shortcutsURL, atomically: true, encoding: .utf8)
    }
}

/// Lightweight directory watcher using DispatchSource for instant external sync.
public final class VaultWatcher: @unchecked Sendable {
    private var source: DispatchSourceFileSystemObject?
    private var fileDescriptor: Int32 = -1
    private let queue = DispatchQueue(label: "xyz.srlgpta.hush.vaultwatcher", qos: .utility)

    public init() {}

    deinit {
        stop()
    }

    public func watch(url: URL, onChange: @escaping @Sendable () -> Void) {
        stop()
        let fd = open(url.path, O_EVTONLY)
        guard fd >= 0 else { return }
        fileDescriptor = fd

        let src = DispatchSource.makeFileSystemObjectSource(
            fileDescriptor: fd,
            eventMask: [.write, .rename, .delete, .extend],
            queue: queue
        )
        src.setEventHandler {
            onChange()
        }
        src.setCancelHandler { [fd] in
            close(fd)
        }
        source = src
        src.resume()
    }

    public func stop() {
        source?.cancel()
        source = nil
        fileDescriptor = -1
    }
}
