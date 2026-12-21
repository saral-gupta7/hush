import SwiftUI
import HushCore

public struct QuickCaptureView: View {
    @Bindable var state: AppState
    var onClose: (() -> Void)? = nil

    @ViewState private var draft: String = ""
    @ViewState private var capturedCheckmark = false
    @FocusState private var isFocused: Bool

    public var body: some View {
        let theme = state.activeTheme
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                HStack(spacing: 6) {
                    Circle()
                        .fill(theme.accent.swiftUIColor)
                        .frame(width: 7, height: 7)
                    Text("Quick Capture")
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(theme.textPrimary.swiftUIColor)
                }
                Spacer()
                Text("⌘⇧Space")
                    .font(.system(size: 10, weight: .medium, design: .monospaced))
                    .foregroundStyle(theme.textMuted.swiftUIColor)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 5))
            }

            ZStack(alignment: .topLeading) {
                if draft.isEmpty {
                    Text("Capture a fleeting thought…")
                        .font(.system(size: 13.5))
                        .foregroundStyle(theme.textMuted.swiftUIColor)
                        .padding(.top, 7)
                        .padding(.leading, 5)
                }

                TextEditor(text: $draft)
                    .font(.system(size: 13.5))
                    .foregroundStyle(theme.textPrimary.swiftUIColor)
                    .scrollContentBackground(.hidden)
                    .focused($isFocused)
                    .frame(minHeight: 96, maxHeight: 160)
            }
            .padding(8)
            .background(theme.canvas.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
            .overlay(
                RoundedRectangle(cornerRadius: 10)
                    .stroke(theme.border.swiftUIColor, lineWidth: 0.9)
            )

            HStack(spacing: 8) {
                Button {
                    submit(asNewNote: true)
                } label: {
                    Text("New Note")
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(theme.textSecondary.swiftUIColor)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5.5)
                        .background(theme.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 7))
                }
                .buttonStyle(.plain)
                .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                Spacer()

                Button {
                    submit(asNewNote: false)
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: capturedCheckmark ? "checkmark" : "tray.and.arrow.down.fill")
                            .font(.system(size: 11))
                            .contentTransition(.symbolEffect(.replace))
                        Text(capturedCheckmark ? "Saved" : "Save to Inbox")
                            .font(.system(size: 12, weight: .semibold))
                    }
                    .foregroundStyle(theme.canvas.swiftUIColor)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(theme.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(14)
        .frame(width: 340)
        .background(theme.elevated.swiftUIColor)
        .onAppear {
            isFocused = true
        }
    }

    private func submit(asNewNote: Bool) {
        let content = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !content.isEmpty else { return }
        state.submitQuickCapture(content, asNewNote: asNewNote)
        withAnimation(.hushMicro) {
            capturedCheckmark = true
            draft = ""
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.65) {
            withAnimation(.hushMicro) {
                capturedCheckmark = false
            }
            onClose?()
        }
    }
}
