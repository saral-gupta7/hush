import AppKit
import SwiftUI
import HushCore

public struct SidebarView: View {
    @Bindable var state: AppState
    @ViewState private var showNewFolderPopover = false
    @ViewState private var newFolderName = ""
    @ViewState private var renamingNote: Note? = nil
    @ViewState private var renameText = ""
    @ViewState private var hoveredNoteID: String? = nil

    public var body: some View {
        let theme = state.activeTheme
        VStack(spacing: 0) {
            // Top bar spacing for traffic lights + subtle vault controls
            HStack(spacing: 8) {
                Spacer()
                Button {
                    showNewFolderPopover = true
                } label: {
                    Image(systemName: "folder.badge.plus")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .buttonStyle(HushIconButtonStyle(theme: theme))
                .help("New Folder")
                .popover(isPresented: $showNewFolderPopover, arrowEdge: .bottom) {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("New Folder")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(theme.textPrimary.swiftUIColor)
                        TextField("Folder name", text: $newFolderName)
                            .textFieldStyle(.plain)
                            .font(.system(size: 13))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 6)
                            .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 7))
                            .onSubmit {
                                state.createFolder(named: newFolderName)
                                newFolderName = ""
                                showNewFolderPopover = false
                            }
                        HStack {
                            Spacer()
                            Button("Create") {
                                state.createFolder(named: newFolderName)
                                newFolderName = ""
                                showNewFolderPopover = false
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(theme.accent.swiftUIColor)
                            .controlSize(.small)
                        }
                    }
                    .padding(14)
                    .frame(width: 220)
                    .background(theme.elevated.swiftUIColor)
                }

                Button {
                    state.createNewNote()
                } label: {
                    Image(systemName: "square.and.pencil")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .buttonStyle(HushIconButtonStyle(theme: theme))
                .help("New Note (⌘N)")
            }
            .padding(.horizontal, 12)
            .padding(.top, 10)
            .padding(.bottom, 8)

            // Whisper-quiet search input
            HStack(spacing: 7) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
                TextField("Filter notes…", text: $state.sidebarSearchQuery)
                    .textFieldStyle(.plain)
                    .font(.system(size: 12.5))
                    .foregroundStyle(theme.textPrimary.swiftUIColor)
                if !state.sidebarSearchQuery.isEmpty {
                    Button {
                        withAnimation(.hushMicro) { state.sidebarSearchQuery = "" }
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 11))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 9)
            .padding(.vertical, 6)
            .background(theme.surface.swiftUIColor.opacity(0.68), in: RoundedRectangle(cornerRadius: 8))
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .stroke(theme.border.swiftUIColor.opacity(0.65), lineWidth: 0.75)
            )
            .padding(.horizontal, 12)
            .padding(.bottom, 10)

            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: 2) {
                    // Folders (only shown if vault actually has subfolders — stays zero-chrome for flat vaults)
                    if !state.folders.isEmpty {
                        SectionHeaderLabel(title: "Folders", theme: theme)

                        FolderRowButton(
                            title: "All Notes",
                            icon: "tray.full",
                            count: state.notes.count,
                            isSelected: state.selectedFolder == nil,
                            indent: 0,
                            theme: theme
                        ) {
                            withAnimation(.hushSnappy) { state.selectedFolder = nil }
                        }

                        ForEach(state.folders) { folder in
                            FolderTreeRow(node: folder, indent: 0, state: state)
                        }

                        Spacer().frame(height: 12)
                    }

                    // Pinned notes
                    if !state.pinnedNotes.isEmpty {
                        SectionHeaderLabel(title: "Pinned", theme: theme)
                        ForEach(state.pinnedNotes) { note in
                            noteRow(note, theme: theme)
                        }
                        Spacer().frame(height: 12)
                    }

                    // All / Folder notes
                    SectionHeaderLabel(
                        title: state.selectedFolder.map { ($0 as NSString).lastPathComponent } ?? "Notes",
                        count: state.unpinnedNotes.count,
                        theme: theme
                    )

                    if state.filteredNotes.isEmpty {
                        Text(state.sidebarSearchQuery.isEmpty ? "No notes yet" : "No matching notes")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                    } else {
                        ForEach(state.unpinnedNotes) { note in
                            noteRow(note, theme: theme)
                        }
                    }
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 16)
            }

            // Quiet bottom vault footer
            HStack(spacing: 8) {
                Button {
                    state.showSettings = true
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "folder")
                            .font(.system(size: 11))
                        Text((state.settings.vaultPath as NSString).lastPathComponent)
                            .font(.system(size: 11.5, weight: .medium))
                            .lineLimit(1)
                    }
                    .foregroundStyle(theme.textMuted.swiftUIColor)
                }
                .buttonStyle(.plain)
                .help(state.settings.vaultPath)

                Spacer()

                Button {
                    withAnimation(.hushSnappy) { state.showThemePicker = true }
                } label: {
                    HStack(spacing: 4) {
                        Circle()
                            .fill(theme.accent.swiftUIColor)
                            .frame(width: 7, height: 7)
                        Text(theme.name)
                            .font(.system(size: 11))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                            .lineLimit(1)
                    }
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .background(theme.surface.swiftUIColor.opacity(0.6), in: Capsule())
                }
                .buttonStyle(.plain)
                .help("Themes (⌘⇧T)")
            }
            .padding(.horizontal, 12)
            .frame(height: 34)
            .overlay(alignment: .top) {
                Rectangle()
                    .fill(theme.border.swiftUIColor.opacity(0.5))
                    .frame(height: 0.5)
            }
        }
        .background(theme.sidebar.swiftUIColor)
        .sheet(item: $renamingNote) { note in
            VStack(alignment: .leading, spacing: 12) {
                Text("Rename Note")
                    .font(.system(size: 14, weight: .semibold))
                TextField("Filename", text: $renameText)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit {
                        state.renameNote(note, to: renameText)
                        renamingNote = nil
                    }
                HStack {
                    Spacer()
                    Button("Cancel") { renamingNote = nil }
                    Button("Rename") {
                        state.renameNote(note, to: renameText)
                        renamingNote = nil
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(theme.accent.swiftUIColor)
                }
            }
            .padding(20)
            .frame(width: 300)
        }
    }

    @ViewBuilder
    private func noteRow(_ note: Note, theme: HushTheme) -> some View {
        let isSelected = state.selectedNoteID == note.id
        let isHovered = hoveredNoteID == note.id

        Button {
            withAnimation(.hushMicro) {
                state.selectNote(note)
            }
        } label: {
            VStack(alignment: .leading, spacing: 3.5) {
                HStack(spacing: 5) {
                    if note.isPinned {
                        Image(systemName: "pin.fill")
                            .font(.system(size: 9))
                            .foregroundStyle(theme.accent.swiftUIColor)
                    }
                    Text(note.title)
                        .font(.system(size: 13, weight: isSelected ? .semibold : .medium))
                        .foregroundStyle(isSelected ? theme.textPrimary.swiftUIColor : theme.textPrimary.swiftUIColor.opacity(0.9))
                        .lineLimit(1)
                    Spacer(minLength: 4)
                    Text(Self.relativeTime(note.modifiedAt))
                        .font(.system(size: 10.5))
                        .foregroundStyle(theme.textMuted.swiftUIColor)
                }

                if !note.excerpt.isEmpty {
                    Text(note.excerpt)
                        .font(.system(size: 11.5))
                        .foregroundStyle(theme.textSecondary.swiftUIColor.opacity(0.85))
                        .lineLimit(1)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 8)
                    .fill(
                        isSelected
                            ? theme.elevated.swiftUIColor
                            : (isHovered ? theme.surface.swiftUIColor.opacity(0.55) : Color.clear)
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .stroke(isSelected ? theme.border.swiftUIColor.opacity(0.9) : Color.clear, lineWidth: 0.75)
            )
            .scaleEffect(isHovered && !isSelected ? 1.005 : 1.0)
            .animation(.hushMicro, value: isHovered)
            .animation(.hushMicro, value: isSelected)
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredNoteID = hovering ? note.id : (hoveredNoteID == note.id ? nil : hoveredNoteID)
        }
        .contextMenu {
            Button(note.isPinned ? "Unpin Note" : "Pin Note") {
                state.togglePin(for: note)
            }
            Button("Rename…") {
                renameText = (note.fileName as NSString).deletingPathExtension
                renamingNote = note
            }
            Button("Reveal in Finder") {
                NSWorkspace.shared.activateFileViewerSelecting([note.url])
            }
            Divider()
            Button("Move to Trash", role: .destructive) {
                state.deleteNote(note)
            }
        }
    }

    private static func relativeTime(_ date: Date) -> String {
        let interval = Date().timeIntervalSince(date)
        if interval < 60 { return "now" }
        if interval < 3600 { return "\(Int(interval / 60))m" }
        if interval < 86400 { return "\(Int(interval / 3600))h" }
        if interval < 604800 { return "\(Int(interval / 86400))d" }
        let fmt = DateFormatter()
        fmt.dateFormat = "MMM d"
        return fmt.string(from: date)
    }
}

