#!/bin/sh
# Prints the path of the pinned dasm (scripts/dasm-pin.txt), downloading and checking it into
# tools/dasm-<version>-<platform> first if needed. Its machines/atari2600 headers (vcs.h, macro.h)
# sit beside it; only third-party test ROMs use them, never Coconut's own.
#   DASM="$(sh scripts/dasm.sh)"
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PIN="$ROOT/scripts/dasm-pin.txt"
VER="$(grep -v '^#' "$PIN" | head -n 1 | tr -d '\r')"
case "$(uname -s)" in
    Darwin) PLAT=osx-x64 ;;
    Linux) PLAT=linux-x64 ;;
    MINGW* | MSYS* | CYGWIN*)
        echo "dasm.sh: this is Windows; use the PowerShell twins (pwsh -File scripts/fetch-tests.ps1, scripts/build-test-roms.ps1)" >&2
        exit 1
        ;;
    *) PLAT=linux-x64 ;;
esac
set -- $(grep "^$PLAT " "$PIN" | tr -d '\r')
ASSET="$2"
SHA="$3"
DIR="$ROOT/tools/dasm-$VER-$PLAT"
if [ ! -x "$DIR/dasm" ]; then
    tmp="$(mktemp -d)"
    curl -fsSL --retry 3 -o "$tmp/$ASSET" "https://github.com/dasm-assembler/dasm/releases/download/$VER/$ASSET"
    echo "$SHA  $tmp/$ASSET" | sha256sum -c --quiet - >&2 || { echo "dasm: checksum mismatch" >&2; exit 1; }
    mkdir -p "$DIR"
    tar -xzf "$tmp/$ASSET" -C "$DIR"
    rm -rf "$tmp"
fi
echo "$DIR/dasm"
