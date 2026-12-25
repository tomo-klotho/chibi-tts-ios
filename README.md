# chibi-tts-ios

> **非公式のラッパーです。** chibi-tts / chibi-yomi / chibi-runtime の作者（simulacra-inc、Sakasegawa）とは関係がなく、公認も受けていません。モデルと chibi-runtime についての問い合わせは、このリポジトリではなく元のプロジェクトへどうぞ。
>
> *Unofficial wrapper. Not affiliated with or endorsed by simulacra-inc or the authors of chibi-tts, chibi-yomi and chibi-runtime.*

日本語の小型 TTS [chibi-tts](https://huggingface.co/simulacra-inc/chibi-tts) を、iOS アプリの中で動かすためのライブラリとデモアプリ。

- **オフライン**: 漢字かな交じりの文章を、端末の中だけで音声にする。通信は要らない。
- **小さい**: モデルは合わせて約 10 MB。デモアプリ全体（モデル込み）で約 11 MB。
- **速い**: iPhone 14 で実時間の約 33 倍。5.5 秒の文を 0.17 秒で合成する。
- **2つの声**: yamato と mio。出力は 24 kHz のモノラル。

| 環境 | 合成 / 音声 | 速さ |
|---|---|---|
| iPhone 14（A15） | 0.166 秒 / 5.54 秒 | 33.3 倍速 |
| Mac（Apple silicon、`examples/bench`） | 0.311 秒 / 8.34 秒 | 26.8 倍速 |

## しくみ

読み（chibi-yomi）と音声合成（chibi-tts）は、[chibi-runtime](https://github.com/simulacra-inc/chibi-runtime) の Rust コードで動く。本家はブラウザ（WebAssembly）向けなので、次の2つをこのリポジトリで足している。

- **フロントエンドの移植**: 本家では JavaScript にしかない、読みから音素への変換・無声化・文の分割を Rust に移した。結果が JS 版と一致することを確かめている。
- **ARM 向けの高速化**: chibi-runtime の整数の積（0.2.0 以降）は、ブラウザ以外ではスカラーで動くため iPhone で遅かった。NEON の内積命令（SDOT）で計算する版を[フォーク](https://github.com/tomo-klotho/chibi-runtime/tree/neon-dotprod)に足し、submodule はそのフォーク（本家 0.6.0 を取り込み済み）を指している。出力は本家とビット単位で同じ。SDOT のない A12（iPhone XS / XR）では、実行時に判定してスカラー版で動く。

```
Swift（ChibiTTS.swift）
  └─ C ABI（chibi-ffi/include/chibi.h）
       └─ chibi-ffi（Rust、静的ライブラリ）
            ├─ フロントエンド（JS からの移植）
            └─ chibi-runtime（submodule）: chibi-yomi、chibi-tts
```

## 必要なもの

- Apple silicon の Mac、Xcode
- [rustup](https://rustup.rs)（iOS 用のターゲットは `build-xcframework.sh` が入れる）
- [XcodeGen](https://github.com/yonaskolb/XcodeGen)（`ios/project.yml` を変えたときだけ）
- 動かす端末: iOS 17 以上

## デモアプリを動かす

```bash
git clone --recursive https://github.com/tomo-klotho/chibi-tts-ios.git
cd chibi-tts-ios
bash setup.sh               # submodule、モデル（Hugging Face から取得して SHA-256 を検証）、Mac での速度測定
bash build-xcframework.sh   # build/ChibiFFI.xcframework（実機用とシミュレータ用）
open ios/ChibiDemo.xcodeproj
```

実機で動かすには署名チームが要る。`ios/Config/Local.xcconfig`（git の対象外）に `DEVELOPMENT_TEAM = <チームID>` と書くか、Xcode の Signing & Capabilities で選ぶ。

アプリでは文章を入れ、声と速さを選んで「読み上げる」を押す。下に「合成 X 秒 / 音声 Y 秒 = Z 倍速」が出る。

## 自分のアプリに組み込む

1. `build/ChibiFFI.xcframework` をターゲットに追加する。静的ライブラリなので **Do Not Embed** にする。
2. `models/` の3つのファイル（`chibi-tts-int4.gguf`、`chibi-yomi-int4.gguf`、`words.tsv`）をバンドルのリソースに入れる。
3. [`ios/Sources/ChibiTTS.swift`](ios/Sources/ChibiTTS.swift) をコピーする。合成をメインスレッドの外で行う actor と、AVAudioEngine で鳴らす部分は [`Speaker.swift`](ios/Sources/Speaker.swift) にある。

```swift
let url = { Bundle.main.url(forResource: $0, withExtension: $1)! }
let tts = try ChibiTTS(tts: url("chibi-tts-int4", "gguf"), yomi: url("chibi-yomi-int4", "gguf"),
                       words: url("words", "tsv"))
let samples = try tts.speak("今日はいい天気ですね。", voice: 0, speed: 1.0)  // [Float]、tts.sampleRate Hz
```

注意:

- 1つの `ChibiTTS` を同時に複数のスレッドから呼ばないこと。デモでは actor（`Speaker`）にまとめている。
- 合成は呼び出したスレッドで最後まで走る。長い文章は、文ごとに分けて合成しながら再生すると最初の音が早く出る。
- chibi-yomi が一度に読めるのは 512 文字まで。それより長い文は、読点などで自動的に分けて読む。
- 記号だけなど、読むもののない文は、JS 版と同じく黙って飛ばされる。
- モデルの読み込みは iPhone で 0.05 秒ほど。アプリの起動時に1回だけ行えばよい。

## C API

Swift 以外から使うときは [`chibi-ffi/include/chibi.h`](chibi-ffi/include/chibi.h) を直接呼ぶ。

```c
char *error = NULL;
ChibiEngine *e = chibi_engine_new("chibi-tts-int4.gguf", "chibi-yomi-int4.gguf", "words.tsv", &error);
float *audio; size_t length;
chibi_engine_speak(e, "こんにちは。", 0 /* voice */, 1.0f /* speed */, &audio, &length, &error);
// audio: mono float, chibi_engine_sample_rate(e) Hz
chibi_audio_free(audio, length);
chibi_engine_free(e);
// 失敗すると error に文字列が入る。chibi_string_free で解放する
```

## リポジトリの構成

| パス | 中身 |
|---|---|
| `chibi-ffi/` | chibi-tts と chibi-yomi を1つの静的ライブラリにまとめ、C ABI で出す Rust クレート。プラットフォームには依存しない |
| `build-xcframework.sh` | `build/ChibiFFI.xcframework` を作る（iOS 17.0 以上、実機とシミュレータ） |
| `ios/` | SwiftUI のデモアプリ。`project.yml` から XcodeGen で作ったプロジェクトもコミット済み |
| `setup.sh` | submodule とモデルを取ってくる |
| `chibi-runtime/` | submodule（[フォーク](https://github.com/tomo-klotho/chibi-runtime/tree/neon-dotprod)、コミット固定） |

## 検証

```bash
cd chibi-ffi
cargo run --release --example dump -- ../models ../chibi-runtime/test/layer1.json tools/texts.json /tmp/dump.json
node tools/compare.mjs /tmp/dump.json   # Rust の移植と js/frontend.js の結果を照合する
cargo run --release --example speak -- ../models out.wav 0 "今日はいい天気ですね。"
cargo run --release --example raw -- ../models /tmp/a "今日はいい天気ですね。"   # 各声の float32 をそのまま書く。ランタイムを替えたら cmp で新旧を比べる
cargo run --release --example bench -- ../models/chibi-tts-int4.gguf
```

## ライセンス

このリポジトリのコードは Apache-2.0（[LICENSE](LICENSE)）。依存の詳細は [NOTICE](NOTICE) を参照。chibi-runtime とモデルは Apache-2.0（Sakasegawa）。アプリに組み込むときは、これらと追加した依存のライセンス表記を載せること。
