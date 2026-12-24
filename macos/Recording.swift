import Foundation

struct Recording {
    struct Metadata: Decodable {
        let id, switchBrand, switchModel, switchFeel, switchMechanism: String
        let board, mount, caseMaterial, plate, keycaps, stabilizers, mods: String
        let microphone, setup, recordedBy, recordedOn, license: String
        let soundTags: [String]?
        let source, edits: String?
        let licenseNotice: String?
        let mode: String?
    }

    enum PackError: LocalizedError {
        case invalidFormat
        case duplicate
        var errorDescription: String? {
            switch self {
            case .invalidFormat: return "This is not a valid HeyClicks recording pack."
            case .duplicate: return "A recording with this ID is already in the library."
            }
        }
    }

    private static let clipCount = 36
    private static let modelledClipCount = 60
    private static let maxFrames = 24_000
    private static let metadataLimit = 32_768
    let url: URL
    let metadata: Metadata
    let clips: [Data]
    var id: String { metadata.id }
    var isModelled: Bool { metadata.mode == "modelled" }
    var isTypingDemo: Bool { metadata.mode == "typing-demo" }
    var name: String {
        if isTypingDemo { return "\(metadata.board) (typing demo)" }
        if isModelled { return "\(metadata.switchModel) (\(metadata.switchFeel))" }
        if metadata.mode == "switch-preview", metadata.board == "Unknown" {
            let keycap = metadata.keycaps == "Unknown" ? "" : " (\(metadata.keycaps) keycaps)"
            return "\(metadata.switchBrand) \(metadata.switchModel)\(keycap)"
        }
        return "\(metadata.switchBrand) \(metadata.switchModel) / \(metadata.board) (\(metadata.mount))"
    }
    var details: String {
        let m = metadata
        let source: String = isModelled ? "Mount: \(m.mount)" : "Microphone: \(m.microphone)"
        let maker: String = isModelled ? "Made by \(m.recordedBy)" : "Recorded by \(m.recordedBy)"
        var lines = [
            "\(m.switchFeel) / \(m.switchMechanism)",
            "Case: \(m.caseMaterial)   Plate: \(m.plate)",
            "Keycaps: \(m.keycaps)", "Stabilizers: \(m.stabilizers)", "Modifications: \(m.mods)",
            "", source, "Setup: \(m.setup)",
            maker + (m.recordedOn == "Unknown" ? "" : " on \(m.recordedOn)"),
            "License: \(m.license)"
        ]
        if let tags = m.soundTags, !tags.isEmpty {
            lines.insert("Sound tags: \(tags.joined(separator: ", "))", at: 1)
        }
        if let source = m.source { lines.append("Source: \(source)") }
        if let edits = m.edits { lines.append("Edits: \(edits)") }
        if let notice = m.licenseNotice { lines.append("\n" + notice) }
        if isTypingDemo { lines.insert("Typing excerpts use the same pool of takes for every key press.", at: 0) }
        if m.mode == "switch-preview" {
            lines.insert("Space, Enter and Backspace have dedicated press clips. Other presses and all releases use shared takes.", at: 0)
        }
        return lines.joined(separator: "\n")
    }

    static func takeCount(mode: String?) -> Int { mode == "modelled" ? 5 : 3 }

    static func clipIndex(mode: String?, category: Int, release: Bool, take: Int) -> Int {
        switch mode {
        case "typing-demo": return take
        case "switch-preview":
            if !release && (1...3).contains(category) { return 5 + category }
            return (release ? 3 : 0) + take
        default: return ((release ? 6 : 0) + category) * takeCount(mode: mode) + take
        }
    }

    static var userDirectory: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("HeyClicks", isDirectory: true)
            .appendingPathComponent("Recordings", isDirectory: true)
    }

    static func read(_ url: URL, loadAudio: Bool) throws -> Recording {
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard size <= 12 + metadataLimit + modelledClipCount * (4 + maxFrames * 2)
        else { throw PackError.invalidFormat }
        let data = try Data(contentsOf: url, options: .mappedIfSafe)
        guard data.starts(with: "HEYCLK01".utf8) else { throw PackError.invalidFormat }
        var cursor = 8
        func readLength() throws -> Int {
            guard cursor <= data.count - 4 else { throw PackError.invalidFormat }
            var length = 0
            for byte in 0..<4 { length |= Int(data[cursor + byte]) << (8 * byte) }
            cursor += 4
            return length
        }
        let metadataLength = try readLength()
        guard (1...metadataLimit).contains(metadataLength), metadataLength <= data.count - cursor,
              let m = try? JSONDecoder().decode(Metadata.self, from: data.subdata(in: cursor..<(cursor + metadataLength)))
        else { throw PackError.invalidFormat }
        cursor += metadataLength
        let fields = [m.id, m.switchBrand, m.switchModel, m.switchFeel, m.switchMechanism, m.board, m.mount,
                      m.caseMaterial, m.plate, m.keycaps, m.stabilizers, m.mods, m.microphone, m.setup,
                      m.recordedBy, m.recordedOn, m.license]
        let tags = m.soundTags ?? []
        let validNotice = m.licenseNotice.map {
            !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && $0.utf16.count <= 6000
        } ?? (m.license != "MIT")
        guard fields.allSatisfy({ !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && $0.utf16.count <= 300 }),
              m.id.range(of: "\\A[a-z0-9][a-z0-9-]{0,79}\\z", options: .regularExpression) != nil,
              ["CC0-1.0", "CC-BY-4.0", "MIT"].contains(m.license), validNotice,
              [m.source, m.edits].allSatisfy({ value in
                  guard let value else { return m.license == "CC0-1.0" }
                  return !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && value.utf16.count <= 1000
              }),
              tags.count <= 12,
              tags.allSatisfy({ !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && $0.utf16.count <= 40 })
        else { throw PackError.invalidFormat }

        let storedClipCount: Int
        switch m.mode {
        case nil: storedClipCount = clipCount
        case "typing-demo": storedClipCount = 3
        case "switch-preview": storedClipCount = 9
        case "modelled": storedClipCount = modelledClipCount
        default: throw PackError.invalidFormat
        }
        var clips: [Data] = []
        for _ in 0..<storedClipCount {
            let frames = try readLength()
            guard (1...maxFrames).contains(frames), frames * 2 <= data.count - cursor else {
                throw PackError.invalidFormat
            }
            let end = cursor + frames * 2
            if loadAudio { clips.append(data.subdata(in: cursor..<end)) }
            cursor = end
        }
        guard cursor == data.count else { throw PackError.invalidFormat }
        return Recording(url: url, metadata: m, clips: clips)
    }

    static func discover() -> [Recording] {
        var directories = [userDirectory]
        if let resources = Bundle.main.resourceURL {
            directories.insert(resources.appendingPathComponent("Recordings", isDirectory: true), at: 0)
        }
        var seen: Set<String> = []
        return directories.flatMap { path -> [Recording] in
            let files = (try? FileManager.default.contentsOfDirectory(at: path, includingPropertiesForKeys: nil,
                                                                     options: .skipsHiddenFiles)) ?? []
            let recordings: [Recording] = files.sorted { $0.lastPathComponent < $1.lastPathComponent }.compactMap { url in
                guard url.pathExtension.lowercased() == "heyclicks", let entry = try? read(url, loadAudio: false),
                      seen.insert(entry.id).inserted else { return nil }
                return entry
            }
            return recordings.sorted {
                if $0.isModelled != $1.isModelled { return $0.isModelled }
                return $0.name.localizedStandardCompare($1.name) == .orderedAscending
            }
        }
    }
}
