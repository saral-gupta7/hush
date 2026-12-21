import SwiftUI
import HushCore

public struct EmptyStateView: View {
    @Bindable var state: AppState

    public var body: some View {
        let theme = state.activeTheme
        VStack(spacing: 14) {
            Image(systemName: "doc.plaintext")
                .font(.system(size: 32, weight: .light))
                .foregroundStyle(theme.textMuted.swiftUIColor.opacity(0.65))

            Text("A quiet place to think.")
                .font(.system(size: 20, weight: .medium, design: .serif))
                .foregroundStyle(theme.textPrimary.swiftUIColor)

            Text("Press ⌘N to start a new Markdown note, or ⌘K to jump anywhere.")
                .font(.system(size: 13))
                .foregroundStyle(theme.textMuted.swiftUIColor)

            Button {
                state.createNewNote()
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "plus")
                        .font(.system(size: 11.5, weight: .semibold))
                    Text("New Note")
                        .font(.system(size: 13, weight: .medium))
                }
                .foregroundStyle(theme.canvas.swiftUIColor)
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
                .background(theme.accent.swiftUIColor, in: Capsule())
            }
            .buttonStyle(.plain)
            .padding(.top, 4)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