private struct FolderTreeRow: View {
    let node: FolderNode
    let indent: Int
    @Bindable var state: AppState
    @ViewState private var isExpanded = true

    var body: some View {
        let theme = state.activeTheme
        VStack(alignment: .leading, spacing: 1) {
            FolderRowButton(
                title: node.name,
                icon: isExpanded && !node.children.isEmpty ? "folder.fill" : "folder",
                count: node.noteCount,
                isSelected: state.selectedFolder == node.path,
                indent: indent,
                theme: theme
            ) {
                withAnimation(.hushSnappy) {
                    if state.selectedFolder == node.path {
                        isExpanded.toggle()
                    } else {
                        state.selectedFolder = node.path
                    }
                }
            }

            if isExpanded {
                ForEach(node.children) { child in
                    FolderTreeRow(node: child, indent: indent + 1, state: state)
                }
            }
        }
    }
}

private struct FolderRowButton: View {
    let title: String
    let icon: String
    let count: Int
    let isSelected: Bool
    let indent: Int
    let theme: HushTheme
    let action: () -> Void

    @ViewState private var isHovered = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 7) {
                Image(systemName: icon)
                    .font(.system(size: 11.5))
                    .foregroundStyle(isSelected ? theme.accent.swiftUIColor : theme.textMuted.swiftUIColor)
                Text(title)
                    .font(.system(size: 12.5, weight: isSelected ? .semibold : .regular))
                    .foregroundStyle(isSelected ? theme.textPrimary.swiftUIColor : theme.textSecondary.swiftUIColor)
                    .lineLimit(1)
                Spacer()
                Text("\(count)")
                    .font(.system(size: 10.5, design: .monospaced))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
            }
            .padding(.leading, CGFloat(10 + indent * 14))
            .padding(.trailing, 10)
            .padding(.vertical, 5.5)
            .background(
                RoundedRectangle(cornerRadius: 7)
                    .fill(isSelected ? theme.accentSoft.swiftUIColor : (isHovered ? theme.surface.swiftUIColor.opacity(0.5) : Color.clear))
            )
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
    }
}

private struct SectionHeaderLabel: View {
    let title: String
    var count: Int? = nil
    let theme: HushTheme

    var body: some View {
        HStack {
            Text(title.uppercased())
                .font(.system(size: 10, weight: .semibold))
                .tracking(0.8)
                .foregroundStyle(theme.textMuted.swiftUIColor)
            Spacer()
            if let count {
                Text("\(count)")
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(theme.textMuted.swiftUIColor.opacity(0.75))
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 4)
    }
}

public struct HushIconButtonStyle: ButtonStyle {
    let theme: HushTheme
    @ViewState private var isHovered = false

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(
                RoundedRectangle(cornerRadius: 7)
                    .fill(
                        configuration.isPressed
                            ? theme.surface.swiftUIColor
                            : (isHovered ? theme.surface.swiftUIColor.opacity(0.7) : Color.clear)
                    )
            )
            .scaleEffect(configuration.isPressed ? 0.94 : 1.0)
            .animation(.hushMicro, value: configuration.isPressed)
            .animation(.hushMicro, value: isHovered)
            .onHover { isHovered = $0 }
    }
}
