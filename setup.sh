#!/usr/bin/env bash
# Gets what this repository builds from: chibi-runtime (the submodule, at its pinned commit) and the models
# (int4 GGUF files and chibi-yomi's English dictionary from Hugging Face, checked by SHA-256), then measures the
# native speed on this Mac.
#   bash setup.sh
set -euo pipefail
cd "$(dirname "$0")"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

echo "== 1. 前提の確認"
command -v cargo >/dev/null || { echo "cargo がありません。https://rustup.rs から Rust を入れてください"; exit 1; }
xcrun --sdk iphoneos --show-sdk-path >/dev/null || { echo "Xcode (iOS SDK) が見つかりません"; exit 1; }
cargo --version; xcodebuild -version | sed -n 1p

echo "== 2. chibi-runtime（submodule）"
git submodule update --init chibi-runtime
git -C chibi-runtime log --oneline -1

echo "== 3. モデルを Hugging Face から取得して SHA-256 を検証"
mkdir -p models
fetch() { # url sha256 out
  [ -f "$3" ] || curl -fL --retry 3 -o "$3" "$1"
  echo "$2  $3" | shasum -a 256 -c -
}
fetch "https://huggingface.co/simulacra-inc/chibi-tts/resolve/f1d97065f3bd87586e2af41aef24e9acc8569c95/chibi-runtime/chibi-tts-int4.gguf" \
      1679d028b8a70e3fe5838b1b96be94ec3f97dd375dfd7122b038b9cdd1004fe2 models/chibi-tts-int4.gguf
fetch "https://huggingface.co/simulacra-inc/chibi-yomi/resolve/d76d99c3c193db5bdd3086cb1723e80fb70749fd/chibi-runtime/chibi-yomi-int4.gguf" \
      a3257c28c7c8666c9918bcd59e9865098d94382af58bb515198816bade85a873 models/chibi-yomi-int4.gguf
fetch "https://huggingface.co/simulacra-inc/chibi-yomi/resolve/d76d99c3c193db5bdd3086cb1723e80fb70749fd/words.tsv" \
      81fe65501b38d1428b8b23b721163d4cd80a2add9789f30fa1b66f799c0e5c3e models/words.tsv

echo "== 4. このMacでのネイティブ速度（スカラー実装）"
cargo run --release -q --manifest-path chibi-ffi/Cargo.toml --example bench -- models/chibi-tts-int4.gguf

echo "完了。次は bash build-xcframework.sh で iOS 用のライブラリを作る。"
