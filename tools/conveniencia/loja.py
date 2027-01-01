# A prateleira da conveniência e as fotos dos produtos, no Blender 3.6 (Cycles). Rótulos: rotulos.html.
#   blender -b --python loja.py -- <pasta de saída> <cena | produto> <largura> <amostras>
import bpy, math, os, random, sys
from mathutils import Vector, noise
out, what, width, samples = sys.argv[sys.argv.index('--') + 1:][:4]
width, samples = int(width), int(samples)
HERE = os.path.dirname(os.path.abspath(__file__))
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
rnd = random.Random(7)

def mat(name, color=(1, 1, 1), rough=.5, metal=0, image=None, glass=0, ior=1.45, sss=0, coat=0, emit=0, bump=None, ramp=None, alpha=1):
    m = bpy.data.materials.new(name); m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links; b = n['Principled BSDF']; i = b.inputs
    i['Base Color'].default_value = (*color, 1); i['Roughness'].default_value = rough; i['Metallic'].default_value = metal
    i['Transmission'].default_value = glass; i['IOR'].default_value = ior; i['Clearcoat'].default_value = coat
    i['Alpha'].default_value = alpha
    if sss: i['Subsurface'].default_value = sss; i['Subsurface Radius'].default_value = (.008, .004, .002); i['Subsurface Color'].default_value = (*color, 1)
    if emit: i['Emission'].default_value = (*color, 1); i['Emission Strength'].default_value = emit
    if image:
        t = n.new('ShaderNodeTexImage'); t.image = bpy.data.images.load(os.path.join(HERE, 'rotulos', image + '.png'), check_existing=True); l.new(t.outputs[0], i['Base Color'])
    if ramp or bump:
        c = n.new('ShaderNodeTexCoord')
    if ramp:  # (scale, [(pos, color)...])
        t = n.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value = ramp[0]; t.inputs['Detail'].default_value = 8
        r = n.new('ShaderNodeValToRGB'); e = r.color_ramp.elements
        while len(e) < len(ramp[1]): e.new(.5)
        for k, (p, col) in enumerate(ramp[1]): e[k].position = p; e[k].color = (*col, 1)
        l.new(c.outputs['Object'], t.inputs['Vector']); l.new(t.outputs['Fac'], r.inputs[0]); l.new(r.outputs[0], i['Base Color'])
        if sss: l.new(r.outputs[0], i['Subsurface Color'])
    if bump:  # (scale, strength, distance)
        t = n.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value = bump[0]; t.inputs['Detail'].default_value = 6
        u = n.new('ShaderNodeBump'); u.inputs['Strength'].default_value = bump[1]; u.inputs['Distance'].default_value = bump[2]
        l.new(c.outputs['Object'], t.inputs['Vector']); l.new(t.outputs['Fac'], u.inputs['Height']); l.new(u.outputs[0], i['Normal'])
    return m

def mesh(name, verts, faces, mats, idx=None, uvs=None, smooth=True):
    me = bpy.data.meshes.new(name); me.from_pydata(verts, [], faces)
    for m in mats: me.materials.append(m)
    if uvs:
        lay = me.uv_layers.new()
        for p in me.polygons:
            for k, li in enumerate(p.loop_indices): lay.data[li].uv = uvs[p.index][k]
    for p in me.polygons:
        p.use_smooth = smooth
        if idx: p.material_index = idx[p.index]
    me.update(); return me

def lathe(name, prof, mats, seg=96, label=None, wob=None):
    """prof: [(r, z, material of the ring up to the next point)]; label: material index that takes the picture whole."""
    v, f, ix, uv = [], [], [], []
    zs = [p[1] for k, p in enumerate(prof) if label is not None and (p[2] == label or (k and prof[k-1][2] == label))]
    lo, hi = (min(zs), max(zs)) if zs else (0, 1)
    for r, z, _ in prof:
        for i in range(seg):
            a = math.radians(-270 + 360 * i / seg); rr = r * (1 + (wob(a, z) if wob else 0)); v.append((rr * math.cos(a), rr * math.sin(a), z))
    for k in range(len(prof) - 1):
        for i in range(seg):
            j = (i + 1) % seg; f.append((k*seg+i, k*seg+j, (k+1)*seg+j, (k+1)*seg+i)); ix.append(prof[k][2])
            a, b = (prof[k][1]-lo)/(hi-lo), (prof[k+1][1]-lo)/(hi-lo); uv.append(((i/seg, a), ((i+1)/seg, a), ((i+1)/seg, b), (i/seg, b)))
    return mesh(name, v, f, mats, ix, uv)

