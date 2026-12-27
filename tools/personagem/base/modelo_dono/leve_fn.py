# Lighter copies for the game: the body by regions, then each piece; shading comes from the detailed version.
import bpy,sys,os,glob,shutil,numpy as np
S=sys.argv[-1]; L=S+'/leve'; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]
tri=lambda m:sum(len(p.vertices)-2 for p in m.polygons)
def ativa(o):
    for x in bpy.context.view_layer.objects: x.select_set(False)
    o.select_set(True); bpy.context.view_layer.objects.active=o
def emendas(m):   # points where the picture has a seam: a collapse across one paints the face with another part of the picture
    uv=np.empty(len(m.loops)*2,np.float32); m.uv_layers.active.data.foreach_get('uv',uv); uv=uv.reshape(-1,2); lo=np.full((len(m.vertices),2),9.0); hi=np.full((len(m.vertices),2),-9.0); vi=np.empty(len(m.loops),np.int32); m.loops.foreach_get('vertex_index',vi)
    np.minimum.at(lo,vi,uv); np.maximum.at(hi,vi,uv); return (hi-lo).max(1)>.002
def confere(nome,o,alta):   # how many faces show a wrong part of the picture
    from mathutils.bvhtree import BVHTree
    from mathutils.geometry import barycentric_transform as bt
    a=alta.data; a.calc_loop_triangles(); T=[t.vertices[:] for t in a.loop_triangles]; TL=[t.loops[:] for t in a.loop_triangles]; V=[v.co.copy() for v in a.vertices]; U=a.uv_layers.active.data; bv=BVHTree.FromPolygons(V,T); m=o.data; W=m.uv_layers.active.data; ruim=0; area=0
    for p in m.polygons:
        q=[m.vertices[i].co for i in p.vertices]; w=[W[l].uv for l in p.loop_indices]; pior=0
        for c in ((.34,.33,.33),(.6,.2,.2),(.2,.6,.2),(.2,.2,.6)):
            x=q[0]*c[0]+q[1]*c[1]+q[2]*c[2]; u=w[0]*c[0]+w[1]*c[1]+w[2]*c[2]; melhor=9
            for co,no,i,d in bv.find_nearest_range(x,.006) or [bv.find_nearest(x)]:
                e=bt(co,*[V[j] for j in T[i]],*[U[j].uv.to_3d() for j in TL[i]]); melhor=min(melhor,(e.to_2d()-u).length)
            pior=max(pior,melhor)
        if pior>.012: ruim+=1; area+=p.area
    print('V   textura fora do lugar em',nome,':',ruim,'de',len(m.polygons),'area cm2',round(area*1e4,1))
def acaba(o,alta):   # soft shading from the detailed one; at most 4 bones a point
    m=o.data; m.polygons.foreach_set('use_smooth',[True]*len(m.polygons)); m.use_auto_smooth=True; m.auto_smooth_angle=alta.data.auto_smooth_angle if alta.data.use_auto_smooth else 3.1416
    fonte=alta   # the light follows the cloth outside, never its turned-in hem (dark and light specks along the edge)
    if '_dobra' in alta.vertex_groups:
        import bmesh
        k=alta.vertex_groups['_dobra'].index; den={v.index for v in alta.data.vertices if any(q.group==k for q in v.groups)}
        fonte=alta.copy(); fonte.data=alta.data.copy(); bpy.context.scene.collection.objects.link(fonte); fonte.modifiers.clear(); bm=bmesh.new(); bm.from_mesh(fonte.data); bm.verts.ensure_lookup_table(); bmesh.ops.delete(bm,geom=[bm.verts[i] for i in den],context='VERTS'); bm.to_mesh(fonte.data); bm.free()
    d=o.modifiers.new('n','DATA_TRANSFER'); d.object=fonte; d.use_loop_data=True; d.data_types_loops={'CUSTOM_NORMAL'}; d.loop_mapping='POLYINTERP_NEAREST'; ativa(o); bpy.ops.object.modifier_move_to_index(modifier='n',index=0); bpy.ops.object.modifier_apply(modifier='n')
    if fonte is not alta: bpy.data.objects.remove(fonte)
    m.calc_normals_split(); no=np.empty(len(m.loops)*3,np.float32); m.loops.foreach_get('normal',no); no=no.reshape(-1,3)   # near a turned hem the inside answers: there the face's own direction counts
    for p in m.polygons:
        for l in p.loop_indices:
            if float(np.dot(no[l],p.normal))<.35: no[l]=p.normal
    m.normals_split_custom_set([tuple(x) for x in no])
    for v in m.vertices:
        g=sorted(((q.weight,q.group) for q in v.groups if o.vertex_groups[q.group].name!='_dobra'),reverse=True); s=sum(w for w,_ in g[:4]) or 1
        for w,i in g[4:]: o.vertex_groups[i].remove([v.index])
        for w,i in g[:4]: o.vertex_groups[i].add([v.index],w/s,'REPLACE')
