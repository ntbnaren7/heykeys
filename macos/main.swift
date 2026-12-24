import AppKit
import CoreGraphics

final class HeyClicks: NSObject, NSApplicationDelegate {
    private let defaults = UserDefaults.standard
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let menu = NSMenu()
    private let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 488, height: 399),
        styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false
    )
    private let toggle = NSButton(checkboxWithTitle: "Play sounds while typing",
                                  target: nil, action: nil)
    private let release = NSButton(checkboxWithTitle: "Play key release sounds",
                                   target: nil, action: nil)
    private let pack = NSPopUpButton()
    private let preview = NSButton(title: "Preview", target: nil, action: nil)
    private let details = NSButton(title: "Sound details", target: nil, action: nil)
    private let volume = NSSlider(value: 55, minValue: 0, maxValue: 100, target: nil, action: nil)
    private let volumeText = NSTextField(labelWithString: "")
    private let status = NSTextField(labelWithString: "")
    private let inputSettings = NSButton(title: "Open Input Monitoring", target: nil, action: nil)
    private let menuToggle = NSMenuItem(title: "Enable sounds", action: nil, keyEquivalent: "")
    private var audio: Audio?
    private var entries: [Recording] = []
    private var recording: Recording?
    private var previewTimer: Timer?
    private var permissionTimer: Timer?
    private var enabled = false
    private lazy var keyboard = Keyboard { [weak self] key, kind, up in
        guard let self, !up || self.release.state == .on else { return }
        self.play(key: key, kind: kind, up: up)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        defaults.register(defaults: ["volume": 55, "release": true, "enabled": false])
        configureWindow()
        configureMenu()
        refreshRecordings(selecting: defaults.string(forKey: "recording"))
        setEnabled(recording != nil && defaults.bool(forKey: "enabled"), requestPermission: false)
        showSettings()
    }

    func applicationWillTerminate(_ notification: Notification) {
        keyboard.stop()
        permissionTimer?.invalidate()
        previewTimer?.invalidate()
        audio?.stop()
    }

    private func configureWindow() {
        let background = NSColor(srgbRed: 22/255, green: 27/255, blue: 31/255, alpha: 1)
        let panelColor = NSColor(srgbRed: 32/255, green: 39/255, blue: 44/255, alpha: 1)
        let muted = NSColor(srgbRed: 171/255, green: 186/255, blue: 191/255, alpha: 1)
        let accent = NSColor(srgbRed: 153/255, green: 234/255, blue: 200/255, alpha: 1)
        let content = NSView(frame: NSRect(x: 0, y: 0, width: 488, height: 399))
        content.wantsLayer = true
        content.layer?.backgroundColor = background.cgColor
        window.title = "HeyClicks"
        window.appearance = NSAppearance(named: .darkAqua)
        window.isReleasedWhenClosed = false
        window.contentView = content
        window.center()

        let title = NSTextField(labelWithString: "HeyClicks")
        title.font = .systemFont(ofSize: 32, weight: .bold)
        place(title, in: content, 24, 20, 384, 40)
        let subtitle = NSTextField(labelWithString: "Modelled and recorded keyboard switches")
        subtitle.font = .systemFont(ofSize: 14)
        subtitle.textColor = muted
        place(subtitle, in: content, 26, 66, 380, 22)

        let panel = NSView()
        panel.wantsLayer = true
        panel.layer?.backgroundColor = panelColor.cgColor
        panel.layer?.cornerRadius = 12
        place(panel, in: content, 24, 104, 440, 190)
        toggle.target = self
        toggle.action = #selector(toggleSounds)
        toggle.contentTintColor = accent
        toggle.font = .systemFont(ofSize: 14, weight: .semibold)
        place(toggle, in: panel, 15, 11, 350, 27)
        place(NSTextField(labelWithString: "Sound"), in: panel, 15, 56, 66, 20)
        pack.target = self
        pack.action = #selector(chooseRecording)
        pack.setAccessibilityLabel("Keyboard recording")
        place(pack, in: panel, 90, 48, 210, 29)
        preview.target = self
        preview.action = #selector(previewSound)
        preview.bezelStyle = .rounded
        place(preview, in: panel, 312, 48, 110, 29)

        place(NSTextField(labelWithString: "Volume"), in: panel, 15, 101, 66, 20)
        volume.intValue = Int32(max(0, min(100, defaults.integer(forKey: "volume"))))
        volume.target = self
        volume.action = #selector(saveControls)
        volume.isContinuous = true
        volume.setAccessibilityLabel("Volume")
        place(volume, in: panel, 90, 93, 281, 35)
        volumeText.alignment = .right
        volumeText.stringValue = "\(volume.intValue)%"
        place(volumeText, in: panel, 373, 101, 48, 20)

        release.state = defaults.bool(forKey: "release") ? .on : .off
        release.target = self
        release.action = #selector(saveControls)
        place(release, in: panel, 15, 141, 350, 30)
        details.target = self
        details.action = #selector(showRecordingDetails)
        details.bezelStyle = .rounded
        place(details, in: content, 24, 307, 151, 29)
        status.textColor = muted
        place(status, in: content, 25, 352, 432, 24)
        inputSettings.bezelStyle = .rounded
        inputSettings.target = self
        inputSettings.action = #selector(openInputSettings)
        place(inputSettings, in: content, 292, 345, 172, 30)
    }

    private func place(_ view: NSView, in parent: NSView, _ x: CGFloat, _ top: CGFloat,
                       _ width: CGFloat, _ height: CGFloat) {
        view.frame = NSRect(x: x, y: parent.bounds.height - top - height, width: width, height: height)
        parent.addSubview(view)
    }

    private func configureMenu() {
        item.button?.image = NSImage(systemSymbolName: "keyboard", accessibilityDescription: "HeyClicks")
        menu.autoenablesItems = false
        item.menu = menu
        menu.addItem(withTitle: "Open HeyClicks", action: #selector(showSettings), keyEquivalent: ",").target = self
        menuToggle.target = self
        menuToggle.action = #selector(toggleSounds)
        menu.addItem(menuToggle)
        menu.addItem(.separator())
        menu.addItem(withTitle: "Import custom recording…", action: #selector(importRecording), keyEquivalent: "")
            .target = self
        menu.addItem(withTitle: "Quit HeyClicks", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
            .target = NSApp
    }

    @objc private func showSettings() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc private func saveControls() {
        defaults.set(volume.intValue, forKey: "volume")
        defaults.set(release.state == .on, forKey: "release")
        volumeText.stringValue = "\(volume.intValue)%"
    }

    private func refreshRecordings(selecting id: String?) {
        entries = Recording.discover()
        pack.removeAllItems()
        for entry in entries { pack.addItem(withTitle: entry.name + " · " + entry.id) }
        if !entries.isEmpty { pack.selectItem(at: entries.firstIndex { $0.id == id }
            ?? entries.firstIndex { $0.id == "modelled-butterscotch" } ?? 0) }
        chooseRecording()
    }

    @objc private func chooseRecording() {
        let index = pack.indexOfSelectedItem
        guard entries.indices.contains(index) else {
            recording = nil
            updateState()
            return
        }
        do {
            let selected = try Recording.read(entries[index].url, loadAudio: true)
            try audio?.prepare(selected)
            recording = selected
            defaults.set(selected.id, forKey: "recording")
            updateState(permissionTimer == nil ? nil : "Input Monitoring is required.",
                        needsPermission: permissionTimer != nil)
        } catch {
            recording = nil
            setEnabled(false, requestPermission: false)
            updateState("This recording could not be opened.")
        }
    }

    @objc private func importRecording() {
        showSettings()
        let picker = NSOpenPanel()
        picker.allowedFileTypes = ["heyclicks"]
        picker.allowsMultipleSelection = false
        picker.canChooseDirectories = false
        picker.beginSheetModal(for: window) { [weak self] response in
            guard let self, response == .OK, let url = picker.url else { return }
            do {
                let imported = try Recording.read(url, loadAudio: false)
                guard !self.entries.contains(where: { $0.id == imported.id }) else {
                    throw Recording.PackError.duplicate
                }
                let directory = Recording.userDirectory
                let manager = FileManager.default
                try manager.createDirectory(at: directory, withIntermediateDirectories: true)
                let staging = directory.appendingPathComponent(UUID().uuidString + ".tmp")
                defer { try? manager.removeItem(at: staging) }
                try manager.copyItem(at: url, to: staging)
                guard try Recording.read(staging, loadAudio: false).id == imported.id else {
                    throw Recording.PackError.invalidFormat
                }
                let target = directory.appendingPathComponent("pack-" + imported.id + ".heyclicks")
                try manager.moveItem(at: staging, to: target)
                self.refreshRecordings(selecting: imported.id)
            } catch {
                self.showAlert(title: "Could not import recording", message: error.localizedDescription)
            }
        }
    }

    @objc private func showRecordingDetails() {
        if let recording { showAlert(title: recording.name, message: recording.details) }
    }

    private func showAlert(title: String, message: String) {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = message
        alert.beginSheetModal(for: window, completionHandler: nil)
    }

    @objc private func toggleSounds() {
        setEnabled(!enabled && permissionTimer == nil, requestPermission: true)
    }

    @objc private func openInputSettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") {
            NSWorkspace.shared.open(url)
        }
    }

    private func setEnabled(_ value: Bool, requestPermission: Bool) {
        permissionTimer?.invalidate()
        permissionTimer = nil
        if !value || recording == nil {
            enabled = false
            defaults.set(false, forKey: "enabled")
            keyboard.stop()
            audio?.stop()
            updateState()
            return
        }
        defaults.set(true, forKey: "enabled")
        if !CGPreflightListenEventAccess() &&
            (!requestPermission || !CGRequestListenEventAccess()) {
            updateState("Input Monitoring is required.", needsPermission: true)
            permissionTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
                if CGPreflightListenEventAccess() { self?.setEnabled(true, requestPermission: false) }
            }
            return
        }
        do {
            try startAudio()
            if keyboard.start() {
                enabled = true
                updateState()
            } else {
                audio?.stop()
                updateState("Keyboard input is unavailable.")
            }
        } catch {
            updateState("Audio output is unavailable. Try enabling again.")
        }
    }

    private func updateState(_ message: String? = nil, needsPermission: Bool = false) {
        toggle.state = enabled || needsPermission ? .on : .off
        menuToggle.title = needsPermission ? "Cancel enabling sounds" : (enabled ? "Pause sounds" : "Enable sounds")
        item.button?.toolTip = enabled ? "HeyClicks is active" : "HeyClicks is paused"
        status.stringValue = message ?? (recording == nil ? "No playable recordings are available." :
            (enabled ? "Active in the background" : "Preview this sound or enable playback while typing."))
        pack.isEnabled = !entries.isEmpty
        toggle.isEnabled = recording != nil
        preview.isEnabled = recording != nil
        release.isEnabled = recording?.isTypingDemo == false
        release.title = recording?.isTypingDemo == true
            ? "Separate release sounds unavailable for this demo" : "Play key release sounds"
        volume.isEnabled = recording != nil
        details.isEnabled = recording != nil
        menuToggle.isEnabled = recording != nil
        inputSettings.isHidden = !needsPermission
    }

    private func startAudio() throws {
        guard let recording else { throw Recording.PackError.invalidFormat }
        if audio == nil {
            let output = Audio()
            try output.prepare(recording)
            audio = output
        }
        try audio?.start()
    }

    private func play(key: Int, kind: Int, up: Bool) {
        do {
            try audio?.play(key: key, category: kind, release: up,
                            volume: Float(volume.intValue) / 100)
        } catch {
            updateState("Audio output changed. Open settings and try Preview.")
        }
    }

    @objc private func previewSound() {
        do {
            try startAudio()
            play(key: 49, kind: 1, up: false)
            if !enabled {
                previewTimer?.invalidate()
                previewTimer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: false) { [weak self] _ in
                    if let self, !self.enabled { self.audio?.stop() }
                }
            } else {
                updateState()
            }
        } catch {
            updateState("Audio output is unavailable.", needsPermission: permissionTimer != nil)
        }
    }
}

let app = NSApplication.shared
let delegate = HeyClicks()
app.setActivationPolicy(.accessory)
app.delegate = delegate
app.run()
