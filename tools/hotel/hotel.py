# The hotel from inside (owner 2026-12-31: reception, corridor with three numbered doors, one's room with its bed, desk and
# bathroom, "as real as the shop"), in Blender 3.6: modelled, lit and baked as `tools/conveniencia/interior.py`, whose tools it uses.
#   blender -t 3 -b --python hotel.py -- <out dir> <picture dir> <samples> <Poly Haven's dir> [so-foto]
# The room's space is the game's: x right, y up, z toward the way in; here X = x, Y = -z, Z = y. Sizes: `shared/hotel_room.rs`.
import functools; print = functools.partial(print, flush=True)
import bpy, sys, os, math, struct, random, numpy as np
from mathutils import Matrix, Vector, noise
SAI, FOTOS, AM, PH = sys.argv[sys.argv.index('--')+1:][:4]; SO = 'so-foto' in sys.argv; AM = int(AM); os.makedirs(SAI, exist_ok=True); os.makedirs(FOTOS, exist_ok=True)
AQUI = os.path.dirname(os.path.abspath(__file__)); LOJA = AQUI+'/../conveniencia/'
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; rnd = random.Random(7)
HX, HZ, HY = 5.5, 7.5, 2.9
sc.render.engine = 'CYCLES'; sc.cycles.samples = AM; sc.cycles.max_bounces = 6
try:
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    if any(d.use for d in p.devices): sc.cycles.device = 'GPU'
except Exception as e: print('Q sem placa', e)
F_ = open(LOJA+'interior.py', encoding='utf-8').read()
def pega(nome):
    a = F_.index('\ndef '+nome+'(')+1; L = F_[a:].split('\n'); k = 1
    while k < len(L) and (not L[k] or L[k][0] == ' '): k += 1
    return '\n'.join(L[:k])
exec(F_[F_.index('\ndef mat('):F_.index('\npartes = ')])
for n_ in ('add', 'cx', 'cil', 'letras', 'carrega', 'afina', 'face', 'coisa', 'ponto', 'tom', 'foto'): exec(pega(n_))
partes = dict(piso=[], saguao=[], moveis=[], corredor=[], quarto=[], qmoveis=[], banho=[], coisas=[], porta=[])
T_ = 'dirty_carpet'
M.update(marmore=mat('marmore', (2.3, 2.2, 2.05), .15, tex=('large_floor_tiles_02', 3.6, (0, 0, 0), .35, (.62, .58, .52))), creme=mat('creme', (2.4, 2.2, 1.9), .8, tex=('grey_plaster', 1.6, (0, 0, 0), .75, (.66, .58, .47))), verdeq=mat('verdeq', (1, 1, 1), .8, tex=('grey_plaster', 1.6, (0, 0, 0), .85, (.085, .135, .125))), branca=mat('branca', (.80, .78, .74), .8),
         carpete=mat('carpete', (2.0, 2.8, 3.4), .95, tex=(T_, .7, (0, 0, 0), .4, (.07, .12, .15))), carpq=mat('carpq', (4.6, 3.9, 3.2), .95, tex=(T_, .6, (0, 0, 0), .5, (.24, .20, .16))), passadeira=mat('passadeira', (4.6, .9, .6), .95, tex=(T_, .5, (0, 0, 0), .4, (.22, .035, .025))), dourado=mat('dourado', (.62, .42, .18), .3), lencol=mat('lencol', (.84, .82, .78), .9), manta=mat('manta', (1.6, 3.3, 3.5), .95, tex=(T_, .35, (0, 0, 0), .5, (.06, .16, .17))),
         sofa=mat('sofa', (1.8, 3.2, 3.0), .95, tex=(T_, .3, (0, 0, 0), .5, (.07, .15, .14))), couro=mat('couro', (.26, .12, .055), .45), cortina=mat('cortina', (6.5, 5.6, 4.4), .95, tex=(T_, .3, (0, 0, 0), .6, (.52, .44, .34))), voal=mat('voal', (.86, .85, .82), .9), abajur=mat('abajur', (1, .80, .52), emit=5), louca=mat('louca', (.86, .87, .88), .12), espelho=mat('espelho', (.62, .68, .70), .1), azul=mat('azul', (.10, .24, .30), .25), box=mat('box', (.55, .70, .72), .1), agua=mat('agua', (.30, .50, .62), .1), elev=mat('elev', (.46, .45, .43), .3))
def macio(onde, x0, y0, z0, x1, y1, z1, m, r=.05, ruga=.0, corte=5, semente=0):
    """Something soft: a box with round edges, its skin a little uneven."""
    bpy.ops.mesh.primitive_cube_add(size=1); o = bpy.context.object; o.data.materials.append(M[m]); W, H, D = x1-x0, z1-z0, y1-y0; o.data.transform(Matrix.Diagonal((W, H, D, 1)))
    b = o.modifiers.new('b', 'BEVEL'); b.width = min(r, .49*min(W, H, D)); b.segments = 4; s = o.modifiers.new('s', 'REMESH'); s.mode = 'SMOOTH'; s.octree_depth = corte; s.scale = .95; s.use_smooth_shade = True
    bpy.ops.object.convert(target='MESH'); c = Vector(((x0+x1)/2, -(z0+z1)/2, (y0+y1)/2))
    for v in o.data.vertices:
        n = noise.noise((v.co+c)*5+Vector((semente, 0, 0)))+.5*noise.noise((v.co+c)*13); v.co += v.normal*ruga*n; v.co += c
    for p in o.data.polygons: p.use_smooth = True
    sc.collection.objects.unlink(o); return add(o, onde)
def almofada(onde, x, y, z, w, h, e, m, vira=0, incl=0):
    """A pillow, lying: `w` along x, `h` along z, `e` thick; leant back by `incl`."""
    n = 18; V = []; F = []
    for s in (1, -1):
        for j in range(n+1):
            for i in range(n+1):
                a, b = i/n*2-1, j/n*2-1; g = ((1-abs(a)**2.6)*(1-abs(b)**2.6))**.45; k = 1-.07*(abs(a*b)**1.0 < .35)*(max(abs(a), abs(b))**6); V.append((a*w/2*k, b*h/2*k, s*e/2*g*(1+.10*noise.noise(Vector((a*3+x, b*3+z, s))))))
    for s in (0, 1):
        q0 = s*(n+1)**2
        for j in range(n):
            for i in range(n): q = [q0+j*(n+1)+i, q0+j*(n+1)+i+1, q0+(j+1)*(n+1)+i+1, q0+(j+1)*(n+1)+i]; F.append(q if s == 0 else q[::-1])
    me = bpy.data.meshes.new('a'); me.from_pydata(V, [], F); me.materials.append(M[m]); [setattr(p, 'use_smooth', True) for p in me.polygons]; o = bpy.data.objects.new('a', me); o.matrix_world = Matrix.Translation((x, -z, y))@Matrix.Rotation(math.radians(vira), 4, 'Z')@Matrix.Rotation(math.radians(incl), 4, 'X'); return add(o, onde)
