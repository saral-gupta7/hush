import Foundation

/// Pure-Swift native Vim modal editing engine with Neovim keymap compatibility.
public final class VimEngine {
    public private(set) var mode: VimMode = .normal
    public var config: VimConfig

    public private(set) var pendingKeys: String = ""
    public private(set) var commandBuffer: String = ""
    public private(set) var isSearchPrompt: Bool = false
    public private(set) var yankRegister: String = ""
    public private(set) var yankIsLinewise: Bool = false
    public private(set) var lastSearchQuery: String = ""

    private var countString: String = ""
    private var pendingOperator: Character?
    private var awaitingCharFor: Character?        // f, F, t, T, r
    private var awaitingTextObjectPrefix: Character? // i, a
    private var lastFindChar: (op: Character, target: Character)?
    private var visualAnchor: Int = 0
    private var lastInsertChar: Character?
    private var lastInsertTimestamp: Date?
    private var useBlackHoleRegister: Bool = false
    private var awaitingRegisterName: Bool = false

    public init(config: VimConfig = .default) {
        self.config = config
    }

    public func reset(to newMode: VimMode = .normal) {
        mode = newMode
        clearPending()
        commandBuffer = ""
        isSearchPrompt = false
        lastInsertChar = nil
        lastInsertTimestamp = nil
    }

    private func clearPending() {
        pendingKeys = ""
        countString = ""
        pendingOperator = nil
        awaitingCharFor = nil
        awaitingTextObjectPrefix = nil
        useBlackHoleRegister = false
        awaitingRegisterName = false
    }

    public func handleKey(
        _ event: VimKeyEvent,
        text: String,
        selectedRange: NSRange,
        now: Date = Date()
    ) -> VimStepResult {
        switch mode {
        case .insert:
            return handleInsertMode(event, text: text, selectedRange: selectedRange, now: now)
        case .command:
            return handleCommandMode(event, text: text, selectedRange: selectedRange)
        case .normal:
            return handleNormalMode(event, text: text, selectedRange: selectedRange)
        case .visual, .visualLine:
            return handleVisualMode(event, text: text, selectedRange: selectedRange)
        }
    }

    // MARK: - Insert Mode

    private func handleInsertMode(
        _ event: VimKeyEvent,
        text: String,
        selectedRange: NSRange,
        now: Date
    ) -> VimStepResult {
        // Esc or Ctrl-[ or Ctrl-C exits Insert mode
        if event.isEscape || (event.isControl && (event.characters == "[" || event.characters == "c")) {
            lastInsertChar = nil
            lastInsertTimestamp = nil
            mode = .normal
            let newLoc = max(0, selectedRange.location - (isAtLineStart(text, loc: selectedRange.location) ? 0 : 1))
            return VimStepResult(
                handled: true,
                text: text,
                selectedRange: NSRange(location: newLoc, length: 0),
                mode: .normal
            )
        }

        // Ctrl-r " inserts yank register in insert mode (supports Neovim remaps like '"_ci"<C-r>"<Esc>')
        if event.isControl && event.characters == "r" {
            awaitingRegisterName = true
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .insert)
        }
        if awaitingRegisterName {
            awaitingRegisterName = false
            if event.characters == "\"" || event.characters == "+" || event.characters == "*" {
                let ns = text as NSString
                let clamped = clampRange(selectedRange, length: ns.length)
                let updated = ns.replacingCharacters(in: clamped, with: yankRegister)
                let nextLoc = clamped.location + (yankRegister as NSString).length
                return VimStepResult(
                    handled: true,
                    text: updated,
                    selectedRange: NSRange(location: nextLoc, length: 0),
                    mode: .insert
                )
            }
        }

        // Check two-character insert escape sequences from Neovim config (e.g. "jk" -> <Esc>)
        if !event.isControl && !event.isBackspace && !event.isReturn && event.characters.count == 1,
           let incoming = event.characters.first {
            if let prev = lastInsertChar,
               let prevTime = lastInsertTimestamp,
               now.timeIntervalSince(prevTime) * 1000.0 <= Double(config.timeoutMilliseconds) {
                let pair = String([prev, incoming])
                if config.insertEscapeSequences.contains(pair) {
                    lastInsertChar = nil
                    lastInsertTimestamp = nil
                    let ns = text as NSString
                    var updated = text
                    var loc = selectedRange.location
                    if loc > 0 && loc <= ns.length {
                        let deleteRange = NSRange(location: loc - 1, length: 1)
                        if ns.substring(with: deleteRange) == String(prev) {
                            updated = ns.replacingCharacters(in: deleteRange, with: "")
                            loc -= 1
                        }
                    }
                    mode = .normal
                    let normalLoc = max(0, loc - (isAtLineStart(updated, loc: loc) ? 0 : 1))
                    return VimStepResult(
                        handled: true,
                        text: updated,
                        selectedRange: NSRange(location: normalLoc, length: 0),
                        mode: .normal
                    )
                }
            }

            // Remember if this character can start an escape sequence
            if config.insertEscapeSequences.contains(where: { $0.first == incoming }) {
                lastInsertChar = incoming
                lastInsertTimestamp = now
            } else {
                lastInsertChar = nil
                lastInsertTimestamp = nil
            }
        } else {
            lastInsertChar = nil
            lastInsertTimestamp = nil
        }

