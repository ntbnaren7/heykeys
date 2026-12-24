import CoreGraphics
import Foundation

final class Keyboard {
    private let play: (Int, Int, Bool) -> Void
    private var tap: CFMachPort?
    private var source: CFRunLoopSource?
    private var held: [Int: Int] = [:]

    init(play: @escaping (Int, Int, Bool) -> Void) { self.play = play }

    func start() -> Bool {
        if tap != nil { return true }
        let mask = [CGEventType.keyDown, .keyUp, .flagsChanged].reduce(CGEventMask(0)) {
            $0 | (1 << $1.rawValue)
        }
        guard let port = CGEvent.tapCreate(
            tap: .cgSessionEventTap, place: .tailAppendEventTap, options: .listenOnly,
            eventsOfInterest: mask,
            callback: { _, type, event, context in
                if let context {
                    Unmanaged<Keyboard>.fromOpaque(context).takeUnretainedValue().handle(type, event)
                }
                return Unmanaged.passUnretained(event)
            },
            userInfo: Unmanaged.passUnretained(self).toOpaque()
        ) else { return false }

        guard let runLoopSource = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, port, 0)
        else { return false }
        tap = port
        source = runLoopSource
        CFRunLoopAddSource(CFRunLoopGetMain(), runLoopSource, .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        return true
    }

    func stop() {
        if let tap { CFMachPortInvalidate(tap) }
        if let source { CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes) }
        tap = nil
        source = nil
        held.removeAll()
    }

    deinit { stop() }

    private func handle(_ type: CGEventType, _ event: CGEvent) {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            held.removeAll()
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return
        }

        let key = Int(event.getIntegerValueField(.keyboardEventKeycode))
        if type == .flagsChanged {
            if let flag = Self.modifierBits[key] {
                record(key, category: 4, release: event.flags.rawValue & flag == 0)
            } else if key == 57 {
                // Caps Lock delivers toggle transitions instead of physical down/up pairs.
                play(key, 4, false)
            }
            return
        }
        if type == .keyDown && event.getIntegerValueField(.keyboardEventAutorepeat) != 0 { return }
        let category: Int
        switch key {
        case 49: category = 1
        case 36, 76: category = 2
        case 51: category = 3
        case 114...117, 119, 121, 123...126: category = 5
        default: category = Self.modifierBits[key] == nil ? 0 : 4
        }
        record(key, category: category, release: type == .keyUp)
    }

    // The device-specific flag bits distinguish left and right modifiers.
    private static let modifierBits: [Int: UInt64] = [
        55: 0x08, 54: 0x10, 56: 0x02, 60: 0x04, 58: 0x20, 61: 0x40,
        59: 0x01, 62: 0x2000, 63: CGEventFlags.maskSecondaryFn.rawValue
    ]

    private func record(_ key: Int, category: Int, release: Bool) {
        if release {
            if let category = held.removeValue(forKey: key) { play(key, category, true) }
        } else if held.updateValue(category, forKey: key) == nil {
            play(key, category, false)
        }
    }
}
