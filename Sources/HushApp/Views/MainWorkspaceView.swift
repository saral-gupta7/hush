import SwiftUI
import HushCore

public struct MainWorkspaceView: View {
    @Bindable var state: AppState
    @ViewState private var sidebarWidth: CGFloat = 248

    public init(state: AppState) {
        self.state = state
    }

    public var body: some View {
        let theme = state.activeTheme

        ZStack {
            HStack(spacing: 0) {
                if state.settings.sidebarVisible {
                    SidebarView(state: state)
                        .frame(width: sidebarWidth)
                        .transition(.move(edge: .leading).combined(with: .opacity))

                    Rectangle()
                        .fill(theme.border.swiftUIColor.opacity(0.65))
                        .frame(width: 0.75)
                }

                VStack(spacing: 0) {
                    // Minimalist floating top bar
                    WorkspaceTopBar(state: state)

                    EditorCanvasView(state: state)
                }
            }
            .background(theme.canvas.swiftUIColor)
            .animation(.hushSnappy, value: state.settings.sidebarVisible)
            .animation(.hushGentle, value: theme.id)

            // Cmd+K Quick Switcher overlay
            if state.showQuickSwitcher {
                QuickSwitcherView(state: state)
                    .zIndex(20)
            }

            // Cmd+Shift+T Theme Gallery overlay
            if state.showThemePicker {
                ThemePickerView(state: state)
                    .zIndex(25)
            }

            // Snappy toast pill
            if let message = state.toastMessage {
                VStack {
                    Spacer()
                    HStack(spacing: 7) {
                        Image(systemName: state.toastIcon)
                            .font(.system(size: 11.5, weight: .semibold))
                            .foregroundStyle(theme.accent.swiftUIColor)
                        Text(message)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(theme.textPrimary.swiftUIColor)
                    }
                    .padding(.horizontal, 13)
                    .padding(.vertical, 7.5)
                    .background(theme.elevated.swiftUIColor, in: Capsule())
                    .overlay(Capsule().stroke(theme.border.swiftUIColor, lineWidth: 0.9))
                    .shadow(color: Color.black.opacity(theme.appearance == .dark ? 0.35 : 0.1), radius: 14, y: 6)
                    .padding(.bottom, 48)
                }
                .allowsHitTesting(false)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .zIndex(30)
            }
        }
        .preferredColorScheme(theme.colorScheme)
        .sheet(isPresented: $state.showSettings) {
            SettingsView(state: state)
                .preferredColorScheme(theme.colorScheme)
        }
        .onAppear {
            state.syncSystemAppearance()
        }
    }
}

private struct WorkspaceTopBar: View {
    @Bindable var state: AppState

    var body: some View {
        let theme = state.activeTheme
        HStack(spacing: 8) {
            // Left traffic-light breathing space when sidebar is hidden
            if !state.settings.sidebarVisible {
                Spacer().frame(width: 68)
            }

            Button {
                state.toggleSidebar()
            } label: {
                Image(systemName: "sidebar.left")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(theme.textSecondary.swiftUIColor)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(HushIconButtonStyle(theme: theme))
            .help("Toggle Sidebar (⌘\\)")

            if let note = state.selectedNote {
                HStack(spacing: 5) {
                    if !note.folderPath.isEmpty {
                        Text(note.folderPath)
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                        Text("/")
                            .font(.system(size: 11))
                            .foregroundStyle(theme.textMuted.swiftUIColor.opacity(0.6))
                    }
                    Text(note.title)
                        .font(.system(size: 12.5, weight: .medium))
                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                        .lineLimit(1)
                }
                .padding(.leading, 4)
            }

            Spacer()

            // Quick Switcher trigger pill
            Button {
                withAnimation(.hushSnappy) { state.showQuickSwitcher = true }
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .font(.system(size: 10.5))
                    Text("Jump")
                        .font(.system(size: 11.5))
                    Text("⌘K")
                        .font(.system(size: 10, weight: .medium, design: .monospaced))
                        .opacity(0.7)
                }
                .foregroundStyle(theme.textMuted.swiftUIColor)
                .padding(.horizontal, 9)
                .padding(.vertical, 4.5)
                .background(theme.surface.swiftUIColor.opacity(0.55), in: Capsule())
            }
            .buttonStyle(.plain)
            .help("Quick Switcher (⌘K)")

            Button {
                state.toggleReadingMode()
            } label: {
                Image(systemName: state.isReadingMode ? "book.closed.fill" : "book.closed")
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(state.isReadingMode ? theme.accent.swiftUIColor : theme.textSecondary.swiftUIColor)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(HushIconButtonStyle(theme: theme))
            .help("Reading Mode (⌘⇧R or <leader>mr)")

            Button {
                withAnimation(.hushSnappy) { state.showThemePicker = true }
            } label: {
                Image(systemName: "paintpalette")
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(theme.textSecondary.swiftUIColor)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(HushIconButtonStyle(theme: theme))
            .help("Themes (⌘⇧T)")

            Button {
                state.showSettings = true
            } label: {
                Image(systemName: "gearshape")
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(theme.textSecondary.swiftUIColor)
                    .frame(width: 28, height: 28)
            }
            .buttonStyle(HushIconButtonStyle(theme: theme))
            .help("Settings (⌘,)")
        }
        .padding(.horizontal, 12)
        .frame(height: 40)
        .background(theme.canvas.swiftUIColor)
    }
}
