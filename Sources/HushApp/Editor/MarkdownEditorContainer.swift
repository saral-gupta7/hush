import AppKit
import SwiftUI
import HushCore
import HushVim

public struct MarkdownEditorRepresentable: NSViewRepresentable {
    @Bindable var state: AppState

    public init(state: AppState) {
        self.state = state
    }

    public func makeNSView(context: Context) -> NSScrollView {
        let scrollView = NSScrollView()
        scrollView.hasVerticalScroller = true
        scrollView.hasHorizontalScroller = false
        scrollView.autohidesScrollers = true
        scrollView.scrollerStyle = .overlay
        scrollView.borderType = .noBorder
        scrollView.drawsBackground = true
        scrollView.backgroundColor = state.activeTheme.canvas.nsColor

        let textStorage = NSTextStorage()
        let layoutManager = NSLayoutManager()
        textStorage.addLayoutManager(layoutManager)
        let textContainer = NSTextContainer(size: NSSize(width: 700, height: CGFloat.greatestFiniteMagnitude))
        textContainer.widthTracksTextView = false
        layoutManager.addTextContainer(textContainer)

        let textView = HushTextView(frame: .zero, textContainer: textContainer)
        textView.minSize = NSSize(width: 0, height: 0)
        textView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        textView.isVerticallyResizable = true
        textView.isHorizontallyResizable = false
        textView.autoresizingMask = [.width]

        wireCallbacks(textView)
        applyConfiguration(to: textView, scrollView: scrollView)
        textView.syncContentIfNeeded(state.editorText, resetVimTo: state.settings.vimEnabled ? .normal : .insert)

        scrollView.documentView = textView
        context.coordinator.textView = textView
        context.coordinator.scrollView = scrollView
        context.coordinator.lastFocusToken = state.editorFocusToken
        context.coordinator.lastNoteID = state.selectedNoteID
        context.coordinator.observeResize(scrollView: scrollView, textView: textView)

        return scrollView
    }

    public func updateNSView(_ scrollView: NSScrollView, context: Context) {
        guard let textView = context.coordinator.textView else { return }
        applyConfiguration(to: textView, scrollView: scrollView)

        let noteSwitched = context.coordinator.lastNoteID != state.selectedNoteID
        if noteSwitched {
            context.coordinator.lastNoteID = state.selectedNoteID
            textView.syncContentIfNeeded(state.editorText, resetVimTo: state.vimMode)
            scrollView.documentView?.scroll(.zero)
        } else if textView.string != state.editorText {
            textView.syncContentIfNeeded(state.editorText)
        }

        if context.coordinator.lastFocusToken != state.editorFocusToken {
            context.coordinator.lastFocusToken = state.editorFocusToken
            DispatchQueue.main.async {
                textView.window?.makeFirstResponder(textView)
            }
        }

        textView.updateInsetsForWidth(scrollView.contentSize.width)
    }

    private func applyConfiguration(to textView: HushTextView, scrollView: NSScrollView) {
        let theme = state.activeTheme
        let needsThemeRefresh = textView.currentTheme != theme
            || textView.fontStyle != state.settings.fontStyle
            || textView.baseFontSize != state.settings.fontSize
            || textView.lineHeightMultiple != state.settings.lineHeightMultiple
            || textView.maxContentWidth != state.settings.maxContentWidth

        textView.currentTheme = theme
        textView.fontStyle = state.settings.fontStyle
        textView.baseFontSize = CGFloat(state.settings.fontSize)
        textView.lineHeightMultiple = CGFloat(state.settings.lineHeightMultiple)
        textView.maxContentWidth = CGFloat(state.settings.maxContentWidth)
        textView.vaultRootURL = URL(fileURLWithPath: state.settings.vaultPath)
        textView.vimEngine.config = state.vimConfig
        textView.keepNormalModeConcealed = state.neovimSnapshot.keepNormalModeConcealed
        textView.vimEnabled = state.settings.vimEnabled
        textView.isReadingMode = state.isReadingMode

        scrollView.backgroundColor = theme.canvas.nsColor

        if needsThemeRefresh {
            textView.applyThemeAndTypography()
            textView.updateInsetsForWidth(scrollView.contentSize.width)
        }
    }

    private func wireCallbacks(_ textView: HushTextView) {
        textView.onTextChanged = { [weak state] newText in
            state?.editorDidChangeText(newText)
        }
        textView.onVimStateChanged = { [weak state] mode, cmdLine, pending in
            guard let state else { return }
            withAnimation(.hushMicro) {
                state.vimMode = mode
                state.vimCommandLine = cmdLine
                state.vimPendingKeys = pending
            }
        }
        textView.onVimHostAction = { [weak state] action in
            state?.handleVimHostAction(action)
        }
        textView.onCheckboxToggled = { [weak state] checked in
            state?.showToast(checked ? "Completed" : "Unchecked", icon: checked ? "checkmark.circle.fill" : "circle")
        }
        textView.onRequestSaveImage = { [weak state] data, ext, completion in
            Task { @MainActor in
                let path = await state?.saveImageAttachment(data: data, fileExtension: ext)
                completion(path)
            }
        }
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    @MainActor
    public final class Coordinator {
        weak var textView: HushTextView?
        weak var scrollView: NSScrollView?
        var lastFocusToken: Int = 0
        var lastNoteID: String?
        nonisolated(unsafe) private var resizeObserver: NSObjectProtocol?

        deinit {
            if let resizeObserver {
                NotificationCenter.default.removeObserver(resizeObserver)
            }
        }

        func observeResize(scrollView: NSScrollView, textView: HushTextView) {
            scrollView.contentView.postsFrameChangedNotifications = true
            resizeObserver = NotificationCenter.default.addObserver(
                forName: NSView.frameDidChangeNotification,
                object: scrollView.contentView,
                queue: .main
            ) { [weak scrollView, weak textView] _ in
                Task { @MainActor in
                    guard let scrollView, let textView else { return }
                    textView.updateInsetsForWidth(scrollView.contentSize.width)
                }
            }
        }
    }
}

public struct EditorCanvasView: View {
    @Bindable var state: AppState

