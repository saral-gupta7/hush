import Foundation
import HushCore

public struct VimConfig: Equatable, Sendable {
    public var leaderKey: String
    public var insertEscapeSequences: [String]
    public var normalRemaps: [String: String]
    public var visualRemaps: [String: String]
    public var ignoreCase: Bool
    public var smartCase: Bool
    public var timeoutMilliseconds: Int

    public static let `default` = VimConfig(
        leaderKey: " ",
        insertEscapeSequences: ["jk"],
        normalRemaps: [
            "<leader>mr": "<HushToggleReadingMode>",
            "<leader>ff": "<HushQuickSwitcher>",
            "<leader><leader>": "<HushQuickSwitcher>",
            "<leader>fn": "<HushNewNote>",
            "<leader>ft": "<HushThemePicker>",
            "<leader>e": "<HushToggleSidebar>",
            "<leader>w": "<HushSave>"
        ],
        visualRemaps: [:],
        ignoreCase: true,
        smartCase: true,
        timeoutMilliseconds: 350
    )

    public init(
        leaderKey: String = " ",
        insertEscapeSequences: [String] = ["jk"],
        normalRemaps: [String: String] = [:],
        visualRemaps: [String: String] = [:],
        ignoreCase: Bool = true,
        smartCase: Bool = true,
        timeoutMilliseconds: Int = 350
    ) {
        self.leaderKey = leaderKey
        self.insertEscapeSequences = insertEscapeSequences
        self.normalRemaps = normalRemaps
        self.visualRemaps = visualRemaps
        self.ignoreCase = ignoreCase
        self.smartCase = smartCase
        self.timeoutMilliseconds = timeoutMilliseconds
    }

    public static func from(neovim snapshot: NeovimConfigSnapshot) -> VimConfig {
        var config = VimConfig.default
        guard snapshot.detected else { return config }

        config.leaderKey = snapshot.leaderKey
        config.ignoreCase = snapshot.ignoreCase
        config.smartCase = snapshot.smartCase

        var escapeSeqs: [String] = []
        for map in snapshot.keymaps {
            let expandedLHS = map.lhs
                .replacingOccurrences(of: "<leader>", with: config.leaderKey, options: .caseInsensitive)
                .replacingOccurrences(of: "<space>", with: " ", options: .caseInsensitive)

            if map.mode == "i" {
                let lowerRHS = map.rhs.lowercased()
                if lowerRHS == "<esc>" || lowerRHS == "<c-[>" {
                    escapeSeqs.append(expandedLHS)
                }
            } else if map.mode == "n" {
                config.normalRemaps[expandedLHS] = map.rhs
            } else if map.mode == "v" || map.mode == "x" {
                config.visualRemaps[expandedLHS] = map.rhs
            }
        }

        // Expand default <leader> bindings with resolved leaderKey without overriding user's custom maps
        let defaults: [String: String] = [
            "\(config.leaderKey)mr": "<HushToggleReadingMode>",
            "\(config.leaderKey)ff": "<HushQuickSwitcher>",
            "\(config.leaderKey)\(config.leaderKey)": "<HushQuickSwitcher>",
            "\(config.leaderKey)fn": "<HushNewNote>",
            "\(config.leaderKey)ft": "<HushThemePicker>",
            "\(config.leaderKey)e": "<HushToggleSidebar>",
            "\(config.leaderKey)w": "<HushSave>"
        ]
        var mergedNormal: [String: String] = defaults
        for (lhs, rhs) in config.normalRemaps {
            let normalized = lhs
                .replacingOccurrences(of: "<leader>", with: config.leaderKey, options: .caseInsensitive)
                .replacingOccurrences(of: "<space>", with: " ", options: .caseInsensitive)
            mergedNormal[normalized] = rhs
        }
        config.normalRemaps = mergedNormal

        if !escapeSeqs.isEmpty {
            config.insertEscapeSequences = escapeSeqs
        }
        return config
    }
}