def box(name, a, b, m, bevel=0):
    x, y, z = zip(a, b); v = [(p, q, r) for r in z for q in y for p in x]
    o = put(mesh(name, v, [(0,2,3,1),(4,5,7,6),(0,1,5,4),(2,6,7,3),(0,4,6,2),(1,3,7,5)], [m], smooth=False))
    if bevel: d = o.modifiers.new('b', 'BEVEL'); d.width = bevel; d.segments = 3
    return o

def put(me, at=(0, 0, 0), rot=(0, 0, 0), size=1):
    o = bpy.data.objects.new(me.name, me); o.location = at; o.rotation_euler = [math.radians(r) for r in rot]; o.scale = (size,)*3
    sc.collection.objects.link(o); return o

alu = mat('alu', (.82, .83, .85), .22, 1)
black = mat('black', (.015, .015, .015), .35)
def can(name, r, h):
    paint = mat(name, rough=.24, metal=.55, image=name, coat=.6)
    return lathe(name, [(0, .006, 0), (r*.62, .004, 0), (r*.74, 0, 0), (r*.82, .004, 0), (r, .014, 1), (r, h-.016, 1), (r*.97, h-.011, 0), (r*.83, h-.003, 0), (r*.85, h-.001, 0), (r*.83, h, 0), (r*.79, h-.001, 0), (r*.77, h-.006, 0), (0, h-.005, 0)], [alu, paint], label=1)

def agua():
    pet = mat('pet', (.93, .98, 1), .03, glass=1, ior=1.33)
    r = .0325; p = [(0, .006, 0), (r*.6, .003, 0), (r*.8, 0, 0), (r*.97, .005, 0)]
    for k in range(5): p += [(r, .012+k*.012, 0), (r*.955, .018+k*.012, 0)]
    p += [(r, .074, 0), (r, .132, 0), (r*.96, .136, 0), (r, .142, 0), (r*.97, .152, 0), (r*.78, .172, 0), (r*.45, .188, 0), (.0125, .193, 0), (.0125, .2, 0), (0, .2, 0)]
    lab = mat('agua', rough=.35, image='agua', coat=.3); cap = mat('cap', (.02, .16, .55), .4)
    return [lathe('agua', p, [pet]), lathe('agual', [(r*1.012, .076, 0), (r*1.012, .13, 0)], [lab], label=0),
            lathe('aguac', [(0, .193, 0), (.0155, .193, 0), (.0155, .21, 0), (.0145, .212, 0), (0, .212, 0)], [cap], 120, wob=lambda a, z: .025*math.copysign(1, math.sin(a*30)))]

def suco():
    liq = mat('liq', (1, .42, .02), .12, sss=.3, coat=1, bump=(60, .03, .001)); r = .031
    p = [(0, .003, 0), (r*.85, 0, 0), (r, .006, 0), (r, .03, 0), (r*.97, .034, 0), (r*.97, .104, 0), (r, .108, 0), (r*.95, .128, 0), (r*.68, .148, 0), (r*.56, .156, 0), (r*.56, .165, 0), (0, .165, 0)]
    cap = mat('capg', (.02, .3, .06), .4)
    return [lathe('suco', p, [liq]), lathe('sucol', [(r*.985, .036, 0), (r*.985, .102, 0)], [mat('suco', rough=.4, image='suco', coat=.2)], label=0),
            lathe('sucoc', [(0, .158, 0), (.0195, .158, 0), (.0195, .175, 0), (.018, .177, 0), (0, .177, 0)], [cap], 120, wob=lambda a, z: .025*math.copysign(1, math.sin(a*30)))]

