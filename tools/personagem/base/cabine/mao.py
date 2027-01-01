# The driver's right hand from their own eyes, for the cab (owner 2026-12-28: the hands seen eating, drinking and smoking inside;
# 2026-12-29: "a new hand just for this, so it doesn't look odd"): one hand for everyone, from the most detailed of them (wx),
# made smoother, its fingers closed on what's held. Its movements and its shape go to `pele.py`, which gives it each
# person's skin and sleeves.
#   blender -t 2 -b wx_player.blend --python mao.py -- <pis> <old anim dir> <any dir> - maxdevmod <out .npz>
# The body and its tools (IK, skin, the hand's way) are smoking's (`../fumar/fuma_todos.py`), read up to where it makes its own.
import sys,os
AQ_=os.path.dirname(os.path.abspath(__file__)); SAI_=sys.argv[-1]; sys.argv=sys.argv[:-1]
__file__=AQ_+'/../fumar/fuma_todos.py'
exec(open(__file__,encoding='utf-8').read().split("sobe,desce,volta=XIXI; X_n")[0])
E=V(CX,BOCA[1]+.055,BOCA[2]+.075); B_=BOCA-E   # the eyes; the mouth from them
def garra(s,raio,longe=.045):
    # where what's held is: before the palm, by the fingers' middle
    return s.p('r_index1')*.5+s.p('r_hand')*.5+palma(s,'r_')*raio+u(s.p('r_index1')-s.p('r_hand'))*longe
DEDOS=('index','middle','ring','pinky')
def dedos(s,q):
    # each finger closed by its own share, the thumb turned toward them
    f=u(s.p('r_index1')-s.p('r_hand')); eixo=np.cross(f,palma(s,'r_'))
    for d_,k in zip(DEDOS,q):
        for j,g in enumerate((44,52,34)):
            n='r_%s%d'%(d_,j+1)
            if n in s.W: s.gira(n,rot(eixo,math.radians(g*k)))
    s.gira('r_thumb1',rot(f,math.radians(q[4])))
QUEM_E={}
for n in nn:
    if n in desc['r_hand']: QUEM_E.setdefault('thumb' if 'thumb' in n else next((d_ for d_ in DEDOS if d_ in n),'mao'),[]).append(nn.index(n))
# (only the body's own skin: the pump's nozzle and the phone are in that hand too)
PELE=np.zeros(nv,bool)
for p_ in m.polygons:
    n_=(m.materials[p_.material_index].name if m.materials and m.materials[p_.material_index] else '').split('.')[0]
    if (n_=='corpo') if QUEM=='base' else not any(x in n_.lower() for x in ('bico','nozzle','phone','celular')): PELE[list(p_.vertices)]=1
pes_={k:PW[:,v].sum(1) for k,v in QUEM_E.items()}; VE_={k:np.nonzero((p>(.75 if k=='mao' else .6))&PELE)[0] for k,p in pes_.items()}
def pontos(W,k):
    v=VE_[k]; D=np.array([W[n]@i for n,i in zip(nn,Ri)]); return np.einsum('vb,bij,vj->vi',PW[v],D,X[v])[:,:3]
def encaixa(faz,r,chato):
    """How far before the palm it's held and how far each finger closes, for the hand to touch it and not go through: something
    round, `r` its radius, or flat, `r` half as thick (its face to the palm)."""
    def fora(P,R3,c,lado=1):
        d=P-c
        if not chato: d=d-np.outer(d@R3[:,2],R3[:,2]); return np.linalg.norm(d,axis=1)-r
        n=palma_; n=u(n-R3[:,2]*(n@R3[:,2])); return -lado*(d@n)-r
    raio=r; q=[0,0,0,0,0]
    for _ in range(8):
        s,R3,c=faz(raio,q); palma_=palma(s,'r_'); falta=-np.percentile(fora(pontos(s.W,'mao'),R3,c),3)
        raio+=max(-.01,falta+.001)
    for i,d_ in enumerate(DEDOS):
        if d_ not in VE_ or not len(VE_[d_]): continue
        for k in np.arange(0,1.55,.08):
            q[i]=k; s,R3,c=faz(raio,q); palma_=palma(s,'r_')
            if np.percentile(fora(pontos(s.W,d_),R3,c),4)<-.002: q[i]=max(0,k-.08); break
    if chato: print('Q pega raio',round(raio,3),'dedos',[round(float(x),2) for x in q]); return raio,q,r
    melhor=None
    for g in range(-60,75,6):
        q[4]=g; s,R3,c=faz(raio,q); palma_=palma(s,'r_'); e=fora(pontos(s.W,'thumb'),R3,c,-1); p=np.percentile(e,4); nota=(abs(p) if p>-.002 else 5*abs(p))+abs(g)*1e-5
        if melhor is None or nota<melhor[0]: melhor=(nota,g)
    q[4]=melhor[1]; print('Q',QUEM,'pega raio',round(raio,3),'dedos',[round(float(x),2) for x in q],'polegar erro',round(melhor[0],3)); return raio,q