def copia(o):
    a=o.copy(); a.data=o.data.copy(); a.name=o.name+'_alta'; bpy.context.scene.collection.objects.link(a); a.modifiers.clear(); return a
def reduz(o,sel,alvo,peso=None):
    # only the points inside the region may go; its border stays, so nothing opens. peso (0..1): how freely a point may go
    m=o.data; ativa(o); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.quads_convert_to_tris(); bpy.ops.object.mode_set(mode='OBJECT')
    P=np.array([v.co[:] for v in m.vertices]); T=np.array([p.vertices[:] for p in m.polygons]); d=sel(P[T].mean(1)) if callable(sel) else np.ones(len(T),bool); fo=np.zeros(len(P),bool); fo[T[~d].ravel()]=True; w=np.where(fo|emendas(m),0,peso(P) if peso else 1.0)
    g=o.vertex_groups.new(name='_r')
    for i in np.where(w>0)[0]: g.add([int(i)],float(w[i]),'REPLACE')
    k=o.modifiers.new('d','DECIMATE'); k.ratio=min(1,(len(T)-d.sum()+alvo)/len(T)); k.vertex_group='_r'; k.vertex_group_factor=1.0; k.use_collapse_triangulate=True; bpy.ops.object.modifier_move_to_index(modifier='d',index=0); bpy.ops.object.modifier_apply(modifier='d'); o.vertex_groups.remove(o.vertex_groups['_r'])
def borda(o):   # hems keep more points
    m=o.data; c={}
    for p in m.polygons:
        for e in p.edge_keys: c[e]=c.get(e,0)+1
    q=np.array([m.vertices[i].co[:] for e,k in c.items() if k==1 for i in e])
    return lambda P:np.array([.35 if ((q-x)**2).sum(1).min()<.016**2 else .45 if abs(x[0])>.13 and x[2]>1.36 else .5 if x[1]<.02 and x[2]>1.18 else 1.0 for x in P])
if 'so' not in sys.argv:
    o=bpy.data.objects['corpo']; alta=copia(o)
    R={'cabeca':(4400,lambda c:c[:,2]>1.49),'mao':(2000,lambda c:np.abs(c[:,0])>.64),'pe':(1500,lambda c:c[:,2]<.10),'braco':(1000,lambda c:(np.abs(c[:,0])>.21)&(np.abs(c[:,0])<=.64)&(c[:,2]<=1.49)),'tronco':(1300,lambda c:(np.abs(c[:,0])<=.21)&(c[:,2]>.9)&(c[:,2]<=1.49)),'perna':(1000,lambda c:(c[:,2]>=.10)&(c[:,2]<=.9))}
    for n,(alvo,f) in R.items():
        st=lambda x,a,b:np.clip((x-a)/(b-a),0,1)
        def rosto(P): x=np.abs(P[:,0]); olho=np.hypot((x-.032)/.024,(P[:,2]-1.628)/.014)<1.25; boca=np.hypot(x/.033,(P[:,2]-1.556)/.016)<1.2; fr=P[:,1]<-.035; return np.where(fr&(olho|boca),.10,np.where(fr,.35,np.where((x>.071)&(P[:,2]>1.56),.40,np.where(P[:,2]<1.56,.45,1.0))))
        reduz(o,f,alvo,rosto if n=='cabeca' else (lambda P:np.where(P[:,1]<-.05,.45,.5)) if n=='pe' else None); print('V  ',n,tri(o.data))
    # with fewer points the scalp bulges here and there: under the hair it goes in a little, so it never shows through
    line=lambda y: np.interp(y,[-.10,-.078,-.062,-.047,-.034,-.024,-.010,.006,.030,.045,.075,.12],[1.698,1.697,1.692,1.676,1.655,1.622,1.622,1.644,1.638,1.590,1.560,1.553]); no=[v.normal.copy() for v in o.data.vertices]
    for v,q in zip(o.data.vertices,no):
        x,y,z=v.co
        if z>1.55 and not (abs(x)>.071 and -.016<y<.050 and z<1.662): v.co=v.co-q*float((.0052 if y>.03 else .0030)*st(z-line(y),.001,.012))
    acaba(o,alta); confere('corpo',o,alta); print('V corpo',tri(alta.data),'->',tri(o.data)); bpy.data.objects.remove(alta); bpy.ops.wm.save_as_mainfile(filepath=L+'/humano.blend',copy=True)
