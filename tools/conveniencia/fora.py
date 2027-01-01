# What's seen through the convenience store's windows (owner 2026-12-30: "really realistic, and a station out there"): a
# real place (Poly Haven's 360 photos `mall_parking_lot` and `evening_road_01`, CC0: https://polyhaven.com) with a filling
# station modelled on its ground, four of them (`POSTOS`: owner, "some four, so that it's not always the same"), lit by the photo's own sky, by day and by night, in Blender 3.6, for `interior.py`.
#   blender -t 3 -b --python fora.py -- <Poly Haven's dir> <out dir> <samples> [width] [dia|noite] [p0..p3]
# The shop's space: x right, y up, z out of the door; here X = x, Y = -z, Z = y. Seen from `CENTRO`; `fora_<which>_dia.png`,
# `fora_<which>_noite.png`: from -85 to 85 degrees (0 out of the door, + to the right), from -42 to 43 up, evenly.
import functools; print = functools.partial(print, flush=True)
import bpy, sys, os, math, random, numpy as np
from mathutils import Matrix, Vector
A_ = sys.argv[sys.argv.index('--')+1:]; PH, SAI, AM = A_[0], A_[1], int(A_[2]); LARG = next((int(a) for a in A_[3:] if a.isdigit()), 4096); QUAIS = [n for n in ('dia', 'noite') if n in A_[3:]] or ['dia', 'noite']; os.makedirs(SAI, exist_ok=True)
# each: its photo, where in it (across) the door looks, its name and the short one, its colour, its roof (middle, half its width,
# how far, how high), its islands, asphalt of its own over the photo's ground, the lorries (place, turn, the curtain's and the cab's
# colours), how far along its price sign is, by how much the day's light is
POSTOS = [
    dict(foto='mall_parking_lot', olha=.236, nome='POSTO RODOVIA', curto='RODOVIA', cor=(.42, .012, .016), teto=(1.5, 11, 17.5, 5.3), ilhas=(-6.6, 0, 6.6), chao=False, carretas=[(-4.7, 25.1, 90, 'lona', 'azul')], placa=0, luz=-.35, carro=(-11.5, 9.7, 24)),
    dict(foto='evening_road_01', olha=.20, nome='POSTO ESTRELA', curto='ESTRELA', cor=(.002, .13, .035), teto=(-1.5, 8.2, 16, 4.9), ilhas=(-4.3, 4.3), chao=True, carretas=[(19, 13.5, 14, 'lonav', 'cabb')], placa=-1.5, luz=.55, carro=None),
    dict(foto='mall_parking_lot', olha=.085, nome='POSTO DO SOL', curto='DO SOL', cor=(.008, .055, .27), teto=(2.5, 13.5, 18.5, 5.9), ilhas=(-9, -3, 3, 9), chao=False, carretas=[(-6.5, 26.6, 90, 'lonab', 'cabl'), (-21, 11.5, -28, 'lona', 'cabb')], placa=3.4, luz=-.35, carro=None),
    dict(foto='evening_road_01', olha=.70, nome='POSTO BOA VIAGEM', curto='BOA VIAGEM', cor=(.70, .10, .002), teto=(1, 10, 16.5, 5.4), ilhas=(-5.6, 0, 5.6), chao=True, carretas=[(-17, 14, -14, 'lonab', 'cabv'), (-4, 24.6, 90, 'lona', 'cabb')], placa=1.4, luz=.45, carro=(10.5, 10.2, -30)),
]
QUAL = next((int(a[1]) for a in A_[3:] if len(a) == 2 and a[0] == 'p'), 0); K = POSTOS[QUAL]
FOTO, OLHA = PH+'/'+K['foto']+'/'+K['foto'], K['olha']
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; rnd = random.Random(5)
HZ = 4.5; CENTRO = (0, 1.65, HZ-2); r_ = math.radians
sc.render.engine = 'CYCLES'; sc.cycles.samples = AM; sc.cycles.max_bounces = 5
try:
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    if any(d.use for d in p.devices): sc.cycles.device = 'GPU'
except Exception as e: print('Q sem placa', e)
def imagem(f, dado=False):
    i = bpy.data.images.load(f, check_existing=True); i.colorspace_settings.name = 'Non-Color' if dado else i.colorspace_settings.name; return i
