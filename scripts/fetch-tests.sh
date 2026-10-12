#!/bin/sh
# Fetch the test data into a tests directory (CI; scripts/fetch-tests.ps1 is the Windows twin,
# with the same pins). Needs curl, sha256sum, git, tar. Licences: docs/CLEAN-ROOM.md.
#   sh scripts/fetch-tests.sh <tests dir>
#
# - SingleStepTests/65x02 (MIT) 6502/v1 at scripts/sst-pin.txt: the head of each file (its first
#   1000 cases, lengths in scripts/sst-files.txt) into <dir>/65x02-head/6502/v1 (108 MB).
# - Klaus Dormann's 6502 functional test (GPL-3.0; fetched, never committed): the 64K binary at a
#   pinned commit, SHA-256 checked, into <dir>/dormann.
# - ajoneil/missingno-vcs-tests (MIT) at a pinned commit into <dir>/missingno-vcs-tests, built
#   with the pinned dasm (its vcs.h/macro.h from the dasm release) for NTSC, PAL and SECAM.
set -eu
DIR="$1"
HERE="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$DIR"

# --- SingleStepTests 6502 heads
SST="$(head -n 1 "$HERE/sst-pin.txt" | tr -d '\r\n ')"
OUT="$DIR/65x02-head/6502/v1"
if [ -f "$OUT/.pin" ] && [ "$(cat "$OUT/.pin")" = "$SST" ]; then
    echo "SST 6502 heads: cached"
else
    mkdir -p "$OUT"
    n=0
    while read -r f bytes; do
        bytes="$(printf '%s' "$bytes" | tr -d '\r')"
        [ -n "$f" ] || continue
        curl -sSfL --retry 3 -r "0-$((bytes - 1))" -o "$OUT/$f" "https://raw.githubusercontent.com/SingleStepTests/65x02/$SST/6502/v1/$f"
        got="$(wc -c < "$OUT/$f" | tr -d ' ')"
        [ "$got" -eq "$bytes" ] || { echo "SST: $f: got $got bytes, expected $bytes" >&2; exit 1; }
        n=$((n + 1))
    done < "$HERE/sst-files.txt"
    echo "$SST" > "$OUT/.pin"
    echo "SST 6502 heads: $n files at $SST"
fi

# --- Dormann
DORMANN_REV=7954e2dbb49c469ea286070bf46cdd71aeb29e4b
DORMANN_SHA=fa12bfc761e6f9057e4cc01a665a7b800ff01ae91f598af1e39a1201d01953fd
BIN="$DIR/dormann/6502_functional_test.bin"
if [ -f "$BIN" ] && echo "$DORMANN_SHA  $BIN" | sha256sum -c --quiet - 2>/dev/null; then
    echo "Dormann: cached"
else
    mkdir -p "$DIR/dormann"
    curl -sSfL --retry 3 -o "$BIN" "https://raw.githubusercontent.com/Klaus2m5/6502_65C02_functional_tests/$DORMANN_REV/bin_files/6502_functional_test.bin"
    echo "$DORMANN_SHA  $BIN" | sha256sum -c --quiet - || { echo "Dormann: checksum mismatch" >&2; exit 1; }
    echo "Dormann: $DORMANN_REV"
fi

# --- missingno-vcs-tests
MISSINGNO_REV=891c079976a2f68033ca4af2fe2fd85aaf1906c9
M="$DIR/missingno-vcs-tests"
if [ "$(git -C "$M" rev-parse -q --verify HEAD 2>/dev/null)" != "$MISSINGNO_REV" ]; then
    rm -rf "$M"
    git init -q "$M"
    git -C "$M" fetch -q --depth 1 https://github.com/ajoneil/missingno-vcs-tests.git "$MISSINGNO_REV"
    git -C "$M" checkout -q --detach FETCH_HEAD
fi
DASM="$(sh "$HERE/dasm.sh")"
SYSINC="$(dirname "$DASM")/machines/atari2600"
built=0
for src in "$M"/roms/*/*.asm; do
    case "$(basename "$src")" in
        ar-*) continue ;; # Supercharger load images need the suite's Python wrapper: out of scope
    esac
    base="${src%.asm}"
    for region in ntsc pal secam; do
        out="${base}_$region.a26"
        if [ -f "$out" ] && [ "$out" -nt "$src" ]; then continue; fi
        case $region in
            ntsc) def="" ;;
            pal) def="-DPAL" ;;
            secam) def="-DSECAM" ;;
        esac
        "$DASM" "$src" -f3 "-I$M/include" "-I$SYSINC" $def "-o$out" > /dev/null || { echo "missingno: $src ($region) failed" >&2; exit 1; }
        built=$((built + 1))
    done
done
echo "missingno-vcs-tests: $MISSINGNO_REV ($built ROMs built)"