def pano(onde, x0, x1, z, y0, y1, m, ondas=9, fundo=.05, eixo='x'):
    """A curtain, hanging in folds along x (or along z)."""
    n = ondas*8; V = []
    for j in range(2):
        for i in range(n+1): t = i/n; a = x0+(x1-x0)*t; d = fundo*math.sin(t*ondas*2*math.pi)*(1 if j == 0 else .7)+.012*math.sin(t*31); V.append((a, -(z+d), y0 if j == 0 else y1) if eixo == 'x' else (z+d, -a, y0 if j == 0 else y1))
    me = bpy.data.meshes.new('p'); me.from_pydata(V, [], [(i, i+1, n+2+i, n+1+i) for i in range(n)]); me.materials.append(M[m]); [setattr(p, 'use_smooth', True) for p in me.polygons]; o = bpy.data.objects.new('p', me); add(o, onde); s = o.modifiers.new('s', 'SOLIDIFY'); s.thickness = .008; return o
def quadro(onde, x, y, z, w, h, vira, tema):
    """A framed picture, painted here: its middle; it faces `vira` (0 to the way in, 90 along x)."""
    k = 'q%d' % tema
    if k not in M:
        n = 256; yy, xx = np.mgrid[0:n, 0:n]/n; r = np.random.RandomState(tema); c = np.ones((n, n, 3))*[(.80, .74, .62), (.70, .74, .74), (.84, .78, .70)][tema % 3]
        for q in range(5):
            l = .30+.13*q+.05*np.sin(xx*(3+q)+r.rand()*6)+.025*np.sin(xx*(9+3*q)+r.rand()*6); cor = np.array([(.10, .26, .28), (.72, .42, .18), (.20, .34, .30), (.58, .26, .14), (.08, .14, .18)][(q+tema) % 5]); c[yy > l] = cor*(.75+.25*r.rand())
        s_ = (xx-.68)**2+(yy-.20)**2 < .008; c[s_] = (.90, .62, .28); c *= (.95+.05*r.rand(n, n))[..., None]
        im = bpy.data.images.new(k, n, n); im.pixels.foreach_set(np.concatenate([c[::-1], np.ones((n, n, 1))], 2).astype(np.float32).ravel()); im.update(); M[k] = mat(k, (1, 1, 1), .7, image=im)
    R = Matrix.Translation((x, -z, y))@Matrix.Rotation(math.radians(vira), 4, 'Z')
    f = cx(onde, -w/2-.03, -h/2-.03, 0, w/2+.03, h/2+.03, .025, 'preto', 'N'); f.matrix_world = R; b = cx(onde, -w/2, -h/2, .025, w/2, h/2, .027, 'lencol', 'N'); b.matrix_world = R
    me = bpy.data.meshes.new('q'); a, c = w/2-.05, h/2-.05; me.from_pydata([(-a, -.0275, -c), (a, -.0275, -c), (a, -.0275, c), (-a, -.0275, c)], [], [(0, 1, 2, 3)]); l = me.uv_layers.new(name='u'); [setattr(l.data[i], 'uv', q) for i, q in enumerate(((0, 0), (1, 0), (1, 1), (0, 1)))]; me.materials.append(M[k]); o = bpy.data.objects.new('q', me); add(o, onde); o.matrix_world = R
def luminaria(onde, x, z, w=26, cor=(1, .84, .64)): cil(onde, x, HY-.012, z, HY-.002, .075, 'cromo'); cil(onde, x, HY-.016, z, HY-.011, .055, 'luz'); ponto(x, HY-.03, z, w, cor, .06)
def abajur(onde, x, y, z, alto=.42, r=.13): cil(onde, x, y, z, y+.02, .075, 'dourado'); cil(onde, x, y+.02, z, y+alto*.55, .014, 'dourado'); cil(onde, x, y+alto*.5, z, y+alto, r, 'abajur', r*.72, 28); d = bpy.data.lights.new('l', 'POINT'); d.energy = 9; d.color = (1, .72, .42); d.shadow_soft_size = .08; o = bpy.data.objects.new('l', d); o.location = (x, -z, y+alto+.06); sc.collection.objects.link(o)
def rodape(onde, x0, z0, x1, z1, m='escura', a=.11, e=.016): cx(onde, x0, 0, z0, x1, a, z1, m, 'B')
# --- the reception: marble, a wall of slats behind the counter, green and gold
Z0 = 1.5; CO = (-1.2, .8)
face([(-HX, 0, HZ), (HX, 0, HZ), (HX, 0, Z0), (-HX, 0, Z0)], 'marmore', 'piso')
cx('saguao', -HX, HY, Z0, HX, HY+.02, HZ, 'branca', 'TWENS')
face([(-HX, 0, HZ), (-HX, 0, Z0), (-HX, HY, Z0), (-HX, HY, HZ)], 'creme', 'saguao'); face([(HX, 0, Z0), (HX, 0, HZ), (HX, HY, HZ), (HX, HY, Z0)], 'creme', 'saguao')
def fundo(x0, y0, x1, y1, m): face([(x0, y0, Z0), (x1, y0, Z0), (x1, y1, Z0), (x0, y1, Z0)], m, 'saguao')
fundo(-HX, 0, CO[0], HY, 'verdeq'); fundo(CO[0], 2.45, CO[1], HY, 'creme'); fundo(CO[1], 0, HX, HY, 'creme')
def frente(x0, y0, x1, y1): face([(x1, y0, HZ), (x0, y0, HZ), (x0, y1, HZ), (x1, y1, HZ)], 'creme', 'saguao')
VAOS = [(-5.1, .25, -3.25, 2.5), (-3.15, .25, -1.3, 2.5), (-.95, .05, .95, 2.25), (1.3, .25, 3.15, 2.5), (3.25, .25, 5.1, 2.5)]; fim_ = -HX
for x0, y0, x1, y1 in VAOS: frente(fim_, 0, x0, HY); frente(x0, 0, x1, y0); frente(x0, y1, x1, HY); fim_ = x1
frente(fim_, 0, HX, HY)
for i, (x0, y0, x1, y1) in enumerate(VAOS):
    if i == 2: continue
    M.setdefault('dia', mat('dia', (.95, .92, .86), emit=1.5)); v_ = cx('saguao', x0, y0, HZ+.03, x1, y1, HZ+.04, 'dia', 'S'); v_['fora'] = 1
    for a in (x0-.02, (x0+x1)/2-.025, x1-.03): cx('saguao', a, y0-.02, HZ, a+.05, y1+.02, HZ-.06, 'preto', 'S')
    for b in (y0-.03, y1-.02): cx('saguao', x0-.02, b, HZ, x1+.02, b+.05, HZ-.06, 'preto', 'S')
for x0, x1 in ((-5.3, -4.75), (-1.62, -1.12), (1.12, 1.62), (4.75, 5.3)): pano('saguao', x0, x1, HZ-.17, .03, 2.66, 'cortina', 5, .035)
for x0, x1 in ((-5.35, -1.08), (1.08, 5.35)): cx('saguao', x0, 2.64, HZ-.25, x1, 2.80, HZ-.05, 'escura', 'S')
v_ = cx('saguao', -.93, .06, HZ+.03, .93, 2.22, HZ+.04, 'dia', 'S'); v_['fora'] = 1
for s in (-1, 1):
    cx('saguao', s*.92, 0, HZ, s*1.0, 2.3, HZ-.08, 'dourado', 'S'); cx('saguao', 0, .02, HZ, s*.92, .1, HZ-.06, 'dourado', 'S'); cx('saguao', s*.005, .02, HZ, s*.05, 2.2, HZ-.06, 'dourado', 'S'); cil('saguao', s*.115, .75, HZ-.12, 1.45, .016, 'dourado', seg=12)
    [cx('saguao', s*.10, y, HZ-.06, s*.13, y+.02, HZ-.12, 'dourado', 'S') for y in (.85, 1.33)]
