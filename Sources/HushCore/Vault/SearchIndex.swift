import Foundation

public struct SearchMatch: Identifiable, Hashable, Sendable {
    public var id: String { note.id }
    public let note: Note
    public let score: Int
    public let snippet: String
    public let matchedTitleIndices: [Int]

    public init(note: Note, score: Int, snippet: String, matchedTitleIndices: [Int] = []) {
        self.note = note
        self.score = score
        self.snippet = snippet
        self.matchedTitleIndices = matchedTitleIndices
    }
}

public struct SearchIndex: Sendable {
    public init() {}

    public func search(query: String, in notes: [Note], limit: Int = 50) -> [SearchMatch] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            return notes.prefix(limit).map { note in
                SearchMatch(note: note, score: note.isPinned ? 1000 : 100, snippet: note.excerpt)
            }
        }

        let needle = trimmed.lowercased()
        var matches: [SearchMatch] = []
        matches.reserveCapacity(min(notes.count, limit))

        for note in notes {
            var score = 0
            var titleIndices: [Int] = []
            let lowerTitle = note.title.lowercased()

            if lowerTitle == needle {
                score += 1000
                titleIndices = Array(0..<note.title.count)
            } else if lowerTitle.hasPrefix(needle) {
                score += 750
                titleIndices = Array(0..<needle.count)
            } else if let range = lowerTitle.range(of: needle) {
                score += 550
                let start = lowerTitle.distance(from: lowerTitle.startIndex, to: range.lowerBound)
                titleIndices = Array(start..<(start + needle.count))
            } else if let fuzzy = fuzzyScore(needle: needle, haystack: lowerTitle) {
                score += fuzzy.score
                titleIndices = fuzzy.indices
            }

            // Folder path bonus
            if !note.folderPath.isEmpty && note.folderPath.lowercased().contains(needle) {
                score += 180
            }

            // Content match + snippet extraction
            var snippet = note.excerpt
            if let bodyRange = note.content.range(of: trimmed, options: [.caseInsensitive, .diacriticInsensitive]) {
                score += 240
                snippet = makeSnippet(in: note.content, around: bodyRange)
            }

            if score > 0 {
                if note.isPinned { score += 40 }
                matches.append(SearchMatch(
                    note: note,
                    score: score,
                    snippet: snippet,
                    matchedTitleIndices: titleIndices
                ))
            }
        }

        matches.sort { lhs, rhs in
            if lhs.score != rhs.score { return lhs.score > rhs.score }
            return lhs.note.modifiedAt > rhs.note.modifiedAt
        }

        return Array(matches.prefix(limit))
    }

    private func fuzzyScore(needle: String, haystack: String) -> (score: Int, indices: [Int])? {
        let needleChars = Array(needle)
        let hayChars = Array(haystack)
        guard !needleChars.isEmpty, needleChars.count <= hayChars.count else { return nil }

        var matched: [Int] = []
        matched.reserveCapacity(needleChars.count)
        var hayIndex = 0
        var consecutive = 0
        var totalScore = 0

        for ch in needleChars {
            var found = false
            while hayIndex < hayChars.count {
                if hayChars[hayIndex] == ch {
                    matched.append(hayIndex)
                    consecutive += 1
                    totalScore += 18 + (consecutive * 12)
                    if hayIndex == 0 || hayChars[hayIndex - 1] == " " || hayChars[hayIndex - 1] == "-" {
                        totalScore += 20
                    }
                    hayIndex += 1
                    found = true
                    break
                }
                consecutive = 0
                hayIndex += 1
            }
            if !found { return nil }
        }

        return (totalScore, matched)
    }

    private func makeSnippet(in content: String, around range: Range<String.Index>) -> String {
        let startOffset = content.index(range.lowerBound, offsetBy: -42, limitedBy: content.startIndex) ?? content.startIndex
        let endOffset = content.index(range.upperBound, offsetBy: 90, limitedBy: content.endIndex) ?? content.endIndex

        var raw = String(content[startOffset..<endOffset])
            .replacingOccurrences(of: "\n", with: " ")
            .replacingOccurrences(of: "  ", with: " ")
            .trimmingCharacters(in: .whitespaces)

        if startOffset > content.startIndex { raw = "…" + raw }
        if endOffset < content.endIndex { raw += "…" }
        return raw
    }
}
