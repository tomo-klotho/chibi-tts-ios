import ChibiFFI
import Foundation

/// chibi-tts + chibi-yomi through the chibi-ffi C ABI. Not safe to call from two threads at once: `Speaker` (an actor)
/// owns the one instance.
final class ChibiTTS {
    struct Failure: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    private let engine: OpaquePointer
    let sampleRate: Double
    let voices: [String]

    init(tts: URL, yomi: URL, words: URL?) throws {
        var error: UnsafeMutablePointer<CChar>?
        guard let engine = chibi_engine_new(tts.path, yomi.path, words?.path, &error) else {
            throw Failure(message: ChibiTTS.take(error) ?? "chibi_engine_new failed")
        }
        self.engine = engine
        sampleRate = Double(chibi_engine_sample_rate(engine))
        voices = (0..<chibi_engine_voice_count(engine)).map { ChibiTTS.take(chibi_engine_voice_name(engine, $0)) ?? "voice \($0)" }
    }

    deinit {
        chibi_engine_free(engine)
    }

    /// Mono float samples at `sampleRate`.
    func speak(_ text: String, voice: Int, speed: Float) throws -> [Float] {
        var audio: UnsafeMutablePointer<Float>?
        var length = 0
        var error: UnsafeMutablePointer<CChar>?
        guard chibi_engine_speak(engine, text, UInt32(voice), speed, &audio, &length, &error) == 0, let audio else {
            throw Failure(message: ChibiTTS.take(error) ?? "chibi_engine_speak failed")
        }
        defer { chibi_audio_free(audio, length) }
        return Array(UnsafeBufferPointer(start: audio, count: length))
    }

    /// A string the library allocated, copied and freed.
    private static func take(_ pointer: UnsafeMutablePointer<CChar>?) -> String? {
        guard let pointer else { return nil }
        defer { chibi_string_free(pointer) }
        return String(cString: pointer)
    }
}