cx('saguao', -1.0, 2.2, HZ, 1.0, 2.3, HZ-.08, 'dourado', 'S'); cx('saguao', -.30, 2.40, HZ, .30, 2.58, HZ-.04, 'verde', 'S'); letras('saguao', 'SAÍDA', 0, 2.44, HZ-.045, .12, 180, 'luz')
rodape('saguao', -HX, Z0, -HX+.018, HZ); rodape('saguao', HX-.018, Z0, HX, HZ); rodape('saguao', CO[1], Z0, HX, Z0+.018)
cx('saguao', -.95, 0, 6.15, .95, .012, 7.3, 'borracha', 'B'); cx('saguao', -1.0, 0, 6.1, 1.0, .008, 7.35, 'preto', 'B')
# the ceiling's drop with light round it, and a ring lamp
for x0, z0, x1, z1 in ((-HX, Z0, HX, Z0+.5), (-HX, HZ-.5, HX, HZ), (-HX, Z0+.5, -HX+.5, HZ-.5), (HX-.5, Z0+.5, HX, HZ-.5)): cx('saguao', x0, HY-.13, z0, x1, HY, z1, 'branca', 'T')
for x0, z0, x1, z1 in ((-HX+.5, Z0+.5, HX-.5, Z0+.53), (-HX+.5, HZ-.53, HX-.5, HZ-.5), (-HX+.5, Z0+.53, -HX+.53, HZ-.53), (HX-.53, Z0+.53, HX-.5, HZ-.53)): cx('saguao', x0, HY-.05, z0, x1, HY-.03, z1, 'ledq')
for r_, y_ in ((.62, 2.42), (.40, 2.24)):
    bpy.ops.mesh.primitive_torus_add(major_radius=r_, minor_radius=.02, major_segments=56, minor_segments=8, location=(1.3, -4.4, y_)); o = bpy.context.object; o.data.materials.append(M['abajur']); sc.collection.objects.unlink(o); add(o, 'saguao'); [cil('saguao', 1.3+r_*math.cos(a), y_, 4.4+r_*math.sin(a), HY, .003, 'preto', seg=5) for a in (0, 2.1, 4.2)]
for x, z in ((-4.4, 3.4), (-3.3, 3.4), (-2.2, 3.4), (-3.3, 5.6), (-.2, 3.0), (-.2, 5.8), (2.4, 2.4), (3.4, 5.9), (4.7, 4.1)): luminaria('saguao', x, z, 30)
# behind the counter: slats, the name in gold, the keys
cx('saguao', -5.2, 1.0, Z0, -1.45, 2.55, Z0+.02, 'escura', 'N')
for k in range(47): cx('saguao', -5.19+k*.08, 1.0, Z0+.02, -5.145+k*.08, 2.55, Z0+.05, 'madeira', 'N')
cx('saguao', -5.22, 2.55, Z0, -1.43, 2.60, Z0+.09, 'dourado', 'N'); cx('saguao', -5.2, 2.54, Z0+.06, -1.45, 2.55, Z0+.07, 'ledq'); letras('saguao', 'HOTEL ESTRADA', -3.95, 2.12, Z0+.055, .23, 0, 'dourado'); letras('saguao', 'R E C E P Ç Ã O', -3.95, 1.93, Z0+.055, .085, 0, 'dourado')
cx('saguao', -2.55, 1.32, Z0+.02, -1.6, 2.28, Z0+.09, 'escura', 'N', .006)
for j in range(3):
    for i in range(3):
        x, y = -2.44+i*.29, 1.42+(2-j)*.29; cx('saguao', x, y, Z0+.09, x+.2, y+.2, Z0+.095, 'preto', 'N'); letras('saguao', '%d0%d' % (3-j, i+1), x+.1, y+.145, Z0+.097, .045, 0, 'dourado')
        if (i+j) % 3: cil('saguao', x+.1, y+.10, Z0+.105, y+.115, .012, 'dourado', seg=10); cx('saguao', x+.085, y+.02, Z0+.098, x+.115, y+.10, Z0+.106, ('vermelho', 'dourado')[j % 2], 'N')
# the counter
C = (-5.5, 2.55, -1.75, 3.15)
cx('moveis', C[0], 0, C[1], C[2], 1.02, C[3], 'escura', 'BW'); cx('moveis', C[0], 1.02, C[1]-.05, C[2]+.05, 1.07, C[3]+.06, 'marmore', 'W', .008); cx('moveis', C[2]-.6, 0, Z0, C[2], 1.02, C[1], 'escura', 'BNS'); cx('moveis', C[2]-.62, 1.02, Z0, C[2]+.05, 1.07, C[1]-.05, 'marmore', 'N')
cx('moveis', C[0], 0, C[3], C[2]+.01, .09, C[3]+.012, 'dourado', 'BWN'); cx('moveis', C[0], .955, C[3], C[2]+.01, .975, C[3]+.012, 'ledq', 'WN')
for k in range(34): cx('moveis', C[0]+.03+k*.11, .12, C[3], C[0]+.10+k*.11, .94, C[3]+.02, 'madeira', 'NW')
cx('moveis', -4.35, 1.07, 2.70, -4.05, 1.08, 2.88, 'preto', 'B'); cil('moveis', -4.2, 1.08, 2.79, 1.20, .02, 'preto'); cx('moveis', -4.47, 1.17, 2.80, -3.93, 1.50, 2.83, 'preto', '', .005); cx('moveis', -4.45, 1.19, 2.795, -3.95, 1.48, 2.80, 'tela', 'S'); cx('moveis', -4.40, 1.07, 2.56, -4.0, 1.085, 2.67, 'preto', 'B', .004)
cx('moveis', -2.95, 1.07, 2.72, -2.55, 1.095, 2.98, 'couro', 'B', .004); cx('moveis', -2.93, 1.095, 2.74, -2.755, 1.098, 2.96, 'lencol', 'B'); cx('moveis', -2.745, 1.095, 2.74, -2.57, 1.098, 2.96, 'lencol', 'B')
cil('moveis', -3.62, 1.07, 3.03, 1.08, .045, 'dourado'); cil('moveis', -3.62, 1.08, 3.03, 1.115, .04, 'dourado', .012); cil('moveis', -3.62, 1.115, 3.03, 1.13, .006, 'preto')
m_ = cx('moveis', -.045, 0, -.09, .045, .035, .09, 'preto', '', .008); v_ = cx('moveis', -.035, .0355, -.075, .035, .037, -.01, 'tela', 'B'); tc = [cx('moveis', -.03+a*.022, .0355, .005+b*.02, -.014+a*.022, .039, .018+b*.02, 'branco' if b < 3 else ('vermelho', 'trilho', 'verde')[a], 'B') for a in range(3) for b in range(4)]
for q in (m_, v_, *tc): q.matrix_world = Matrix.Translation((-3.22, -3.03, 1.10))@Matrix.Rotation(math.radians(24), 4, 'X')
abajur('moveis', -5.15, 1.07, 2.85, .46, .15); abajur('moveis', -2.05, 1.07, 2.82, .46, .15)
# the lounge: rug, sofa, armchair, a round table; the lift
cx('moveis', 2.0, 0, 2.1, 4.75, .012, 5.7, 'carpete', 'B'); cx('moveis', 2.08, .012, 2.18, 4.67, .0135, 5.62, 'dourado', 'B'); cx('moveis', 2.11, .0135, 2.21, 4.64, .015, 5.59, 'carpete', 'B')
def estofado(x0, z0, x1, z1, lugares, m, frente_):
    """A sofa or an armchair, its back on the side away from `frente_` ('W' or 'S': to the way in)."""
    w, d = (z1-z0, x1-x0) if frente_ == 'W' else (x1-x0, z1-z0); L = []; k = len(partes['moveis']); b = .17
    macio('moveis', 0, .12, 0, w, .34, d, m, .05, .004); macio('moveis', 0, .30, 0, w, .84, .24, m, .08, .006, semente=3)
    for s in (0, 1): macio('moveis', s*(w-b), .14, .02, b+s*(w-b), .62, d, m, .06, .005, semente=s)
    q = (w-2*b)/lugares
    for i in range(lugares): macio('moveis', b+i*q+.004, .32, .20, b+(i+1)*q-.004, .47, d+.015, m, .055, .008, semente=i+5); almofada('moveis', b+(i+.5)*q, .64, .30, q*.86, .40, .17, m if i % 2 else 'manta', 0, 78)
    for x in (.07, w-.07):
        for z in (.07, d-.07): cil('moveis', x, 0, z, .13, .018, 'dourado', .026, 12)
    R = Matrix.Translation((x0, -z0, 0)) if frente_ == 'S' else Matrix.Translation((x1, -z0, 0))@Matrix.Rotation(math.radians(-90), 4, 'Z')
    bpy.context.view_layer.update()
    for o in partes['moveis'][k:]: o.matrix_world = R@o.matrix_world
