import Foundation

public enum MarkdownBlockKind: Equatable, Sendable {
    case heading(level: Int, markerRange: NSRange, contentRange: NSRange)
    case checklist(markerRange: NSRange, boxRange: NSRange, isChecked: Bool, contentRange: NSRange)
    case bulletList(markerRange: NSRange, contentRange: NSRange)
    case orderedList(markerRange: NSRange, contentRange: NSRange)
    case blockquote(markerRange: NSRange, contentRange: NSRange)
    case horizontalRule
    case codeFenceOpen(language: String)
    case codeFenceClose
    case codeBody(language: String)
    case paragraph
}

public struct MarkdownLine: Equatable, Sendable {
    public let lineIndex: Int
    public let range: NSRange          // UTF-16 range excluding trailing newline
    public let fullRange: NSRange      // UTF-16 range including trailing newline if present
    public let kind: MarkdownBlockKind
}

public enum MarkdownInlineKind: Equatable, Sendable {
    case bold(openRange: NSRange, contentRange: NSRange, closeRange: NSRange)
    case italic(openRange: NSRange, contentRange: NSRange, closeRange: NSRange)
    case boldItalic(openRange: NSRange, contentRange: NSRange, closeRange: NSRange)
    case strikethrough(openRange: NSRange, contentRange: NSRange, closeRange: NSRange)
    case inlineCode(openRange: NSRange, contentRange: NSRange, closeRange: NSRange)
    case link(fullRange: NSRange, openBracket: NSRange, labelRange: NSRange, middleRange: NSRange, urlRange: NSRange, closeParen: NSRange, url: String)
    case image(fullRange: NSRange, alt: String, path: String)
    case tag(range: NSRange)
}

public struct MarkdownCodeBlock: Equatable, Sendable {
    public let language: String
    public let fullRange: NSRange
    public let bodyRange: NSRange
    public let startLine: Int
    public let endLine: Int
}

public struct MarkdownDocument: Equatable, Sendable {
    public let lines: [MarkdownLine]
    public let inlines: [MarkdownInlineKind]
    public let codeBlocks: [MarkdownCodeBlock]

    public init(lines: [MarkdownLine], inlines: [MarkdownInlineKind], codeBlocks: [MarkdownCodeBlock]) {
        self.lines = lines
        self.inlines = inlines
        self.codeBlocks = codeBlocks
    }

    public func lineIndex(at utf16Location: Int) -> Int {
        guard !lines.isEmpty else { return 0 }
        var low = 0
        var high = lines.count - 1
        while low <= high {
            let mid = (low + high) / 2
            let line = lines[mid]
            let end = line.fullRange.location + line.fullRange.length
            if utf16Location < line.fullRange.location {
                high = mid - 1
            } else if utf16Location >= end && mid < lines.count - 1 {
                low = mid + 1
            } else {
                return mid
            }
        }
        return max(0, min(lines.count - 1, low))
    }
}

