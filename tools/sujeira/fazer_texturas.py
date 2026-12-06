"""Builds the dirt effect's picture textures (crates/plugin/assets/dirt/*.rgba) from their source pictures.

Run with plain Python 3 (no packages); the sources as 24-bit BMPs (any converter: Paint, PowerShell's
System.Drawing):

    python tools/sujeira/fazer_texturas.py <foam.bmp> <mud_disp.bmp> <mud_diffuse.bmp> <crack_disp.bmp>         <sheet_colour.bmp> <sheet_opacity.bmp> <sheet_normal.bmp>
        <dust_veil.bmp> <dust_thick.bmp>

- foam: the owner's snow-foam picture (made by him with an image generator, 2026-12-06): white foam running down
  green paint, the sheet at the top, drips below. Its green is taken out (alpha) and its left and right edges blended
  so it repeats across.
- the foam's sheet: ambientCG's "Foam001" (colour, opacity, normal GL, 1k), CC0 (https://ambientcg.com): it repeats
  both ways on its own (the owner's picture's top band, mirrored to repeat, showed its mirror: 2026-12-06 test).
- mud: Poly Haven's "brown_mud_02" (displacement and colour, 1k) and "mud_cracked_dry_03" (displacement), CC0
  (https://polyhaven.com/license): free to use, no credit required.

- dust: the owner's two pictures of dust on green paint (made by him with an image generator, 2026-12-06):
  "Textura Verde Envelhecida com Poeira" (the veil) and "Textura Verde Escura com Lama e Poeira" (the thick dust); their
  green taken out (how far each pixel sits from the bare paint toward the dust), the whole frame's light-to-dark taken
  out, crossfaded at the edges to repeat.

Out, 512 x 512 RGBA8 each, rows top to bottom:
- foam.rgba: R,G the sheet (alpha, brightness): the curtain's upper part, its drips running, made to repeat down
  (2026-12-06: the owner wanted the whole foam as it runs on the chassis; Foam001's sheet, `sheet()`, looked like a
  strange texture: kept for reference, unused; the sheet arguments are ignored); B,A the curtain
  of drips (alpha, brightness), from the owner's picture where its sheet ends down to its bottom (it does not repeat
  down: the composite hangs it from the sheet's edge).
- mud.rgba: R splashes/clumps, G a dried crust's cracks, B relief height, A the mud's colour variation (0.5 its mean),
  R and B brought to the means the composite is tuned to (dirt_render.rs: 0.153, 0.208).
- dust.rgba: R the coat, G sand grain, B specks, A height, brought to the drawn layer's means (0.502, 0.502, 0.094,
  0.369) so the composite's balance holds.
"""
import struct
import sys

OUT = 512


def read_bmp(path):
    b = open(path, 'rb').read()
    off = struct.unpack('<I', b[10:14])[0]
    w = struct.unpack('<i', b[18:22])[0]
    h = struct.unpack('<i', b[22:26])[0]
    bpp = struct.unpack('<H', b[28:30])[0] // 8
    stride = (w * bpp + 3) & ~3
    rows = []
    for j in range(abs(h)):
        r = j if h < 0 else abs(h) - 1 - j
        base = off + r * stride
        rows.append([(b[base + i * bpp + 2] / 255, b[base + i * bpp + 1] / 255, b[base + i * bpp] / 255) for i in range(w)])
    return rows