estofado(4.55, 2.9, 5.45, 5.3, 3, 'sofa', 'W'); estofado(2.95, 2.25, 3.85, 3.05, 1, 'couro', 'S')
cil('moveis', 3.4, 0, 4.15, .02, .24, 'dourado'); cil('moveis', 3.4, .02, 4.15, .40, .03, 'dourado'); cil('moveis', 3.4, .40, 4.15, .435, .42, 'marmore', seg=48); cx('moveis', 3.25, .435, 4.10, 3.50, .447, 4.42, 'azul', 'B', .002); cx('moveis', 3.27, .447, 4.13, 3.48, .457, 4.40, 'vermelho', 'B', .002)
EX = (1.35, 2.45)
for s, x in ((-1, EX[0]), (1, EX[1])): cx('saguao', x, 0, Z0, x+s*.12, 2.3, Z0+.05, 'dourado', 'N')
cx('saguao', EX[0]-.12, 2.18, Z0, EX[1]+.12, 2.3, Z0+.05, 'dourado', 'N'); cx('saguao', EX[0], .01, Z0, 1.897, 2.18, Z0+.02, 'elev', 'N'); cx('saguao', 1.903, .01, Z0, EX[1], 2.18, Z0+.02, 'elev', 'N'); cx('saguao', 1.897, .01, Z0, 1.903, 2.18, Z0+.012, 'preto', 'N')
cx('saguao', 2.68, .98, Z0, 2.78, 1.22, Z0+.02, 'dourado', 'N', .004); cil('saguao', 0, 0, 0, .012, .025, 'ledq'); partes['saguao'][-1].matrix_world = Matrix.Translation((2.73, -Z0-.018, 1.12))@Matrix.Rotation(math.pi/2, 4, 'X'); cx('saguao', 1.75, 2.38, Z0, 2.05, 2.50, Z0+.03, 'preto', 'N'); letras('saguao', '1', 1.9, 2.405, Z0+.034, .09, 0, 'ledq')
quadro('saguao', 4.0, 1.75, Z0+.005, 1.5, .95, 0, 1); quadro('saguao', -HX+.005, 1.7, 4.9, 1.1, .8, 90, 2); quadro('saguao', HX-.005, 1.75, 4.1, 1.6, .8, 270, 3)
# leaflets of the region, by the left wall
cx('moveis', -5.48, 0, 4.25, -5.14, .78, 5.55, 'escura', 'B'); cx('moveis', -5.49, .78, 4.22, -5.11, .81, 5.58, 'marmore', 'W'); [cx('moveis', -5.14, .06, 4.28+k*.42, -5.132, .74, 4.67+k*.42, 'madeira', 'W') for k in range(3)]
for i in range(8): o = cx('moveis', -.004, 0, -.05, .004, .2, .05, ('vermelho', 'azul', 'dourado', 'verdeq')[i % 4], 'B'); o.matrix_world = Matrix.Translation((-5.33+.05*(i % 2), -(4.40+i*.075), .82))@Matrix.Rotation(math.radians(-14), 4, 'Y')
cil('moveis', -5.3, .81, 5.3, .98, .06, 'azul', .085)
# --- the corridor
Z1 = -7.5; cc = 'corredor'
face([(CO[0], 0, Z0), (CO[1], 0, Z0), (CO[1], 0, Z1), (CO[0], 0, Z1)], 'carpq', cc); cx(cc, -.78, 0, Z1+.5, .38, .008, Z0-.05, 'dourado', 'B'); cx(cc, -.73, .008, Z1+.55, .33, .0105, Z0-.10, 'passadeira', 'B')
cx(cc, CO[0], 2.6, Z1, CO[1], 2.62, Z0, 'branca', 'TWENS'); face([(CO[0], 2.45, Z0), (CO[0], 2.45, Z0-.12), (CO[1], 2.45, Z0-.12), (CO[1], 2.45, Z0)], 'creme', cc); cx(cc, CO[0], 2.45, Z0-.13, CO[1], 2.6, Z0-.12, 'creme', 'S')
P1 = (-1.95, -.95); P2 = (-2.9, -1.9); P3 = (-5.9, -4.9)
def parede_x(onde, x, vira, z0, z1, m, alto, vaos=()):
    """A wall standing at `x`, seen from the side `vira` (1: from +x), with openings (z0, z1, y1)."""
    def f(a, b, c, d): p = [(x, c, b), (x, c, a), (x, d, a), (x, d, b)]; face(p if vira > 0 else p[::-1], m, onde)
    z = z0
    for a, b, t in sorted(vaos): f(z, a, 0, alto); f(a, b, t, alto); z = b
    f(z, z1, 0, alto)
