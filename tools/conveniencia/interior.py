# The convenience store from inside (owner 2026-12-29: bigger, real, things taken from the shelves and the fridge), in
# Blender 3.6: modelled, lit and baked, written as the game's mod keeps it (`crates/setup/src/room.rs`).
# Owner 2026-12-30: "far more detailed, like a GTA 6 little shop": real floor, wood and carpet (Poly Haven, CC0), the plants, stools,
# boxes and fruit of theirs, and shelves of the house's own goods (`rotulos_loja.html`).
#   blender -t 3 -b --python interior.py -- <itens.bin> <out dir> <picture dir> <samples> <Poly Haven's dir> [so-foto]
# (`fora.py` first, its pictures in <out dir>.)
# The room's space is the game's: x right, y up, z toward the door; here X = x, Y = -z, Z = y. Sizes: `shared/shop_room.rs`.
import functools; print = functools.partial(print, flush=True)
import bpy, sys, os, math, struct, random, numpy as np
from mathutils import Matrix, Vector
ITENS, SAI, FOTOS, AM, PH = sys.argv[sys.argv.index('--')+1:][:5]; SO = 'so-foto' in sys.argv; AM = int(AM); os.makedirs(SAI, exist_ok=True); os.makedirs(FOTOS, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; rnd = random.Random(11)
HX, HZ, HY = 6.0, 4.5, 3.0
sc.render.engine = 'CYCLES'; sc.cycles.samples = AM; sc.cycles.max_bounces = 6
try:
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    if any(d.use for d in p.devices): sc.cycles.device = 'GPU'
except Exception as e: print('Q sem placa', e)

def mat(name, color, rough=.5, metal=0, emit=0, wood=None, noise=None, image=None, tex=None):
    m = bpy.data.materials.new(name); m.use_nodes = True; n, l = m.node_tree.nodes, m.node_tree.links; b = n['Principled BSDF'].inputs
    b['Base Color'].default_value = (*color, 1); b['Roughness'].default_value = rough; b['Metallic'].default_value = metal
    if emit: b['Emission'].default_value = (*color, 1); b['Emission Strength'].default_value = emit
    if wood:   # boards: (along which axis, width, length)
        ax, wide, long = wood; c = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); br = n.new('ShaderNodeTexBrick'); no = n.new('ShaderNodeTexNoise'); mx = n.new('ShaderNodeMixRGB'); st = n.new('ShaderNodeMapping')
        mp.inputs['Rotation'].default_value = dict(x=(0, 0, 0), y=(0, 0, math.pi/2), z=(0, math.pi/2, 0), v=(math.pi/2, 0, 0))[ax]
        br.inputs['Scale'].default_value = 1; br.inputs['Brick Width'].default_value = long; br.inputs['Row Height'].default_value = wide; br.inputs['Mortar Size'].default_value = .0025
        d = lambda k: (*(v*k for v in color), 1)
        br.inputs['Color1'].default_value = d(1.12); br.inputs['Color2'].default_value = d(.82); br.inputs['Mortar'].default_value = d(.35)
        st.inputs['Scale'].default_value = (1.2, 22, 22); no.inputs['Scale'].default_value = 3; no.inputs['Detail'].default_value = 8; mx.blend_type = 'MULTIPLY'; mx.inputs[0].default_value = .55
        l.new(c.outputs['Object'], mp.inputs[0]); l.new(mp.outputs[0], br.inputs['Vector']); l.new(mp.outputs[0], st.inputs[0]); l.new(st.outputs[0], no.inputs['Vector']); l.new(br.outputs['Color'], mx.inputs[1])
        r = n.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position = .3; r.color_ramp.elements[0].color = (.45, .42, .4, 1); r.color_ramp.elements[1].position = .7
        l.new(no.outputs['Fac'], r.inputs[0]); l.new(r.outputs[0], mx.inputs[2]); l.new(mx.outputs[0], b['Base Color'])
    if tex:   # (Poly Haven's texture, metres a repeat), under its colour
        t = n.new('ShaderNodeTexImage'); t.image = bpy.data.images.load(PH+'/'+tex[0]+'/textures/'+tex[0]+'_diff_1k.jpg', check_existing=True); t.projection = 'BOX'; t.projection_blend = .1; c = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (1/tex[1],)*3; mx = n.new('ShaderNodeMixRGB'); mx.blend_type = 'MULTIPLY'; mx.inputs[0].default_value = 1; mx.inputs[2].default_value = (*color, 1)
        if len(tex) > 2: mp.inputs['Rotation'].default_value = tex[2]
        l.new(c.outputs['Object'], mp.inputs[0]); l.new(mp.outputs[0], t.inputs[0]); l.new(t.outputs[0], mx.inputs[1]); l.new(mx.outputs[0], b['Base Color'])
        if len(tex) > 3: fl = n.new('ShaderNodeMixRGB'); fl.inputs[0].default_value = tex[3]; fl.inputs[2].default_value = (*tex[4], 1); l.new(mx.outputs[0], fl.inputs[1]); l.new(fl.outputs[0], b['Base Color'])   # (a flat paint over it, by so much)
    if image: t = n.new('ShaderNodeTexImage'); t.image = image; l.new(t.outputs[0], b['Base Color'])
    return m
M = dict(piso=mat('piso', (1.75, 1.68, 1.56), .38, tex=('large_floor_tiles_02', 2.4)), teto=mat('teto', (.055, .058, .064), .8), parede=mat('parede', (2.6, 2.5, 2.35), .8, tex=('grey_plaster', 1.6, (0, 0, 0), .72, (.70, .665, .60))), painel=mat('painel', (.055, .058, .064), .55),
         madeira=mat('madeira', (1.25, 1.12, .98), .5, tex=('oak_veneer_01', 1.3)), escura=mat('escura', (1.5, 1.4, 1.3), .5, tex=('black_walnut_veneer_01', .9)), tampo=mat('tampo', (.10, .10, .11), .25), aco=mat('aco', (.50, .51, .53), .3), cromo=mat('cromo', (.66, .67, .69), .3), preto=mat('preto', (.022, .022, .025), .4),
         branco=mat('branco', (.82, .84, .86), .4), prat=mat('prat', (.30, .31, .33), .45), trilho=mat('trilho', (.86, .86, .84), .4), vermelho=mat('vermelho', (.55, .015, .02), .4), luz=mat('luz', (1, .95, .87), emit=34), led=mat('led', (.86, .94, 1), emit=9),
         ledq=mat('ledq', (1, .74, .45), emit=9), vidro=mat('vidro', (.20, .27, .31), .08), noite=mat('noite', (.62, .72, .80), emit=.9), borracha=mat('borracha', (.35, .35, .36), .95, tex=('rubber_tiles', .8)), tapete=mat('tapete', (2.3, .34, .24), .95, tex=('dirty_carpet', .55)), barra=mat('barra', (3.6, 2.7, 1.6), .95, tex=('dirty_carpet', .55)), tela=mat('tela', (.10, .35, .55), emit=1.2), laser=mat('laser', (1, .05, .03), emit=5), verde=mat('verde', (.02, .30, .10), emit=1.2), azulejo=mat('azulejo', (.80, .79, .75), .3), junta=mat('junta', (.42, .41, .39), .8), tijolo=mat('tijolo', (.40, .17, .11), .85), papelao=mat('papelao', (.42, .28, .16), .9), folha=mat('folha', (.05, .18, .05), .6))
partes = dict(piso0=[], piso1=[], casca=[], moveis=[], frio=[], vidros=[], coisas=[])
def add(o, onde):
    sc.collection.objects.link(o); partes[onde].append(o); return o
def cx(onde, x0, y0, z0, x1, y1, z1, m, menos='', bis=0):
    """A box from one corner to the other, in the room's own space (y up); `menos`: faces left out (of WEBTNS: -x +x down up, to the door, away)."""
    X = (min(x0, x1), max(x0, x1)); Y = (-max(z0, z1), -min(z0, z1)); Z = (min(y0, y1), max(y0, y1))
    v = [(p, q, r) for r in Z for q in Y for p in X]; f = dict(B=(0, 2, 3, 1), T=(4, 5, 7, 6), S=(0, 1, 5, 4), N=(2, 6, 7, 3), W=(0, 4, 6, 2), E=(1, 3, 7, 5))
    me = bpy.data.meshes.new('c'); me.from_pydata(v, [], [q for k, q in f.items() if k not in menos]); me.materials.append(M[m]); o = bpy.data.objects.new('c', me); add(o, onde)
    if bis: d = o.modifiers.new('b', 'BEVEL'); d.width = bis; d.segments = 2
    return o
def cil(onde, x, y0, z, y1, r, m, r2=None, seg=20):
    bpy.ops.mesh.primitive_cone_add(vertices=seg, radius1=r, radius2=r if r2 is None else r2, depth=y1-y0, location=(x, -z, (y0+y1)/2)); o = bpy.context.object; o.data.materials.append(M[m])
    sc.collection.objects.unlink(o) if o.name in sc.collection.objects else None
    for p in o.data.polygons: p.use_smooth = len(p.vertices) == 4
    return add(o, onde)