        // Let NSTextView handle normal insert typing natively
        return VimStepResult(handled: false, text: text, selectedRange: selectedRange, mode: .insert)
    }

    // MARK: - Command & Search Prompt Mode

    private func handleCommandMode(
        _ event: VimKeyEvent,
        text: String,
        selectedRange: NSRange
    ) -> VimStepResult {
        if event.isEscape || (event.isControl && event.characters == "c") {
            mode = .normal
            commandBuffer = ""
            isSearchPrompt = false
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal)
        }

        if event.isBackspace {
            if commandBuffer.isEmpty {
                mode = .normal
                isSearchPrompt = false
                return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal)
            }
            commandBuffer.removeLast()
            return VimStepResult(
                handled: true,
                text: text,
                selectedRange: selectedRange,
                mode: .command,
                commandLine: (isSearchPrompt ? "/" : ":") + commandBuffer
            )
        }

        if event.isReturn {
            let cmd = commandBuffer.trimmingCharacters(in: .whitespaces)
            let wasSearch = isSearchPrompt
            commandBuffer = ""
            isSearchPrompt = false
            mode = .normal

            if wasSearch {
                lastSearchQuery = cmd
                let nextLoc = findNextOccurrence(of: cmd, in: text, from: selectedRange.location + 1, backwards: false)
                return VimStepResult(
                    handled: true,
                    text: text,
                    selectedRange: NSRange(location: nextLoc ?? selectedRange.location, length: 0),
                    mode: .normal,
                    action: nextLoc == nil ? .showToast("Pattern not found: \(cmd)") : .none
                )
            }

            return executeExCommand(cmd, text: text, selectedRange: selectedRange)
        }

        if !event.isControl && !event.characters.isEmpty {
            commandBuffer += event.characters
        }

        return VimStepResult(
            handled: true,
            text: text,
            selectedRange: selectedRange,
            mode: .command,
            commandLine: (isSearchPrompt ? "/" : ":") + commandBuffer
        )
    }

    private func executeExCommand(_ raw: String, text: String, selectedRange: NSRange) -> VimStepResult {
        let parts = raw.split(separator: " ", maxSplits: 1).map(String.init)
        guard let verb = parts.first else {
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal)
        }
        let arg = parts.count > 1 ? parts[1].trimmingCharacters(in: .whitespaces) : ""

        switch verb {
        case "w", "write":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .save)
        case "read", "reading", "mr":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .toggleReadingMode)
        case "theme", "colorscheme", "colo":
            if arg.isEmpty {
                return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .openThemePicker)
            }
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .selectTheme(arg))
        case "new", "enew":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .newNote)
        case "noh", "nohlsearch":
            lastSearchQuery = ""
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal)
        default:
            if let lineNum = Int(verb), lineNum > 0 {
                let loc = locationForLine(lineNum - 1, in: text)
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            return VimStepResult(
                handled: true,
                text: text,
                selectedRange: selectedRange,
                mode: .normal,
                action: .showToast("Unknown command :\(raw)")
            )
        }
    }

    // MARK: - Normal Mode

    private func handleNormalMode(
        _ event: VimKeyEvent,
        text: String,
        selectedRange: NSRange
    ) -> VimStepResult {
        if event.isEscape || (event.isControl && event.characters == "c") {
            clearPending()
            return VimStepResult(
                handled: true,
                text: text,
                selectedRange: NSRange(location: selectedRange.location, length: 0),
                mode: .normal
            )
        }

        // Ctrl+R -> Redo
        if event.isControl && event.characters == "r" {
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, action: .redo)
        }

        // Ctrl+D / Ctrl+U -> half-page down/up
        if event.isControl && (event.characters == "d" || event.characters == "u") {
            clearPending()
            let delta = event.characters == "d" ? 12 : -12
            let newLoc = moveVertically(by: delta, in: text, from: selectedRange.location)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: newLoc, length: 0), mode: .normal)
        }

        guard let ch = event.characters.first, event.characters.count == 1 else {
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, pendingKeys: pendingKeys)
        }

        let ns = text as NSString
        let loc = min(max(0, selectedRange.location), ns.length)

        // 1. Register prefix ("_)
        if awaitingRegisterName {
            awaitingRegisterName = false
            if ch == "_" {
                useBlackHoleRegister = true
            }
            pendingKeys.append(ch)
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal, pendingKeys: pendingKeys)
        }

        // 2. Character-argument motions / replace (f, F, t, T, r)
        if let waitOp = awaitingCharFor {
            awaitingCharFor = nil
            if waitOp == "r" {
                clearPending()
                guard loc < ns.length else {
                    return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: .normal)
                }
                let updated = ns.replacingCharacters(in: NSRange(location: loc, length: 1), with: String(ch))
                return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            } else {
                lastFindChar = (waitOp, ch)
                let targetLoc = findCharOnLine(op: waitOp, target: ch, in: text, from: loc)
                return completeMotion(from: loc, to: targetLoc, inclusive: waitOp == "f" || waitOp == "t", text: text)
            }
        }

        // 3. Text object second char (iw, aw, i", a", i(, a(, etc.)
        if let prefix = awaitingTextObjectPrefix, let op = pendingOperator {
            awaitingTextObjectPrefix = nil
            let inner = (prefix == "i")
            if let objRange = resolveTextObject(ch, inner: inner, in: text, at: loc) {
                return applyOperator(op, to: objRange, linewise: false, text: text)
            }
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
        }

        // 4. Check custom Neovim normal-mode remaps (when no count/operator/black-hole is active, or matching sequence)
        if pendingOperator == nil && !useBlackHoleRegister && countString.isEmpty {
            let candidate = pendingKeys + String(ch)
            if let mappedRHS = config.normalRemaps[candidate] {
                clearPending()
                return executeMappedRHS(mappedRHS, text: text, selectedRange: NSRange(location: loc, length: 0))
            }
            if config.normalRemaps.keys.contains(where: { $0.hasPrefix(candidate) && $0 != candidate }) {
                pendingKeys = candidate
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
            }
        }

        // If pendingKeys was only waiting on a remap that didn't match, reset and process key cleanly
        if !pendingKeys.isEmpty && pendingOperator == nil && pendingKeys != "g" && !useBlackHoleRegister {
            pendingKeys = ""
        }

        // 5. Numeric count prefixes (1-9, or 0 if count already started)
        if ch.isNumber && (ch != "0" || !countString.isEmpty) && pendingKeys != "g" {
            countString.append(ch)
            pendingKeys.append(ch)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
        }

        let count = max(1, Int(countString) ?? 1)

        // 6. Register selection starter
        if ch == "\"" && pendingOperator == nil {
            awaitingRegisterName = true
            pendingKeys.append(ch)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
        }

        // 7. Pending "g" prefix (gg)
        if pendingKeys.hasSuffix("g") {
            if ch == "g" {
                let target = countString.isEmpty ? 0 : locationForLine(count - 1, in: text)
                return completeMotion(from: loc, to: target, inclusive: true, text: text)
            }
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
        }

        // 8. Operator-pending text object prefix (i / a)
        if let op = pendingOperator {
            if ch == "i" || ch == "a" {
                awaitingTextObjectPrefix = ch
                pendingKeys.append(ch)
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
            }
            // Doubled operator: dd, cc, yy, >>, <<
            if ch == op {
                let lineRange = multiLineRange(startingAt: loc, count: count, in: text)
                return applyOperator(op, to: lineRange, linewise: true, text: text)
            }
        }

        // 9. Motions & commands
        switch ch {
        case "g":
            pendingKeys.append("g")
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)

        case "h":
            let target = moveHorizontally(by: -count, in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "l":
            let target = moveHorizontally(by: count, in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "j":
            let target = moveVertically(by: count, in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: true, text: text)
        case "k":
            let target = moveVertically(by: -count, in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: true, text: text)
        case "0":
            let target = lineStartLocation(in: text, at: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "^":
            let target = firstNonWhitespaceOnLine(in: text, at: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "$":
            let target = lineEndLocation(in: text, at: loc)
            return completeMotion(from: loc, to: target, inclusive: true, text: text)
        case "G":
            let target = countString.isEmpty ? max(0, ns.length - 1) : locationForLine(count - 1, in: text)
            return completeMotion(from: loc, to: target, inclusive: true, text: text)
        case "w", "W":
            var target = loc
            for _ in 0..<count { target = nextWordStart(in: text, from: target, bigWord: ch == "W") }
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "b", "B":
            var target = loc
            for _ in 0..<count { target = prevWordStart(in: text, from: target, bigWord: ch == "B") }
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "e", "E":
            var target = loc
            for _ in 0..<count { target = nextWordEnd(in: text, from: target, bigWord: ch == "E") }
            return completeMotion(from: loc, to: target, inclusive: true, text: text)
        case "{":
            let target = prevParagraph(in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "}":
            let target = nextParagraph(in: text, from: loc)
            return completeMotion(from: loc, to: target, inclusive: false, text: text)
        case "f", "F", "t", "T":
            awaitingCharFor = ch
            pendingKeys.append(ch)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
        case ";", ",":
            if let last = lastFindChar {
                let op: Character = (ch == ";") ? last.op : invertFindOp(last.op)
                let target = findCharOnLine(op: op, target: last.target, in: text, from: loc)
                return completeMotion(from: loc, to: target, inclusive: op == "f" || op == "t", text: text)
            }
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)

        // Operators
        case "d", "c", "y", ">", "<":
            pendingOperator = ch
            pendingKeys.append(ch)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)

        // Insert mode entries
        case "i":
            clearPending()
            mode = .insert
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .insert)
        case "a":
            clearPending()
            mode = .insert
            let lineEnd = lineEndLocation(in: text, at: loc)
            let insertLoc = min(ns.length, loc < lineEnd ? loc + 1 : loc)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: insertLoc, length: 0), mode: .insert)
        case "I":
            clearPending()
            mode = .insert
            let target = firstNonWhitespaceOnLine(in: text, at: loc)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: target, length: 0), mode: .insert)
        case "A":
            clearPending()
            mode = .insert
            let target = lineEndLocation(in: text, at: loc)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: target, length: 0), mode: .insert)
        case "o":
            clearPending()
            mode = .insert
            let lineEnd = lineEndLocation(in: text, at: loc)
            let updated = ns.replacingCharacters(in: NSRange(location: lineEnd, length: 0), with: "\n")
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: lineEnd + 1, length: 0), mode: .insert)
        case "O":
            clearPending()
            mode = .insert
            let start = lineStartLocation(in: text, at: loc)
            let updated = ns.replacingCharacters(in: NSRange(location: start, length: 0), with: "\n")
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: start, length: 0), mode: .insert)

        // Single-key edits
        case "x":
            clearPending()
            let end = lineEndLocation(in: text, at: loc)
            let delLen = min(count, max(0, end - loc))
            guard delLen > 0 else {
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            let r = NSRange(location: loc, length: delLen)
            yankRegister = ns.substring(with: r)
            yankIsLinewise = false
            let updated = ns.replacingCharacters(in: r, with: "")
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: min(loc, max(0, (updated as NSString).length - 1)), length: 0), mode: .normal)
        case "X":
            clearPending()
            let start = lineStartLocation(in: text, at: loc)
            let delLen = min(count, loc - start)
            guard delLen > 0 else {
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            let r = NSRange(location: loc - delLen, length: delLen)
            let updated = ns.replacingCharacters(in: r, with: "")
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: r.location, length: 0), mode: .normal)
        case "r":
            awaitingCharFor = "r"
            pendingKeys.append("r")
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, pendingKeys: pendingKeys)
        case "D":
            let end = lineEndLocation(in: text, at: loc)
            return applyOperator("d", to: NSRange(location: loc, length: max(0, end - loc)), linewise: false, text: text)
        case "C":
            let end = lineEndLocation(in: text, at: loc)
            return applyOperator("c", to: NSRange(location: loc, length: max(0, end - loc)), linewise: false, text: text)
        case "Y":
            let range = multiLineRange(startingAt: loc, count: count, in: text)
            return applyOperator("y", to: range, linewise: true, text: text)
        case "s":
            let end = lineEndLocation(in: text, at: loc)
            let len = min(count, max(0, end - loc))
            return applyOperator("c", to: NSRange(location: loc, length: len), linewise: false, text: text)
        case "S":
            let lineRange = NSRange(location: lineStartLocation(in: text, at: loc), length: lineEndLocation(in: text, at: loc) - lineStartLocation(in: text, at: loc))
            return applyOperator("c", to: lineRange, linewise: false, text: text)
        case "p", "P":
            clearPending()
            guard !yankRegister.isEmpty else {
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            if yankIsLinewise {
                let insertPos = (ch == "p") ? min(ns.length, ns.lineRange(for: NSRange(location: loc, length: 0)).upperBound) : lineStartLocation(in: text, at: loc)
                let needsLeadingNewline = (ch == "p" && insertPos == ns.length && !text.hasSuffix("\n") && !text.isEmpty)
                let payload = (needsLeadingNewline ? "\n" : "") + (yankRegister.hasSuffix("\n") ? yankRegister : yankRegister + "\n")
                let updated = ns.replacingCharacters(in: NSRange(location: insertPos, length: 0), with: payload)
                let newLoc = insertPos + (needsLeadingNewline ? 1 : 0)
                return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: newLoc, length: 0), mode: .normal)
            } else {
                let insertPos = (ch == "p") ? min(ns.length, loc < lineEndLocation(in: text, at: loc) ? loc + 1 : loc) : loc
                let updated = ns.replacingCharacters(in: NSRange(location: insertPos, length: 0), with: yankRegister)
                let finalLoc = max(insertPos, insertPos + (yankRegister as NSString).length - 1)
                return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: finalLoc, length: 0), mode: .normal)
            }
        case "J":
            clearPending()
            let lineR = ns.lineRange(for: NSRange(location: loc, length: 0))
            guard lineR.upperBound < ns.length else {
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            let nextLineStart = lineR.upperBound
            let nextFirstNonWS = firstNonWhitespaceOnLine(in: text, at: nextLineStart)
            let replaceRange = NSRange(location: lineEndLocation(in: text, at: loc), length: nextFirstNonWS - lineEndLocation(in: text, at: loc))
            let updated = ns.replacingCharacters(in: replaceRange, with: " ")
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: replaceRange.location, length: 0), mode: .normal)

        // Undo
        case "u":
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal, action: .undo)

        // Visual modes
        case "v":
            clearPending()
            mode = .visual
            visualAnchor = loc
            let len = loc < ns.length ? 1 : 0
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: len), mode: .visual)
        case "V":
            clearPending()
            mode = .visualLine
            visualAnchor = loc
            let lineR = ns.lineRange(for: NSRange(location: loc, length: 0))
            return VimStepResult(handled: true, text: text, selectedRange: lineR, mode: .visualLine)

        // Command & Search modes
        case ":":
            clearPending()
            mode = .command
            commandBuffer = ""
            isSearchPrompt = false
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .command, commandLine: ":")
        case "/":
            clearPending()
            mode = .command
            commandBuffer = ""
            isSearchPrompt = true
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .command, commandLine: "/")
        case "n", "N":
            clearPending()
            guard !lastSearchQuery.isEmpty else {
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
            }
            let backwards = (ch == "N")
            let from = backwards ? max(0, loc - 1) : min(ns.length, loc + 1)
            let found = findNextOccurrence(of: lastSearchQuery, in: text, from: from, backwards: backwards)
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: found ?? loc, length: 0), mode: .normal)
        case "*":
            clearPending()
            if let wordRange = resolveTextObject("w", inner: true, in: text, at: loc) {
                let word = ns.substring(with: wordRange)
                lastSearchQuery = word
                let found = findNextOccurrence(of: word, in: text, from: wordRange.upperBound, backwards: false)
                return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: found ?? loc, length: 0), mode: .normal)
            }
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)

        default:
            clearPending()
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: loc, length: 0), mode: .normal)
        }
    }

    // MARK: - Visual Mode

    private func handleVisualMode(
        _ event: VimKeyEvent,
        text: String,
        selectedRange: NSRange
    ) -> VimStepResult {
        let ns = text as NSString
        if event.isEscape || (event.isControl && event.characters == "c") {
            clearPending()
            mode = .normal
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: selectedRange.location, length: 0), mode: .normal)
        }

        guard let ch = event.characters.first, event.characters.count == 1 else {
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode)
        }

        let activeCursor = (selectedRange.location == visualAnchor)
            ? max(visualAnchor, selectedRange.upperBound - (selectedRange.length > 0 ? 1 : 0))
            : selectedRange.location

        switch ch {
        case "v" where mode == .visual, "V" where mode == .visualLine:
            mode = .normal
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: activeCursor, length: 0), mode: .normal)
        case "d", "x":
            mode = .normal
            return applyOperator("d", to: selectedRange, linewise: mode == .visualLine, text: text)
        case "c":
            mode = .normal
            return applyOperator("c", to: selectedRange, linewise: false, text: text)
        case "y":
            let isLine = (mode == .visualLine)
            mode = .normal
            return applyOperator("y", to: selectedRange, linewise: isLine, text: text)
        case ">", "<":
            let op = ch
            mode = .normal
            return applyOperator(op, to: selectedRange, linewise: true, text: text)
        default:
            // Extend selection via motion
            let nextLoc: Int
            switch ch {
            case "h": nextLoc = moveHorizontally(by: -1, in: text, from: activeCursor)
            case "l": nextLoc = moveHorizontally(by: 1, in: text, from: activeCursor)
            case "j": nextLoc = moveVertically(by: 1, in: text, from: activeCursor)
            case "k": nextLoc = moveVertically(by: -1, in: text, from: activeCursor)
            case "w": nextLoc = nextWordStart(in: text, from: activeCursor, bigWord: false)
            case "b": nextLoc = prevWordStart(in: text, from: activeCursor, bigWord: false)
            case "e": nextLoc = nextWordEnd(in: text, from: activeCursor, bigWord: false)
            case "0": nextLoc = lineStartLocation(in: text, at: activeCursor)
            case "^": nextLoc = firstNonWhitespaceOnLine(in: text, at: activeCursor)
            case "$": nextLoc = lineEndLocation(in: text, at: activeCursor)
            case "G": nextLoc = max(0, ns.length - 1)
            default: return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode)
            }

            let start = min(visualAnchor, nextLoc)
            let end = max(visualAnchor, nextLoc)
            let updatedRange: NSRange
            if mode == .visualLine {
                let startLine = ns.lineRange(for: NSRange(location: start, length: 0))
                let endLine = ns.lineRange(for: NSRange(location: end, length: 0))
                updatedRange = NSRange(location: startLine.location, length: endLine.upperBound - startLine.location)
            } else {
                let len = min(ns.length - start, (end - start) + 1)
                updatedRange = NSRange(location: start, length: max(0, len))
            }
            return VimStepResult(handled: true, text: text, selectedRange: updatedRange, mode: mode)
        }
    }

    // MARK: - Mapped RHS Macro Runner

    private func executeMappedRHS(_ rhs: String, text: String, selectedRange: NSRange) -> VimStepResult {
        switch rhs {
        case "<HushToggleReadingMode>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .toggleReadingMode)
        case "<HushQuickSwitcher>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .openQuickSwitcher)
        case "<HushThemePicker>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .openThemePicker)
        case "<HushNewNote>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .newNote)
        case "<HushToggleSidebar>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .toggleSidebar)
        case "<HushSave>":
            return VimStepResult(handled: true, text: text, selectedRange: selectedRange, mode: mode, action: .save)
        default:
            // Tokenize Vim key notation like '"_ci"<C-r>"<Esc>' or 'yiw'
            let tokens = tokenizeKeyNotation(rhs)
            var currentText = text
            var currentRange = selectedRange
            var lastAction: VimHostAction = .none

            for token in tokens {
                let result = handleKey(token, text: currentText, selectedRange: currentRange)
                if !result.handled && mode == .insert && !token.characters.isEmpty {
                    let ns = currentText as NSString
                    let clamped = clampRange(currentRange, length: ns.length)
                    currentText = ns.replacingCharacters(in: clamped, with: token.characters)
                    currentRange = NSRange(location: clamped.location + (token.characters as NSString).length, length: 0)
                } else {
                    currentText = result.text
                    currentRange = result.selectedRange
                }
                if result.action != .none {
                    lastAction = result.action
                }
            }

            return VimStepResult(
                handled: true,
                text: currentText,
                selectedRange: currentRange,
                mode: mode,
                action: lastAction
            )
        }
    }

    private func tokenizeKeyNotation(_ sequence: String) -> [VimKeyEvent] {
        var events: [VimKeyEvent] = []
        var idx = sequence.startIndex

        while idx < sequence.endIndex {
            if sequence[idx] == "<",
               let closeIdx = sequence[idx...].firstIndex(of: ">") {
                let token = String(sequence[sequence.index(after: idx)..<closeIdx]).lowercased()
                if token == "esc" {
                    events.append(VimKeyEvent(characters: "", isEscape: true))
                } else if token == "cr" || token == "enter" || token == "return" {
                    events.append(VimKeyEvent(characters: "\n", isReturn: true))
                } else if token == "bs" {
                    events.append(VimKeyEvent(characters: "", isBackspace: true))
                } else if token == "space" {
                    events.append(VimKeyEvent(characters: " "))
                } else if token.hasPrefix("c-") && token.count == 3 {
                    let ctrlChar = String(token.last!)
                    events.append(VimKeyEvent(characters: ctrlChar, isControl: true))
                }
                idx = sequence.index(after: closeIdx)
            } else {
                events.append(VimKeyEvent(characters: String(sequence[idx])))
                idx = sequence.index(after: idx)
            }
        }
        return events
    }

    // MARK: - Operators & Motions

    private func completeMotion(from start: Int, to target: Int, inclusive: Bool, text: String) -> VimStepResult {
        let ns = text as NSString
        guard let op = pendingOperator else {
            clearPending()
            let clamped = min(max(0, target), max(0, ns.length))
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: clamped, length: 0), mode: .normal)
        }

        let lo = min(start, target)
        let hi = max(start, target)
        let len = min(ns.length - lo, (hi - lo) + (inclusive && hi < ns.length ? 1 : 0))
        return applyOperator(op, to: NSRange(location: lo, length: max(0, len)), linewise: false, text: text)
    }

    private func applyOperator(_ op: Character, to range: NSRange, linewise: Bool, text: String) -> VimStepResult {
        let ns = text as NSString
        let clamped = clampRange(range, length: ns.length)
        let isBlackHole = useBlackHoleRegister
        clearPending()

        switch op {
        case "y":
            if !isBlackHole {
                yankRegister = ns.substring(with: clamped)
                yankIsLinewise = linewise
            }
            return VimStepResult(
                handled: true,
                text: text,
                selectedRange: NSRange(location: clamped.location, length: 0),
                mode: .normal,
                action: .showToast(linewise ? "Yanked line" : "Yanked")
            )

        case "d":
            if !isBlackHole {
                yankRegister = ns.substring(with: clamped)
                yankIsLinewise = linewise
            }
            let updated = ns.replacingCharacters(in: clamped, with: "")
            let newLoc = min(clamped.location, max(0, (updated as NSString).length - 1))
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: max(0, newLoc), length: 0), mode: .normal)

        case "c":
            if !isBlackHole {
                yankRegister = ns.substring(with: clamped)
                yankIsLinewise = linewise
            }
            var replaceRange = clamped
            if linewise && replaceRange.length > 0 && ns.substring(with: replaceRange).hasSuffix("\n") {
                replaceRange.length -= 1
            }
            let updated = ns.replacingCharacters(in: replaceRange, with: "")
            mode = .insert
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: replaceRange.location, length: 0), mode: .insert)

        case ">", "<":
            let selectedText = ns.substring(with: clamped)
            let indent = "  "
            let lines = selectedText.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
            let transformed = lines.map { line -> String in
                if line.isEmpty { return line }
                if op == ">" {
                    return indent + line
                } else if line.hasPrefix(indent) {
                    return String(line.dropFirst(indent.count))
                } else if line.hasPrefix("\t") || line.hasPrefix(" ") {
                    return String(line.dropFirst())
                }
                return line
            }.joined(separator: "\n")
            let updated = ns.replacingCharacters(in: clamped, with: transformed)
            return VimStepResult(handled: true, text: updated, selectedRange: NSRange(location: clamped.location, length: 0), mode: .normal)

        default:
            return VimStepResult(handled: true, text: text, selectedRange: NSRange(location: clamped.location, length: 0), mode: .normal)
        }
    }

    // MARK: - Text Objects

    private func resolveTextObject(_ ch: Character, inner: Bool, in text: String, at loc: Int) -> NSRange? {
        let ns = text as NSString
        guard ns.length > 0 else { return nil }
        let safeLoc = min(loc, ns.length - 1)

        if ch == "w" {
            let isWordChar: (unichar) -> Bool = { c in
                guard let scalar = UnicodeScalar(c) else { return false }
                return CharacterSet.alphanumerics.contains(scalar) || scalar == "_"
            }
            let currentIsWord = isWordChar(ns.character(at: safeLoc))
            var start = safeLoc
            while start > 0 && isWordChar(ns.character(at: start - 1)) == currentIsWord {
                start -= 1
            }
            var end = safeLoc + 1
            while end < ns.length && isWordChar(ns.character(at: end)) == currentIsWord {
                end += 1
            }
            if !inner && end < ns.length && ns.character(at: end) == 32 {
                end += 1
            }
            return NSRange(location: start, length: end - start)
        }

        // Quote pairs on current line: ", ', `
        if ch == "\"" || ch == "'" || ch == "`" {
            let quoteCode = ch.utf16.first!
            let lineR = ns.lineRange(for: NSRange(location: safeLoc, length: 0))
            var positions: [Int] = []
            for i in lineR.location..<lineR.upperBound where ns.character(at: i) == quoteCode {
                positions.append(i)
            }
            // Find enclosing pair or next pair on the line
            var idx = 0
            while idx + 1 < positions.count {
                let open = positions[idx]
                let close = positions[idx + 1]
                if (safeLoc >= open && safeLoc <= close) || open >= safeLoc {
                    return inner
                        ? NSRange(location: open + 1, length: max(0, close - open - 1))
                        : NSRange(location: open, length: (close - open) + 1)
                }
                idx += 2
            }
            return nil
        }

        // Delimiter pairs: (), [], {}
        let pairs: [Character: (unichar, unichar)] = [
            "(": (40, 41), ")": (40, 41), "b": (40, 41),
            "[": (91, 93), "]": (91, 93),
            "{": (123, 125), "}": (123, 125), "B": (123, 125)
        ]
        if let (openCode, closeCode) = pairs[ch] {
            var depth = 0
            var openPos: Int?
            for i in stride(from: safeLoc, through: 0, by: -1) {
                let c = ns.character(at: i)
                if c == closeCode && i != safeLoc { depth += 1 }
                else if c == openCode {
                    if depth == 0 { openPos = i; break }
                    depth -= 1
                }
            }
            guard let start = openPos else { return nil }
            depth = 0
            var closePos: Int?
            for i in (start + 1)..<ns.length {
                let c = ns.character(at: i)
                if c == openCode { depth += 1 }
                else if c == closeCode {
                    if depth == 0 { closePos = i; break }
                    depth -= 1
                }
            }
            guard let end = closePos else { return nil }
            return inner
                ? NSRange(location: start + 1, length: max(0, end - start - 1))
                : NSRange(location: start, length: (end - start) + 1)
        }

        return nil
    }

    // MARK: - Navigation Helpers

    private func clampRange(_ range: NSRange, length: Int) -> NSRange {
        let loc = min(max(0, range.location), length)
        let len = min(max(0, range.length), length - loc)
        return NSRange(location: loc, length: len)
    }

    private func isAtLineStart(_ text: String, loc: Int) -> Bool {
        loc == lineStartLocation(in: text, at: loc)
    }

    private func lineStartLocation(in text: String, at loc: Int) -> Int {
        let ns = text as NSString
        guard ns.length > 0 else { return 0 }
        let safe = min(max(0, loc), ns.length)
        if safe == ns.length && text.hasSuffix("\n") { return ns.length }
        return ns.lineRange(for: NSRange(location: min(safe, ns.length - 1), length: 0)).location
    }

    private func lineEndLocation(in text: String, at loc: Int) -> Int {
        let ns = text as NSString
        guard ns.length > 0 else { return 0 }
        let safe = min(max(0, loc), ns.length)
        if safe == ns.length && text.hasSuffix("\n") { return ns.length }
        let r = ns.lineRange(for: NSRange(location: min(safe, ns.length - 1), length: 0))
        var end = r.upperBound
        while end > r.location {
            let c = ns.character(at: end - 1)
            if c == 10 || c == 13 { end -= 1 } else { break }
        }
        return end
    }

    private func firstNonWhitespaceOnLine(in text: String, at loc: Int) -> Int {
        let ns = text as NSString
        let start = lineStartLocation(in: text, at: loc)
        let end = lineEndLocation(in: text, at: loc)
        var i = start
        while i < end {
            let c = ns.character(at: i)
            if c != 32 && c != 9 { return i }
            i += 1
        }
        return start
    }

    private func moveHorizontally(by delta: Int, in text: String, from loc: Int) -> Int {
        let start = lineStartLocation(in: text, at: loc)
        let end = lineEndLocation(in: text, at: loc)
        let maxPos = max(start, end - (pendingOperator == nil ? 1 : 0))
        return min(maxPos, max(start, loc + delta))
    }

    private func moveVertically(by delta: Int, in text: String, from loc: Int) -> Int {
        let ns = text as NSString
        guard ns.length > 0 else { return 0 }
        let currentStart = lineStartLocation(in: text, at: loc)
        let col = loc - currentStart

        var targetStart = currentStart
        if delta > 0 {
            for _ in 0..<delta {
                let r = ns.lineRange(for: NSRange(location: min(targetStart, max(0, ns.length - 1)), length: 0))
                if r.upperBound < ns.length {
                    targetStart = r.upperBound
                } else {
                    break
                }
            }
        } else if delta < 0 {
            for _ in 0..<(-delta) {
                if targetStart == 0 { break }
                let prevRange = ns.lineRange(for: NSRange(location: targetStart - 1, length: 0))
                targetStart = prevRange.location
            }
        }

        let targetEnd = lineEndLocation(in: text, at: targetStart)
        let maxCol = max(0, (targetEnd - targetStart) - (pendingOperator == nil ? 1 : 0))
        return targetStart + min(col, maxCol)
    }

    private func locationForLine(_ zeroBasedLine: Int, in text: String) -> Int {
        let ns = text as NSString
        var loc = 0
        var line = 0
        while line < zeroBasedLine && loc < ns.length {
            let r = ns.lineRange(for: NSRange(location: loc, length: 0))
            if r.upperBound >= ns.length { break }
            loc = r.upperBound
            line += 1
        }
        return loc
    }

    private func multiLineRange(startingAt loc: Int, count: Int, in text: String) -> NSRange {
        let ns = text as NSString
        guard ns.length > 0 else { return NSRange(location: 0, length: 0) }
        let start = lineStartLocation(in: text, at: loc)
        var end = start
        var remaining = count
        while remaining > 0 && end < ns.length {
            let r = ns.lineRange(for: NSRange(location: end, length: 0))
            end = r.upperBound
            remaining -= 1
        }
        return NSRange(location: start, length: end - start)
    }

    private func nextWordStart(in text: String, from loc: Int, bigWord: Bool) -> Int {
        let ns = text as NSString
        guard loc < ns.length else { return loc }
        var i = loc
        let startClass = charClass(ns.character(at: i), bigWord: bigWord)
        while i < ns.length && charClass(ns.character(at: i), bigWord: bigWord) == startClass && startClass != 0 {
            i += 1
        }
        while i < ns.length && charClass(ns.character(at: i), bigWord: bigWord) == 0 {
            i += 1
        }
        return min(i, max(0, ns.length - 1))
    }

    private func prevWordStart(in text: String, from loc: Int, bigWord: Bool) -> Int {
        let ns = text as NSString
        guard loc > 0 else { return 0 }
        var i = loc - 1
        while i > 0 && charClass(ns.character(at: i), bigWord: bigWord) == 0 {
            i -= 1
        }
        let targetClass = charClass(ns.character(at: i), bigWord: bigWord)
        while i > 0 && charClass(ns.character(at: i - 1), bigWord: bigWord) == targetClass {
            i -= 1
        }
        return i
    }

    private func nextWordEnd(in text: String, from loc: Int, bigWord: Bool) -> Int {
        let ns = text as NSString
        guard loc + 1 < ns.length else { return loc }
        var i = loc + 1
        while i < ns.length && charClass(ns.character(at: i), bigWord: bigWord) == 0 {
            i += 1
        }
        guard i < ns.length else { return max(0, ns.length - 1) }
        let targetClass = charClass(ns.character(at: i), bigWord: bigWord)
        while i + 1 < ns.length && charClass(ns.character(at: i + 1), bigWord: bigWord) == targetClass {
            i += 1
        }
        return i
    }

    private func charClass(_ code: unichar, bigWord: Bool) -> Int {
        guard let scalar = UnicodeScalar(code) else { return 2 }
        if CharacterSet.whitespacesAndNewlines.contains(scalar) { return 0 }
        if bigWord { return 1 }
        if CharacterSet.alphanumerics.contains(scalar) || scalar == "_" { return 1 }
        return 2
    }

    private func nextParagraph(in text: String, from loc: Int) -> Int {
        let ns = text as NSString
        var cursor = loc
        var seenNonBlank = false
        while cursor < ns.length {
            let r = ns.lineRange(for: NSRange(location: cursor, length: 0))
            let line = ns.substring(with: r).trimmingCharacters(in: .whitespacesAndNewlines)
            if !line.isEmpty {
                seenNonBlank = true
            } else if seenNonBlank {
                return r.location
            }
            if r.upperBound >= ns.length { return max(0, ns.length - 1) }
            cursor = r.upperBound
        }
        return max(0, ns.length - 1)
    }

    private func prevParagraph(in text: String, from loc: Int) -> Int {
        let ns = text as NSString
        var cursor = lineStartLocation(in: text, at: loc)
        var seenNonBlank = false
        while cursor > 0 {
            let r = ns.lineRange(for: NSRange(location: cursor - 1, length: 0))
            let line = ns.substring(with: r).trimmingCharacters(in: .whitespacesAndNewlines)
            if !line.isEmpty {
                seenNonBlank = true
            } else if seenNonBlank {
                return r.location
            }
            cursor = r.location
        }
        return 0
    }

    private func findCharOnLine(op: Character, target: Character, in text: String, from loc: Int) -> Int {
        let ns = text as NSString
        guard let code = target.utf16.first else { return loc }
        let start = lineStartLocation(in: text, at: loc)
        let end = lineEndLocation(in: text, at: loc)

        if op == "f" || op == "t" {
            for i in (loc + 1)..<end where ns.character(at: i) == code {
                return op == "t" ? max(loc, i - 1) : i
            }
        } else {
            for i in stride(from: loc - 1, through: start, by: -1) where ns.character(at: i) == code {
                return op == "T" ? min(loc, i + 1) : i
            }
        }
        return loc
    }

    private func invertFindOp(_ op: Character) -> Character {
        switch op {
        case "f": return "F"
        case "F": return "f"
        case "t": return "T"
        case "T": return "t"
        default: return op
        }
    }

    private func findNextOccurrence(of query: String, in text: String, from startLoc: Int, backwards: Bool) -> Int? {
        guard !query.isEmpty else { return nil }
        let ns = text as NSString
        guard ns.length > 0 else { return nil }

        var options: NSString.CompareOptions = []
        if backwards { options.insert(.backwards) }
        let hasUpper = query.contains(where: { $0.isUppercase })
        if config.ignoreCase && !(config.smartCase && hasUpper) {
            options.insert(.caseInsensitive)
        }

        let safeStart = min(max(0, startLoc), ns.length)
        let primaryRange = backwards
            ? NSRange(location: 0, length: safeStart)
            : NSRange(location: safeStart, length: ns.length - safeStart)

        let match = ns.range(of: query, options: options, range: primaryRange)
        if match.location != NSNotFound {
            return match.location
        }

        // Wrap around
        let wrapMatch = ns.range(of: query, options: options, range: NSRange(location: 0, length: ns.length))
        return wrapMatch.location != NSNotFound ? wrapMatch.location : nil
    }
}
