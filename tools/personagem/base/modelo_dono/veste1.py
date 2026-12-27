# the owner's shirt and sneakers fitted on his model, with bones; jeans too
import sys; S,M,R=sys.argv[-3:]; sys.path.insert(0,S)
from pecas_np import *
from mathutils import Vector
from mathutils.bvhtree import BVHTree
bpy.ops.wm.open_mainfile(filepath=R+'/teste_calca.blend'); body=bpy.data.objects['corpo']; cal=bpy.data.objects['calca']; arm=bpy.data.objects['esqueleto']; sc=bpy.context.scene
BC=np.array([v.co[:] for v in body.data.vertices]); BT=[tuple(p.vertices) for p in body.data.polygons]; nm=[g.name for g in body.vertex_groups]; sh=[n.split(':')[-1] for n in nm]
wb=np.zeros((len(BC),len(nm)),np.float32)
for v in body.data.vertices:
    for g in v.groups: wb[v.index,g.group]=g.weight
eb=np.array([any(k in n for k in ('Arm','Hand')) for n in sh]); wa=wb[:,eb].sum(1)
def arv(m): return BVHTree.FromPolygons([tuple(c) for c in BC],[t for t in BT if m[list(t)].all()])
bT=arv(wa<.6); bA=arv(wa>.35); bv=BVHTree.FromPolygons([tuple(c) for c in BC],BT)
def traz(d,nome,img,ajuste):
    ant=set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=R+'/'+d+'/base_basic_shaded.glb'); nv=[o for o in bpy.data.objects if o not in ant]; o=[x for x in nv if x.type=='MESH'][0]; C=np.array([(o.matrix_world@v.co)[:] for v in o.data.vertices]); o.parent=None; o.matrix_world.identity(); o.name=nome; o.data.name=nome
    for x in nv:
        if x is not o: bpy.data.objects.remove(x)
    _,inv=np.unique(np.round(C*1e4).astype(int),axis=0,return_inverse=True); inv=inv.ravel(); n=inv.max()+1; P=np.zeros((n,3)); P[inv]=C; vi=[set() for _ in range(n)]
    for e in o.data.edges:
        a,b=inv[e.vertices[0]],inv[e.vertices[1]]
        if a!=b: vi[a].add(b); vi[b].add(a)
    vi=[list(x) or [i] for i,x in enumerate(vi)]; P=ajuste(P,vi) if nome!='camisa' else ajuste(P,vi,inv,o); o.data.vertices.foreach_set('co',P[inv].ravel()); o.data.update()
    mt=bpy.data.materials.new(nome); mt.use_nodes=True; p=mt.node_tree.nodes['Principled BSDF']; p.inputs['Roughness'].default_value=.8; p.inputs['Specular'].default_value=.15; t=mt.node_tree.nodes.new('ShaderNodeTexImage')
    if img: t.image=bpy.data.images.load(img)
    else: t.image=[n_ for n_ in o.data.materials[0].node_tree.nodes if n_.type=='TEX_IMAGE'][0].image
    mt.node_tree.links.new(t.outputs[0],p.inputs[0]); o.data.materials.clear(); o.data.materials.append(mt)
    for f in o.data.polygons: f.use_smooth=True
    # one smooth normal for each place (the picture's cuts would show as creases)
    me=o.data; me.calc_loop_triangles(); T=inv[np.array([t.vertices[:] for t in me.loop_triangles])]; fn=np.cross(P[T[:,1]]-P[T[:,0]],P[T[:,2]]-P[T[:,0]]); N=np.zeros((n,3)); [np.add.at(N,T[:,k],fn) for k in range(3)]; N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-12); me.use_auto_smooth=True; me.normals_split_custom_set_from_vertices([tuple(N[i]) for i in inv]); return o
def normais(o):
    me=o.data; C=np.array([v.co[:] for v in me.vertices]); _,inv=np.unique(np.round(C*1e5).astype(int),axis=0,return_inverse=True); inv=inv.ravel(); n=inv.max()+1; P=np.zeros((n,3)); P[inv]=C; me.calc_loop_triangles(); T=inv[np.array([t.vertices[:] for t in me.loop_triangles])]; fn=np.cross(P[T[:,1]]-P[T[:,0]],P[T[:,2]]-P[T[:,0]]); N=np.zeros((n,3)); [np.add.at(N,T[:,k],fn) for k in range(3)]; N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-12); me.use_auto_smooth=True; me.normals_split_custom_set_from_vertices([tuple(N[i]) for i in inv])
