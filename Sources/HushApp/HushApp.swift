import AppKit
import SwiftUI
import HushCore

@MainActor
final class HushAppDelegate: NSObject, NSApplicationDelegate {
    var hotKeyManager: GlobalHotKeyManager?
    var quickCapturePanel: NSPanel?
    weak var appState: AppState?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        DispatchQueue.main.async {
            for window in NSApp.windows {
                self.styleWindow(window)
            }
        }
    }

    func applicationWillResignActive(_ notification: Notification) {
        if let state = appState {
            Task { @MainActor in
                await state.flushPendingSave()
            }
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        hotKeyManager?.unregister()
        if let state = appState {
            Task { @MainActor in
                await state.flushPendingSave()
            }
        }
    }

    func styleWindow(_ window: NSWindow) {
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.styleMask.insert(.fullSizeContentView)
        window.isMovableByWindowBackground = false
        window.minSize = NSSize(width: 680, height: 480)
    }

    func configureHotKey(state: AppState) {
        self.appState = state
        guard hotKeyManager == nil else { return }
        let manager = GlobalHotKeyManager { [weak self] in
            self?.toggleQuickCapturePanel()
        }
        manager.registerDefaultQuickCapture()
        hotKeyManager = manager
    }

    func toggleQuickCapturePanel() {
        guard let state = appState else { return }

        if let panel = quickCapturePanel, panel.isVisible {
            panel.orderOut(nil)
            return
        }

        let contentView = QuickCaptureView(state: state) { [weak self] in
            self?.quickCapturePanel?.orderOut(nil)
        }
        .preferredColorScheme(state.activeTheme.colorScheme)

        let hosting = NSHostingView(rootView: contentView)
        hosting.frame = NSRect(x: 0, y: 0, width: 340, height: 224)

        let panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 340, height: 224),
            styleMask: [.titled, .closable, .nonactivatingPanel, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        panel.titleVisibility = .hidden
        panel.titlebarAppearsTransparent = true
        panel.isFloatingPanel = true
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.isReleasedWhenClosed = false
        panel.contentView = hosting
        panel.center()
        panel.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        quickCapturePanel = panel
    }
}

@main
struct HushApp: App {
    @NSApplicationDelegateAdaptor(HushAppDelegate.self) private var delegate
    @ViewState private var state = AppState()

    var body: some Scene {
        WindowGroup("Hush") {
            MainWorkspaceView(state: state)
                .frame(minWidth: 760, minHeight: 520)
                .onAppear {
                    delegate.configureHotKey(state: state)
                    for window in NSApp.windows {
                        delegate.styleWindow(window)
                    }
                }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1080, height: 720)
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("New Note") {
                    state.createNewNote()
                }
                .keyboardShortcut("n", modifiers: .command)

                Button("Open Vault Folder…") {
                    state.chooseVaultFolder()
                }
                .keyboardShortcut("o", modifiers: [.command, .shift])

                Divider()

                Button("Save Now") {
                    Task {
                        await state.flushPendingSave()
                        state.showToast("Saved", icon: "checkmark.circle.fill")
                    }
                }
                .keyboardShortcut("s", modifiers: .command)
            }

            CommandGroup(replacing: .appSettings) {
                Button("Settings…") {
                    state.showSettings = true
                }
                .keyboardShortcut(",", modifiers: .command)
            }

            CommandMenu("Navigate") {
                Button("Quick Switcher") {
                    withAnimation(.hushSnappy) { state.showQuickSwitcher.toggle() }
                }
                .keyboardShortcut("k", modifiers: .command)

                Button("Themes") {
                    withAnimation(.hushSnappy) { state.showThemePicker.toggle() }
                }
                .keyboardShortcut("t", modifiers: [.command, .shift])

                Button("Toggle Reading Mode") {
                    state.toggleReadingMode()
                }
                .keyboardShortcut("r", modifiers: [.command, .shift])

                Button("Toggle Sidebar") {
                    state.toggleSidebar()
                }
                .keyboardShortcut("\\", modifiers: .command)

                Divider()

                Button("Quick Capture") {
                    delegate.toggleQuickCapturePanel()
                }
                .keyboardShortcut(" ", modifiers: [.command, .shift])

                Button("Reload Neovim Config") {
                    state.reloadNeovimConfig(silent: false)
                }
            }
        }

        MenuBarExtra("Hush", systemImage: "square.and.pencil") {
            QuickCaptureView(state: state)
                .preferredColorScheme(state.activeTheme.colorScheme)
        }
        .menuBarExtraStyle(.window)
    }
}