def mat(nome, cor, rough=.5, metal=0, emit=0, suja=0, tex=None, verniz=0):
    """`suja`: how much dirt runs down it and lies on it; `tex`: (Poly Haven's texture, metres a repeat)."""
    m = bpy.data.materials.new(nome); m.use_nodes = True; n, l = m.node_tree.nodes, m.node_tree.links; b = n['Principled BSDF'].inputs
    b['Base Color'].default_value = (*cor, 1); b['Roughness'].default_value = rough; b['Metallic'].default_value = metal; b['Clearcoat'].default_value = verniz
    if emit: b['Emission'].default_value = (*cor, 1); b['Emission Strength'].default_value = emit
    c = n.new('ShaderNodeTexCoord'); de = None
    if tex:
        t = n.new('ShaderNodeTexImage'); d = PH+'/'+tex[0]+'/textures/'+tex[0]; t.image = imagem(d+'_diff_1k.jpg'); t.projection = 'BOX'; t.projection_blend = .2; mp = n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (1/tex[1],)*3; l.new(c.outputs['Object'], mp.inputs[0]); l.new(mp.outputs[0], t.inputs[0]); de = t.outputs[0]
    if suja:
        a = n.new('ShaderNodeTexNoise'); mp = n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (5, 5, .7); a.inputs['Scale'].default_value = 1.6; a.inputs['Detail'].default_value = 9; g = n.new('ShaderNodeTexNoise'); g.inputs['Scale'].default_value = 1.1; g.inputs['Detail'].default_value = 8
        x = n.new('ShaderNodeMath'); x.operation = 'MULTIPLY'; r = n.new('ShaderNodeValToRGB'); e = r.color_ramp.elements; e[0].position = .14; e[1].position = .36; e[0].color = (1-suja,)*3+(1,); e[1].color = (1, 1, 1, 1); q = n.new('ShaderNodeMixRGB'); q.blend_type = 'MULTIPLY'; q.inputs[0].default_value = 1; q.inputs[1].default_value = (*cor, 1)
        l.new(c.outputs['Object'], mp.inputs[0]); l.new(mp.outputs[0], a.inputs['Vector']); l.new(c.outputs['Object'], g.inputs['Vector']); l.new(a.outputs['Fac'], x.inputs[0]); l.new(g.outputs['Fac'], x.inputs[1]); l.new(x.outputs[0], r.inputs[0]); l.new(r.outputs[0], q.inputs[2])
        if de: l.new(de, q.inputs[1])
        de = q.outputs[0]
    if de: l.new(de, b['Base Color'])
    return m
M = dict(cimento=mat('cimento', (.5, .5, .5), .85, tex=('concrete_pavement_03', 2.2), suja=.15), branco=mat('branco', (.72, .73, .74), .38, suja=.22, verniz=.2), teto=mat('teto', (.66, .67, .68), .5, suja=.12), asfalto=mat('asfalto', (.2, .2, .2), .85, tex=('asphalt_02', 3.2), suja=.35), tinta=mat('tinta', (.62, .62, .60), .7, suja=.45), lonav=mat('lonav', (.36, .03, .03), .5, suja=.35), lonab=mat('lonab', (.03, .10, .26), .5, suja=.35), cabb=mat('cabb', (.62, .63, .64), .3, suja=.25, verniz=.5), cabl=mat('cabl', (.60, .17, .01), .3, suja=.2, verniz=.5), cabv=mat('cabv', (.32, .012, .014), .3, suja=.2, verniz=.5), marca=mat('marca', K['cor'], .28, suja=.18, verniz=.5), cinza=mat('cinza', (.16, .165, .175), .42, suja=.2), aco=mat('aco', (.56, .57, .58), .28, 1, suja=.25),
         preto=mat('preto', (.018, .018, .02), .45), borracha=mat('borracha', (.012, .012, .012), .6), vidro=mat('vidro', (.012, .016, .02), .05, 0, verniz=1), tela=mat('tela', (.50, .72, .55), emit=.55), amarelo=mat('amarelo', (.72, .42, .02), .5, suja=.35), verde=mat('verde', (.02, .19, .07), .4), azul=mat('azul', (.012, .06, .22), .35, suja=.2, verniz=.4),
         lona=mat('lona', (.60, .61, .62), .5, suja=.42), pneu=mat('pneu', (.02, .02, .02), .9, suja=.3), lanterna=mat('lanterna', (.45, .008, .008), .2, verniz=1), lampada=mat('lampada', (1, .96, .9), emit=1.2), letra=mat('letra', (.95, .95, .93), .4, emit=.35), numero=mat('numero', (1, .55, .08), emit=1.5))