def pose(alvo,f1,pal,cot,pega,q=None,falta=0.):
    s=Corpo(); braco(s,'r_',-1,alvo+falta,cot,u(f1),u(pal),1,pega)
    if REF:
        axilas(s)
        if type(falta) is float: return pose(alvo,f1,pal,cot,pega,q,alvo-pega(s))
    if q: dedos(s,q)
    return s
COT=V(-.62,.1,-.75)
def matriz(R3,p): M=np.eye(4); M[:3,:3]=R3; M[:3,3]=p; return M
def olha(d):   # something standing along z, its z along `d`
    d=u(d); a=u(np.cross(V(0,1,0),d)); return np.c_[a,np.cross(d,a),d]
def anda(t,ks):
    # between the keys (second, value), smooth
    for (a,x),(b,y) in zip(ks,ks[1:]):
        if t<=b: return x+(y-x)*sm((t-a)/(b-a))
    return ks[-1][1]
def tragada(t):
    """One breath of the cigarette, 6 s as the smoke's (`habits.rs`): shown, drawn on, shown again, down."""
    v=anda(t,[(0,0),(.9,0),(1.75,1),(6,1)])*anda(t,[(0,1),(5.1,1),(5.95,0)]); b=anda(t,[(0,0),(2.3,0),(3.1,1),(4.05,1),(4.75,0),(6,0)])
    alvo=mist(mist(E+V(-.20,-.26,-.46),E+V(-.10,-.40,-.13),v),E+B_+V(-.006,-.050,.004),b)
    f1=u(mist(V(.55,-.62,.5),V(.72,-.05,.62),b)); p1=u(mist(V(.75,.45,-.2),V(.16,1,-.10),b))
    s=pose(alvo,f1,p1,COT,entre); p,d=cigarro(s); return s.W,matriz(olha(d),p)
def copo(t,raio,ks_v,ks_b,vira_,q,tudo=0,chato=None):
    v,b=anda(t,ks_v),anda(t,ks_b); R3=rx(-vira_*b)[:3,:3]
    if R3[1,2]<0: R3=R3.T   # its top toward the face
    centro=mist(mist(E+V(-.24,-.30,-.50),E+V(-.115,-.40,-.155),v),E+B_+V(-.004,-.012,.004)-R3@V(0,0,ALTO),b)
    g=.35+.65*b; f1=mist(V(.62,-.72,.12),V(.86,-.42,.05),b); p1=mist(V(.72,.6,-.05),V(.42,.9,-.02),b); K=rx(0)[:3,:3]
    s=pose(centro,f1,p1,mist(COT,V(-.8,.0,-.55),b),lambda s:garra(s,raio,.045 if chato is None else .078),q); c=garra(s,raio,.045 if chato is None else .078)
    if chato is not None:   # the thumb's end on its face, by its near edge
        f_=u(s.p('r_index1')-s.p('r_hand')); n=palma(s,'r_'); n=u(n-R3[:,2]*(n@R3[:,2])); alvo=c-f_*.018+n*(chato+.009)-R3[:,2]*.004
        for _ in range(6):
            for o_ in ('r_thumb1','r_thumb2','r_thumb3'):
                a=s.p(o_); ponta=s.p('r_thumb3')+u(s.p('r_thumb3')-s.p('r_thumb2'))*.026; g=leva(u(ponta-a),u(alvo-a)); s.gira(o_,g)
    return (s,R3,c) if tudo else (s.W,matriz(R3,c))
ALTO=.062
def goles(raio,q):
    def bebe(t,tudo=0):
        global ALTO; ALTO=.062
        # two sips
        return copo(t,raio,[(0,0),(.8,1),(7.2,1),(8,0)],[(0,0),(1.1,0),(1.75,.75),(2.6,1),(3.0,1),(3.7,0),(4.6,0),(5.2,.8),(6.0,1),(6.3,1),(7.0,0)],58,q,tudo)
    return bebe
