#!/bin/sh
# Build Coconut's own test ROMs (tests/roms/<name>/<name>.asm -> tests/roms/bin/<name>.a26) with
# the dasm pinned in scripts/dasm-pin.txt, and write tests/roms/bin/MANIFEST (sha1 of each ROM).
# scripts/build-test-roms.ps1 is the Windows twin. Needs curl, sha256sum, tar (Linux x64 or macOS).
#   sh scripts/build-test-roms.sh
# The ROMs are committed; CI rebuilds them and fails if they differ from the commit.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PIN="$ROOT/scripts/dasm-pin.txt"
VER="$(grep -v '^#' "$PIN" | head -n 1 | tr -d '\r')"
case "$(uname -s)" in
    Darwin) PLAT=osx-x64 ;;
    *) PLAT=linux-x64 ;;
esac
set -- $(grep "^$PLAT " "$PIN" | tr -d '\r')
ASSET="$2"
SHA="$3"
DASM_DIR="$ROOT/tools/dasm-$VER-$PLAT"
DASM="$DASM_DIR/dasm"
if [ ! -x "$DASM" ]; then
    tmp="$(mktemp -d)"
    curl -fsSL --retry 3 -o "$tmp/$ASSET" "https://github.com/dasm-assembler/dasm/releases/download/$VER/$ASSET"
    echo "$SHA  $tmp/$ASSET" | sha256sum -c --quiet - || { echo "dasm: checksum mismatch" >&2; exit 1; }
    mkdir -p "$DASM_DIR"
    tar -xzf "$tmp/$ASSET" -C "$DASM_DIR"
    rm -rf "$tmp"
fi
BIN="$ROOT/tests/roms/bin"
mkdir -p "$BIN"
: > "$BIN/MANIFEST.tmp"
for dir in "$ROOT"/tests/roms/*/; do
    name="$(basename "$dir")"
    [ -f "$dir/$name.asm" ] || continue
    (cd "$dir" && "$DASM" "$name.asm" -f3 -I../common "-o$BIN/$name.a26" > /dev/null) || { echo "dasm: $name failed" >&2; exit 1; }
    (cd "$BIN" && sha1sum "$name.a26" | sed 's/ \*/  /') >> "$BIN/MANIFEST.tmp"
    echo "built $name.a26"
done
mv "$BIN/MANIFEST.tmp" "$BIN/MANIFEST"
