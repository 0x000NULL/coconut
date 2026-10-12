"""Print a frame PNG's lit spans row by row (rows equal to the previous one are merged).

    python scripts/spans.py target/golden/hmove-values-screen.png [--bg 0,0,0]

A pixel is lit when it differs from the background colour (the most common colour, or --bg).
Each output line: first row-last row: x0-x1 (colour) ...  Used to check a test ROM's picture
against the columns its header documents.
"""

import collections
import sys

from PIL import Image


def main():
    im = Image.open(sys.argv[1]).convert("RGB")
    w, h = im.size
    px = im.load()
    bg = collections.Counter(px[x, y] for y in range(h) for x in range(w)).most_common(1)[0][0]
    if "--bg" in sys.argv:
        bg = tuple(int(v) for v in sys.argv[sys.argv.index("--bg") + 1].split(","))
    prev, start = None, 0
    rows = []
    for y in range(h):
        spans = []
        x = 0
        while x < w:
            if px[x, y] != bg:
                c = px[x, y]
                x0 = x
                while x < w and px[x, y] == c:
                    x += 1
                spans.append(f"{x0}-{x - 1}" + (f"#{c[0]:02x}{c[1]:02x}{c[2]:02x}" if "--colour" in sys.argv else ""))
            else:
                x += 1
        key = " ".join(spans)
        if key != prev:
            if prev is not None:
                rows.append((start, y - 1, prev))
            prev, start = key, y
    rows.append((start, h - 1, prev))
    for a, b, k in rows:
        print(f"{a:3}-{b:3}: {k}")


if __name__ == "__main__":
    main()
