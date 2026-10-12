#!/usr/bin/env bash
# The M8 speed gate: `coconut --bench` on each exit title, best of two runs. Each row runs from
# power-on to a fixed frame with its input script and must end on the expected frame hash (the
# core is deterministic, so the hash is the same on every machine). Gate, per title, on the
# better of its two runs: p99 <= 16.7 ms (the 99th percentile frame time over frames 61..N) and
# fps >= the title's own frame rate (NTSC 59.92). worst and worst60 are reported, not gated.
#
#   scripts/bench-m8.sh ROMS      # ROMS: the folder holding the exit carts (COCONUT_ROMS)
#
# It builds the shipped profile first (`--profile dist`: fat LTO, one codegen unit, as
# release.yml does). Never judge speed under `--release`.
set -euo pipefail
roms="${1:?usage: scripts/bench-m8.sh ROMS}"
cd "$(dirname "$0")/.."
cargo build --profile dist -p coconut-frontend
coconut=target/dist/coconut
[ -x "$coconut" ] || coconut=target/dist/coconut.exe

# frames | input script ("-" for none) | cartridge | expected hash | what is on screen at the end
rows=(
  "3600|tests/inputs/listen-pitfall.toml|Pitfall! - Pitfall Harry's Jungle Adventure (USA).a26|842a005771836db4|Pitfall!: a minute of the run, the fall and the tunnels"
  "3720|tests/inputs/listen-pitfall2.toml|Pitfall II - Lost Caverns (USA).a26|86fb547578c07c5d|Pitfall II: a minute of the jungle and the river, DPC music playing"
  "3600|tests/inputs/reset-at-120.toml|Adventure (USA).a26|564a10974b628fa6|Adventure: GAME RESET, the gold castle"
  "3600|tests/inputs/reset-at-120.toml|Space Invaders (USA).a26|a4117d713bf058d3|Space Invaders: the game after GAME RESET"
  "2700|tests/inputs/listen-riverraid.toml|River Raid (USA).a26|f33542b53ba6b1de|River Raid: flying, shots, hits and crashes"
  "3600|tests/inputs/kaboom-paddle.toml|Kaboom! (USA).a26|15d5f99342e07a4c|Kaboom!: the paddle game"
  "3600|tests/inputs/reset-at-120.toml|Solaris (USA).a26|67e8a24f548f7930|Solaris: after GAME RESET (F6)"
)

fail=0
for row in "${rows[@]}"; do
  IFS='|' read -r frames input cart want what <<<"$row"
  args=(--bench "$frames")
  [ "$input" = "-" ] || args+=(--input "$input")
  best_p99=""
  best_fps=""
  for run in 1 2; do
    line=$("$coconut" "${args[@]}" "$roms/$cart")
    echo "run $run: $line"
    got=${line##*hash=}
    if [ "$got" != "$want" ]; then
      echo "  HASH MISMATCH ($what): got $got, want $want"
      fail=1
    fi
    p99=$(sed -n 's/.* p99=\([0-9.]*\)ms.*/\1/p' <<<"$line")
    fps=$(sed -n 's/.* fps=\([0-9.]*\) .*/\1/p' <<<"$line")
    if [ -z "$best_p99" ] || awk -v a="$p99" -v b="$best_p99" 'BEGIN { exit !(a < b) }'; then
      best_p99=$p99
      best_fps=$fps
    fi
  done
  if awk -v p="$best_p99" -v f="$best_fps" 'BEGIN { exit !(p <= 16.7 && f >= 59.92) }'; then
    echo "  PASS  $what: p99 ${best_p99}ms, ${best_fps} fps"
  else
    echo "  FAIL  $what: p99 ${best_p99}ms, ${best_fps} fps (gate: p99 <= 16.7ms, fps >= 59.92)"
    fail=1
  fi
done
exit $fail
