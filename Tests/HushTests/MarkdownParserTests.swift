import Foundation
import Testing
@testable import HushMarkdown

@Suite("Markdown Parser & Code Highlighter")
struct MarkdownParserTests {
    let parser = MarkdownParser()
    let highlighter = CodeHighlighter()

    @Test("Parses headings, checklists, quotes, and code fences")
    func parsesBlockStructure() {
        let md = """
        # Hello Hush
        - [ ] First task
        - [x] Done task
        > Quiet quote
        ---
        ```swift
        let calm = true
        ```
        """

        let doc = parser.parse(md)
        #expect(doc.lines.count == 8)

        if case .heading(let level, _, _) = doc.lines[0].kind {
            #expect(level == 1)
        } else {
            Issue.record("Expected heading on line 0")
        }

        if case .checklist(_, _, let checked, _) = doc.lines[1].kind {
            #expect(checked == false)
        } else {
            Issue.record("Expected unchecked checklist on line 1")
        }

        if case .checklist(_, _, let checked, _) = doc.lines[2].kind {
            #expect(checked == true)
        } else {
            Issue.record("Expected checked checklist on line 2")
        }

        if case .blockquote = doc.lines[3].kind {} else {
            Issue.record("Expected blockquote on line 3")
        }

        #expect(doc.lines[4].kind == .horizontalRule)
        #expect(doc.codeBlocks.count == 1)
        #expect(doc.codeBlocks[0].language == "swift")
    }

    @Test("Parses inline bold, italic, code, links, images, and tags")
    func parsesInlineFormatting() {
        let md = "Write **calm** *notes* ~~old~~ ***strong*** with `swift` and [Hush](https://hush.srlgpta.xyz) ![cover](attachments/a.png) #focus"
        let doc = parser.parse(md)

        let hasBold = doc.inlines.contains { if case .bold = $0 { return true }; return false }
        let hasItalic = doc.inlines.contains { if case .italic = $0 { return true }; return false }
        let hasBoldItalic = doc.inlines.contains { if case .boldItalic = $0 { return true }; return false }
        let hasStrike = doc.inlines.contains { if case .strikethrough = $0 { return true }; return false }
        let hasCode = doc.inlines.contains { if case .inlineCode = $0 { return true }; return false }
        let hasLink = doc.inlines.contains { if case .link(_, _, _, _, _, _, let url) = $0 { return url == "https://hush.srlgpta.xyz" }; return false }
        let hasImage = doc.inlines.contains { if case .image(_, let alt, let path) = $0 { return alt == "cover" && path == "attachments/a.png" }; return false }
        let hasTag = doc.inlines.contains { if case .tag = $0 { return true }; return false }

        #expect(hasBold)
        #expect(hasItalic)
        #expect(hasBoldItalic)
        #expect(hasStrike)
        #expect(hasCode)
        #expect(hasLink)
        #expect(hasImage)
        #expect(hasTag)
    }

    @Test("Handles empty input, CRLF line endings, and multi-byte emoji safely")
    func handlesEdgeCaseInputs() {
        let emptyDoc = parser.parse("")
        #expect(emptyDoc.lines.isEmpty)
        #expect(emptyDoc.lineIndex(at: 0) == 0)

        let crlf = "# Title 🌿\r\n- [X] **Done** 🎉\r\n  - [ ] Nested"
        let doc = parser.parse(crlf)
        #expect(doc.lines.count == 3)

        let ns = crlf as NSString
        // Verify every produced NSRange stays strictly within UTF-16 bounds
        for line in doc.lines {
            #expect(line.range.location + line.range.length <= ns.length)
            #expect(line.fullRange.location + line.fullRange.length <= ns.length)
        }
        for inline in doc.inlines {
            switch inline {
            case .bold(let o, let c, let cl):
                #expect(o.upperBound <= ns.length && c.upperBound <= ns.length && cl.upperBound <= ns.length)
            case .tag(let r):
                #expect(r.upperBound <= ns.length)
            default:
                break
            }
        }
        #expect(doc.lineIndex(at: ns.length + 100) == 2)
    }

    @Test("Protects code blocks and inline code from false Markdown parsing")
    func protectsCodeFromInlineParsing() {
        let md = """
        Inline `**not bold** and [not](link)` here.
        #hashtag-not-heading
        ####### seven-hashes-not-heading
        ```python
        # Python comment, not a heading
        x = "**not bold**"
        """
        let doc = parser.parse(md)

        // Unclosed code fence still produces 1 valid code block
        #expect(doc.codeBlocks.count == 1)
        #expect(doc.codeBlocks[0].language == "python")

        // No bold or link should be parsed from inside inline code or fenced code
        let hasBold = doc.inlines.contains { if case .bold = $0 { return true }; return false }
        let hasLink = doc.inlines.contains { if case .link = $0 { return true }; return false }
        #expect(!hasBold)
        #expect(!hasLink)

        // #hashtag-not-heading should be paragraph, not heading
        #expect(doc.lines[1].kind == .paragraph)
        #expect(doc.lines[2].kind == .paragraph)
    }

    @Test("Tokenizes Swift, Python, and Lua code blocks cleanly")
    func highlightsCodeTokens() {
        let swiftCode = """
        // Quiet note
        struct Note {
            let count = 42
            let title = "Hush"
            func open() {}
        }
        """
        let swiftTokens = highlighter.tokenize(swiftCode, language: "swift")
        #expect(swiftTokens.contains { $0.kind == .comment })
        #expect(swiftTokens.contains { $0.kind == .keyword })
        #expect(swiftTokens.contains { $0.kind == .type })
        #expect(swiftTokens.contains { $0.kind == .number })
        #expect(swiftTokens.contains { $0.kind == .string })
        #expect(swiftTokens.contains { $0.kind == .function })

        let pyTokens = highlighter.tokenize("# hash comment\ndef greet():\n    return 'hi'", language: "python")
        #expect(pyTokens.contains { $0.kind == .comment })
        #expect(pyTokens.contains { $0.kind == .keyword })
        #expect(pyTokens.contains { $0.kind == .string })

        let luaTokens = highlighter.tokenize("-- lua comment\nlocal x = 10", language: "lua")
        #expect(luaTokens.contains { $0.kind == .comment })
        #expect(luaTokens.contains { $0.kind == .keyword })
        #expect(luaTokens.contains { $0.kind == .number })
    }
}
