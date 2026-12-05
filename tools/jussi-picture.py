#!/usr/bin/env python3
"""Convert the Jussi Björling wallpaper to the `jussi` layout's portrait.

    python3 -I tools/jussi-picture.py SOURCE.png assets/jussi.bin [preview.png]

SOURCE is `wallpapers/nirux-wallpaper-jussi-4k.png` from the NIRUX Jussi
theme (nirucon/nirux-theme-jussi), artwork by Nicklas Rudolfsson, used with
permission for NIRUX (see docs/CREDITS.md). The crop keeps the head, the
shoulders and the vintage microphone, as wide as the layout's oval (W by H
samples). The result is one brightness byte per sample (0 dark, 255 light),
row by row, W*H bytes. NIRULOCK turns it into a halftone print in five to
six tones of the active theme at run time.

Needs Pillow. The conversion is deterministic: the same source gives the
same bytes.
"""
import hashlib
import sys

from PIL import Image, ImageFilter, ImageOps

W, H = 240, 176
# The crop in the 3840x2160 source: as wide as the oval (W:H), from the top
# of the hair to below the bow tie, the microphone at the lower right.
CROP = (1230, 60, 3670, 1844)


def convert(source):
    image = Image.open(source).convert("L")
    image = image.crop(CROP)
    image = image.resize((W, H), Image.LANCZOS)
    image = ImageOps.autocontrast(image, cutoff=(2, 0.5))
    image = image.filter(ImageFilter.UnsharpMask(radius=1.2, percent=70, threshold=2))
    return list(image.getdata())


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    data = bytes(convert(sys.argv[1]))
    with open(sys.argv[2], "wb") as f:
        f.write(data)
    print(f"{sys.argv[2]}: {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")
    if len(sys.argv) > 3:
        preview = Image.new("L", (W, H))
        preview.putdata(list(data))
        preview.resize((W * 3, H * 3), Image.NEAREST).save(sys.argv[3])


if __name__ == "__main__":
    main()