def cx(x0, y0, z0, x1, y1, z1, m, bis=0, em=None):
    X = sorted((x0, x1)); Y = sorted((-z0, -z1)); Z = sorted((y0, y1)); v = [(p, q, r) for r in Z for q in Y for p in X]
    me = bpy.data.meshes.new('c'); me.from_pydata(v, [], [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]); me.materials.append(M[m]); o = bpy.data.objects.new('c', me); sc.collection.objects.link(o)
    if bis:
        d = o.modifiers.new('b', 'BEVEL'); d.width = bis; d.segments = 4; me.use_auto_smooth = True; me.auto_smooth_angle = r_(35)
        for p in me.polygons: p.use_smooth = True
    if em: o.parent = em
    return o
def cil(x, y, z, r, alto, m, eixo='y', em=None, seg=36, r2=None):
    bpy.ops.mesh.primitive_cone_add(vertices=seg, radius1=r, radius2=r if r2 is None else r2, depth=alto, location=(x, -z, y)); o = bpy.context.object; o.data.materials.append(M[m])
    if eixo == 'x': o.rotation_euler = (0, math.pi/2, 0)
    if eixo == 'z': o.rotation_euler = (math.pi/2, 0, 0)
    for p in o.data.polygons: p.use_smooth = len(p.vertices) == 4
    if em: o.parent = em
    return o
def cabo(pts, r, m, em=None):
    c = bpy.data.curves.new('m', 'CURVE'); c.dimensions = '3D'; c.bevel_depth = r; c.bevel_resolution = 3; b = c.splines.new('BEZIER'); b.bezier_points.add(len(pts)-1)
    for q, P in zip(b.bezier_points, pts): q.co = (P[0], -P[2], P[1]); q.handle_left_type = q.handle_right_type = 'AUTO'
    c.materials.append(M[m]); o = bpy.data.objects.new('m', c); sc.collection.objects.link(o); o.parent = em; return o
def grupo(x, z, gira):
    e = bpy.data.objects.new('g', None); sc.collection.objects.link(e); e.location = (x, -z, 0); e.rotation_euler = (0, 0, r_(gira)); return e
def letras(t, x, y, z, tam, m, em=None, ali='CENTER', fundo=.012):
    c = bpy.data.curves.new('t', 'FONT'); c.body = t; c.size = tam; c.align_x = ali; c.extrude = fundo; o = bpy.data.objects.new('t', c); sc.collection.objects.link(o); o.location = (x, -z, y); o.rotation_euler = (math.pi/2, 0, math.pi); c.materials.append(M[m]); o.parent = em; return o

# --- the pumps under their roof (looking out, +x is to the left)
CX, ML, CZ, TETO = K['teto']; LUZES = []
if K['chao']:
    cx(-48, -.3, HZ-3, 48, 0, 31, 'asfalto'); cx(-48, -.3, 31, 48, .13, 31.35, 'cimento', .03); cx(CX-ML-1, -.2, CZ-6.5, CX+ML+1, .012, CZ+6.5, 'cimento')
    for k in range(-7, 8): cx(k*3.1-.06, -.1, HZ+.6, k*3.1+.06, .006, HZ+5.2, 'tinta')
    cx(-46, -.1, 30.4, 46, .006, 30.55, 'tinta')
cx(CX-ML, TETO, CZ-5, CX+ML, TETO+.9, CZ+5, 'marca', .05); cx(CX-ML+.2, TETO-.02, CZ-4.8, CX+ML-.2, TETO, CZ+4.8, 'teto')
for s in (-1, 1): cx(CX-ML-.03, TETO+.10, CZ+s*5.02, CX+ML+.03, TETO+.20, CZ+s*4.9, 'branco')
cx(CX-ML-.02, TETO+.02, CZ-5.03, CX+ML+.02, TETO+.06, CZ+5.03, 'lampada')
letras(K['nome'], CX+ML*.2, TETO+.34, CZ-5.02, .52, 'letra'); letras('24 HORAS', CX-ML*.72, TETO+.38, CZ-5.02, .38, 'letra')
for k in range(-int(ML/.88), int(ML/.88)+1): cx(CX+k*.88-.006, TETO-.026, CZ-4.8, CX+k*.88+.006, TETO-.019, CZ+4.8, 'cinza')
for x in [ML*(k-2)*.375 for k in range(5)]:
    for z in (-3.1, 0, 3.1): cx(CX+x-.34, TETO-.07, CZ+z-.34, CX+x+.34, TETO-.02, CZ+z+.34, 'aco', .01); cx(CX+x-.29, TETO-.075, CZ+z-.29, CX+x+.29, TETO-.07, CZ+z+.29, 'lampada'); LUZES.append((CX+x, TETO-.12, CZ+z))
