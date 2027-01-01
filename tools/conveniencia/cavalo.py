# The tractor unit of the lorries at the station (`fora.py`; owner 2026-12-30: "the trailer passes, but that truck looks like a
# toy"): a cab-over of no make, its skin one curved surface (slices one over another, each a front that bows out and round
# corners), the glass, the grille and the lamps lying on it. Of `fora.py`'s own space: z back, the front at -z; run by it.
import bmesh
for n_, a_ in dict(plastico=((.028, .029, .031), .55), fosco=((.012, .012, .013), .8), cromo=((.62, .63, .65), .12, 1), aluminio=((.50, .51, .53), .32, 1), lente=((.55, .58, .62), .04, .3), farol=((1, .97, .92), .2, 0, .55), ambar=((.95, .32, .02), .25, 0, .25), chapa=((.78, .78, .74), .5), cortina=((.10, .085, .07), .9)).items():
    M[n_] = mat(n_, *a_, verniz=1 if n_ in ('lente', 'cromo') else 0)
def pintura(c):
    b = M[c].node_tree.nodes['Principled BSDF'].inputs; b['Roughness'].default_value = .30; b['Clearcoat'].default_value = 1; b['Clearcoat Roughness'].default_value = .04
def curva(ys, vs, y):   # smooth, through each and never beyond (monotone)
    ys, vs = np.array(ys, float), np.array(vs, float); h = np.diff(ys); d = np.diff(vs)/h; m = np.zeros(len(ys)); m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(ys)-1): m[i] = 0 if d[i-1]*d[i] <= 0 else 2*d[i-1]*d[i]/(d[i-1]+d[i])
    i = int(np.clip(np.searchsorted(ys, y)-1, 0, len(h)-1)); t = min(1, max(0, (y-ys[i])/h[i])); return (2*t**3-3*t*t+1)*vs[i]+(t**3-2*t*t+t)*h[i]*m[i]+(3*t*t-2*t**3)*vs[i+1]+(t**3-t*t)*h[i]*m[i+1]
# height: where the front is, half how wide, its corners' radius, how much it bows
CASCO = dict(y=[.98, 1.3, 1.95, 2.06, 2.90, 3.02, 3.30, 3.60, 3.84, 3.96], f=[-6.03, -6.08, -6.10, -6.08, -5.90, -5.84, -5.62, -5.28, -4.86, -4.45], w=[1.235, 1.245, 1.245, 1.24, 1.21, 1.20, 1.18, 1.14, 1.06, .96], r=[.30, .30, .30, .30, .30, .31, .36, .42, .46, .46], b=[.10, .10, .11, .11, .12, .12, .13, .14, .14, .12])
PARA = dict(y=[.30, .36, .60, .98], f=[-6.02, -6.10, -6.15, -6.11], w=[1.20, 1.235, 1.25, 1.25], r=[.30, .32, .34, .32], b=[.09, .10, .11, .10])
def fatia(C, y): return [float(curva(C['y'], C[k], y)) for k in 'fwrb']
def frente_de(C, y, x):
    """Where its front is at that height, `x` from the middle."""
    f, w, r, b = fatia(C, y); a = abs(x); k = w-r
    if a <= k: return f+b*(a/k)**2*.8
    q = min(1, (a-k)/r); return f+b*.8+b*.2*q+r*(1-math.sqrt(max(0, 1-q*q)))
