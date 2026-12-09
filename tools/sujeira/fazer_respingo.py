"""Builds the wet-asphalt spray texture (crates/plugin/assets/dirt/spray.rgba) from the owner's reference pictures.

Owner 2026-12-09: "o respingo fino e acinzentado de água com fuligem da estrada, que escorre em filetes", three
pictures in order of how heavy (Documents\\MaxDevMod\\referencias\\sujeira-asfalto): 1 light speckles, 2 medium and
running down, 3 heavy (more earth mud than road spray: not used here). Run with plain Python 3 (no packages), the
pictures as 24-bit BMPs (PowerShell's System.Drawing converts them):

    python tools/sujeira/fazer_respingo.py <1-leve-respingos.bmp> <2-media-escorrendo.bmp> [preview.bmp]

Each picture is grey paint with the spray on it, densest low down. What is taken: how much darker than the bare paint
around it each pixel is (the spray), and how much lighter (the water drops' sheen). The bare paint is the brighter
part of each block of the picture, smoothed (so a dense patch doesn't count as paint). From the lower half (the spray),
its middle, at half size; its density made even from top to bottom (the composite puts it low down by itself:
`lowerCrust`), and its edges crossfaded so it repeats both ways.

Out, 512 x 512 RGBA8, rows top to bottom, v running down the face:
- R the light spray (picture 1), G the medium one (picture 2): the composite goes from R to G as the road film builds.
- B the runs: picture 2's spray drawn out downwards (the drips that run).
- A the wet sheen: 0.5 bare, above it the drops' highlights, below it the spray's shade.
"""
import struct
import sys

OUT = 512


def read_lum(path):
    """The picture's luminance (0..1), rows top to bottom, at half size (2 x 2 averaged)."""
    b = open(path, 'rb').read()
    off = struct.unpack('<I', b[10:14])[0]
    w = struct.unpack('<i', b[18:22])[0]
    h = struct.unpack('<i', b[22:26])[0]
    bpp = struct.unpack('<H', b[28:30])[0] // 8
    stride = (w * bpp + 3) & ~3
    rows = abs(h)

    def row(j):
        r = j if h < 0 else rows - 1 - j
        base = off + r * stride
        line = b[base:base + w * bpp]
        return [(0.0722 * line[i] + 0.7152 * line[i + 1] + 0.2126 * line[i + 2]) / 255 for i in range(0, w * bpp, bpp)]

    out = []
    for j in range(0, rows - 1, 2):
        a, c = row(j), row(j + 1)
        out.append([(a[i] + a[i + 1] + c[i] + c[i + 1]) / 4 for i in range(0, w - 1, 2)])
    return out


def box(grid, r, axis):
    """Box blur of radius `r` along x (`axis` 0) or y (1), the edges held."""
    h, w = len(grid), len(grid[0])
    if axis == 0:
        out = []
        for row in grid:
            pre = [0.0]
            for v in row:
                pre.append(pre[-1] + v)
            out.append([(pre[min(w, x + r + 1)] - pre[max(0, x - r)]) / (min(w, x + r + 1) - max(0, x - r)) for x in range(w)])
        return out
    cols = [[grid[y][x] for y in range(h)] for x in range(w)]
    blurred = box(cols, r, 0)
    return [[blurred[x][y] for x in range(w)] for y in range(h)]


def paint(lum, block=16, r=3):
    """The bare paint under the spray: each block's brighter part (its 80th percentile), smoothed, spread back."""
    h, w = len(lum), len(lum[0])
    bh, bw = h // block, w // block
    cells = []
    for by in range(bh):
        line = []
        for bx in range(bw):
            vals = sorted(lum[y][x] for y in range(by * block, by * block + block) for x in range(bx * block, bx * block + block))
            line.append(vals[int(len(vals) * 0.8)])
        cells.append(line)
    cells = box(box(cells, r, 0), r, 1)

    def at(y, x):
        fy = min(max((y + 0.5) / block - 0.5, 0.0), bh - 1.001)
        fx = min(max((x + 0.5) / block - 0.5, 0.0), bw - 1.001)
        y0, x0 = int(fy), int(fx)
        ty, tx = fy - y0, fx - x0
        top = cells[y0][x0] * (1 - tx) + cells[y0][x0 + 1] * tx
        bot = cells[y0 + 1][x0] * (1 - tx) + cells[y0 + 1][x0 + 1] * tx
        return top * (1 - ty) + bot * ty

    return [[at(y, x) for x in range(w)] for y in range(h)]


