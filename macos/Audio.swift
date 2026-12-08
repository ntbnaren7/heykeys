import AVFoundation
import Foundation

final class Audio {
    private let engine = AVAudioEngine()
    private let nodes = (0..<16).map { _ in AVAudioPlayerNode() }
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

    func play(category: Int, release: Bool, volume: Float) throws {
        guard volume > 0, !samples.isEmpty, mode != "typing-demo" || !release else { return }
        try start()
        let sound = Recording.clipIndex(mode: mode, category: category, release: release, take: Int.random(in: 0..<3))
        let node = nodes[nextVoice]
        nextVoice = (nextVoice + 1) % nodes.count
        node.volume = volume
        node.scheduleBuffer(samples[sound], at: nil, options: .interrupts, completionHandler: nil)
        if !node.isPlaying { node.play() }
    }
}