parede_x(cc, CO[0], 1, Z1, Z0, 'creme', 2.6); parede_x(cc, CO[1], -1, Z1, Z0, 'creme', 2.6, [(*P1, 2.12)]); face([(CO[0], 0, Z1), (CO[1], 0, Z1), (CO[1], 2.6, Z1), (CO[0], 2.6, Z1)], 'verdeq', cc)
cx(cc, CO[1], 0, P1[1], .95, 2.12, P1[1]+.01, 'madeira', 'B'); cx(cc, CO[1], 0, P1[0]-.01, .95, 2.12, P1[0], 'madeira', 'B'); cx(cc, CO[1], 2.12, P1[0], .95, 2.13, P1[1], 'madeira'); face([(CO[1], .0005, P1[1]), (.95, .0005, P1[1]), (.95, .0005, P1[0]), (CO[1], .0005, P1[0])], 'dourado', cc)
def batente(onde, x, s, z0, z1):   # a door's frame, on the wall at `x`, standing out to the side `s`
    for a, b in ((z0-.08, z0), (z1, z1+.08)): cx(onde, x, 0, a, x+s*.018, 2.2, b, 'escura', 'B')
    cx(onde, x, 2.12, z0, x+s*.018, 2.2, z1, 'escura')
def folha_porta(onde, x, s, z0, z1, num):   # a door shut, on the wall
    cx(onde, x, .01, z0, x+s*.012, 2.12, z1, 'escura', 'B'); zm = (z0+z1)/2
    for a, b in ((.18, .92), (1.06, 1.98)): cx(onde, x+s*.012, a, z0+.13, x+s*.017, b, z1-.13, 'madeira'); cx(onde, x+s*.017, a+.04, z0+.17, x+s*.0185, b-.04, z1-.17, 'escura')
    cx(onde, x+s*.012, .94, z1-.13, x+s*.022, 1.12, z1-.07, 'cromo', '', .003); cx(onde, x+s*.05, 1.02, z1-.22, x+s*.062, 1.04, z1-.08, 'cromo', '', .003); cx(onde, x+s*.02, 1.02, z1-.10, x+s*.06, 1.04, z1-.08, 'cromo'); cx(onde, x+s*.022, 1.085, z1-.108, x+s*.0235, 1.10, z1-.092, 'verde' if num == '101' else 'laser')
    cx(onde, x+s*.0185, 1.5, zm-.11, x+s*.024, 1.64, zm+.11, 'dourado', '', .003); letras(onde, num, x+s*.0265, 1.535, zm, .095, 90*s, 'preto'); cil(onde, 0, 0, 0, .004, .012, 'cromo'); partes[onde][-1].matrix_world = Matrix.Translation((x+s*.019, -zm, 1.72))@Matrix.Rotation(math.pi/2, 4, 'Y')
batente(cc, CO[1], -1, *P1)
for p_, n_ in ((P2, '102'), (P3, '103')): batente(cc, CO[0], 1, *p_); folha_porta(cc, CO[0], 1, *p_, n_)
for x, s, vaos in ((CO[0], 1, (P3, P2)), (CO[1], -1, (P1,))):
    z = Z1
    for a, b in (*[(a-.08, b+.08) for a, b in vaos], (Z0, Z0)): rodape(cc, x, z, x+s*.016, a); cx(cc, x, .95, z, x+s*.02, 1.0, a, 'madeira'); cx(cc, x, .11, z, x+s*.006, .95, a, 'verdeq'); z = b
for z in (.4, -3.6, -6.6):   # sconces
    for x, s in ((CO[0], 1), (CO[1], -1)): cx(cc, x, 1.62, z-.04, x+s*.03, 1.86, z+.04, 'dourado'); cil(cc, x+s*.09, 1.64, z, 1.86, .06, 'abajur', .075); ponto(x+s*.12, 1.9, z, 0, (1, .8, .5)); d = bpy.data.lights.new('l', 'POINT'); d.energy = 7; d.color = (1, .76, .48); d.shadow_soft_size = .07; o = bpy.data.objects.new('l', d); o.location = (x+s*.12, -z, 1.94); sc.collection.objects.link(o)