def cerveja():   # a long neck of brown glass, its label and its crown cap
    vidro = mat('vidrocerv', (.16, .055, .012), .06, coat=1); r = .0305
    p = [(0, .005, 0), (r*.8, .003, 0), (r*.93, 0, 0), (r, .006, 0), (r, .130, 0), (r*.97, .140, 0), (r*.80, .156, 0), (r*.56, .172, 0), (r*.46, .190, 0), (r*.42, .216, 0), (r*.50, .218, 0), (r*.50, .226, 0), (r*.43, .228, 0), (0, .228, 0)]
    return [lathe('cerveja', p, [vidro]), lathe('cervejal', [(r*1.012, .030, 0), (r*1.012, .108, 0)], [mat('cervejaGarrafa', rough=.5, image='cervejaGarrafa', coat=.15)], label=0),
            lathe('cervejag', [(r*.475, .186, 0), (r*.44, .210, 0)], [mat('gargalo', (.02, .12, .06), .4)]),
            lathe('cervejac', [(.0158, .2215, 0), (.0150, .2285, 0), (.0125, .2315, 0), (0, .232, 0)], [mat('tampinha', (.55, .38, .10), .3, .6)], 84, wob=lambda a, z: .035*math.copysign(1, math.sin(a*21)) if z < .225 else 0)]

def cafe():
    paper = mat('paper', (.9, .87, .8), .6); lid = mat('lid', (.02, .018, .016), .3)
    q = lambda z: .026 + .0125*z/.1
    return [lathe('cafe', [(0, .004, 0), (.0255, .004, 0), (.026, 0, 0), (q(.1), .1, 0), (q(.1)+.0012, .101, 0)], [paper]),
            lathe('cafes', [(q(.022), .022, 0), (q(.022)+.001, .022, 0), (q(.077)+.001, .077, 0), (q(.077), .077, 0)], [mat('cafe', rough=.75, image='cafe', bump=(300, .15, .0005))], label=0),
            lathe('cafel', [(.0395, .098, 0), (.0412, .099, 0), (.0412, .104, 0), (.0385, .106, 0), (.0365, .115, 0), (.0345, .116, 0), (.033, .111, 0), (0, .111, 0)], [lid])]

def lump(name, prof, m, amp, scale, seed, seg=140, rings=100):
    """A turned shape made uneven: prof(t) -> (r, z)."""
    pts = [(*prof(k/rings), 0) for k in range(rings+1)]; me = lathe(name, pts, [m], seg)
    for v in me.vertices:
        c = v.co; d = Vector((c.x, c.y, 0)); d = d.normalized() if d.length > 1e-6 else Vector((0, 0, 1))
        s = sum(a*noise.noise(c*f + Vector((seed, 0, 0))) for a, f in zip(amp, scale)); v.co = c + d*s + Vector((0, 0, s*.4))
    me.update(); return me

def coxinha(seed=0):
    m = mat('cox', (.7, .33, .07), .62, sss=.12, ramp=(420, [(.34, (.13, .028, .004)), (.5, (.42, .12, .012)), (.66, (.68, .27, .035))]), bump=(900, 1, .0016))
    def prof(t):
        z = .078*t; a = t
        r = .029*math.sqrt(max(0, 1-((a-.36)/.36)**2)) if a < .36 else .029*(math.cos((a-.36)/.64*math.pi)*.5+.5)**.8
        return max(r, .0004), z
    return [lump('cox%d' % seed, prof, m, (.0018, .0008, .0011), (45, 260, 760), seed*3.1, 280, 210)]

def pao(seed=0):
    m = mat('pao', (.85, .55, .2), .55, sss=.2, ramp=(62, [(.34, (.4, .12, .014)), (.5, (.72, .34, .06)), (.68, (.87, .57, .18))]), bump=(330, .8, .0018))
    def prof(t):
        a = math.pi*t; z = -math.cos(a); return max(.027*math.sin(a), .0003), .0215*z*(1 if z > 0 else .75) + .016
    return [lump('pao%d' % seed, prof, m, (.0030, .0013, .0005), (50, 170, 520), seed*5.7, 200, 140)]

