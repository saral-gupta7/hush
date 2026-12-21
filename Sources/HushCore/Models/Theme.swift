import Foundation

public struct RGBColor: Hashable, Sendable, Codable {
    public let r: Double
    public let g: Double
    public let b: Double
    public let a: Double

    public init(r: Double, g: Double, b: Double, a: Double = 1.0) {
        self.r = r
        self.g = g
        self.b = b
        self.a = a
    }

    public init(hex: String, alpha: Double = 1.0) {
        let cleaned = hex.trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        var value: UInt64 = 0
        Scanner(string: cleaned).scanHexInt64(&value)
        let r = Double((value >> 16) & 0xFF) / 255.0
        let g = Double((value >> 8) & 0xFF) / 255.0
        let b = Double(value & 0xFF) / 255.0
        self.init(r: r, g: g, b: b, a: alpha)
    }

    public func withAlpha(_ alpha: Double) -> RGBColor {
        RGBColor(r: r, g: g, b: b, a: alpha)
    }
}

public enum ThemeAppearance: String, Codable, Sendable {
    case light
    case dark
}

public struct HushTheme: Identifiable, Hashable, Sendable {
    public let id: String
    public let name: String
    public let subtitle: String
    public let appearance: ThemeAppearance
    public let neovimNames: [String]

    // Surfaces
    public let canvas: RGBColor
    public let sidebar: RGBColor
    public let elevated: RGBColor
    public let surface: RGBColor
    public let border: RGBColor
    public let selection: RGBColor
    public let activeLine: RGBColor

    // Typography
    public let textPrimary: RGBColor
    public let textSecondary: RGBColor
    public let textMuted: RGBColor
    public let syntaxMuted: RGBColor

    // Semantic accents
    public let accent: RGBColor
    public let accentSoft: RGBColor
    public let heading: RGBColor
    public let link: RGBColor
    public let quoteBar: RGBColor
    public let checkboxDone: RGBColor

    // Code & syntax
    public let codeBackground: RGBColor
    public let codeBorder: RGBColor
    public let codeText: RGBColor
    public let codeKeyword: RGBColor
    public let codeString: RGBColor
    public let codeComment: RGBColor
    public let codeNumber: RGBColor
    public let codeType: RGBColor
    public let codeFunction: RGBColor

    // Vim mode indicators
    public let vimNormal: RGBColor
    public let vimInsert: RGBColor
    public let vimVisual: RGBColor
    public let vimCommand: RGBColor

    public var previewSwatches: [RGBColor] {
        [canvas, sidebar, textPrimary, accent, codeKeyword]
    }
}

public extension HushTheme {
    static let defaultLightID = "hush-paper"
    static let defaultDarkID = "hush-ink"

    static func theme(withID id: String) -> HushTheme {
        allThemes.first(where: { $0.id == id }) ?? hushPaper
    }

    static func matchingNeovimColorscheme(_ name: String) -> HushTheme? {
        let lower = name.lowercased()
        // 1. Exact match first (distinguishes rose-pine-dawn vs rose-pine, tokyonight-day vs tokyonight)
        if let exact = allThemes.first(where: { $0.neovimNames.contains(lower) }) {
            return exact
        }
        // 2. Longest alias match fallback
        return allThemes
            .compactMap { theme -> (HushTheme, Int)? in
                guard let best = theme.neovimNames.filter({ lower.contains($0) }).map(\.count).max() else {
                    return nil
                }
                return (theme, best)
            }
            .max(by: { $0.1 < $1.1 })?.0
    }

    static let allThemes: [HushTheme] = [
        hushPaper,
        hushInk,
        tokyoNight,
        tokyoStorm,
        tokyoDay,
        bamboo,
        vague,
        deepOcean,
        gruvboxDark,
        gruvboxLight,
        rosePine,
        rosePineDawn,
        catppuccinMocha,
        catppuccinLatte,
        everforestDark,
        kanagawa,
        nordFrost,
        sepiaLinen
    ]

    // 1. Default Light — Warm alabaster paper, effortless contrast, editorial terracotta accent
    static let hushPaper = HushTheme(
        id: "hush-paper",
        name: "Hush Paper",
        subtitle: "Warm alabaster default",
        appearance: .light,
        neovimNames: ["hush-paper"],
        canvas: RGBColor(hex: "#FAF8F4"),
        sidebar: RGBColor(hex: "#F2EEE7"),
        elevated: RGBColor(hex: "#FFFFFF"),
        surface: RGBColor(hex: "#EBE5DA"),
        border: RGBColor(hex: "#E5DED2"),
        selection: RGBColor(hex: "#E8D5C4", alpha: 0.55),
        activeLine: RGBColor(hex: "#F3EFE7", alpha: 0.72),
        textPrimary: RGBColor(hex: "#25211D"),
        textSecondary: RGBColor(hex: "#6E665C"),
        textMuted: RGBColor(hex: "#A1978B"),
        syntaxMuted: RGBColor(hex: "#BDB3A5"),
        accent: RGBColor(hex: "#B85C38"),
        accentSoft: RGBColor(hex: "#B85C38", alpha: 0.12),
        heading: RGBColor(hex: "#1B1815"),
        link: RGBColor(hex: "#9E4F31"),
        quoteBar: RGBColor(hex: "#CBBCA8"),
        checkboxDone: RGBColor(hex: "#5F7D61"),
        codeBackground: RGBColor(hex: "#F2EDE4"),
        codeBorder: RGBColor(hex: "#E4DCD0"),
        codeText: RGBColor(hex: "#332E28"),
        codeKeyword: RGBColor(hex: "#A34832"),
        codeString: RGBColor(hex: "#4A7250"),
        codeComment: RGBColor(hex: "#9B9184"),
        codeNumber: RGBColor(hex: "#A66A2B"),
        codeType: RGBColor(hex: "#3F647A"),
        codeFunction: RGBColor(hex: "#7A5078"),
        vimNormal: RGBColor(hex: "#5D574F"),
        vimInsert: RGBColor(hex: "#4A7A58"),
        vimVisual: RGBColor(hex: "#B85C38"),
        vimCommand: RGBColor(hex: "#7A5078")
    )