def morde(raio,q,chato=None):
    def come(t,tudo=0):
        global ALTO; ALTO=.042
        ks=[(0,0)]
        for k in range(3): a=.9+2.7*k; ks+=[(a,0),(a+.55,1),(a+.85,1),(a+1.35,0)]
        return copo(t,raio,[(0,0),(.8,1),(8.4,1),(9.2,0)],ks,38,q,tudo,chato)
    return come
def feito(f,r,chato): return f(*encaixa(lambda raio,q:f(raio,list(q),*([r] if chato else []))(.9,1),r,chato))
bebe=feito(goles,.036,0); come=feito(morde,.030,0); come_fino=feito(morde,.014,1)
FPS=15; J=np.array([[-1.,0,0,0],[0,0,1,0],[0,1,0,0],[0,0,0,1]])@matriz(np.eye(3),-E)
# the shape: what weighs on the arm, once smoother, its picture's places made anew
BR=desc['r_arm']; ib=[nn.index(n) for n in BR]; peso=PW[:,ib].sum(1); import bmesh
bm=bmesh.new(); lu=bm.loops.layers.uv.new('velha'); ld=bm.verts.layers.deform.verify(); vs={}; uv0=m.uv_layers.active.data
for p in m.polygons:
    if min(peso[i] for i in p.vertices)<.35: continue
    def vert(i):
        k=tuple(np.round(X[i,:3]*20000).astype(int))
        if k not in vs:
            v=vs[k]=bm.verts.new(X[i,:3])
            for n,b in enumerate(ib):
                if PW[i,b]>.004: v[ld][n]=PW[i,b]
        return vs[k]
    q=[vert(i) for i in p.vertices]
    if len(set(q))<3: continue
    try: fc=bm.faces.new(q)
    except ValueError: continue
    for l,j in zip(fc.loops,p.loop_indices): l[lu].uv=uv0[j].uv
nova=bpy.data.meshes.new('mao'); bm.to_mesh(nova); mo_=bpy.data.objects.new('mao',nova); bpy.context.scene.collection.objects.link(mo_)
for n in BR: mo_.vertex_groups.new(name=n)
for a in bpy.context.view_layer.objects: a.select_set(False)
mo_.select_set(True); bpy.context.view_layer.objects.active=mo_
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.tris_convert_to_quads(uvs=True); bpy.ops.object.mode_set(mode='OBJECT')
d_=mo_.modifiers.new('s','SUBSURF'); d_.levels=1; bpy.ops.object.modifier_apply(modifier='s')
nova.uv_layers.new(name='nova'); nova.uv_layers.active=nova.uv_layers['nova']; bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.smart_project(angle_limit=math.radians(66),island_margin=.006); bpy.ops.object.mode_set(mode='OBJECT')
nova.calc_loop_triangles(); nova.calc_normals_split() if hasattr(nova,'calc_normals_split') else None
VP=np.array([v.co[:] for v in nova.vertices]); VN=np.array([v.normal[:] for v in nova.vertices]); VW=np.zeros((len(VP),len(BR)))
for v in nova.vertices:
    for g in v.groups: VW[v.index,g.group]+=g.weight
VW/=VW.sum(1,keepdims=True).clip(1e-9); T_=np.array([t_.vertices[:] for t_ in nova.loop_triangles]); L_=np.array([t_.loops[:] for t_ in nova.loop_triangles])
UN=np.array([a.uv[:] for a in nova.uv_layers['nova'].data]); UV_=np.array([a.uv[:] for a in nova.uv_layers['velha'].data])
mov=[]
for f_,dura in ((tragada,6.),(bebe,8.),(come,9.2),(come_fino,9.2)):
    n_=int(round(dura*FPS))+1; seq=[]
    for q in range(n_): W,item=f_(q/FPS); seq.append([J@W[n]@Ri[i] for n,i in zip(BR,ib)]+[J@item])
    seq=np.array(seq); print('Q',f_.__name__,'quadros',n_,'maior passo cm',round(float(np.abs(np.diff(np.einsum('qij,j->qi',seq[:,BR.index('r_hand')],np.r_[W0['r_hand'][:3,3],1]),axis=0)).max()*100),1)); mov.append(seq)
np.savez_compressed(SAI_,P=VP,N=VN,W=VW,T=T_,L=L_,UN=UN,UV=UV_,BR=np.array(BR),**{'j_'+n:(C@R[n])[:3,3] for n in ('r_arm','r_forearm','r_hand')},palma=(C@R['r_hand'])[:3,:3]@PAL['r_'],**{'mov%d'%k:x for k,x in enumerate(mov)})
print('Q feito mao',len(VP),'vertices',len(T_),'triangulos')
