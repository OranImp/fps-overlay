#!/usr/bin/env bash
# Downloads the third-party assets the build embeds or ships next to the program:
#   - PresentMon (Intel, MIT): the frame-time collector, verified by SHA-256.
#   - The overlay fonts (SIL Open Font License) from the google/fonts repository, turned into
#     small static Regular/Bold files with tabular digits by make_fonts.py.
# Re-running is cheap: files already present are kept.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ASSETS="$ROOT/crates/fps-overlay/assets"
VENDOR="$ROOT/vendor"
WORK="$ROOT/target/assets-work"
mkdir -p "$ASSETS/fonts" "$VENDOR" "$WORK"

PRESENTMON_VERSION="2.6.1"
PRESENTMON_SHA256="809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a"
PRESENTMON="$VENDOR/PresentMon-$PRESENTMON_VERSION-x64.exe"

fetch() { # url dest
  if [ ! -s "$2" ]; then
    echo "download $1"
    curl -fsSL --retry 4 --retry-delay 2 -o "$2.part" "$1"
    mv "$2.part" "$2"
  fi
}

fetch "https://github.com/GameTechDev/PresentMon/releases/download/v$PRESENTMON_VERSION/PresentMon-$PRESENTMON_VERSION-x64.exe" "$PRESENTMON"
echo "$PRESENTMON_SHA256  $PRESENTMON" | sha256sum -c -
fetch "https://raw.githubusercontent.com/GameTechDev/PresentMon/main/LICENSE.txt" "$VENDOR/PresentMon-LICENSE.txt"

GF="https://raw.githubusercontent.com/google/fonts/main/ofl"
fetch "$GF/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf" "$WORK/JetBrainsMono-VF.ttf"
fetch "$GF/jetbrainsmono/OFL.txt" "$ASSETS/fonts/JetBrainsMono-OFL.txt"
fetch "$GF/inter/Inter%5Bopsz,wght%5D.ttf" "$WORK/Inter-VF.ttf"
fetch "$GF/inter/OFL.txt" "$ASSETS/fonts/Inter-OFL.txt"
fetch "$GF/orbitron/Orbitron%5Bwght%5D.ttf" "$WORK/Orbitron-VF.ttf"
fetch "$GF/orbitron/OFL.txt" "$ASSETS/fonts/Orbitron-OFL.txt"
fetch "$GF/rajdhani/Rajdhani-Medium.ttf" "$WORK/Rajdhani-Medium.ttf"
fetch "$GF/rajdhani/Rajdhani-Bold.ttf" "$WORK/Rajdhani-Bold.ttf"
fetch "$GF/rajdhani/OFL.txt" "$ASSETS/fonts/Rajdhani-OFL.txt"

# fonttools in a private virtual environment.
VENV="$ROOT/target/assets-venv"
if [ ! -x "$VENV/bin/python" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install --quiet "fonttools>=4.50" "opentype-feature-freezer>=1.32"
fi
"$VENV/bin/python" -I "$ROOT/scripts/make_fonts.py" "$WORK" "$ASSETS/fonts"
ls -l "$ASSETS/fonts"
