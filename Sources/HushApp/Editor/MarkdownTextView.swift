import AppKit
import Foundation
import UniformTypeIdentifiers
import HushCore
import HushMarkdown
import HushVim

@MainActor
public final class HushTextView: NSTextView {
    public var currentTheme: HushTheme = .hushPaper
    public var fontStyle: EditorFontStyle = .editorialSerif
    public var baseFontSize: CGFloat = 16.5
    public var lineHeightMultiple: CGFloat = 1.62
    public var maxContentWidth: CGFloat = 700
    public var vaultRootURL: URL = URL(fileURLWithPath: AppSettings.defaultVaultPath)

    public var vimEnabled: Bool = true {
        didSet {
            if !vimEnabled {
                vimEngine.reset(to: .insert)
                notifyVimState()
            } else if oldValue != vimEnabled {
                vimEngine.reset(to: .normal)
                notifyVimState()
            }
            needsDisplay = true
        }
    }

    public var isReadingMode: Bool = false {
        didSet {
            if oldValue != isReadingMode {
                reapplyMarkdownStyling()
                needsDisplay = true
            }
        }
    }

    public var keepNormalModeConcealed: Bool = true
    public let vimEngine = VimEngine()

    public var onTextChanged: ((String) -> Void)?
    public var onVimStateChanged: ((VimMode, String?, String) -> Void)?
    public var onVimHostAction: ((VimHostAction) -> Void)?
    public var onRequestSaveImage: ((Data, String, @escaping @MainActor (String?) -> Void) -> Void)?
    public var onCheckboxToggled: ((Bool) -> Void)?

    private let parser = MarkdownParser()
    private let codeHighlighter = CodeHighlighter()
    private var parsedDocument = MarkdownDocument(lines: [], inlines: [], codeBlocks: [])
    private var lastStyledLineIndex: Int = -1
    private var isApplyingAttributes = false
    private var checkboxHitRects: [(rect: NSRect, boxRange: NSRange, isChecked: Bool)] = []
    private var imagePreviewSlots: [(lineRange: NSRange, image: NSImage, displaySize: NSSize)] = []
    private var imageCache: [String: NSImage] = [:]

    public override init(frame frameRect: NSRect, textContainer container: NSTextContainer?) {
        super.init(frame: frameRect, textContainer: container)
        configureDefaults()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        configureDefaults()
    }

    private func configureDefaults() {
        isRichText = false
        importsGraphics = false
        allowsUndo = true
        isAutomaticQuoteSubstitutionEnabled = false
        isAutomaticDashSubstitutionEnabled = false
        isAutomaticTextReplacementEnabled = false
        isAutomaticSpellingCorrectionEnabled = false
        isContinuousSpellCheckingEnabled = false
        drawsBackground = true
        usesFindBar = true
        isIncrementalSearchingEnabled = true
        isVerticallyResizable = true
        isHorizontallyResizable = false
        autoresizingMask = [.width]

        registerForDraggedTypes([.fileURL, .png, .tiff])
    }

    public func updateInsetsForWidth(_ viewportWidth: CGFloat) {
        let usableWidth = max(320, viewportWidth)
        let horizontalPad = max(36, floor((usableWidth - maxContentWidth) / 2.0))
        let targetInset = NSSize(width: horizontalPad, height: 52)
        if abs(textContainerInset.width - targetInset.width) > 1 || abs(textContainerInset.height - targetInset.height) > 1 {
            textContainerInset = targetInset
        }
        textContainer?.containerSize = NSSize(width: max(260, usableWidth - horizontalPad * 2), height: CGFloat.greatestFiniteMagnitude)
        textContainer?.widthTracksTextView = false
    }

    public func syncContentIfNeeded(_ newText: String, resetVimTo mode: VimMode? = nil) {
        if string != newText {
            isApplyingAttributes = true
            let prevLoc = selectedRange().location
            string = newText
            let clamped = min(prevLoc, (newText as NSString).length)
            setSelectedRange(NSRange(location: clamped, length: 0))
            isApplyingAttributes = false
            if let mode, vimEnabled {
                vimEngine.reset(to: mode)
                notifyVimState()
            }
            reapplyMarkdownStyling()
        }
    }

