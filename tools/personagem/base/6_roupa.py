import bpy,bmesh,sys,math,time,numpy as np
from mathutils import Vector,Quaternion
S,n=sys.argv[-2:]; sys.path.insert(0,S); from campos import campo,st,dobras
t0=time.time(); sc=bpy.context.scene; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]; body=bpy.data.objects['corpo']; P='mixamorig:'; shirt=n in ('camiseta','comprida','cavada')
# a relaxed pose, arms part way down: folds settle well for standing and moving
arm.animation_data.action=bpy.data.actions['parado']; sc.frame_set(30); bpy.context.view_layer.update()
Qs={b.name:b.matrix_basis.copy() for b in arm.pose.bones}; arm.animation_data.action=None
for b in arm.pose.bones:
    l,q,s=Qs[b.name].decompose(); k=.60 if any(w in b.name for w in ('Arm','Shoulder','Hand')) else .5
    b.rotation_mode='QUATERNION'; b.location=l; b.rotation_quaternion=Quaternion().slerp(q,k); b.scale=(1,1,1)
bpy.context.view_layer.update(); mw=arm.matrix_world
MB={b.name:np.array(mw@b.matrix@b.bone.matrix_local.inverted()@mw.inverted()) for b in arm.pose.bones}
def pesos(o):
    G={g.index:g.name for g in o.vertex_groups}; W=np.zeros((len(o.data.vertices),4,4)); s=np.zeros(len(o.data.vertices))
    for v in o.data.vertices:
        for g in v.groups: W[v.index]+=g.weight*MB[G[g.group]]; s[v.index]+=g.weight
    return W/np.maximum(s,1e-9)[:,None,None]
def ler(o): a=np.empty(len(o.data.vertices)*3,np.float32); o.data.vertices.foreach_get('co',a); return a.reshape(-1,3).astype(float)
def por(o,c): o.data.vertices.foreach_set('co',c.astype(np.float32).ravel()); o.data.update()
h1=lambda c:np.concatenate([c,np.ones((len(c),1))],1)
g=body.copy(); g.data=body.data.copy(); g.name=n; sc.collection.objects.link(g); g.modifiers.clear()
bm=bmesh.new(); bm.from_mesh(g.data)
# the skin's small detail (navel, chest) has no place in cloth
for r in range(2): bmesh.ops.remove_doubles(bm,verts=[v for v in bm.verts if v.co.y<.02 and abs(v.co.x)<.16 and 1.0<v.co.z<1.33],dist=.0115)
bmesh.ops.remove_doubles(bm,verts=[v for v in bm.verts if v.co.y<.02 and (abs(v.co.x)-.100)**2+(v.co.z-1.250)**2<.045**2],dist=.021)
# clean hems: split the edges the hem crosses
f=dict(zip(bm.verts,campo(n,np.array([v.co for v in bm.verts])))); 
for v in f:   # nearly on the line: on it
    if abs(f[v])<.0012: f[v]=0
for e in list(bm.edges):
    a,b=e.verts; fa,fb=f[a],f[b]
    if fa*fb<0:
        ne,nv=bmesh.utils.edge_split(e,a,fa/(fa-fb)); f[nv]=0
for fc in list(bm.faces):
    z=[v for v in fc.verts if f[v]==0]
    if len(z)==2 and not any(v in e.verts and e.other_vert(v) in z for v in z[:1] for e in z[0].link_edges if fc in e.link_faces): bmesh.utils.face_split(fc,z[0],z[1])
bmesh.ops.delete(bm,geom=[fc for fc in bm.faces if min(f[v] for v in fc.verts)<0],context='FACES'); bmesh.ops.delete(bm,geom=[v for v in bm.verts if not v.link_faces],context='VERTS')
for r in range(4):   # no loose ears on the edge
    q=[fc for fc in bm.faces if sum(e.is_boundary for e in fc.edges)>=2 and (len(fc.verts)==3 or sum(e.is_boundary for e in fc.edges)>=3)]+[fc for v in bm.verts if sum(e.is_boundary for e in v.link_edges)>2 for fc in v.link_faces]
    if not q: break
    bmesh.ops.delete(bm,geom=list(set(q)),context='FACES'); bmesh.ops.delete(bm,geom=[v for v in bm.verts if not v.link_faces],context='VERTS')
seen=set(); isl=[]
for v in bm.verts:
    if v in seen: continue
    q=[v]; I=[]; seen.add(v)
    while q:
        a=q.pop(); I.append(a)
        for e in a.link_edges:
            o=e.other_vert(a)
            if o not in seen: seen.add(o); q.append(o)
    isl.append(I)
