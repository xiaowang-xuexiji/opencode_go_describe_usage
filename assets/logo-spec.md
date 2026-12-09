# OpenCode Go mark — implementation contract (GDI)

This file is the contract between the vector source (`logo.svg`), the raster
icon (`app.ico`, produced by `generate_icons.py`) and the Rust/Win32 drawing
code. Every integer below is meant to be copied, not re-derived.

The mark is a **ring gauge**: a dark rounded tile, a subtle track ring, a blue
arc covering 65 % of the circle clockwise from 12 o’clock, and a small blue
centre dot. It must be drawable with `RoundRect` + `Ellipse` + `Pie` only,
using solid brushes (no pens, no alpha, no anti-aliasing).

---

## 1. Palette

Only three colours appear in the mark itself.

| Role                    | Hex       | RGB             | Used for                          |
| ----------------------- | --------- | --------------- | --------------------------------- |
| `CARD`                  | `#161B22` | `22, 27, 34`    | tile fill, ring hole (knock-out)  |
| `BORDER` / track        | `#21262D` | `33, 38, 45`    | tile border, gauge track          |
| `ACCENT`                | `#2F81F7` | `47, 129, 247`  | gauge arc, centre dot             |

For reference, the rest of the app palette (never used inside the mark):
background `#0D1117`, sidebar `#10151C`, text `#E6EDF3`, muted `#8B949E`,
accent-hover `#4C94FF`, success `#3FB950`, warning `#D29922`, danger `#F85149`.

No gradients, no shadows, no strokes other than the border annulus described
below. All colours are opaque; the only transparency in `app.ico` is the four
rounded corners of the tile.

---

## 2. Tile geometry

Design space is 256 × 256 logical units = the `logo.svg` viewBox.

| Property                | Value                                   |
| ----------------------- | --------------------------------------- |
| Tile                    | 256 × 256, square, no outer margin      |
| Corner radius           | `0.22 × S` → **56** at 256 px           |
| Border width            | `S / 64` → **4** at 256 px (`1/64`)     |
| Border colour           | `#21262D`                               |
| Tile fill               | `#161B22`                               |

The border is drawn as an **annulus of two rounded rects**: the outer rounded
rect in `#21262D`, then an inset rounded rect in `#161B22` whose corner radius
is `tile_radius − border_width`. This keeps the SVG and GDI geometries
identical and avoids SVG’s centred-stroke offset.

Exported sizes grid-snap these fractions to the integers in §4; the fractions
are the design intent (0.22 × 24 = 5.28 → 5). Border width per exported size
(optical, not strictly proportional):

| size            | 16 | 20 | 24 | 32 | 40 | 48 | 64 | 128 | 256 |
| --------------- | -- | -- | -- | -- | -- | -- | -- | --- | --- |
| border px       | 0  | 0  | 1  | 1  | 1  | 1  | 1  | 2   | 4   |

---

## 3. Ring gauge geometry

Centre is always the tile centre `(S/2, S/2)`.

| Property        | Fraction of `S` | px at 256 | Notes                                  |
| --------------- | --------------- | --------- | -------------------------------------- |
| Centre          | 0.5, 0.5        | 128, 128  |                                        |
| Outer radius    | 0.34375         | 88        | = 11/32                                |
| Inner radius    | 0.234375        | 60        | = 15/64; ring thickness 28 px at 256   |
| Dot radius      | 0.078125        | 20        | = 5/64; diameter 40 px at 256          |
| Track colour    | —               | —         | `#21262D`                              |
| Arc colour      | —               | —         | `#2F81F7`                              |
| Start angle     | —               | —         | 0° = 12 o’clock, measured **clockwise**|
| Sweep           | —               | —         | **234°** clockwise = 65 % of 360       |
| Cap style       | —               | —         | butt (radial cut, no rounding)         |

At 256 px the accent arc therefore ends at
`(128 + 88·sin 234°, 128 − 88·cos 234°) = (56.8065, 179.7251)`, i.e. lower-left.

The ring is **not** a stroked path in GDI. It is built from filled primitives:

