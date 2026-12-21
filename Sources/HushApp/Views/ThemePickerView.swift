import SwiftUI
import HushCore

private enum ThemeFilter: String, CaseIterable {
    case all = "All"
    case light = "Light"
    case dark = "Dark"
}

public struct ThemePickerView: View {
    @Bindable var state: AppState
    @ViewState private var filter: ThemeFilter = .all
    @ViewState private var hoveredID: String? = nil

    private var filteredThemes: [HushTheme] {
        switch filter {
        case .all: HushTheme.allThemes
        case .light: HushTheme.allThemes.filter { $0.appearance == .light }
        case .dark: HushTheme.allThemes.filter { $0.appearance == .dark }
        }
    }

    private let columns = [
        GridItem(.adaptive(minimum: 158, maximum: 190), spacing: 12)
    ]

    public var body: some View {
        let theme = state.activeTheme
        ZStack {
            Color.black.opacity(theme.appearance == .dark ? 0.45 : 0.22)
                .ignoresSafeArea()
                .onTapGesture { dismiss() }

            VStack(spacing: 0) {
                // Header
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Themes")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(theme.textPrimary.swiftUIColor)
                        Text("Hover any card to preview live across your canvas.")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                    }

                    Spacer()

                    if let nvimScheme = state.neovimSnapshot.detectedColorscheme,
                       let matched = HushTheme.matchingNeovimColorscheme(nvimScheme) {
                        Button {
                            state.selectTheme(matched)
                            dismiss()
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: "terminal.fill")
                                    .font(.system(size: 10.5))
                                Text("Match Neovim (\(matched.name))")
                                    .font(.system(size: 11.5, weight: .medium))
                            }
                            .foregroundStyle(theme.accent.swiftUIColor)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(theme.accentSoft.swiftUIColor, in: Capsule())
                        }
                        .buttonStyle(.plain)
                    }

                    // Filter pills
                    HStack(spacing: 2) {
                        ForEach(ThemeFilter.allCases, id: \.self) { item in
                            Button {
                                withAnimation(.hushMicro) { filter = item }
                            } label: {
                                Text(item.rawValue)
                                    .font(.system(size: 11.5, weight: filter == item ? .semibold : .regular))
                                    .foregroundStyle(filter == item ? theme.textPrimary.swiftUIColor : theme.textMuted.swiftUIColor)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 4.5)
                                    .background(
                                        Capsule().fill(filter == item ? theme.elevated.swiftUIColor : Color.clear)
                                    )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(3)
                    .background(theme.surface.swiftUIColor, in: Capsule())

                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(theme.textMuted.swiftUIColor)
                            .frame(width: 26, height: 26)
                    }
                    .buttonStyle(HushIconButtonStyle(theme: theme))
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)

                Rectangle()
                    .fill(theme.border.swiftUIColor)
                    .frame(height: 0.75)

                // Grid of 18 theme cards
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVGrid(columns: columns, spacing: 12) {
                        ForEach(filteredThemes) { candidate in
                            ThemeCard(
                                candidate: candidate,
                                isSelected: state.settings.themeID == candidate.id && !state.settings.followSystemAppearance,
                                isHovered: hoveredID == candidate.id
                            )
                            .onHover { hovering in
                                withAnimation(.hushMicro) {
                                    hoveredID = hovering ? candidate.id : (hoveredID == candidate.id ? nil : hoveredID)
                                    state.previewThemeID = hovering ? candidate.id : (state.previewThemeID == candidate.id ? nil : state.previewThemeID)
                                }
                            }
                            .onTapGesture {
                                state.selectTheme(candidate)
                                dismiss()
                            }
                        }
                    }
                    .padding(20)
                }
                .frame(maxHeight: 460)

                // System appearance toggle footer
                HStack {
                    Toggle(isOn: $state.settings.followSystemAppearance) {
                        Text("Automatically switch between \(HushTheme.theme(withID: state.settings.lightThemeID).name) & \(HushTheme.theme(withID: state.settings.darkThemeID).name) with macOS appearance")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textSecondary.swiftUIColor)
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)
                    Spacer()
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                .background(theme.sidebar.swiftUIColor.opacity(0.65))
            }
            .frame(width: 720)
            .background(theme.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .stroke(theme.border.swiftUIColor, lineWidth: 1)
            )
            .shadow(color: Color.black.opacity(theme.appearance == .dark ? 0.5 : 0.18), radius: 36, y: 16)
            .transition(.scale(scale: 0.96).combined(with: .opacity))
        }
        .onKeyPress(.escape) {
            dismiss()
            return .handled
        }
    }

    private func dismiss() {
        withAnimation(.hushMicro) {
            state.previewThemeID = nil
            state.showThemePicker = false
        }
        state.editorFocusToken += 1
    }
}