def ss(a, c, x):
    t = min(max((x - a) / (c - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def resample(img, out_w, out_h, wrap_x=True):
    """Box-filters a 2D float grid (list of rows) to out_w x out_h."""
    h = len(img)
    w = len(img[0])
    res = []
    for j in range(out_h):
        y0 = j * h / out_h
        y1 = (j + 1) * h / out_h
        row = []
        for i in range(out_w):
            x0 = i * w / out_w
            x1 = (i + 1) * w / out_w
            acc = 0.0
            n = 0
            for y in range(int(y0), max(int(y0) + 1, int(y1 + 0.999))):
                for x in range(int(x0), max(int(x0) + 1, int(x1 + 0.999))):
                    acc += img[min(y, h - 1)][x % w if wrap_x else min(x, w - 1)]
                    n += 1
            row.append(acc / n)
        res.append(row)
    return res


def sheet(colour_path, opacity_path, normal_path):
    col = read_bmp(colour_path)
    opa = read_bmp(opacity_path)
    nrm = read_bmp(normal_path)
    light_dir = (-0.45, 0.55, 0.70)
    ln = sum(v * v for v in light_dir) ** 0.5
    light_dir = [v / ln for v in light_dir]
    alpha = []
    bright = []
    for y in range(len(col)):
        ra = []
        rb = []
        for x in range(len(col[0])):
            po = opa[y][x][0]
            r, g, b = col[y][x]
            nx, ny, nz = (nrm[y][x][0] * 2 - 1, nrm[y][x][1] * 2 - 1, max(nrm[y][x][2] * 2 - 1, 0.05))
            lam = max(0.0, nx * light_dir[0] + ny * light_dir[1] + nz * light_dir[2])
            ra.append(ss(0.08, 0.38, po + 0.22))
            rb.append(min(1.0, (0.80 + 0.25 * (r + g + b) / 3) * (0.70 + 0.40 * lam)))
        alpha.append(ra)
        bright.append(rb)
    return resample(alpha, OUT, OUT), resample(bright, OUT, OUT)


def foam(path, sheet_paths):
    src = read_bmp(path)
    h = len(src)
    w = len(src[0])
    alpha = []
    grey = []
    for row in src:
        ar = []
        gr = []
        for (r, g, b) in row:
            lo = min(r, g, b)
            green = g - max(r, b)
            a = ss(0.10, 0.42, lo) * (1 - ss(0.06, 0.20, green))
            ar.append(a)
            gr.append(min(1.0, (r + g + b) / 3 / max(a, 0.25)) if a > 0 else 0.85)
        alpha.append(ar)
        grey.append(gr)
    # Seamless across: the last sixth blended over the first.
    band = w // 6
    tw = w - band
    ta = []
    tg = []
    for y in range(h):
        ra = []
        rg = []
        for x in range(tw):
            if x < band:
                t = x / band
                a1 = alpha[y][x]
                a2 = alpha[y][tw + x]
                ra.append(max(a1 * ss(0, 0.6, t), a2 * ss(1, 0.4, t)))
                rg.append(grey[y][x] if a1 * t >= a2 * (1 - t) else grey[y][tw + x])
            else:
                ra.append(alpha[y][x])
                rg.append(grey[y][x])
        ta.append(ra)
        tg.append(rg)
    # The sheet: the top band, mirrored under itself so it repeats down.
    sheet_rows = int(h * 0.22)
    sa = ta[:sheet_rows] + ta[:sheet_rows][::-1]
    sg = tg[:sheet_rows] + tg[:sheet_rows][::-1]
    # The curtain: from where the sheet ends to the bottom.
    c0 = int(h * 0.20)
    ca = ta[c0:]
    cg = tg[c0:]
    print(f"foam: {tw} px across; sheet tile {len(sa)} rows, curtain {len(ca)} rows "
          f"(heights for a {tw}-px width: {len(sa) / tw:.3f}, {len(ca) / tw:.3f})")
    # The sheet (owner, 2026-12-06: the foam photo's sheet looked like a strange texture; he wants it everywhere as
    # it runs on the chassis, the drips of his picture over the dark paint): the curtain's upper part, where every
    # drip is running (down to where most have ended, so their tips don't line up in rows), made to repeat down by crossfading its last rows over its first.
    n = len(ca)
    s0 = int(n * 0.03)
    s1 = int(n * 0.80)
    band = (s1 - s0) // 4
    strip_a = ca[s0:s1]
    strip_g = cg[s0:s1]
    th = len(strip_a) - band
    sa = [[max(strip_a[y][x] * ss(0, 0.6, y / band), strip_a[th + y][x] * ss(1, 0.4, y / band)) for x in range(tw)]
          if y < band else strip_a[y] for y in range(th)]
    sg = [[strip_g[y][x] if strip_a[y][x] * (y / band) >= strip_a[th + y][x] * (1 - y / band) else strip_g[th + y][x]
           for x in range(tw)] if y < band else strip_g[y] for y in range(th)]
    # Each drip moved down its own way (cut only in the gaps between drips, the columns with least foam, so none is
    # sheared), so their tips and the crossfade's band don't line up in rows across the panel.
    import random
    rng = random.Random(7)
    col = [sum(sa[y][x] for y in range(th)) / th for x in range(tw)]
    cuts = [x for x in range(2, tw - 2) if col[x] == min(col[x - 2:x + 3]) and col[x] < 0.35]
    pruned = []
    for x in cuts:
        if not pruned or x - pruned[-1] >= tw // 40:
            pruned.append(x)
    off = []
    seg_off = rng.randrange(th)
    first_off = seg_off
    for x in range(tw):
        if pruned and x in pruned:
            seg_off = rng.randrange(th)
        off.append(seg_off)
    # The last segment wraps into the first: the same shift, so the tile still meets itself across.
    if pruned:
        for x in range(pruned[-1], tw):
            off[x] = first_off
    print(f"foam sheet: {len(pruned)} drips shifted")
    sa = [[sa[(y + off[x]) % th][x] for x in range(tw)] for y in range(th)]
    sg = [[sg[(y + off[x]) % th][x] for x in range(tw)] for y in range(th)]
    print(f"foam sheet: {tw} x {th} px (height for a {tw}-px width: {th / tw:.3f})")
    chans = [resample(sa, OUT, OUT), resample(sg, OUT, OUT), resample(ca, OUT, OUT), resample(cg, OUT, OUT)]
    return chans


def to_mean(grid, target):
    """Raises the grid to the power that brings its mean to target."""
    lo = 0.05
    hi = 20.0
    for _ in range(40):
        mid = (lo * hi) ** 0.5
        m = sum(v ** mid for row in grid for v in row) / (len(grid) * len(grid[0]))
        if m > target:
            lo = mid
        else:
            hi = mid
    return [[v ** mid for v in row] for row in grid]


def mud(disp_path, diff_path, crack_path):
    disp = [[p[0] for p in row] for row in read_bmp(disp_path)]
    diff = read_bmp(diff_path)
    crack = [[p[0] for p in row] for row in read_bmp(crack_path)]
    disp = resample(disp, OUT, OUT)
    crack = resample(crack, OUT, OUT)
    lum = resample([[(r + g + b) / 3 for (r, g, b) in row] for row in diff], OUT, OUT)
    flat = sorted(v for row in disp for v in row)
    p60 = flat[int(len(flat) * 0.60)]
    p97 = flat[int(len(flat) * 0.97)]
    splash = to_mean([[ss(p60, p97, v) for v in row] for row in disp], 0.153)
    height = to_mean(disp, 0.208)
    cflat = sorted(v for row in crack for v in row)
    c3 = cflat[int(len(cflat) * 0.03)]
    c14 = cflat[int(len(cflat) * 0.14)]
    cracks = [[ss(c14, c3, v) for v in row] for row in crack]
    lmean = sum(v for row in lum for v in row) / (OUT * OUT)
    colour = [[min(1.0, max(0.0, 0.5 * v / lmean)) for v in row] for row in lum]
    return [splash, cracks, height, colour]


def box(grid, r, wrap=False):
    """Box blur of radius r (separable, edges clamped or wrapped)."""
    h = len(grid)
    w = len(grid[0])

    def run(line, n):
        out = []
        acc = sum(line[(i % n) if wrap else min(max(i, 0), n - 1)] for i in range(-r, r + 1))
        for i in range(n):
            out.append(acc / (2 * r + 1))
            a = i + r + 1
            b = i - r
            acc += line[(a % n) if wrap else min(a, n - 1)] - line[(b % n) if wrap else max(b, 0)]
        return out
    rows = [run(row, w) for row in grid]
    cols = [run([rows[y][x] for y in range(h)], h) for x in range(w)]
    return [[cols[x][y] for x in range(w)] for y in range(h)]


def amount(path, size=512):
    """How much dust covers each pixel of a picture of dust on dark green paint: 0 the bare paint (its darkest 5 %),
    1 the thickest dust (its lightest 5 %), measured along the colour line from one to the other."""
    src = read_bmp(path)
    rgb = [[[c[k] for c in row] for row in src] for k in range(3)]
    rgb = [resample(ch, size, size, wrap_x=False) for ch in rgb]
    px = [(rgb[0][y][x], rgb[1][y][x], rgb[2][y][x]) for y in range(size) for x in range(size)]
    order = sorted(px, key=lambda p: sum(p))
    n = len(order) // 20
    paint = [sum(p[k] for p in order[:n]) / n for k in range(3)]
    dust = [sum(p[k] for p in order[-n:]) / n for k in range(3)]
    axis = [d - p for d, p in zip(dust, paint)]
    ll = sum(a * a for a in axis)
    print(f"{path}: paint {paint[0]:.2f} {paint[1]:.2f} {paint[2]:.2f}, dust {dust[0]:.2f} {dust[1]:.2f} {dust[2]:.2f}")
    amt = [[min(1.0, max(0.0, sum((rgb[k][y][x] - paint[k]) * axis[k] for k in range(3)) / ll)) for x in range(size)]
           for y in range(size)]
    lum = [[(rgb[0][y][x] + rgb[1][y][x] + rgb[2][y][x]) / 3 for x in range(size)] for y in range(size)]
    return amt, lum


def seamless(grid, band):
    """Crossfades the last `band` columns over the first, then the last rows over the first: the tile repeats both
    ways without a seam (it comes out `band` smaller)."""
    h = len(grid)
    w = len(grid[0])
    tw = w - band
    g = [[(grid[y][x] * (x / band) + grid[y][tw + x] * (1 - x / band)) if x < band else grid[y][x] for x in range(tw)]
         for y in range(h)]
    th = h - band
    return [[(g[y][x] * (y / band) + g[th + y][x] * (1 - y / band)) if y < band else g[y][x] for x in range(tw)]
            for y in range(th)]


def spread(grid, lo, hi):
    """Maps the grid's 2nd..98th percentiles to lo..hi."""
    flat = sorted(v for row in grid for v in row)
    a = flat[len(flat) * 2 // 100]
    b = flat[len(flat) * 98 // 100]
    return [[min(1.0, max(0.0, lo + (hi - lo) * (v - a) / max(b - a, 1e-6))) for v in row] for row in grid]


def dust(veil_path, thick_path):
    """The dust layer: R the coat's clouds and runs (the veil picture: fine dust settled on paint, washed down in
    vertical runs), G sand grain and B the specks and lumps (the thick picture), A their height. The pictures' own
    light-to-dark across the whole frame (thicker at the edges, at the top) is taken out: the composite decides where
    dust lies thick; the texture only how it looks."""
    S = 512
    veil, _ = amount(veil_path, S)
    thick, tlum = amount(thick_path, S)
    broad = box(box(veil, 48), 48)
    m = sum(v for row in veil for v in row) / S / S
    coat = [[veil[y][x] - broad[y][x] + m for x in range(S)] for y in range(S)]
    fine = box(tlum, 2)
    grain = [[0.5 + 4.0 * (tlum[y][x] - fine[y][x]) for x in range(S)] for y in range(S)]
    local = box(box(thick, 7), 7)
    excess = [[thick[y][x] - local[y][x] for x in range(S)] for y in range(S)]
    flat = sorted(v for row in excess for v in row)
    e90 = flat[len(flat) * 90 // 100]
    e99 = flat[len(flat) * 995 // 1000]
    speck = [[ss(e90, e99, v) for v in row] for row in excess]
    band = S // 8
    coat = spread(seamless(coat, band), 0.05, 0.95)
    grain = spread(seamless(grain, band), 0.10, 0.90)
    speck = seamless(speck, band)
    coat, grain, speck = (resample(c, OUT, OUT) for c in (coat, grain, speck))
    coat = to_mean(coat, 0.502)
    grain = to_mean(grain, 0.502)
    speck = to_mean(speck, 0.094)
    height = to_mean([[min(1.0, 0.35 * c + 0.30 * g + 0.45 * s) for c, g, s in zip(rc, rg, rs)]
                      for rc, rg, rs in zip(coat, grain, speck)], 0.369)
    return [coat, grain, speck, height]


def write(chans, path):
    out = bytearray()
    for y in range(OUT):
        for x in range(OUT):
            for c in chans:
                out.append(int(min(max(c[y][x], 0.0), 1.0) * 255 + 0.5))
    open(path, 'wb').write(out)
    means = [sum(c[y][x] for y in range(OUT) for x in range(OUT)) / OUT / OUT for c in chans]
    print(path, ' '.join(f"{m:.3f}" for m in means))


if __name__ == '__main__':
    foam_bmp, mud_disp, mud_diff, crack_disp = sys.argv[1:5]
    write(foam(foam_bmp, sys.argv[5:8]), 'crates/plugin/assets/dirt/foam.rgba')
    write(mud(mud_disp, mud_diff, crack_disp), 'crates/plugin/assets/dirt/mud.rgba')
    if len(sys.argv) > 9:
        write(dust(sys.argv[8], sys.argv[9]), 'crates/plugin/assets/dirt/dust.rgba')
