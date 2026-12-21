import SwiftUI
import HushCore

private struct PaletteCommand: Identifiable {
    let id: String
    let title: String
    let subtitle: String
    let icon: String
    let shortcut: String
    let action: @MainActor (AppState) -> Void
}

public struct QuickSwitcherView: View {
    @Bindable var state: AppState
    @ViewState private var query: String = ""
    @ViewState private var selectedIndex: Int = 0
    @FocusState private var isFocused: Bool

    private var isCommandMode: Bool {
        query.trimmingCharacters(in: .whitespaces).hasPrefix(">")
    }

    private var commands: [PaletteCommand] {
        let all: [PaletteCommand] = [
            PaletteCommand(id: "new", title: "New Note", subtitle: "Create a blank Markdown note", icon: "square.and.pencil", shortcut: "⌘N") { s in
                s.createNewNote()
            },
            PaletteCommand(id: "themes", title: "Change Theme", subtitle: "Browse all 18 editorial & Neovim themes", icon: "paintpalette", shortcut: "⌘⇧T") { s in
                s.showThemePicker = true
            },
            PaletteCommand(id: "reading", title: "Toggle Reading Mode", subtitle: "Freeze Markdown rendering with zero shifts", icon: "book.closed", shortcut: "⌘⇧R") { s in
                s.toggleReadingMode()
            },
            PaletteCommand(id: "vim", title: state.settings.vimEnabled ? "Disable Vim Mode" : "Enable Vim Mode", subtitle: "Toggle native modal Vim keybindings", icon: "keyboard", shortcut: "") { s in
                s.settings.vimEnabled.toggle()
                s.showToast(s.settings.vimEnabled ? "Vim mode enabled" : "Vim mode disabled", icon: "keyboard")
            },
            PaletteCommand(id: "nvim", title: "Reload Neovim Config", subtitle: "Re-sync keymaps from ~/.config/nvim", icon: "arrow.triangle.2.circlepath", shortcut: "") { s in
                s.reloadNeovimConfig(silent: false)
            },
            PaletteCommand(id: "sidebar", title: "Toggle Sidebar", subtitle: "Focus cleanly on the writing canvas", icon: "sidebar.left", shortcut: "⌘\\") { s in
                s.toggleSidebar()
            },
            PaletteCommand(id: "vault", title: "Switch Vault Folder…", subtitle: "Open another folder or Obsidian vault", icon: "folder", shortcut: "") { s in
                s.chooseVaultFolder()
            },
            PaletteCommand(id: "settings", title: "Open Settings", subtitle: "Typography, Vim, Neovim & Vault preferences", icon: "gearshape", shortcut: "⌘,") { s in
                s.showSettings = true
            }
        ]

        let needle = query.trimmingCharacters(in: .whitespaces).dropFirst().trimmingCharacters(in: .whitespaces).lowercased()
        if needle.isEmpty { return all }
        return all.filter { $0.title.lowercased().contains(needle) || $0.subtitle.lowercased().contains(needle) }
    }

    private var noteMatches: [SearchMatch] {
        state.searchNotes(query: query)
    }

    private var totalItemCount: Int {
        if isCommandMode { return commands.count }
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return noteMatches.count + (trimmed.isEmpty ? 0 : 1)
    }

    public var body: some View {
        let theme = state.activeTheme
        ZStack {
            Color.black.opacity(theme.appearance == .dark ? 0.45 : 0.22)
                .ignoresSafeArea()
                .onTapGesture { dismiss() }

            VStack(spacing: 0) {
                // Search input
                HStack(spacing: 10) {
                    Image(systemName: isCommandMode ? "terminal" : "magnifyingglass")
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(theme.accent.swiftUIColor)
                        .frame(width: 20)

                    TextField("Jump to note, or type > for commands…", text: $query)
                        .textFieldStyle(.plain)
                        .font(.system(size: 15.5, weight: .regular))
                        .foregroundStyle(theme.textPrimary.swiftUIColor)
                        .focused($isFocused)
                        .onSubmit { executeSelection() }

                    Text("ESC")
                        .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                        .foregroundStyle(theme.textMuted.swiftUIColor)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 3)
                        .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 5))
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)

                Rectangle()
                    .fill(theme.border.swiftUIColor)
                    .frame(height: 0.75)

