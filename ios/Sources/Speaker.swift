import AVFoundation
import Foundation

/// Loads the models once and synthesizes off the main thread, one request at a time.
actor Speaker {
    struct Loaded: Sendable {
        let voices: [String]
        let seconds: Double
    }

    struct Spoken: Sendable {
        let samples: [Float]
        let sampleRate: Double
        let seconds: Double
        var audioSeconds: Double { Double(samples.count) / sampleRate }
        var realtime: Double { audioSeconds / seconds }
    }

    private var tts: ChibiTTS?

    func load() throws -> Loaded {
        let start = Date()
        let url = { (name: String, ext: String) throws -> URL in
            guard let url = Bundle.main.url(forResource: name, withExtension: ext) else {
                throw ChibiTTS.Failure(message: "\(name).\(ext) is not in the app")
            }
            return url
        }
        let tts = try ChibiTTS(tts: url("chibi-tts-int4", "gguf"), yomi: url("chibi-yomi-int4", "gguf"),
                               words: Bundle.main.url(forResource: "words", withExtension: "tsv"))
        self.tts = tts
        return Loaded(voices: tts.voices, seconds: Date().timeIntervalSince(start))
    }

    func speak(_ text: String, voice: Int, speed: Float) throws -> Spoken {
        guard let tts else { throw ChibiTTS.Failure(message: "the models are not loaded") }
        let start = Date()
        let samples = try tts.speak(text, voice: voice, speed: speed)
        return Spoken(samples: samples, sampleRate: tts.sampleRate, seconds: Date().timeIntervalSince(start))
    }
}

/// Plays float samples through AVAudioEngine.
@MainActor
final class Player {
    private let engine = AVAudioEngine()
    private let node = AVAudioPlayerNode()
    private var format: AVAudioFormat?

    func play(_ samples: [Float], sampleRate: Double) throws {
        if format?.sampleRate != sampleRate {
            let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1)!
            if self.format == nil { engine.attach(node) }
            engine.disconnectNodeOutput(node)
            engine.connect(node, to: engine.mainMixerNode, format: format)
            self.format = format
        }
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback, mode: .spokenAudio)
        try session.setActive(true)
        if !engine.isRunning { try engine.start() }
        guard let format, let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)) else { return }
        buffer.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { buffer.floatChannelData![0].update(from: $0.baseAddress!, count: samples.count) }
        node.stop()
        node.scheduleBuffer(buffer)
        node.play()
    }
}