def alisa(P,vi,f,n):
    for _ in range(n): P=P+f*(np.array([P[v].mean(0) for v in vi])-P)
    return P
def empurra(P,vi,arvore,F,lim=.06,n=14):
    for _ in range(n):
        D=np.zeros_like(P)
        for i,p in enumerate(P):
            q,nn,_,dd=arvore(i).find_nearest(Vector(p))
            if q is None: continue
            s=(Vector(p)-q).dot(nn); f=F[i] if hasattr(F,'__len__') else F
            if s<f and dd<lim: D[i]=np.array(nn)*(f-s)
        l=np.linalg.norm(D,axis=1); V=np.array([D[v].mean(0) for v in vi]); P=P+np.where((l>0)[:,None],D*.85+V*.15,V*.7)
        if l.max()<.0005: break
    print('W sobra',round(float(l.max()),4)); return P
# --- shirt
ip=np.interp
Z_=np.load(R+'/camisa_malha.npz'); cv,cf,cu,cm_,tp=[Z_[k] for k in ('v','f','u','mt','tipo')]; pr0=Z_['preso']
def aj_camisa(P,tp):
    s=np.sign(P[:,0]); x=np.abs(P[:,0]); y=P[:,1]; z=P[:,2]
    T=np.c_[x*.42,(y-.03)*.40+.012,1.575+(z-1.627)*np.where(z>1.627,.36,.40)]
    za=ip(z,[-.02,.80,1.42,1.9],[.948,1.193,1.490,1.68]); cen=np.c_[ip(z,[0,.41,.77,1.13,1.42],[.645,.655,.612,.572,.53]),ip(z,[0,.41,.77,1.13,1.42],[-.035,0,.078,.085,.062])]
    alvo=np.c_[ip(za,[.95,.97,1.03,1.09,1.15,1.21,1.27,1.33,1.45],[.302,.300,.292,.283,.274,.265,.252,.249,.225]),ip(za,[.95,.97,1.03,1.09,1.15,1.21,1.27,1.33,1.45],[-.040,-.035,-.013,.006,.026,.038,.044,.046,.044])]
    A=np.c_[alvo[:,0]+(x-cen[:,0])*.40,alvo[:,1]+(y-cen[:,1])*.38,za]
    k=ss(z,1.08,1.26); w=np.where(tp==1,1.,0.)*(1-k)+k*ss(x,.38,.54)*(1-ss(z,1.40,1.62)); Q=T*(1-w[:,None])+A*w[:,None]; Q[:,0]*=s; return Q
_,inv=np.unique(np.c_[np.round(cv*1e4),tp].astype(int),axis=0,return_inverse=True); inv=inv.ravel(); n=inv.max()+1; P=np.zeros((n,3)); P[inv]=cv; tpn=np.zeros(n,int); tpn[inv]=tp; prn=np.zeros(n,bool); prn[inv]=pr0; vi=[set() for _ in range(n)]
for q in cf:
    q=[inv[k] for k in q if k>=0]
    for a_,b_ in zip(q,q[1:]+q[:1]):
        if a_!=b_: vi[a_].add(b_); vi[b_].add(a_)
vi=[list(x) or [i] for i,x in enumerate(vi)]; P=aj_camisa(P,tpn); al_=(tpn==1)&~prn&(P[:,2]>1.24); nq=np.array([np.array(bv.find_nearest(Vector(p))[1]) for p in P]); P=P+nq*(.0035*al_*ss(P[:,2],1.24,1.34))[:,None]; rb=(tpn==2)&(np.abs(P[:,0])>.045); P=P-nq*(.006*rb*(1-ss(P[:,2],1.598,1.612)))[:,None]; P=empurra(P,vi,lambda i:(bv if P[i,2]>1.40 else bA) if tpn[i]==1 else (bv if P[i,2]>1.47 else bT),np.where(tpn==2,.0095,.0085)-.005*((tpn==2)&(P[:,2]>1.59))-prn*9+.0025*al_)
zr_=np.zeros(n); zr_[inv]=cv[:,2]; P=P-nq*(.010*(tpn==1)*ss(zr_,1.53,1.60))[:,None]
fs_=[[int(k) for k in q if k>=0] for q in cf]; d=bpy.data.meshes.new('camisa'); d.from_pydata([tuple(p) for p in P[inv]],[],fs_); ul=d.uv_layers.new(name='UVMap')
for p,q in zip(d.polygons,cu):
    p.use_smooth=True
    for l,w in zip(p.loop_indices,q): ul.data[l].uv=w