def slab(name, pts, z0, z1, m, amp, bevel=.003):
    """A slice: the outline (counter clockwise) between two heights, uneven."""
    n = 26; v, f = [], []; cx, cy = sum(p[0] for p in pts)/len(pts), sum(p[1] for p in pts)/len(pts); ring = []
    for a, b in zip(pts, pts[1:]+pts[:1]): ring += [(a[0]+(b[0]-a[0])*k/n, a[1]+(b[1]-a[1])*k/n) for k in range(n)]
    N = len(ring); levels = [(z0, 1-bevel*25), (z0+bevel*.4, 1), (z0*.65+z1*.35, 1.004), (z0*.35+z1*.65, 1.004), (z1-bevel*.4, 1), (z1, 1-bevel*25), (z1, .6), (z1, .25)]
    for z, s in levels:
        for x, y in ring:
            p = Vector((cx+(x-cx)*s, cy+(y-cy)*s, z)); d = amp*noise.noise(p*70); e = amp*.6*noise.noise(p*230+Vector((9, 0, 0))); v.append((p.x+e, p.y+d*.5+e, p.z+d))
    for k in range(len(levels)-1):
        for i in range(N): j = (i+1) % N; f.append((k*N+i, k*N+j, (k+1)*N+j, (k+1)*N+i))
    v.append((cx, cy, z1)); c = len(v)-1; f += [((len(levels)-1)*N+i, (len(levels)-1)*N+(i+1) % N, c) for i in range(N)]
    return mesh(name, v, f, [m])

def misto():
    # O corte diagonal fica para a frente (-Y) e mostra as camadas.
    w = .062; tri = [(-w, 0), (w, 0), (0, w)]
    crumb = mat('crumb', (.93, .8, .56), .85, sss=.15, ramp=(260, [(.36, (.5, .27, .09)), (.52, (.8, .58, .29)), (.7, (.9, .74, .46))]), bump=(520, 1, .003))
    toast = mat('toast', (.6, .3, .09), .7, ramp=(60, [(.35, (.13, .035, .006)), (.52, (.36, .13, .025)), (.72, (.6, .3, .08))]), bump=(380, .7, .0012))
    cheese = mat('cheese', (1, .46, .02), .3, sss=.3, coat=.3); ham = mat('ham', (.86, .36, .32), .38, sss=.3, coat=.3, ramp=(90, [(.4, (.66, .13, .12)), (.65, (.85, .35, .31))]))
    big = lambda k, dy=0: [(x*k, y*k+dy) for x, y in tri]
    drip = slab('m3', big(1.03, -.0022), .0158, .0188, cheese, .0022, .001)
    for v in drip.vertices:
        if v.co.y < .002: v.co.z -= max(0, .0075*noise.noise(Vector((v.co.x*65, 3, 0))))
    return [slab('m1', tri, 0, .0125, crumb, .0011), slab('m1t', big(.99, .0006), -.0012, .0012, toast, .0008), slab('m2', big(1.02, -.0016), .0122, .0146, ham, .0016, .001),
            slab('m2b', big(1.0, -.0006), .0142, .0162, ham, .0018, .001), drip, slab('m4', tri, .0185, .031, crumb, .0011), slab('m5', big(.992, .0006), .0305, .0332, toast, .0009)]

def bag(name, w, h, d, m, crimp, wrinkle, back=None):
    nx, nz = 90, 120; v, f, uv = [], [], []
    for side in (-1, 1):
        for k in range(nz+1):
            for i in range(nx+1):
                u, t = i/nx, k/nz; e = min(1, max(0, min(t, 1-t)-crimp)/.2); e = math.sin(e*math.pi/2); s = math.sin(u*math.pi)**.55
                x = (u-.5)*w*(1-.07*e*math.sin(t*math.pi)); z = t*h; y = side*d*.5*e*s
                p = Vector((x*30, side*2+z*3, z*30)); edge = 1-abs(2*t-1)
                y += side*wrinkle*(noise.noise(Vector((x*110, side*4, z*22)))*(1.3-edge)*2 + noise.noise(p))*min(1, e*3)*s
                if e == 0: y += .0009*math.sin(z*2400)
                v.append((x, y, z)); 
        o = (nz+1)*(nx+1)*(0 if side < 0 else 1)
        for k in range(nz):
            for i in range(nx):
                a = o+k*(nx+1)+i; q = (a, a+1, a+nx+2, a+nx+1); c = [(i/nx, k/nz), ((i+1)/nx, k/nz), ((i+1)/nx, (k+1)/nz), (i/nx, (k+1)/nz)]
                f.append(q if side < 0 else q[::-1]); uv.append(c if side < 0 else c[::-1])
    return [mesh(name, v, f, [m], uvs=uv)]