    // 2. Default Dark — Warm charcoal, soft ivory ink, low eye strain for late-night writing
    static let hushInk = HushTheme(
        id: "hush-ink",
        name: "Hush Ink",
        subtitle: "Warm charcoal default",
        appearance: .dark,
        neovimNames: ["hush-ink"],
        canvas: RGBColor(hex: "#191715"),
        sidebar: RGBColor(hex: "#141210"),
        elevated: RGBColor(hex: "#211E1B"),
        surface: RGBColor(hex: "#26221F"),
        border: RGBColor(hex: "#2D2925"),
        selection: RGBColor(hex: "#D98A63", alpha: 0.24),
        activeLine: RGBColor(hex: "#221F1C", alpha: 0.8),
        textPrimary: RGBColor(hex: "#E8E2D9"),
        textSecondary: RGBColor(hex: "#9E9589"),
        textMuted: RGBColor(hex: "#6B645B"),
        syntaxMuted: RGBColor(hex: "#57514A"),
        accent: RGBColor(hex: "#DC8B63"),
        accentSoft: RGBColor(hex: "#DC8B63", alpha: 0.16),
        heading: RGBColor(hex: "#F4EFE6"),
        link: RGBColor(hex: "#E39B74"),
        quoteBar: RGBColor(hex: "#4C453E"),
        checkboxDone: RGBColor(hex: "#82A984"),
        codeBackground: RGBColor(hex: "#201D1A"),
        codeBorder: RGBColor(hex: "#2E2A26"),
        codeText: RGBColor(hex: "#DFD8CE"),
        codeKeyword: RGBColor(hex: "#E08D6F"),
        codeString: RGBColor(hex: "#97B88F"),
        codeComment: RGBColor(hex: "#736B62"),
        codeNumber: RGBColor(hex: "#DFB06E"),
        codeType: RGBColor(hex: "#87B0C4"),
        codeFunction: RGBColor(hex: "#C59AC4"),
        vimNormal: RGBColor(hex: "#9E9589"),
        vimInsert: RGBColor(hex: "#82A984"),
        vimVisual: RGBColor(hex: "#DC8B63"),
        vimCommand: RGBColor(hex: "#C59AC4")
    )

    // 3. Tokyo Night
    static let tokyoNight = HushTheme(
        id: "tokyo-night",
        name: "Tokyo Night",
        subtitle: "Deep indigo night",
        appearance: .dark,
        neovimNames: ["tokyonight", "tokyonight-night"],
        canvas: RGBColor(hex: "#1A1B26"),
        sidebar: RGBColor(hex: "#16161E"),
        elevated: RGBColor(hex: "#222436"),
        surface: RGBColor(hex: "#292E42"),
        border: RGBColor(hex: "#292E42"),
        selection: RGBColor(hex: "#33467C", alpha: 0.55),
        activeLine: RGBColor(hex: "#24283B", alpha: 0.65),
        textPrimary: RGBColor(hex: "#C0CAF5"),
        textSecondary: RGBColor(hex: "#9AA5CE"),
        textMuted: RGBColor(hex: "#565F89"),
        syntaxMuted: RGBColor(hex: "#475077"),
        accent: RGBColor(hex: "#7AA2F7"),
        accentSoft: RGBColor(hex: "#7AA2F7", alpha: 0.16),
        heading: RGBColor(hex: "#DCE4FF"),
        link: RGBColor(hex: "#7DCFFF"),
        quoteBar: RGBColor(hex: "#3B4261"),
        checkboxDone: RGBColor(hex: "#9ECE6A"),
        codeBackground: RGBColor(hex: "#16161E"),
        codeBorder: RGBColor(hex: "#292E42"),
        codeText: RGBColor(hex: "#C0CAF5"),
        codeKeyword: RGBColor(hex: "#BB9AF7"),
        codeString: RGBColor(hex: "#9ECE6A"),
        codeComment: RGBColor(hex: "#565F89"),
        codeNumber: RGBColor(hex: "#FF9E64"),
        codeType: RGBColor(hex: "#2AC3DE"),
        codeFunction: RGBColor(hex: "#7AA2F7"),
        vimNormal: RGBColor(hex: "#7AA2F7"),
        vimInsert: RGBColor(hex: "#9ECE6A"),
        vimVisual: RGBColor(hex: "#BB9AF7"),
        vimCommand: RGBColor(hex: "#E0AF68")
    )

