#!/usr/bin/env bash
# Convert the canonical waterfall.ogg into a macOS-native format
# AVAudioFile can decode.
#
# AAC-in-M4A: smaller than WAV (~8 MB vs ~150 MB), Apple-native, and
# AVAudioEngine's PCM-buffer-with-`.loops` makes the seam sample-accurate
# regardless of any encoder padding.
#
# Only the macOS app carries the recording. The iOS app plays nothing but the
# live waterfall, which needs no asset.
#
# Run from `apps/apple/`:
#   ./scripts/build-asset.sh

set -euo pipefail

cd "$(dirname "$0")/.."           # → apps/apple
SOURCE="../web/public/sounds/waterfall.ogg"

OUT="CascadeMac/Resources/waterfall.m4a"

if ! command -v ffmpeg >/dev/null 2>&1; then
    cat <<'EOF' >&2
ffmpeg not found. Install with: brew install ffmpeg
EOF
    exit 1
fi

# Use a temp *directory* with a fixed filename rather than `mktemp -t
# <tmpl>.m4a`: BSD/macOS mktemp appends the random suffix AFTER the template,
# producing `cascade.XXXXXX.m4a.abc123`, which leaves ffmpeg unable to infer
# the muxer from the extension. A dir keeps the `.m4a` ending on every OS.
TMP_DIR="$(mktemp -d)"
TMP="$TMP_DIR/waterfall.m4a"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "→ converting $SOURCE → AAC m4a"
ffmpeg -y -i "$SOURCE" -c:a aac -b:a 128k -movflags +faststart "$TMP"

mkdir -p "$(dirname "$OUT")"
cp "$TMP" "$OUT"
echo "✓ Wrote $OUT ($(du -h "$OUT" | cut -f1))"