    public func applyThemeAndTypography() {
        backgroundColor = currentTheme.canvas.nsColor
        insertionPointColor = currentTheme.accent.nsColor
        selectedTextAttributes = [
            .backgroundColor: currentTheme.selection.nsColor
        ]
        reapplyMarkdownStyling()
        needsDisplay = true
    }

    // MARK: - Live Markdown Styling

    public func reapplyMarkdownStyling() {
        guard let storage = textStorage else { return }
        let fullText = string
        let ns = fullText as NSString
        let fullRange = NSRange(location: 0, length: ns.length)

        parsedDocument = parser.parse(fullText)
        imagePreviewSlots.removeAll(keepingCapacity: true)

        let cursorLoc = selectedRange().location
        let activeLineIdx = parsedDocument.lineIndex(at: cursorLoc)
        lastStyledLineIndex = activeLineIdx

        let shouldRevealActiveLine: Bool
        if isReadingMode {
            shouldRevealActiveLine = false
        } else if vimEnabled && vimEngine.mode == .normal && keepNormalModeConcealed {
            shouldRevealActiveLine = false
        } else {
            shouldRevealActiveLine = true
        }

        let bodyFont = HushTypography.editorFont(style: fontStyle, size: baseFontSize)
        let boldFont = HushTypography.editorFont(style: fontStyle, size: baseFontSize, weight: .bold)
        let italicFont = HushTypography.editorFont(style: fontStyle, size: baseFontSize, italic: true)
        let boldItalicFont = HushTypography.editorFont(style: fontStyle, size: baseFontSize, weight: .bold, italic: true)
        let monoFont = HushTypography.monoFont(size: max(12.5, baseFontSize * 0.86))
        let concealedFont = NSFont.systemFont(ofSize: 0.01)

        let baseParagraph = NSMutableParagraphStyle()
        baseParagraph.lineHeightMultiple = lineHeightMultiple
        baseParagraph.paragraphSpacing = 4

        isApplyingAttributes = true
        storage.beginEditing()

        if fullRange.length > 0 {
            storage.setAttributes([
                .font: bodyFont,
                .foregroundColor: currentTheme.textPrimary.nsColor,
                .paragraphStyle: baseParagraph
            ], range: fullRange)
        }

        let syntaxMutedColor = currentTheme.syntaxMuted.nsColor
        let clearColor = NSColor.clear

        func applyMarkerStyle(range: NSRange, conceal: Bool) {
            guard range.location + range.length <= ns.length, range.length > 0 else { return }
            if conceal {
                storage.addAttributes([
                    .font: concealedFont,
                    .foregroundColor: clearColor
                ], range: range)
            } else {
                storage.addAttribute(.foregroundColor, value: syntaxMutedColor, range: range)
            }
        }

        // 1. Block-level styling
        for line in parsedDocument.lines {
            let isActive = (line.lineIndex == activeLineIdx)
            let concealThisLine = !shouldRevealActiveLine || !isActive

            switch line.kind {
            case .heading(let level, let markerRange, let contentRange):
                let headingFont = HushTypography.headingFont(style: fontStyle, baseSize: baseFontSize, level: level)
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = level == 1 ? 1.28 : 1.38
                p.paragraphSpacingBefore = level == 1 ? 14 : (level == 2 ? 16 : 10)
                p.paragraphSpacing = level == 1 ? 8 : 5

                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                if contentRange.length > 0 {
                    storage.addAttributes([
                        .font: headingFont,
                        .foregroundColor: currentTheme.heading.nsColor
                    ], range: contentRange)
                }
                if concealThisLine {
                    applyMarkerStyle(range: markerRange, conceal: true)
                } else {
                    storage.addAttributes([
                        .font: headingFont,
                        .foregroundColor: syntaxMutedColor
                    ], range: markerRange)
                }

            case .checklist(let markerRange, _, let isChecked, let contentRange):
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = lineHeightMultiple
                p.headIndent = 26
                p.firstLineHeadIndent = 0
                p.paragraphSpacing = 4
                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                // Keep subtle spacing for our crisp vector-drawn checkbox glyph
                if markerRange.length > 0 {
                    storage.addAttributes([
                        .foregroundColor: concealThisLine ? clearColor : syntaxMutedColor,
                        .font: HushTypography.monoFont(size: baseFontSize * 0.78)
                    ], range: markerRange)
                }
                if isChecked && contentRange.length > 0 {
                    storage.addAttributes([
                        .foregroundColor: currentTheme.textMuted.nsColor,
                        .strikethroughStyle: NSUnderlineStyle.single.rawValue,
                        .strikethroughColor: currentTheme.textMuted.nsColor
                    ], range: contentRange)
                }

            case .bulletList(let markerRange, _), .orderedList(let markerRange, _):
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = lineHeightMultiple
                p.headIndent = 20
                p.paragraphSpacing = 3
                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                storage.addAttribute(.foregroundColor, value: currentTheme.accent.nsColor.withAlphaComponent(0.85), range: markerRange)

            case .blockquote(let markerRange, let contentRange):
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = lineHeightMultiple
                p.firstLineHeadIndent = 18
                p.headIndent = 18
                p.paragraphSpacing = 6
                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                applyMarkerStyle(range: markerRange, conceal: concealThisLine)
                if contentRange.length > 0 {
                    storage.addAttributes([
                        .font: italicFont,
                        .foregroundColor: currentTheme.textSecondary.nsColor
                    ], range: contentRange)
                }

            case .horizontalRule:
                storage.addAttributes([
                    .foregroundColor: concealThisLine ? clearColor : syntaxMutedColor,
                    .font: HushTypography.monoFont(size: 11)
                ], range: line.range)

            case .codeFenceOpen, .codeFenceClose:
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = 1.35
                p.firstLineHeadIndent = 14
                p.headIndent = 14
                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                storage.addAttributes([
                    .font: HushTypography.monoFont(size: max(11, baseFontSize * 0.72)),
                    .foregroundColor: concealThisLine ? currentTheme.textMuted.nsColor.withAlphaComponent(0.35) : syntaxMutedColor
                ], range: line.range)

            case .codeBody:
                let p = NSMutableParagraphStyle()
                p.lineHeightMultiple = 1.46
                p.firstLineHeadIndent = 14
                p.headIndent = 14
                if line.fullRange.length > 0 {
                    storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                }
                if line.range.length > 0 {
                    storage.addAttributes([
                        .font: monoFont,
                        .foregroundColor: currentTheme.codeText.nsColor
                    ], range: line.range)
                }

            case .paragraph:
                break
            }
        }

        // 2. Syntax highlight fenced code blocks
        for block in parsedDocument.codeBlocks where block.bodyRange.length > 0 {
            let codeText = ns.substring(with: block.bodyRange)
            let tokens = codeHighlighter.tokenize(codeText, language: block.language, baseOffset: block.bodyRange.location)
            for token in tokens {
                guard token.range.location + token.range.length <= ns.length else { continue }
                let color: NSColor
                switch token.kind {
                case .comment: color = currentTheme.codeComment.nsColor
                case .string: color = currentTheme.codeString.nsColor
                case .keyword: color = currentTheme.codeKeyword.nsColor
                case .type: color = currentTheme.codeType.nsColor
                case .number: color = currentTheme.codeNumber.nsColor
                case .function: color = currentTheme.codeFunction.nsColor
                }
                storage.addAttribute(.foregroundColor, value: color, range: token.range)
            }
        }

        // 3. Inline styling
        for inline in parsedDocument.inlines {
            switch inline {
            case .bold(let open, let content, let close):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: open.location) != activeLineIdx
                if content.length > 0 {
                    storage.addAttribute(.font, value: boldFont, range: content)
                }
                applyMarkerStyle(range: open, conceal: conceal)
                applyMarkerStyle(range: close, conceal: conceal)

            case .italic(let open, let content, let close):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: open.location) != activeLineIdx
                if content.length > 0 {
                    storage.addAttribute(.font, value: italicFont, range: content)
                }
                applyMarkerStyle(range: open, conceal: conceal)
                applyMarkerStyle(range: close, conceal: conceal)

            case .boldItalic(let open, let content, let close):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: open.location) != activeLineIdx
                if content.length > 0 {
                    storage.addAttribute(.font, value: boldItalicFont, range: content)
                }
                applyMarkerStyle(range: open, conceal: conceal)
                applyMarkerStyle(range: close, conceal: conceal)