isl.sort(key=len); 
for I in isl[:-1]: bmesh.ops.delete(bm,geom=I,context='VERTS')
nb=len(bm.verts); bmesh.ops.subdivide_edges(bm,edges=bm.edges[:],cuts=1,use_grid_fill=True); bm.to_mesh(g.data); bm.free()
R=ler(g); W=pesos(g); C=np.einsum('vij,vj->vi',W,h1(R))[:,:3]; por(g,C)
# collider: the body in the same pose; under a shirt, with room for the trousers' waist
Rb=ler(body); Cb=np.einsum('vij,vj->vi',pesos(body),h1(Rb))[:,:3]
k=bpy.data.objects.new('col',body.data.copy()); sc.collection.objects.link(k); por(k,Cb)
N=np.empty(len(Cb)*3,np.float32); k.data.vertices.foreach_get('normal',N); N=N.reshape(-1,3)
if shirt:   # cloth spans the seat, it doesn't follow it
    E_=np.array([e.vertices[:] for e in k.data.edges]); d_=np.bincount(E_.ravel(),minlength=len(Cb)); y_=Cb[:,1].copy(); m_=(1-st(Rb[:,2],1.00,1.06))*st(Rb[:,2],.74,.80)*(np.abs(Rb[:,0])<.15)*(Rb[:,1]>.03)
    for i in range(90): y_+=((np.bincount(E_[:,0],y_[E_[:,1]],len(Cb))+np.bincount(E_[:,1],y_[E_[:,0]],len(Cb)))/d_-y_)*m_*.8
    Cb[:,1]=np.where(m_>0,np.maximum(Cb[:,1],y_+.012*m_*np.exp(-(Rb[:,0]/.05)**2)),Cb[:,1])
if shirt: Cb=Cb+N*((.011+.007*(1-st(Rb[:,2],.93,.97)))*(1-st(Rb[:,2],.985,1.03))*(np.abs(Rb[:,0])<.30))[:,None]; por(k,Cb)
# first shape: away from the skin, evened, looser where cloth hangs
E=np.empty(len(g.data.edges)*2,np.int32); g.data.edges.foreach_get('vertices',E); E=E.reshape(-1,2); nv=len(C); dg=np.bincount(E.ravel(),minlength=nv)[:,None]
def lap(c): return np.stack([np.bincount(E[:,0],c[E[:,1],a],nv)+np.bincount(E[:,1],c[E[:,0],a],nv) for a in range(3)],1)/dg
N=np.empty(nv*3,np.float32); g.data.vertices.foreach_get('normal',N); N=N.reshape(-1,3).astype(float)
for i in range(12): N=lap(N); N/=np.linalg.norm(N,axis=1)[:,None]
ax,z=np.abs(R[:,0]),R[:,2]; fd=campo(n,R)
if shirt:
    of=.010+.012*(1-st(z,.95,1.20))*(ax<.22)+.004*st(ax,.24,.34)*(n!='cavada')-(.007*st(ax,.36,.60) if n=='comprida' else 0); 
    if n=='cavada': of=.0095+.013*(1-st(z,.95,1.18))
    nk=st(z,1.36,1.42)*(ax<.16); of=of*(1-nk)+.005*nk
else: of=.0055+(.020 if n=='bermuda' else .017)*(1-st(z,.72,.93))+(.013*(1-st(z,.10,.40)) if n=='calca' else 0)
C=C+N*of[:,None]
if shirt: Cb0=Cb
from mathutils.bvhtree import BVHTree
T=BVHTree.FromPolygons([tuple(c) for c in Cb],[p.vertices[:] for p in k.data.polygons])
def fora(C,d):
    for i,c in enumerate(C):
        p,m,_,_=T.find_nearest(c)
        q=(Vector(c)-p); s=q.dot(m)
        if s<d: C[i]=np.array(p+m*d)
    return C
bd=np.zeros(nv,bool); cn=np.bincount(np.concatenate([[p.edge_keys.index(e) for e in []] or [0]]),minlength=1)
cnt={}
for p in g.data.polygons:
    for e in p.edge_keys: cnt[e]=cnt.get(e,0)+1
for e,c in cnt.items():
    if c==1: bd[list(e)]=True
mv=(~bd)[:,None]
for r in range(3):
    for i in range(16 if r==0 else 6): C+=(lap(C)-C)*.5*mv*((1+0*z) if r==0 or not shirt else (.4+.6*(1-st(z,.98,1.10))))[:,None]
    C=fora(C,.005)