def batata(): return bag('batata', .15, .205, .055, mat('batata', rough=.27, metal=.25, image='batata', coat=.5), .035, .0035)
def chocolate(): return bag('chocolate', .078, .15, .013, mat('chocolate', rough=.3, metal=.3, image='chocolate', coat=.5), .03, .0009)

def cigarro(aberto=0):
    """The pack, and `aberto` cigarettes out of its top."""
    W_, H_, D_ = .055, .087, .022
    parts = [plate('maco', W_, H_, D_, .0015, mat('cigarro', rough=.3, image='cigarro', coat=.7), mat('lado', (.86, .84, .78), .4, coat=.5))]
    papel = mat('papel', (.93, .92, .89), .8); filtro = mat('filtro', (.72, .42, .16), .75, bump=(900, .3, .0002)); r = .0039
    for k in range(aberto):
        x, y, s = -.014+k*.0098, .007+(k % 2)*.004, (.03, .019, .010)[k % 3]
        me = lathe('cig', [(0, H_-.01, 0), (r, H_-.01, 0), (r, H_+s-.021 if s > .021 else H_-.009, 1), (r, H_+s-.0006, 1), (r-.0006, H_+s, 1), (0, H_+s, 1)], [papel, filtro], seg=40)
        for q in me.vertices: q.co += Vector((x, y, 0))
        parts.append(me)
    return parts

def plate(name, w, h, d, r, front, side, r2=None):
    """A flat thing with round corners standing up, its picture on the front: r at the bottom, r2 at the top."""
    r2 = r2 or (r, r); n = 14; ring = []  # r2 = (across, up)
    for cx, cz, a0, rx, rz in ((w/2-r, r, -90, r, r), (w/2-r2[0], h-r2[1], 0, *r2), (-w/2+r2[0], h-r2[1], 90, *r2), (-w/2+r, r, 180, r, r)):
        ring += [(cx+rx*math.cos(math.radians(a0+90*k/n)), cz+rz*math.sin(math.radians(a0+90*k/n))) for k in range(n+1)]
    N = len(ring); e = min(d*.25, .0025); v = []
    for y, s in ((0, e), (e, 0), (d-e, 0), (d, e)): v += [(x*(1-2*s/w), y, h/2+(z-h/2)*(1-2*s/h)) for x, z in ring]
    f = [tuple(range(N)), tuple(range(3*N, 4*N))[::-1]]; ix = [0, 1]
    for k in range(3): f += [(k*N+i, (k+1)*N+i, (k+1)*N+(i+1) % N, k*N+(i+1) % N) for i in range(N)]; ix += [1]*N
    uv = [[(v[i][0]/w+.5, v[i][2]/h) for i in q] for q in f]
    return mesh(name, v, f, [front, side], ix, uv, smooth=False)

def sheet(name, w, h, front, bend, curl=0, fold=0):
    """A paper sheet standing up, bent; curl turns its lower right corner to the front, fold is the crease across it."""
    n = 70; v, f, uv = [], [], []
    for k in range(n+1):
        for i in range(n+1):
            u, t = i/n, k/n; x, z = (u-.5)*w, t*h; y = -bend*math.sin(u*math.pi) + .0012*noise.noise(Vector((u*4, t*4, 2))) - fold*abs(t-.5)*2
            c = max(0, u-t*1.3-.62); y -= curl*c*c*8; x -= curl*c*c*5; z += curl*c*c*4
            v.append((x, y, z))
    for k in range(n):
        for i in range(n): a = k*(n+1)+i; f.append((a, a+1, a+n+2, a+n+1)); uv.append([(i/n, k/n), ((i+1)/n, k/n), ((i+1)/n, (k+1)/n), (i/n, (k+1)/n)])
    return mesh(name, v, f, [front], uvs=uv)