for z in (.2, -1.45, -3.2, -5.0, -6.7): cil(cc, -.2, 2.588, z, 2.598, .075, 'cromo'); cil(cc, -.2, 2.584, z, 2.589, .055, 'luz'); ponto(-.2, 2.57, z, 20, (1, .86, .68), .06)
quadro(cc, CO[0]+.005, 1.6, -.6, .55, .75, 90, 4); quadro(cc, CO[1]-.005, 1.6, -4.4, .9, .65, 270, 5); quadro(cc, -.2, 1.72, Z1+.005, .95, .75, 0, 6)
cx(cc, -.72, .80, Z1, .32, .84, Z1+.34, 'marmore', '', .005); [cx(cc, x, 0, Z1+.30, x+.03, .80, Z1+.33, 'dourado', 'B') for x in (-.70, .27)]; [cx(cc, x, 0, Z1+.02, x+.03, .80, Z1+.05, 'dourado', 'B') for x in (-.70, .27)]
cx(cc, -.42, 2.34, Z0-.10, .02, 2.36, Z0-.08, 'dourado'); cx(cc, -.62, 2.22, Z0+.02, .22, 2.40, Z0+.05, 'escura'); letras(cc, '101 - 103', -.2, 2.27, Z0+.055, .10, 0, 'dourado')
# --- the room: X0 to HX, QZ (by the corridor's door) to Z1; the bathroom in its corner
X0, QZ, QY = .95, -.8, 2.6; q_ = 'quarto'; BX, BZ = 3.1, -5.15
face([(X0, 0, QZ), (HX, 0, QZ), (HX, 0, Z1), (X0, 0, Z1)], 'carpq', q_); cx(q_, X0, QY, Z1, HX, QY+.02, QZ, 'branca', 'TWENS')
parede_x(q_, X0, 1, BZ, QZ, 'verdeq', QY, [(*P1, 2.12)]); parede_x(q_, HX, -1, Z1, QZ, 'creme', QY); face([(HX, 0, QZ), (X0, 0, QZ), (X0, QY, QZ), (HX, QY, QZ)], 'creme', q_)
JX, JY = (3.45, 5.25), (.72, 2.32)   # the window
for a in ((BX, 0, JX[0], QY), (JX[1], 0, HX, QY), (JX[0], 0, JX[1], JY[0]), (JX[0], JY[1], JX[1], QY)): face([(a[0], a[1], Z1), (a[2], a[1], Z1), (a[2], a[3], Z1), (a[0], a[3], Z1)], 'creme', q_)
v_ = cx(q_, JX[0], JY[0], Z1-.04, JX[1], JY[1], Z1-.03, 'dia', 'N'); v_['fora'] = 1
for x in (JX[0]-.02, sum(JX)/2-.025, JX[1]-.03): cx(q_, x, JY[0]-.02, Z1, x+.05, JY[1]+.02, Z1+.05, 'branco', 'N')
for y in (JY[0]-.03, JY[1]-.02): cx(q_, JX[0]-.02, y, Z1, JX[1]+.02, y+.05, Z1+.05, 'branco', 'N')
cx(q_, JX[0]-.08, JY[0]-.06, Z1, JX[1]+.08, JY[0]-.03, Z1+.14, 'marmore', 'N', .004); pano(q_, 3.18, 3.68, Z1+.20, .03, 2.44, 'cortina', 5, .04); pano(q_, 5.02, 5.46, Z1+.20, .03, 2.44, 'cortina', 5, .04); cil(q_, 0, -1.16, 0, 1.16, .014, 'dourado'); partes[q_][-1].matrix_world = Matrix.Translation((4.32, -Z1-.20, 2.46))@Matrix.Rotation(math.pi/2, 4, 'Y')
batente(q_, X0, 1, *P1)
face([(BX, 0, BZ), (BX, 0, Z1), (BX, QY, Z1), (BX, QY, BZ)][::-1], 'creme', q_) if False else parede_x(q_, BX, 1, Z1, BZ, 'creme', QY)
VB = (1.05, 1.95)
for a in ((X0, 0, VB[0], QY), (VB[1], 0, BX, QY), (VB[0], 2.12, VB[1], QY)): face([(a[0], a[1], BZ), (a[2], a[1], BZ), (a[2], a[3], BZ), (a[0], a[3], BZ)], 'creme', q_)
cx(q_, 1.98, .02, BZ+.03, 2.94, 2.16, BZ+.065, 'madeira', '', .004); [cx(q_, 1.98, y, BZ+.065, 2.94, y+.10, BZ+.075, 'escura') for y in (.25, 1.05, 1.88)]; cx(q_, .97, 2.20, BZ+.02, 3.02, 2.24, BZ+.045, 'preto'); [cx(q_, x, 2.06, BZ+.066, x+.04, 2.26, BZ+.08, 'preto') for x in (2.12, 2.72)]; cx(q_, 2.05, .95, BZ+.075, 2.08, 1.25, BZ+.11, 'preto', '', .004)
for a in ((X0, BZ, X0+.016, P1[0]-.08), (HX-.016, Z1, HX, QZ), (BX, Z1, BX+.016, BZ), (1.0, QZ-.016, HX, QZ), (BX, Z1, HX, Z1+.016)): rodape(q_, *a, 'branco', .10)
cx(q_, X0, .10, -4.95, X0+.05, 1.42, -2.05, 'escura', 'W'); [cx(q_, X0+.05, .12, -4.94+k*.29, X0+.075, 1.40, -4.665+k*.29, 'manta', 'W', .012) for k in range(10)]; cx(q_, X0, 1.42, -4.97, X0+.09, 1.45, -2.03, 'dourado', 'W'); cx(q_, X0, 1.45, -4.95, X0+.03, 1.462, -2.05, 'ledq', 'W')
quadro(q_, X0+.005, 1.96, -3.5, 1.25, .62, 90, 7); quadro(q_, 3.65, 1.65, QZ-.005, .01, .01, 180, 8) if False else None
quadro(q_, HX-.005, 1.65, -1.65, .55, .75, 270, 8); quadro(q_, BX+.005, 1.6, -5.75, .5, .65, 90, 9)
for x, z in ((1.6, -1.45), (3.9, -1.9), (3.9, -4.6), (4.3, -6.5), (2.1, -3.5)): luminaria_ = (cil(q_, x, QY-.012, z, QY-.002, .07, 'cromo'), cil(q_, x, QY-.016, z, QY-.011, .052, 'luz'), ponto(x, QY-.03, z, 20, (1, .84, .64), .06))
cx(q_, 4.0, QY-.20, -1.0, 4.9, QY-.02, QZ, 'branco', 'S', .01); [cx(q_, 4.04, QY-.17+k*.03, -1.004, 4.86, QY-.158+k*.03, -1.0, 'preto', 'S') for k in range(3)]
# the bed, with its nightstands
b_ = 'qmoveis'; BZ0, BZ1 = -4.35, -2.65
cx(b_, X0+.08, .06, BZ0+.05, 3.02, .28, BZ1-.05, 'escura', 'B'); macio(b_, X0+.09, .26, BZ0+.02, 3.06, .52, BZ1-.02, 'lencol', .06, .002, 6)
macio(b_, 1.62, .30, BZ0-.03, 3.12, .575, BZ1+.03, 'lencol', .07, .016, 6, 2); macio(b_, 2.34, .27, BZ0-.05, 3.15, .60, BZ1+.05, 'manta', .07, .012, 6, 9); macio(b_, 1.62, .53, BZ0-.02, 1.95, .615, BZ1+.02, 'lencol', .04, .012, 6, 4)
for z in (-3.93, -3.07): almofada(b_, 1.36, .62, z, .72, .48, .19, 'lencol', 90, 24); almofada(b_, 1.56, .68, z, .60, .42, .16, 'lencol', 90, 40)
almofada(b_, 1.77, .72, -3.5, .55, .30, .14, 'manta', 90, 48)
for z0, z1 in ((-4.86, -4.42), (-2.58, -2.18)):
    cx(b_, X0+.08, .16, z0, X0+.50, .50, z1, 'madeira', '', .004); cx(b_, X0+.08, .50, z0-.01, X0+.52, .525, z1+.01, 'marmore', '', .004); [cx(b_, X0+.50, .18+k*.16, z0+.02, X0+.512, .32+k*.16, z1-.02, 'escura') for k in (0, 1)]; [cil(b_, X0+.525, .245+k*.16, (z0+z1)/2, .255+k*.16, .014, 'dourado') for k in (0, 1)]; [cil(b_, x, 0, z, .16, .012, 'dourado') for x in (X0+.13, X0+.45) for z in (z0+.05, z1-.05)]; abajur(b_, X0+.27, .525, (z0+z1)/2, .44, .13)
cx(b_, X0+.38, .525, -2.33, X0+.50, .533, -2.25, 'preto', 'B', .002); cx(b_, X0+.36, .525, -4.80, X0+.50, .545, -4.70, 'azul', 'B', .002)
macio(b_, 3.32, .0, -4.15, 3.72, .46, -2.85, 'couro', .05, .004); cx(b_, 3.3, 0, -4.17, 3.74, .05, -2.83, 'escura', 'B')
# (what's before the bed is its bench) the dresser, the television, the little fridge
cx(b_, 5.02, .10, -4.4, 5.48, .74, -2.5, 'madeira', 'E', .004); cx(b_, 5.0, .74, -4.42, 5.49, .77, -2.48, 'marmore', 'E'); cx(b_, 5.06, 0, -4.36, 5.48, .10, -2.54, 'preto', 'BE')
for i in range(3):
    for j in range(2):
        if i == 2: continue
        cx(b_, 5.012, .13+j*.30, -4.38+i*.62, 5.02, .41+j*.30, -3.78+i*.62, 'escura', 'E'); cx(b_, 4.995, .26+j*.30, -4.18+i*.62, 5.012, .275+j*.30, -3.98+i*.62, 'dourado')
