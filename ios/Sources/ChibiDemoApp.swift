import SwiftUI

@main
struct ChibiDemoApp: App {
    var body: some Scene {
        WindowGroup { ContentView() }
    }
}

struct ContentView: View {
    @State private var text = "こんにちは。これはチビTTSの試験です。明日の会議は何時からですか？"
    @State private var voices: [String] = []
    @State private var voice = 0
    @State private var speed = 1.0
    @State private var status = "モデルを読み込み中…"
    @State private var busy = true
    private let speaker = Speaker()
    @State private var player = Player()

    var body: some View {
        NavigationStack {
            Form {
                Section("テキスト") {
                    TextEditor(text: $text).frame(minHeight: 120)
                }
                Section("声") {
                    Picker("話者", selection: $voice) {
                        ForEach(voices.indices, id: \.self) { Text(voices[$0]).tag($0) }
                    }
                    VStack(alignment: .leading) {
                        Text("速さ \(speed, specifier: "%.2f")")
                        Slider(value: $speed, in: 0.5...2.0, step: 0.05)
                    }
                }
                Section {
                    Button(busy ? "処理中…" : "読み上げる") { Task { await speak() } }
                        .disabled(busy || voices.isEmpty)
                        .accessibilityIdentifier("speak")
                }
                Section("状態") {
                    Text(status).font(.footnote.monospacedDigit()).accessibilityIdentifier("status")
                }
            }
            .navigationTitle("chibi-tts")
        }
        .task { await load() }
    }

    private func load() async {
        do {
            let loaded = try await speaker.load()
            voices = loaded.voices
            status = String(format: "読み込み完了 %.2f 秒（話者: %@）", loaded.seconds, loaded.voices.joined(separator: ", "))
        } catch {
            status = "読み込みに失敗: \(error.localizedDescription)"
        }
        busy = false
    }

    private func speak() async {
        busy = true
        defer { busy = false }
        do {
            let spoken = try await speaker.speak(text, voice: voice, speed: Float(speed))
            status = String(format: "合成 %.3f 秒 / 音声 %.2f 秒 = %.1f 倍速", spoken.seconds, spoken.audioSeconds, spoken.realtime)
            try player.play(spoken.samples, sampleRate: spoken.sampleRate)
        } catch {
            status = "失敗: \(error.localizedDescription)"
        }
    }
}