por(g,C)
# cloth
k.modifiers.new('c','COLLISION'); k.collision.thickness_outer=.003; k.collision.cloth_friction=8
pin=g.vertex_groups.new(name='PIN'); w=(st(z,1.36,1.43)*(ax<.13)+.0 if shirt else st(z,.955,.975))
if n=='cavada': w=np.maximum(w,st(z,1.36,1.40))
for i in np.where(w>.01)[0]: pin.add([int(i)],float(min(1,w[i])),'REPLACE')
m=g.modifiers.new('cloth','CLOTH'); s=m.settings; s.quality=6; s.mass=.22; s.tension_stiffness=s.compression_stiffness=12; s.shear_stiffness=4; s.bending_stiffness=.08; s.air_damping=3; s.vertex_group_mass='PIN'; s.shrink_min={'camiseta':-.055,'comprida':-.075,'cavada':-.045,'calca':-.05,'bermuda':-.045}[n]
m.collision_settings.distance_min=.003; m.collision_settings.collision_quality=3; m.point_cache.frame_start=1; m.point_cache.frame_end=50
arm.data.pose_position='POSE'
for i in range(1,51): sc.frame_set(i)
ev=g.evaluated_get(bpy.context.evaluated_depsgraph_get()); F=np.empty(nv*3,np.float32); ev.data.vertices.foreach_get('co',F); F=F.reshape(-1,3).astype(float)
print('V',n,'pano mexeu',np.round(np.linalg.norm(F-C,axis=1).max(),3),'nan',np.isnan(F).any())
g.modifiers.clear(); g.vertex_groups.remove(g.vertex_groups['PIN'])
F+=(lap(F)-F)*.25*mv
# no pinching on the chest
if shirt:
    pm=np.exp(-(((ax-.100)**2+(z-1.250)**2)/.050**2)**2)*(R[:,1]<.02)
    for i in range(45): F+=(lap(F)-F)*.6*(pm[:,None]*mv)
# the back hangs straight from the fullest part down to the hem
if shirt:
    bk=(R[:,1]>.02)&(ax<.20); zz=F[:,2]; xc=np.median(F[bk&(z<1.0)][:,0]); lv=np.linspace(zz[bk].min()-.005,1.16,60); pf=np.array([F[bk&(np.abs(zz-l)<.012)][:,1].max() if (bk&(np.abs(zz-l)<.012)).any() else -9 for l in lv])
    ab=lv<1.02; run=np.maximum.accumulate(pf[::-1])[::-1]; i0=np.argmax(np.where(ab,pf,-9)); pf=np.where(lv<lv[i0],pf[i0]-.10*(lv[i0]-lv),pf); pf=np.convolve(np.pad(pf,3,'edge'),np.ones(7)/7,'valid')
    xr=np.abs(F[:,0]-xc); tg=np.interp(zz,lv,pf)-.055*(xr/.13)**2.4*.9; k_=st(R[:,1],.02,.05)*(1-st(z,1.04,1.13))*(1-st(xr,.105,.145)); F[:,1]=np.where(k_>0,F[:,1]+(np.maximum(tg,F[:,1])-F[:,1])*k_,F[:,1])
    for i in range(30): F+=(lap(F)-F)*.55*(k_[:,None]*mv)
    print('V costas',np.round(pf[i0],3))
# shorts: seen from the front each leg falls straight, never narrowing at the knee; from the side it stays as the cloth fell
if n=='bermuda':
    for s_ in (-1,1):
        m_=(R[:,0]*s_>0)&(z<.86); lv=np.linspace(.518,.84,20); lo=[];hi=[]
        for l in lv: q_=m_&(np.abs(z-l)<.014); lo.append((F[q_][:,0]*s_).min()); hi.append((F[q_][:,0]*s_).max())
        lo=np.convolve(np.pad(lo,2,'edge'),np.ones(5)/5,'valid'); hi=np.convolve(np.pad(hi,2,'edge'),np.ones(5)/5,'valid'); rf=np.argmin(np.abs(lv-.735))
        t_=np.clip((lv[rf]-lv)/.22,0,1); ho=np.maximum(hi,hi[rf]+.004*t_); li=np.minimum(lo,lo[rf]+.003*t_); k_=1-st(lv,.70,.77); ho=hi+(ho-hi)*k_; li=lo+(li-lo)*k_
        X_=F[:,0]*s_; l0,h0,l1,h1_=[np.interp(z,lv,v_) for v_ in (lo,hi,li,ho)]; nx=l1+(X_-l0)*(h1_-l1)/(h0-l0); F[:,0]=np.where(m_,nx*s_,F[:,0]); print('V perna',np.round([hi[0]-lo[0],ho[0]-li[0],hi[rf]-lo[rf]],3))
