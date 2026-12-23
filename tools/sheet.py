#!/usr/bin/env python3
"""Pictures of effects, twelve to a sheet with their names, and the best moment
of each as one small picture for the app.   sheet.py OUT_STEM FILE..."""
import json, os, sys
from PIL import Image, ImageDraw, ImageStat

out, files = sys.argv[1], sys.argv[2:]
for n in range(0, len(files), 12):
    page = Image.new("RGB", (1278, 4 * 340), "black")
    for i, f in enumerate(files[n:n + 12]):
        pic = Image.open(f).convert("RGB")
        pic.thumbnail((424, 320))
        x, y = i % 3 * 426, i // 3 * 340
        page.paste(pic, (x, y + 16))
        ImageDraw.Draw(page).text((x + 4, y + 2), os.path.basename(f)[3:-4], "white")
    page.save(f"{out}-{n // 12 + 1:02}.jpg", quality=82)

# The app's: ten in a row, in the library's order. A frame is 420x320, two in
# a row with 6 between them.
keys = [e["key"] for e in json.load(open("library/vfx.json"))["effects"]]
by = {os.path.basename(f)[3:-4]: f for f in files}
small = Image.new("RGB", (960, 96 * ((len(keys) + 9) // 10)), "#202227")
for i, k in enumerate(keys):
    if k not in by:
        print("no picture of", k)
        continue
    pic = Image.open(by[k]).convert("RGB")
    best = None
    for y in range(0, pic.height - 300, 326):
        for x in (0, 426):
            if x + 420 > pic.width:
                continue
            crop = pic.crop((x + 80, y + 20, x + 340, y + 280))
            told = sum(ImageStat.Stat(crop).stddev)
            if best is None or told > best[0]:
                best = (told, crop)
    print(f"{k} {best[0]:.0f}")
    small.paste(best[1].resize((96, 96), Image.LANCZOS), (i % 10 * 96, i // 10 * 96))
small.save(f"{out}-small.png")