1. `Ellipse` at the outer radius in the track colour → a filled disc.
2. `Ellipse` at the inner radius in the tile colour → punches the hole.
3. `Pie` on the outer radius in the accent colour → a filled wedge that covers
   the 234° sector including the hole.
4. `Ellipse` at the inner radius in the tile colour again → restores the hole.

Because step 4 re-cuts the disc, the wedge’s straight radial edges become the
butt caps of the arc. The last colour in the hole is the tile colour, so the
centre is `#161B22` before the dot is drawn.

**Direction note.** GDI draws arcs/pies *counterclockwise from the start point
to the end point*. A sweep of 234° clockwise from 12 o’clock is therefore
requested as `Pie(..., start = point at 234°, end = point at 12 o’clock)`,
which traverses lower-left → bottom → right → top. If a renderer is configured
with `AD_CLOCKWISE`, swap the two points instead; the pixel numbers do not
change.

**Endpoint quantisation.** GDI takes integer control points and only uses the
ray from the centre. The tables below give the nearest integer point on the
234° ray; the resulting error is ≤ 2.7° (≤ 0.3 px of arc at 16 px) and is
invisible.

---

## 4. Per-size integer table

`S` = size, `c` = S/2. `RoundRect(l, t, r, b, w, h)` takes the full corner
ellipse size, i.e. `w = h = 2 × radius`.

| S   | c   | tile: outer RR                       | tile: inner RR (border)             | track `Ellipse`     | hole `Ellipse`      | `Pie` start → end           | dot `Ellipse`       |
| --- | --- | ------------------------------------ | ----------------------------------- | ------------------- | ------------------- | --------------------------- | ------------------- |
| 16  | 8   | `0,0,16,16,8,8`                      | none                                | `2,2,14,14`         | `4,4,12,12`         | `(3,12)` → `(8,2)`          | `7,7,9,9`           |
| 20  | 10  | `0,0,20,20,10,10`                    | none                                | `3,3,17,17`         | `5,5,15,15`         | `(4,14)` → `(10,3)`         | `8,8,12,12`         |
| 24  | 12  | `0,0,24,24,10,10`                    | `1,1,23,23,8,8`                     | `4,4,20,20`         | `6,6,18,18`         | `(5,17)` → `(12,4)`         | `10,10,14,14`       |
| 32  | 16  | `0,0,32,32,14,14`                    | `1,1,31,31,12,12`                   | `5,5,27,27`         | `8,8,24,24`         | `(7,22)` → `(16,5)`         | `13,13,19,19`       |
| 40  | 20  | `0,0,40,40,18,18`                    | `1,1,39,39,16,16`                   | `6,6,34,34`         | `11,11,29,29`       | `(9,28)` → `(20,6)`         | `17,17,23,23`       |
| 48  | 24  | `0,0,48,48,22,22`                    | `1,1,47,47,20,20`                   | `7,7,41,41`         | `13,13,35,35`       | `(10,34)` → `(24,7)`        | `20,20,28,28`       |
| 64  | 32  | `0,0,64,64,28,28`                    | `1,1,63,63,26,26`                   | `10,10,54,54`       | `17,17,47,47`       | `(14,45)` → `(32,10)`       | `27,27,37,37`       |
| 128 | 64  | `0,0,128,128,56,56`                  | `2,2,126,126,52,52`                 | `20,20,108,108`     | `34,34,94,94`       | `(28,90)` → `(64,20)`       | `54,54,74,74`       |
| 256 | 128 | `0,0,256,256,112,112`                | `4,4,252,252,104,104`               | `40,40,216,216`     | `68,68,188,188`     | `(57,180)` → `(128,40)`     | `108,108,148,148`   |

This table is the same data as `GEOMETRY` in `generate_icons.py`; the script
asserts nothing about it at runtime, so change both together.

---

## 5. GDI sequence — 24 × 24 logical px

Brushes are created once at init and reused; all are `CreateSolidBrush`.
The DC must have a `NULL_PEN` selected so fills have no outline.

