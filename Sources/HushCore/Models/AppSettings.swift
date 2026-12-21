import Foundation

public enum EditorFontStyle: String, CaseIterable, Codable, Sendable, Identifiable {
    case editorialSerif
    case humanistSans
    case monospace

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .editorialSerif: "Editorial Serif"
        case .humanistSans: "Humanist Sans"
        case .monospace: "Monospace"
        }
    }

    public var previewSample: String {
        switch self {
        case .editorialSerif: "Ag — New York"
        case .humanistSans: "Ag — SF Pro"
        case .monospace: "Ag — SF Mono"
        }
    }
}

public struct AppSettings: Codable, Equatable, Sendable {
    public var vaultPath: String
    public var themeID: String
    public var followSystemAppearance: Bool
    public var lightThemeID: String
    public var darkThemeID: String
    public var fontStyle: EditorFontStyle
    public var fontSize: Double
    public var lineHeightMultiple: Double
    public var maxContentWidth: Double
    public var vimEnabled: Bool
    public var syncNeovimConfig: Bool
    public var neovimConfigPath: String
    public var showWordCount: Bool
    public var pinnedNoteIDs: [String]
    public var sidebarVisible: Bool

    public static let defaultVaultPath: String = {
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Documents")
        return docs.appendingPathComponent("Hush", isDirectory: true).path
    }()

    public static let defaultNeovimConfigPath: String = {
        URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent(".config/nvim", isDirectory: true)
            .path
    }()

    public static let `default` = AppSettings(
        vaultPath: defaultVaultPath,
        themeID: HushTheme.defaultLightID,
        followSystemAppearance: true,
        lightThemeID: HushTheme.defaultLightID,
        darkThemeID: HushTheme.defaultDarkID,
        fontStyle: .editorialSerif,
        fontSize: 16.5,
        lineHeightMultiple: 1.62,
        maxContentWidth: 700,
        vimEnabled: true,
        syncNeovimConfig: true,
        neovimConfigPath: defaultNeovimConfigPath,
        showWordCount: true,
        pinnedNoteIDs: [],
        sidebarVisible: true
    )

    private static let storageKey = "xyz.srlgpta.hush.settings.v1"

    public static func load() -> AppSettings {
        guard let data = UserDefaults.standard.data(forKey: storageKey),
              let decoded = try? JSONDecoder().decode(AppSettings.self, from: data) else {
            return .default
        }
        return decoded
    }

    public func save() {
        if let data = try? JSONEncoder().encode(self) {
            UserDefaults.standard.set(data, forKey: Self.storageKey)
        }
    }
}
