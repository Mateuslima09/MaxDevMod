# The last part of `interior.py`: the room's light baked into its pictures, and it all written as the mod keeps it:
# `sala.bin`: "SAL1", how many parts, then each: its picture's number, vertices, indices, the vertices (place, normal,
# shade, picture place: 36 bytes), the indices (u16). `sala_<n>.dds`: BC1 with its levels, 2048 wide. And `pilhas.bin`, kept
# the same: what's sold, so many of it together (`shop_room.rs`'s `run`), by `pilhas.dds`.
LADO_T = int(os.environ.get('LADO', 2048))   # (LADO=128: only to try it out)
t_ = open(os.path.dirname(os.path.abspath(__file__))+'/../personagem/base/cabine/itens.py', encoding='utf-8').read(); exec('def bc1('+t_.split('def bc1(')[1].split('\nblocos=')[0])
def dds(px, f):
    n = px.shape[0]; tex = b''; niv = 0; q = px.astype(float)
    while q.shape[0] >= 4:
        tex += b''.join(bc1(q[i:i+256]) for i in range(0, q.shape[0], 256)) if q.shape[0] > 256 else bc1(q); niv += 1
        if q.shape[0] == 4: break
        q = q.reshape(q.shape[0]//2, 2, q.shape[1]//2, 2, 3).mean((1, 3))
    h = bytearray(148); h[0:4] = b'DDS '
    for a, v in ((4, 124), (8, 0x1007 | 0x20000 | 0x80000), (12, n), (16, n), (20, n*n//2), (28, niv), (76, 32), (80, 4), (108, 0x1000 | 0x400008)): h[a:a+4] = struct.pack('<I', v)
    h[84:88] = b'DX10'
    for a, v in ((128, 72), (132, 3), (136, 0), (140, 1), (144, 0)): h[a:a+4] = struct.pack('<I', v)   # BC1, sRGB
    open(f, 'wb').write(bytes(h)+tex); print('Q textura', os.path.basename(f), len(h)+len(tex), 'niveis', niv)
def junta(obs):
    bpy.ops.object.select_all(action='DESELECT')
    for o in obs: o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]; bpy.ops.object.convert(target='MESH'); bpy.ops.object.make_single_user(object=True, obdata=True); bpy.ops.object.transform_apply(); bpy.ops.object.join(); return bpy.context.view_layer.objects.active
# the floor by itself, in two, so that it's sharp; what's by the counter, and the rest
esq = [o for o in partes['moveis'] if (o.matrix_world@Vector(o.bound_box[0])).x < -2]; dir_ = [o for o in partes['moveis'] if o not in esq]
grupos = [partes['piso0'], partes['piso1'], partes['casca'], esq, dir_, partes['frio'], partes['coisas']]; mapa = []
for k, g in enumerate(grupos):
    if g is partes['coisas']:   # (their own pictures go by their own places)
        for q in g:
            while len(q.data.uv_layers) > 1: q.data.uv_layers.remove(q.data.uv_layers[1])
            (q.data.uv_layers[0] if q.data.uv_layers else q.data.uv_layers.new()).name = 'sua'
            for m in q.data.materials:
                for n in m.node_tree.nodes:
                    if n.type == 'UVMAP': n.uv_map = 'sua'
    o = junta(g); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT')
    while o.data.uv_layers and g is not partes['coisas']: o.data.uv_layers.remove(o.data.uv_layers[0])
    o.data.uv_layers.active = o.data.uv_layers.new(name='u'); bpy.ops.uv.smart_project(angle_limit=math.radians(50), island_margin=.0015); bpy.ops.object.mode_set(mode='OBJECT')
    if k < 2:
        for p in o.data.polygons:
            for li, vi in zip(p.loop_indices, p.vertices): c = o.data.vertices[vi].co; o.data.uv_layers['u'].data[li].uv = (.002+.996*(c.x+HX*(k == 0))/HX, .002+.996*(c.y+HZ)/(2*HZ))
    im = bpy.data.images.new('b%d' % k, LADO_T, LADO_T, float_buffer=True); im.colorspace_settings.name = 'Non-Color'
    for m in o.data.materials: tx = m.node_tree.nodes.new('ShaderNodeTexImage'); tx.image = im; m.node_tree.nodes.active = tx
    b = sc.render.bake; b.use_selected_to_active = False; b.margin = 4; b.use_pass_direct = b.use_pass_indirect = b.use_pass_diffuse = b.use_pass_emit = True; b.use_pass_glossy = False; b.use_pass_transmission = False
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o; bpy.ops.object.bake(type='COMBINED'); print('Q assado', k, flush=True)
    for m in o.data.materials: m.node_tree.nodes.remove(m.node_tree.nodes.active)
    mapa.append((o, im))
# the pictures without their grain (the compositor's denoiser), then the camera's tones
sc.use_nodes = True; nt = sc.node_tree
def limpa(im):
    nt.nodes.clear(); a = nt.nodes.new('CompositorNodeImage'); a.image = im; d = nt.nodes.new('CompositorNodeDenoise'); d.use_hdr = True; v = nt.nodes.new('CompositorNodeComposite'); nt.links.new(a.outputs[0], d.inputs[0]); nt.links.new(d.outputs[0], v.inputs[0])
    sc.render.resolution_x = sc.render.resolution_y = LADO_T; sc.render.resolution_percentage = 100; sc.render.use_compositing = True; sc.render.image_settings.file_format = 'OPEN_EXR'; sc.render.image_settings.color_depth = '32'; sc.render.filepath = SAI+'/limpa.exr'
    sc.cycles.samples = 1; c = bpy.data.cameras.new('v'); co = bpy.data.objects.new('v', c); co.location = (0, 0, 500); sc.collection.objects.link(co); sc.camera = co; bpy.ops.render.render(write_still=True)
    r = bpy.data.images.load(SAI+'/limpa.exr', check_existing=False); r.colorspace_settings.name = 'Non-Color'; q = np.empty(LADO_T*LADO_T*4, np.float32); r.pixels.foreach_get(q); bpy.data.images.remove(r); return q.reshape(LADO_T, LADO_T, 4)[::-1, :, :3]
def vert(o, luz=1., cor=None):
    """`cor`: each corner's light, else `luz` for all."""
    m = o.data; m.calc_loop_triangles(); m.calc_normals_split(); uv = (m.uv_layers.get('u') or m.uv_layers[0]).data; W = o.matrix_world; R3 = W.to_3x3().normalized(); vs = {}; vb = []; ix = []
    c = int(min(255, 128*luz))
    for t in m.loop_triangles:
        q = []
        for i, l in zip(t.vertices, t.loops):
            if cor is not None: c = int(min(255, 128*cor[l]))
            n = R3@m.loops[l].normal; w = uv[l].uv; k = (i, round(w[0], 4), round(w[1], 4), round(n.x, 1), round(n.y, 1), round(n.z, 1))
            if k not in vs: p = W@m.vertices[i].co; vs[k] = len(vb); vb.append(struct.pack('<6f4B2f', p.x, p.z, -p.y, n.x, n.z, -n.y, c, c, c, 255, w[0], 1-w[1]))
            q.append(vs[k])
        ix += [q[0], q[2], q[1]]   # the game's front goes round the other way
    return vb, ix
saida = []
def corta(tex, pedacos):
    """Pieces put together, up to what a u16 counts."""
    V, I = [], []
    for vb, ix in pedacos:
        if len(V)+len(vb) > 65000: saida.append((tex, V, I)); V, I = [], []
        n = len(V); V += vb; I += [i+n for i in ix]
    if I: saida.append((tex, V, I))
limpas = [limpa(im) for _, im in mapa]
for k, ((o, _), px) in enumerate(zip(mapa, limpas)):
    px = tom(px*1.15)*255; dds(px, SAI+'/sala_%d.dds' % k); vb, ix = vert(o); print('Q parte', k, len(vb), len(ix)//3); assert len(vb) < 65000; saida.append((k, vb, ix))
# what stands on the shelves: the light on each corner of it (its picture stays its own, sharp)
def claros(obs, nome):
    bpy.ops.object.select_all(action='DESELECT'); saem = []; lote = []; n = 0
    for o in obs:
        o.data = o.data.copy(); lote.append(o); n += len(o.data.vertices)   # (its own: joining moves the mesh, which `pilhas` still wants)
        if n > 30000: saem.append(lote); lote = []; n = 0
    if lote: saem.append(lote)
    sc.cycles.samples = 48; sc.render.bake.target = 'VERTEX_COLORS'; r = []
    for lote in saem:
        o = junta(lote); m = o.data; a = m.color_attributes.new('luz', 'FLOAT_COLOR', 'POINT'); m.color_attributes.active_color = a; b = sc.render.bake; b.use_pass_direct = b.use_pass_indirect = True; b.use_pass_color = False
        bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o; bpy.ops.object.bake(type='DIFFUSE', pass_filter={'DIRECT', 'INDIRECT'}); q = np.empty(len(m.vertices)*4, np.float32); m.color_attributes['luz'].data.foreach_get('color', q); q = q.reshape(-1, 4)[:, :3].mean(1); q = np.where(np.isfinite(q), q, np.nanmedian(q[np.isfinite(q)]))   # (a point with no side of its own has none)
        # (a middling colour under that light, as the camera has it, against the same by itself; never quite dark)
        s = np.clip(tom(q*1.15*.35)/(.35**(1/2.2)), .30, 1.45); L = np.empty(len(m.loops), np.int32); m.loops.foreach_get('vertex_index', L); print('Q claros', nome, len(m.vertices), 'media', round(float(s.mean()), 2)); r.append(vert(o, cor=s[L]))
    return r
vende, resto = ([o for o, _ in postos if (o.data.materials[0] == MP) == q] for q in (True, False)); dds(atlas, SAI+'/sala_7.dds'); corta(7, claros(vende, 'produtos'))
w_, h_ = IML.size; lj = np.empty(w_*h_*4, np.float32); IML.pixels.foreach_get(lj); dds(lj.reshape(h_, w_, 4)[::-1, :, :3]*255, SAI+'/sala_8.dds'); corta(8, claros(resto, 'loja')+[vert(o, luz) for o, luz in quadros])
# what's sold, so many together: x right, z to the one who looks; the row behind is there first, so that the last ones go from it... to it
pil = []
for item, n_ in enumerate(PROD[:13]):
    cheio, k = (6, 3) if n_ == 'sanduiche' else (10, 5); p_ = LARG[n_].max()+.008; q_ = LARG[n_].min()+.01 if n_ in ('batata', 'chocolate', 'cigarro') else p_
    if n_ == 'cigarro': p_ = .0615
    for conta in range(cheio+1):
        V, I = [], []; rnd.seed(item)
        for u in range(max(1, conta)):
            o = bpy.data.objects.new('p', PM[n_ if u >= k or conta <= k else n_+'_']); x, z = (0, 0) if conta == 0 else (((u % k)-(k-1)/2)*p_, -q_ if u < k else 0); o.matrix_world = Matrix.Translation((x, -z, 0))@Matrix.Rotation(math.radians(rnd.uniform(-4, 4) if conta else 0), 4, 'Z'); m = o.data; m.calc_normals_split(); alto = ALT[n_]
            # (lit from ahead and above, darker at its foot and behind)
            cor = [(.62+.40*max(0, -l.normal.y)+.16*max(0, l.normal.z))*(.80+.25*m.vertices[l.vertex_index].co.z/alto)*(.74 if z < 0 and conta > k else 1) for l in m.loops]; vb, ix = vert(o, cor=cor); n = len(V); V += vb; I += [i+n for i in ix]; bpy.data.objects.remove(o)
        assert len(V) < 65000; pil.append((item*16+conta, V, I))
dds(atlas, SAI+'/pilhas.dds')
# the yard outside, on a half round 9.5 m by 7 (before the pumps, or they would lie bent on the ground) and the ground up to it, each point with what `fora.py` saw through it from
# its middle: pictures 6 and 7 by day (its left and right half, looking out), 8 and 9 by night (now `shop_room.rs`'s OUTSIDE_FROM on: each station's by day, then by night)
FC = (0, 1.65, HZ-2); FA, FB, FT = math.radians(85), math.radians(-42), math.radians(43)
def longe(a):   # how far from the middle the half round is, that way
    s, c = math.sin(a)/9.5, math.cos(a)/7; k = (FC[2]-HZ)/7; A, B, C = s*s+c*c, 2*c*k, k*k-1; return (-B+math.sqrt(B*B-4*A*C))/(2*A)
def patio(lado, chao=1.66, na=72, nr=24, ne=20):   # `chao`: how far under the eyes its ground is, for the posts to stand on their own shadows (just under the shop's floor)
    P, I = [], []
    for i in range(na+1):
        a = FA*(i/na-(1 if lado else 0)); r1 = longe(a); r0 = min(r1*.98, 1.9/max(math.cos(a), .05)); s, c = math.sin(a), math.cos(a)
        for j in range(nr): r = r0*(r1/r0)**(j/nr); P.append((a, r*s, -1.7, r*c))
        e0 = math.atan2(-1.7, r1)
        for j in range(ne+1): e = e0+(FT-.004-e0)*j/ne; P.append((a, r1*s, r1*math.tan(e), r1*c))
    n = nr+ne+1; V = []
    for a, x, y, z in P:
        el = math.atan2(y, math.hypot(x, z)); u = .5-a/(2*FA); u = u*2-lado; m = math.sqrt(x*x+y*y+z*z)
        if y == -1.7: x, y, z = (q*chao/1.7 for q in (x, y, z))
        V.append(struct.pack('<6f4B2f', x+FC[0], y+FC[1], z+FC[2], -x/m, -y/m, -z/m, 128, 128, 128, 255, min(.9995, max(.0005, u)), min(.9995, max(.0005, (FT-el)/(FT-FB)))))
    for i in range(na):
        for j in range(n-1):
            q = [i*n+j, i*n+j+1, (i+1)*n+j+1, (i+1)*n+j]; p0, p1, p2 = (np.array(P[k][1:]) for k in q[:3]); fr = np.dot(np.cross(p1-p0, p2-p0), -p0) > 0
            for t in ((0, 1, 2), (0, 2, 3)): t = [q[k] for k in t]; I += [t[0], t[2], t[1]] if fr else t
    # the yellow posts before the glass stand there themselves (a picture of them so near slides as one moves), their colours in the picture's corner nothing else uses
    fora = 1/64 if lado == 0 else 1-1/64
    for x in ((3.2, 4.8, 6.4) if lado == 0 else (-3.2, -4.8, -6.4)):
        for r, y0, y1, cor, tampa in ((.055, -.06, .85, 1-1/32, 1), (.057, .73, .83, 1-3/32, 0)):
            b = len(V); luz = lambda nx, ny, nz: int(128*min(1.25, .60+.55*max(0, .35*nx+.60*ny-.72*nz)))
            for i in range(14):
                a = i/14*2*math.pi; nx, nz = math.cos(a), math.sin(a)
                for y in (y0, y1): q = int(luz(nx, 0, nz)*(.55 if y < 0 else 1)); V.append(struct.pack('<6f4B2f', x+r*nx, y, HZ+1.3+r*nz, nx, 0, nz, q, q, q, 255, fora, cor))
            for i in range(14): p0, p3, p1, p2 = b+2*i, b+2*i+1, b+(2*i+2) % 28, b+(2*i+3) % 28; I += [p0, p2, p3, p0, p1, p2]
            if tampa:
                b = len(V); q = luz(0, 1, 0); V += [struct.pack('<6f4B2f', x+r*c, y1, HZ+1.3+r*s, 0, 1, 0, q, q, q, 255, fora, cor) for c, s in [(0, 0)]+[(math.cos(i/7*math.pi), math.sin(i/7*math.pi)) for i in range(14)]]
                for i in range(14): I += [b, b+1+i, b+1+(i+1) % 14]
    return V, I
for k, nome in enumerate('%d_%s' % (p, q) for p in range(4) for q in ('dia', 'noite')):
    im = bpy.data.images.load(SAI+'/fora_%s.png' % nome); im.colorspace_settings.name = 'Non-Color'; w_, h_ = im.size; q = np.empty(w_*h_*4, np.float32); im.pixels.foreach_get(q); q = q.reshape(h_, w_, 4)[::-1, :, :3]*255; assert w_ == 2*h_
    # (the half to the right looking out is to -x)
    if LADO_T < 2048: q = q[::16, ::16]; h_ //= 16
    q = q.copy(); f_ = .35 if nome.endswith('noite') else 1; c_ = h_//16
    for i_, cor in enumerate(((214, 158, 20), (34, 34, 36))):   # (the posts' yellow and black, `patio`)
        for x_ in (slice(0, c_), slice(-c_, None)): q[h_-(i_+1)*c_:h_-i_*c_, x_] = [v*f_ for v in cor]
    for lado in (0, 1): dds(q[:, lado*h_:(lado+1)*h_], SAI+'/sala_%d.dds' % (20+2*k+lado)); saida.append((20+2*k+lado, *patio(lado, 1.69 if k//2 in (1, 3) else 1.66)))
def guarda(saida, f):
  b = struct.pack('<4sI', b'SAL1', len(saida))
  for tex, V, I in saida: b += struct.pack('<III', tex, len(V), len(I))+b''.join(V)+struct.pack('<%dH' % len(I), *I)+(b'\0\0' if len(I) % 2 else b'')
  open(SAI+'/'+f, 'wb').write(b); print('Q feito partes', f, len(saida), 'dentro', sum(t < 20 for t, _, _ in saida), 'vertices', sum(len(v) for _, v, _ in saida), 'tri', sum(len(i)//3 for _, _, i in saida), 'bytes', len(b))
guarda(pil, 'pilhas.bin'); guarda(saida, 'sala.bin')