def pele(C, y0, y1, tras, m, e, passos=70, onde=None, fora=0., tampa=True):
    """Its surface between two heights; `onde(x, y, z)`: another material there."""
    V, F, Q = [], [], []; xs = None; nomes = [m]
    for j in range(passos+1):
        y = y0+(y1-y0)*j/passos; f, w, r, b = fatia(C, y); k = w-r; L = [(-w, tras), (-w, tras*.66+(f+b+r)*.34), (-w, tras*.33+(f+b+r)*.67)]
        L += [(-k-r*math.cos(a), f+b+r-r*math.sin(a)) for a in np.linspace(0, math.pi/2, 10)]
        L += [(x, f+b*(x/k)**2*.8+b*.2*(abs(x)/k)**6) for x in np.linspace(-k, k, 41)[1:-1]]
        L += [(-x, z) for x, z in reversed(L[:13])]; n = len(L)
        for x, z in L: V.append((x*(1+fora/w), -(z-fora), y))
    for j in range(passos):
        for i in range(n-1): F.append((j*n+i, j*n+i+1, (j+1)*n+i+1, (j+1)*n+i))
        F.append((j*n+n-1, j*n, (j+1)*n, (j+1)*n+n-1))
    for q in F:
        c = np.mean([V[i] for i in q], 0); a = (onde and onde(c[0], c[2], -c[1])) or m
        if a not in nomes: nomes.append(a)
        Q.append(nomes.index(a))
    if tampa: F += [tuple(range(passos*n, passos*n+n)), tuple(reversed(range(n)))]; Q += [0, 0]
    me = bpy.data.meshes.new('casco'); me.from_pydata(V, [], F); [me.materials.append(M[x]) for x in nomes]; me.polygons.foreach_set('material_index', Q); me.validate()
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth = len(p.vertices) == 4
    me.use_auto_smooth = True; me.auto_smooth_angle = r_(50); o = bpy.data.objects.new('casco', me); sc.collection.objects.link(o); o.parent = e; return o
def remendo(C, x0, x1, y0, y1, m, e, fora=.004, nx=14, ny=4, grosso=.012):
    """A plate lying on its front between those, a little out of it."""
    V = [(x, -(frente_de(C, y, x)-fora), y) for y in np.linspace(y0, y1, ny+1) for x in np.linspace(x0, x1, nx+1)]; F = [(j*(nx+1)+i, j*(nx+1)+i+1, (j+1)*(nx+1)+i+1, (j+1)*(nx+1)+i) for j in range(ny) for i in range(nx)]
    me = bpy.data.meshes.new('r'); me.from_pydata(V, [], F); me.materials.append(M[m]); o = bpy.data.objects.new('r', me); sc.collection.objects.link(o); s = o.modifiers.new('s', 'SOLIDIFY'); s.thickness = grosso; s.offset = 0; b = o.modifiers.new('b', 'BEVEL'); b.width = min(.006, grosso*.45); b.segments = 2
    for p in me.polygons: p.use_smooth = True
    me.use_auto_smooth = True; me.auto_smooth_angle = r_(40); o.parent = e; return o
def lado(s, pts, m, e, x, grosso=.008):
    """A flat plate on its side `s`: its corners (z, y)."""
    k = len(pts); V = [(s*x, -z, y) for z, y in pts]+[(s*(x+grosso), -z, y) for z, y in pts]; F = [tuple(range(k)), tuple(range(k, 2*k))]+[(i, (i+1) % k, (i+1) % k+k, i+k) for i in range(k)]
    me = bpy.data.meshes.new('l'); me.from_pydata(V, [], F); me.materials.append(M[m]); bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free(); o = bpy.data.objects.new('l', me); sc.collection.objects.link(o); o.parent = e
    b = o.modifiers.new('b', 'BEVEL'); b.width = .003; b.segments = 2; return o
def arco(x0, x1, z, y, r, a0, a1, m, e, g=.03):
    """A mudguard: round (z, y), from one angle to the other (0 back, 90 up)."""
    n = 24; V = []
    for a in np.linspace(r_(a0), r_(a1), n+1): V += [(x, -(z+q*math.cos(a)), y+q*math.sin(a)) for q in (r, r+g) for x in (x0, x1)]
    F = [q for i in range(n) for q in ((4*i, 4*i+1, 4*i+5, 4*i+4), (4*i+2, 4*i+6, 4*i+7, 4*i+3), (4*i, 4*i+4, 4*i+6, 4*i+2), (4*i+1, 4*i+3, 4*i+7, 4*i+5))]+[(0, 2, 3, 1), (4*n, 4*n+1, 4*n+3, 4*n+2)]
    me = bpy.data.meshes.new('a'); me.from_pydata(V, [], F); me.materials.append(M[m]); o = bpy.data.objects.new('a', me); sc.collection.objects.link(o); o.parent = e; me.use_auto_smooth = True; me.auto_smooth_angle = r_(40)
    for p in me.polygons: p.use_smooth = True