cam=bpy.data.objects.new('camisa',d); sc.collection.objects.link(cam)
for nome,img in (('camisa','camisa_atlas.png'),('camisa_gola','camisa_gola.png')):
    mt=bpy.data.materials.new(nome); mt.use_nodes=True; p=mt.node_tree.nodes['Principled BSDF']; p.inputs['Roughness'].default_value=.85; p.inputs['Specular'].default_value=.12; t=mt.node_tree.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(R+'/'+img); mt.node_tree.links.new(t.outputs[0],p.inputs[0]); d.materials.append(mt)
for p,k in zip(d.polygons,cm_): p.material_index=int(k)
normais(cam)
# --- sneakers: ankle at the bone, turned a little out like his feet
def aj_tenis(P,vi):
    s=np.sign(P[:,0]); x=np.abs(P[:,0])-.407; y=P[:,1]; g=np.deg2rad(7); X=x*.205; Y=y*.176; return np.c_[s*(.178+X*np.cos(g)-Y*np.sin(g)),-.004+X*np.sin(g)+Y*np.cos(g),P[:,2]*.165]
ten=traz('ab81','tenis',None,aj_tenis)
# --- jeans over the sneakers
d=cal.data; P=np.array([v.co[:] for v in d.vertices]); vi=[[] for _ in P]
for e in d.edges: a,b=e.vertices; vi[a].append(b); vi[b].append(a)
tb=BVHTree.FromPolygons([tuple(v.co) for v in ten.data.vertices],[tuple(p.vertices) for p in ten.data.polygons]); baixo=P[:,2]<.17
class so:
    def __init__(s,ok): s.ok=ok
    def find_nearest(s,p): return tb.find_nearest(p) if s.ok else (None,)*4
def barra(P):   # hem: high over the laces, low at the heel, and always outside the shoe
    P=P.copy(); NA=72; zs=np.arange(.050,.1401,.004); z0=P[:,2].min()
    for s in (1,-1):
        m=(P[:,0]*s>0)&(P[:,2]<.34); c=np.array([s*.150,.080]); D=P[m][:,:2]-c; r=np.linalg.norm(D,axis=1); a=np.arctan2(D[:,1],D[:,0]); u=D/r[:,None]
        ha=lambda sn:z0+(.112-z0)*ss(-sn,-.15,.95)   # hem height by direction (-1 = front)
        H=ha(u[:,1]); z=P[m][:,2]; zn=np.where(z<.30,H+(z-z0)/(.30-z0)*(.30-H),z)
        ang=np.arange(NA)*2*np.pi/NA; RS=np.zeros((NA,len(zs)))
        for i,t in enumerate(ang):
            e=np.array([np.cos(t),np.sin(t)]); L=min(.30,.125/max(-e[0]*s,1e-6))   # never reach the other shoe
            for j,q in enumerate(zs):
                h=tb.ray_cast(Vector((*(c+e*L),q)),Vector((-e[0],-e[1],0)),L)
                if h[0] is not None and q>=ha(e[1])-.004: RS[i,j]=L-h[3]
        for _ in range(2): RS=np.maximum(RS,.5*RS+.25*(np.roll(RS,1,0)+np.roll(RS,-1,0)))
        f=(a%(2*np.pi))/(2*np.pi)*NA; i0=f.astype(int)%NA; i1=(i0+1)%NA; RA=np.maximum(RS[i0],RS[i1]); dz=zn[:,None]-zs[None]
        need=np.where(RA>0,RA+.006-.42*np.clip(dz,0,None)-.0*dz,0).max(1); k=.012; rn=np.where(need>0,np.maximum(r,need),r)
        P[m]=np.c_[c+u*rn[:,None],zn]; print('W barra',s,'abriu ate %.3f'%(rn-r).max())
    return P