# shirts: seen from the front the sides fall straight from the chest to the hem, with only a hint of waist
if shirt:
    to=(ax<.215)&(z<1.36); lv=np.linspace(.915,1.27,30)
    for s_ in (-1,1):
        X_=F[:,0]*s_; hi=np.array([X_[to&(np.abs(F[:,2]-l)<.014)].max() for l in lv]); hi=np.convolve(np.pad(hi,2,'edge'),np.ones(5)/5,'valid')
        r_=lv>1.17; pe_=hi[r_].max(); ip=np.where(r_)[0][np.argmax(hi[r_])]; ba=max(hi[:3].max(),pe_-.004); al=np.where(np.arange(30)<=ip,np.interp(lv,[lv[0],lv[ip]],[ba,pe_]),hi); al=hi+(np.maximum(al,hi)-hi)*.48-.006*(1-st(lv,.93,1.02))   # half way: he found the full width too loose
        g_=np.interp(F[:,2],lv,al/hi); k_=st(X_/np.interp(F[:,2],lv,hi),.10,.75)*(1-st(F[:,2],lv[ip],lv[ip]+.03))
        F[:,0]=np.where(to&(X_>0),F[:,0]*(1+(g_-1)*k_),F[:,0]); print('V lados',n,'peito',round(pe_,3),'cintura',round(hi[:ip+1].min(),3),'->',round(al[:ip+1].min(),3),'barra',round(hi[0],3))
# hems run smooth
be=np.array([e for e,c in cnt.items() if c==1]); db=np.bincount(be.ravel(),minlength=nv).clip(1)[:,None]
for i in range(70 if n=='cavada' else 16):
    s_=np.stack([np.bincount(be[:,0],F[be[:,1],a],nv)+np.bincount(be[:,1],F[be[:,0],a],nv) for a in range(3)],1)/db; F=np.where(bd[:,None],F+(s_-F)*((.55 if i%2==0 else -.40) if n!='cavada' else (.50 if i%2==0 else -.52)),F)
if shirt:   # the back hem is one even line, with no dip in the middle
    q_=bd&(z<.93)&(R[:,1]>.02)&(ax<.15); xm=F[q_][:,0].mean()
    for a_ in (1,2):
        co_=np.polyfit(F[q_][:,0]-xm,F[q_][:,a_],2); o_=np.argsort(F[q_][:,0]); xs_=F[q_][o_,0]; dl=(np.polyval(co_,F[q_][:,0]-xm)-F[q_][:,a_])[o_]
        k_=(1-st(z,.905,.965))*st(R[:,1],.02,.05)*(1-st(ax,.11,.15)); F[:,a_]+=np.interp(F[:,0],xs_,dl)*k_
for i in range(3): F+=(lap(F)-F)*.5*mv*np.clip(1-np.abs(fd)/.02,0,1)[:,None]
F=fora(F,.0035)
por(g,F); g.data.vertices.foreach_get('normal',(NN:=np.empty(nv*3,np.float32))); lado=st(ax,.07,.13)*(1-st(z,1.26,1.32))*(ax<.215) if shirt else 0; F=F+NN.reshape(-1,3)*((dobras(n,R)-.15)*.0075*(1-.75*lado)*st(fd,.006,.03))[:,None]
F=fora(F,.0035)
if n=='cavada':   # the armhole hangs clear of the armpit
    F2=fora(F.copy(),.0125); k_=((1-st(z,1.30,1.34))*st(ax,.10,.14)*(1-st(np.abs(fd),.03,.06)))[:,None]; F=F+(F2-F)*k_
