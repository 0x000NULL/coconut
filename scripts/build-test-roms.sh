#!/bin/sh
# Build Coconut's own test ROMs (tests/roms/<name>/<name>.asm -> tests/roms/bin/<name>.a26) with
# the dasm pinned in scripts/dasm-pin.txt, and write tests/roms/bin/MANIFEST (sha1 of each ROM).
# scripts/build-test-roms.ps1 is the Windows twin. Needs curl, sha256sum, tar (Linux x64 or macOS).
#   sh scripts/build-test-roms.sh
# The ROMs are committed; CI rebuilds them and fails if they differ from the commit.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DASM="$(sh "$ROOT/scripts/dasm.sh")"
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