def spray_and_sheen(path):
    lum = read_lum(path)
    bare = paint(lum)
    # Under 0.10 is the paint's own grain and the picture's noise, not spray.
    spray = [[min(1.0, max(0.0, ((p - v) / (0.30 * p) - 0.10) / 0.90)) for v, p in zip(lr, pr)] for lr, pr in zip(lum, bare)]
    sheen = [[min(1.0, max(0.0, (v - p) / 0.10)) for v, p in zip(lr, pr)] for lr, pr in zip(lum, bare)]
    return spray, sheen


BAND = 64


def crop(grid):
    """The lower half's middle, BAND more each way for the crossfade."""
    h, w = len(grid), len(grid[0])
    y0 = h - OUT - BAND
    x0 = (w - OUT - BAND) // 2
    return [row[x0:x0 + OUT + BAND] for row in grid[y0:y0 + OUT + BAND]]


def even_rows(grid, mean, most=3.0):
    """The density made even down the picture (each row's, smoothed, brought to `mean`; at most `most` times)."""
    rows = [[sum(r) / len(r)] for r in grid]
    smooth = [v[0] for v in box(rows, 40, 1)]
    return [[min(1.0, v * min(most, mean / max(s, 1e-4))) for v in r] for r, s in zip(grid, smooth)]


def seamless(grid):
    """OUT x OUT from an (OUT + BAND) square: the extra band crossfaded into the start, across then down."""
    across = [[r[x] * (x / BAND) + r[x + OUT] * (1 - x / BAND) if x < BAND else r[x] for x in range(OUT)] for r in grid]
    return [[across[y][x] * (y / BAND) + across[y + OUT][x] * (1 - y / BAND) if y < BAND else across[y][x] for x in range(OUT)]
            for y in range(OUT)]


def to_mean(grid, target):
    """A power curve bringing the grid's mean to `target` (0 and 1 stay)."""
    lo, hi = 0.05, 20.0
    for _ in range(40):
        mid = (lo * hi) ** 0.5
        m = sum(v ** mid for row in grid for v in row) / (len(grid) * len(grid[0]))
        lo, hi = (mid, hi) if m > target else (lo, mid)
    return [[v ** mid for v in row] for row in grid]


def mean(grid):
    return sum(map(sum, grid)) / (len(grid) * len(grid[0]))


def main():
    light, _ = spray_and_sheen(sys.argv[1])
    medium, sheen = spray_and_sheen(sys.argv[2])
    light = seamless(even_rows(crop(light), 0.12))
    medium = seamless(even_rows(crop(medium), 0.24))
    sheen = seamless(crop(sheen))
    # The runs: the spray drawn out downwards (a long vertical blur, only below where it is: it runs down).
    runs = box(medium, 9, 1)
    runs = [[min(1.0, max(0.0, 1.6 * (runs[y][x] - 0.5 * medium[y - 12 if y >= 12 else y][x]))) for x in range(OUT)]
            for y in range(OUT)]
    light, medium, runs = to_mean(light, 0.12), to_mean(medium, 0.24), to_mean(runs, 0.14)
    wet = [[min(1.0, max(0.0, 0.5 + 0.5 * s - 0.25 * m)) for s, m in zip(sr, mr)] for sr, mr in zip(sheen, medium)]
    print('means R %.3f G %.3f B %.3f A %.3f' % (mean(light), mean(medium), mean(runs), mean(wet)))
    out = bytearray()
    for y in range(OUT):
        for x in range(OUT):
            out += bytes(int(min(1.0, max(0.0, c[y][x])) * 255 + 0.5) for c in (light, medium, runs, wet))
    open('crates/plugin/assets/dirt/spray.rgba', 'wb').write(out)
    if len(sys.argv) > 3:
        # A preview: the light spray on the left, the medium on the right, as grey on light grey paint.
        w = OUT * 2
        stride = (w * 3 + 3) & ~3
        head = b'BM' + struct.pack('<IHHI', 54 + stride * OUT, 0, 0, 54)
        head += struct.pack('<IiiHHIIiiII', 40, w, -OUT, 1, 24, 0, stride * OUT, 2835, 2835, 0, 0)
        pix = bytearray()
        for y in range(OUT):
            line = bytearray()
            for x in range(w):
                a = light[y][x] if x < OUT else min(1.0, medium[y][x - OUT] + 0.6 * runs[y][x - OUT])
                v = int(255 * (0.80 * (1 - a) + 0.30 * a))
                line += bytes((v, v, v))
            pix += line + b'\0' * (stride - len(line))
        open(sys.argv[3], 'wb').write(head + pix)


if __name__ == '__main__':
    main()
