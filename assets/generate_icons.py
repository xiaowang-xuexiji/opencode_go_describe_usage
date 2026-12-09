#!/usr/bin/env python3
"""Rasterize the OpenCode Go usage-gauge mark into the Windows icon + a preview.

Stdlib only (math, os, struct, zlib, hashlib). No PIL, no cairo, no network.

    python assets/generate_icons.py

Writes:
    assets/app.ico          9 entries, 16..256 px, 32bpp BGRA DIB, AND mask
    assets/logo-preview.png 256 px and 32 px side by side on #0D1117, plus a
                            3x nearest-neighbour strip of the small sizes

The geometry below is the single source of truth shared with assets/logo.svg
(256 px design space) and with assets/logo-spec.md (GDI integer contract).
Output is deterministic: no timestamps, no locale, no dict-ordering surprises.
"""

import hashlib
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ICO_PATH = os.path.join(HERE, "app.ico")
PREVIEW_PATH = os.path.join(HERE, "logo-preview.png")

# ---------------------------------------------------------------- palette ---
BACKGROUND = (0x0D, 0x11, 0x17)  # window background (preview only)
CARD = (0x16, 0x1B, 0x22)        # tile fill
BORDER = (0x21, 0x26, 0x2D)      # tile border + ring track
ACCENT = (0x2F, 0x81, 0xF7)      # gauge arc + centre dot

# -------------------------------------------------------------- geometry ----
# Arc starts at 12 o'clock and sweeps clockwise: 234 deg = 65% of 360.
ARC_SWEEP_DEGREES = 234.0
SUPERSAMPLE = 4  # 16 samples per output pixel

# size: (tile_radius, border_width, ring_outer, ring_inner, dot_radius)
# 16/20 are the compact optical variant: no border, proportionally thicker ring.
GEOMETRY = {
    16: (4, 0, 6, 4, 1),
    20: (5, 0, 7, 5, 2),
    24: (5, 1, 8, 6, 2),
    32: (7, 1, 11, 8, 3),
    40: (9, 1, 14, 9, 3),
    48: (11, 1, 17, 11, 4),
    64: (14, 1, 22, 15, 5),
    128: (28, 2, 44, 30, 10),
    256: (56, 4, 88, 60, 20),
}
SIZES = tuple(sorted(GEOMETRY))


def inside_rounded_rect(x, y, left, top, right, bottom, radius):
    """Point-in-rounded-rectangle test (radius is the corner radius)."""
    if x < left or x > right or y < top or y > bottom:
        return False
    dx = max(left + radius - x, 0.0, x - (right - radius))
    dy = max(top + radius - y, 0.0, y - (bottom - radius))
    return dx * dx + dy * dy <= radius * radius


def make_sampler(size):
    """Point-sampler for one size: returns an RGB tuple, or None if the
    sub-pixel falls outside the rounded tile."""
    tile_radius, border, ring_outer, ring_inner, dot_radius = GEOMETRY[size]
    centre = size / 2.0
    outer_sq = ring_outer * ring_outer
    inner_sq = ring_inner * ring_inner
    dot_sq = dot_radius * dot_radius
    edge = float(size)

    def sample(x, y):
        if not inside_rounded_rect(x, y, 0.0, 0.0, edge, edge, tile_radius):
            return None
        if border:
            lo, hi = float(border), edge - border
            if not inside_rounded_rect(x, y, lo, lo, hi, hi, tile_radius - border):
                return BORDER
        dx = x - centre
        dy = y - centre
        distance_sq = dx * dx + dy * dy
        if distance_sq <= dot_sq:
            return ACCENT
        if inner_sq <= distance_sq <= outer_sq:
            # clockwise angle from 12 o'clock, 0 <= angle < 360
            angle = math.degrees(math.atan2(dx, -dy)) % 360.0
            if angle <= ARC_SWEEP_DEGREES:
                return ACCENT
            return BORDER
        return CARD

    return sample


