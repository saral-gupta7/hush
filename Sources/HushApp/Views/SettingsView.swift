import SwiftUI
import HushCore

private enum SettingsTab: String, CaseIterable {
    case general = "General"
    case typography = "Typography"
    case vim = "Vim & Neovim"

    var icon: String {
        switch self {
        case .general: "slider.horizontal.3"
        case .typography: "textformat"
        case .vim: "terminal"
        }
    }
}

public struct SettingsView: View {
    @Bindable var state: AppState
    @ViewState private var activeTab: SettingsTab = .general
    @Environment(\.dismiss) private var dismiss

    public var body: some View {
        let theme = state.activeTheme
        VStack(spacing: 0) {
            // Tab bar
            HStack(spacing: 6) {
                ForEach(SettingsTab.allCases, id: \.self) { tab in
                    Button {
                        withAnimation(.hushMicro) { activeTab = tab }
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: tab.icon)
                                .font(.system(size: 11.5))
                            Text(tab.rawValue)
                                .font(.system(size: 12.5, weight: activeTab == tab ? .semibold : .regular))
                        }
                        .foregroundStyle(activeTab == tab ? theme.textPrimary.swiftUIColor : theme.textMuted.swiftUIColor)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6.5)
                        .background(
                            Capsule().fill(activeTab == tab ? theme.surface.swiftUIColor : Color.clear)
                        )
                    }
                    .buttonStyle(.plain)
                }

                Spacer()

