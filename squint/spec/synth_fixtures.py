"""Synthesize the squint hash-stability fixtures (squint/SPEC.md §3).

Run with the reference environment (Pillow 13.0.0):

    python squint/spec/synth_fixtures.py squint/spec/fixtures

The committed fixture bytes are the contract; this script records how they
were made. Transparent regions cover saturated colours, so treating a
transparency key as alpha (compositing it onto black) changes every hash.
"""
from __future__ import annotations

import io
import struct
import sys
import zlib
from pathlib import Path

from PIL import Image, ImageDraw

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)


def save(im: Image.Image, name: str, **kw) -> None:
    buf = io.BytesIO()
    im.save(buf, **kw)
    (out / name).write_bytes(buf.getvalue())


def chunk(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(width: int, height: int, depth: int, colour_type: int, rows: bytes,
        trns: bytes | None = None) -> bytes:
    ihdr = struct.pack(">IIBBBBB", width, height, depth, colour_type, 0, 0, 0)
    extra = chunk(b"tRNS", trns) if trns is not None else b""
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + extra
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def base_rgb(w: int = 64, h: int = 48) -> Image.Image:
    im = Image.new("RGB", (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            px[x, y] = ((x * 255) // (w - 1), (y * 255) // (h - 1), ((x + y) * 7) % 256)
    d = ImageDraw.Draw(im)
    d.ellipse((w // 5, h // 5, w * 3 // 5, h * 4 // 5), fill=(250, 20, 30))
    d.rectangle((w * 3 // 5, h // 8, w - 3, h // 2), fill=(10, 240, 60))
    d.line((0, h - 1, w - 1, 0), fill=(255, 255, 0), width=3)
    return im


def pal(im: Image.Image, colors: int = 16) -> Image.Image:
    return im.quantize(colors=colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)


rgb = base_rgb()
W, H = rgb.size
p16 = pal(rgb, 16)
red_index = p16.getpixel((W * 2 // 5, H // 2))
green_index = p16.getpixel((W - 5, H // 4))
gray = rgb.convert("L")
key = gray.getpixel((W * 2 // 5, H // 2))
alpha = Image.linear_gradient("L").resize(rgb.size)
rgba = rgb.copy()
rgba.putalpha(alpha)

# --- PNG palette + tRNS (colour type 3) ------------------------------------
save(p16, "png-p-no-trns.png", format="PNG")
save(p16, "png-p-trns-single.png", format="PNG", transparency=red_index)
save(p16, "png-p-trns-multi.png", format="PNG",
     transparency=bytes(0 if i == red_index else (128 if i == green_index else 255) for i in range(16)))
save(p16, "png-p-trns-full.png", format="PNG", transparency=bytes((i * 17) % 256 for i in range(16)))
save(p16, "png-p4-trns-single.png", format="PNG", transparency=red_index, bits=4)
p2 = gray.point(lambda v: 255 if v > 110 else 0).convert("1").convert("P")
p2.putpalette([200, 30, 30, 20, 40, 220] + [0] * 762)
save(p2, "png-p1-trns.png", format="PNG", transparency=0, bits=1)

# --- PNG colour-key tRNS (colour types 0 and 2) ------------------------------
save(rgb, "png-rgb-trns.png", format="PNG", transparency=(250, 20, 30))
save(gray, "png-l-trns.png", format="PNG", transparency=key)
save(gray, "png-l.png", format="PNG")


def gray_lowbit(bits: int) -> bytes:
    gw, gh = 40, 30
    levels = (1 << bits) - 1
    rows = bytearray()
    for y in range(gh):
        rows.append(0)
        acc = nacc = 0
        for x in range(gw):
            v = ((x * 3 + y * 5) // 7 + (8 if (x - 20) ** 2 + (y - 15) ** 2 < 60 else 0)) % (levels + 1)
            acc, nacc = (acc << bits) | v, nacc + bits
            if nacc == 8:
                rows.append(acc)
                acc = nacc = 0
        if nacc:
            rows.append(acc << (8 - nacc))
    return png(gw, gh, bits, 0, bytes(rows), trns=struct.pack(">H", levels // 2 if levels > 1 else 1))


for bits in (1, 2, 4):
    (out / f"png-gray{bits}-trns.png").write_bytes(gray_lowbit(bits))

# --- LA / RGBA / 16-bit --------------------------------------------------------
save(Image.merge("LA", (gray, alpha)), "png-la.png", format="PNG")
save(rgba, "png-rgba.png", format="PNG")
g16 = Image.new("I;16", rgb.size)
g16.frombytes(b"".join(struct.pack("<H", (v * 257 + (i % 251)) & 0xFFFF)
                       for i, v in enumerate(gray.get_flattened_data())))
save(g16, "png-gray16.png", format="PNG")
rp, ap = rgb.load(), alpha.load()


def png16(colour_type: int, samples, name: str, trns: bytes | None = None) -> None:
    rows = bytearray()
    for y in range(H):
        rows.append(0)
        for x in range(W):
            for v in samples(x, y):
                rows += struct.pack(">H", min(v, 65535))
    (out / name).write_bytes(png(W, H, 16, colour_type, bytes(rows), trns))


png16(2, lambda x, y: [c * 257 + ((x * 31 + y) % 200) for c in rp[x, y]], "png-rgb16.png")
png16(6, lambda x, y: [c * 257 + ((x * 31 + y) % 200) for c in rp[x, y]] + [ap[x, y] * 257], "png-rgba16.png")
png16(4, lambda x, y: [gray.getpixel((x, y)) * 257 + 77, ap[x, y] * 257], "png-la16.png")
png16(2, lambda x, y: [c * 257 for c in rp[x, y]], "png-rgb16-trns.png",
      trns=struct.pack(">HHH", 250 * 257, 20 * 257, 30 * 257))
png16(0, lambda x, y: [gray.getpixel((x, y)) * 257], "png-gray16-trns.png", trns=struct.pack(">H", key * 257))

# --- GIF ------------------------------------------------------------------------
save(p16, "gif-opaque.gif", format="GIF")
save(p16, "gif-trns.gif", format="GIF", transparency=red_index)
frame2 = pal(base_rgb().transpose(Image.Transpose.FLIP_LEFT_RIGHT), 16)
save(p16, "gif-anim.gif", format="GIF", save_all=True, append_images=[frame2], duration=100, loop=0)
save(p16, "gif-anim-trns.gif", format="GIF", save_all=True, append_images=[frame2], duration=100,
     loop=0, transparency=red_index, disposal=2)


def local_table(src: bytes) -> bytes:
    """Move the global colour table into the first image descriptor."""
    b = bytearray(src)
    flags = b[10]
    n = 1 << ((flags & 7) + 1)
    table = bytes(b[13:13 + n * 3])
    b[10] = flags & 0x70
    del b[13:13 + n * 3]
    desc = b.index(b"\x2c", 13)
    b[desc + 9] = (b[desc + 9] & 0x40) | 0x80 | (flags & 7)
    b[desc + 10:desc + 10] = table
    return bytes(b)


(out / "gif-local-palette-trns.gif").write_bytes(local_table((out / "gif-trns.gif").read_bytes()))

frame = Image.new("P", (20, 10))
frame.putpalette([255, 0, 0, 0, 255, 0, 0, 0, 255, 250, 250, 20] + [0] * (252 * 3))
for y in range(10):
    for x in range(20):
        frame.putpixel((x, y), (x + y) % 4)


def offset_gif(name: str, **kw) -> None:
    """A 20x10 first frame at (5, 7) on a 40x30 screen, background index 3.

    Pillow fills the uncovered screen with the transparency index, else index
    0 (GifImagePlugin.load_prepare); the background index is never used.
    """
    buf = io.BytesIO()
    frame.save(buf, format="GIF", **kw)
    raw = bytearray(buf.getvalue())
    struct.pack_into("<HH", raw, 6, 40, 30)
    raw[11] = 3
    desc = raw.index(b"\x2c")
    while raw[desc + 5:desc + 9] != struct.pack("<HH", 20, 10):
        desc = raw.index(b"\x2c", desc + 1)
    struct.pack_into("<HH", raw, desc + 1, 5, 7)
    (out / name).write_bytes(bytes(raw))


offset_gif("gif-offset-frame-trns.gif", transparency=2)
offset_gif("gif-offset-frame.gif")

# A second GCE without the transparency flag before frame 0: Pillow keeps the
# first GCE's index (info["transparency"] is never cleared) and fills with it.
multi = bytearray((out / "gif-offset-frame-trns.gif").read_bytes())
gce = multi.index(b"\x21\xf9\x04")
multi[gce + 8:gce + 8] = b"\x21\xf9\x04\x00\x00\x00\x00\x00"
(out / "gif-offset-frame-multi-gce.gif").write_bytes(bytes(multi))

# --- BMP / JPEG / WebP / TIFF ----------------------------------------------------
save(rgb, "bmp-24.bmp", format="BMP")
save(p16.convert("P", palette=Image.Palette.ADAPTIVE, colors=256), "bmp-8pal.bmp", format="BMP")
save(rgb.convert("1"), "bmp-1.bmp", format="BMP")
save(gray, "bmp-l.bmp", format="BMP")
save(rgba, "bmp-32.bmp", format="BMP")
save(rgb, "jpeg-rgb.jpg", format="JPEG", quality=90)
save(gray, "jpeg-gray.jpg", format="JPEG", quality=90)
save(rgb.convert("CMYK"), "jpeg-cmyk.jpg", format="JPEG", quality=90)
save(rgba, "webp-rgba-lossless.webp", format="WEBP", lossless=True)
save(rgb, "tiff-rgb.tif", format="TIFF")
save(p16, "tiff-p.tif", format="TIFF")

for path in sorted(out.iterdir()):
    print(path.name, path.stat().st_size)