            case .strikethrough(let open, let content, let close):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: open.location) != activeLineIdx
                if content.length > 0 {
                    storage.addAttributes([
                        .strikethroughStyle: NSUnderlineStyle.single.rawValue,
                        .foregroundColor: currentTheme.textMuted.nsColor
                    ], range: content)
                }
                applyMarkerStyle(range: open, conceal: conceal)
                applyMarkerStyle(range: close, conceal: conceal)

            case .inlineCode(let open, let content, let close):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: open.location) != activeLineIdx
                if content.length > 0 {
                    storage.addAttributes([
                        .font: monoFont,
                        .foregroundColor: currentTheme.codeKeyword.nsColor,
                        .backgroundColor: currentTheme.codeBackground.nsColor
                    ], range: content)
                }
                applyMarkerStyle(range: open, conceal: conceal)
                applyMarkerStyle(range: close, conceal: conceal)

            case .link(_, let openBracket, let labelRange, let middleRange, let urlRange, let closeParen, let url):
                let conceal = !shouldRevealActiveLine || parsedDocument.lineIndex(at: openBracket.location) != activeLineIdx
                if labelRange.length > 0 {
                    storage.addAttributes([
                        .foregroundColor: currentTheme.link.nsColor,
                        .underlineStyle: NSUnderlineStyle.single.rawValue,
                        .underlineColor: currentTheme.link.nsColor.withAlphaComponent(0.4),
                        .link: url
                    ], range: labelRange)
                }
                applyMarkerStyle(range: openBracket, conceal: conceal)
                applyMarkerStyle(range: middleRange, conceal: conceal)
                applyMarkerStyle(range: urlRange, conceal: conceal)
                applyMarkerStyle(range: closeParen, conceal: conceal)

            case .image(let fullRange, _, let path):
                let lineIdx = parsedDocument.lineIndex(at: fullRange.location)
                let conceal = !shouldRevealActiveLine || lineIdx != activeLineIdx
                storage.addAttributes([
                    .font: HushTypography.monoFont(size: 12),
                    .foregroundColor: conceal ? currentTheme.textMuted.nsColor.withAlphaComponent(0.5) : currentTheme.link.nsColor
                ], range: fullRange)

                if let image = resolveImage(for: path) {
                    let maxW = min(maxContentWidth - 20, max(260, bounds.width - textContainerInset.width * 2 - 12))
                    let scale = min(1.0, maxW / max(1, image.size.width))
                    let displayW = round(image.size.width * scale)
                    let displayH = min(380, round(image.size.height * scale))
                    let size = NSSize(width: displayW, height: displayH)

                    let line = parsedDocument.lines[lineIdx]
                    let p = NSMutableParagraphStyle()
                    p.lineHeightMultiple = 1.3
                    p.paragraphSpacing = displayH + 20
                    if line.fullRange.length > 0 {
                        storage.addAttribute(.paragraphStyle, value: p, range: line.fullRange)
                    }
                    imagePreviewSlots.append((lineRange: line.range, image: image, displaySize: size))
                }

            case .tag(let range):
                storage.addAttributes([
                    .foregroundColor: currentTheme.accent.nsColor,
                    .backgroundColor: currentTheme.accentSoft.nsColor
                ], range: range)
            }
        }

        storage.endEditing()
        isApplyingAttributes = false
        needsDisplay = true
    }

    private func resolveImage(for path: String) -> NSImage? {
        if let cached = imageCache[path] {
            return cached
        }
        let cleaned = path.removingPercentEncoding ?? path
        let url: URL
        if cleaned.hasPrefix("/") {
            url = URL(fileURLWithPath: cleaned)
        } else {
            url = vaultRootURL.appendingPathComponent(cleaned)
        }
        guard FileManager.default.fileExists(atPath: url.path),
              let image = NSImage(contentsOf: url) else {
            return nil
        }
        imageCache[path] = image
        return image
    }

    // MARK: - Custom Drawing (Code Blocks, Blockquotes, HR, Checkboxes, Inline Images, Vim Block Caret)

    public override func drawBackground(in rect: NSRect) {
        super.drawBackground(in: rect)

        guard let layoutManager = layoutManager, let textContainer = textContainer else { return }
        let origin = textContainerOrigin

        // 1. Subtle active line highlight (hidden in Reading Mode for distraction-free flow)
        if !isReadingMode && !parsedDocument.lines.isEmpty {
            let cursorLineIdx = parsedDocument.lineIndex(at: selectedRange().location)
            if cursorLineIdx < parsedDocument.lines.count {
                let line = parsedDocument.lines[cursorLineIdx]
                let glyphRange = layoutManager.glyphRange(forCharacterRange: line.fullRange, actualCharacterRange: nil)
                var lineRect = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
                if lineRect.height > 0 {
                    lineRect.origin.x = origin.x - 10
                    lineRect.origin.y += origin.y
                    lineRect.size.width = textContainer.containerSize.width + 20
                    let path = NSBezierPath(roundedRect: lineRect, xRadius: 6, yRadius: 6)
                    currentTheme.activeLine.nsColor.setFill()
                    path.fill()
                }
            }
        }

        // 2. Rounded fenced code block containers + language badge
        for block in parsedDocument.codeBlocks {
            let glyphRange = layoutManager.glyphRange(forCharacterRange: block.fullRange, actualCharacterRange: nil)
            var blockRect = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
            guard blockRect.height > 0 else { continue }

            blockRect.origin.x = origin.x
            blockRect.origin.y += origin.y - 4
            blockRect.size.width = textContainer.containerSize.width
            blockRect.size.height += 8

            let path = NSBezierPath(roundedRect: blockRect, xRadius: 10, yRadius: 10)
            currentTheme.codeBackground.nsColor.setFill()
            path.fill()

            currentTheme.codeBorder.nsColor.setStroke()
            path.lineWidth = 1
            path.stroke()

            if !block.language.isEmpty {
                let attrs: [NSAttributedString.Key: Any] = [
                    .font: HushTypography.monoFont(size: 10.5, weight: .medium),
                    .foregroundColor: currentTheme.textMuted.nsColor
                ]
                let label = block.language.lowercased() as NSString
                let size = label.size(withAttributes: attrs)
                let point = NSPoint(
                    x: blockRect.maxX - size.width - 12,
                    y: blockRect.minY + 6
                )
                label.draw(at: point, withAttributes: attrs)
            }
        }

        // 3. Blockquote left bars, horizontal rules, and interactive checkbox glyphs
        checkboxHitRects.removeAll(keepingCapacity: true)

        for line in parsedDocument.lines {
            switch line.kind {
            case .blockquote:
                let glyphRange = layoutManager.glyphRange(forCharacterRange: line.fullRange, actualCharacterRange: nil)
                let r = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
                if r.height > 0 {
                    let barRect = NSRect(
                        x: origin.x + 3,
                        y: origin.y + r.minY + 2,
                        width: 2.5,
                        height: max(12, r.height - 6)
                    )
                    let bar = NSBezierPath(roundedRect: barRect, xRadius: 1.25, yRadius: 1.25)
                    currentTheme.quoteBar.nsColor.setFill()
                    bar.fill()
                }

            case .horizontalRule:
                let glyphRange = layoutManager.glyphRange(forCharacterRange: line.fullRange, actualCharacterRange: nil)
                let r = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
                if r.height > 0 {
                    let y = floor(origin.y + r.midY) + 0.5
                    let hrPath = NSBezierPath()
                    hrPath.move(to: NSPoint(x: origin.x + 24, y: y))
                    hrPath.line(to: NSPoint(x: origin.x + textContainer.containerSize.width - 24, y: y))
                    currentTheme.border.nsColor.setStroke()
                    hrPath.lineWidth = 1.0
                    hrPath.stroke()
                }

            case .checklist(let markerRange, let boxRange, let isChecked, _):
                let glyphRange = layoutManager.glyphRange(forCharacterRange: markerRange, actualCharacterRange: nil)
                let r = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
                if r.height > 0 {
                    let boxSize: CGFloat = 15
                    let boxRect = NSRect(
                        x: origin.x + r.minX + 2,
                        y: origin.y + r.minY + floor((r.height - boxSize) / 2.0) - 1,
                        width: boxSize,
                        height: boxSize
                    )
                    let hitRect = boxRect.insetBy(dx: -5, dy: -5)
                    checkboxHitRects.append((rect: hitRect, boxRange: boxRange, isChecked: isChecked))

                    let boxPath = NSBezierPath(roundedRect: boxRect, xRadius: 4.5, yRadius: 4.5)
                    if isChecked {
                        currentTheme.checkboxDone.nsColor.setFill()
                        boxPath.fill()

                        // Crisp white/canvas checkmark
                        let check = NSBezierPath()
                        check.move(to: NSPoint(x: boxRect.minX + 3.5, y: boxRect.midY + 0.3))
                        check.line(to: NSPoint(x: boxRect.minX + 6.4, y: boxRect.maxY - 3.8))
                        check.line(to: NSPoint(x: boxRect.maxX - 3.3, y: boxRect.minY + 3.8))
                        currentTheme.canvas.nsColor.setStroke()
                        check.lineWidth = 1.8
                        check.lineCapStyle = .round
                        check.lineJoinStyle = .round
                        check.stroke()
                    } else {
                        currentTheme.canvas.nsColor.setFill()
                        boxPath.fill()
                        currentTheme.textMuted.nsColor.setStroke()
                        boxPath.lineWidth = 1.4
                        boxPath.stroke()
                    }
                }

            default:
                break
            }
        }
    }

    public override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)

        // Draw inline image previews inside reserved paragraph spacing
        if let layoutManager = layoutManager, let textContainer = textContainer {
            let origin = textContainerOrigin
            for slot in imagePreviewSlots {
                let glyphRange = layoutManager.glyphRange(forCharacterRange: slot.lineRange, actualCharacterRange: nil)
                let lineRect = layoutManager.boundingRect(forGlyphRange: glyphRange, in: textContainer)
                let imageRect = NSRect(
                    x: origin.x,
                    y: origin.y + lineRect.maxY + 8,
                    width: slot.displaySize.width,
                    height: slot.displaySize.height
                )
                guard imageRect.intersects(dirtyRect) else { continue }

                NSGraphicsContext.saveGraphicsState()
                let clipPath = NSBezierPath(roundedRect: imageRect, xRadius: 10, yRadius: 10)
                clipPath.addClip()
                slot.image.draw(in: imageRect)
                NSGraphicsContext.restoreGraphicsState()

                currentTheme.border.nsColor.setStroke()
                clipPath.lineWidth = 1
                clipPath.stroke()
            }
        }
    }

    // Morphing Vim cursor: block in Normal/Visual, crisp 2pt bar in Insert
    public override func drawInsertionPoint(in rect: NSRect, color: NSColor, turnedOn flag: Bool) {
        if vimEnabled && vimEngine.mode != .insert {
            guard flag else { return }
            var blockRect = rect
            blockRect.size.width = max(8.5, baseFontSize * 0.55)
            let path = NSBezierPath(roundedRect: blockRect.insetBy(dx: 0, dy: 1), xRadius: 2.5, yRadius: 2.5)
            let modeColor: NSColor
            switch vimEngine.mode {
            case .normal: modeColor = currentTheme.vimNormal.nsColor
            case .visual, .visualLine: modeColor = currentTheme.vimVisual.nsColor
            case .command: modeColor = currentTheme.vimCommand.nsColor
            case .insert: modeColor = currentTheme.vimInsert.nsColor
            }
            modeColor.withAlphaComponent(0.38).setFill()
            path.fill()
            modeColor.withAlphaComponent(0.9).setStroke()
            path.lineWidth = 1.2
            path.stroke()
        } else {
            var sleek = rect
            sleek.size.width = 2.0
            super.drawInsertionPoint(in: sleek, color: currentTheme.accent.nsColor, turnedOn: flag)
        }
    }

    // MARK: - Mouse Interactions (Checkbox Click + Cmd-Click Link)

    public override func mouseDown(with event: NSEvent) {
        let localPoint = convert(event.locationInWindow, from: nil)

        // Interactive checkbox toggle!
        for item in checkboxHitRects {
            if item.rect.contains(localPoint) {
                toggleCheckbox(at: item.boxRange, currentlyChecked: item.isChecked)
                return
            }
        }

        super.mouseDown(with: event)
    }

    public override func clicked(onLink link: Any, at charIndex: Int) {
        let cmdPressed = NSApp.currentEvent?.modifierFlags.contains(.command) ?? false
        if cmdPressed || isReadingMode {
            if let urlString = link as? String, let url = URL(string: urlString) {
                NSWorkspace.shared.open(url)
                return
            } else if let url = link as? URL {
                NSWorkspace.shared.open(url)
                return
            }
        }
        // Otherwise place cursor cleanly for editing instead of jumping away
        setSelectedRange(NSRange(location: charIndex, length: 0))
    }

    private func toggleCheckbox(at boxRange: NSRange, currentlyChecked: Bool) {
        let replacement = currentlyChecked ? "[ ]" : "[x]"
        if shouldChangeText(in: boxRange, replacementString: replacement) {
            textStorage?.replaceCharacters(in: boxRange, with: replacement)
            didChangeText()
            onCheckboxToggled?(!currentlyChecked)
        }
    }

    // MARK: - Keyboard, Vim & Smart Markdown Editing

    public override func keyDown(with event: NSEvent) {
        let mods = event.modifierFlags.intersection(.deviceIndependentFlagsMask)

        // Allow Cmd shortcuts (Cmd+K, Cmd+N, Cmd+V, Cmd+C, Cmd+Z, etc.) to pass through to macOS / SwiftUI
        if mods.contains(.command) {
            super.keyDown(with: event)
            return
        }

        if vimEnabled {
            let isControl = mods.contains(.control)
            let isEscape = (event.keyCode == 53)
            let isReturn = (event.keyCode == 36 || event.keyCode == 76)
            let isBackspace = (event.keyCode == 51)
            let chars = isControl
                ? (event.charactersIgnoringModifiers ?? "")
                : (event.characters ?? "")

            let vimEvent = VimKeyEvent(
                characters: chars,
                isControl: isControl,
                isEscape: isEscape,
                isReturn: isReturn,
                isBackspace: isBackspace
            )

            let currentText = string
            let currentSel = selectedRange()
            let result = vimEngine.handleKey(vimEvent, text: currentText, selectedRange: currentSel)

            if result.handled {
                if result.action == .undo {
                    undoManager?.undo()
                    notifyVimState(commandLine: result.commandLine, pending: result.pendingKeys)
                    return
                }
                if result.action == .redo {
                    undoManager?.redo()
                    notifyVimState(commandLine: result.commandLine, pending: result.pendingKeys)
                    return
                }

                if result.text != currentText {
                    let fullRange = NSRange(location: 0, length: (currentText as NSString).length)
                    if shouldChangeText(in: fullRange, replacementString: result.text) {
                        textStorage?.replaceCharacters(in: fullRange, with: result.text)
                        didChangeText()
                    }
                }

                let clampedLoc = min(result.selectedRange.location, (string as NSString).length)
                let clampedLen = min(result.selectedRange.length, (string as NSString).length - clampedLoc)
                setSelectedRange(NSRange(location: clampedLoc, length: clampedLen))
                scrollRangeToVisible(NSRange(location: clampedLoc, length: clampedLen))

                notifyVimState(commandLine: result.commandLine, pending: result.pendingKeys)
                if result.action != .none {
                    onVimHostAction?(result.action)
                }
                reapplyMarkdownStyling()
                needsDisplay = true
                return
            }
        }

        // Smart Markdown list & checklist continuation on Enter in Insert mode
        if event.keyCode == 36 && (!vimEnabled || vimEngine.mode == .insert) {
            if handleSmartMarkdownReturn() {
                return
            }
        }

        super.keyDown(with: event)
    }

    private func handleSmartMarkdownReturn() -> Bool {
        let sel = selectedRange()
        guard sel.length == 0 else { return false }
        let ns = string as NSString
        let lineRange = ns.lineRange(for: NSRange(location: sel.location, length: 0))
        let lineText = ns.substring(with: lineRange).trimmingCharacters(in: .newlines)

        let indent = String(lineText.prefix(while: { $0 == " " || $0 == "\t" }))
        let rest = String(lineText.dropFirst(indent.count))

        let prefixes = ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ ", "> "]
        for prefix in prefixes {
            if rest.hasPrefix(prefix) {
                let remainder = String(rest.dropFirst(prefix.count)).trimmingCharacters(in: .whitespaces)
                if remainder.isEmpty {
                    // Empty list item -> exit list cleanly
                    let clearRange = NSRange(location: lineRange.location, length: sel.location - lineRange.location)
                    if shouldChangeText(in: clearRange, replacementString: "") {
                        textStorage?.replaceCharacters(in: clearRange, with: "")
                        didChangeText()
                    }
                    return true
                } else {
                    let nextPrefix = (prefix.hasPrefix("- [")) ? "- [ ] " : prefix
                    let insertion = "\n" + indent + nextPrefix
                    if shouldChangeText(in: sel, replacementString: insertion) {
                        textStorage?.replaceCharacters(in: sel, with: insertion)
                        didChangeText()
                    }
                    return true
                }
            }
        }
        return false
    }

    // MARK: - Paste & Drag-and-Drop Images

    public override func paste(_ sender: Any?) {
        let pb = NSPasteboard.general
        if let imageData = extractImageData(from: pb) {
            insertSavedImage(data: imageData.data, ext: imageData.ext)
            return
        }
        super.paste(sender)
    }

    public override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        let pb = sender.draggingPasteboard
        if let urls = pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] {
            let imageExts: Set<String> = ["png", "jpg", "jpeg", "webp", "gif", "heic", "tiff"]
            let imageURLs = urls.filter { imageExts.contains($0.pathExtension.lowercased()) }
            if !imageURLs.isEmpty {
                for url in imageURLs {
                    if let data = try? Data(contentsOf: url) {
                        insertSavedImage(data: data, ext: url.pathExtension.lowercased())
                    }
                }
                return true
            }
        }
        return super.performDragOperation(sender)
    }

    private func extractImageData(from pb: NSPasteboard) -> (data: Data, ext: String)? {
        // Prefer plain text if both string and rich data exist, unless it's strictly an image
        if pb.string(forType: .string) != nil && pb.data(forType: .png) == nil && pb.data(forType: .tiff) == nil {
            return nil
        }
        if let png = pb.data(forType: .png) {
            return (png, "png")
        }
        if let tiff = pb.data(forType: .tiff),
           let bitmap = NSBitmapImageRep(data: tiff),
           let png = bitmap.representation(using: .png, properties: [:]) {
            return (png, "png")
        }
        return nil
    }

    private func insertSavedImage(data: Data, ext: String) {
        onRequestSaveImage?(data, ext) { [weak self] relativePath in
            guard let self, let relativePath else { return }
            let markdown = "\n![image](\(relativePath))\n"
            let sel = self.selectedRange()
            if self.shouldChangeText(in: sel, replacementString: markdown) {
                self.textStorage?.replaceCharacters(in: sel, with: markdown)
                self.didChangeText()
            }
        }
    }

    // MARK: - Change Notifications

    public override func didChangeText() {
        super.didChangeText()
        guard !isApplyingAttributes else { return }
        reapplyMarkdownStyling()
        onTextChanged?(string)
    }

    public override func setSelectedRange(_ charRange: NSRange, affinity: NSSelectionAffinity, stillSelecting stillSelectingFlag: Bool) {
        super.setSelectedRange(charRange, affinity: affinity, stillSelecting: stillSelectingFlag)
        guard !isApplyingAttributes else { return }
        let nextLine = parsedDocument.lineIndex(at: charRange.location)
        if nextLine != lastStyledLineIndex {
            reapplyMarkdownStyling()
        }
        needsDisplay = true
    }

    private func notifyVimState(commandLine: String? = nil, pending: String = "") {
        onVimStateChanged?(vimEngine.mode, commandLine, pending)
    }
}