cx(b_, 5.008, .13, -3.12, 5.02, .71, -2.52, 'preto', 'E'); cx(b_, 4.99, .3, -3.09, 5.008, .55, -3.07, 'cromo')
cx(b_, 5.44, 1.05, -4.18, 5.485, 1.82, -2.82, 'preto', 'E', .006); M['tv'] = mat('tv', (.012, .022, .034), .2, emit=.6); cx(b_, 5.437, 1.07, -4.16, 5.44, 1.80, -2.84, 'tv', 'E')
cil(b_, 5.2, .77, -2.75, .79, .11, 'cromo'); [cil(b_, 5.2+a, .79, -2.75+c, .90, .028, 'box', .034) for a, c in ((-.04, .03), (.04, -.03))]; cil(b_, 5.28, .77, -4.15, .99, .055, 'preto', .045); cx(b_, 5.13, .77, -3.7, 5.33, .78, -3.4, 'lencol', 'B')
# the desk, its computer and chair
cx(b_, 4.82, .72, -6.95, 5.49, .755, -5.45, 'madeira', 'E', .004); [cx(b_, 4.86, 0, z, 5.47, .72, z+.03, 'preto', 'BT') for z in (-6.93, -5.50)]; cx(b_, 4.9, .55, -5.95, 5.46, .72, -5.50, 'escura')
cx(b_, 5.22, .755, -6.36, 5.42, .77, -6.04, 'preto', 'B', .004); cx(b_, 5.33, .77, -6.23, 5.36, .92, -6.17, 'preto'); cx(b_, 5.30, .88, -6.52, 5.325, 1.24, -5.88, 'preto', '', .005); M['pc'] = mat('pc', (.10, .32, .50), .2, emit=1.1); cx(b_, 5.297, .90, -6.50, 5.30, 1.22, -5.90, 'pc', 'E'); [cx(b_, 5.2955, .95+k*.055, -6.44, 5.297, .975+k*.055, -6.44+(.30, .42, .22, .36)[k], 'branco', 'E') for k in range(4)]
cx(b_, 5.0, .755, -6.42, 5.14, .772, -6.0, 'preto', 'B', .004); [cx(b_, 5.008+j*.031, .772, -6.41+i*.0268, 5.034+j*.031, .777, -6.388+i*.0268, 'prat', 'B') for j in range(4) for i in range(15)]; cx(b_, 5.02, .755, -5.90, 5.12, .78, -5.84, 'preto', 'B', .012); cx(b_, 5.1, .755, -6.88, 5.45, 1.13, -6.70, 'preto', 'B', .008); cil(b_, 5.36, .755, -5.65, .765, .08, 'preto'); cil(b_, 5.36, .765, -5.65, 1.12, .010, 'preto'); cx(b_, 5.05, 1.11, -5.67, 5.37, 1.13, -5.63, 'preto'); cx(b_, 5.06, 1.105, -5.665, 5.20, 1.11, -5.635, 'ledq')
# (a speaker each side of the monitor, where the computer's sound comes from: owner 2026-12-31; `cab_layout::beside_monitor`)
M['cone'] = mat('cone', (.20, .21, .23), .55)
for z in (-6.62, -5.79):
    cx(b_, 5.19, .757, z-.05, 5.32, .965, z+.05, 'escura', 'B', .006); cx(b_, 5.186, .763, z-.045, 5.192, .959, z+.045, 'preto', 'E', .002)
    for y, r, fundo in ((.825, .036, .012), (.915, .019, .005)):
        for r0, r1, m, a in ((r+.005, r+.005, 'cromo', 5.183), (r, r*.55, 'cone', 5.182), (r*.34, r*.34, 'prat', 5.180)):
            cil(b_, 0, 0, 0, .005, r1, m, r0, 28); partes[b_][-1].matrix_world = Matrix.Translation((a+.0025, -z, y))@Matrix.Rotation(math.pi/2, 4, 'Y')
    cx(b_, 5.183, .775, z+.032, 5.187, .779, z+.038, 'ledq', 'E')
