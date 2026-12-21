import AppKit
import Foundation
import SwiftUI
import HushCore
import HushVim

@MainActor
@Observable
public final class AppState {
    public var settings: AppSettings {
        didSet {
            settings.save()
            syncSystemAppearance()
        }
    }

    public var previewThemeID: String?
    public var systemIsDark: Bool = false

    public var notes: [Note] = []
    public var folders: [FolderNode] = []
    public var selectedFolder: String? = nil
    public var selectedNoteID: String? = nil
    public var editorText: String = ""
    public var sidebarSearchQuery: String = ""

    // Overlays & chrome
    public var showQuickSwitcher: Bool = false
    public var showThemePicker: Bool = false
    public var showSettings: Bool = false
    public var showQuickCaptureWindow: Bool = false
    public var isReadingMode: Bool = false
    public var isZenTyping: Bool = false

    // Vim & Neovim integration
    public var vimMode: VimMode = .normal
    public var vimCommandLine: String? = nil
    public var vimPendingKeys: String = ""
    public var neovimSnapshot: NeovimConfigSnapshot = .empty
    public var vimConfig: VimConfig = .default

    // Feedback micro-interactions
    public var toastMessage: String? = nil
    public var toastIcon: String = "checkmark.circle.fill"
    public var savePulseCount: Int = 0
    public var isSaving: Bool = false
    public var editorFocusToken: Int = 0

    public let vaultStore: VaultStore
    private let searchIndex = SearchIndex()
    private let neovimLoader = NeovimConfigLoader()
    private let watcher = VaultWatcher()

    private var saveTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?
    private var reloadTask: Task<Void, Never>?
    private var suppressNextExternalReload = false
    private var appearanceObserver: NSKeyValueObservation?

    public var activeTheme: HushTheme {
        if let previewThemeID {
            return HushTheme.theme(withID: previewThemeID)
        }
        if settings.followSystemAppearance {
            return HushTheme.theme(withID: systemIsDark ? settings.darkThemeID : settings.lightThemeID)
        }
        return HushTheme.theme(withID: settings.themeID)
    }

    public var selectedNote: Note? {
        guard let selectedNoteID else { return nil }
        return notes.first(where: { $0.id == selectedNoteID })
    }

    public var currentStats: TextStats {
        TextStats(text: editorText)
    }

    public var filteredNotes: [Note] {
        var base = notes
        if let selectedFolder, !selectedFolder.isEmpty {
            base = base.filter { note in
                note.folderPath == selectedFolder || note.folderPath.hasPrefix(selectedFolder + "/")
            }
        }
        let query = sidebarSearchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        if query.isEmpty {
            return base
        }
        return searchIndex.search(query: query, in: base, limit: 200).map(\.note)
    }

    public var pinnedNotes: [Note] {
        filteredNotes.filter(\.isPinned)
    }

    public var unpinnedNotes: [Note] {
        filteredNotes.filter { !$0.isPinned }
    }

    public init() {
        let loaded = AppSettings.load()
        self.settings = loaded
        self.vaultStore = VaultStore(rootURL: URL(fileURLWithPath: loaded.vaultPath))
        self.systemIsDark = Self.detectSystemDark()
        self.vimMode = loaded.vimEnabled ? .normal : .insert

        observeSystemAppearance()
        reloadNeovimConfig(silent: true)

        Task {
            await loadVault()
        }
    }