private struct ThemeCard: View {
    let candidate: HushTheme
    let isSelected: Bool
    let isHovered: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            // Miniature live editorial preview
            ZStack(alignment: .topLeading) {
                HStack(spacing: 0) {
                    // Mini sidebar
                    VStack(alignment: .leading, spacing: 4) {
                        RoundedRectangle(cornerRadius: 2)
                            .fill(candidate.accent.swiftUIColor.opacity(0.8))
                            .frame(width: 24, height: 3)
                        RoundedRectangle(cornerRadius: 2)
                            .fill(candidate.textMuted.swiftUIColor.opacity(0.45))
                            .frame(width: 20, height: 2.5)
                        RoundedRectangle(cornerRadius: 2)
                            .fill(candidate.textMuted.swiftUIColor.opacity(0.35))
                            .frame(width: 16, height: 2.5)
                        Spacer()
                    }
                    .padding(7)
                    .frame(width: 38, alignment: .leading)
                    .background(candidate.sidebar.swiftUIColor)

                    // Mini canvas
                    VStack(alignment: .leading, spacing: 4.5) {
                        RoundedRectangle(cornerRadius: 2)
                            .fill(candidate.heading.swiftUIColor)
                            .frame(width: 64, height: 5)
                        RoundedRectangle(cornerRadius: 1.5)
                            .fill(candidate.textPrimary.swiftUIColor.opacity(0.75))
                            .frame(width: 88, height: 3)
                        RoundedRectangle(cornerRadius: 1.5)
                            .fill(candidate.textSecondary.swiftUIColor.opacity(0.6))
                            .frame(width: 72, height: 3)

                        // Mini code block
                        HStack(spacing: 3) {
                            RoundedRectangle(cornerRadius: 1.5)
                                .fill(candidate.codeKeyword.swiftUIColor)
                                .frame(width: 16, height: 3)
                            RoundedRectangle(cornerRadius: 1.5)
                                .fill(candidate.codeString.swiftUIColor)
                                .frame(width: 26, height: 3)
                            RoundedRectangle(cornerRadius: 1.5)
                                .fill(candidate.codeFunction.swiftUIColor)
                                .frame(width: 14, height: 3)
                        }
                        .padding(5)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(candidate.codeBackground.swiftUIColor, in: RoundedRectangle(cornerRadius: 4))
                        Spacer()
                    }
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(candidate.canvas.swiftUIColor)
                }
            }
            .frame(height: 76)
            .clipShape(RoundedRectangle(cornerRadius: 9))
            .overlay(
                RoundedRectangle(cornerRadius: 9)
                    .stroke(isSelected ? candidate.accent.swiftUIColor : candidate.border.swiftUIColor, lineWidth: isSelected ? 1.8 : 0.9)
            )

            // Theme metadata + swatches
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(candidate.name)
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(candidate.appearance == .dark ? Color.primary : Color.primary)
                        .lineLimit(1)
                    Text(candidate.subtitle)
                        .font(.system(size: 10.5))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 4)
                HStack(spacing: -3) {
                    ForEach(Array(candidate.previewSwatches.dropFirst(2).enumerated()), id: \.offset) { _, swatch in
                        Circle()
                            .fill(swatch.swiftUIColor)
                            .frame(width: 10, height: 10)
                            .overlay(Circle().stroke(Color.black.opacity(0.15), lineWidth: 0.5))
                    }
                }
            }
            .padding(.horizontal, 2)
        }
        .padding(8)
        .background(
            RoundedRectangle(cornerRadius: 12)
                .fill(isHovered ? Color.primary.opacity(0.05) : Color.clear)
        )
        .scaleEffect(isHovered ? 1.025 : 1.0)
        .animation(.hushMicro, value: isHovered)
    }
}