    // 4. Tokyo Storm
    static let tokyoStorm = HushTheme(
        id: "tokyo-storm",
        name: "Tokyo Storm",
        subtitle: "Slate twilight",
        appearance: .dark,
        neovimNames: ["tokyonight-storm", "tokyonight-moon"],
        canvas: RGBColor(hex: "#24283B"),
        sidebar: RGBColor(hex: "#1F2335"),
        elevated: RGBColor(hex: "#2B3047"),
        surface: RGBColor(hex: "#323854"),
        border: RGBColor(hex: "#333952"),
        selection: RGBColor(hex: "#3D59A1", alpha: 0.45),
        activeLine: RGBColor(hex: "#292E42", alpha: 0.75),
        textPrimary: RGBColor(hex: "#C0CAF5"),
        textSecondary: RGBColor(hex: "#9AA5CE"),
        textMuted: RGBColor(hex: "#565F89"),
        syntaxMuted: RGBColor(hex: "#4C557B"),
        accent: RGBColor(hex: "#7AA2F7"),
        accentSoft: RGBColor(hex: "#7AA2F7", alpha: 0.16),
        heading: RGBColor(hex: "#E0E7FF"),
        link: RGBColor(hex: "#7DCFFF"),
        quoteBar: RGBColor(hex: "#414868"),
        checkboxDone: RGBColor(hex: "#9ECE6A"),
        codeBackground: RGBColor(hex: "#1F2335"),
        codeBorder: RGBColor(hex: "#333952"),
        codeText: RGBColor(hex: "#C0CAF5"),
        codeKeyword: RGBColor(hex: "#BB9AF7"),
        codeString: RGBColor(hex: "#9ECE6A"),
        codeComment: RGBColor(hex: "#565F89"),
        codeNumber: RGBColor(hex: "#FF9E64"),
        codeType: RGBColor(hex: "#2AC3DE"),
        codeFunction: RGBColor(hex: "#7AA2F7"),
        vimNormal: RGBColor(hex: "#7AA2F7"),
        vimInsert: RGBColor(hex: "#9ECE6A"),
        vimVisual: RGBColor(hex: "#BB9AF7"),
        vimCommand: RGBColor(hex: "#E0AF68")
    )

    // 5. Tokyo Day
    static let tokyoDay = HushTheme(
        id: "tokyo-day",
        name: "Tokyo Day",
        subtitle: "Cool crisp daylight",
        appearance: .light,
        neovimNames: ["tokyonight-day"],
        canvas: RGBColor(hex: "#E1E2E7"),
        sidebar: RGBColor(hex: "#D5D6DB"),
        elevated: RGBColor(hex: "#ECEEF2"),
        surface: RGBColor(hex: "#C9CBD4"),
        border: RGBColor(hex: "#C4C8DA"),
        selection: RGBColor(hex: "#99A7DF", alpha: 0.4),
        activeLine: RGBColor(hex: "#D7D9E2", alpha: 0.75),
        textPrimary: RGBColor(hex: "#3760BF"),
        textSecondary: RGBColor(hex: "#6172B0"),
        textMuted: RGBColor(hex: "#848CB5"),
        syntaxMuted: RGBColor(hex: "#969DBB"),
        accent: RGBColor(hex: "#2E7DE9"),
        accentSoft: RGBColor(hex: "#2E7DE9", alpha: 0.13),
        heading: RGBColor(hex: "#253B6E"),
        link: RGBColor(hex: "#007197"),
        quoteBar: RGBColor(hex: "#A8AECB"),
        checkboxDone: RGBColor(hex: "#587539"),
        codeBackground: RGBColor(hex: "#D6D8E0"),
        codeBorder: RGBColor(hex: "#C4C8DA"),
        codeText: RGBColor(hex: "#343B58"),
        codeKeyword: RGBColor(hex: "#9854F1"),
        codeString: RGBColor(hex: "#587539"),
        codeComment: RGBColor(hex: "#848CB5"),
        codeNumber: RGBColor(hex: "#B15C00"),
        codeType: RGBColor(hex: "#007197"),
        codeFunction: RGBColor(hex: "#2E7DE9"),
        vimNormal: RGBColor(hex: "#2E7DE9"),
        vimInsert: RGBColor(hex: "#587539"),
        vimVisual: RGBColor(hex: "#9854F1"),
        vimCommand: RGBColor(hex: "#8C6C3E")
    )

    // 6. Bamboo
    static let bamboo = HushTheme(
        id: "bamboo",
        name: "Bamboo",
        subtitle: "Calm botanical olive",
        appearance: .dark,
        neovimNames: ["bamboo"],
        canvas: RGBColor(hex: "#252623"),
        sidebar: RGBColor(hex: "#1E1F1C"),
        elevated: RGBColor(hex: "#2D2F2A"),
        surface: RGBColor(hex: "#353831"),
        border: RGBColor(hex: "#383B35"),
        selection: RGBColor(hex: "#8FB573", alpha: 0.24),
        activeLine: RGBColor(hex: "#2D2F2B", alpha: 0.8),
        textPrimary: RGBColor(hex: "#F1E9D2"),
        textSecondary: RGBColor(hex: "#A8A695"),
        textMuted: RGBColor(hex: "#727569"),
        syntaxMuted: RGBColor(hex: "#5B5E54"),
        accent: RGBColor(hex: "#8FB573"),
        accentSoft: RGBColor(hex: "#8FB573", alpha: 0.16),
        heading: RGBColor(hex: "#F6F0DF"),
        link: RGBColor(hex: "#70C2BE"),
        quoteBar: RGBColor(hex: "#52584B"),
        checkboxDone: RGBColor(hex: "#8FB573"),
        codeBackground: RGBColor(hex: "#1E1F1C"),
        codeBorder: RGBColor(hex: "#343730"),
        codeText: RGBColor(hex: "#E7DFCA"),
        codeKeyword: RGBColor(hex: "#DB9F9C"),
        codeString: RGBColor(hex: "#8FB573"),
        codeComment: RGBColor(hex: "#727569"),
        codeNumber: RGBColor(hex: "#E2C792"),
        codeType: RGBColor(hex: "#70C2BE"),
        codeFunction: RGBColor(hex: "#57A5E5"),
        vimNormal: RGBColor(hex: "#8FB573"),
        vimInsert: RGBColor(hex: "#70C2BE"),
        vimVisual: RGBColor(hex: "#E2C792"),
        vimCommand: RGBColor(hex: "#DB9F9C")
    )