def bomba(x, z):
    e = grupo(x, z, rnd.uniform(-1, 1)); cx(-.42, .15, -.27, .42, .24, .27, 'preto', .01, e); cx(-.41, .24, -.25, .41, 1.72, .25, 'branco', .035, e); cx(-.43, 1.70, -.27, .43, 2.06, .27, 'marca', .045, e); letras('DIESEL', 0, 1.82, -.275, .13, 'letra', e, fundo=.003)
    for s in (-1, 1):
        cx(-.31, 1.22, s*.252, .31, 1.62, s*.262, 'preto', .008, e); cx(-.25, 1.43, s*.263, .25, 1.57, s*.266, 'tela', 0, e); cx(-.25, 1.27, s*.263, .02, 1.38, s*.266, 'tela', 0, e); cx(.08, 1.26, s*.263, .26, 1.39, s*.268, 'aco', .003, e)
        cx(-.34, .32, s*.251, .34, 1.12, s*.257, 'cinza', .006, e); cx(-.30, .92, s*.257, .30, 1.06, s*.26, 'amarelo', 0, e)
        for q, c in ((-.18, 'preto'), (.18, 'verde')):   # the nozzles in their rests, at both ends
            cx(s*.41, .95, q-.09, s*.47, 1.42, q+.09, 'preto', .012, e); cx(s*.46, 1.12, q-.03, s*.56, 1.30, q+.03, c, .02, e); cil(s*.52, 1.08, q, .013, .22, 'aco', em=e, seg=12); cabo([(s*.53, 1.28, q), (s*.66, .95, q+.02), (s*.62, .42, q+.05), (s*.48, .62, q+.09), (s*.43, 1.64, q+.03)], .017, 'borracha', e)
for x in K['ilhas']:
    X = CX+x; cx(X-.75, -.02, CZ-3.0, X+.75, .15, CZ+3.0, 'cimento', .05)
    for z in (-3.0, 3.0): cil(X, .15, CZ+z, .75, .34, 'cimento'); cabo([(X-.5, .12, CZ+z*1.12), (X-.5, .8, CZ+z*1.12), (X, .92, CZ+z*1.12), (X+.5, .8, CZ+z*1.12), (X+.5, .12, CZ+z*1.12)], .045, 'amarelo')
    for z in (-2.25, 2.25):
        cx(X-.16, .1, CZ+z-.16, X+.16, TETO, CZ+z+.16, 'branco', .02); cx(X-.165, .15, CZ+z-.165, X+.165, 1.15, CZ+z+.165, 'marca', .02); cx(X-.24, .14, CZ+z-.24, X+.24, .19, CZ+z+.24, 'aco', .01)
        cx(X-.12, 1.35, CZ+z-.20, X+.12, 1.72, CZ+z-.165, 'amarelo', .005); cil(X+.27, .52, CZ+z, .075, .46, 'marca', seg=20)
    bomba(X, CZ-1.05); bomba(X, CZ+1.05); cil(X, .42, CZ, .2, .55, 'verde', seg=24); cil(X, .72, CZ, .215, .06, 'preto', seg=24)
