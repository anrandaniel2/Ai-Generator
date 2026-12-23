#!/usr/bin/env python3
"""Pictures of effects, eight to a sheet with their names.   sheet.py OUT_STEM FILE..."""
import os, sys
from PIL import Image, ImageDraw

out, files = sys.argv[1], sys.argv[2:]
for n in range(0, len(files), 8):
    page = Image.new("RGB", (1280, 4 * 340), "black")
    for i, f in enumerate(files[n:n + 8]):
        pic = Image.open(f).convert("RGB")
        pic.thumbnail((636, 320))
        x, y = i % 2 * 640, i // 2 * 340
        page.paste(pic, (x, y + 16))
        ImageDraw.Draw(page).text((x + 4, y + 2), os.path.basename(f)[3:-4], "white")
    page.save(f"{out}-{n // 8 + 1:02}.jpg", quality=82)
