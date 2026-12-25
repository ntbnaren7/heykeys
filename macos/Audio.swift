import AVFoundation
import Foundation

final class Audio {
    private let engine = AVAudioEngine()
    private let nodes = (0..<16).map { _ in AVAudioPlayerNode() }
    private var lastTakes = [Int](repeating: 0, count: 12)
    // Dealt out anew at each start, so that nobody who hears the keys can look up which one it was.
    private let pitches = (-30...30).shuffled()
    private var samples: [AVAudioPCMBuffer] = []
    private var mode: String?
    private var nextVoice = 0
    private let format = AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 1)!

    init() {
        for node in nodes {
            engine.attach(node)
            engine.connect(node, to: engine.mainMixerNode, format: format)
        }
    }

    func prepare(_ recording: Recording) throws {
        samples = try recording.clips.map { clip in
            let frames = AVAudioFrameCount(clip.count / 2)
            return try clip.withUnsafeBytes { (data: UnsafeRawBufferPointer) in
                guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames),
                      let channel = buffer.floatChannelData?[0] else { throw CocoaError(.fileReadUnknown) }
                buffer.frameLength = frames
                for frame in 0..<Int(frames) {
                    let index = frame * 2
                    channel[frame] = Float(Int16(bitPattern: UInt16(data[index]) | UInt16(data[index + 1]) << 8)) / 32768
                }
                return buffer
            }
        }
        mode = recording.metadata.mode
    }

    func start() throws {
        if !engine.isRunning {
            engine.prepare()
            try engine.start()
        }
    }

    func stop() {
        for node in nodes { node.stop() }
        engine.stop()
    }

    func play(key: Int, category: Int, release: Bool, volume: Float) throws {
        guard volume > 0, !samples.isEmpty, mode != "typing-demo" || !release else { return }
        try start()
        // Never play the same take twice in a row for one kind of key.
        let count = Recording.takeCount(mode: mode)
        let group = (release ? 6 : 0) + category
        var take = Int.random(in: 0..<count)
        if take == lastTakes[group] { take = (take + 1) % count }
        lastTakes[group] = take
        let sound = Recording.clipIndex(mode: mode, category: category, release: release, take: take)
        let node = nodes[nextVoice]
        nextVoice = (nextVoice + 1) % nodes.count
        var buffer = samples[sound]
        node.volume = volume
        if mode == "modelled" {
            // Each physical key keeps its own slight pitch, and each press varies a little.
            let rate = 1 + Float(pitches[key % 61]) / 1000 + Float.random(in: -0.02...0.02)
            buffer = repitched(buffer, rate: rate) ?? buffer
            node.volume = volume * Float.random(in: 0.88...1)
        }
        node.scheduleBuffer(buffer, at: nil, options: .interrupts, completionHandler: nil)
        if !node.isPlaying { node.play() }
    }

    private func repitched(_ source: AVAudioPCMBuffer, rate: Float) -> AVAudioPCMBuffer? {
        let last = Int(source.frameLength) - 1
        let frames = Int(Float(last) / rate)
        guard frames > 0, let input = source.floatChannelData?[0],
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(frames)),
              let output = buffer.floatChannelData?[0] else { return nil }
        buffer.frameLength = AVAudioFrameCount(frames)
        for frame in 0..<frames {
            let position = Float(frame) * rate
            let index = min(Int(position), last - 1)
            output[frame] = input[index] + (input[index + 1] - input[index]) * (position - Float(index))
        }
        return buffer
    }
}
