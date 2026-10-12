"""Measure the head of every SingleStepTests 6502 file: the bytes that hold its first 1000 cases.

Writes scripts/sst-files.txt (`<file> <bytes>` a line) for the commit in scripts/sst-pin.txt, and
leaves the heads in <tests dir>/65x02-head/6502/v1 as fetch-tests does. Re-run it only when the
pin moves:
    python scripts/sst-heads.py tools/tests

A case is one top-level `{...}` of the file's array; the head ends just after the 1000th one.
"""

import pathlib
import sys
import urllib.request

CASES = 1000
HERE = pathlib.Path(__file__).resolve().parent


def end_of_cases(data: bytes, n: int):
    """Byte offset just past the n-th complete top-level object, or None."""
    depth = 0
    seen = 0
    in_str = False
    for i, c in enumerate(data):
        if in_str:
            if c == 0x22:  # the names hold no escapes
                in_str = False
        elif c == 0x22:
            in_str = True
        elif c == 0x7B:
            depth += 1
        elif c == 0x7D:
            depth -= 1
            if depth == 0:
                seen += 1
                if seen == n:
                    return i + 1
    return None


def fetch(url: str, length: int) -> bytes:
    req = urllib.request.Request(url, headers={"Range": f"bytes=0-{length - 1}"})
    with urllib.request.urlopen(req) as r:
        return r.read()


def main():
    out_dir = pathlib.Path(sys.argv[1]) / "65x02-head" / "6502" / "v1"
    out_dir.mkdir(parents=True, exist_ok=True)
    sha = (HERE / "sst-pin.txt").read_text().split()[0]
    lines = []
    for op in range(256):
        name = f"{op:02x}.json"
        url = f"https://raw.githubusercontent.com/SingleStepTests/65x02/{sha}/6502/v1/{name}"
        size = 600_000
        while True:
            data = fetch(url, size)
            end = end_of_cases(data, CASES)
            if end is not None:
                break
            if len(data) < size:
                sys.exit(f"{name}: fewer than {CASES} cases")
            size *= 2
        (out_dir / name).write_bytes(data[:end])
        lines.append(f"{name} {end}")
        print(name, end, flush=True)
    with open(HERE / "sst-files.txt", "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