def render(size):
    """Return rows of (r, g, b, a) tuples, top-down, at the requested size."""
    sample = make_sampler(size)
    pixels = []
    step = 1.0 / SUPERSAMPLE
    samples = SUPERSAMPLE * SUPERSAMPLE
    for py in range(size):
        row = []
        for px in range(size):
            red = green = blue = covered = 0
            for sy in range(SUPERSAMPLE):
                y = py + (sy + 0.5) * step
                for sx in range(SUPERSAMPLE):
                    x = px + (sx + 0.5) * step
                    colour = sample(x, y)
                    if colour is None:
                        continue
                    red += colour[0]
                    green += colour[1]
                    blue += colour[2]
                    covered += 1
            if covered == 0:
                row.append((0, 0, 0, 0))
            else:
                row.append((
                    (red + covered // 2) // covered,
                    (green + covered // 2) // covered,
                    (blue + covered // 2) // covered,
                    (covered * 255 + samples // 2) // samples,
                ))
        pixels.append(row)
    return pixels


# ------------------------------------------------------------------- ICO ----
def dib_bytes(pixels):
    """BITMAPINFOHEADER + bottom-up BGRA XOR bitmap + zero AND mask."""
    height = len(pixels)
    width = len(pixels[0])
    row_bytes = width * 4
    xor_size = row_bytes * height
    mask_stride = ((width + 31) // 32) * 4
    mask_size = mask_stride * height
    header = struct.pack(
        "<IiiHHIIiiII",
        40,              # biSize
        width,           # biWidth
        height * 2,      # biHeight: XOR + AND halves
        1,               # biPlanes
        32,              # biBitCount
        0,               # biCompression = BI_RGB
        xor_size + mask_size,  # biSizeImage
        0, 0,            # biXPelsPerMeter, biYPelsPerMeter
        0, 0,            # biClrUsed, biClrImportant
    )
    xor = bytearray()
    for row in reversed(pixels):
        for r, g, b, a in row:
            xor += bytes((b, g, r, a))
    mask = bytes(mask_size)  # fully opaque tile: every mask bit is 0
    return header + bytes(xor) + mask


def build_ico(images):
    count = len(images)
    entries = bytearray()
    blobs = []
    offset = 6 + 16 * count
    for size in SIZES:
        blob = dib_bytes(images[size])
        blobs.append(blob)
        entries += struct.pack(
            "<BBBBHHII",
            0 if size == 256 else size,
            0 if size == 256 else size,
            0, 0, 1, 32, len(blob), offset,
        )
        offset += len(blob)
    return struct.pack("<HHH", 0, 1, count) + bytes(entries) + b"".join(blobs)


def verify_ico(data):
    """Parse our own output and assert the container is well formed."""
    reserved, kind, count = struct.unpack_from("<HHH", data, 0)
    assert (reserved, kind) == (0, 1), "bad ICONDIR"
    assert count == len(SIZES), "wrong entry count"
    offset = 6
    lines = []
    for index in range(count):
        (w, h, colours, res, planes, bits, length, image_offset) = struct.unpack_from(
            "<BBBBHHII", data, offset)
        offset += 16
        declared_w = 256 if w == 0 else w
        declared_h = 256 if h == 0 else h
        assert declared_w == SIZES[index] == declared_h, "entry size mismatch"
        assert (colours, res, planes, bits) == (0, 0, 1, 32), "bad entry fields"
        assert image_offset + length <= len(data), "entry exceeds file"
        bi_size, bi_w, bi_h, bi_planes, bi_bits = struct.unpack_from(
            "<IiiHH", data, image_offset)
        assert bi_size == 40 and bi_planes == 1 and bi_bits == 32, "bad DIB header"
        assert bi_w == declared_w and bi_h == declared_h * 2, "bad DIB dimensions"
        expected = (declared_w * 4 + (((declared_w + 31) // 32) * 4)) * declared_h
        assert length == 40 + expected, "bad image byte count"
        lines.append(
            "  {:>3}px  entry w/h={}/{}  DIB {}x{}  bytes={}  offset={}".format(
                declared_w, w or 256, h or 256, bi_w, bi_h, length, image_offset))
    return lines


# ------------------------------------------------------------------- PNG ----
def png_bytes(width, height, rows):
    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF))

    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)  # 8-bit RGB
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def preview(images):
    width, height = 360, 424
    canvas = [[BACKGROUND for _ in range(width)] for _ in range(height)]

    def blit(px, x0, y0, zoom=1):
        for y, row in enumerate(px):
            for x, (r, g, b, a) in enumerate(row):
                if a == 0:
                    continue
                ty, tx = y0 + y * zoom, x0 + x * zoom
                for dy in range(zoom):
                    for dx in range(zoom):
                        base = canvas[ty + dy][tx + dx]
                        blended = (
                            (r * a + base[0] * (255 - a) + 127) // 255,
                            (g * a + base[1] * (255 - a) + 127) // 255,
                            (b * a + base[2] * (255 - a) + 127) // 255,
                        )
                        canvas[ty + dy][tx + dx] = blended

    blit(images[256], 24, 24)
    blit(images[32], 304, 24)
    blit(images[24], 304, 72)
    blit(images[20], 304, 104)
    blit(images[16], 304, 132)
    # 3x nearest-neighbour strip: 16, 20, 24, 32 px as they really look.
    blit(images[16], 24, 304, 3)
    blit(images[20], 88, 304, 3)
    blit(images[24], 164, 304, 3)
    blit(images[32], 252, 304, 3)
    return width, height, [bytes(v for pixel in row for v in pixel) for row in canvas]


def main():
    images = {size: render(size) for size in SIZES}

    ico = build_ico(images)
    with open(ICO_PATH, "wb") as handle:
        handle.write(ico)

    width, height, rows = preview(images)
    png = png_bytes(width, height, rows)
    with open(PREVIEW_PATH, "wb") as handle:
        handle.write(png)

    print("wrote " + os.path.relpath(ICO_PATH, os.path.dirname(HERE)))
    for line in verify_ico(ico):
        print(line)
    print("ICO  {} bytes  sha256={}".format(len(ico), hashlib.sha256(ico).hexdigest()))
    print("wrote " + os.path.relpath(PREVIEW_PATH, os.path.dirname(HERE)))
    print("PNG  {}x{}  {} bytes  sha256={}".format(
        width, height, len(png), hashlib.sha256(png).hexdigest()))


if __name__ == "__main__":
    main()