def torno(perfil, x, y, z, s, m, e, seg=56):
    """Turned round its axle: `perfil` (how far out along it, radius)."""
    k = len(perfil); V = [(s*(x+p), -(z+r*math.cos(a)), y+r*math.sin(a)) for a in np.linspace(0, 2*math.pi, seg, endpoint=False) for p, r in perfil]; F = [(i*k+j, i*k+j+1, ((i+1) % seg)*k+j+1, ((i+1) % seg)*k+j) for i in range(seg) for j in range(k-1)]
    me = bpy.data.meshes.new('t'); me.from_pydata(V, [], F); me.materials.append(M[m]); bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free(); o = bpy.data.objects.new('t', me); sc.collection.objects.link(o); o.parent = e
    for p in me.polygons: p.use_smooth = True
    me.use_auto_smooth = True; me.auto_smooth_angle = r_(32); return o
def roda(e, x, z, r=.51, funda=False):
    """A wheel each side, its outer wall at `x`: tyre, dished or bulging rim, its holes, nuts and hub."""
    for s in (-1, 1):
        torno([(-.34, r*.60), (-.345, r*.86), (-.31, r*.965), (-.27, r), (-.075, r), (-.035, r*.965), (0, r*.86), (.006, r*.74), (-.012, r*.61), (-.03, r*.58)], x, r, z, s, 'pneu', e)
        for q in (-.12, -.175, -.23): torno([(q-.006, r+.0015), (q, r-.012), (q+.006, r+.0015)], x, r, z, s, 'fosco', e, 40)
        torno([(-.03, r*.58), (-.012, r*.595), (-.004, r*.575), (-.035, r*.545), (-.05, r*.50)]+([(-.17, r*.46), (-.185, r*.30), (-.185, 0)] if funda else [(-.03, r*.44), (.025, r*.30), (.03, 0)]), x, r, z, s, 'aluminio', e)
        fundo = -.18 if funda else .028; raio = .17 if funda else .145
        for k in range(10):
            a = k*math.tau/10; q = r*(.40 if funda else .385); cil(s*(x+(-.176 if funda else .0)), r+q*math.sin(a), z+q*math.cos(a), .024, .012 if funda else .03, 'fosco', 'x', e, 14); a += .314; cil(s*(x+fundo+.012), r+raio*math.sin(a), z+raio*math.cos(a), .014, .035, 'cromo', 'x', e, 6)
        cil(s*(x+fundo+(.09 if funda else .03)), r, z, .105 if funda else .085, .18 if funda else .075, 'plastico' if funda else 'aluminio', 'x', e, 28, None)
