# The last part of `hotel.py`: its light baked into its pictures and it all written as the mod keeps it (`setup/src/hotel.rs`),
# as `interior_assa.py` does, whose tools it uses: `hotel.bin` ("SAL1": each part's picture, vertices, indices) and
# `hotel_<n>.dds`. The parts' numbers: 0 to 8 stand still, 9 is the door of one's room, its hinge at the origin.
A_ = open(LOJA+'interior_assa.py', encoding='utf-8').read().replace("__file__", "LOJA+'x'")
exec(A_[A_.index('LADO_T = '):A_.index('# the floor by itself')])
exec(A_[A_.index('# the pictures without their grain'):A_.index('saida = []')])
exec(A_[A_.index('def guarda('):A_.index("guarda(pil")])
for o in [o for v in partes.values() for o in v if o.get('fora')]:   # what lets the day in isn't kept: seen, it would hide the yard
    d = bpy.data.lights.new('d', 'AREA'); c = [o.matrix_world@Vector(b) for b in o.bound_box]; x0, x1, z0, z1 = (f(getattr(p, e) for p in c) for e, f in (('x', min), ('x', max), ('z', min), ('z', max)))
    d.shape = 'RECTANGLE'; d.size = x1-x0; d.size_y = z1-z0; d.energy = 14*(x1-x0)*(z1-z0); d.color = (.92, .96, 1); y = sum(p.y for p in c)/8; q = bpy.data.objects.new('d', d); sc.collection.objects.link(q); s = 1 if y > 0 else -1
    q.location = ((x0+x1)/2, y-s*.02, (z0+z1)/2); q.rotation_euler = (math.radians(-90*s), 0, 0)
    print('Q janela', [round(v, 2) for v in q.location], 'para', [round(v, 2) for v in (q.rotation_euler.to_matrix()@Vector((0, 0, -1)))])
    for v in partes.values():
        if o in v: v.remove(o)
    bpy.data.objects.remove(o)
def lado(v, f): a = [o for o in v if f(o)]; return a, [o for o in v if o not in a]
meio = lambda o: o.matrix_world@(sum((Vector(b) for b in o.bound_box), Vector())/8)
cama, resto = lado(partes['qmoveis'], lambda o: meio(o).x < 3.8 and meio(o).y < 5.2)
grupos = [partes['piso'], partes['saguao'], partes['moveis'], partes['corredor'], partes['quarto'], cama, resto, partes['banho'], partes['coisas'], partes['porta']]; mapa = []; soeste = os.environ.get('PARTES')
for k, g in enumerate(grupos):
    if g is partes['coisas']:
        for q in g:
            while len(q.data.uv_layers) > 1: q.data.uv_layers.remove(q.data.uv_layers[1])
            (q.data.uv_layers[0] if q.data.uv_layers else q.data.uv_layers.new()).name = 'sua'
            for m in q.data.materials:
                for n in m.node_tree.nodes:
                    if n.type == 'UVMAP': n.uv_map = 'sua'
    else:   # the framed pictures' own places by one name
        for q in g:
            if q.type == 'MESH' and q.data.uv_layers and q.data.uv_layers[0].name == 'u': q.data.uv_layers[0].name = 'sua'
    o = junta(g); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT')
    for m in o.data.materials:   # (what goes by an image with no place said goes by its own, not by the new one)
        nt_ = m.node_tree
        for n in list(nt_.nodes):
            if n.type == 'TEX_IMAGE' and n.projection == 'FLAT' and not n.inputs[0].links and o.data.uv_layers.get('sua'): u = nt_.nodes.new('ShaderNodeUVMap'); u.uv_map = 'sua'; nt_.links.new(u.outputs[0], n.inputs[0])
    u_ = o.data.uv_layers.get('u') or o.data.uv_layers.new(name='u'); o.data.uv_layers.active = o.data.uv_layers['u']
    bpy.ops.uv.smart_project(angle_limit=math.radians(60 if k in (2, 5, 6, 8) else 50), island_margin=.0015); bpy.ops.object.mode_set(mode='OBJECT')
    if k == 0:
        for p in o.data.polygons:
            for li, vi in zip(p.loop_indices, p.vertices): c = o.data.vertices[vi].co; o.data.uv_layers['u'].data[li].uv = (.002+.996*(c.x+HX)/(2*HX), .002+.996*(c.y+HZ)/(HZ-Z0))
    im = bpy.data.images.new('b%d' % k, LADO_T, LADO_T, float_buffer=True); im.colorspace_settings.name = 'Non-Color'
    for m in o.data.materials: tx = m.node_tree.nodes.new('ShaderNodeTexImage'); tx.image = im; m.node_tree.nodes.active = tx
    b = sc.render.bake; b.use_selected_to_active = False; b.margin = 4; b.use_pass_direct = b.use_pass_indirect = b.use_pass_diffuse = b.use_pass_emit = True; b.use_pass_glossy = False; b.use_pass_transmission = False
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o; bpy.ops.object.bake(type='COMBINED'); print('Q assado', k, len(o.data.polygons), flush=True)
    for m in o.data.materials: m.node_tree.nodes.remove(m.node_tree.nodes.active)
    mapa.append((o, im))
saida = []
for k, (o, im) in enumerate(mapa):
    px = tom(limpa(im)*1.15*float(os.environ.get('EXPO', 1)))*255; dds(px, SAI+'/hotel_%d.dds' % k)
    if k == 9: o.data.transform(Matrix.Translation((-HGX, HGZ, 0)))
    vb, ix = vert(o); print('Q parte', k, len(vb), len(ix)//3); assert len(vb) < 65000; saida.append((k, vb, ix))
guarda(saida, 'hotel.bin')