                Button {
                    state.showSettings = false
                    dismiss()
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 11.5, weight: .semibold))
                        .foregroundStyle(theme.textMuted.swiftUIColor)
                        .frame(width: 24, height: 24)
                }
                .buttonStyle(HushIconButtonStyle(theme: theme))
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 12)

            Rectangle()
                .fill(theme.border.swiftUIColor)
                .frame(height: 0.75)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 18) {
                    switch activeTab {
                    case .general:
                        generalSection(theme: theme)
                    case .typography:
                        typographySection(theme: theme)
                    case .vim:
                        vimSection(theme: theme)
                    }
                }
                .padding(22)
            }
        }
        .frame(width: 560, height: 470)
        .background(theme.elevated.swiftUIColor)
    }

    @ViewBuilder
    private func generalSection(theme: HushTheme) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            settingHeader("Notes Vault", subtitle: "Plain .md files stored locally. Open any existing Obsidian vault directly.", theme: theme)

            HStack(spacing: 10) {
                Image(systemName: "folder.fill")
                    .foregroundStyle(theme.accent.swiftUIColor)
                Text(state.settings.vaultPath)
                    .font(.system(size: 12, design: .monospaced))
                    .foregroundStyle(theme.textSecondary.swiftUIColor)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer()
                Button("Change…") {
                    state.chooseVaultFolder()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
            .padding(12)
            .background(theme.canvas.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(theme.border.swiftUIColor, lineWidth: 0.8))

            Divider().opacity(0.4)

            settingHeader("Appearance", subtitle: "Default themes are crafted for low eye strain day and night.", theme: theme)

            Toggle("Follow macOS Light / Dark appearance", isOn: $state.settings.followSystemAppearance)
                .toggleStyle(.switch)

            if state.settings.followSystemAppearance {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Light Theme")
                            .font(.system(size: 11.5))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                        Picker("", selection: $state.settings.lightThemeID) {
                            ForEach(HushTheme.allThemes.filter { $0.appearance == .light }) { t in
                                Text(t.name).tag(t.id)
                            }
                        }
                        .labelsHidden()
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Dark Theme")
                            .font(.system(size: 11.5))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                        Picker("", selection: $state.settings.darkThemeID) {
                            ForEach(HushTheme.allThemes.filter { $0.appearance == .dark }) { t in
                                Text(t.name).tag(t.id)
                            }
                        }
                        .labelsHidden()
                    }
                }
            }

            Toggle("Show subtle word & character count", isOn: $state.settings.showWordCount)
                .toggleStyle(.switch)
        }
    }

    @ViewBuilder
    private func typographySection(theme: HushTheme) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            settingHeader("Typeface", subtitle: "Calibrated for long-form calm reading and writing.", theme: theme)

            HStack(spacing: 10) {
                ForEach(EditorFontStyle.allCases) { style in
                    let selected = state.settings.fontStyle == style
                    Button {
                        withAnimation(.hushMicro) { state.settings.fontStyle = style }
                    } label: {
                        VStack(alignment: .leading, spacing: 6) {
                            Text("Ag")
                                .font(.system(size: 22, weight: .medium, design: style == .editorialSerif ? .serif : (style == .monospace ? .monospaced : .default)))
                                .foregroundStyle(selected ? theme.accent.swiftUIColor : theme.textPrimary.swiftUIColor)
                            Text(style.displayName)
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(theme.textSecondary.swiftUIColor)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(selected ? theme.accentSoft.swiftUIColor : theme.canvas.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(
                            RoundedRectangle(cornerRadius: 10)
                                .stroke(selected ? theme.accent.swiftUIColor : theme.border.swiftUIColor, lineWidth: selected ? 1.4 : 0.8)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }

            VStack(alignment: .leading, spacing: 12) {
                sliderRow(title: "Font Size", valueText: "\(Int(state.settings.fontSize)) pt", theme: theme) {
                    Slider(value: $state.settings.fontSize, in: 13...22, step: 0.5)
                }
                sliderRow(title: "Line Height", valueText: String(format: "%.2f×", state.settings.lineHeightMultiple), theme: theme) {
                    Slider(value: $state.settings.lineHeightMultiple, in: 1.3...2.0, step: 0.04)
                }
                sliderRow(title: "Reading Measure", valueText: "\(Int(state.settings.maxContentWidth)) pt", theme: theme) {
                    Slider(value: $state.settings.maxContentWidth, in: 540...920, step: 20)
                }
            }
        }
    }

    @ViewBuilder
    private func vimSection(theme: HushTheme) -> some View {
        let snap = state.neovimSnapshot
        VStack(alignment: .leading, spacing: 14) {
            settingHeader("Native Vim & Neovim Sync", subtitle: "True modal editing with automatic import from your ~/.config/nvim Lua config.", theme: theme)

            Toggle("Enable Native Vim Keybindings", isOn: $state.settings.vimEnabled)
                .toggleStyle(.switch)

            Toggle("Sync keymaps & leader from ~/.config/nvim", isOn: $state.settings.syncNeovimConfig)
                .toggleStyle(.switch)
                .onChange(of: state.settings.syncNeovimConfig) { _, _ in
                    state.reloadNeovimConfig(silent: false)
                }

            // Detected Neovim status card
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Circle()
                        .fill(snap.detected ? theme.checkboxDone.swiftUIColor : theme.textMuted.swiftUIColor)
                        .frame(width: 8, height: 8)
                    Text(snap.detected ? "Connected to Neovim config" : "No ~/.config/nvim detected")
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(theme.textPrimary.swiftUIColor)
                    if snap.isLazyVim {
                        Text("LazyVim")
                            .font(.system(size: 10, weight: .semibold, design: .monospaced))
                            .foregroundStyle(theme.accent.swiftUIColor)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(theme.accentSoft.swiftUIColor, in: Capsule())
                    }
                    Spacer()
                    Button("Reload") {
                        state.reloadNeovimConfig(silent: false)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }

                if snap.detected {
                    HStack(spacing: 16) {
                        Label("Leader: \(snap.leaderKey == " " ? "Space" : snap.leaderKey)", systemImage: "command")
                        if let cs = snap.detectedColorscheme {
                            Label("Colorscheme: \(cs)", systemImage: "paintpalette")
                        }
                        if snap.keepNormalModeConcealed {
                            Label("Conceal in Normal", systemImage: "eye.slash")
                        }
                    }
                    .font(.system(size: 11, design: .monospaced))
                    .foregroundStyle(theme.textSecondary.swiftUIColor)

                    if !snap.keymaps.isEmpty {
                        Divider().opacity(0.4)
                        Text("Imported Keymaps")
                            .font(.system(size: 10.5, weight: .semibold))
                            .foregroundStyle(theme.textMuted.swiftUIColor)

                        VStack(spacing: 5) {
                            ForEach(snap.keymaps.prefix(8)) { map in
                                HStack(spacing: 8) {
                                    Text(map.mode.uppercased())
                                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(theme.accent.swiftUIColor)
                                        .frame(width: 18)
                                    Text(map.lhs)
                                        .font(.system(size: 11.5, weight: .semibold, design: .monospaced))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 4))
                                    Text("→")
                                        .foregroundStyle(theme.textMuted.swiftUIColor)
                                    Text(map.description ?? map.rhs)
                                        .font(.system(size: 11.5, design: .monospaced))
                                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                                        .lineLimit(1)
                                    Spacer()
                                }
                            }
                        }
                    }

                    if snap.detectedColorscheme != nil {
                        Button("Match Neovim Colorscheme Now") {
                            state.applyNeovimColorscheme()
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(theme.accent.swiftUIColor)
                        .controlSize(.small)
                        .padding(.top, 4)
                    }
                }
            }
            .padding(14)
            .background(theme.canvas.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(theme.border.swiftUIColor, lineWidth: 0.8))
        }
    }

    @ViewBuilder
    private func settingHeader(_ title: String, subtitle: String, theme: HushTheme) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(.system(size: 13.5, weight: .semibold))
                .foregroundStyle(theme.textPrimary.swiftUIColor)
            Text(subtitle)
                .font(.system(size: 11.5))
                .foregroundStyle(theme.textMuted.swiftUIColor)
        }
    }

    @ViewBuilder
    private func sliderRow<Content: View>(title: String, valueText: String, theme: HushTheme, @ViewBuilder slider: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(title)
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(theme.textPrimary.swiftUIColor)
                Spacer()
                Text(valueText)
                    .font(.system(size: 11.5, design: .monospaced))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
            }
            slider()
                .tint(theme.accent.swiftUIColor)
        }
    }
}