def letras(onde, txt, x, y, z, tam, gira, m):
    c = bpy.data.curves.new('t', 'FONT'); c.body = txt; c.size = tam; c.align_x = 'CENTER'; c.extrude = .004; c.resolution_u = 3; o = bpy.data.objects.new('t', c); sc.collection.objects.link(o); o.rotation_euler = (math.pi/2, 0, math.radians(gira)); o.location = (x, -z, y)
    bpy.context.view_layer.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); q = bpy.data.objects.new('t', me); q.matrix_world = o.matrix_world.copy(); bpy.data.objects.remove(o); me.materials.clear(); me.materials.append(M[m]); return add(q, onde)

# --- the products, from the hand's own (`itens.bin`): lighter, all in one picture
PROD = ['cafe', 'agua', 'refrigerante', 'suco', 'energetico', 'coxinha', 'paoDeQueijo', 'sanduiche', 'batata', 'chocolate', 'cigarro', 'cervejaLata', 'cervejaGarrafa']; LADO = 4
def un565(v): return np.stack([(v >> 11)*255/31, ((v >> 5) & 63)*255/63, (v & 31)*255/31], -1)
def abre(b, n):
    q = np.frombuffer(b[:n*n//2], dtype=[('a', '<u2'), ('b', '<u2'), ('i', '<u4')]); A, B = un565(q['a'].astype(int)), un565(q['b'].astype(int)); pal = np.stack([A, B, (2*A+B)/3, (A+2*B)/3], 1)
    k = (q['i'][:, None] >> (2*np.arange(16, dtype=np.uint32))) & 3; px = pal[np.arange(len(q))[:, None], k]; w = n//4; return px.reshape(w, w, 4, 4, 3).transpose(0, 2, 1, 3, 4).reshape(n, n, 3)
TRI = dict(cafe=230, agua=260, refrigerante=200, suco=260, energetico=200, coxinha=170, paoDeQueijo=120, sanduiche=220, batata=170, chocolate=70, cervejaLata=200, cervejaGarrafa=260)
atlas = np.zeros((2048, 2048, 3)); PM = {}; ALT = {}; LARG = {}
dado = open(ITENS, 'rb').read(); at = 8
for _ in range(struct.unpack('<I', dado[4:8])[0]):
    nome, mov, br, lo, hi = struct.unpack('<16sIfff', dado[at:at+32]); at += 48; nv, ni, nt = struct.unpack('<III', dado[at:at+12]); at += 12; nome = nome.rstrip(b'\0').decode()
    V_ = np.frombuffer(dado[at:at+24*nv], dtype=[('p', '<f4', 3), ('n', 'i1', 4), ('u', '<f4', 2)]); at += 24*nv; I_ = np.frombuffer(dado[at:at+2*ni], '<u2').astype(int); at += 2*(ni+ni % 2); T_ = dado[at:at+nt]; at += nt
    if nome not in TRI: continue
    k = PROD.index(nome); u0, v0 = k % LADO, k//LADO; atlas[v0*512:v0*512+512, u0*512:u0*512+512] = abre(T_, 512)
    # its own upright place: middle at 0, its foot at 0 (the hand's `itens.py` turned it)
    P = V_['p'].astype(float).copy(); g = math.radians(-(163.7 if nome in ('cafe', 'agua', 'refrigerante', 'suco', 'energetico', 'cervejaLata', 'cervejaGarrafa') else 129.7 if nome in ('batata', 'chocolate', 'sanduiche') else 0)); c_, s_ = math.cos(g), math.sin(g); P[:, :2] = P[:, :2]@np.array([[c_, s_], [-s_, c_]])
    if nome == 'batata': P /= .72
    P -= [(P[:, 0].min()+P[:, 0].max())/2, (P[:, 1].min()+P[:, 1].max())/2, P[:, 2].min()]
    # square to its own front (the hand holds some aslant)
    def gira_(g): c, s = math.cos(math.radians(g)), math.sin(math.radians(g)); return P[:, :2]@np.array([[c, s], [-s, c]])
    if nome in ('batata', 'chocolate', 'sanduiche'): P[:, :2] = gira_(min(range(-45, 46), key=lambda g: np.prod(np.ptp(gira_(g), axis=0))))
    P -= [(P[:, 0].min()+P[:, 0].max())/2, (P[:, 1].min()+P[:, 1].max())/2, P[:, 2].min()]
    # vertices apart only by the picture's seams are one again, for the lighter shape
    chave = {}; de = [chave.setdefault(tuple(np.round(p, 5)), len(chave)) for p in P]; pts = np.zeros((len(chave), 3)); pts[de] = P
    me = bpy.data.meshes.new(nome); F = [t for t in I_.reshape(-1, 3)]; F = [t for t in F if len({de[i] for i in t}) == 3]; me.from_pydata(pts.tolist(), [], [[de[i] for i in t] for t in F]); lay = me.uv_layers.new(name='u')
    for p, t in zip(me.polygons, F):
        for li, i in zip(p.loop_indices, t): lay.data[li].uv = V_['u'][i]
    o = bpy.data.objects.new(nome, me); sc.collection.objects.link(o); bpy.context.view_layer.objects.active = o
    if nome in ('batata', 'chocolate', 'sanduiche'):   # (their folds: joined, or it stops at each one's edge)
        bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=.0035); bpy.ops.object.mode_set(mode='OBJECT')
    def leve(quer):
        for _ in range(6):
            if len(me.polygons) <= quer*1.1: break
            d = o.modifiers.new('d', 'DECIMATE'); d.ratio = quer/len(me.polygons); d.use_collapse_triangulate = True; bpy.ops.object.modifier_apply(modifier='d')
    leve(TRI[nome])
    for p in me.polygons: p.use_smooth = nome not in ('sanduiche',)
    # facing the one who looks: its front to -Y here
    me.calc_loop_triangles(); co = np.array([v.co[:] for v in me.vertices]); ALT[nome] = co[:, 2].max(); LARG[nome] = np.ptp(co[:, :2], axis=0)
    PM[nome] = me.copy(); leve(TRI[nome]*.45)   # and one for the rows behind
    for p in me.polygons: p.use_smooth = nome not in ('sanduiche',)
    PM[nome+'_'] = me; bpy.data.objects.remove(o); print('Q produto', nome, len(PM[nome].polygons), len(me.polygons), 'alto', round(ALT[nome], 3), 'larg', LARG[nome].round(3))
# the cigarettes' pack: a box with its own label
from bpy import data as D_
im = D_.images.load(os.path.dirname(os.path.abspath(__file__))+'/rotulos/cigarro.png'); w_, h_ = im.size; px = (np.array(im.pixels[:]).reshape(h_, w_, 4)[::-1, :, :3]*255); k = PROD.index('cigarro'); yy = (np.arange(512)*h_/512).astype(int); xx = (np.arange(512)*w_/512).astype(int); atlas[(k//LADO)*512:(k//LADO)*512+512, (k % LADO)*512:(k % LADO)*512+512] = px[yy][:, xx]; print('Q rotulo do cigarro', w_, h_)
def maco():
    a, b, c = .0275, .011, .088; me = bpy.data.meshes.new('cigarro'); me.from_pydata([(p, q, r) for r in (0, c) for q in (-b, b) for p in (-a, a)], [], [(0, 1, 5, 4), (4, 5, 7, 6), (0, 4, 6, 2), (1, 3, 7, 5)]); l = me.uv_layers.new(name='u')
    fr = [(0.02, .98), (.98, .98), (.98, .02), (.02, .02)]
    for p in me.polygons:
        for j, li in enumerate(p.loop_indices): l.data[li].uv = fr[j] if p.index == 0 else (.03+.02*(j in (1, 2)), .5)
    return me
PM['cigarro'] = PM['cigarro_'] = maco(); ALT['cigarro'] = .088; LARG['cigarro'] = np.array([.055, .022])
def carrega(nome):
    """Poly Haven's model, all its objects, in the scene."""
    with bpy.data.libraries.load(PH+'/'+nome+'/'+nome+'.blend', link=False) as (a, b): b.objects = list(a.objects)
    for o in b.objects:
        if o: sc.collection.objects.link(o)
    bpy.context.view_layer.update(); return [o for o in b.objects if o and o.type == 'MESH']
def afina(o, quer):
    """Its modifiers applied, and lighter."""
    bpy.ops.object.select_all(action='DESELECT'); o.hide_set(False); o.select_set(True); bpy.context.view_layer.objects.active = o
    for m in [m for m in o.modifiers if m.type in ('SUBSURF', 'WEIGHTED_NORMAL', 'DATA_TRANSFER', 'MIRROR', 'NODES')]: o.modifiers.remove(m)
    bpy.ops.object.convert(target='MESH'); o.data.has_custom_normals and bpy.ops.mesh.customdata_custom_splitnormals_clear()
    for _ in range(5):
        k = len(o.data.polygons)
        if k <= quer*1.1: break
        d = o.modifiers.new('d', 'DECIMATE'); d.ratio = quer/k; bpy.ops.object.modifier_apply(modifier='d')
EXTRA = ['maca', 'kiwi', 'croissant', 'bolo']
def cela(n_):   # where its picture is in the atlas and how wide (the two fruits share one of the 16)
    k = {'maca': 13, 'kiwi': 13, 'croissant': 14, 'bolo': 15}.get(n_, PROD.index(n_) if n_ in PROD else 0); return (k % LADO)*512+(256 if n_ == 'kiwi' else 0), (k//LADO)*512, 256 if n_ in ('maca', 'kiwi') else 512
def enche(q):
    """What's black between a picture's pieces, filled from their edges: a thinned mesh reads over them."""
    q = q.copy(); tem = q.sum(2) > 110; tem = sum(np.roll(tem, d, e) for e, d in ((0, 2), (0, -2), (1, 2), (1, -2), (0, 0))) == 5; q[~tem] = 0   # (its soft dark edge too)
    for _ in range(90):
        s = np.zeros_like(q); c = np.zeros(tem.shape)
        for e, d in ((0, 1), (0, -1), (1, 1), (1, -1)): s += np.roll(q*tem[..., None], d, e); c += np.roll(tem, d, e)
        novo = ~tem & (c > 0); q[novo] = s[novo]/c[novo][:, None]; tem |= novo
    q[~tem] = q[tem].mean(0) if tem.any() else 0; return q
for n_, nome, quer in zip(EXTRA, ('food_apple_01', 'food_kiwi_01', 'croissant', 'carrot_cake'), (130, 90, 190, 420)):
    o = carrega(nome)[0]; tx = next(q.image for q in o.data.materials[0].node_tree.nodes if q.type == 'TEX_IMAGE' and 'diff' in q.image.name.lower()); w_, h_ = tx.size; px = np.array(tx.pixels[:]).reshape(h_, w_, 4)[::-1, :, :3]*255; PROD.append(n_); cx_, cy_, t_ = cela(n_); f_ = w_//t_
    atlas[cy_:cy_+t_, cx_:cx_+t_] = enche(px[:t_*f_, :t_*f_].reshape(t_, f_, t_, f_, 3).mean((1, 3))); afina(o, quer); me = o.data.copy(); co = np.array([v.co[:] for v in me.vertices]); co -= [(co[:, 0].min()+co[:, 0].max())/2, (co[:, 1].min()+co[:, 1].max())/2, co[:, 2].min()]; me.vertices.foreach_set('co', co.ravel()); me.update()
    for p in me.polygons: p.use_smooth = True
    PM[n_] = me; PM[n_+'_'] = me.copy(); ALT[n_] = co[:, 2].max(); LARG[n_] = np.ptp(co[:, :2], axis=0); bpy.data.objects.remove(o); print('Q', n_, len(me.polygons), LARG[n_].round(3))
IMA = bpy.data.images.new('atlas', 2048, 2048); IMA.pixels.foreach_set(np.concatenate([atlas[::-1]/255, np.ones((2048, 2048, 1))], 2).astype(np.float32).ravel()); IMA.update()
MP = mat('produtos', (1, 1, 1), .45, image=IMA)
for n_, me in PM.items():
    if n_ == 'cigarro_': continue   # (the same mesh)
    cx_, cy_, t_ = cela(n_.rstrip('_')); me.materials.clear(); me.materials.append(MP); [me.uv_layers.remove(q) for q in list(me.uv_layers)[:0:-1]]; me.uv_layers[0].name = 'u'   # (joined by name)
    for q in me.uv_layers[0].data: q.uv = ((cx_+t_*min(.997, max(.003, q.uv[0])))/2048, 1-(cy_+t_*min(.997, max(.003, q.uv[1])))/2048)
# the house's other goods, of simple shapes, each with its face of `rotulos/loja.png` (8 a row, 256 pixels each): only what's seen from ahead
IML = D_.images.load(os.path.dirname(os.path.abspath(__file__))+'/rotulos/loja.png'); ML_ = mat('loja', (1, 1, 1), .5, image=IML)
CELAS = 'croc duplo aguasal macio miojo leite acucar sertao motor arrefece limpa freio verao brisa sorriso baba goma pulo hortela amendoim onda cebolao queijao milho forca cha uva tonica estrada receitas pesca pilhas'.split()
def malha(nome, V, F, U, liso=True):
    me = bpy.data.meshes.new(nome); me.from_pydata(V, [], F); l = me.uv_layers.new(name='u'); k = CELAS.index(nome) if nome in CELAS else None
    for p, u in zip(me.polygons, U):
        p.use_smooth = liso
        for li, (a, b) in zip(p.loop_indices, u): l.data[li].uv = ((k % 8+min(.985, max(.015, a)))/8, 1-(k//8+min(.985, max(.015, b)))/8) if k is not None else (a/2048, 1-b/2048)
    me.materials.append(ML_); return me
def f_caixa(nome, w, h, d):
    x, y = w/2, d/2; V = [(-x, -y, 0), (x, -y, 0), (x, -y, h), (-x, -y, h), (-x, y, 0), (x, y, 0), (x, y, h), (-x, y, h)]; s = lambda q: [(q, .95), (q+.03, .95), (q+.03, .3), (q, .3)]
    return malha(nome, V, [(0, 1, 2, 3), (4, 0, 3, 7), (1, 5, 6, 2), (3, 2, 6, 7), (5, 4, 7, 6)], [[(0, 1), (1, 1), (1, 0), (0, 0)], s(.02), s(.95), [(.02, .06), (.98, .06), (.98, .02), (.02, .02)], s(.02)], False)   # (a back too: from behind the rack nothing was there)
def f_saco(nome, w, h, d):
    nx, ny = 6, 7; V = []; U_ = []
    for j in range(ny+1):
        for i in range(nx+1):
            a, b = i/nx*2-1, j/ny*2-1; g = (1-abs(a)**2.6)*(1-abs(b)**5); V.append((a*w/2*(1-.05*(1-abs(b)**4)), -d*.5*g, (b+1)/2*h)); U_.append((i/nx, 1-j/ny))
    F = [(j*(nx+1)+i, j*(nx+1)+i+1, (j+1)*(nx+1)+i+1, (j+1)*(nx+1)+i) for j in range(ny) for i in range(nx)]; k = len(V); V += [(x*w*.48, 0, z*h) for x, z in ((1, 0), (-1, 0), (-1, 1), (1, 1))]; U_ += [(.95, .95), (.98, .95), (.98, .3), (.95, .3)]; F.append((k, k+1, k+2, k+3)); return malha(nome, V, F, [[U_[i] for i in f] for f in F])
def f_torno(nome, perfil, seg=20):
    """`perfil`: (radius, height, how far down its face), from the foot up; all round, the face to the front and folded back behind."""
    V, U_ = [], []
    for r, z, v in perfil:
        for i in range(seg+1): a = (i/seg-.5)*2*math.pi; V.append((r*math.sin(a), -r*math.cos(a), z)); a = a if abs(a) < 2.2 else math.copysign(4.4-abs(a), a); U_.append((.5+a/math.pi*.98, v))
    n = seg+1; F = [(j*n+i, j*n+i+1, (j+1)*n+i+1, (j+1)*n+i) for j in range(len(perfil)-1) for i in range(seg)]; return malha(nome, V, F, [[U_[i] for i in f] for f in F])
lata = lambda n_, r, h: f_torno(n_, [(r*.92, 0, .97), (r, .006, .95), (r, h-.012, .04), (r*.86, h-.002, .03), (r*.84, h, .02), (0, h-.003, .02)])
garrafa = lambda n_, r, h: f_torno(n_, [(r*.94, 0, .98), (r, .01, .96), (r, h*.56, .06), (r*.98, h*.62, .03), (r*.62, h*.78, .02), (r*.36, h*.87, .02), (r*.36, h*.90, .02), (r*.44, h*.90, .9), (r*.44, h, .92), (0, h, .92)])
galao = lambda n_, w, h: f_caixa(n_, w, h, w*.5)
for n_, me in dict(croc=f_caixa('croc', .16, .20, .06), duplo=f_caixa('duplo', .18, .07, .06), aguasal=f_caixa('aguasal', .14, .19, .07), macio=f_saco('macio', .15, .24, .14), miojo=f_saco('miojo', .12, .15, .05), leite=f_caixa('leite', .075, .22, .075), acucar=f_caixa('acucar', .11, .19, .07), sertao=f_caixa('sertao', .10, .17, .07), motor=garrafa('motor', .055, .26), arrefece=garrafa('arrefece', .055, .26), limpa=garrafa('limpa', .05, .25), freio=garrafa('freio', .035, .17), verao=f_caixa('verao', .09, .06, .05), brisa=lata('brisa', .026, .17), sorriso=f_caixa('sorriso', .17, .045, .04), baba=f_saco('baba', .22, .26, .16), goma=f_saco('goma', .11, .16, .04), pulo=f_saco('pulo', .13, .18, .05), hortela=f_caixa('hortela', .06, .085, .022), amendoim=f_saco('amendoim', .11, .16, .05), onda=f_saco('onda', .17, .24, .10), cebolao=f_saco('cebolao', .16, .22, .09), queijao=f_saco('queijao', .17, .24, .10), milho=f_saco('milho', .15, .21, .09), forca=f_caixa('forca', .12, .10, .06), cha=lata('cha', .033, .155), uva=garrafa('uva', .042, .25), tonica=lata('tonica', .033, .122), estrada=f_caixa('estrada', .205, .275, .006), receitas=f_caixa('receitas', .20, .265, .006), pesca=f_caixa('pesca', .205, .275, .006), pilhas=f_caixa('pilhas', .085, .115, .02)).items():
    PM[n_] = PM[n_+'_'] = me; co = np.array([v.co[:] for v in me.vertices]); ALT[n_] = co[:, 2].max(); LARG[n_] = np.array([np.ptp(co[:, 0]), np.ptp(co[:, 1])])
postos = []; quadros = []
def quadro(px, x, y, z, w, h, vira, luz=1.):
    """A flat picture from `rotulos/loja.png` (its corners in pixels), its middle at x, y, z; it shines by `luz` whatever the light."""
    a, b, c, d = px; me = malha('quadro', [(-w/2, 0, -h/2), (w/2, 0, -h/2), (w/2, 0, h/2), (-w/2, 0, h/2)], [(0, 1, 2, 3)], [[(a, d), (c, d), (c, b), (a, b)]], False); o = bpy.data.objects.new('quadro', me); o.matrix_world = Matrix.Translation((x, -z, y))@Matrix.Rotation(math.radians(vira), 4, 'Z'); sc.collection.objects.link(o); quadros.append((o, luz))
def poe(n_, x, y, z, vira, luz=1., incl=0, esc=1., atras=False):
    """One product, its foot at `y`, its front toward `vira` (degrees: 0 to the door, 90 to the right, 180 away, 270 left)."""
    o = bpy.data.objects.new(n_, PM[n_+'_'*atras]); o.matrix_world = Matrix.Translation((x, -z, y))@Matrix.Rotation(math.radians(vira+rnd.uniform(-3, 3)), 4, 'Z')@Matrix.Rotation(math.radians(incl), 4, 'X')@Matrix.Scale(esc, 4); sc.collection.objects.link(o); postos.append((o, luz))
def fila(n_, x, y, z, vira, largo, fundo=2, passo=None, luz=1., vao=0.):
    """A shelf's run of one product: `largo` metres wide, middle at x, z, `fundo` rows going in, none nearer than `vao` to its middle."""
    p = passo or LARG[n_].max()+.008; q = LARG[n_].min()+.01 if n_ in ('batata', 'chocolate', 'cigarro') or n_ in CELAS else p; k = max(1, int(largo/p)); a = math.radians(vira); f = (math.sin(a), math.cos(a)); d = (math.cos(a), -math.sin(a))
    for r in range(fundo):
        for i in range(k):
            s = (i-(k-1)/2)*p+rnd.uniform(-.002, .002)
            if abs(s) < vao: continue
            poe(n_, x+d[0]*s-f[0]*r*q, y, z+d[1]*s-f[1]*r*q, vira, luz*(1 if r == 0 else .62), atras=r > 0)

# --- the room (what stands in it is where `shop_room.rs`'s `THINGS` says, and nothing where a `Spot`'s run stands)
def face(p, m, onde='casca'):
    me = bpy.data.meshes.new('f'); me.from_pydata([(x, -z, y) for x, y, z in p], [], [(0, 1, 2, 3)]); me.materials.append(M[m]); return add(bpy.data.objects.new('f', me), onde)
face([(-HX, 0, HZ), (0, 0, HZ), (0, 0, -HZ), (-HX, 0, -HZ)], 'piso', 'piso0'); face([(0, 0, HZ), (HX, 0, HZ), (HX, 0, -HZ), (0, 0, -HZ)], 'piso', 'piso1')
cx('casca', -HX, HY, -HZ, HX, HY+.02, HZ, 'teto', 'TWENS')
face([(-HX, 0, HZ), (-HX, 0, -HZ), (-HX, HY, -HZ), (-HX, HY, HZ)], 'parede'); face([(HX, 0, -HZ), (HX, 0, HZ), (HX, HY, HZ), (HX, HY, -HZ)], 'parede'); face([(-HX, 0, -HZ), (HX, 0, -HZ), (HX, HY, -HZ), (-HX, HY, -HZ)], 'parede')
VAOS = [(-HX+.15+i*1.95+.02, .33, -HX+.15+i*1.95+1.88, 2.47) for i in (0, 1)]+[(-.95, .05, .95, 2.25)]+[(-HX+.15+i*1.95+.02, .33, -HX+.15+i*1.95+1.88, 2.47) for i in (4, 5)]   # its openings
def frente(x0, y0, x1, y1): face([(x1, y0, HZ), (x0, y0, HZ), (x0, y1, HZ), (x1, y1, HZ)], 'painel')
fim_ = -HX
for x0, y0, x1, y1 in VAOS: frente(fim_, 0, x0, HY); frente(x0, 0, x1, y0); frente(x0, y1, x1, HY); fim_ = x1
frente(fim_, 0, HX, HY)
# the walls' feet: boards up to a rail
for s in (-1, 1):
    for z0, z1 in (((-HZ, -1.98), (2.2, HZ)) if s < 0 else ((-HZ, -3.4), (.98, 1.55), (3.76, HZ))):
        cx('casca', s*HX, .12, z0, s*(HX-.018), 1.0, z1, 'escura', 'B'); cx('casca', s*HX, 1.0, z0, s*(HX-.035), 1.045, z1, 'madeira'); k = max(1, int((z1-z0)/.16))
        for i in range(1, k): z = z0+(z1-z0)*i/k; cx('casca', s*(HX-.018), .12, z-.004, s*(HX-.0195), 1.0, z+.004, 'preto', 'BT')
    cx('casca', s*HX, 0, -HZ, s*(HX-.022), .12, HZ, 'preto', 'B')
for x0, x1 in ((-HX, -3.06), (2.96, 3.78), (4.92, HX)): cx('casca', x0, .12, -HZ, x1, 1.0, -HZ+.018, 'escura', 'NB'); cx('casca', x0, 1.0, -HZ, x1, 1.045, -HZ+.035, 'madeira', 'N'); cx('casca', x0, 0, -HZ, x1, .12, -HZ+.022, 'preto', 'NB')
# the front: tall panes between black posts, open to what `fora.py` made; the door in the middle. (`vidros`: the light that comes in, not kept.)
for i in range(6):
    x0 = -HX+.15+i*1.95
    if i in (2, 3): continue
    cx('vidros', x0+.05, .35, HZ-.012, x0+1.85, 2.45, HZ-.02, 'noite', 'S'); cx('casca', x0, .3, HZ, x0+1.9, .36, HZ-.06, 'preto', 'S'); cx('casca', x0, 2.44, HZ, x0+1.9, 2.5, HZ-.06, 'preto', 'S')
    for x in (x0, x0+.92, x0+1.84): cx('casca', x, .3, HZ, x+.06, 2.5, HZ-.06, 'preto', 'S')
for s in (-1, 1):
    cx('vidros', s*.03, .08, HZ-.02, s*.92, 2.2, HZ-.03, 'noite', 'S'); cx('casca', s*.92, 0, HZ, s*1.0, 2.3, HZ-.08, 'aco', 'S'); cx('casca', 0, .02, HZ, s*.92, .1, HZ-.06, 'aco', 'S'); cx('casca', s*.005, .02, HZ, s*.05, 2.2, HZ-.06, 'aco', 'S')
    cil('casca', s*.112, .82, HZ-.115, 1.38, .014, 'cromo', seg=12); [cx('casca', s*.10, y, HZ-.06, s*.124, y+.02, HZ-.115, 'cromo', 'S') for y in (.88, 1.3)]
cx('casca', -1.0, 2.2, HZ, 1.0, 2.3, HZ-.08, 'aco', 'S'); cx('casca', -.34, 2.40, HZ, .34, 2.60, HZ-.04, 'verde', 'S'); letras('casca', 'SAÍDA', 0, 2.445, HZ-.045, .13, 180, 'luz')
# a clock over it, to its side
cil('casca', 0, 0, 0, .04, .19, 'preto', seg=32); cil('casca', 0, .04, 0, .045, .172, 'branco', seg=32)
for o in partes['casca'][-2:]: o.matrix_world = Matrix.Translation((1.5, -HZ, 2.72))@Matrix.Rotation(math.pi/2, 4, 'X')@Matrix.Rotation(math.pi, 4, 'Y')@Matrix.Translation((0, 0, .02 if o == partes['casca'][-2] else .0425))
for k in range(12): a = k*math.pi/6; cx('casca', 1.5+.145*math.sin(a)-.006, 2.72+.145*math.cos(a)-.006, HZ-.046, 1.5+.145*math.sin(a)+.006, 2.72+.145*math.cos(a)+.006, HZ-.048, 'preto', 'S')
for a, L, w_ in ((math.radians(-55), .09, .008), (math.radians(60), .13, .005)): o = cx('casca', -w_, -.02, HZ-.048, w_, L, HZ-.05, 'preto', 'S'); o.matrix_world = Matrix.Translation((1.5, 0, 2.72))@Matrix.Rotation(-a, 4, 'Y')
# mats and the rug
cx('casca', -.95, 0, 3.15, .95, .012, 4.25, 'borracha', 'B'); cx('casca', -1.0, 0, 3.10, 1.0, .008, 4.30, 'preto', 'B')
cx('casca', -2.35, 0, -.55, .45, .009, 2.55, 'barra', 'B'); cx('casca', -2.23, .009, -.43, .33, .013, 2.43, 'tapete', 'B')
for a, b in ((.10, .13), (.17, .185)):
    for q in ((-2.23+a, -.43+a, .33-a, -.43+b), (-2.23+a, 2.43-b, .33-a, 2.43-a), (-2.23+a, -.43+a, -2.23+b, 2.43-a), (.33-b, -.43+a, .33-a, 2.43-a)): cx('casca', q[0], .013, q[1], q[2], .0145, q[3], 'barra', 'B')
# the ceiling: a grid of dark beams, long lamps, the air's duct, and wood slats over the counter
for x in (-2.35, .05, 2.52, 4.75): cx('casca', x-.05, HY-.14, -HZ, x+.05, HY, HZ, 'preto', 'TNS')
for z in (-2.9, -.1, 2.7): cx('casca', -2.35, HY-.10, z-.04, HX, HY, z+.04, 'preto', 'TWE')
for x in (-1.15, 1.35, 3.7, 5.2):
    cx('casca', x-.09, HY-.30, -3.2, x+.09, HY-.24, 3.4, 'preto', ''); cx('casca', x-.07, HY-.305, -3.18, x+.07, HY-.30, 3.38, 'luz', 'T'); [cil('casca', x, HY-.24, z, HY, .006, 'preto', seg=6) for z in (-2.8, 0, 3.0)]
cil('casca', 0, -3.9, 0, 3.9, .17, 'cromo', seg=24); partes['casca'][-1].matrix_world = Matrix.Translation((2.52, 0, HY-.34))@Matrix.Rotation(math.pi/2, 4, 'X')
for z in [k*.98-3.9 for k in range(9)]: cil('casca', 0, -.018, 0, .018, .18, 'aco', seg=24); partes['casca'][-1].matrix_world = Matrix.Translation((2.52, -z, HY-.34))@Matrix.Rotation(math.pi/2, 4, 'X')
for z in (-2.4, .5, 3.1): cx('casca', 2.32, HY-.42, z-.2, 2.36, HY-.28, z+.2, 'preto', 'E'); [cx('casca', 2.315, HY-.41+k*.03, z-.19, 2.33, HY-.40+k*.03, z+.19, 'cromo', 'E') for k in range(5)]
for k in range(24): cx('casca', -5.9+k*.15, HY-.12, -2.1, -5.86+k*.15, HY-.02, 2.3, 'madeira', 'T')
cx('casca', -4.12, 2.52, -1.95, -3.48, 2.80, 2.15, 'madeira', ''); cx('casca', -4.14, 2.50, -1.97, -3.46, 2.52, 2.17, 'preto', ''); cx('casca', -3.475, 2.505, -1.95, -3.465, 2.515, 2.15, 'ledq'); letras('casca', 'CONVENIÊNCIA', -3.476, 2.575, .1, .21, 90, 'luz')
for k in range(5): z = -1.6+k*.85; cil('casca', -3.8, 2.488, z, 2.5, .055, 'cromo'); cil('casca', -3.8, 2.486, z, 2.488, .042, 'luz')
def ponto(x, y, z, w, cor, tam=.1):
    d = bpy.data.lights.new('l', 'SPOT'); d.energy = w; d.color = cor; d.spot_size = 1.5; d.spot_blend = .6; d.shadow_soft_size = tam; o = bpy.data.objects.new('l', d); o.location = (x, -z, y); sc.collection.objects.link(o)
for k in range(5): ponto(-3.8, 2.47, -1.6+k*.85, 34, (1, .86, .68))
# the wall across, where nothing stands: tiles round the toilet's door, bricks behind the magazines
for j in range(12):
    for i in range(4):
        for a, b in ((2.96, 3.80), (4.90, HX)): L = (b-a)/4; x = a+i*L; cx('casca', x+.006, 1.06+j*.158, -HZ, x+L-.006, 1.06+j*.158+.148, -HZ+.012, 'azulejo', 'NB')
for a, b in ((2.96, 3.80), (4.90, HX)): cx('casca', a, 1.05, -HZ, b, HY, -HZ+.007, 'junta', 'NB')

# --- the fridges, along the wall across from the door: five doors
F0, FL, FZ = -2.95, 1.16, -HZ+.78
BEB = ['agua', 'refrigerante', 'suco', 'energetico', 'cervejaLata']; OUTRAS = [('uva', 'agua'), ('cha', 'tonica'), ('uva', 'leite'), ('tonica', 'cha'), ('cha', 'uva')]
cx('frio', F0-.05, 0, -HZ, F0+5*FL+.05, .16, FZ, 'preto', 'BN'); cx('frio', F0-.05, 2.12, -HZ, F0+5*FL+.05, 2.55, FZ, 'painel', 'N'); cx('frio', F0, 2.135, FZ, F0+5*FL, 2.15, FZ+.006, 'led', 'N'); [cx('frio', F0+.02, .03+k*.035, FZ, F0+5*FL-.02, .045+k*.035, FZ+.006, 'aco', 'N') for k in range(3)]
letras('frio', 'BEBIDAS GELADAS', F0+2.5*FL, 2.26, FZ+.006, .2, 0, 'led')
for s in (0, 1): cx('frio', F0-.05+s*(5*FL+.05), .16, -HZ, F0+s*(5*FL+.05), 2.12, FZ, 'painel', 'NBT')
cx('frio', F0, .16, -HZ+.04, F0+5*FL, 2.12, -HZ+.05, 'branco', 'NWETB'); cx('frio', F0, .16, -HZ+.05, F0+5*FL, .17, FZ-.05, 'branco', 'BNWES'); cx('frio', F0, 2.11, -HZ+.05, F0+5*FL, 2.12, FZ-.05, 'branco', 'TNWES')
for i in range(5):
    x0 = F0+i*FL; xm = x0+FL/2
    for s in (0, 1): cx('frio', x0+s*(FL-.045), .16, FZ-.05, x0+.045+s*(FL-.045), 2.12, FZ, 'preto', 'BT')
    cx('frio', x0+.045, .16, FZ-.05, x0+FL-.045, .22, FZ, 'preto', 'B'); cx('frio', x0+.045, 2.06, FZ-.05, x0+FL-.045, 2.12, FZ, 'preto', 'T'); cil('frio', x0+FL-.075, .85, FZ+.035, 1.45, .012, 'cromo', seg=10); [cx('frio', x0+FL-.085, y, FZ, x0+FL-.065, y+.02, FZ+.035, 'cromo', 'N') for y in (.9, 1.38)]
    for s in (0, 1): cx('frio', x0+.05+s*(FL-.115), .22, FZ-.075, x0+.065+s*(FL-.115), 2.06, FZ-.06, 'led', 'TB')
    for k in range(5):
        y = .30+k*.355; cx('frio', x0+.03, y-.018, -HZ+.08, x0+FL-.03, y, FZ-.10, 'prat', 'N'); cx('frio', x0+.05, y-.035, FZ-.10, x0+FL-.05, y+.012, FZ-.094, 'trilho', 'N'); [cx('frio', x0+.12+q*.18, y-.030, FZ-.094, x0+.20+q*.18, y+.006, FZ-.092, 'vermelho' if (q+k+i) % 4 == 0 else 'branco', 'N') for q in range(6)]
        if i == 4 and 0 < k < 4:   # the beers: cans at the left, bottles at the right
            if k != 2: [fila(n_, xm+s*.255, y, FZ-.15, 0, .46, 2) for s, n_ in ((-1, 'cervejaLata'), (1, 'cervejaGarrafa'))]
        elif k == 2: [fila(n_, xm+s*.375, y, FZ-.15, 0, .27, 2) for s, n_ in zip((-1, 1), OUTRAS[i])]   # (between them what's sold)
        elif k in (1, 3): fila(BEB[i], xm, y, FZ-.15, 0, FL-.16, 2)
        else: fila(OUTRAS[i][k//4], xm, y, FZ-.15, 0, FL-.16, 2)
for x in (-2.3, 1.6): cx('frio', x, 2.55, -4.35, x+.5, 2.80, -3.95, 'papelao', 'B', .006); cx('frio', x+.22, 2.8, -4.35, x+.28, 2.802, -3.95, 'madeira', 'B')
# --- the gondolas, both sides of each: at the hand's height what's sold
G_ = [['onda', 'croc', 'miojo', 'sertao'], ['goma', 'forca', 'amendoim', 'aguasal'], ['queijao', 'macio', 'pulo', 'acucar'], ['cebolao', 'duplo', 'milho', 'miojo']]
def gondola(x, ladoe, ladod, z0=-1.75, z1=1.45):
    cx('moveis', x-.45, 0, z0, x+.45, .14, z1, 'preto', 'B'); cx('moveis', x-.03, .14, z0, x+.03, 1.5, z1, 'escura', 'B'); cx('moveis', x-.46, 1.5, z0-.03, x+.46, 1.54, z1+.03, 'madeira')
    for z in (z0-.03, z1): cx('moveis', x-.46, 0, z, x+.46, 1.5, z+.03, 'madeira', 'BT')
    for s, nomes, vende in ((-1, *ladoe), (1, *ladod)):
        for k, y in enumerate((.20, .62, 1.04)):
            cx('moveis', x+s*.03, y-.022, z0, x+s*.43, y, z1, 'prat', 'NS'); cx('moveis', x+s*.43, y-.045, z0, x+s*.437, y+.006, z1, 'trilho', 'NS'); cx('moveis', x+s*.38, y-.03, z0+.02, x+s*.40, y-.022, z1-.02, 'ledq', 'TNS')
            [cx('moveis', x+s*.437, y-.04, z0+.12+q*.3, x+s*.4385, y+.002, z0+.22+q*.3, 'vermelho' if (q+k) % 4 == 0 else 'branco', 'NS') for q in range(11)]
            if k == 2:
                for v_, zc in zip(vende, (-.95, .65)): m_ = LARG[v_].max()+.008; [fila(n_, x+s*.36, y, zc+q*(m_*2.5+.80)/2, 90*s % 360, .80-m_*2.5-.03, 2) for q, n_ in ((-1, nomes[1]), (1, nomes[2]))]
            else:
                for j in range(4): fila(nomes[(j+k*2) % 4], x+s*.36, y, z0+(j+.5)*.8, 90*s % 360, .74, 2)
        for n_, zc in (('croc', -1.2), ('macio', -.15), ('leite', .9)): fila(n_, x+s*.24, 1.54, zc, 90*s % 360, .95, 1)
gondola(1.35, (G_[0], ('batata', 'chocolate')), (G_[1], ('chocolate', 'batata'))); gondola(3.7, (G_[2], ('batata', 'chocolate')), (G_[3], ('chocolate', 'batata')))
for x, p_ in ((1.35, (512, 1024, 1024, 1536)), (3.7, (1536, 1024, 2048, 1536))): cx('moveis', x-.31, .72, 1.48, x+.31, 1.34, 1.487, 'preto', 'N'); quadro(p_, x, 1.03, 1.49, .58, .58, 0)
# --- along the right wall: shelves, and the coffee nearer the door
cx('moveis', HX-.02, 0, -3.3, HX-.42, .14, .9, 'preto', 'BE'); cx('moveis', HX-.005, .14, -3.3, HX-.02, 2.2, .9, 'escura', 'BE'); cx('moveis', HX-.005, 2.2, -3.33, HX-.45, 2.3, .93, 'madeira', 'E')
for z in (-3.33, .9): cx('moveis', HX-.005, 0, z, HX-.44, 2.2, z+.03, 'madeira', 'BTE')
W_ = [['motor', 'arrefece', 'limpa', 'motor', 'baba', 'acucar'], ['limpa', 'motor', 'freio', 'sertao', 'baba', 'leite'], None, ['verao', 'brisa', 'sorriso', 'pilhas', 'croc', 'aguasal'], ['baba', 'verao', 'brisa', 'croc', 'duplo', 'sertao']]
for nomes, y in zip(W_, (.20, .62, 1.04, 1.46, 1.86)):
    cx('moveis', HX-.02, y-.022, -3.3, HX-.40, y, .9, 'prat', 'NSE'); cx('moveis', HX-.40, y-.045, -3.3, HX-.407, y+.006, .9, 'trilho', 'NS'); cx('moveis', HX-.36, y-.03, -3.28, HX-.38, y-.022, .88, 'ledq', 'TNS'); [cx('moveis', HX-.407, y-.04, -3.2+q*.3, HX-.4085, y+.002, -3.1+q*.3, 'vermelho' if q % 5 == 1 else 'branco', 'NS') for q in range(14)]
    if nomes: [fila(n_, HX-.33, y, -3.3+(j+.5)*.7, 270, .64, 1 if y > 1.8 else 2) for j, n_ in enumerate(nomes)]
    else:
        for v_, zc, (a, b) in (('agua', -2.6, ('limpa', 'uva')), ('batata', -1.2, ('milho', 'goma')), ('chocolate', .2, ('forca', 'hortela'))): m_ = LARG[v_].max()+.008; [fila(n_, HX-.33, y, zc+q*(m_*2.5+.70)/2, 270, .70-m_*2.5-.03, 2) for q, n_ in ((-1, a), (1, b))]
cx('moveis', HX-.005, 0, 1.6, HX-.62, .88, 3.7, 'escura', 'BE'); cx('moveis', HX-.005, .88, 1.57, HX-.66, .92, 3.73, 'tampo', 'E', .006); [cx('moveis', HX-.62, .12, z, HX-.624, .84, z+.68, 'madeira', 'E') or cil('moveis', HX-.64, .62, z+.60, .78, .008, 'cromo', seg=8) for z in (1.63, 2.33, 3.0)]
cx('moveis', HX-.005, .92, 1.6, HX-.015, 1.55, 3.7, 'azulejo', 'E'); [cx('moveis', HX-.015, .92, 1.6+k*.15, HX-.0165, 1.55, 1.606+k*.15, 'junta', 'E') for k in range(15)]; [cx('moveis', HX-.015, .92+k*.1, 1.6, HX-.0165, .926+k*.1, 3.7, 'junta', 'E') for k in range(7)]
quadro((0, 1024, 512, 1536), HX-.03, 2.05, 2.65, .8, .8, 270); cx('moveis', HX-.005, 1.63, 2.23, HX-.025, 2.47, 3.07, 'preto', 'E')
for z in (1.93, 2.50):   # the coffee machines: body, screen, buttons, spouts, drip tray, beans above
    cx('moveis', HX-.10, .92, z-.2, HX-.50, 1.38, z+.2, 'preto', 'B', .02); cx('moveis', HX-.503, 1.0, z-.14, HX-.40, 1.20, z+.14, 'aco', 'E'); cx('moveis', HX-.50, 1.25, z-.12, HX-.505, 1.35, z+.12, 'tela', 'E'); cx('moveis', HX-.505, 1.17, z-.05, HX-.57, 1.22, z+.05, 'cromo', '', .008); [cil('moveis', HX-.55, 1.12, z+q, 1.17, .008, 'preto', seg=8) for q in (-.02, .02)]
    cx('moveis', HX-.50, .92, z-.16, HX-.62, .95, z+.16, 'cromo', 'B', .005); [cx('moveis', HX-.61, .9505, z-.14+k*.03, HX-.51, .952, z-.13+k*.03, 'preto', 'B') for k in range(10)]; cil('moveis', HX-.30, 1.38, z, 1.49, .10, 'vidro', .13); cil('moveis', HX-.30, 1.49, z, 1.50, .135, 'preto')
fila('cafe', HX-.24, .92, 3.25, 270, .62, 1); cil('moveis', HX-.5, .92, 3.60, 1.02, .04, 'cromo'); [cil('moveis', HX-.5+a, .96, 3.60+b, 1.09, .004, 'branco', seg=6) for a, b in ((0, 0), (.015, .01), (-.012, .014), (.01, -.015))]; fila('hortela', HX-.42, .92, 2.88, 270, .22, 2)
# --- the counter, to the left: the hot case at its far end, then what's passed, the scanner, the basket's place, the till
C0, C1 = -1.9, 2.1
cx('moveis', -4.05, 0, C0, -3.35, 1.0, C1, 'escura', 'B'); cx('moveis', -4.1, 1.0, C0-.04, -3.3, 1.05, C1+.04, 'tampo', '', .008); cx('moveis', -3.35, 0, C0, -3.34, .1, C1, 'preto', 'B'); cx('moveis', -3.345, .96, C0, -3.335, .985, C1, 'ledq')
for k in range(27): cx('moveis', -3.35, .1, C0+.02+k*.148, -3.332, .95, C0+.12+k*.148, 'madeira', 'BW')
cx('moveis', -4.0, 1.05, -1.8, -3.42, 1.11, .1, 'preto', 'B'); cx('moveis', -4.0, 1.56, -1.8, -3.42, 1.60, .1, 'cromo')
for z in (-1.8, .075):
    for x in (-4.0, -3.445): cx('moveis', x, 1.11, z, x+.025, 1.56, z+.025, 'cromo', 'BT')
cx('moveis', -3.62, 1.55, -1.77, -3.60, 1.558, .07, 'ledq', 'T'); cx('moveis', -3.995, 1.11, -1.775, -3.985, 1.56, .075, 'aco', 'BT')
for n_, zc in (('coxinha', -1.45), ('paoDeQueijo', -.85), ('sanduiche', -.25)):
    for y in (1.115, 1.345): cx('moveis', -3.95, y-.012, zc-.27, -3.46, y, zc+.27, 'cromo'); cx('moveis', -3.46, y-.02, zc-.27, -3.45, y+.012, zc+.27, 'trilho', 'W')
    b_ = 'croissant' if n_ == 'sanduiche' else n_; e = {'coxinha': .072, 'paoDeQueijo': .062, 'croissant': .10}[b_]; k = int(.5/e)
    for r in range(4 if b_ != 'croissant' else 2):
        for i in range(k): poe(b_, -3.51-r*(.075 if b_ != 'croissant' else .2), 1.115, zc+(i-(k-1)/2)*e, 90 if b_ != 'croissant' else 0, atras=r > 0)
quadro((512, 1024, 1024, 1536), -3.415, 1.655, -1.62, .11, .11, 90)
# (the scanner lies in the counter before the clerk, its light a red line; what's passed goes to its left)
cx('moveis', -4.03, 1.05, .62, -3.80, 1.058, .92, 'cromo', 'B', .003); cx('moveis', -4.0, 1.058, .66, -3.83, 1.0595, .88, 'vidro', 'B'); cx('moveis', -3.98, 1.0595, .765, -3.85, 1.0605, .775, 'laser', 'B'); cx('moveis', -3.80, 1.05, .64, -3.77, 1.20, .90, 'preto', 'B', .006); cx('moveis', -3.80, 1.08, .67, -3.802, 1.18, .87, 'vidro', 'E'); cx('moveis', -3.802, 1.125, .69, -3.8035, 1.133, .85, 'laser', 'E')
cx('moveis', -4.05, 1.05, .22, -3.62, 1.054, .60, 'borracha', 'B'); cx('moveis', -4.06, 1.05, .93, -3.64, 1.054, 1.33, 'borracha', 'B')
# (the little screen that says the price to the buyer, on its pole)
# the screen turned to who buys: what's on it is the plugin's (`till_screen.rs`), just before its glass
x_, y_, z_, v_, i_, l_, a_ = [float(q) for q in open(os.path.dirname(os.path.abspath(__file__))+'/../../crates/shared/src/shop_room.rs', encoding='utf-8').read().split('pub const MONITOR: [f64; 7] = [')[1].split(']')[0].split(',')]
o = cx('moveis', -l_-.015, -a_-.015, -.035, l_+.015, a_+.015, 0, 'preto', '', .005); o.matrix_world = Matrix.Translation((x_, -z_, y_))@Matrix.Rotation(math.radians(v_), 4, 'Z')@Matrix.Rotation(math.radians(-i_), 4, 'X')
s_, c_ = math.sin(math.radians(v_))*.045, math.cos(math.radians(v_))*.045; cil('moveis', x_-s_, 1.05, z_-c_, 1.064, .075, 'preto'); cil('moveis', x_-s_, 1.06, z_-c_, y_-.05, .016, 'preto')
cx('moveis', -4.02, 1.05, 1.52, -3.66, 1.14, 1.92, 'preto', 'B', .01); cx('moveis', -4.02, 1.07, 1.54, -4.024, 1.12, 1.90, 'aco', 'E'); cil('moveis', -3.80, 1.14, 1.72, 1.24, .022, 'preto'); cx('moveis', -3.83, 1.22, 1.53, -3.80, 1.50, 1.91, 'preto', '', .008); cx('moveis', -3.83, 1.24, 1.55, -3.8315, 1.48, 1.89, 'tela', 'E'); cx('moveis', -4.07, 1.05, 1.38, -3.94, 1.07, 1.50, 'preto', 'B', .004)
cil('moveis', -3.52, 1.05, .92, 1.065, .06, 'preto'); m_ = cx('moveis', -.045, 0, -.09, .045, .035, .09, 'preto', '', .008); v_ = cx('moveis', -.035, .0355, -.075, .035, .037, -.01, 'tela', 'B'); tc = [cx('moveis', -.03+a*.022, .0355, .005+b*.02, -.014+a*.022, .039, .018+b*.02, 'branco' if b < 3 else ('vermelho', 'trilho', 'verde')[a], 'B') for a in range(3) for b in range(4)]
for q in (m_, v_, *tc): q.matrix_world = Matrix.Translation((-3.52, -.92, 1.09))@Matrix.Rotation(math.radians(90), 4, 'Z')@Matrix.Rotation(math.radians(28), 4, 'X')
for k, n_ in enumerate(('hortela', 'pilhas', 'hortela')): y = 1.055+k*.10; cx('moveis', -3.60+.0, y-.004, 1.52, -3.36-k*.07, y, 2.06, 'cromo'); fila(n_, -3.40-k*.07, y, 1.79, 90, .52, 1)
for z in (1.51, 2.06): cx('moveis', -3.62, 1.05, z, -3.37, 1.40, z+.012, 'cromo')
# behind it: the cigarettes, bottles, a microwave, and the menu above
cx('moveis', -HX+.005, 0, C0, -HX+.45, .95, C1, 'escura', 'BW'); cx('moveis', -HX+.005, .95, C0-.02, -HX+.48, .99, C1+.02, 'tampo', 'W'); [cx('moveis', -HX+.45, .10, C0+.03+k*.66, -HX+.454, .90, C0+.66+k*.66, 'madeira', 'W') or cx('moveis', -HX+.454, .78, C0+.22+k*.66, -HX+.475, .80, C0+.46+k*.66, 'cromo', 'W') for k in range(6)]
cx('moveis', -HX+.005, 1.25, -1.0, -HX+.03, 2.3, 1.2, 'preto', 'W'); cx('moveis', -HX+.005, 2.3, -1.03, -HX+.24, 2.36, 1.23, 'madeira', 'W')
for z in (-1.03, 1.2): cx('moveis', -HX+.005, 1.25, z, -HX+.24, 2.3, z+.03, 'madeira', 'W')
for k in range(6):
    y = 1.29+k*.17; cx('moveis', -HX+.03, y-.012, -1.0, -HX+.2, y, 1.2, 'prat', 'WNS'); cx('moveis', -HX+.2, y-.03, -1.0, -HX+.204, y+.004, 1.2, 'trilho', 'WNS')
    if k == 2: fila('cigarro', -HX+.17, y, -.13, 90, 1.64, 2, passo=.0615); fila('cigarro', -HX+.17, y, 1.125, 90, .1, 2, passo=.0615)
    else: fila('cigarro', -HX+.17, y, .1, 90, 2.12, 2, passo=.0615)
cx('moveis', -HX+.21, 2.29, -.98, -HX+.225, 2.298, 1.18, 'ledq', 'T')
for k, z in enumerate((-.45, .65)): cx('moveis', -HX+.005, 2.42, z-.52, -HX+.045, 2.93, z+.52, 'preto', 'W', .006); quadro((1024*k, 1536, 1024*k+1024, 2048), -HX+.048, 2.675, z, 1.0, .485, 90, 1.25)
cx('moveis', -HX+.06, .99, -1.78, -HX+.42, 1.27, -1.26, 'aco', 'B', .012); cx('moveis', -HX+.42, 1.01, -1.76, -HX+.424, 1.25, -1.40, 'preto', 'W'); cx('moveis', -HX+.42, 1.18, -1.37, -HX+.424, 1.22, -1.29, 'verde', 'W'); cil('moveis', -HX+.44, 1.02, -1.41, 1.24, .008, 'cromo', seg=8)
cil('moveis', -HX+.25, .99, -.35, 1.05, .09, 'cromo', .03); cil('moveis', -HX+.25, 1.05, -.35, 1.058, .145, 'branco', seg=28); poe('bolo', -HX+.25, 1.058, -.35, 0)
# --- the toilet's door, by the fridges, and the wall to their left: magazines
BX = 4.35
for s in (-1, 1): cx('casca', BX+s*.47, 0, -HZ, BX+s*.55, 2.2, -HZ+.07, 'aco', 'BN')
cx('casca', BX-.55, 2.12, -HZ, BX+.55, 2.2, -HZ+.07, 'aco', 'N'); cx('casca', BX-.47, .01, -HZ, BX+.47, 2.12, -HZ+.04, 'escura', 'NB'); cil('casca', BX+.38, .9, -HZ+.075, 1.15, .012, 'cromo', seg=10); cx('casca', BX-.40, .06, -HZ+.04, BX+.40, .26, -HZ+.043, 'aco', 'N'); cx('casca', BX-.18, 1.42, -HZ+.04, BX+.18, 1.78, -HZ+.046, 'preto', 'N')
letras('casca', 'WC', BX, 1.53, -HZ+.048, .2, 0, 'branco'); cx('casca', BX-.62, 2.32, -HZ, BX+.62, 2.62, -HZ+.05, 'preto', 'N'); letras('casca', 'BANHEIRO', BX, 2.41, -HZ+.054, .17, 0, 'luz')
cx('casca', -5.9, 1.08, -HZ, -3.2, 2.35, -HZ+.02, 'escura', 'N')
for k, y in enumerate((1.12, 1.52, 1.92)):
    cx('casca', -5.85, y-.02, -HZ, -3.25, y, -HZ+.10, 'madeira', 'N'); cx('casca', -5.85, y+.05, -HZ+.095, -3.25, y+.058, -HZ+.1, 'cromo', 'N')
    for i in range(11): poe(('estrada', 'receitas', 'pesca')[(i+k) % 3], -5.70+i*.23, y, -HZ+.075, 0, incl=6)
cx('casca', -5.9, 2.42, -HZ, -3.2, 2.72, -HZ+.04, 'preto', 'N'); letras('casca', 'REVISTAS', -4.55, 2.50, -HZ+.045, .17, 0, 'luz')
cil('casca', 5.55, .55, -HZ+.12, 1.0, .075, 'vermelho'); cil('casca', 5.55, 1.0, -HZ+.12, 1.08, .025, 'preto'); cx('casca', 5.40, 1.25, -HZ+.012, 5.70, 1.55, -HZ+.016, 'vermelho', 'N')
for z, p_ in ((-3.7, (1536, 1024, 2048, 1536)), (-2.75, (0, 1024, 512, 1536))): cx('casca', -HX+.005, 1.27, z-.36, -HX+.022, 1.99, z+.36, 'preto', 'W', .004); quadro(p_, -HX+.026, 1.63, z, .66, .66, 90)
quadro((1024, 1024, 1536, 1536), -HX+.026, 1.9, 2.75, .7, .7, 90); cx('casca', -HX+.005, 1.52, 2.37, -HX+.022, 2.28, 3.13, 'preto', 'W', .004)
# --- by the windows: the high table and its stools, the postcards, the bin, the ice cream, the fruit on offer, the plants
cil('moveis', -4.75, 0, 3.52, .025, .24, 'preto', .23, 32); cil('moveis', -4.75, .02, 3.52, 1.05, .035, 'preto'); cil('moveis', -4.75, 1.05, 3.52, 1.09, .40, 'escura', seg=40); cil('casca', -4.75, 2.10, 3.52, 2.32, .17, 'preto', .05, 28); cil('casca', -4.75, 2.096, 3.52, 2.104, .15, 'luz', seg=24); cil('casca', -4.75, 2.32, 3.52, HY, .006, 'preto', seg=6); ponto(-4.75, 2.08, 3.52, 30, (1, .82, .6))
fila('cafe', -4.62, 1.09, 3.45, 20, .09, 1); poe('estrada', -4.92, 1.095, 3.62, 25, incl=-88)
cil('moveis', -2.37, 0, 3.97, .03, .20, 'preto'); cil('moveis', -2.37, .03, 3.97, 1.58, .015, 'cromo'); cil('moveis', -2.37, 1.55, 3.97, 1.6, .03, 'preto')
for v in range(4):
    a = math.radians(v*90+20); f_ = (math.sin(a), math.cos(a))
    for k in range(5): y = .38+k*.24; poe(('pesca', 'estrada', 'receitas')[(v+k) % 3], -2.37+f_[0]*.13, y, 3.97+f_[1]*.13, math.degrees(a), esc=.78, incl=4); poe(('receitas', 'pesca', 'estrada')[(v+k) % 3], -2.37+f_[0]*.112, y, 3.97+f_[1]*.112, math.degrees(a)+180, esc=.78, incl=-4)
cil('moveis', -1.6, 0, 4.15, .72, .17, 'aco', .19); cil('moveis', -1.6, .72, 4.15, .75, .195, 'preto'); cil('moveis', -1.6, .75, 4.15, .751, .12, 'preto')
cx('moveis', 2.22, .06, 3.72, 3.88, .86, 4.38, 'branco', 'BT', .02); cx('moveis', 2.24, 0, 3.74, 3.86, .06, 4.36, 'preto', 'B'); cx('moveis', 2.27, .55, 3.77, 3.83, .56, 4.33, 'branco', 'B')
for a in ((2.22, 3.72, 3.88, 3.78), (2.22, 4.32, 3.88, 4.38), (2.22, 3.72, 2.28, 4.38), (3.82, 3.72, 3.88, 4.38), (3.03, 3.78, 3.07, 4.32)): cx('moveis', a[0], .86, a[1], a[2], .92, a[3], 'aco', 'B')
for i in range(9): [poe(('pulo', 'milho', 'goma', 'forca')[(i+j) % 4], 2.42+i*.16, .57, 3.86+j*.13, 180, incl=-35) for j in range(4)]
quadro((1024, 1060, 1536, 1500), 3.05, .47, 3.712, .84, .70, 180); cx('moveis', 2.24, .10, 3.714, 3.86, .84, 3.719, 'azulejo', 'S')
for k, (y0, z1) in enumerate(((0, 2.34), (.36, 2.16), (.72, 1.98))):   # (three wood boxes, each back a step)
    z0 = 1.62; cx('moveis', .97, y0, z0, 1.73, y0+.30, z0+.015, 'madeira', 'B'); cx('moveis', .97, y0, z1-.015, 1.73, y0+.30, z1, 'madeira', 'B'); [cx('moveis', x, y0, z0, x+.015, y0+.30, z1, 'madeira', 'B') for x in (.97, 1.345, 1.715)]; [cx('moveis', .975, y0+q, z1, 1.725, y0+q+.012, z1+.003, 'preto', 'N') for q in (.10, .20)]; cx('moveis', .98, y0+.20, z0+.01, 1.72, y0+.21, z1-.01, 'preto', 'B')
    for s in (0, 1):
        n_ = ('maca', 'kiwi')[(k+s) % 2]; e = LARG[n_].max()*.96
        for i in range(int(.34/e)):
            for j in range(max(2, int((.19 if k < 2 else .33)/e))): poe(n_, 1.0+s*.375+e*(i+.5), y0+.21+rnd.uniform(0, .02), z1-.03-e*(j+.5), rnd.uniform(0, 360), incl=rnd.uniform(-30, 30))
def coisa(nome, x, y, z, vira=0, esc=1., quer=1500, so=None):
    """One of Poly Haven's, set down there."""
    obs = carrega(nome); [bpy.data.objects.remove(o) for o in obs if so and not so(o.name)]; obs = [o for o in sc.collection.objects if o in obs] if not so else [o for o in sc.collection.objects if o.type == 'MESH' and nome in o.name and so(o.name) and not o.get('posto')]; R = Matrix.Translation((x, -z, y))@Matrix.Rotation(math.radians(vira), 4, 'Z')@Matrix.Scale(esc, 4); T_ = sum(len(o.data.polygons) for o in obs)
    for o in obs:
        W = o.matrix_world.copy(); W.translation -= obs[0].matrix_world.translation*(len(obs) == 1); afina(o, max(40, quer*len(o.data.polygons)/T_)); o.parent = None; o.matrix_world = R@W
        for q in list(o.users_collection): q.objects.unlink(o)
        for m in o.data.materials:
            if m and m.use_nodes:
                for n in m.node_tree.nodes:
                    if n.type == 'BSDF_PRINCIPLED': [m.node_tree.links.remove(l) for l in list(n.inputs['Metallic'].links)]; n.inputs['Metallic'].default_value = 0
        add(o, 'coisas'); o['posto'] = 1
semp = lambda n: 'pebbles' not in n
coisa('potted_plant_01', 5.40, 0, 4.10, 30, 1.02, 5200, semp); coisa('potted_plant_04', -4.98, 1.09, 3.36, 0, .9, 900); coisa('potted_plant_04', -5.72, .99, 1.95, 50, 1.25, 900)
for x, z, g in ((-5.36, 3.42, 100), (-4.12, 3.60, -80)): coisa('bar_chair_round_01', x, 0, z, g, .98, 1500)
coisa('WetFloorSign_01', 3.275, 0, -4.02, 20, .98, 136); coisa('security_camera_01', -5.72, 2.62, -4.2, 140, .7, 900); coisa('security_camera_01', 5.6, 2.6, 4.1, -45, .7, 900)
coisa('cardboard_box_01', .2, 2.55, -4.12, 15, .85, 700); coisa('cardboard_box_01', 5.72, 2.30, -2.4, 90, .8, 700); coisa('cardboard_box_01', 5.72, 2.30, -1.7, 78, .8, 700)
for n_, z in (('champagne', 1.36), ('burgundy', 1.47), ('bordeaux', 1.58), ('alsace', 1.69)): coisa('wine_bottles_01', -5.72, .99, z, 0, 1, 420, lambda n, n_=n_: n_ in n)

# --- light
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (.5, .52, .55, 1); w.node_tree.nodes['Background'].inputs[1].default_value = .10
bpy.context.view_layer.update()
def tom(x):   # the camera's: light in, the picture's own numbers out
    x = np.maximum(x, 0)*1.0; x = (x*(2.51*x+.03))/(x*(2.43*x+.59)+.14); return np.clip(x, 0, 1)**(1/2.2)
def foto(nome, de, para, larg=26):
    d = bpy.data.cameras.new('c'); d.lens = larg; o = bpy.data.objects.new('c', d); sc.collection.objects.link(o); o.location = (de[0], -de[2], de[1]); o.rotation_euler = (Vector((para[0], -para[2], para[1]))-o.location).to_track_quat('-Z', 'Y').to_euler(); sc.camera = o
    sc.render.resolution_x, sc.render.resolution_y = 960, 540; sc.cycles.use_denoising = True; sc.view_settings.view_transform = 'Filmic'; sc.view_settings.look = 'Medium High Contrast'; sc.render.image_settings.file_format = 'JPEG'; sc.render.filepath = FOTOS+'/'+nome+'.jpg'; bpy.ops.render.render(write_still=True)
FOTO = [('loja_porta', (0, 1.75, 4.1), (-.4, 1.1, -2)), ('loja_geladeira', (.1, 1.7, -.6), (-1.2, 1.1, -4.4)), ('loja_balcao', (-1.3, 1.65, 2.6), (-4.2, 1.15, -.2)), ('loja_cafe', (4.4, 1.65, -2.4), (5.6, 1.0, 2.6)), ('loja_banheiro', (4.4, 1.7, 1.2), (4.3, 1.2, -4.4)), ('loja_frente', (.4, 1.7, -2.6), (-.3, 1.4, 4.4)), ('loja_oferta', (.2, 1.7, 3.6), (2.6, .7, 2.3)), ('loja_mesa', (-1.2, 1.7, .9), (-5, .9, 3.9)), ('loja_caixa', (-2.7, 1.65, 1.5), (-4.2, 1.2, .4))]
print('Q produtos', len(postos), 'triangulos', sum(len(o.data.polygons) for o, _ in postos))
if SO:
    for f in [f for f in FOTO if not os.environ.get('SO') or f[0][5:] in os.environ['SO'].split(',')]: foto(*f)
    print('Q feito'); sys.exit()
exec(open(os.path.dirname(os.path.abspath(__file__))+'/interior_assa.py', encoding='utf-8').read())
