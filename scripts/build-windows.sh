#!/usr/bin/env bash
# Cross-compiles FpsOverlay.exe for 64-bit Windows from Linux (or builds natively in MSYS2/Git
# Bash) and packages it with PresentMon, the licences and the README into dist/.
#
# Needs: rustup target x86_64-pc-windows-gnu and the mingw-w64 toolchain
#   (Ubuntu/Debian: apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET=x86_64-pc-windows-gnu
cd "$ROOT"

[ -s vendor/PresentMon-2.6.1-x64.exe ] && [ -s crates/fps-overlay/assets/fonts/JetBrainsMono-Regular.ttf ] \
  || ./scripts/fetch-assets.sh

rustup target add "$TARGET" >/dev/null
cargo test --workspace --quiet
# Static C runtime: the exe needs only system DLLs.
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static" \
  cargo build --release --target "$TARGET" -p fps-overlay

EXE="target/$TARGET/release/FpsOverlay.exe"
OUT="dist/FpsOverlay"
rm -rf "$OUT" dist/FpsOverlay-win-x64.zip
mkdir -p "$OUT/LICENSES"
cp "$EXE" "$OUT/"
cp vendor/PresentMon-2.6.1-x64.exe "$OUT/"
cp README.md "$OUT/README.md"
cp LICENSE "$OUT/LICENSES/FpsOverlay-MIT.txt"
cp vendor/PresentMon-LICENSE.txt "$OUT/LICENSES/PresentMon-MIT.txt"
for font in JetBrainsMono Inter Rajdhani Orbitron; do
  cp "crates/fps-overlay/assets/fonts/$font-OFL.txt" "$OUT/LICENSES/$font-OFL.txt"
done
CPUI_LICENSE="$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*cpui-0.1.4/LICENSE' | head -1)"
[ -n "$CPUI_LICENSE" ] && cp "$CPUI_LICENSE" "$OUT/LICENSES/cpui-Apache-2.0.txt"
[ -n "$CPUI_LICENSE" ] && cp "$(dirname "$CPUI_LICENSE")/NOTICE" "$OUT/LICENSES/cpui-NOTICE.txt"
python3 scripts/third_party.py > "$OUT/LICENSES/THIRD-PARTY-CRATES.txt"

(cd dist && zip -qr FpsOverlay-win-x64.zip FpsOverlay)
echo "built dist/FpsOverlay-win-x64.zip"
ls -l "$OUT" dist/FpsOverlay-win-x64.zip