P=barra(P)
for mt_ in d.materials:   # beige smudges the photo left on the hem become denim; thin stitching stays
    for nd in (mt_.node_tree.nodes if mt_ and mt_.use_nodes else []):
        if nd.type=='TEX_IMAGE' and nd.image:
            im=nd.image; w_,h_=im.size; X=np.empty(w_*h_*4,np.float32); im.pixels.foreach_get(X); X=X.reshape(h_,w_,4); C_=X[...,:3].copy(); q_=bl((C_[...,0]-C_[...,2])[...,None].repeat(3,2),5)[...,0]; ruim=mx((q_>-.02).astype(np.float32),4); v_=1-ruim; X[...,:3]=C_*v_[...,None]+nb(C_,v_+1e-6,24)*(1-v_[...,None]); im.pixels.foreach_set(X.ravel()); im.update(); im.pack(); print('W bege limpo %.1f%%'%(100*ruim.mean()),im.name)
d.vertices.foreach_set('co',P.ravel()); d.update()
# shirt outside the jeans
tj=BVHTree.FromPolygons([tuple(p) for p in P],[tuple(p.vertices) for p in d.polygons]); 
CP=np.array([v.co[:] for v in cam.data.vertices]); _,inv=np.unique(np.round(CP*1e5).astype(int),axis=0,return_inverse=True); inv=inv.ravel(); Q=np.zeros((inv.max()+1,3)); Q[inv]=CP; vi=[set() for _ in Q]
for e in cam.data.edges:
    a,b=inv[e.vertices[0]],inv[e.vertices[1]]
    if a!=b: vi[a].add(b); vi[b].add(a)
vi=[list(x) or [i] for i,x in enumerate(vi)]; ax=np.abs(Q[:,0]); tq=np.zeros(len(Q),int); tq[inv]=tp; per=(Q[:,2]<1.09)&(tq!=1)
class sj:
    def __init__(s,ok): s.ok=ok
    def find_nearest(s,p): return tj.find_nearest(p) if s.ok else (None,)*4
Q=empurra(Q,vi,lambda i:sj(per[i]),.006,.06)
for _ in range(2):
    k_=((tq==0)*ss(Q[:,2],.97,1.03)*(1-ss(Q[:,2],1.17,1.23)))[:,None]
    for _ in range(6): Q=Q+.5*k_*(np.array([Q[v].mean(0) for v in vi])-Q)
    Q=empurra(Q,vi,lambda i:sj(per[i]),.006,.06)
cam.data.vertices.foreach_set('co',Q[inv].ravel()); cam.data.update(); normais(cam)
import mathutils
def ombro(o):   # shoulder: body and sleeve take the light of the shoulder under them, so the cut between them does not show
    me=o.data; me.calc_normals_split(); N=np.zeros((len(me.vertices),3))
    for l in me.loops: N[l.vertex_index]+=l.normal[:]
    N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-9); bn=np.array([v.normal[:] for v in body.data.vertices])
    for i,v in enumerate(me.vertices):
        k=float(ss(v.co.z,1.27,1.36)*ss(abs(v.co.x),.10,.15)*(1-ss(v.co.z,1.60,1.63)))*.9
        if k>0: j=((BC-np.array(v.co))**2).sum(1).argsort()[:6]; m=bn[j].mean(0); N[i]=N[i]*(1-k)+m*k
    N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-9); me.normals_split_custom_set_from_vertices([tuple(n) for n in N])
