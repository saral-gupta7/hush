import Foundation

public struct TextStats: Equatable, Sendable {
    public let words: Int
    public let characters: Int
    public let lines: Int
    public let readingMinutes: Int

    public init(text: String) {
        self.characters = text.count
        var wordCount = 0
        var inWord = false
        var lineCount = text.isEmpty ? 0 : 1

        for scalar in text.unicodeScalars {
            if scalar == "\n" {
                lineCount += 1
            }
            if CharacterSet.whitespacesAndNewlines.contains(scalar) {
                inWord = false
            } else if !inWord {
                inWord = true
                wordCount += 1
            }
        }

        self.words = wordCount
        self.lines = lineCount
        self.readingMinutes = max(1, Int(ceil(Double(wordCount) / 220.0)))
    }
}

public struct Note: Identifiable, Hashable, Sendable {
    /// Relative path inside the vault, e.g. "journal/2026-12-21.md" or "Welcome.md"
    public let id: String
    public let url: URL
    public let relativePath: String
    public let folderPath: String
    public let fileName: String
    public var title: String
    public var excerpt: String
    public var content: String
    public var modifiedAt: Date
    public var createdAt: Date
    public var isPinned: Bool

    public var stats: TextStats {
        TextStats(text: content)
    }

    public init(
        url: URL,
        relativePath: String,
        content: String,
        modifiedAt: Date,
        createdAt: Date,
        isPinned: Bool = false
    ) {
        self.id = relativePath
        self.url = url
        self.relativePath = relativePath
        let nsPath = relativePath as NSString
        let dir = nsPath.deletingLastPathComponent
        self.folderPath = dir == "." ? "" : dir
        self.fileName = nsPath.lastPathComponent
        self.content = content
        self.modifiedAt = modifiedAt
        self.createdAt = createdAt
        self.isPinned = isPinned
        self.title = Self.extractTitle(from: content, fallbackFileName: nsPath.lastPathComponent)
        self.excerpt = Self.extractExcerpt(from: content, skippingTitle: self.title)
    }

    public mutating func updateContent(_ newContent: String, modifiedAt: Date = Date()) {
        self.content = newContent
        self.modifiedAt = modifiedAt
        self.title = Self.extractTitle(from: newContent, fallbackFileName: fileName)
        self.excerpt = Self.extractExcerpt(from: newContent, skippingTitle: self.title)
    }

    public static func extractTitle(from content: String, fallbackFileName: String) -> String {
        let lines = content.split(separator: "\n", omittingEmptySubsequences: false)
        var inFrontmatter = false

        for (index, rawLine) in lines.enumerated() {
            let trimmed = rawLine.trimmingCharacters(in: .whitespaces)
            if index == 0 && trimmed == "---" {
                inFrontmatter = true
                continue
            }
            if inFrontmatter {
                if trimmed == "---" {
                    inFrontmatter = false
                }
                continue
            }
            if trimmed.isEmpty { continue }

            if trimmed.hasPrefix("#") {
                let heading = trimmed.drop(while: { $0 == "#" }).trimmingCharacters(in: .whitespaces)
                if !heading.isEmpty {
                    return heading
                }
            }
            break
        }

        let baseName = (fallbackFileName as NSString).deletingPathExtension
        return baseName.isEmpty ? "Untitled" : baseName
    }

    public static func extractExcerpt(from content: String, skippingTitle: String) -> String {
        let lines = content.split(separator: "\n", omittingEmptySubsequences: false)
        var inFrontmatter = false
        var inCodeFence = false
        var collected: [String] = []

        for (index, rawLine) in lines.enumerated() {
            let trimmed = rawLine.trimmingCharacters(in: .whitespaces)
            if index == 0 && trimmed == "---" {
                inFrontmatter = true
                continue
            }
            if inFrontmatter {
                if trimmed == "---" { inFrontmatter = false }
                continue
            }
            if trimmed.hasPrefix("```") {
                inCodeFence.toggle()
                continue
            }
            if inCodeFence || trimmed.isEmpty { continue }

            let cleaned = stripMarkdownSyntax(trimmed)
            if cleaned.isEmpty || cleaned == skippingTitle { continue }
            collected.append(cleaned)
            if collected.joined(separator: " ").count >= 140 {
                break
            }
        }

        let joined = collected.joined(separator: " ")
        if joined.count > 140 {
            return String(joined.prefix(137)) + "…"
        }
        return joined
    }

    private static func stripMarkdownSyntax(_ line: String) -> String {
        var result = line
        // Strip heading prefixes, list bullets, checkboxes, blockquotes
        let prefixes = ["###### ", "##### ", "#### ", "### ", "## ", "# ", "- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ ", "> "]
        for prefix in prefixes {
            if result.hasPrefix(prefix) {
                result = String(result.dropFirst(prefix.count))
                break
            }
        }
        // Remove inline formatting markers lightly
        result = result.replacingOccurrences(of: "**", with: "")
        result = result.replacingOccurrences(of: "__", with: "")
        result = result.replacingOccurrences(of: "~~", with: "")
        result = result.replacingOccurrences(of: "`", with: "")
        return result.trimmingCharacters(in: .whitespaces)
    }
}
