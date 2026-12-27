# the hood's and the cuffs' other side, in black, so no light shows through where they stand open -- <blend ...>
import bpy,sys,bmesh,numpy as np
for f in sys.argv[sys.argv.index('--')+1:]:
    bpy.ops.wm.open_mainfile(filepath=f); o=bpy.data.objects['base']; m=o.data
    if o.get('avesso'): print('Q ja feito',f); continue
    m.use_auto_smooth=True; m.calc_normals_split(); nomes=[x.name for x in m.materials]; ic,idt=nomes.index('moletom_capuz'),nomes.index('moletom_detalhes')
    uvn=m.uv_layers.active.name; FN=[{m.loops[l].vertex_index:np.array(m.loops[l].normal) for l in p.loop_indices} for p in m.polygons]
    bm=bmesh.new(); bm.from_mesh(m); bm.faces.ensure_lookup_table(); uv=bm.loops.layers.uv[uvn]; mw=o.matrix_world; dl=bm.verts.layers.deform.verify()
    # the cuffs: the details' pieces of 576 faces off the middle
    alvo=[f_ for f_ in bm.faces if f_.material_index==ic]; vis=set(); det=[f_ for f_ in bm.faces if f_.material_index==idt]
    pts={}; key=lambda v:tuple(round(x,4) for x in v.co)
    for f_ in det:
        for v in f_.verts: pts.setdefault(key(v),[]).append(f_)
    for f_ in det:
        if f_ in vis: continue
        pilha=[f_]; vis.add(f_); g=[]
        while pilha:
            q=pilha.pop(); g.append(q)
            for v in q.verts:
                for h in pts[key(v)]:
                    if h not in vis: vis.add(h); pilha.append(h)
        if len(g)==576:
            xs=[v.co.x for q in g for v in q.verts]
            if max(xs)-min(xs)<.2: alvo+=g; print('Q punho')
    n0=len(bm.faces); novo={}; fonte=[]
    for f_ in alvo:
        vs=[]
        for v in f_.verts:
            if v.index not in novo:
                w=bm.verts.new(v.co); w.copy_from(v); novo[v.index]=w
            vs.append(novo[v.index])
        q=bm.faces.new(vs[::-1]); q.copy_from(f_); q.smooth=True; fonte.append(f_.index)
        for l in q.loops: l[uv].uv=(.18125,.9219)
    inv={}; bm.verts.index_update(); 
    for k,w in novo.items(): inv[w.index]=k
    bm.to_mesh(m); bm.free(); m.update(); N=np.zeros((len(m.loops),3))
    for p in m.polygons:
        for l in p.loop_indices:
            v=m.loops[l].vertex_index; N[l]=FN[p.index][v] if p.index<n0 else -FN[fonte[p.index-n0]][inv[v]]
    m.normals_split_custom_set(N.tolist()); m.calc_normals_split(); d=np.array([l.normal[:] for l in m.loops]); e=np.degrees(np.arccos(np.clip((d*N).sum(1),-1,1)))
    print('Q',f.split('/')[-1],'faces novas',len(fonte),'luz fora >3',int((e>3).sum()),'sem osso',sum(1 for v in m.vertices if not v.groups)); o['avesso']=1; bpy.ops.wm.save_mainfile(filepath=f)
