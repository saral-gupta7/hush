import Foundation

public enum VimMode: String, Equatable, Sendable {
    case normal = "NORMAL"
    case insert = "INSERT"
    case visual = "VISUAL"
    case visualLine = "V-LINE"
    case command = "COMMAND"
}

public struct VimKeyEvent: Equatable, Sendable {
    public let characters: String
    public let isControl: Bool
    public let isEscape: Bool
    public let isReturn: Bool
    public let isBackspace: Bool

    public init(
        characters: String,
        isControl: Bool = false,
        isEscape: Bool = false,
        isReturn: Bool = false,
        isBackspace: Bool = false
    ) {
        self.characters = characters
        self.isControl = isControl
        self.isEscape = isEscape
        self.isReturn = isReturn
        self.isBackspace = isBackspace
    }
}

public enum VimHostAction: Equatable, Sendable {
    case none
    case save
    case toggleReadingMode
    case openQuickSwitcher
    case openThemePicker
    case selectTheme(String)
    case newNote
    case toggleSidebar
    case undo
    case redo
    case showToast(String)
}

public struct VimStepResult: Equatable, Sendable {
    public let handled: Bool
    public let text: String
    public let selectedRange: NSRange
    public let mode: VimMode
    public let commandLine: String?
    public let pendingKeys: String
    public let action: VimHostAction

    public init(
        handled: Bool,
        text: String,
        selectedRange: NSRange,
        mode: VimMode,
        commandLine: String? = nil,
        pendingKeys: String = "",
        action: VimHostAction = .none
    ) {
        self.handled = handled
        self.text = text
        self.selectedRange = selectedRange
        self.mode = mode
        self.commandLine = commandLine
        self.pendingKeys = pendingKeys
        self.action = action
    }
}