ombro(cam)
# --- bones: each cloth point follows the skin nearest to it
def pesos(o,arvore,so_pe=False):
    n=len(o.data.vertices); W=np.zeros((n,len(nm)),np.float32); C=np.array([v.co[:] for v in o.data.vertices]); fc=BT
    for i,p in enumerate(C):
        a=arvore(i); q,_,_,_=a.find_nearest(Vector(p)); j=np.argsort(((BC-np.array(q))**2).sum(1))[:4] ; dd=1/(np.linalg.norm(BC[j]-np.array(q),axis=1)+.004); W[i]=(wb[j]*dd[:,None]).sum(0)/dd.sum()
    if so_pe: 
        W[:]=0; f=ss(C[:,1],-.075,-.035); 
        for i in range(n): l='Left' if C[i,0]>0 else 'Right'; W[i,sh.index(l+'Foot')]=f[i]; W[i,sh.index(l+'ToeBase')]=1-f[i]
    else:
        _,inv=np.unique(np.round(C*1e5).astype(int),axis=0,return_inverse=True); inv=inv.ravel(); m=inv.max()+1; U=np.zeros((m,W.shape[1]),np.float32); U[inv]=W; vv=[set() for _ in range(m)]
        for e in o.data.edges: a,b=inv[e.vertices[0]],inv[e.vertices[1]]; vv[a].add(b); vv[b].add(a)
        for _ in range(3): U=.5*U+.5*np.array([U[list(v)].mean(0) if v else U[i] for i,v in enumerate(vv)])
        if o.name=='calca':   # hips and thighs hand the cloth over little by little
            zu=np.zeros(m); zu[inv]=C[:,2]; kz=(ss(zu,.60,.72)*(1-ss(zu,1.0,1.06)))[:,None]
            for _ in range(45): U=U+.6*kz*(np.array([U[list(v)].mean(0) for v in vv])-U)
        W=U[inv]
        if o.name=='calca':   # the hem goes partly with the foot, so it does not sink in the shoe when the ankle bends
            f=.65*(1-ss(C[:,2],.09,.23))
            for l,sg in (('Left',1),('Right',-1)):
                q=(C[:,0]*sg>0)&(C[:,2]<.24); t=np.zeros((q.sum(),W.shape[1])); t[:,sh.index(l+'Leg')]=1-f[q]; t[:,sh.index(l+'Foot')]=f[q]; kk=(1-ss(C[q,2],.17,.24))[:,None]; W[q]=W[q]*(1-kk)+t*kk
    k=np.sort(W,1)[:,-4][:,None]; W=np.where(W>=k,W,0); W/=W.sum(1,keepdims=True); o.vertex_groups.clear()
    for g,name in enumerate(nm):
        vg=o.vertex_groups.new(name=name)
        for i in np.nonzero(W[:,g]>.004)[0]: vg.add([int(i)],float(W[i,g]),'REPLACE')
    md=o.modifiers.new('esqueleto','ARMATURE'); md.object=arm
cx3=np.array([v.co[:] for v in cam.data.vertices]); lado=tp==1
pesos(cam,lambda i:bA if lado[i] else bT); pesos(cal,lambda i:bT); pesos(ten,lambda i:bv,True)
# --- skin hidden by the clothes (switch: the modifier on the body)
g=body.vertex_groups.new(name='coberto_baixo'); z=BC[:,2]; ax=np.abs(BC[:,0]); br=wa>.5
cob=((z<.095))|((z>.16)&(z<1.0)&~br)|((z>=1.0)&(z<1.47)&~br&~((BC[:,1]<-.02)&(z>1.36)&(ax<.09)))|(br&(z>1.0)&(z<1.47)); cima=cob&((z>=1.0)|br); g.add([int(i) for i in np.nonzero(cob&~cima)[0]],1,'REPLACE'); g=body.vertex_groups.new(name='coberto_camisa'); g.add([int(i) for i in np.nonzero(cima)[0]],1,'REPLACE')
for nm_,gr_ in (('esconde pele: calca e tenis','coberto_baixo'),('esconde pele: camisa','coberto_camisa')): md=body.modifiers.new(nm_,'MASK'); md.vertex_group=gr_; md.invert_vertex_group=True
exec(open(S+'/oculos.py',encoding='utf8').read())
arm.hide_viewport=False; arm.hide_set(True); arm.hide_render=True
for s_ in bpy.data.screens:
    for a_ in s_.areas:
        if a_.type=='VIEW_3D':
            sp=a_.spaces[0]; sp.shading.type='MATERIAL'; sp.region_3d.view_location=(0,0,.95); sp.region_3d.view_distance=3.2; sp.region_3d.view_rotation=mathutils.Euler((1.5,0,.35)).to_quaternion()
bpy.ops.file.pack_all(); bpy.ops.wm.save_as_mainfile(filepath=R+'/vestido.blend'); print('W tri',{o.name:sum(len(p.vertices)-2 for p in o.data.polygons) for o in (body,cam,cal,ten)})