# (its chair, sat on: the front of its seat at `hotel_room::CHAIR`, facing the desk)
sys.path.insert(0, AQUI); import cadeira_quarto
for o in cadeira_quarto.faz(M): add(o, b_); o.matrix_world = Matrix.Translation((4.62, 6.2, 0))@Matrix.Rotation(math.pi/2, 4, 'Z')
# the wardrobe by the door, the armchair by the window
cx(b_, 2.2, .0, -1.36, 3.7, 2.25, QZ-.01, 'escura', 'BS'); [cx(b_, 2.22+k*.495, .08, -1.375, 2.69+k*.495, 2.22, -1.36, 'madeira', 'S', .002) for k in range(3)]; [cx(b_, x, .95, -1.40, x+.015, 1.35, -1.375, 'dourado') for x in (2.64, 2.76, 3.24)]
k_ = len(partes['moveis']); estofado(3.22, -7.1, 3.98, -6.4, 1, 'sofa', 'S'); mv = partes['moveis'][k_:]; del partes['moveis'][k_:]; partes[b_] += mv
# --- the bathroom
w_ = 'banho'; X2 = 1.05; Z2 = -5.25; X3 = 3.0
M['ladr'] = mat('ladr', (2.6, 2.6, 2.5), .25, tex=('large_floor_tiles_02', 1.7, (0, 0, 0), .55, (.74, .73, .69))); M['pisob'] = mat('pisob', (1.2, 1.3, 1.35), .3, tex=('large_floor_tiles_02', 2.2))
face([(X2, .001, BZ), (X3, .001, BZ), (X3, .001, Z1), (X2, .001, Z1)], 'pisob', w_); cx(w_, X2, 2.45, Z1, X3, 2.47, Z2, 'branca', 'TWENS')
parede_x(w_, X2, 1, Z1, Z2, 'ladr', 2.45); parede_x(w_, X3, -1, Z1, Z2, 'ladr', 2.45); face([(X2, 0, Z1), (X3, 0, Z1), (X3, 2.45, Z1), (X2, 2.45, Z1)], 'ladr', w_)
for a in ((VB[1], 0, X3, 2.45), (VB[0], 2.12, VB[1], 2.45)): face([(a[2], a[1], Z2), (a[0], a[1], Z2), (a[0], a[3], Z2), (a[2], a[3], Z2)], 'ladr', w_)
cx(w_, VB[1], 0, Z2, VB[1]+.012, 2.12, BZ, 'madeira', 'B'); cx(w_, VB[0]-.10, 0, Z2, VB[0], 2.12, BZ+.001, 'madeira', 'B'); cx(w_, VB[0], 2.12, Z2, VB[1], 2.13, BZ, 'madeira')
cx(w_, X2, 1.10, Z1+.001, X3, 1.18, Z1+.006, 'azul', 'N')
S0, SZ = 1.95, -6.55   # the shower
cx(w_, S0, 0, Z1, X3, .06, SZ, 'louca', 'BNE', .006); cil(w_, 2.45, .06, -7.05, .063, .05, 'cromo'); cx(w_, S0, .06, SZ-.03, S0+.03, 2.05, SZ, 'cromo'); cx(w_, S0, 2.02, Z1, S0+.03, 2.05, SZ, 'cromo'); cx(w_, S0, 2.02, SZ-.03, X3, 2.05, SZ, 'cromo'); cx(w_, X3-.03, .06, SZ-.03, X3, 2.05, SZ, 'cromo'); cx(w_, 2.45, .06, SZ-.025, 2.475, 2.02, SZ-.005, 'cromo')
cil(w_, 2.6, 1.0, Z1+.05, 2.15, .011, 'cromo'); cx(w_, 2.59, 2.14, Z1+.05, 2.61, 2.16, Z1+.40, 'cromo'); cil(w_, 2.6, 2.10, Z1+.40, 2.125, .11, 'cromo'); cx(w_, 2.5, 1.0, Z1, 2.7, 1.05, Z1+.07, 'cromo', 'N', .01); cx(w_, 2.78, 1.2, Z1, 2.98, 1.215, Z1+.12, 'box'); [cil(w_, 2.82+k*.06, 1.215, Z1+.06, 1.38, .022, ('azul', 'lencol', 'dourado')[k]) for k in range(3)]
# the toilet
cx(w_, 1.17, .42, Z1, 1.57, .82, Z1+.19, 'louca', 'N', .02); cx(w_, 1.16, .82, Z1, 1.58, .85, Z1+.20, 'louca', 'N', .008); cil(w_, 1.37, .85, Z1+.10, .856, .025, 'cromo')
for y0, y1, r0, r1, m in ((0, .36, .125, .19, 'louca'), (.36, .405, .19, .20, 'louca'), (.405, .432, .205, .20, 'branco')): cil(w_, 0, y0, 0, y1, r0, m, r1, 32); partes[w_][-1].matrix_world = Matrix.Translation((1.37, 7.5-.42, (y0+y1)/2))@Matrix.Diagonal((1, 1.28, 1, 1))
cil(w_, 1.075, .70, -6.62, .71, .02, 'cromo'); cil(w_, 0, -.05, 0, .05, .055, 'lencol'); partes[w_][-1].matrix_world = Matrix.Translation((1.13, 6.62, .70))@Matrix.Rotation(math.pi/2, 4, 'X'); cil(w_, 1.72, 0, Z1+.14, .26, .09, 'cromo', .10)
# the basin and its mirror
cx(w_, 2.52, .30, -5.95, X3, .80, -5.27, 'madeira', 'E', .004); cx(w_, 2.48, .80, -5.98, X3, .84, -5.26, 'marmore', 'E', .004); cil(w_, 2.75, .84, -5.62, .96, .15, 'louca', .20, 32); cil(w_, 2.75, .945, -5.62, .962, .155, 'prat', .18, 32); cil(w_, 2.94, .84, -5.62, 1.12, .014, 'cromo'); cx(w_, 2.80, 1.10, -5.632, 2.95, 1.122, -5.608, 'cromo'); cx(w_, 2.513, .54, -5.90, 2.52, .56, -5.32, 'dourado')
cx(w_, X3-.02, 1.2, -5.95, X3, 2.0, -5.29, 'espelho', 'E'); [cx(w_, X3-.035, 1.18, z, X3, 2.02, z+.012, 'ledq', 'E') for z in (-5.97, -5.28)]; cil(w_, 2.62, .84, -5.33, .97, .03, 'azul'); cil(w_, 2.60, .84, -5.90, .94, .035, 'box')
for k in range(2): macio(w_, X2+.01, 1.10+k*.02, -6.15+k*.0, X2+.07, 1.62, -5.72, 'lencol', .02, .005) if k == 0 else cx(w_, X2, 1.61, -6.22, X2+.08, 1.63, -5.65, 'cromo')
cx(w_, 1.55, .002, -6.45, 2.35, .016, -5.95, 'manta', 'B', .005)
for x, z in ((1.5, -6.0), (2.45, -6.95), (2.3, -5.8)): cil(w_, x, 2.438, z, 2.448, .06, 'cromo'); cil(w_, x, 2.434, z, 2.439, .045, 'luz'); ponto(x, 2.42, z, 13, (1, .93, .84), .05)
# --- the door of one's room, by itself: shut, its hinge at (HGX, 0, HGZ)
HGX, HGZ = .945, -.955; k_ = len(partes['porta']); L_ = .985
cx('porta', HGX-.045, .008, HGZ-L_, HGX, 2.112, HGZ, 'escura', '', .002); folha_porta('porta', HGX-.045, -1, HGZ-L_, HGZ, '101'); D_ = partes['porta']
# (its handle by the edge away from the hinge)
for o in D_[k_+2:]:
    c = o.matrix_world.translation if o.type != 'MESH' or len(o.data.vertices) == 0 else o.matrix_world@(sum((v.co for v in o.data.vertices), Vector())/len(o.data.vertices))
    if HGZ-.25 < -c.y and .9 < c.z < 1.15: o.data.transform(o.matrix_world); o.matrix_world = Matrix(); [setattr(v.co, 'y', -(2*HGZ-L_)-v.co.y) for v in o.data.vertices]; o.data.flip_normals()
cx('porta', HGX, .94, HGZ-L_+.07, HGX+.01, 1.12, HGZ-L_+.13, 'cromo', '', .003); cx('porta', HGX+.038, 1.02, HGZ-L_+.08, HGX+.05, 1.04, HGZ-L_+.22, 'cromo', '', .003); cx('porta', HGX+.01, 1.02, HGZ-L_+.08, HGX+.05, 1.04, HGZ-L_+.10, 'cromo')
# --- Poly Haven's: plants, a clock, cameras
semp = lambda n: 'pebbles' not in n
coisa('potted_plant_01', 5.05, 0, 6.75, 30, 1.05, 4200, semp); coisa('potted_plant_01', -4.95, 0, 6.65, 140, .95, 3200, semp); coisa('potted_plant_04', -.2, .84, Z1+.17, 0, 1.2, 900); coisa('potted_plant_04', 5.28, .77, -3.0, 50, 1.0, 900); coisa('potted_plant_04', 3.55, .435, 3.95, 20, .9, 900); coisa('security_camera_01', 5.2, 2.5, 1.75, 215, .7, 700)
# --- light
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (.5, .52, .55, 1); w.node_tree.nodes['Background'].inputs[1].default_value = .08
bpy.context.view_layer.update()
FOTO = [('entrada', (.2, 1.7, 6.9), (-1.2, 1.2, 1.5)), ('recepcao', (-1.6, 1.65, 5.6), (-3.9, 1.35, 1.5)), ('estar', (-.8, 1.7, 5.9), (4.6, .8, 2.9)), ('corredor', (-.2, 1.6, 1.9), (-.1, 1.25, -7)), ('quarto', (1.35, 1.7, -1.4), (4.6, .75, -6.2)), ('cama', (4.75, 1.65, -5.2), (1.4, .7, -2.7)), ('mesa', (3.1, 1.65, -4.5), (5.2, .75, -6.6)), ('pc', (4.62, 1.22, -5.95), (5.3, .98, -6.22)), ('banheiro', (1.35, 1.75, -5.0), (2.2, .8, -7.3)), ('saida', (-.8, 1.7, 1.9), (.6, 1.3, 7.5))]
print('Q pecas', {k: (len(v), sum(len(o.data.polygons) for o in v)) for k, v in partes.items()})
if SO:
    sc.view_settings.exposure = float(os.environ.get('EXPO', 0))
    for f in [f for f in FOTO if not os.environ.get('SO') or f[0] in os.environ['SO'].split(',')]: foto(*f)
    print('Q feito'); sys.exit()
exec(open(AQUI+'/hotel_assa.py', encoding='utf-8').read())