```c
/* 0. state */
SetBkMode(hdc, TRANSPARENT);
SelectObject(hdc, GetStockObject(NULL_PEN));

/* 1. tile: border annulus as two rounded rects (radius 5 / inset radius 4) */
SelectObject(hdc, brush_border);       /* #21262D */
RoundRect(hdc, 0, 0, 24, 24, 10, 10);
SelectObject(hdc, brush_card);         /* #161B22 */
RoundRect(hdc, 1, 1, 23, 23, 8, 8);

/* 2. track annulus: r 8 -> r 6 */
SelectObject(hdc, brush_border);
Ellipse(hdc, 4, 4, 20, 20);
SelectObject(hdc, brush_card);
Ellipse(hdc, 6, 6, 18, 18);

/* 3. accent sector: 234 deg clockwise from 12 o'clock, butt caps */
SelectObject(hdc, brush_accent);       /* #2F81F7 */
Pie(hdc, 4, 4, 20, 20, /*start*/ 5, 17, /*end*/ 12, 4);
SelectObject(hdc, brush_card);
Ellipse(hdc, 6, 6, 18, 18);            /* re-cut the hole */

/* 4. centre dot: r 2 */
SelectObject(hdc, brush_accent);
Ellipse(hdc, 10, 10, 14, 14);
```

Result: 1 px border, 2 px ring, 4 px dot. The dot occupies pixels 10–13,
centred on 12; the ring outer edge occupies pixels 4–19.

## 6. GDI sequence — 16 × 16 logical px (compact variant)

Same palette, same sweep, **no border**, proportionally thicker ring.

```c
SetBkMode(hdc, TRANSPARENT);
SelectObject(hdc, GetStockObject(NULL_PEN));

/* 1. tile: flat, radius 4, no border */
SelectObject(hdc, brush_card);         /* #161B22 */
RoundRect(hdc, 0, 0, 16, 16, 8, 8);

/* 2. track annulus: r 6 -> r 4  (2 px thick) */
SelectObject(hdc, brush_border);
Ellipse(hdc, 2, 2, 14, 14);
SelectObject(hdc, brush_card);
Ellipse(hdc, 4, 4, 12, 12);

/* 3. accent sector: 234 deg clockwise from 12 o'clock */
SelectObject(hdc, brush_accent);
Pie(hdc, 2, 2, 14, 14, /*start*/ 3, 12, /*end*/ 8, 2);
SelectObject(hdc, brush_card);
Ellipse(hdc, 4, 4, 12, 12);

/* 4. centre dot: r 1 (a solid 2 x 2 px block) */
SelectObject(hdc, brush_accent);
Ellipse(hdc, 7, 7, 9, 9);
```

Result: 12 px ring diameter (75 % of the tile), 2 px ring, 2 × 2 px dot,
8 px hole. Nothing else is drawn.

---

## 7. What changes at 16 px, and why

| Detail            | 24 px             | 16 px                        | Reason |
| ----------------- | ----------------- | ---------------------------- | ------ |
| Tile border       | 1 px              | **dropped**                  | At 16 px a 1 px rim is 1/16 of the tile and sits 1 px away from the ring’s outer edge (ring reaches x = 14 of 16), so it reads as a second, competing ring. |
| Tile radius       | 5 px (0.208)      | 4 px (0.25)                  | 0.22 × 16 = 3.5 px; 4 px keeps the silhouette from going square after grid-snapping. |
| Ring outer radius | 8 px (0.333)      | 6 px (0.375)                 | Enlarging the ring keeps the hole at 8 px diameter so the arc still has room to read. |
| Ring thickness    | 2 px (r 8→6)      | 2 px (r 6→4)                 | Thickness cannot drop below 2 px; 1 px arcs fragment under grid-snapping and taskbar scaling. |
| Centre dot        | r 2 (4 px)        | r 1 (2 × 2 px)               | **Kept.** Without it the 8 px hole is empty and the mark reads as a loading spinner, not a gauge. The dot is drawn by one `Ellipse` and survives as a ~78 % covered 2 × 2 block. |
| Arc sweep         | 234°              | 234°                         | Unchanged; measured accent coverage of the ring is 0.64 at 16 px and 0.64 at 256 px, so the proportion holds. |

