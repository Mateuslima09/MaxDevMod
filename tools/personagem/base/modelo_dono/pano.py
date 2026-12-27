# The shirt as one cloth (exec'd by jogo1): body and sleeves are cut where they cross with the arms opened and sewn there, point
# to point. The points keep the place they had with the arms down, so standing still nothing changes.
def pano(o,C,abre=55):
    import collections
    m=o.data; m.use_auto_smooth=False
    if m.has_custom_normals: bpy.context.view_layer.objects.active=o; bpy.ops.mesh.customdata_custom_splitnormals_clear()
    n=len(m.vertices); pai=list(range(n))
    def raiz(i):
        while pai[i]!=i: pai[i]=pai[pai[i]]; i=pai[i]
        return i
    for e in m.edges: pai[raiz(e.vertices[0])]=raiz(e.vertices[1])
    g_=[raiz(i) for i in range(n)]; gr=[k for k,_ in collections.Counter(g_).most_common(3)]; med={k:np.mean([m.vertices[i].co.x for i in range(n) if g_[i]==k]) for k in gr}; nomes=['corpo' if abs(med[k])<.05 else 'Left' if med[k]>0 else 'Right' for k in gr]; assert sorted(nomes)==['Left','Right','corpo'],nomes
    tampa=len(m.materials); partes={}; als={'corpo':{},'Left':{},'Right':{}}; sv=lambda v,a,b:(lambda t:t*t*(3-2*t))(min(1,max(0,(v-a)/(b-a))))
    def rot(s,l): return Matrix.Translation(C[l+'Arm'])@Matrix.Rotation(math.radians(-abre*s),4,'Y')@Matrix.Translation(-C[l+'Arm'])
    for k,nm in list(zip(gr,nomes))+[(None,'resto')]:
        q=o.copy(); q.data=m.copy(); q.name='p_'+nm; sc.collection.objects.link(q); bm=bmesh.new(); bm.from_mesh(q.data); bm.verts.ensure_lookup_table(); fora=[bm.verts[i] for i in range(n) if (g_[i]!=k if k is not None else g_[i] in gr)]; bmesh.ops.delete(bm,geom=fora,context='VERTS')
        if k is not None:
            rx,ry,rz,la,ra=[bm.verts.layers.float.new(x) for x in ('rx','ry','rz','al_Left','al_Right')]
            for v in bm.verts:
                c=v.co; v[rx],v[ry],v[rz]=c
                for s,l,y in ((1,'Left',la),(-1,'Right',ra)):
                    jt=C[l+'Arm']; alto=sv(c.z,jt.z-.01,jt.z+.035)
                    if nm=='corpo': v[y]=.5*sv(c.z,1.385,1.475)*(sv(c.x*s,.10,.20)*(1-alto)+alto*sv(c.x*s,abs(jt.x)-.02,abs(jt.x)+.06))
                    elif nm==l: u=(C[l+'ForeArm']-C[l+'Arm']).normalized(); k_=(c-C[l+'Arm'])@u; v[y]=(.45+.55*sv(k_,-.05,.07))*(1-alto)+alto*(.15+.85*sv(k_,-.05,.10))
            for v in bm.verts: als[nm][tuple(round(x,6) for x in v.co)]=(v[la],v[ra])
            if nm!='corpo': bm.transform(rot(1 if nm=='Left' else -1,nm))
            uvl=bm.loops.layers.uv.active; visto=set(); nl=0
            for e in [e for e in bm.edges if e.is_boundary]:
                if e in visto: continue
                laco=[]; fila=[e]
                while fila:
                    x=fila.pop()
                    if x in visto: continue
                    visto.add(x); laco.append(x); fila+=[y for v in x.verts for y in v.link_edges if y.is_boundary and y not in visto]
                vs={v for x in laco for v in x.verts}; me=bm.verts.new(sum((v.co for v in vs),Vector())/len(vs)); me[rx],me[ry],me[rz]=me.co
                for x in laco: l_=x.link_loops[0]; f=bm.faces.new((l_.link_loop_next.vert,l_.vert,me)); f.material_index=tampa
                nl+=1
            bm.normal_update()
            vol=bm.calc_volume(signed=True); print('J pano',nm,'pontos',len(bm.verts),'tampas',nl,'volume',round(vol,4))
            if vol<0: bmesh.ops.reverse_faces(bm,faces=bm.faces[:])
        bm.to_mesh(q.data); bm.free(); partes[nm]=q
    for q in partes.values(): q.data.materials.append(bpy.data.materials.get('tampa') or bpy.data.materials.new('tampa'))
    base=partes['corpo']; bpy.context.view_layer.update()
    for l in ('Left','Right'):
        b=base.modifiers.new('u','BOOLEAN'); b.operation='UNION'; b.solver='EXACT'; b.object=partes[l]; b.use_hole_tolerant=True
        bpy.context.view_layer.update(); me=bpy.data.meshes.new_from_object(base.evaluated_get(bpy.context.evaluated_depsgraph_get())); base.modifiers.clear(); base.data=me
    bm=bmesh.new(); bm.from_mesh(base.data); bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index>=tampa],context='FACES'); bmesh.ops.delete(bm,geom=[v for v in bm.verts if not v.link_faces],context='VERTS')
    L=bm.verts.layers.float; [L.new(x+'_') for x in ('rx','ry','rz','al_Left','al_Right')]; rx,ry,rz,la,ra=[L[x+'_'] for x in ('rx','ry','rz','al_Left','al_Right')]
    # a point made by the cut has no old place of its own: it goes half way between where the body and the sleeve had it
    inv={1:rot(1,'Left').inverted(),-1:rot(-1,'Right').inverted()}; novos=[]
    corpo=partes['corpo']; velho={}
    kd=__import__('mathutils').kdtree; K=kd.KDTree(n*2); cod=[]
    for nm in ('corpo','Left','Right'):
        src=[v for v in m.vertices if g_[v.index]==gr[nomes.index(nm)]]
        for v in src: K.insert(v.co if nm=='corpo' else rot(1 if nm=='Left' else -1,nm)@v.co,len(cod)); cod.append((tuple(v.co),als[nm][tuple(round(x,6) for x in v.co)]))
    K.balance(); dl=bm.verts.layers.deform.active; quem=[v.index for nm in ('corpo','Left','Right') for v in m.vertices if g_[v.index]==gr[nomes.index(nm)]]
    nc=sum(1 for k in g_ if k==gr[nomes.index('corpo')]); lado=set()
    for v in bm.verts:
        co,i,d=K.find(v.co)
        if d<2e-5 and i<nc: lado.add(v)
        v[dl].clear()
        if d<2e-5:
            (v[rx],v[ry],v[rz]),(v[la],v[ra])=cod[i]
            for q in m.vertices[quem[i]].groups: v[dl][q.group]=q.weight
        else:
            for _,j,_ in K.find_n(v.co,3):
                for q in m.vertices[quem[j]].groups: v[dl][q.group]=v[dl].get(q.group,0)+q.weight/3
            s=1 if v.co.x>0 else -1; q=(v.co+inv[s]@v.co)/2; v[rx],v[ry],v[rz]=q; novos.append(v); v[la],v[ra]=(.3,0) if s>0 else (0,.3)
    print('J pano costura',len(novos),'pontos; borda',sum(e.is_boundary for e in bm.edges),'nao-variedade',sum(len(e.link_faces)>2 for e in bm.edges))
    perto=set(novos)
    for _ in range(5): perto|={e.other_vert(v) for v in perto for e in v.link_edges}
    for _ in range(14):
        for y in (la,ra):
            nv={v:v[y]*.5+.5*sum(e.other_vert(v)[y] for e in v.link_edges)/len(v.link_edges) for v in perto if v.link_edges}
            for v,x in nv.items(): v[y]=x
    # the side of the body stays with the trunk: only the last few centimetres under the armhole go a little with the arm
    for v in lado:
        k=sv(v[rz],1.345,1.445); v[la]*=k; v[ra]*=k
    # the side hidden behind the arm bulged out: brought in to the line between the waist and the armhole
    for s_ in (1,-1):
        larg=lambda z,d=.02:max([v[rx]*s_ for v in lado if abs(v[rz]-z)<d and abs(v[ry])<.12]+[0]); a0,a1=larg(1.16),larg(1.43); print('J pano lateral',s_,[(round(z,2),round(larg(z),3)) for z in np.arange(1.10,1.47,.04)])
        for v in lado:
            z=v[rz]
            if 1.16<z<1.45 and v[rx]*s_>0:
                li=min(a0,.168)+(min(a1,.182)-min(a0,.168))*(z-1.16)/.27; e_=v[rx]*s_-li; k=sv(z,1.16,1.22)
                if e_>0: v[rx]=s_*(li+e_*(1-.75*k))
    for v in bm.verts: v.co=(v[rx],v[ry],v[rz])
    costura=[v for v in novos]
    # the seam and its first neighbours are eased, with the arms down
    j1=set(novos)
    for _ in range(3): j1|={e.other_vert(v) for v in j1 for e in v.link_edges}
    j0=set(novos)|{e.other_vert(v) for v in novos for e in v.link_edges}
    for it in range(24):
        nv={v:v.co*.5+sum((e.other_vert(v).co for e in v.link_edges),Vector())/len(v.link_edges)*.5 for v in (j0 if it%3 else j1) if not any(e.is_boundary for e in v.link_edges)}
        for v,x in nv.items(): v.co=x
    global COSTURA; COSTURA=[tuple(v.co) for v in costura]
    bmesh.ops.remove_doubles(bm,verts=novos,dist=.004); bmesh.ops.triangulate(bm,faces=[f for f in bm.faces if len(f.verts)>4]); al=[(v[la],v[ra]) for v in bm.verts]; print('J pano al manga',[round(float(np.mean([a[i] for v,a in zip(bm.verts,al) if v.co.x*s_>.22 and v.co.z<1.2])),2) for i,s_ in ((0,1),(1,-1))]); bm.to_mesh(base.data); bm.free(); base.data.update()
    # bones of each point: the arm's share is the one worked out above
    nb={x.index:x.name for x in base.vertex_groups}; braco=lambda k,l:k.startswith(l) and any(x in k for x in ('Arm','Hand')); ossos=set(C); novo=[]
    for v in base.data.vertices:
        w={nb[q.group]:q.weight for q in v.groups if nb[q.group] in ossos and q.weight>0}; e=0 if v.co.x>0 else 1; l=('Left','Right')[e]; a=min(1,al[v.index][e]); qa={k:q for k,q in w.items() if braco(k,l)}; qb={k:q for k,q in w.items() if not braco(k,'Left') and not braco(k,'Right')}
        if a<.5 and abs(v.co.x)>.09:   # the shoulder bone lifts the top only, never the side under the arm
            k=sv(v.co.z,1.37,1.50); o_=qb.pop(l+'Shoulder',0); qb[l+'Shoulder']=o_*k; qb['Spine2']=qb.get('Spine2',0)+o_*(1-k)
        if sum(qa.values())<1e-3: qa={l+'Arm':1.}
        if sum(qb.values())<.05: qb={l+'Shoulder':.6,'Spine2':.4}
        sa,sb=sum(qa.values()),sum(qb.values()); u={k:q/sa*a for k,q in qa.items()}
        for k,q in qb.items(): u[k]=u.get(k,0)+q/sb*(1-a)
        novo.append({k:q for k,q in u.items() if q>.002})
    base.vertex_groups.clear(); gs={}
    for i,u in enumerate(novo):
        for k,q in u.items():
            if k not in gs: gs[k]=base.vertex_groups.new(name=k)
            gs[k].add([i],q,'REPLACE')
    r=partes['resto']
    # collar and yoke pieces lie on the body's cloth and move exactly as it does
    kb=kd.KDTree(len(base.data.vertices)); [kb.insert(v.co,v.index) for v in base.data.vertices]; kb.balance(); nb={g.index:g.name for g in base.vertex_groups}
    for v in r.data.vertices:
        fica=sv(.095-abs(v.co.x),0,.045) if v.co.z>1.60 else 0   # near the neck it keeps its own, easing into the cloth's
        if fica>.999: continue
        meu={r.vertex_groups[g.group].name:g.weight for g in v.groups}; tm=sum(meu.values()) or 1
        ac={}; pt=0
        for _,i,d in kb.find_n(v.co,4):
            p=1/(d+.002); pt+=p
            for g in base.data.vertices[i].groups: ac[nb[g.group]]=ac.get(nb[g.group],0)+g.weight*p
        for g in r.vertex_groups: g.remove([v.index])
        ac={k:x/pt*(1-fica)+meu.get(k,0)/tm*fica for k,x in list(ac.items())+[(k,0) for k in meu if k not in ac]}; pt=1
        for k,x in ac.items():
            if x/pt>.001: (r.vertex_groups.get(k) or r.vertex_groups.new(name=k)).add([v.index],x/pt,'REPLACE')
    for x in bpy.context.view_layer.objects: x.select_set(False)
    base.select_set(True); r.select_set(True); bpy.context.view_layer.objects.active=base; bpy.ops.object.join()
    for l in ('Left','Right'): bpy.data.objects.remove(partes[l])
    nome=o.name; bpy.data.objects.remove(o); base.name=nome; base.data.materials.pop(index=tampa) if len(base.data.materials)>tampa else None
    while len(base.data.materials)>tampa: base.data.materials.pop(index=tampa)
    for p in base.data.polygons: p.use_smooth=True
    base.modifiers.clear(); ng={g.index:g.name for g in base.vertex_groups}; ac={}
    for v in base.data.vertices:
        if v.co.x>.22 and v.co.z<1.15:
            for g in v.groups: ac[ng[g.group]]=round(ac.get(ng[g.group],0)+g.weight,1)
    print('J pano pesos no punho',ac); print('J pano pronto tri',sum(len(p.vertices)-2 for p in base.data.polygons)); return base