                ScrollViewReader { proxy in
                    ScrollView(.vertical, showsIndicators: false) {
                        LazyVStack(spacing: 2) {
                            if isCommandMode {
                                ForEach(Array(commands.enumerated()), id: \.element.id) { idx, cmd in
                                    commandRow(cmd, isSelected: idx == selectedIndex, theme: theme)
                                        .id(idx)
                                        .onTapGesture {
                                            dismiss()
                                            cmd.action(state)
                                        }
                                }
                            } else {
                                ForEach(Array(noteMatches.enumerated()), id: \.element.id) { idx, match in
                                    noteMatchRow(match, isSelected: idx == selectedIndex, theme: theme)
                                        .id(idx)
                                        .onTapGesture {
                                            state.selectNote(match.note)
                                            dismiss()
                                        }
                                }

                                let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
                                if !trimmed.isEmpty {
                                    let createIdx = noteMatches.count
                                    HStack(spacing: 10) {
                                        Image(systemName: "plus.circle.fill")
                                            .foregroundStyle(theme.accent.swiftUIColor)
                                        Text("Create note \"\(trimmed)\"")
                                            .font(.system(size: 13.5, weight: .medium))
                                            .foregroundStyle(theme.textPrimary.swiftUIColor)
                                        Spacer()
                                        Text("↩")
                                            .font(.system(size: 11, design: .monospaced))
                                            .foregroundStyle(theme.textMuted.swiftUIColor)
                                    }
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 9)
                                    .background(
                                        RoundedRectangle(cornerRadius: 8)
                                            .fill(selectedIndex == createIdx ? theme.accentSoft.swiftUIColor : Color.clear)
                                    )
                                    .id(createIdx)
                                    .onTapGesture {
                                        state.createNewNote(title: trimmed)
                                        dismiss()
                                    }
                                }
                            }
                        }
                        .padding(8)
                    }
                    .frame(maxHeight: 340)
                    .onChange(of: selectedIndex) { _, newValue in
                        withAnimation(.hushMicro) {
                            proxy.scrollTo(newValue, anchor: .center)
                        }
                    }
                }

                // Subtle footer hint
                HStack(spacing: 14) {
                    Label("↑↓ navigate", systemImage: "arrow.up.arrow.down")
                    Label("↩ open", systemImage: "return")
                    Label("> commands", systemImage: "chevron.right")
                    Spacer()
                }
                .font(.system(size: 10.5))
                .foregroundStyle(theme.textMuted.swiftUIColor)
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(theme.sidebar.swiftUIColor.opacity(0.65))
            }
            .frame(width: 560)
            .background(theme.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
            .overlay(
                RoundedRectangle(cornerRadius: 14)
                    .stroke(theme.border.swiftUIColor, lineWidth: 1)
            )
            .shadow(color: Color.black.opacity(theme.appearance == .dark ? 0.5 : 0.16), radius: 32, y: 14)
            .padding(.bottom, 90)
            .transition(.scale(scale: 0.96).combined(with: .opacity))
        }
        .onAppear {
            selectedIndex = 0
            isFocused = true
        }
        .onChange(of: query) { _, _ in
            selectedIndex = 0
        }
        .onKeyPress(.upArrow) {
            if totalItemCount > 0 {
                selectedIndex = (selectedIndex - 1 + totalItemCount) % totalItemCount
            }
            return .handled
        }
        .onKeyPress(.downArrow) {
            if totalItemCount > 0 {
                selectedIndex = (selectedIndex + 1) % totalItemCount
            }
            return .handled
        }
        .onKeyPress(.escape) {
            dismiss()
            return .handled
        }
    }

    @ViewBuilder
    private func noteMatchRow(_ match: SearchMatch, isSelected: Bool, theme: HushTheme) -> some View {
        HStack(spacing: 10) {
            Image(systemName: match.note.isPinned ? "pin.fill" : "doc.text")
                .font(.system(size: 12))
                .foregroundStyle(isSelected ? theme.accent.swiftUIColor : theme.textMuted.swiftUIColor)
                .frame(width: 18)

            VStack(alignment: .leading, spacing: 2.5) {
                HStack(spacing: 6) {
                    Text(match.note.title)
                        .font(.system(size: 13.5, weight: .medium))
                        .foregroundStyle(theme.textPrimary.swiftUIColor)
                        .lineLimit(1)
                    if !match.note.folderPath.isEmpty {
                        Text(match.note.folderPath)
                            .font(.system(size: 10.5))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1.5)
                            .background(theme.surface.swiftUIColor.opacity(0.8), in: Capsule())
                    }
                }
                if !match.snippet.isEmpty {
                    Text(match.snippet)
                        .font(.system(size: 11.5))
                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                        .lineLimit(1)
                }
            }
            Spacer()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8.5)
        .background(
            RoundedRectangle(cornerRadius: 8)
                .fill(isSelected ? theme.accentSoft.swiftUIColor : Color.clear)
        )
        .contentShape(Rectangle())
    }

    @ViewBuilder
    private func commandRow(_ cmd: PaletteCommand, isSelected: Bool, theme: HushTheme) -> some View {
        HStack(spacing: 10) {
            Image(systemName: cmd.icon)
                .font(.system(size: 13))
                .foregroundStyle(isSelected ? theme.accent.swiftUIColor : theme.textSecondary.swiftUIColor)
                .frame(width: 20)
            VStack(alignment: .leading, spacing: 2) {
                Text(cmd.title)
                    .font(.system(size: 13.5, weight: .medium))
                    .foregroundStyle(theme.textPrimary.swiftUIColor)
                Text(cmd.subtitle)
                    .font(.system(size: 11.5))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
            }
            Spacer()
            if !cmd.shortcut.isEmpty {
                Text(cmd.shortcut)
                    .font(.system(size: 10.5, weight: .medium, design: .monospaced))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2.5)
                    .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 5))
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8.5)
        .background(
            RoundedRectangle(cornerRadius: 8)
                .fill(isSelected ? theme.accentSoft.swiftUIColor : Color.clear)
        )
        .contentShape(Rectangle())
    }

    private func executeSelection() {
        if isCommandMode {
            guard selectedIndex < commands.count else { return }
            let cmd = commands[selectedIndex]
            dismiss()
            cmd.action(state)
            return
        }

        if selectedIndex < noteMatches.count {
            state.selectNote(noteMatches[selectedIndex].note)
            dismiss()
        } else {
            let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty {
                state.createNewNote(title: trimmed)
                dismiss()
            }
        }
    }

    private func dismiss() {
        withAnimation(.hushMicro) {
            state.showQuickSwitcher = false
        }
        state.editorFocusToken += 1
    }
}