Details are never *scaled down*; they are either kept at a minimum legible
size or removed. The ICO matches these rules exactly (same `GEOMETRY` table).

---

## 8. `app.ico` container

- `ICONDIR`: reserved 0, type 1, count **9**.
- Sizes in order: `16, 20, 24, 32, 40, 48, 64, 128, 256`.
- Every entry: 32 bpp, 1 plane, width/height byte 0 for 256.
- Each image is an uncompressed `BITMAPINFOHEADER` (40 bytes), `biHeight =
  2 × height` (XOR + AND halves), bottom-up BGRA rows, then an AND mask of
  `((w + 31) / 32) * 4` bytes per row, **all zero**. The tile body is opaque,
  so the mask carries no transparency; the rounded corner transparency lives in
  the 32 bpp alpha channel, which is what the Windows shell composites with.
  A fully zero mask is the safe 32 bpp convention here (a legacy 1-bit path
  would show square corners, which no shipping consumer of an app icon does).
- Generated by `python assets/generate_icons.py`; 4×4 supersampling, box
  filter, deterministic bytes (no timestamps).

---

## 9. Decisions

### D1 — Mark form: ring gauge + centre dot (option a)

Options: (a) ring + 65 % arc + dot, (b) ring + 3-segment horizontal bar,
(c) abstract chevron.

**Chosen: (a).** Measured on the rendered 16 px icon: 23 fully covered accent
pixels and 13 track pixels on the ring band, accent share 0.64 ≈ 234/360, so
the gauge reads at the smallest shipped size with no extra primitives. It
matches the app’s semantics (a quota gauge) and needs only `Ellipse` + `Pie`.
Option (b) would need three bars inside 16 px (≤ 2 px each) *plus* the ring,
doubling the ink in a 16 px box and fighting the ring for legibility. Option
(c) drops the gauge meaning and cannot reuse the same drawing at 256 px.

### D2 — ICO encoding: all-DIB, no PNG entries

Options: (a) 32 bpp BGRA DIB for all nine sizes, (b) PNG-compressed entries
for ≥ 64 px.

**Chosen: (a).** Windows 10/11 accepts DIB entries at every size, and the file
is 381,038 bytes — under the 400 KB budget — so the PNG path buys nothing but
an extra encoder and a decoder dependency in the icon loader. There is also no
chance of a shell path that mishandles PNG-in-ICO on older Windows builds.

### D3 — Dedicated 16/20 px variant, not a downscale

Options: (a) plain downscale of the 256 px design, (b) dedicated optical
variant with no border and a thicker ring, (c) drop the centre dot as well.

**Chosen: (b), with the dot kept.** A plain downscale puts a 0.5 px border and
a 1.4 px ring on a 16 px grid: the border disappears into the corner
anti-aliasing and the ring fragments. The dedicated variant is defined
explicitly in §6/§7 with integer radii. (c) was rejected: the top-level mark
brief requires the centre detail to survive at 16 px, and the measured
rendering keeps it at ~78 % coverage on 2 × 2 pixels, which is legible; without
it the empty hole reads as a spinner.

---

## 10. Verification performed

- `python assets/generate_icons.py` twice → identical SHA-256 for `app.ico`
  and `logo-preview.png` (no timestamps, deterministic zlib level).
- The script re-parses its own output: 9 entries, declared w/h, DIB
  `biWidth = w` and `biHeight = 2h`, offsets and byte counts consistent.
- Arc coverage measured on the rendered pixels: accent/(track+accent) on the
  ring band = 0.64 at 16, 0.62 at 24, 0.63 at 64, 0.64 at 256 vs 234/360 =
  0.65.
- Not verified: a human/eye check of the rendered icon. No screenshot or
  browser render was observed in this task; the numbers above are geometric
  measurements of the generated raster, not a visual judgement.