if 'corpo' in sys.argv: raise SystemExit
for n,alvo in dict(camiseta=5200,comprida=5800,cavada=3900,calca=4200,bermuda=1500,sapato=2900).items():
    if os.environ.get('SO') and n not in os.environ['SO'].split(','): continue   # only some pieces
    with bpy.data.libraries.load(S+'/pecas/'+n+'.blend') as (a,b): b.objects=[n]
    o=b.objects[0]; bpy.context.scene.collection.objects.link(o)
    for m in o.modifiers:
        if m.type=='ARMATURE': m.object=arm
    solta=lambda m:(lambda c:sum(1 for k in c.values() if k==1))(__import__('collections').Counter(e for p in m.polygons for e in p.edge_keys))
    a0=solta(o.data); n0=len(o.data.vertices); np_=o.data.get('n_pano')
    if np_:
        g_=o.vertex_groups.new(name='_dobra'); g_.add(list(range(int(np_),n0)),1.0,'REPLACE')
    ativa(o); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=.0002); bpy.ops.object.mode_set(mode='OBJECT')   # open seams are joined first, or they tear apart
    print('V  ',n,'bordas',a0,'->',solta(o.data),'pontos',n0,'->',len(o.data.vertices))
    alta=copia(o); reduz(o,None,alvo,borda(o) if n in ('camiseta','comprida','cavada') else None)
    if n in ('camiseta','comprida','cavada','calca','bermuda'): alta.modifiers.clear()
    if n in ('calca','bermuda'):   # the hips stay inside the shirt's hem
        no=[v.normal.copy() for v in o.data.vertices]
        for v,q in zip(o.data.vertices,no): v.co=v.co-q*float(.0045*np.clip((v.co.z-.80)/.07,0,1)+.0085*np.clip((v.co.z-.865)/.03,0,1)*(v.co.y>.02))
    if n in ('camiseta','comprida','cavada'):   # the hem follows the two legs evenly: split in the middle, it made a step when he ran
        Q=np.array([v.co[:] for v in o.data.vertices]); G=np.zeros((len(Q),len(o.vertex_groups)))
        for v in o.data.vertices:
            for q in v.groups: G[v.index,q.group]=q.weight
        '_dobra' in o.vertex_groups and G.__setitem__((slice(None),o.vertex_groups['_dobra'].index),0); ba=np.where((Q[:,2]<1.06)&(np.abs(Q[:,0])<.24))[0]; D_=(((Q[ba][:,None]-Q[ba][None])/np.array([.045,.045,.035]))**2).sum(2); K_=np.exp(-D_); K_/=K_.sum(1)[:,None]; H_=K_@(K_@G[ba])
        t=np.clip((1.05-Q[ba][:,2])/.08,0,1); t=(t*t*(3-2*t))[:,None]; G[ba]=G[ba]*(1-t)+H_*t
        for i in ba:
            for j in range(G.shape[1]):
                if o.vertex_groups[j].name=='_dobra': continue
                if G[i,j]>.002: o.vertex_groups[j].add([int(i)],float(G[i,j]),'REPLACE')
                else: o.vertex_groups[j].remove([int(i)])
    if n=='camiseta':   # a short sleeve hangs from the upper arm: with the elbow's share of the bend its hem went in teeth, arms crossed
        for l_ in ('Left','Right'):
            a_,f_=(o.vertex_groups.get('mixamorig:'+l_+x) for x in ('Arm','ForeArm'))
            if not (a_ and f_): continue
            for v in o.data.vertices:
                w_={q.group:q.weight for q in v.groups}
                if w_.get(f_.index): a_.add([v.index],w_[f_.index]+w_.get(a_.index,0),'REPLACE'); f_.remove([v.index])
    acaba(o,alta); confere(n,o,alta); print('V',n,tri(alta.data),'->',tri(o.data)); bpy.data.objects.remove(alta); o.name=n; ('_dobra' in o.vertex_groups) and o.vertex_groups.remove(o.vertex_groups['_dobra']); bpy.data.libraries.write(L+'/pecas/'+n+'.blend',{o}); shutil.copy(S+'/pecas/'+n+'.png',L+'/pecas/'+n+'.png')

for n in ('chapeu','chinelo','oculos','relogio'):   # already light: they go as they are
    for e in ('.blend','.png'): shutil.copy(S+'/pecas/'+n+e,L+'/pecas/'+n+e)