    // 7. Vague
    static let vague = HushTheme(
        id: "vague",
        name: "Vague",
        subtitle: "Muted misty slate",
        appearance: .dark,
        neovimNames: ["vague"],
        canvas: RGBColor(hex: "#141415"),
        sidebar: RGBColor(hex: "#101011"),
        elevated: RGBColor(hex: "#1C1C1E"),
        surface: RGBColor(hex: "#252530"),
        border: RGBColor(hex: "#26262C"),
        selection: RGBColor(hex: "#6E94B2", alpha: 0.28),
        activeLine: RGBColor(hex: "#1C1C22", alpha: 0.8),
        textPrimary: RGBColor(hex: "#CDCDCD"),
        textSecondary: RGBColor(hex: "#878787"),
        textMuted: RGBColor(hex: "#606079"),
        syntaxMuted: RGBColor(hex: "#4B4B5F"),
        accent: RGBColor(hex: "#6E94B2"),
        accentSoft: RGBColor(hex: "#6E94B2", alpha: 0.16),
        heading: RGBColor(hex: "#E4E4E4"),
        link: RGBColor(hex: "#7E98E8"),
        quoteBar: RGBColor(hex: "#444454"),
        checkboxDone: RGBColor(hex: "#7FA563"),
        codeBackground: RGBColor(hex: "#19191C"),
        codeBorder: RGBColor(hex: "#26262E"),
        codeText: RGBColor(hex: "#CDCDCD"),
        codeKeyword: RGBColor(hex: "#6E94B2"),
        codeString: RGBColor(hex: "#E8B589"),
        codeComment: RGBColor(hex: "#606079"),
        codeNumber: RGBColor(hex: "#E0A363"),
        codeType: RGBColor(hex: "#9BB4BC"),
        codeFunction: RGBColor(hex: "#C48282"),
        vimNormal: RGBColor(hex: "#6E94B2"),
        vimInsert: RGBColor(hex: "#7FA563"),
        vimVisual: RGBColor(hex: "#BB9DBD"),
        vimCommand: RGBColor(hex: "#E8B589")
    )

    // 8. Material Deep Ocean
    static let deepOcean = HushTheme(
        id: "deep-ocean",
        name: "Deep Ocean",
        subtitle: "Abyssal midnight blue",
        appearance: .dark,
        neovimNames: ["material", "deep-ocean"],
        canvas: RGBColor(hex: "#0F111A"),
        sidebar: RGBColor(hex: "#090B10"),
        elevated: RGBColor(hex: "#181B28"),
        surface: RGBColor(hex: "#1F2233"),
        border: RGBColor(hex: "#222638"),
        selection: RGBColor(hex: "#84FFFF", alpha: 0.18),
        activeLine: RGBColor(hex: "#181B28", alpha: 0.75),
        textPrimary: RGBColor(hex: "#A6ACCD"),
        textSecondary: RGBColor(hex: "#717CB4"),
        textMuted: RGBColor(hex: "#4B526D"),
        syntaxMuted: RGBColor(hex: "#3E445C"),
        accent: RGBColor(hex: "#82AAFF"),
        accentSoft: RGBColor(hex: "#82AAFF", alpha: 0.16),
        heading: RGBColor(hex: "#EEFFFF"),
        link: RGBColor(hex: "#89DDFF"),
        quoteBar: RGBColor(hex: "#373E59"),
        checkboxDone: RGBColor(hex: "#C3E88D"),
        codeBackground: RGBColor(hex: "#0B0D14"),
        codeBorder: RGBColor(hex: "#1F2335"),
        codeText: RGBColor(hex: "#A6ACCD"),
        codeKeyword: RGBColor(hex: "#C792EA"),
        codeString: RGBColor(hex: "#C3E88D"),
        codeComment: RGBColor(hex: "#4B526D"),
        codeNumber: RGBColor(hex: "#F78C6C"),
        codeType: RGBColor(hex: "#FFCB6B"),
        codeFunction: RGBColor(hex: "#82AAFF"),
        vimNormal: RGBColor(hex: "#82AAFF"),
        vimInsert: RGBColor(hex: "#C3E88D"),
        vimVisual: RGBColor(hex: "#C792EA"),
        vimCommand: RGBColor(hex: "#FFCB6B")
    )