por(g,F); np.save(S+'/pecas/'+n+'_pose.npy',F)
# folds and shade, from this pose, on the body's own texture layout
sc.render.engine='CYCLES'; sc.cycles.samples=96; pr=bpy.context.preferences.addons['cycles'].preferences
try: pr.compute_device_type='OPTIX'; pr.get_devices(); [setattr(d,'use',True) for d in pr.devices]; sc.cycles.device='GPU'
except Exception as e: print('V gpu',e)
for o in bpy.data.objects: o.hide_render=o not in (g,k)
t=bpy.data.materials.new('k'); t.use_nodes=True; q=t.node_tree; q.nodes.clear(); out=q.nodes.new('ShaderNodeOutputMaterial'); em=q.nodes.new('ShaderNodeEmission'); ao=q.nodes.new('ShaderNodeAmbientOcclusion'); ao.inputs['Distance'].default_value=.05; ge=q.nodes.new('ShaderNodeNewGeometry'); im=q.nodes.new('ShaderNodeTexImage'); q.links.new(em.outputs[0],out.inputs[0]); g.data.materials.clear(); g.data.materials.append(t)
for p in g.data.polygons: p.use_smooth=True; p.material_index=0
for o in bpy.context.view_layer.objects: o.select_set(o==g)
bpy.context.view_layer.objects.active=g; q.nodes.active=im
# how far each point is from each real hem (neck/waist, sleeve/armhole, bottom): seams are drawn along it
be_=np.array([e for e,c in cnt.items() if c==1]); viz={}
for a_,b_ in be_: viz.setdefault(a_,[]).append(b_); viz.setdefault(b_,[]).append(a_)
ds=np.full((nv,3),.3); vis=set()
for v0 in viz:
    if v0 in vis: continue
    q_=[v0]; vis.add(v0); I_=[]
    while q_:
        a_=q_.pop(); I_.append(a_)
        for b_ in viz[a_]:
            if b_ not in vis: vis.add(b_); q_.append(b_)
    mc=R[I_].mean(0); ch=(0 if mc[2]>1.3 and abs(mc[0])<.05 else 2 if mc[2]<.95 else 1) if shirt else (0 if mc[2]>.85 else 2)
    si=set(I_); sg=np.array([e for e in be_ if e[0] in si]); A_=F[sg[:,0]]; D_=F[sg[:,1]]-A_; LL=(D_**2).sum(1).clip(1e-12)
    for i in range(nv):
        t_=np.clip(((F[i]-A_)*D_).sum(1)/LL,0,1)[:,None]; ds[i,ch]=min(ds[i,ch],np.sqrt((((A_+D_*t_)-F[i])**2).sum(1).min()))
    print('V',n,'barra',len(I_),'canal',ch)
ca=g.data.attributes.new('dist','FLOAT_COLOR','POINT'); ca.data.foreach_set('color',np.concatenate([ds,np.ones((nv,1))],1).astype(np.float32).ravel()); an=q.nodes.new('ShaderNodeAttribute'); an.attribute_name='dist'
for nm,so in (('ao',ao.outputs['Color']),('nor',ge.outputs['Normal']),('dist',an.outputs['Color'])):
    i=bpy.data.images.new(nm,2048,2048,float_buffer=True,alpha=True); i.colorspace_settings.name='Non-Color'; im.image=i; q.links.new(so,em.inputs[0]); bpy.ops.object.bake(type='EMIT',margin=12,use_clear=True); a=np.empty(2048*2048*4,np.float32); i.pixels.foreach_get(a); np.save(S+'/pecas/%s_%s.npy'%(n,nm),a.reshape(2048,2048,4)[:,:,:3].astype(np.float16))
g.data.attributes.remove(g.data.attributes['dist'])
# near the hem a shirt moves like the body (and the trousers) beside it, not like where the cloth began
if shirt:
    from mathutils.geometry import barycentric_transform
    k.data.calc_loop_triangles(); tr=[t.vertices[:] for t in k.data.loop_triangles]; T3=BVHTree.FromPolygons([tuple(c) for c in Cb],tr)
    gi=[v.name for v in body.vertex_groups]; WB=np.zeros((len(Cb),len(gi)))
    for v in body.data.vertices:
        for q_ in v.groups: WB[v.index,q_.group]=q_.weight
    WG=np.zeros((nv,len(gi)))
    for v in g.data.vertices:
        for q_ in v.groups: WG[v.index,gi.index(g.vertex_groups[q_.group].name)]=q_.weight
    WG/=WG.sum(1)[:,None]; low=(1-st(z,1.00,1.10))*(ax<.24)
    if n=='cavada': low=np.maximum(low,(1-st(z,1.31,1.35))*st(ax,.09,.13)*(1-st(np.abs(fd),.035,.07)))
    for i in np.where(low>0)[0]:
        p_,_,t_,_=T3.find_nearest(F[i]); a_,b_,c_=[Vector(Cb[j]) for j in tr[t_]]; u_=barycentric_transform(p_,a_,b_,c_,Vector((1,0,0)),Vector((0,1,0)),Vector((0,0,1))); ww=sum(WB[j]*max(0,u_[q_]) for q_,j in enumerate(tr[t_])); WG[i]=WG[i]*(1-low[i])+low[i]*ww/ww.sum()
    for r in range(6):
        s_=np.zeros_like(WG); np.add.at(s_,E[:,0],WG[E[:,1]]); np.add.at(s_,E[:,1],WG[E[:,0]]); WG+=(s_/dg-WG)*(low*.5)[:,None]
    WG=np.maximum(WG-np.sort(WG,1)[:,-5][:,None],0); WG[WG<.004]=0; WG/=WG.sum(1)[:,None]
    g.vertex_groups.clear(); W=np.zeros((nv,4,4))
    for j,nm in enumerate(gi):
        q_=np.where(WG[:,j]>0)[0]
        if len(q_) and nm in MB:
            vg=g.vertex_groups.new(name=nm); [vg.add([int(i)],float(WG[i,j]),'REPLACE') for i in q_]; W+=WG[:,j][:,None,None]*MB[nm]