    private static func detectSystemDark() -> Bool {
        let match = NSApp?.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua])
        if let match { return match == .darkAqua }
        return UserDefaults.standard.string(forKey: "AppleInterfaceStyle") == "Dark"
    }

    private func observeSystemAppearance() {
        appearanceObserver = NSApp?.observe(\.effectiveAppearance, options: [.new]) { [weak self] _, _ in
            Task { @MainActor in
                self?.systemIsDark = Self.detectSystemDark()
            }
        }
    }

    public func syncSystemAppearance() {
        let theme = activeTheme
        NSApp?.appearance = theme.nsAppearance
    }

    // MARK: - Vault Lifecycle

    public func loadVault() async {
        let pinned = Set(settings.pinnedNoteIDs)
        do {
            let result = try await vaultStore.loadAll(pinnedIDs: pinned)
            self.notes = result.notes
            self.folders = FolderNode.buildTree(from: result.folders, notes: result.notes)

            if let currentID = selectedNoteID,
               let refreshed = result.notes.first(where: { $0.id == currentID }) {
                if refreshed.content != editorText {
                    editorText = refreshed.content
                }
            } else if let first = result.notes.first {
                selectNote(first, focusEditor: false)
            } else {
                selectedNoteID = nil
                editorText = ""
            }

            startWatchingVault()
        } catch {
            showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
        }
    }

    private func startWatchingVault() {
        let url = URL(fileURLWithPath: settings.vaultPath)
        watcher.watch(url: url) { [weak self] in
            Task { @MainActor in
                self?.scheduleExternalReload()
            }
        }
    }

    private func scheduleExternalReload() {
        if suppressNextExternalReload {
            suppressNextExternalReload = false
            return
        }
        reloadTask?.cancel()
        reloadTask = Task {
            try? await Task.sleep(for: .milliseconds(400))
            guard !Task.isCancelled else { return }
            await loadVault()
        }
    }

    public func chooseVaultFolder() {
        let panel = NSOpenPanel()
        panel.title = "Choose Notes Folder"
        panel.message = "Select a local folder or existing Obsidian vault for your Markdown notes."
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false

        if panel.runModal() == .OK, let url = panel.url {
            Task {
                await flushPendingSave()
                settings.vaultPath = url.path
                selectedFolder = nil
                selectedNoteID = nil
                await vaultStore.setRootURL(url)
                await loadVault()
                showToast("Vault switched to \(url.lastPathComponent)", icon: "folder.fill")
            }
        }
    }

    // MARK: - Note Operations

    public func selectNote(_ note: Note, focusEditor: Bool = true) {
        if selectedNoteID == note.id {
            if focusEditor { editorFocusToken += 1 }
            return
        }

        Task {
            await flushPendingSave()
            selectedNoteID = note.id
            editorText = note.content
            if settings.vimEnabled {
                vimMode = .normal
                vimCommandLine = nil
                vimPendingKeys = ""
            }
            if focusEditor {
                editorFocusToken += 1
            }
        }
    }

    public func createNewNote(title: String = "Untitled", inFolder folder: String? = nil, initialContent: String? = nil) {
        let targetFolder = folder ?? selectedFolder ?? ""
        Task {
            await flushPendingSave()
            do {
                suppressNextExternalReload = true
                let created = try await vaultStore.createNote(
                    title: title,
                    inFolder: targetFolder,
                    initialContent: initialContent
                )
                notes.insert(created, at: pinnedNotes.count)
                selectedNoteID = created.id
                editorText = created.content
                vimMode = .insert
                editorFocusToken += 1
                showToast("Created \(created.title)", icon: "doc.badge.plus")
            } catch {
                showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
            }
        }
    }

    public func createFolder(named name: String) {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        Task {
            do {
                suppressNextExternalReload = true
                let createdPath = try await vaultStore.createFolder(named: trimmed, inside: selectedFolder ?? "")
                await loadVault()
                selectedFolder = createdPath
                showToast("Folder \"\(trimmed)\" created", icon: "folder.badge.plus")
            } catch {
                showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
            }
        }
    }

    public func togglePin(for note: Note) {
        var pinned = Set(settings.pinnedNoteIDs)
        if pinned.contains(note.id) {
            pinned.remove(note.id)
        } else {
            pinned.insert(note.id)
        }
        settings.pinnedNoteIDs = Array(pinned)

        if let idx = notes.firstIndex(where: { $0.id == note.id }) {
            notes[idx].isPinned = pinned.contains(note.id)
            notes.sort { lhs, rhs in
                if lhs.isPinned != rhs.isPinned { return lhs.isPinned && !rhs.isPinned }
                return lhs.modifiedAt > rhs.modifiedAt
            }
            showToast(notes[idx].isPinned ? "Pinned note" : "Unpinned note", icon: "pin.fill")
        }
    }

    public func renameNote(_ note: Note, to newName: String) {
        Task {
            await flushPendingSave()
            do {
                suppressNextExternalReload = true
                let renamed = try await vaultStore.renameNote(note, newFileName: newName)
                if settings.pinnedNoteIDs.contains(note.id) {
                    settings.pinnedNoteIDs.removeAll { $0 == note.id }
                    settings.pinnedNoteIDs.append(renamed.id)
                }
                if selectedNoteID == note.id {
                    selectedNoteID = renamed.id
                }
                await loadVault()
                showToast("Renamed to \(renamed.title)", icon: "pencil")
            } catch {
                showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
            }
        }
    }

    public func deleteNote(_ note: Note) {
        Task {
            do {
                suppressNextExternalReload = true
                try await vaultStore.deleteNote(note)
                notes.removeAll { $0.id == note.id }
                settings.pinnedNoteIDs.removeAll { $0 == note.id }
                if selectedNoteID == note.id {
                    if let next = notes.first {
                        selectedNoteID = next.id
                        editorText = next.content
                    } else {
                        selectedNoteID = nil
                        editorText = ""
                    }
                }
                showToast("Moved to Trash", icon: "trash")
            } catch {
                showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
            }
        }
    }

    // MARK: - Editing & Saving

    public func editorDidChangeText(_ newText: String) {
        editorText = newText
        guard let selectedNoteID,
              let idx = notes.firstIndex(where: { $0.id == selectedNoteID }) else {
            return
        }
        notes[idx].updateContent(newText)
        scheduleDebouncedSave()
    }

    private func scheduleDebouncedSave() {
        saveTask?.cancel()
        saveTask = Task {
            try? await Task.sleep(for: .milliseconds(350))
            guard !Task.isCancelled else { return }
            await flushPendingSave()
        }
    }

    public func flushPendingSave() async {
        saveTask?.cancel()
        saveTask = nil
        guard let note = selectedNote else { return }
        isSaving = true
        suppressNextExternalReload = true
        do {
            try await vaultStore.saveNote(note)
            savePulseCount += 1
        } catch {
            showToast("Save failed: \(error.localizedDescription)", icon: "exclamationmark.triangle.fill")
        }
        isSaving = false
    }

    public func saveImageAttachment(data: Data, fileExtension: String = "png") async -> String? {
        do {
            suppressNextExternalReload = true
            let relativePath = try await vaultStore.saveAttachment(data: data, fileExtension: fileExtension)
            showToast("Saved image to attachments", icon: "photo.fill")
            return relativePath
        } catch {
            showToast("Could not save image", icon: "exclamationmark.triangle.fill")
            return nil
        }
    }

    public func submitQuickCapture(_ text: String, asNewNote: Bool = false) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        Task {
            do {
                suppressNextExternalReload = true
                if asNewNote {
                    let firstLine = trimmed.split(separator: "\n").first.map(String.init) ?? "Quick Note"
                    let title = String(firstLine.prefix(48))
                    let note = try await vaultStore.createNote(title: title, initialContent: "# \(title)\n\n\(trimmed)\n")
                    await loadVault()
                    selectNote(note)
                    showToast("Captured new note", icon: "sparkles")
                } else {
                    let inbox = try await vaultStore.appendQuickCapture(trimmed)
                    await loadVault()
                    if selectedNoteID == inbox.id {
                        editorText = inbox.content
                    }
                    showToast("Saved to Inbox.md", icon: "tray.and.arrow.down.fill")
                }
            } catch {
                showToast(error.localizedDescription, icon: "exclamationmark.triangle.fill")
            }
        }
    }

    // MARK: - Search, Themes, Vim & Neovim

    public func searchNotes(query: String) -> [SearchMatch] {
        searchIndex.search(query: query, in: notes, limit: 24)
    }

    public func selectTheme(_ theme: HushTheme) {
        withAnimation(.hushGentle) {
            previewThemeID = nil
            settings.followSystemAppearance = false
            settings.themeID = theme.id
            if theme.appearance == .light {
                settings.lightThemeID = theme.id
            } else {
                settings.darkThemeID = theme.id
            }
        }
        showToast("Theme: \(theme.name)", icon: "paintpalette.fill")
    }

    public func selectThemeByName(_ query: String) {
        let needle = query.lowercased()
        if let match = HushTheme.allThemes.first(where: {
            $0.id.lowercased().contains(needle) || $0.name.lowercased().contains(needle)
        }) {
            selectTheme(match)
        } else {
            showToast("Theme not found: \(query)", icon: "paintpalette")
        }
    }

    public func reloadNeovimConfig(silent: Bool = false) {
        let snapshot = neovimLoader.load(from: settings.neovimConfigPath)
        self.neovimSnapshot = snapshot
        if settings.syncNeovimConfig && snapshot.detected {
            self.vimConfig = VimConfig.from(neovim: snapshot)
            if !silent {
                showToast("Synced \(snapshot.keymaps.count) keymaps from Neovim", icon: "terminal.fill")
            }
        } else {
            self.vimConfig = .default
            if !silent {
                showToast("Using default Hush Vim keymaps", icon: "keyboard")
            }
        }
    }

    public func applyNeovimColorscheme() {
        guard let cs = neovimSnapshot.detectedColorscheme,
              let matched = HushTheme.matchingNeovimColorscheme(cs) else {
            showToast("No matching colorscheme in Neovim config", icon: "paintpalette")
            return
        }
        selectTheme(matched)
    }

    public func toggleReadingMode() {
        withAnimation(.hushSnappy) {
            isReadingMode.toggle()
        }
        showToast(isReadingMode ? "Reading Mode on" : "Reading Mode off", icon: isReadingMode ? "book.closed.fill" : "pencil")
    }

    public func toggleSidebar() {
        withAnimation(.hushSnappy) {
            settings.sidebarVisible.toggle()
        }
    }

    public func handleVimHostAction(_ action: VimHostAction) {
        switch action {
        case .none:
            break
        case .save:
            Task {
                await flushPendingSave()
                showToast("Saved", icon: "checkmark.circle.fill")
            }
        case .toggleReadingMode:
            toggleReadingMode()
        case .openQuickSwitcher:
            withAnimation(.hushSnappy) { showQuickSwitcher = true }
        case .openThemePicker:
            withAnimation(.hushSnappy) { showThemePicker = true }
        case .selectTheme(let name):
            selectThemeByName(name)
        case .newNote:
            createNewNote()
        case .toggleSidebar:
            toggleSidebar()
        case .undo, .redo:
            break // handled directly by HushTextView undoManager
        case .showToast(let message):
            showToast(message, icon: "sparkles")
        }
    }

    public func showToast(_ message: String, icon: String = "checkmark.circle.fill") {
        toastTask?.cancel()
        withAnimation(.hushMicro) {
            toastIcon = icon
            toastMessage = message
        }
        toastTask = Task {
            try? await Task.sleep(for: .seconds(2.1))
            guard !Task.isCancelled else { return }
            withAnimation(.hushGentle) {
                toastMessage = nil
            }
        }
    }
}