def cnh(): return [plate('cnh', .0856, .06, .0011, .0034, mat('cnh', rough=.22, image='cnh', coat=.8), mat('edge', (.8, .88, .78), .4))]
def crv(): return [sheet('crv', .15, .206, mat('crv', rough=.7, image='crv'), .006, fold=.012)]
def nota():
    blank = mat('blank', (.86, .85, .8), .8)
    return [sheet('nf', .15, .206, mat('notaFiscal', rough=.75, image='notaFiscal'), .007, curl=.055)] + [put_back(sheet('nf%d' % k, .15, .206, blank, .007), k) for k in (1, 2)]
def put_back(me, k):
    for q in me.vertices: q.co += Vector((.0035*k, .003*k, .0025*k))
    return me
def teclado():
    # A frente é a imagem do teclado do jogo (Keypad.tsx).
    return [plate('teclado', .2, .1443, .026, .0095, mat('tecladoCentral', rough=.4, image='tecladoCentral', coat=.25), mat('body', (.022, .024, .028), .45), (.014, .024))]

TURN = {'cigarro': (-6, 0, 24), 'cnh': (-14, 0, 24), 'crv': (-6, 0, 16), 'notaFiscal': (-6, 0, -16), 'tecladoCentral': (-16, 0, 20)}
MAKE = {'cnh': cnh, 'crv': crv, 'notaFiscal': nota, 'tecladoCentral': teclado, 'cafe': cafe, 'agua': agua, 'refrigerante': lambda: [can('guarana', .033, .122)], 'suco': suco, 'energetico': lambda: [can('energetico', .0265, .134)],
        'cervejaLata': lambda: [can('cervejaLata', .033, .122)], 'cervejaGarrafa': cerveja,
        'coxinha': coxinha, 'paoDeQueijo': pao, 'sanduiche': misto, 'batata': batata, 'chocolate': chocolate, 'cigarro': lambda: cigarro(3)}

def light(at, size, power, color=(1, 1, 1), rot=(0, 0, 0)):
    d = bpy.data.lights.new('l', 'AREA'); d.shape = 'RECTANGLE'; d.size, d.size_y = size; d.energy = power; d.color = color
    o = bpy.data.objects.new('l', d); o.location = at; o.rotation_euler = [math.radians(r) for r in rot]; sc.collection.objects.link(o); return o