def pinta_costura(o,raio=.045):   # the cloth beside the seam under the arm had the dark of the old hidden pieces: takes the shirt's colour
    import mathutils.kdtree
    m=o.data; im=[n.image for n in m.materials[0].node_tree.nodes if n.type=='TEX_IMAGE' and n.image][0]; w,h=im.size; p=np.empty(w*h*4,np.float32); im.pixels.foreach_get(p); p=p.reshape(h,w,4); A=np.zeros((h,w),np.float32); uv=m.uv_layers.active.data; kd=mathutils.kdtree.KDTree(len(COSTURA)); [kd.insert(c,i) for i,c in enumerate(COSTURA)]; kd.balance(); peso=[]
    for v in m.vertices: d=kd.find(v.co)[2]; k=lambda t:max(0,min(1,t)); peso.append(k(1.25-d/raio)*k((1.505-v.co.z)/.04)*k(abs(v.co.x)*20-1.6))
    m.calc_loop_triangles()
    for t in m.loop_triangles:
        q=[peso[i] for i in t.vertices]
        if max(q)<.02 or m.polygons[t.polygon_index].material_index: continue
        a=np.array([uv[l].uv[:] for l in t.loops])*[w,h]; x0,y0=np.floor(a.min(0)).astype(int)-1; x1,y1=np.ceil(a.max(0)).astype(int)+2; X,Y=np.meshgrid(np.arange(x0,x1)+.5,np.arange(y0,y1)+.5); d=(a[1,0]-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(a[1,1]-a[0,1])
        if abs(d)<1e-9 or X.size>400000: continue
        u=((X-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(Y-a[0,1]))/d; v=((a[1,0]-a[0,0])*(Y-a[0,1])-(X-a[0,0])*(a[1,1]-a[0,1]))/d; e=2.5*max(abs(a.max(0)-a.min(0)).max(),1)**-1; k=(u>-e)&(v>-e)&(u+v<1+e); yy=np.clip(Y[k].astype(int),0,h-1); xx=np.clip(X[k].astype(int),0,w-1); A[yy,xx]=np.maximum(A[yy,xx],(q[0]*(1-u-v)+q[1]*u+q[2]*v)[k].clip(0,1))
    c=p[...,:3]; bom=(c[...,2]-c[...,0]>.06)&(c.mean(-1)>.5); alvo=np.median(c[bom],0); g=c.copy()
    for _ in range(3): g=(g+np.roll(g,2,0)+np.roll(g,-2,0)+np.roll(g,2,1)+np.roll(g,-2,1))/5
    det=np.clip(c-g,-.035,.035); a=(A**.7*.9)[...,None]; c[:]=c*(1-a)+(alvo*.97+det)*a; im.pixels.foreach_set(p.ravel()); im.update(); im.pack(); print('J pano costura pintada',int((A>0).sum()),alvo.round(2))