# --- a lorry at the far lane, seen along its side: a curtain trailer, its cab ahead
exec(open(os.path.dirname(os.path.abspath(__file__))+'/cavalo.py', encoding='utf-8').read())
def carreta(x, z, gira, lona='lona', cab='azul'):
    e = grupo(x, z, gira); W = 1.27
    cx(-W, 1.22, 0, W, 3.98, 13.6, lona, .02, e); cx(-W-.01, 1.02, 0, W+.01, 1.24, 13.6, 'aco', .01, e); cx(-W-.01, 3.86, 0, W+.01, 4.0, 13.6, 'aco', .02, e)
    for k in range(24):   # the curtain's straps and its folds
        q = .3+k*.565
        for s in (-1, 1): cx(s*(W+.004), 1.14, q-.02, s*(W+.012), 3.88, q+.02, 'cinza', 0, e); cx(s*W, 1.10, q-.03, s*(W+.03), 1.2, q+.03, 'aco', .004, e); cil(s*(W-.012), 2.55, q+.28, .022, 2.6, lona, em=e, seg=12)
    for s in (-1, 1):
        for a, b in ((0, .1), (13.5, 13.6)): cx(s*(W-.03), 1.2, a, s*(W+.02), 3.95, b, 'aco', .01, e)
        cx(s*(W-.03), .42, 4.4, s*W, .98, 8.6, 'branco', .01, e)
        for q in (4.6, 6.5, 8.4): cx(s*(W-.12), .4, q-.03, s*(W-.04), 1.05, q+.03, 'cinza', 0, e)
        cx(s*.3, 1.22, 13.6, s*.33, 3.9, 13.64, 'aco', 0, e); cx(s*.75, .72, 13.58, s*1.2, .86, 13.66, 'lanterna', .02, e)
    for q in (9.6, 10.9, 12.2): roda(e, W-.03, q, funda=True)
    cx(-.5, .85, .4, .5, 1.05, 13.4, 'cinza', 0, e); cx(-1.1, .5, 13.4, 1.1, .64, 13.52, 'cinza', .02, e); cx(-.55, .75, 2.3, .55, 1.0, -4.4, 'cinza', 0, e)
    cavalo(e, cab)
    return e
for c_ in K['carretas']: carreta(*c_)
# --- a car under its cover by the shop's side, bollards, a price sign, an air machine
def traz(nome, x, z, gira, esc=1):
    with bpy.data.libraries.load(PH+'/'+nome+'/'+nome+'.blend', link=False) as (a, b): b.objects = list(a.objects)
    e = grupo(x, z, gira); e.scale = (esc,)*3
    for o in b.objects:
        if o: sc.collection.objects.link(o)
    for o in b.objects:
        if o and o.parent is None: o.parent = e
if K['carro']: traz('covered_car', *K['carro'])
for x in (-6.4, -4.8, -3.2, 3.2, 4.8, 6.4):   # (only their shadows: so near, a picture of them slides as one moves; they stand there themselves, `interior_assa.py`'s `patio`)
    for o in (cil(x, .45, HZ+1.3, .055, .9, 'amarelo'), cil(x, .78, HZ+1.3, .057, .1, 'preto')): o.visible_camera = False
PX = K['placa']
cx(PX+18.60, 0, 23.9, PX+18.85, 5.6, 24.2, 'aco', .02); cx(PX+21.40, 0, 23.9, PX+21.65, 5.6, 24.2, 'aco', .02); cx(PX+18.30, 2.3, 23.8, PX+21.95, 7.0, 24.3, 'branco', .06); cx(PX+18.35, 5.9, 23.76, PX+21.90, 6.95, 23.8, 'marca', .02); letras(K['curto'], PX+20.12, 6.2, 23.75, min(.6, 4.4/len(K['curto'])), 'letra')
for k, (a, b) in enumerate((('DIESEL S10', '6,09'), ('GASOLINA', '6,24'), ('ETANOL', '4,19'))): cx(PX+18.50, 4.95-k*1.02, 23.76, PX+21.75, 5.72-k*1.02, 23.8, 'preto', .02); letras(a, PX+21.6, 5.2-k*1.02, 23.75, .27, 'letra', ali='LEFT'); letras(b, PX+18.65, 5.12-k*1.02, 23.75, .5, 'numero', ali='RIGHT')
# --- the ground they stand on: by day it only takes their shadows, by night it's the photo's own, under the lamps
me = bpy.data.meshes.new('chao'); me.from_pydata([(x, y, -.04 if K['chao'] else 0) for x, y in ((-220, 220), (220, 220), (220, -220), (-220, -220))], [], [(3, 2, 1, 0)]); chao = bpy.data.objects.new('chao', me); sc.collection.objects.link(chao)
sc.view_settings.exposure = 0
GIRO = (.75-OLHA)*2*math.pi
def ambiente(nt, arq, vetor):
    t = nt.nodes.new('ShaderNodeTexEnvironment'); t.image = imagem(arq); mp = nt.nodes.new('ShaderNodeMapping'); mp.inputs['Rotation'].default_value = (0, 0, GIRO); nt.links.new(vetor, mp.inputs[0]); nt.links.new(mp.outputs[0], t.inputs[0]); return t
