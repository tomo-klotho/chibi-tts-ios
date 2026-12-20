#!/usr/bin/env bash
# chibi-ffi (chibi-tts + chibi-yomi) -> ChibiFFI.xcframework for the iPhone and the simulator on Apple silicon.
#   bash build-xcframework.sh
set -euo pipefail
cd "$(dirname "$0")"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
# The oldest iOS the library is built for; keep it at or below the app's deployment target.
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-17.0}"
TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim)
rustup target add "${TARGETS[@]}" >/dev/null
for t in "${TARGETS[@]}"; do
  cargo build --release --lib --manifest-path chibi-ffi/Cargo.toml --target "$t"
done
OUT=build/ChibiFFI.xcframework
rm -rf "$OUT"
xcodebuild -create-xcframework \
  -library chibi-ffi/target/aarch64-apple-ios/release/libchibi_ffi.a -headers chibi-ffi/include \
  -library chibi-ffi/target/aarch64-apple-ios-sim/release/libchibi_ffi.a -headers chibi-ffi/include \
  -output "$OUT"
ls -lh chibi-ffi/target/*/release/libchibi_ffi.a
echo "built $OUT"
