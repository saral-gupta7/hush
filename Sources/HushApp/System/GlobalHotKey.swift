import Carbon
import Foundation

/// Zero-permission system-wide hotkey using Carbon RegisterEventHotKey (default: Cmd+Shift+Space).
@MainActor
public final class GlobalHotKeyManager {
    private var hotKeyRef: EventHotKeyRef?
    private var eventHandlerRef: EventHandlerRef?
    private let onTrigger: @MainActor () -> Void

    private static weak var sharedInstance: GlobalHotKeyManager?

    public init(onTrigger: @escaping @MainActor () -> Void) {
        self.onTrigger = onTrigger
        Self.sharedInstance = self
    }

    public func registerDefaultQuickCapture() {
        unregister()

        var eventType = EventTypeSpec(
            eventClass: OSType(kEventClassKeyboard),
            eventKind: UInt32(kEventHotKeyPressed)
        )

        let callback: EventHandlerUPP = { _, _, _ in
            Task { @MainActor in
                GlobalHotKeyManager.sharedInstance?.onTrigger()
            }
            return noErr
        }

        InstallEventHandler(
            GetApplicationEventTarget(),
            callback,
            1,
            &eventType,
            nil,
            &eventHandlerRef
        )

        // Cmd + Shift + Space (keyCode 49)
        let hotKeyID = EventHotKeyID(signature: OSType(0x48555348), id: 1) // "HUSH"
        let modifiers = UInt32(cmdKey | shiftKey)
        RegisterEventHotKey(
            UInt32(kVK_Space),
            modifiers,
            hotKeyID,
            GetApplicationEventTarget(),
            0,
            &hotKeyRef
        )
    }

    public func unregister() {
        if let hotKeyRef {
            UnregisterEventHotKey(hotKeyRef)
            self.hotKeyRef = nil
        }
        if let eventHandlerRef {
            RemoveEventHandler(eventHandlerRef)
            self.eventHandlerRef = nil
        }
    }
}