mc = bpy.data.materials.new('chao'); mc.use_nodes = True; me.materials.append(mc); n, l = mc.node_tree.nodes, mc.node_tree.links; g = n.new('ShaderNodeNewGeometry'); v = n.new('ShaderNodeVectorMath'); v.operation = 'SUBTRACT'; v.inputs[1].default_value = (CENTRO[0], -CENTRO[2], CENTRO[1]); l.new(g.outputs['Position'], v.inputs[0]); t = ambiente(mc.node_tree, FOTO+'.jpg', v.outputs[0]); l.new(t.outputs[0], n['Principled BSDF'].inputs['Base Color']); n['Principled BSDF'].inputs['Roughness'].default_value = .62; n['Principled BSDF'].inputs['Specular'].default_value = .35
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; nt = w.node_tree; bg = nt.nodes['Background']; tc = nt.nodes.new('ShaderNodeTexCoord'); hdr = ambiente(nt, FOTO+'_2k.hdr', tc.outputs['Generated']); nt.links.new(hdr.outputs[0], bg.inputs[0])
if os.environ.get('VE'):   # only a look at the first lorry, from near
    e_ = next(o for o in sc.objects if o.name.startswith('casco')).parent; cam = bpy.data.cameras.new('v'); cam.lens = 32; co = bpy.data.objects.new('v', cam); sc.collection.objects.link(co); sc.camera = co; sc.render.resolution_x, sc.render.resolution_y = 1100, 620; sc.cycles.samples = 40; sc.cycles.use_denoising = True; sc.view_settings.view_transform = 'Filmic'; sc.view_settings.look = 'Medium High Contrast'; sc.render.image_settings.file_format = 'JPEG'; bpy.context.view_layer.update()
    for k_, (x_, z_, y_) in enumerate(((5.2, -10.5, 1.8), (-7.5, -5.5, 1.7))):
        co.location = e_.matrix_world@Vector((x_, -z_, y_)); alvo_ = e_.matrix_world@Vector((0, 3.9, 1.75)); co.rotation_euler = (alvo_-co.location).to_track_quat('-Z', 'Y').to_euler(); sc.render.filepath = os.environ['VE']+'/cavalo%d.jpg' % k_; bpy.ops.render.render(write_still=True)
    sys.exit()
# --- seen all round
cam = bpy.data.cameras.new('c'); cam.type = 'PANO'; cam.cycles.panorama_type = 'EQUIRECTANGULAR'
cam.cycles.latitude_min, cam.cycles.latitude_max, cam.cycles.longitude_min, cam.cycles.longitude_max = r_(-42), r_(43), r_(-85), r_(85); cam.clip_end = 2000
co = bpy.data.objects.new('c', cam); sc.collection.objects.link(co); co.location = (CENTRO[0], -CENTRO[2], CENTRO[1]); co.rotation_euler = (math.pi/2, 0, math.pi); sc.camera = co
sc.render.resolution_x = LARG; sc.render.resolution_y = ALT = LARG//2; sc.render.resolution_percentage = 100; sc.cycles.use_denoising = True; sc.view_settings.view_transform = 'Filmic'; sc.view_settings.look = 'Medium High Contrast'; sc.render.film_transparent = True; sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
def pixels(f): i = bpy.data.images.load(f, check_existing=False); i.colorspace_settings.name = 'Non-Color'; W, H = i.size; q = np.empty(W*H*4, np.float32); i.pixels.foreach_get(q); bpy.data.images.remove(i); return q.reshape(H, W, 4)[::-1]
# the photo as the camera sees it
f = pixels(FOTO+'.jpg')[:, :, :3]; H, W = f.shape[:2]; U = ((OLHA+np.linspace(-85, 85, LARG)/360) % 1)*W-.5; V = (.5-np.linspace(43, -42, ALT)/180)*H-.5; u0 = np.floor(U).astype(int); v0 = np.floor(V).astype(int); fu = (U-u0)[None, :, None]; fv = (V-v0)[:, None, None]
def pega(a, b): return f[np.clip(v0+a, 0, H-1)][:, (u0+b) % W]
fundo = (pega(0, 0)*(1-fu)+pega(0, 1)*fu)*(1-fv)+(pega(1, 0)*(1-fu)+pega(1, 1)*fu)*fv; EL = np.linspace(43, -42, ALT)[:, None]; AZ = np.linspace(-85, 85, LARG)[None]
def grava(px, nome):
    i = bpy.data.images.new(nome, LARG, ALT); i.pixels.foreach_set(np.concatenate([np.clip(px, 0, 1)[::-1], np.ones((ALT, LARG, 1))], 2).astype(np.float32).ravel()); i.filepath_raw = SAI+'/fora_%s.png' % nome; i.file_format = 'PNG'; i.save(); print('Q visto', nome)
