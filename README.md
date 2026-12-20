# chibi-tts-ios

> **非公式のラッパーです。** chibi-tts / chibi-yomi / chibi-runtime の作者（simulacra-inc、Sakasegawa）とは関係がなく、公認も受けていません。モデルと chibi-runtime についての問い合わせは、このリポジトリではなく元のプロジェクトへどうぞ。
>
> *Unofficial wrapper. Not affiliated with or endorsed by simulacra-inc or the authors of chibi-tts, chibi-yomi and chibi-runtime.*

日本語の小型TTS [chibi-tts](https://huggingface.co/simulacra-inc/chibi-tts) を、ブラウザの外（iOSアプリなど）から使うためのラッパー。推論には [chibi-runtime](https://github.com/simulacra-inc/chibi-runtime) の Rust コードを使う（submodule、コミット固定）。submodule は、chibi-runtime 0.2.0 に整数の積の SDOT 版（aarch64）を足した[フォーク](https://github.com/tomo-klotho/chibi-runtime/tree/neon-dotprod)を指す。出力は本家とビット単位で同じで、iPhone 14 では yamato が 16 倍速から 33 倍速になった。

- **`chibi-ffi/`**: chibi-tts と chibi-yomi を1つのライブラリにまとめ、「テキスト→24 kHzの音声」を C ABI（[`include/chibi.h`](chibi-ffi/include/chibi.h)）で提供する。プラットフォームには依存しない。
  - JS にしかなかったフロントエンド（読みから音素への変換、無声化、文分割）は Rust に移植した。結果は JS 版と一致することを確認済み。
- **`build-xcframework.sh`**: `build/ChibiFFI.xcframework` を作る（iOS 17.0以上、実機とシミュレータ）。
- **`ios/`**: SwiftUI のデモアプリ。Swift のラッパーは [`ChibiTTS.swift`](ios/Sources/ChibiTTS.swift)、合成と再生は [`Speaker.swift`](ios/Sources/Speaker.swift)。

速度（スカラー実装、約5〜6秒の文）: iPhone 14 実機で約25〜27倍速。

## 使い方

```bash
git clone --recursive <this repository>
bash setup.sh               # submodule、モデル（約10 MB、SHA-256検証）、Macでの速度測定
bash build-xcframework.sh   # build/ChibiFFI.xcframework
cd ios && xcodegen generate # ChibiDemo.xcodeproj（コミット済みのものを使ってもよい）
```

実機で動かすには署名チームが要る。`ios/Config/Local.xcconfig`（git の対象外）に `DEVELOPMENT_TEAM = <チームID>` と書くか、Xcode の Signing & Capabilities で選ぶ。

## C API

```c
ChibiEngine *e = chibi_engine_new("chibi-tts-int4.gguf", "chibi-yomi-int4.gguf", "words.tsv", &error);
float *audio; size_t length;
chibi_engine_speak(e, "こんにちは。", 0 /* voice */, 1.0f /* speed */, &audio, &length, &error);
// audio: mono float, chibi_engine_sample_rate(e) Hz
chibi_audio_free(audio, length);
chibi_engine_free(e);
```

1つのエンジンを、同時に複数のスレッドから呼ばないこと（Swift側では actor にまとめている）。

## 検証

```bash
cd chibi-ffi
cargo run --release --example dump -- ../models ../chibi-runtime/test/layer1.json tools/texts.json /tmp/dump.json
node tools/compare.mjs /tmp/dump.json   # Rust の移植と js/frontend.js の結果を照合する
cargo run --release --example speak -- ../models out.wav 0 "今日はいい天気ですね。"
cargo run --release --example raw -- ../models /tmp/a "今日はいい天気ですね。"   # 各声の float32 をそのまま書く。ランタイムを替えたら cmp で新旧を比べる
```

## ライセンス

このリポジトリのコードは Apache-2.0（[LICENSE](LICENSE)）。依存の詳細は [NOTICE](NOTICE) を参照。chibi-runtime とモデルは Apache-2.0（Sakasegawa）。アプリに組み込むときは、これらと追加した依存のライセンス表記を載せること。