    // 9. Gruvbox Warm Dark
    static let gruvboxDark = HushTheme(
        id: "gruvbox-dark",
        name: "Gruvbox Warm",
        subtitle: "Retro amber warmth",
        appearance: .dark,
        neovimNames: ["gruvbox"],
        canvas: RGBColor(hex: "#282828"),
        sidebar: RGBColor(hex: "#1D2021"),
        elevated: RGBColor(hex: "#32302F"),
        surface: RGBColor(hex: "#3C3836"),
        border: RGBColor(hex: "#3C3836"),
        selection: RGBColor(hex: "#D79921", alpha: 0.26),
        activeLine: RGBColor(hex: "#32302F", alpha: 0.78),
        textPrimary: RGBColor(hex: "#EBDBB2"),
        textSecondary: RGBColor(hex: "#BDAE93"),
        textMuted: RGBColor(hex: "#928374"),
        syntaxMuted: RGBColor(hex: "#665C54"),
        accent: RGBColor(hex: "#FE8019"),
        accentSoft: RGBColor(hex: "#FE8019", alpha: 0.16),
        heading: RGBColor(hex: "#FBF1C7"),
        link: RGBColor(hex: "#83A598"),
        quoteBar: RGBColor(hex: "#665C54"),
        checkboxDone: RGBColor(hex: "#B8BB26"),
        codeBackground: RGBColor(hex: "#1D2021"),
        codeBorder: RGBColor(hex: "#3C3836"),
        codeText: RGBColor(hex: "#EBDBB2"),
        codeKeyword: RGBColor(hex: "#FB4934"),
        codeString: RGBColor(hex: "#B8BB26"),
        codeComment: RGBColor(hex: "#928374"),
        codeNumber: RGBColor(hex: "#D3869B"),
        codeType: RGBColor(hex: "#FABD2F"),
        codeFunction: RGBColor(hex: "#8EC07C"),
        vimNormal: RGBColor(hex: "#A89984"),
        vimInsert: RGBColor(hex: "#B8BB26"),
        vimVisual: RGBColor(hex: "#FE8019"),
        vimCommand: RGBColor(hex: "#FABD2F")
    )

    // 10. Gruvbox Light
    static let gruvboxLight = HushTheme(
        id: "gruvbox-light",
        name: "Gruvbox Paper",
        subtitle: "Sunlit parchment",
        appearance: .light,
        neovimNames: ["gruvbox-light"],
        canvas: RGBColor(hex: "#FBF1C7"),
        sidebar: RGBColor(hex: "#F2E5BC"),
        elevated: RGBColor(hex: "#FFF9E2"),
        surface: RGBColor(hex: "#EBDBB2"),
        border: RGBColor(hex: "#DFCFA5"),
        selection: RGBColor(hex: "#D79921", alpha: 0.28),
        activeLine: RGBColor(hex: "#F2E5BC", alpha: 0.72),
        textPrimary: RGBColor(hex: "#3C3836"),
        textSecondary: RGBColor(hex: "#665C54"),
        textMuted: RGBColor(hex: "#928374"),
        syntaxMuted: RGBColor(hex: "#B5A894"),
        accent: RGBColor(hex: "#AF3A03"),
        accentSoft: RGBColor(hex: "#AF3A03", alpha: 0.13),
        heading: RGBColor(hex: "#282828"),
        link: RGBColor(hex: "#076678"),
        quoteBar: RGBColor(hex: "#BDAE93"),
        checkboxDone: RGBColor(hex: "#79740E"),
        codeBackground: RGBColor(hex: "#F2E5BC"),
        codeBorder: RGBColor(hex: "#DFCFA5"),
        codeText: RGBColor(hex: "#3C3836"),
        codeKeyword: RGBColor(hex: "#9D0006"),
        codeString: RGBColor(hex: "#79740E"),
        codeComment: RGBColor(hex: "#928374"),
        codeNumber: RGBColor(hex: "#8F3F71"),
        codeType: RGBColor(hex: "#B57614"),
        codeFunction: RGBColor(hex: "#427B58"),
        vimNormal: RGBColor(hex: "#665C54"),
        vimInsert: RGBColor(hex: "#79740E"),
        vimVisual: RGBColor(hex: "#AF3A03"),
        vimCommand: RGBColor(hex: "#8F3F71")
    )

    // 11. Rosé Pine
    static let rosePine = HushTheme(
        id: "rose-pine",
        name: "Rosé Pine",
        subtitle: "Velvet plum & rose",
        appearance: .dark,
        neovimNames: ["rose-pine", "rose-pine-main", "rose-pine-moon"],
        canvas: RGBColor(hex: "#191724"),
        sidebar: RGBColor(hex: "#14121D"),
        elevated: RGBColor(hex: "#1F1D2E"),
        surface: RGBColor(hex: "#26233A"),
        border: RGBColor(hex: "#2C2840"),
        selection: RGBColor(hex: "#EBBCBA", alpha: 0.22),
        activeLine: RGBColor(hex: "#1F1D2E", alpha: 0.8),
        textPrimary: RGBColor(hex: "#E0DEF4"),
        textSecondary: RGBColor(hex: "#908CAA"),
        textMuted: RGBColor(hex: "#6E6A86"),
        syntaxMuted: RGBColor(hex: "#58546E"),
        accent: RGBColor(hex: "#EBBCBA"),
        accentSoft: RGBColor(hex: "#EBBCBA", alpha: 0.16),
        heading: RGBColor(hex: "#F2F0FF"),
        link: RGBColor(hex: "#9CCFD8"),
        quoteBar: RGBColor(hex: "#403D52"),
        checkboxDone: RGBColor(hex: "#9CCFD8"),
        codeBackground: RGBColor(hex: "#1F1D2E"),
        codeBorder: RGBColor(hex: "#2C2840"),
        codeText: RGBColor(hex: "#E0DEF4"),
        codeKeyword: RGBColor(hex: "#31748F"),
        codeString: RGBColor(hex: "#F6C177"),
        codeComment: RGBColor(hex: "#6E6A86"),
        codeNumber: RGBColor(hex: "#EB6F92"),
        codeType: RGBColor(hex: "#9CCFD8"),
        codeFunction: RGBColor(hex: "#C4A7E7"),
        vimNormal: RGBColor(hex: "#EBBCBA"),
        vimInsert: RGBColor(hex: "#9CCFD8"),
        vimVisual: RGBColor(hex: "#C4A7E7"),
        vimCommand: RGBColor(hex: "#F6C177")
    )

