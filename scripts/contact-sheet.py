"""Contact sheet of golden or compat PNGs for review (needs Pillow).

    python scripts/contact-sheet.py target/golden out.png [--cols 4] [--scale 2]

Each 160-wide frame is drawn at `scale` times its width and height (TIA pixels are about twice as
wide as tall, so a 2x2 tile on a 2x1 grid would distort; whole-number scales only, never smoothed),
with its file name above it. Tiles are laid out in name order.
"""

import argparse
import pathlib

from PIL import Image, ImageDraw


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dir")
    ap.add_argument("out")
    ap.add_argument("--cols", type=int, default=4)
    ap.add_argument("--scale", type=int, default=2)
    ap.add_argument("--only", default="", help="substring filter on file names")
    args = ap.parse_args()
    files = sorted(p for p in pathlib.Path(args.dir).glob("*.png") if args.only in p.name)
    if not files:
        raise SystemExit("no PNGs")
    ims = [Image.open(p).convert("RGB") for p in files]
    s = args.scale
    tw = max(i.width for i in ims) * s
    th = max(i.height for i in ims) * s
    label = 14
    rows = (len(ims) + args.cols - 1) // args.cols
    sheet = Image.new("RGB", (args.cols * (tw + 8) + 8, rows * (th + label + 8) + 8), (40, 40, 40))
    d = ImageDraw.Draw(sheet)
    for k, (p, im) in enumerate(zip(files, ims)):
        x = 8 + (k % args.cols) * (tw + 8)
        y = 8 + (k // args.cols) * (th + label + 8)
        d.text((x, y), p.stem, fill=(230, 230, 230))
        sheet.paste(im.resize((im.width * s, im.height * s), Image.NEAREST), (x, y + label))
    sheet.save(args.out)
    print(f"{args.out}: {len(ims)} tiles")


if __name__ == "__main__":
    main()