def cavalo(e, cab):
    pintura(cab); D, T = -4.72, -.72   # its axles
    def pinta(x, y, z):
        a = abs(x); zf = frente_de(CASCO, min(3.9, max(.98, y)), 0)
        if z > zf+.42: return None
        if 2.05 < y < 2.90 and a < 1.13: return 'vidro' if 2.10 < y < 2.85 and a < 1.07 else 'fosco'
        if 1.10 < y < 1.72 and a < .80: return 'fosco'
    pele(CASCO, .98, 3.96, -3.86, cab, e, 90, pinta); pele(PARA, .30, .965, -5.28, cab, e, 24, lambda x, y, z: 'plastico' if y < .47 or (y < .80 and abs(x) < .56) else None)
    # grille: bars bowed as the front is, a bright one, the maker's place (none's)
    for k in range(7): remendo(CASCO, -.78, .78, 1.135+k*.082, 1.175+k*.082, 'plastico' if k % 3 else 'aluminio', e, .016, grosso=.026)
    remendo(CASCO, -.84, .84, 1.715, 1.745, 'cromo', e, .010, grosso=.022); remendo(CASCO, -.84, .84, 1.075, 1.095, 'plastico', e, .008); remendo(CASCO, -1.02, 1.02, 1.985, 1.992, 'fosco', e, .001, grosso=.004); torno([(0, .055), (.012, .06), (.02, .052), (.012, .044)], 0, 0, 0, 1, 'cromo', e, 32).matrix_local = Matrix.Translation((0, -frente_de(CASCO, 1.86, 0)+.004, 1.86))@Matrix.Rotation(math.pi/2, 4, 'Z')
    for k in range(3): remendo(PARA, -.52, .52, .50+k*.085, .53+k*.085, 'fosco', e, .010, grosso=.02)
    remendo(PARA, -.27, .27, .81, .92, 'chapa', e, .012, nx=2, ny=1)
    for s in (-1, 1):
        # lamps: a dark housing round the corner, the two round ones in it, the day light's line, the indicator
        a, b = sorted((s*.62, s*1.16)); remendo(PARA, a, b, .615, .90, 'fosco', e, .006, 18, 6)
        for q, r in ((.74, .082), (.93, .070)):
            zf = frente_de(PARA, .765, q)-.012; cil(s*q, .765, zf, r, .03, 'cromo', 'z', e, 32); cil(s*q, .765, zf-.012, r*.78, .02, 'farol', 'z', e, 32)
        a, b = sorted((s*.64, s*1.13)); remendo(PARA, a, b, .645, .662, 'farol', e, .016, 18, 1); a, b = sorted((s*1.03, s*1.17)); remendo(PARA, a, b, .70, .84, 'ambar', e, .012, 8, 2)
        a, b = sorted((s*.66, s*.80)); remendo(PARA, a, b, .515, .575, 'farol', e, .008, 4, 1)
        # the corner's air guides, by the glass
        a, b = sorted((s*1.03, s*1.21)); remendo(CASCO, a, b, 1.12, 1.92, 'plastico', e, .022, 8, 12, .02)
        # the door: its gap, its glass (dropping to the front), its handle, its sill
        W = lambda y: fatia(CASCO, y)[1]+.001; PT = [(-5.62, 1.02), (-4.36, 1.02), (-4.36, 3.00), (-5.46, 3.00), (-5.60, 2.40)]
        for (z0, y0), (z1, y1) in zip(PT, PT[1:]+PT[:1]): cabo([(s*(W(y0)-.002), y0, z0), (s*(W((y0+y1)/2)-.002), (y0+y1)/2, (z0+z1)/2), (s*(W(y1)-.002), y1, z1)], .006, 'fosco', e)
        J = [(-5.52, 2.02), (-5.20, 1.93), (-4.44, 1.93), (-4.44, 2.90), (-5.40, 2.90)]; o = lado(s, J, 'fosco', e, W(2.4)-.028, .034); J = [(-5.47, 2.06), (-5.18, 1.975), (-4.49, 1.975), (-4.49, 2.855), (-5.36, 2.855)]; lado(s, J, 'vidro', e, W(2.4)+.001, .008)
        cx(s*W(1.8), 1.72, -4.66, s*(W(1.8)+.028), 1.78, -4.44, 'plastico', .012, e); cabo([(s*(W(2)+.004), 1.10, -4.27), (s*(W(2)+.05), 1.25, -4.27), (s*(W(2)+.05), 2.45, -4.27), (s*(W(2)+.004), 2.62, -4.27)], .014, 'plastico', e)
        lado(s, [(-4.18, 2.35), (-3.98, 2.35), (-3.98, 2.75), (-4.18, 2.75)], 'vidro', e, W(2.5)-.003, .008)
        # steps under it, the wheel's arch and its guard
        cx(s*.80, .34, -5.86, s*1.215, 1.0, -5.30, 'plastico', .03, e); [cx(s*.95, y, -5.80, s*1.235, y+.03, -5.34, 'aluminio', .006, e) for y in (.40, .70)]; [cx(s*1.2, y, -5.80, s*1.222, y+.20, -5.34, 'fosco', .004, e) for y in (.45, .75)]
        lado(s, [(D+.62*math.cos(a), .51+.62*math.sin(a)) for a in np.linspace(r_(-6), r_(186), 30)], 'fosco', e, .84, .02); lado(s, [(D+q*math.cos(a), .51+q*math.sin(a)) for q, l_ in ((.63, (0, 180)), (.535, (180, 0))) for a in np.linspace(r_(l_[0]), r_(l_[1]), 26)], 'fosco', e, 1.244, .008); arco(*sorted((s*.80, s*1.262)), D, .51, .61, -4, 184, 'plastico', e, .055)
        # behind it: the air guide, the side's skirts over the tank, the battery's box
        lado(s, [(-3.90, 1.15), (-3.34, 1.15), (-3.34, 3.05), (-3.52, 3.70), (-3.90, 3.80)], cab, e, 1.175, .03); lado(s, [(-3.99, 1.02), (-3.99, .36), (-1.42, .36), (-1.42, .86), (-1.52, 1.02)], cab, e, 1.215, .025)
        for q in (-3.16, -2.28): cabo([(s*1.241, .36, q), (s*1.242, .7, q), (s*1.241, 1.02, q)], .005, 'fosco', e)
        cabo([(s*1.241, .60, -3.98), (s*1.242, .60, -2.7), (s*1.241, .60, -1.43)], .005, 'fosco', e); cx(s*1.243, .80, -2.9, s*1.25, .83, -2.84, 'ambar', .004, e); cil(s*.86, .68, -2.55, .32, 1.5, 'aluminio', 'z', e)
        # mirrors: the two tall ones in one housing on their arms, the one that looks down
        cabo([(s*1.18, 2.93, -5.62), (s*1.36, 2.95, -5.80), (s*1.44, 2.86, -5.84)], .022, 'plastico', e); cabo([(s*1.20, 2.12, -5.66), (s*1.36, 2.12, -5.80), (s*1.44, 2.20, -5.84)], .022, 'plastico', e)
        cx(s*1.335, 2.42, -5.93, s*1.545, 2.94, -5.76, 'plastico', .05, e); cx(s*1.345, 2.12, -5.91, s*1.535, 2.39, -5.77, 'plastico', .045, e); cx(s*1.355, 2.46, -5.755, s*1.525, 2.90, -5.752, 'cromo', 0, e); cx(s*1.36, 2.15, -5.765, s*1.52, 2.36, -5.762, 'cromo', 0, e); cx(s*1.34, 2.45, -5.935, s*1.54, 2.92, -5.90, cab, .015, e)
        # by the drive wheels
        arco(*sorted((s*.62, s*1.25)), T, .51, .60, 12, 172, 'plastico', e, .03); cx(s*.80, .55, .02, s*1.2, .72, .06, 'lanterna', .012, e); cx(s*.70, .12, .0, s*1.22, .50, .012, 'fosco', 0, e)
    # the visor over the glass with its lamps, the roof's fairing up to the trailer's height
    V = remendo(CASCO, -1.10, 1.10, 2.93, 3.10, 'vidro', e, .10, 20, 3, .012); [remendo(CASCO, x-.05, x+.05, 3.13, 3.155, 'ambar', e, .012, 2, 1) for x in (-.9, -.45, .45, .9)]
    for x in (-.55, -.2, .2, .55): cil(x, 3.62, frente_de(CASCO, 3.62, x)-.02, .075, .07, 'plastico', 'z', e, 28); cil(x, 3.62, frente_de(CASCO, 3.62, x)-.058, .062, .012, 'lente', 'z', e, 28)
    for x in (.86, .06):   # the wipers at rest, both to the same side
        P_ = lambda x_, y_, f_: (x_, y_, frente_de(CASCO, y_, x_)-f_); cabo([P_(x, 2.05, .02), P_(x-.18, 2.12, .035), P_(x-.42, 2.19, .03)], .011, 'fosco', e); cabo([P_(x-.02, 2.135, .014), P_(x-.42, 2.185, .014), P_(x-.80, 2.23, .014)], .009, 'fosco', e)
    for s in (-1, 1): cx(s*.40, .72, -5.2, s*.52, .98, .1, 'fosco', .01, e)
    cx(-.95, .95, -3.8, .95, 1.02, -2.0, 'aluminio', .01, e); cil(0, 1.10, -.75, .46, .07, 'fosco', em=e); cx(-1.1, 1.0, -3.84, 1.1, 3.4, -3.80, 'fosco', 0, e)
    for x, c in ((-.2, 'lanterna'), (0, 'azul'), (.2, 'amarelo')): cabo([(x, 1.75, -3.78), (x+.05, 1.15, -3.1), (x, 1.2, -2.2), (x*.7, 1.6, -.02)], .014, c, e)
    roda(e, 1.235, D); roda(e, 1.24, T, funda=True)