    // 12. Rosé Pine Dawn
    static let rosePineDawn = HushTheme(
        id: "rose-pine-dawn",
        name: "Rosé Pine Dawn",
        subtitle: "Blush linen morning",
        appearance: .light,
        neovimNames: ["rose-pine-dawn"],
        canvas: RGBColor(hex: "#FAF4ED"),
        sidebar: RGBColor(hex: "#F2E9E1"),
        elevated: RGBColor(hex: "#FFFAF3"),
        surface: RGBColor(hex: "#EAE0D7"),
        border: RGBColor(hex: "#E4D8CE"),
        selection: RGBColor(hex: "#D7827E", alpha: 0.24),
        activeLine: RGBColor(hex: "#F2E9E1", alpha: 0.72),
        textPrimary: RGBColor(hex: "#575279"),
        textSecondary: RGBColor(hex: "#797593"),
        textMuted: RGBColor(hex: "#9893A5"),
        syntaxMuted: RGBColor(hex: "#BBB5C4"),
        accent: RGBColor(hex: "#D7827E"),
        accentSoft: RGBColor(hex: "#D7827E", alpha: 0.14),
        heading: RGBColor(hex: "#3E3A59"),
        link: RGBColor(hex: "#286983"),
        quoteBar: RGBColor(hex: "#CECACD"),
        checkboxDone: RGBColor(hex: "#56949F"),
        codeBackground: RGBColor(hex: "#F2E9E1"),
        codeBorder: RGBColor(hex: "#E4D8CE"),
        codeText: RGBColor(hex: "#575279"),
        codeKeyword: RGBColor(hex: "#286983"),
        codeString: RGBColor(hex: "#EA9D34"),
        codeComment: RGBColor(hex: "#9893A5"),
        codeNumber: RGBColor(hex: "#B4637A"),
        codeType: RGBColor(hex: "#56949F"),
        codeFunction: RGBColor(hex: "#907AA9"),
        vimNormal: RGBColor(hex: "#D7827E"),
        vimInsert: RGBColor(hex: "#56949F"),
        vimVisual: RGBColor(hex: "#907AA9"),
        vimCommand: RGBColor(hex: "#EA9D34")
    )

    // 13. Catppuccin Mocha
    static let catppuccinMocha = HushTheme(
        id: "catppuccin-mocha",
        name: "Catppuccin Mocha",
        subtitle: "Soothing pastel dark",
        appearance: .dark,
        neovimNames: ["catppuccin", "catppuccin-mocha", "catppuccin-macchiato"],
        canvas: RGBColor(hex: "#1E1E2E"),
        sidebar: RGBColor(hex: "#181825"),
        elevated: RGBColor(hex: "#262639"),
        surface: RGBColor(hex: "#313244"),
        border: RGBColor(hex: "#313244"),
        selection: RGBColor(hex: "#CBA6F7", alpha: 0.24),
        activeLine: RGBColor(hex: "#252538", alpha: 0.78),
        textPrimary: RGBColor(hex: "#CDD6F4"),
        textSecondary: RGBColor(hex: "#A6ADC8"),
        textMuted: RGBColor(hex: "#6C7086"),
        syntaxMuted: RGBColor(hex: "#585B70"),
        accent: RGBColor(hex: "#CBA6F7"),
        accentSoft: RGBColor(hex: "#CBA6F7", alpha: 0.16),
        heading: RGBColor(hex: "#E6ECFF"),
        link: RGBColor(hex: "#89B4FA"),
        quoteBar: RGBColor(hex: "#45475A"),
        checkboxDone: RGBColor(hex: "#A6E3A1"),
        codeBackground: RGBColor(hex: "#181825"),
        codeBorder: RGBColor(hex: "#313244"),
        codeText: RGBColor(hex: "#CDD6F4"),
        codeKeyword: RGBColor(hex: "#CBA6F7"),
        codeString: RGBColor(hex: "#A6E3A1"),
        codeComment: RGBColor(hex: "#6C7086"),
        codeNumber: RGBColor(hex: "#FAB387"),
        codeType: RGBColor(hex: "#F9E2AF"),
        codeFunction: RGBColor(hex: "#89B4FA"),
        vimNormal: RGBColor(hex: "#89B4FA"),
        vimInsert: RGBColor(hex: "#A6E3A1"),
        vimVisual: RGBColor(hex: "#CBA6F7"),
        vimCommand: RGBColor(hex: "#FAB387")
    )