    public var body: some View {
        let theme = state.activeTheme
        ZStack(alignment: .bottom) {
            theme.canvas.swiftUIColor
                .ignoresSafeArea()
                .animation(.hushGentle, value: theme.id)

            if state.selectedNote != nil {
                MarkdownEditorRepresentable(state: state)
                    .padding(.bottom, 34)
            } else {
                EmptyStateView(state: state)
            }

            // Whisper-quiet editorial bottom bar
            EditorStatusBar(state: state)
        }
    }
}

private struct EditorStatusBar: View {
    @Bindable var state: AppState
    @ViewState private var savePulseScale: CGFloat = 1.0

    var body: some View {
        let theme = state.activeTheme
        HStack(spacing: 12) {
            // Vim mode pill or command prompt
            if state.settings.vimEnabled {
                if let commandLine = state.vimCommandLine {
                    HStack(spacing: 6) {
                        Text(commandLine)
                            .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                            .foregroundStyle(theme.textPrimary.swiftUIColor)
                        Rectangle()
                            .fill(theme.accent.swiftUIColor)
                            .frame(width: 6, height: 12)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 4)
                    .background(theme.elevated.swiftUIColor, in: Capsule())
                    .overlay(Capsule().stroke(theme.border.swiftUIColor, lineWidth: 1))
                    .transition(.scale(scale: 0.94).combined(with: .opacity))
                } else {
                    HStack(spacing: 6) {
                        Circle()
                            .fill(vimColor(for: state.vimMode, theme: theme))
                            .frame(width: 6, height: 6)
                        Text(state.vimMode.rawValue)
                            .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                            .tracking(0.6)
                            .foregroundStyle(vimColor(for: state.vimMode, theme: theme))
                        if !state.vimPendingKeys.isEmpty {
                            Text(state.vimPendingKeys)
                                .font(.system(size: 10.5, weight: .medium, design: .monospaced))
                                .foregroundStyle(theme.textMuted.swiftUIColor)
                        }
                    }
                    .padding(.horizontal, 9)
                    .padding(.vertical, 3.5)
                    .background(vimColor(for: state.vimMode, theme: theme).opacity(0.11), in: Capsule())
                    .animation(.hushMicro, value: state.vimMode)
                }
            }

            if state.isReadingMode {
                Button {
                    state.toggleReadingMode()
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: "book.closed.fill")
                            .font(.system(size: 9.5))
                        Text("READING")
                            .font(.system(size: 10, weight: .semibold, design: .monospaced))
                            .tracking(0.5)
                    }
                    .foregroundStyle(theme.accent.swiftUIColor)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3.5)
                    .background(theme.accentSoft.swiftUIColor, in: Capsule())
                }
                .buttonStyle(.plain)
                .transition(.scale(scale: 0.9).combined(with: .opacity))
            }

            Spacer()

            // Subtle word/character count & save pulse
            if state.settings.showWordCount, state.selectedNote != nil {
                let stats = state.currentStats
                HStack(spacing: 10) {
                    Text("\(stats.words) \(stats.words == 1 ? "word" : "words")")
                    Text("·")
                        .foregroundStyle(theme.textMuted.swiftUIColor.opacity(0.5))
                    Text("\(stats.characters) chars")
                    Text("·")
                        .foregroundStyle(theme.textMuted.swiftUIColor.opacity(0.5))
                    Text("\(stats.readingMinutes) min")

                    Circle()
                        .fill(state.isSaving ? theme.accent.swiftUIColor : theme.checkboxDone.swiftUIColor.opacity(0.75))
                        .frame(width: 5.5, height: 5.5)
                        .scaleEffect(savePulseScale)
                        .help("All changes saved locally")
                }
                .font(.system(size: 11, weight: .regular, design: .rounded))
                .foregroundStyle(theme.textMuted.swiftUIColor)
                .contentTransition(.numericText())
            }
        }
        .padding(.horizontal, 18)
        .frame(height: 34)
        .background(
            theme.canvas.swiftUIColor.opacity(0.92)
                .overlay(alignment: .top) {
                    Rectangle()
                        .fill(theme.border.swiftUIColor.opacity(0.45))
                        .frame(height: 0.5)
                }
        )
        .onChange(of: state.savePulseCount) { _, _ in
            withAnimation(.hushMicro) { savePulseScale = 1.55 }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.22) {
                withAnimation(.hushGentle) { savePulseScale = 1.0 }
            }
        }
    }

    private func vimColor(for mode: VimMode, theme: HushTheme) -> Color {
        switch mode {
        case .normal: theme.vimNormal.swiftUIColor
        case .insert: theme.vimInsert.swiftUIColor
        case .visual, .visualLine: theme.vimVisual.swiftUIColor
        case .command: theme.vimCommand.swiftUIColor
        }
    }
}
