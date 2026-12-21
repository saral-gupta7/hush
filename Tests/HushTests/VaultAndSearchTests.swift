import Foundation
import Testing
@testable import HushCore

@Suite("Vault Store & Search Index")
struct VaultAndSearchTests {

    @Test("Seeds starter notes, handles duplicates/unsafe filenames, attachments, quick capture, and search")
    func vaultLifecycleAndSearch() async throws {
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("hush-vault-test-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: tmp) }

        let store = VaultStore(rootURL: tmp)
        let initial = try await store.loadAll(pinnedIDs: [])
        #expect(initial.notes.count == 2)
        #expect(initial.folders.contains("Guides"))

        // Create & save note with YAML frontmatter
        let withFrontmatter = """
        ---
        tags: [calm, focus]
        ---

        # Morning Thoughts

        Stillness and clarity in plain Markdown.
        """
        var created = try await store.createNote(title: "Morning Thoughts", inFolder: "Journal", initialContent: withFrontmatter)
        #expect(created.folderPath == "Journal")
        #expect(created.title == "Morning Thoughts")
        #expect(created.excerpt.contains("Stillness and clarity"))

        // Duplicate filename auto-increments cleanly
        let dup = try await store.createNote(title: "Morning Thoughts", inFolder: "Journal")
        #expect(dup.fileName == "Morning Thoughts 2.md")

        // Unsafe characters sanitized safely
        let unsafe = try await store.createNote(title: "Ideas: 2026/Q4 *draft*?")
        #expect(!unsafe.fileName.contains("/"))
        #expect(!unsafe.fileName.contains(":"))
        #expect(!unsafe.fileName.contains("*"))

        // Rename collision throws VaultError.fileAlreadyExists
        await #expect(throws: VaultError.self) {
            _ = try await store.renameNote(dup, newFileName: "Morning Thoughts")
        }

        created.updateContent("# Morning Thoughts\n\nUpdated with calm intention.")
        try await store.saveNote(created)

        // Ignored folders (.obsidian, .git, attachments) must never pollute notes or folders
        let obsidianDir = tmp.appendingPathComponent(".obsidian", isDirectory: true)
        try FileManager.default.createDirectory(at: obsidianDir, withIntermediateDirectories: true)
        try "# ignored".write(to: obsidianDir.appendingPathComponent("config.md"), atomically: true, encoding: .utf8)

        // Save image attachment
        let relImg = try await store.saveAttachment(data: Data([0x89, 0x50, 0x4E, 0x47]), fileExtension: "png")
        #expect(relImg.hasPrefix("attachments/"))
        #expect(FileManager.default.fileExists(atPath: tmp.appendingPathComponent(relImg).path))

        // Quick capture appends to Inbox.md cleanly
        let inbox1 = try await store.appendQuickCapture("Ship Hush v1")
        let inbox2 = try await store.appendQuickCapture("Polish landing page")
        #expect(inbox1.content.contains("Ship Hush v1"))
        #expect(inbox2.content.contains("Ship Hush v1"))
        #expect(inbox2.content.contains("Polish landing page"))

        // Reload & Search
        let reloaded = try await store.loadAll(pinnedIDs: [created.id])
        #expect(!reloaded.folders.contains(".obsidian"))
        #expect(!reloaded.folders.contains("attachments"))

        let search = SearchIndex()
        let results = search.search(query: "morn", in: reloaded.notes)
        #expect(results.first?.note.title == "Morning Thoughts")
        #expect(results.first?.note.isPinned == true)

        // Fuzzy subsequence matching ("mth" -> "Morning Thoughts")
        let fuzzy = search.search(query: "mrng", in: reloaded.notes)
        #expect(fuzzy.contains { $0.note.title == "Morning Thoughts" })

        // No-match returns empty cleanly
        #expect(search.search(query: "zzzz-no-match-999", in: reloaded.notes).isEmpty)

        // Folder tree
        let tree = FolderNode.buildTree(from: reloaded.folders, notes: reloaded.notes)
        #expect(tree.contains { $0.name == "Guides" })
        #expect(tree.contains { $0.name == "Journal" })
    }
}
