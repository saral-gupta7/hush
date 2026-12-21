import Foundation

public enum CodeTokenKind: Equatable, Sendable {
    case comment
    case string
    case keyword
    case type
    case number
    case function
}

public struct CodeToken: Equatable, Sendable {
    public let range: NSRange
    public let kind: CodeTokenKind
}

/// Fast, zero-dependency syntax tokenizer for fenced code blocks.
public struct CodeHighlighter: Sendable {
    private static let sharedKeywords: Set<String> = [
        // Swift / Rust / TS / JS / Python / Go / Lua / SQL
        "func", "let", "var", "struct", "class", "enum", "protocol", "actor", "extension",
        "import", "export", "return", "if", "else", "guard", "switch", "case", "default",
        "for", "while", "in", "break", "continue", "async", "await", "try", "catch", "throw", "throws",
        "public", "private", "internal", "fileprivate", "static", "mutating", "init", "deinit",
        "self", "Self", "nil", "null", "true", "false", "fn", "pub", "use", "mod", "impl", "trait",
        "match", "mut", "const", "type", "interface", "function", "from", "as", "new", "def",
        "elif", "pass", "lambda", "with", "yield", "local", "then", "end", "do", "elseif",
        "package", "defer", "go", "chan", "select", "range", "WHERE", "SELECT", "FROM", "INSERT", "UPDATE"
    ]

    private static let tokenRegex = try! NSRegularExpression(
        pattern: #"(//[^\n]*|#[^\n]*|--[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|\b[A-Z][A-Za-z0-9_]*\b|\b[a-zA-Z_][A-Za-z0-9_]*(?=\s*\()|\b[a-zA-Z_][A-Za-z0-9_]*\b)"#
    )

    public init() {}

    public func tokenize(_ code: String, language: String, baseOffset: Int = 0) -> [CodeToken] {
        let ns = code as NSString
        guard ns.length > 0 else { return [] }
        let lang = language.lowercased()
        let usesHashComment = ["python", "py", "bash", "sh", "zsh", "yaml", "yml", "toml", "ruby", "rb"].contains(lang)
        let usesDashComment = ["lua", "sql", "haskell", "hs"].contains(lang)

        let matches = Self.tokenRegex.matches(in: code, range: NSRange(location: 0, length: ns.length))
        var tokens: [CodeToken] = []
        tokens.reserveCapacity(matches.count)

        for match in matches {
            let r = match.range
            let lexeme = ns.substring(with: r)
            let shifted = NSRange(location: baseOffset + r.location, length: r.length)

            if lexeme.hasPrefix("//") || lexeme.hasPrefix("/*") {
                tokens.append(CodeToken(range: shifted, kind: .comment))
            } else if lexeme.hasPrefix("#") && usesHashComment {
                tokens.append(CodeToken(range: shifted, kind: .comment))
            } else if lexeme.hasPrefix("--") && usesDashComment {
                tokens.append(CodeToken(range: shifted, kind: .comment))
            } else if lexeme.hasPrefix("\"") || lexeme.hasPrefix("'") {
                tokens.append(CodeToken(range: shifted, kind: .string))
            } else if let first = lexeme.first, first.isNumber {
                tokens.append(CodeToken(range: shifted, kind: .number))
            } else if Self.sharedKeywords.contains(lexeme) {
                tokens.append(CodeToken(range: shifted, kind: .keyword))
            } else if let first = lexeme.first, first.isUppercase {
                tokens.append(CodeToken(range: shifted, kind: .type))
            } else {
                // Check if followed by "(" -> function call
                let endLoc = r.location + r.length
                if endLoc < ns.length {
                    let nextChar = ns.substring(with: NSRange(location: endLoc, length: 1))
                    if nextChar == "(" {
                        tokens.append(CodeToken(range: shifted, kind: .function))
                    }
                }
            }
        }

        return tokens
    }
}