    // 14. Catppuccin Latte
    static let catppuccinLatte = HushTheme(
        id: "catppuccin-latte",
        name: "Catppuccin Latte",
        subtitle: "Soft cream pastel",
        appearance: .light,
        neovimNames: ["catppuccin-latte"],
        canvas: RGBColor(hex: "#EFF1F5"),
        sidebar: RGBColor(hex: "#E6E9EF"),
        elevated: RGBColor(hex: "#F9FAFC"),
        surface: RGBColor(hex: "#DCE0E8"),
        border: RGBColor(hex: "#D4D8E2"),
        selection: RGBColor(hex: "#8839EF", alpha: 0.18),
        activeLine: RGBColor(hex: "#E6E9EF", alpha: 0.72),
        textPrimary: RGBColor(hex: "#4C4F69"),
        textSecondary: RGBColor(hex: "#6C6F85"),
        textMuted: RGBColor(hex: "#8C8FA1"),
        syntaxMuted: RGBColor(hex: "#ACB0BE"),
        accent: RGBColor(hex: "#8839EF"),
        accentSoft: RGBColor(hex: "#8839EF", alpha: 0.12),
        heading: RGBColor(hex: "#303347"),
        link: RGBColor(hex: "#1E66F5"),
        quoteBar: RGBColor(hex: "#BCC0CC"),
        checkboxDone: RGBColor(hex: "#40A02B"),
        codeBackground: RGBColor(hex: "#E6E9EF"),
        codeBorder: RGBColor(hex: "#D4D8E2"),
        codeText: RGBColor(hex: "#4C4F69"),
        codeKeyword: RGBColor(hex: "#8839EF"),
        codeString: RGBColor(hex: "#40A02B"),
        codeComment: RGBColor(hex: "#8C8FA1"),
        codeNumber: RGBColor(hex: "#FE640B"),
        codeType: RGBColor(hex: "#DF8E1D"),
        codeFunction: RGBColor(hex: "#1E66F5"),
        vimNormal: RGBColor(hex: "#1E66F5"),
        vimInsert: RGBColor(hex: "#40A02B"),
        vimVisual: RGBColor(hex: "#8839EF"),
        vimCommand: RGBColor(hex: "#FE640B")
    )

    // 15. Everforest
    static let everforestDark = HushTheme(
        id: "everforest",
        name: "Everforest",
        subtitle: "Mossy woodland dark",
        appearance: .dark,
        neovimNames: ["everforest"],
        canvas: RGBColor(hex: "#2D353B"),
        sidebar: RGBColor(hex: "#272E33"),
        elevated: RGBColor(hex: "#343F44"),
        surface: RGBColor(hex: "#3D484D"),
        border: RGBColor(hex: "#3D484D"),
        selection: RGBColor(hex: "#A7C080", alpha: 0.24),
        activeLine: RGBColor(hex: "#343F44", alpha: 0.78),
        textPrimary: RGBColor(hex: "#D3C6AA"),
        textSecondary: RGBColor(hex: "#9DA9A0"),
        textMuted: RGBColor(hex: "#7A8478"),
        syntaxMuted: RGBColor(hex: "#616B62"),
        accent: RGBColor(hex: "#A7C080"),
        accentSoft: RGBColor(hex: "#A7C080", alpha: 0.16),
        heading: RGBColor(hex: "#EAE0C8"),
        link: RGBColor(hex: "#7FBBB3"),
        quoteBar: RGBColor(hex: "#56635F"),
        checkboxDone: RGBColor(hex: "#A7C080"),
        codeBackground: RGBColor(hex: "#272E33"),
        codeBorder: RGBColor(hex: "#3D484D"),
        codeText: RGBColor(hex: "#D3C6AA"),
        codeKeyword: RGBColor(hex: "#E67E80"),
        codeString: RGBColor(hex: "#A7C080"),
        codeComment: RGBColor(hex: "#7A8478"),
        codeNumber: RGBColor(hex: "#D699B6"),
        codeType: RGBColor(hex: "#DBBC7F"),
        codeFunction: RGBColor(hex: "#83C092"),
        vimNormal: RGBColor(hex: "#A7C080"),
        vimInsert: RGBColor(hex: "#7FBBB3"),
        vimVisual: RGBColor(hex: "#E69875"),
        vimCommand: RGBColor(hex: "#DBBC7F")
    )

    // 16. Kanagawa
    static let kanagawa = HushTheme(
        id: "kanagawa",
        name: "Kanagawa",
        subtitle: "Sumi ink & autumn wave",
        appearance: .dark,
        neovimNames: ["kanagawa"],
        canvas: RGBColor(hex: "#1F1F28"),
        sidebar: RGBColor(hex: "#16161D"),
        elevated: RGBColor(hex: "#2A2A37"),
        surface: RGBColor(hex: "#363646"),
        border: RGBColor(hex: "#2D2D3B"),
        selection: RGBColor(hex: "#2D4F67", alpha: 0.65),
        activeLine: RGBColor(hex: "#272733", alpha: 0.78),
        textPrimary: RGBColor(hex: "#DCD7BA"),
        textSecondary: RGBColor(hex: "#A6A28C"),
        textMuted: RGBColor(hex: "#727169"),
        syntaxMuted: RGBColor(hex: "#54546D"),
        accent: RGBColor(hex: "#7E9CD8"),
        accentSoft: RGBColor(hex: "#7E9CD8", alpha: 0.16),
        heading: RGBColor(hex: "#ECE7CC"),
        link: RGBColor(hex: "#7FB4CA"),
        quoteBar: RGBColor(hex: "#46465C"),
        checkboxDone: RGBColor(hex: "#98BB6C"),
        codeBackground: RGBColor(hex: "#16161D"),
        codeBorder: RGBColor(hex: "#2D2D3B"),
        codeText: RGBColor(hex: "#DCD7BA"),
        codeKeyword: RGBColor(hex: "#957FB8"),
        codeString: RGBColor(hex: "#98BB6C"),
        codeComment: RGBColor(hex: "#727169"),
        codeNumber: RGBColor(hex: "#D27E99"),
        codeType: RGBColor(hex: "#7AA89F"),
        codeFunction: RGBColor(hex: "#7E9CD8"),
        vimNormal: RGBColor(hex: "#7E9CD8"),
        vimInsert: RGBColor(hex: "#98BB6C"),
        vimVisual: RGBColor(hex: "#957FB8"),
        vimCommand: RGBColor(hex: "#E6C384")
    )