# the loose legs of the shorts bend as whole rings: a hem whose points follow different bones curls round the knee
if n=='bermuda':
    for l_,s_ in (('Left',1),('Right',-1)):
        a_,b_=g.vertex_groups[P+l_+'Leg'],g.vertex_groups[P+l_+'UpLeg']; wa=np.zeros(nv); wb=np.zeros(nv)
        for v in g.data.vertices:
            for q_ in v.groups:
                if q_.group==a_.index: wa[v.index]=q_.weight
                if q_.group==b_.index: wb[v.index]=q_.weight
        m_=(R[:,0]*s_>0)&(z<.70); lv=np.linspace(.515,.70,16); me=np.array([wa[m_&(np.abs(z-l)<.012)].mean() for l in lv]); print('V canela',np.round(me[::4],2)); KP=float(__import__('os').environ.get('KP','.85'))
        for i in np.where(m_)[0]:
            t_=wa[i]+wb[i]; x_=min(t_,float(np.interp(z[i],lv,me))*KP); a_.add([int(i)],x_,'REPLACE'); b_.add([int(i)],t_-x_,'REPLACE')
    W=pesos(g)
# back to the T, with a turned-in hem
por(g,np.einsum('vij,vj->vi',np.linalg.inv(W),h1(F))[:,:3])
bm=bmesh.new(); bm.from_mesh(g.data); bm.normal_update(); nn={v:v.normal.copy() for v in bm.verts}
be=[e for e in bm.edges if e.is_boundary]; ins={}
for e in be:
    for v in e.verts:
        u=[x.other_vert(v) for x in v.link_edges if not x.is_boundary]
        if u: ins[v]=(sum((x.co for x in u),Vector())/len(u)-v.co).normalized()
vz={}
for e in be: a,b=e.verts; vz.setdefault(a,[]).append(b); vz.setdefault(b,[]).append(a)
for r in range(12): ins={v:(ins[v]+sum((ins[u] for u in vz.get(v,[]) if u in ins),Vector())).normalized() for v in ins}
for r in range(6): nn.update({v:(nn[v]*1+sum((nn[u] for u in vz[v]),Vector())).normalized() for v in vz})
for d,i in ((.0030,.001),(.0010,.007 if n in ('cavada','bermuda') else .014)):
    r=bmesh.ops.extrude_edge_only(bm,edges=be); vs=[x for x in r['geom'] if isinstance(x,bmesh.types.BMVert)]; be=[x for x in r['geom'] if isinstance(x,bmesh.types.BMEdge) and x.is_boundary]
    old={}
    for v in vs:
        o=[e.other_vert(v) for e in v.link_edges if e.other_vert(v) in ins and e.other_vert(v) not in vs]
        if o: old[v]=o[0]
    for v,o in old.items(): v.co=o.co-nn[o]*d+ins[o]*i; nn[v]=nn[o]; ins[v]=ins[o]
bm.to_mesh(g.data); bm.free(); g.data['n_pano']=nv
x=g.modifiers.new('a','ARMATURE'); x.object=arm; g.parent=None
for p in g.data.polygons: p.use_smooth=True
for o in list(bpy.data.objects):
    if o not in (g,arm): bpy.data.objects.remove(o)
bpy.data.libraries.write(S+'/pecas/'+n+'.blend',{g}); print('V',n,'ok',len(g.data.polygons),round(time.time()-t0),'s')