public struct MarkdownParser: Sendable {
    private static let inlineCodeRegex = try! NSRegularExpression(pattern: #"`([^`\n]+)`"#)
    private static let imageRegex = try! NSRegularExpression(pattern: #"!\[([^\]]*)\]\(([^)\n]+)\)"#)
    private static let linkRegex = try! NSRegularExpression(pattern: #"(?<!!)\[([^\]]+)\]\(([^)\n]+)\)"#)
    private static let boldItalicRegex = try! NSRegularExpression(pattern: #"\*\*\*([^\*\n]+)\*\*\*"#)
    private static let boldRegex = try! NSRegularExpression(pattern: #"(\*\*|__)([^\s\*_][^\n]*?[^\s\*_]|[^\s\*_])\1"#)
    private static let italicRegex = try! NSRegularExpression(pattern: #"(?<!\*)\*(?!\*)([^\*\n]+)(?<!\*)\*(?!\*)"#)
    private static let strikeRegex = try! NSRegularExpression(pattern: #"~~([^~\n]+)~~"#)
    private static let tagRegex = try! NSRegularExpression(pattern: #"(?:^|\s)(#[A-Za-z][A-Za-z0-9_/-]*)"#)
    private static let orderedListRegex = try! NSRegularExpression(pattern: #"^(\s*\d+\.\s+)"#)

    public init() {}

    public func parse(_ text: String) -> MarkdownDocument {
        let ns = text as NSString
        let totalLength = ns.length

        var lines: [MarkdownLine] = []
        var inlines: [MarkdownInlineKind] = []
        var codeBlocks: [MarkdownCodeBlock] = []

        var location = 0
        var lineIndex = 0
        var inCodeFence = false
        var currentFenceLang = ""
        var fenceStartLocation = 0
        var fenceBodyStartLocation = 0
        var fenceStartLine = 0

        if totalLength == 0 {
            return MarkdownDocument(lines: [], inlines: [], codeBlocks: [])
        }

        while location < totalLength {
            let lineRange = ns.lineRange(for: NSRange(location: location, length: 0))
            let rawLine = ns.substring(with: lineRange)
            var contentLen = lineRange.length
            if rawLine.hasSuffix("\r\n") {
                contentLen -= 2
            } else if rawLine.hasSuffix("\n") || rawLine.hasSuffix("\r") {
                contentLen -= 1
            }

            let trimmedRange = NSRange(location: lineRange.location, length: max(0, contentLen))
            let lineText = ns.substring(with: trimmedRange)
            let stripped = lineText.trimmingCharacters(in: .whitespaces)

            let kind: MarkdownBlockKind
            if inCodeFence {
                if stripped.hasPrefix("```") {
                    kind = .codeFenceClose
                    let blockFull = NSRange(
                        location: fenceStartLocation,
                        length: (lineRange.location + lineRange.length) - fenceStartLocation
                    )
                    let bodyLen = max(0, lineRange.location - fenceBodyStartLocation)
                    let blockBody = NSRange(location: fenceBodyStartLocation, length: bodyLen)
                    codeBlocks.append(MarkdownCodeBlock(
                        language: currentFenceLang,
                        fullRange: blockFull,
                        bodyRange: blockBody,
                        startLine: fenceStartLine,
                        endLine: lineIndex
                    ))
                    inCodeFence = false
                    currentFenceLang = ""
                } else {
                    kind = .codeBody(language: currentFenceLang)
                }
            } else if stripped.hasPrefix("```") {
                let lang = String(stripped.dropFirst(3)).trimmingCharacters(in: .whitespaces)
                inCodeFence = true
                currentFenceLang = lang
                fenceStartLocation = lineRange.location
                fenceBodyStartLocation = lineRange.location + lineRange.length
                fenceStartLine = lineIndex
                kind = .codeFenceOpen(language: lang)
            } else {
                kind = parseBlockKind(lineText: lineText, lineStart: trimmedRange.location, lineLength: trimmedRange.length)
                if case .horizontalRule = kind {
                    // no inline tokens on HR
                } else {
                    let lineInlines = parseInlines(in: lineText, offset: trimmedRange.location)
                    inlines.append(contentsOf: lineInlines)
                }
            }

            lines.append(MarkdownLine(
                lineIndex: lineIndex,
                range: trimmedRange,
                fullRange: lineRange,
                kind: kind
            ))

            location = lineRange.location + lineRange.length
            lineIndex += 1
        }

        // Unclosed code fence reaches EOF
        if inCodeFence {
            let blockFull = NSRange(location: fenceStartLocation, length: totalLength - fenceStartLocation)
            let bodyLen = max(0, totalLength - fenceBodyStartLocation)
            codeBlocks.append(MarkdownCodeBlock(
                language: currentFenceLang,
                fullRange: blockFull,
                bodyRange: NSRange(location: fenceBodyStartLocation, length: bodyLen),
                startLine: fenceStartLine,
                endLine: max(fenceStartLine, lineIndex - 1)
            ))
        }

        return MarkdownDocument(lines: lines, inlines: inlines, codeBlocks: codeBlocks)
    }

    private func parseBlockKind(lineText: String, lineStart: Int, lineLength: Int) -> MarkdownBlockKind {
        let trimmed = lineText.trimmingCharacters(in: .whitespaces)

        // Horizontal rule
        if trimmed.count >= 3 {
            let noSpaces = trimmed.replacingOccurrences(of: " ", with: "")
            if noSpaces.count >= 3,
               (noSpaces.allSatisfy { $0 == "-" } || noSpaces.allSatisfy { $0 == "*" } || noSpaces.allSatisfy { $0 == "_" }) {
                return .horizontalRule
            }
        }

        // Headings (# .. ######)
        if lineText.hasPrefix("#") {
            let hashes = lineText.prefix(while: { $0 == "#" })
            let level = hashes.count
            if level >= 1 && level <= 6 {
                let afterHashes = lineText.dropFirst(level)
                if afterHashes.hasPrefix(" ") {
                    let markerLen = level + 1
                    let markerRange = NSRange(location: lineStart, length: markerLen)
                    let contentRange = NSRange(location: lineStart + markerLen, length: max(0, lineLength - markerLen))
                    return .heading(level: level, markerRange: markerRange, contentRange: contentRange)
                }
            }
        }

        // Leading indent
        let indentCount = lineText.prefix(while: { $0 == " " || $0 == "\t" }).utf16.count
        let rest = String(lineText.dropFirst(lineText.prefix(while: { $0 == " " || $0 == "\t" }).count))

        // Checklists: - [ ] / - [x] / * [ ]
        for bullet in ["- ", "* ", "+ "] {
            if rest.hasPrefix("\(bullet)[ ] ") || rest.hasPrefix("\(bullet)[x] ") || rest.hasPrefix("\(bullet)[X] ") {
                let isChecked = rest.hasPrefix("\(bullet)[x] ") || rest.hasPrefix("\(bullet)[X] ")
                let markerLen = indentCount + 6 // e.g. "- [ ] "
                let markerRange = NSRange(location: lineStart, length: min(markerLen, lineLength))
                let boxRange = NSRange(location: lineStart + indentCount + 2, length: 3) // "[ ]" or "[x]"
                let contentRange = NSRange(
                    location: lineStart + markerRange.length,
                    length: max(0, lineLength - markerRange.length)
                )
                return .checklist(
                    markerRange: markerRange,
                    boxRange: boxRange,
                    isChecked: isChecked,
                    contentRange: contentRange
                )
            }
        }

        // Bullet list
        if rest.hasPrefix("- ") || rest.hasPrefix("* ") || rest.hasPrefix("+ ") {
            let markerLen = indentCount + 2
            return .bulletList(
                markerRange: NSRange(location: lineStart, length: markerLen),
                contentRange: NSRange(location: lineStart + markerLen, length: max(0, lineLength - markerLen))
            )
        }

        // Ordered list
        let nsLine = lineText as NSString
        if let match = Self.orderedListRegex.firstMatch(in: lineText, range: NSRange(location: 0, length: nsLine.length)) {
            let markerLen = match.range.length
            return .orderedList(
                markerRange: NSRange(location: lineStart, length: markerLen),
                contentRange: NSRange(location: lineStart + markerLen, length: max(0, lineLength - markerLen))
            )
        }

        // Blockquote
        if rest.hasPrefix("> ") || rest == ">" {
            let markerLen = indentCount + (rest.hasPrefix("> ") ? 2 : 1)
            return .blockquote(
                markerRange: NSRange(location: lineStart, length: markerLen),
                contentRange: NSRange(location: lineStart + markerLen, length: max(0, lineLength - markerLen))
            )
        }

        return .paragraph
    }

    private func parseInlines(in lineText: String, offset: Int) -> [MarkdownInlineKind] {
        let ns = lineText as NSString
        let full = NSRange(location: 0, length: ns.length)
        var results: [MarkdownInlineKind] = []
        var occupiedRanges: [NSRange] = []

        func isOccupied(_ range: NSRange) -> Bool {
            occupiedRanges.contains { NSIntersectionRange($0, range).length > 0 }
        }

        // 1. Inline code first (protects content inside backticks from bold/italic parsing)
        for match in Self.inlineCodeRegex.matches(in: lineText, range: full) {
            let r = match.range
            occupiedRanges.append(r)
            let open = NSRange(location: offset + r.location, length: 1)
            let content = NSRange(location: offset + r.location + 1, length: max(0, r.length - 2))
            let close = NSRange(location: offset + r.location + r.length - 1, length: 1)
            results.append(.inlineCode(openRange: open, contentRange: content, closeRange: close))
        }

        // 2. Images: ![alt](path)
        for match in Self.imageRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let alt = ns.substring(with: match.range(at: 1))
            let path = ns.substring(with: match.range(at: 2))
            results.append(.image(
                fullRange: NSRange(location: offset + r.location, length: r.length),
                alt: alt,
                path: path
            ))
        }

        // 3. Links: [label](url)
        for match in Self.linkRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let labelR = match.range(at: 1)
            let urlR = match.range(at: 2)
            let url = ns.substring(with: urlR)
            let openBracket = NSRange(location: offset + r.location, length: 1)
            let labelRange = NSRange(location: offset + labelR.location, length: labelR.length)
            let middleRange = NSRange(location: offset + labelR.location + labelR.length, length: 2) // "]("
            let urlRange = NSRange(location: offset + urlR.location, length: urlR.length)
            let closeParen = NSRange(location: offset + r.location + r.length - 1, length: 1)
            results.append(.link(
                fullRange: NSRange(location: offset + r.location, length: r.length),
                openBracket: openBracket,
                labelRange: labelRange,
                middleRange: middleRange,
                urlRange: urlRange,
                closeParen: closeParen,
                url: url
            ))
        }

        // 4. Bold + Italic (***text***)
        for match in Self.boldItalicRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let open = NSRange(location: offset + r.location, length: 3)
            let content = NSRange(location: offset + r.location + 3, length: max(0, r.length - 6))
            let close = NSRange(location: offset + r.location + r.length - 3, length: 3)
            results.append(.boldItalic(openRange: open, contentRange: content, closeRange: close))
        }

        // 5. Bold (**text** or __text__)
        for match in Self.boldRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let open = NSRange(location: offset + r.location, length: 2)
            let content = NSRange(location: offset + r.location + 2, length: max(0, r.length - 4))
            let close = NSRange(location: offset + r.location + r.length - 2, length: 2)
            results.append(.bold(openRange: open, contentRange: content, closeRange: close))
        }

        // 6. Italic (*text*)
        for match in Self.italicRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let open = NSRange(location: offset + r.location, length: 1)
            let content = NSRange(location: offset + r.location + 1, length: max(0, r.length - 2))
            let close = NSRange(location: offset + r.location + r.length - 1, length: 1)
            results.append(.italic(openRange: open, contentRange: content, closeRange: close))
        }

        // 7. Strikethrough (~~text~~)
        for match in Self.strikeRegex.matches(in: lineText, range: full) {
            let r = match.range
            if isOccupied(r) { continue }
            occupiedRanges.append(r)
            let open = NSRange(location: offset + r.location, length: 2)
            let content = NSRange(location: offset + r.location + 2, length: max(0, r.length - 4))
            let close = NSRange(location: offset + r.location + r.length - 2, length: 2)
            results.append(.strikethrough(openRange: open, contentRange: content, closeRange: close))
        }

        // 8. Inline #tags
        for match in Self.tagRegex.matches(in: lineText, range: full) {
            let tagR = match.range(at: 1)
            if isOccupied(tagR) { continue }
            results.append(.tag(range: NSRange(location: offset + tagR.location, length: tagR.length)))
        }

        return results
    }
}