    // 17. Nord Frost
    static let nordFrost = HushTheme(
        id: "nord-frost",
        name: "Nord Frost",
        subtitle: "Arctic calm slate",
        appearance: .dark,
        neovimNames: ["nord"],
        canvas: RGBColor(hex: "#2E3440"),
        sidebar: RGBColor(hex: "#272C36"),
        elevated: RGBColor(hex: "#3B4252"),
        surface: RGBColor(hex: "#434C5E"),
        border: RGBColor(hex: "#3D4555"),
        selection: RGBColor(hex: "#88C0D0", alpha: 0.24),
        activeLine: RGBColor(hex: "#353B49", alpha: 0.78),
        textPrimary: RGBColor(hex: "#ECEFF4"),
        textSecondary: RGBColor(hex: "#D8DEE9"),
        textMuted: RGBColor(hex: "#7B88A1"),
        syntaxMuted: RGBColor(hex: "#616E88"),
        accent: RGBColor(hex: "#88C0D0"),
        accentSoft: RGBColor(hex: "#88C0D0", alpha: 0.16),
        heading: RGBColor(hex: "#F5F7FA"),
        link: RGBColor(hex: "#81A1C1"),
        quoteBar: RGBColor(hex: "#4C566A"),
        checkboxDone: RGBColor(hex: "#A3BE8C"),
        codeBackground: RGBColor(hex: "#272C36"),
        codeBorder: RGBColor(hex: "#3D4555"),
        codeText: RGBColor(hex: "#E5E9F0"),
        codeKeyword: RGBColor(hex: "#81A1C1"),
        codeString: RGBColor(hex: "#A3BE8C"),
        codeComment: RGBColor(hex: "#616E88"),
        codeNumber: RGBColor(hex: "#B48EAD"),
        codeType: RGBColor(hex: "#8FBCBB"),
        codeFunction: RGBColor(hex: "#88C0D0"),
        vimNormal: RGBColor(hex: "#88C0D0"),
        vimInsert: RGBColor(hex: "#A3BE8C"),
        vimVisual: RGBColor(hex: "#B48EAD"),
        vimCommand: RGBColor(hex: "#EBCB8B")
    )

    // 18. Sepia Linen
    static let sepiaLinen = HushTheme(
        id: "sepia-linen",
        name: "Sepia Linen",
        subtitle: "Bookshop journal paper",
        appearance: .light,
        neovimNames: ["sepia"],
        canvas: RGBColor(hex: "#F4ECD8"),
        sidebar: RGBColor(hex: "#EAE0C8"),
        elevated: RGBColor(hex: "#FAF4E6"),
        surface: RGBColor(hex: "#E2D6BA"),
        border: RGBColor(hex: "#DACCA8"),
        selection: RGBColor(hex: "#B57E45", alpha: 0.26),
        activeLine: RGBColor(hex: "#EDE3CC", alpha: 0.78),
        textPrimary: RGBColor(hex: "#3B2F22"),
        textSecondary: RGBColor(hex: "#705E4A"),
        textMuted: RGBColor(hex: "#9B8972"),
        syntaxMuted: RGBColor(hex: "#B8A88E"),
        accent: RGBColor(hex: "#8C4A27"),
        accentSoft: RGBColor(hex: "#8C4A27", alpha: 0.13),
        heading: RGBColor(hex: "#2A2016"),
        link: RGBColor(hex: "#7A5230"),
        quoteBar: RGBColor(hex: "#C5B396"),
        checkboxDone: RGBColor(hex: "#58724B"),
        codeBackground: RGBColor(hex: "#EBE1C9"),
        codeBorder: RGBColor(hex: "#DACBA8"),
        codeText: RGBColor(hex: "#3B2F22"),
        codeKeyword: RGBColor(hex: "#8C4A27"),
        codeString: RGBColor(hex: "#4D6D44"),
        codeComment: RGBColor(hex: "#9B8972"),
        codeNumber: RGBColor(hex: "#946223"),
        codeType: RGBColor(hex: "#46636B"),
        codeFunction: RGBColor(hex: "#734B67"),
        vimNormal: RGBColor(hex: "#705E4A"),
        vimInsert: RGBColor(hex: "#4D6D44"),
        vimVisual: RGBColor(hex: "#8C4A27"),
        vimCommand: RGBColor(hex: "#734B67")
    )
}