for nome in QUAIS:
    noite = nome == 'noite'; chao.is_shadow_catcher = not noite; bg.inputs[1].default_value = 0 if noite else 1.0; sc.view_settings.exposure = .25 if noite else K['luz']
    if noite:
        for k in list(bg.inputs[0].links): nt.links.remove(k)
        bg.inputs[0].default_value = (.012, .02, .045, 1); bg.inputs[1].default_value = .6
        for k, q in (('lampada', 16), ('letra', 2.6), ('tela', 1.6), ('numero', 5)): M[k].node_tree.nodes['Principled BSDF'].inputs['Emission Strength'].default_value = q
        b = M['marca'].node_tree.nodes['Principled BSDF'].inputs; b['Emission'].default_value = (*K['cor'], 1); b['Emission Strength'].default_value = .22
        for x, y, z in LUZES:
            d = bpy.data.lights.new('l', 'AREA'); d.size = .5; d.energy = 95; d.color = (1, .95, .87); o = bpy.data.objects.new('l', d); o.location = (x, -z, y); sc.collection.objects.link(o)
        for x, z in ((-16, 30), (19, 34), (-34, 26), (36, 22)): d = bpy.data.lights.new('l', 'SPOT'); d.energy = 2600; d.color = (1, .74, .44); d.spot_size = 2.4; d.spot_blend = 1; d.shadow_soft_size = .3; o = bpy.data.objects.new('l', d); o.location = (x, -z, 9); sc.collection.objects.link(o)
        d = bpy.data.lights.new('l', 'AREA'); d.shape = 'RECTANGLE'; d.size = 11; d.size_y = 2; d.energy = 150; d.color = (1, .9, .76); o = bpy.data.objects.new('l', d); o.location = (0, -HZ-.05, 1.7); o.rotation_euler = (math.pi/2, 0, math.pi); sc.collection.objects.link(o)   # (the shop's own, through its panes)
    nome = '%d_%s' % (QUAL, nome); sc.render.filepath = SAI+'/feito_%s.png' % nome; bpy.ops.render.render(write_still=True); q = pixels(sc.render.filepath); a = q[:, :, 3:]
    if noite:
        # its sky made night: what's blue or bright over the trees; the trees and what's far, dark
        lum = fundo.mean(2, keepdims=True); azul = np.clip((fundo[:, :, 2:]-fundo[:, :, 1:2]+.02)*14, 0, 1)*np.clip((lum-.30)*8, 0, 1); ceu = np.clip(np.maximum(azul, np.clip((lum-.62)*8, 0, 1)), 0, 1)*(EL[:, :, None] > (.4 if K['foto'][0] == 'm' else 1.2)); ceu = np.maximum(ceu, np.clip((EL[:, :, None]-(9 if K['foto'][0] == 'm' else 2.5))/2, 0, 1)); alto = np.clip(EL/43, 0, 1)[:, :, None]
        tom = np.array([.115, .125, .19])*(1-alto)**1.6+np.array([.022, .032, .072])*(1-(1-alto)**1.6)+np.array([.16, .10, .05])*np.exp(-np.clip(EL, 0, 90)/3.2)[:, :, None]*.7
        est = np.zeros((ALT, LARG)); r = np.random.default_rng(3); ys = (r.random(420)*ALT*.42).astype(int); est[ys, (r.random(420)*LARG).astype(int)] = r.random(420)**3*.75; base = fundo**1.35*np.array([.13, .14, .17])*(1-ceu)+(tom+est[:, :, None])*ceu
        for az, el in ((-63.5, 6), (-18.9, 7), (20, 7), (-38, 3)): base += np.array([1, .72, .42])*(np.exp(-((AZ-az)**2+(EL-el)**2)/.05)*1.1+np.exp(-((AZ-az)**2+(EL-el)**2)/4)*.16)[:, :, None]
    else: base = fundo
    # (what's rendered is kept unmultiplied in the file)
    grava(q[:, :, :3]*a+base*(1-a), nome)
