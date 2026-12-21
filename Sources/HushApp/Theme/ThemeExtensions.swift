import AppKit
import SwiftUI
import HushCore

/// Uses SwiftUI's `State<T>` property wrapper directly so builds work seamlessly with CommandLineTools.
public typealias ViewState<T> = SwiftUI.State<T>

public extension HushCore.RGBColor {
    var swiftUIColor: Color {
        Color(.sRGB, red: r, green: g, blue: b, opacity: a)
    }

    var nsColor: NSColor {
        NSColor(srgbRed: r, green: g, blue: b, alpha: a)
    }
}

public extension HushTheme {
    var colorScheme: ColorScheme {
        appearance == .dark ? .dark : .light
    }

    var nsAppearance: NSAppearance? {
        NSAppearance(named: appearance == .dark ? .darkAqua : .aqua)
    }
}

public enum HushTypography {
    public static func editorFont(style: EditorFontStyle, size: CGFloat, weight: NSFont.Weight = .regular, italic: Bool = false) -> NSFont {
        let base: NSFont
        switch style {
        case .editorialSerif:
            let system = NSFont.systemFont(ofSize: size, weight: weight)
            if let serifDesc = system.fontDescriptor.withDesign(.serif),
               let serifFont = NSFont(descriptor: serifDesc, size: size) {
                base = serifFont
            } else {
                base = NSFont(name: "Georgia", size: size) ?? system
            }
        case .humanistSans:
            base = NSFont.systemFont(ofSize: size, weight: weight)
        case .monospace:
            base = monoFont(size: size, weight: weight)
        }

        if italic {
            let italicDesc = base.fontDescriptor.withSymbolicTraits(.italic)
            return NSFont(descriptor: italicDesc, size: size) ?? base
        }
        return base
    }

    public static func monoFont(size: CGFloat, weight: NSFont.Weight = .regular) -> NSFont {
        if let jetbrains = NSFont(name: weight == .semibold || weight == .bold ? "JetBrainsMono-Medium" : "JetBrainsMono-Regular", size: size) {
            return jetbrains
        }
        return NSFont.monospacedSystemFont(ofSize: size, weight: weight)
    }

    public static func headingFont(style: EditorFontStyle, baseSize: CGFloat, level: Int) -> NSFont {
        let multiplier: CGFloat
        let weight: NSFont.Weight
        switch level {
        case 1:
            multiplier = 1.72
            weight = .bold
        case 2:
            multiplier = 1.38
            weight = .semibold
        case 3:
            multiplier = 1.18
            weight = .semibold
        case 4:
            multiplier = 1.08
            weight = .medium
        default:
            multiplier = 1.02
            weight = .medium
        }
        return editorFont(style: style, size: round(baseSize * multiplier), weight: weight)
    }
}

public extension Animation {
    static let hushSnappy = Animation.spring(response: 0.24, dampingFraction: 0.84)
    static let hushGentle = Animation.spring(response: 0.34, dampingFraction: 0.88)
    static let hushMicro = Animation.spring(response: 0.18, dampingFraction: 0.76)
}