def camera(at, look, lens_w, dist_w):
    d = bpy.data.cameras.new('c'); o = bpy.data.objects.new('c', d); o.location = at; o.rotation_euler = (Vector(look)-Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    d.sensor_width = 36; d.sensor_fit = 'HORIZONTAL'; d.lens = 36*dist_w/lens_w; sc.collection.objects.link(o); sc.camera = o; return o

world = bpy.data.worlds.new('w'); sc.world = world; world.use_nodes = True; bg = world.node_tree.nodes['Background']
sc.render.engine = 'CYCLES'; sc.cycles.samples = samples; sc.cycles.use_denoising = True; sc.cycles.max_bounces = 10; sc.cycles.transparent_max_bounces = 16
sc.view_settings.view_transform = 'Filmic'; sc.view_settings.look = 'Medium High Contrast'
try:
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    if any(d.use for d in p.devices): sc.cycles.device = 'GPU'
except Exception as e: print('Q sem placa', e)

W, ROWS = 1.0, [(.56, .805), (.30, .535), (0, .27)]  # as três prateleiras: do piso ao teto de cada uma
def scene():
    white = mat('white', (.86, .88, .9), .35, coat=.2); steel = mat('steel', (.62, .63, .65), .28, 1, bump=(30, .05, .001)); wood = mat('wood', (.18, .085, .035), .5, ramp=(9, [(.35, (.09, .04, .016)), (.65, (.24, .12, .05))]))
    rail = mat('rail', (.93, .93, .91), .35, coat=.3); dark = mat('dark', (.05, .052, .058), .5); parch = mat('parch', (.86, .78, .62), .8, bump=(90, .4, .001))
    H = ROWS[0][1]; deep = .34
    for k, (z0, z1) in enumerate(ROWS):
        back = (white, dark, wood)[k]
        box('back', (-.52, deep, z0-.03), (.52, deep+.02, z1+.03), back)
        box('floor', (-.52, 0, z0-.022), (.52, deep, z0), (white, steel, wood)[k])
        box('rail', (-.52, -.012, z0-.036), (.52, 0, z0+.002), rail, .002)
        for s in (-1, 1): box('side', (s*.5-(.006 if s > 0 else .02), 0, z0), (s*.5+(.02 if s > 0 else .006), deep, z1+.03), back)
        light((0, .035, z1-.004), (.96, .03), (5.5, 4.2, 4.2)[k], ((.86, .94, 1), (1, .72, .42), (1, .88, .72))[k], (18, 0, 0))
    box('top', (-.52, 0, H), (.52, deep, H+.05), dark)
    light((0, -1.6, 1.7), (1.8, 1.0), 26, (1, .95, .88), (50, 0, 0))
    bg.inputs[0].default_value = (.5, .55, .6, 1); bg.inputs[1].default_value = .22
    j = lambda a: rnd.uniform(-a, a)
    def rowof(name, cx, z, step, n, depth, dy, y0=.045, turn=4):
        parts = MAKE[name]()
        for r in range(depth):
            for i in range(n):
                x, y, t = cx+(i-(n-1)/2)*step+j(.0012), y0+r*dy+j(.002), j(turn)
                for me in parts: put(me, (x, y, z), (0, 0, t))
    c = [-.375, -.125, .125, .375]; z = ROWS[0][0]
    for k, (name, st) in enumerate((('agua', .072), ('refrigerante', .073), ('suco', .071), ('energetico', .060), ('cervejaLata', .073), ('cervejaGarrafa', .069))): rowof(name, (k-2.5)*W/6, z, st, 2, 4, .072, turn=2)
    for x in ((k-2)*W/6 for k in range(5)): box('div', (x-.0012, .008, z), (x+.0012, .3, z+.045), mat('acr', (.95, .98, 1), .05, glass=1, ior=1.2))
    z = ROWS[1][0]
    rowof('cafe', c[0]+.002, z, .0835, 3 if W > .9 else 2, 3, .09, .06, 3)
    for x in c[1:]:
        box('tray', (x-.112, .02, z), (x+.112, .3, z+.006), steel, .002)
        for a, b in (((x-.112, .02), (x+.112, .023)), ((x-.112, .297), (x+.112, .3)), ((x-.112, .02), (x-.109, .3)), ((x+.109, .02), (x+.112, .3))): box('lip', (*a, z), (*b, z+.016), steel, .001)
        box('paper', (x-.106, .026, z+.006), (x+.106, .294, z+.0075), parch)
    cox = [coxinha(k)[0] for k in range(5)]; z += .0085
    for r in range(4):
        for i in range(3): put(cox[(r*3+i) % 5], (c[1]+(i-1)*.066+j(.003), .06+r*.062, z), (j(5), j(5), j(180)), rnd.uniform(.96, 1.05))
    for i in range(2): put(cox[i+1], (c[1]-.033+i*.066, .16, z+.05), (j(8), j(8), j(180)))
    paes = [pao(k)[0] for k in range(5)]
    for r in range(4):
        for i in range(4): put(paes[(r*3+i) % 5], (c[2]+(i-1.5)*.051+j(.002), .055+r*.052, z), (j(9), j(9), j(180)), rnd.uniform(.93, 1.04))
    for r in range(3):
        for i in range(3): put(paes[(r+i*2) % 5], (c[2]+(i-1)*.052+j(.003), .085+r*.052, z+.034), (j(12), j(12), j(180)), rnd.uniform(.93, 1.02))
    for i in range(1): put(paes[2], (c[2]+.01, .135, z+.068), (5, 9, 40))
    sand = misto()
    for r in range(2):
        for s in (-1, 1):
            for lv in range(3):
                at, t = (c[3]+s*.0525+j(.0025), .045+r*.1+j(.002)-lv*.001, z+.002+lv*.0292), (0, 0, j(4)+s*4)
                for me in sand: put(me, at, t, .82)
    z = ROWS[2][0]
    chips = batata()
    # Three things as wide as each other on this one.
    for r in range(3):
        for i in range(2):
            for me in chips: put(me, (-.3335+(i-.5)*.156+j(.003), .055+r*.065, z+.003), (-5+j(2), j(1.5), j(4)))
    ch = chocolate(); card = mat('card', (.2, .05, .3), .6)
    for i in range(3):
        x = (i-1)*.092
        for r in range(6):
            for me in ch: put(me, (x+j(.001), .05+r*.02, z+.012+r*.004), (-9+j(1), j(.8), j(1.5)))
    box('disp', (-.145, .022, z), (.145, .026, z+.042), card, .001); box('dispb', (-.145, .022, z), (.145, .2, z+.004), card)
    maco = cigarro(); nicho = mat('nicho', (.06, .065, .075), .4)
    for lv in range(2):
        for r in range(3):
            for i in range(4):
                for me in maco: put(me, (.3335+(i-1.5)*.0665+j(.0008), .06+lv*.012+r*.026, z+.004+lv*.098), (0, 0, j(1.2)))
        box('piso', (.195, .05, z+lv*.098), (.472, .2, z+.004+lv*.098), nicho)
    for i in range(5): box('div', (.3335+(i-2)*.0665-.0012, .05, z), (.3335+(i-2)*.0665+.0012, .18, z+.19), nicho)
    top, bot = H+.02, -.04; aspect = (top-bot)/W; mid = (top+bot)/2
    camera((0, -3.2, mid+.12), (0, 0, mid), W, 3.2); sc.camera.data.shift_y = 0
    sc.render.resolution_x = width; sc.render.resolution_y = round(width*aspect)
    sc.render.image_settings.file_format = 'JPEG'; sc.render.image_settings.quality = 92
    from bpy_extras.object_utils import world_to_camera_view as w2c
    bpy.context.view_layer.update()
    for k, (z0, z1) in enumerate(ROWS): print('Q trilho', k, [round(1-w2c(sc, sc.camera, Vector((0, -.012, zz))).y, 4) for zz in (z1, z0+.002, z0-.036)], [round(w2c(sc, sc.camera, Vector((x, -.012, z0))).x, 4) for x in (-.5, -.25, 0, .25, .5)])

def icon(name):
    parts = MAKE[name](); spread = [((0, 0, 0), TURN.get(name, (0, 0, 0)))]
    if name == 'paoDeQueijo': spread = [((-.027, 0, 0), (0, 0, 0)), ((.027, .004, 0), (0, 0, 70)), ((0, .012, .036), (4, 6, 130))]
    obs = [put(me, a, r) for a, r in spread for me in parts]
    if name == 'sanduiche':
        obs += [put(me, (.004, .004, .034), (0, 0, 4)) for me in parts]
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
    lo = Vector(map(min, zip(*pts))); hi = Vector(map(max, zip(*pts))); mid = (lo+hi)/2; size = max(hi.x-lo.x, (hi.z-lo.z))*(1.03 if name in TURN else 1.12); k = size/.16
    camera(mid+Vector((0, -1.6, .28 if name not in ('sanduiche',) else .5)), mid, size, 1.63)
    light(mid+Vector((-.35*k, -.35*k, .4*k)), (.3*k, .3*k), 5*k*k, rot=(45, -30, 0)).rotation_euler = Vector((-.35, -.35, .4)).to_track_quat('Z', 'Y').to_euler()
    light(mid, (.12*k, .5*k), 2.5*k*k).location = mid+Vector((.45*k, -.2*k, .1*k)); bpy.data.objects[-1]
    sc.collection.objects[-1].rotation_euler = Vector((.45, -.2, .1)).to_track_quat('Z', 'Y').to_euler()
    bg.inputs[0].default_value = (1, 1, 1, 1); bg.inputs[1].default_value = .28
    sc.render.film_transparent = True; sc.render.resolution_x = sc.render.resolution_y = width
    sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'

for w in (['cena'] if what == 'cena' else list(MAKE) if what == 'todos' else [what]):
    if w == 'cena': scene()
    else:
        for o in list(sc.objects): bpy.data.objects.remove(o)
        icon(w)
    sc.render.filepath = os.path.join(out, w); bpy.ops.render.render(write_still=True); print('Q feito', w, sc.cycles.device)
