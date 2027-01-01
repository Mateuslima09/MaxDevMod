# Smoking while walking, for each person (owner 2026-12-29): the eighth gesture walked with (`Strolled`, crates/plugin
# animation.rs), put after the others in `gwalk1` (raised and lowered), `gwalk2` (a breath, over six of walking's cycles) and
# `gwalk3` (set off with, stopped with), written straight in the game's .pma files. The legs, the back and the left arm are
# walking's, setting off's (`go`) and stopping's (`settle`); the right arm and the head at the mouth are `fuma_todos.py`'s.
#   blender -t 2 -b <player.blend> --python fuma_andando.py -- <pis> <first gestures' dir> <new anim dir> <picture prefix or -> <who>
#   env ANIM: the game's own anim dir (walk, go, settle); GW: the untouched gwalk1..3; TAB: where the cigarette's table goes
import os
AQ=os.path.dirname(os.path.abspath(__file__)); t_=open(AQ+'/fuma_todos.py',encoding='utf-8').read().split('sobe,desce,volta=XIXI; X_n=')[0]; exec(t_)
from functools import lru_cache
ANIM,GW,TAB=os.environ['ANIM'],os.environ['GW'],os.environ['TAB']
def arq(p): b,n,k,at,ix,F=le(p); return n,ix,F.astype(float)
NW,IW,FW=arq(ANIM+'/walk.pma'); NG,IG,FG=arq(ANIM+'/go.pma'); NS,IS,FS=arq(ANIM+'/settle.pma'); CYC=NW-1
SIDE=dict(woman=.5275,obra=.5250,gordinho=.4975).get(QUEM,.4950)
BR=[n for n in nn if n in desc['r_shoulder'] or n.startswith('r_') and not any(k in n for k in ('leg','foot','toe'))]
CABE=desc['neck']; LEGS=[n for n in nn if any(k in n for k in ('leg','foot','toe','hips'))]
def loc(W): return {n:np.linalg.inv(W[pai[n]] if pai[n] else np.eye(4))@W[n] for n in nn}
def qv(m): q,s=quat(m[:3,:3].T); return q
def mix(a,b,w):
    if w<=0: return a.copy()
    if w>=1: return b.copy()
    p,q=qv(a),qv(b); d=p@q; q=q if d>=0 else -q; o_=math.acos(min(1,abs(d))); r=p*(1-w)+q*w if o_<1e-4 else (p*math.sin((1-w)*o_)+q*math.sin(w*o_))/math.sin(o_); r=r/np.linalg.norm(r)
    sa,sb=np.linalg.norm(a[:3,:3],axis=0),np.linalg.norm(b[:3,:3],axis=0); return mat(np.r_[0,0,0,0,r,a[:3,3]*(1-w)+b[:3,3]*w,sa*(1-w)+sb*w])
def zup(F,ix,i): return {n:C@M for n,M in corpo(F[i],ix).items()}
# (`C` is outside the root's own: a pose's locals are the same in both spaces but the root's)
def monta(L):
    W={}
    for n in nn: W[n]=(W[pai[n]] if pai[n] else np.eye(4))@L[n]
    return W
def mixL(A,B,w): return {n:mix(A[n],B[n],w(n) if callable(w) else w) for n in nn}
LW=[loc(zup(FW,IW,i)) for i in range(NW)]; L0=loc(W0)
def anda(f): f=f%CYC; i=int(f); return mixL(LW[i],LW[i+1],f-i) if f-i>1e-6 else {n:LW[i][n].copy() for n in nn}
@lru_cache(None)
def braco_de(t,b,cab_):
    W,_=fuma(t,b,0.,cab_); I=np.linalg.inv(W['spine2']); return {n:I@W[n] for n in set(BR)|set(CABE)}
def pose(L,beta,st=0.,fase=0.,t=1.,passo=1.,arm=None):
    """`L` the body, the arm `beta` frames into a breath, `st` how much standing's own breathing shows, `fase` walking's cycle."""
    c=ciclo(beta%CICLO); s=Corpo(); s.W=monta(L)
    for n,q in (('spine',.3),('spine1',.4),('spine2',.4)): s.gira(n,rx(-1.3*q*c['sopro']*st))
    proprio={n:np.linalg.inv(s.W['spine2'])@s.W[n] for n in set(BR)|set(CABE)}; A=braco_de(round(t,4),round(c['b'],4),round(c['cabeca']*st,4)); S2=s.W['spine2'].copy()
    for n in BR: s.W[n]=S2@A[n]
    # the head as it is walking, and as the hand finds it at the mouth
    w=max(sm(c['b']/.75),st); cb={n:np.linalg.inv(np.eye(4) if n=='neck' else proprio[pai[n]])@proprio[n] for n in CABE}; ca={n:np.linalg.inv(np.eye(4) if n=='neck' else A[pai[n]])@A[n] for n in CABE}
    for n in CABE: s.W[n]=(S2 if n=='neck' else s.W[pai[n]])@mix(cb[n],ca[n],w)
    g=1.6*passo*(1-sm(c['b']/.6))*sm(t)*math.sin(2*math.tau*fase-.9)
    if abs(g)>1e-6:
        T=np.eye(4); T[:3,:3]=rx(g); a=s.p('r_arm'); T[:3,3]=a-T[:3,:3]@a
        for n in desc['r_arm']: s.W[n]=T@s.W[n]
    return s
beta_de=lambda f:f/CYC*30
com=lambda f:pose(anda(f),beta_de(f),fase=f/CYC)
tarde=lambda t:(lambda n:sm((t-(.08 if 'fore' in n else .16 if any(k in n for k in ('hand','thumb','index','middle','ring','pinky')) else 0))/.84))
def bloco(a,n,d,faz): return [faz(i,min(1,max(0,i/n))) for i in range(-a,n+d)]
def sobe_(p,n,desce=False):
    f0=p*CYC/8
    def faz(i,t):
        L=anda(f0+i); K=com((f0+i)%CYC); k=loc(K.W); w=tarde(1-t if desce else t) if not desce else (lambda n:1-tarde(t)(n)); s=Corpo(); s.W=monta({n:mix(L[n],k[n],w(n)) if n in BR or n in CABE else k[n] for n in nn}); return s
    return bloco(4,n,6,faz)
GO_N,STOP_N=14,26; f_,GO_AT=SIDE*CYC,[]
for i in range(GO_N):
    if i: f_+=(1+.5*(sm((i-1)/(GO_N-1))+sm(i/(GO_N-1))))/2
    GO_AT.append(f_)
GOL=[loc(zup(FG,IG,7+i)) for i in range(GO_N)]; SL=[[loc(zup(FS,IS,p*44+6+i)) for i in range(STOP_N)] for p in range(16)]
dist=lambda a,b,ns:max(np.linalg.norm(monta(a)[n][:3,3]-monta(b)[n][:3,3]) for n in ns)
print('Q emendas: sair comeca %.3f acaba %.3f; parar comeca %.3f acaba %.3f m'%(dist(GOL[0],L0,LEGS),dist(GOL[-1],anda(GO_AT[-1]),LEGS),max(dist(SL[p][0],anda(p*CYC/16),LEGS) for p in range(16)),max(dist(SL[p][-1],L0,LEGS) for p in range(16))))
# The left arm of someone whose setting off and stopping were made with another walk (the fat man): from standing to walking and back.
BL=[n for n in nn if n.startswith('l_') and n not in LEGS]; e_=(dist(GOL[0],L0,BL),dist(GOL[-1],anda(GO_AT[-1]),BL),max(dist(SL[p][0],anda(p*CYC/16),BL) for p in range(16)),max(dist(SL[p][-1],L0,BL) for p in range(16)))
print('Q emendas do braco esquerdo %.3f %.3f %.3f %.3f m'%e_)
if max(e_)>.08:
    for i in range(GO_N): a_=anda(GO_AT[i]); GOL[i].update({n:mix(L0[n],a_[n],sm(i/(GO_N-1))) for n in BL})
    for p in range(16):
        for i in range(STOP_N): t=i/(STOP_N-1); a_=anda(p*CYC/16+i*(1-.5*t)); SL[p][i].update({n:mix(a_[n],L0[n],sm(t)) for n in BL})
CIMA=[72+6*k for k in range(14)]                        # setting off with the hand up, at these frames of a breath
N0,N1=24,81                                             # and stopping: these sixteenths of the six cycles
def fase_sair(b):                                       # the whole cycles after which walking goes on
    e=GO_AT[-1]/CYC; return e+(0 if b is None else max(0,round((b+13)/30-e)))
def sair(b,levantado=None):
    e=fase_sair(b); b0=0 if b is None else b
    def faz(i,t):
        if i<=0: return pose(L0 if i<0 else GOL[0],b0,st=1,t=1 if levantado is None else levantado/34,passo=0)
        if i>=GO_N-1: return com(e*CYC+i-(GO_N-1))
        t=i/(GO_N-1); q=sm(t); fim=beta_de(e*CYC-(GO_AT[-1]-GO_AT[i])); L=mixL(L0,GOL[i],1) if i>3 else mixL(L0,GOL[i],i/3)
        return pose(L,fim if b is None else (b+i)*(1-q)+fim*q,st=1-q,fase=GO_AT[i]/CYC,passo=q,t=1 if levantado is None else levantado/34+(1-levantado/34)*q)
    return bloco(4,GO_N,4,faz)
def parar(p,b):
    """From the sixteenth `p` of walking's cycle; `b` of a breath, or at rest."""
    f0=p*CYC/16
    def faz(i,t):
        be=(b or 0)+max(i,0) if b is not None else 0
        if i<=0: return com((0 if b is None else round(b/30*16-p)//16*CYC)+f0+i) if b is not None else pose(anda(f0+i),0,fase=(f0+i)/CYC)
        if i>=STOP_N-1: return pose(L0,be,st=1,passo=0)
        t=i/(STOP_N-1); q=sm(t); return pose(mixL(SL[p][i],L0,lambda n:sm((t-.7)/.3) if n in LEGS else sm(t)),be,st=q,fase=(f0+i*(1-.5*t))/CYC,passo=1-q)
    return bloco(4,STOP_N,6,faz)
um=[x for p in range(8) for x in sobe_(p,24)]+[x for p in range(8) for x in sobe_(p,22,True)]
dois=[com(k) for k in range(192)]
sai=[sair(None,6*k) for k in range(1,6)]+[sair(None)]+[sair(b) for b in CIMA]
para=[parar(p,None) for p in range(16)]+[parar(n%16,n/16*30) for n in range(N0,N1+1)]
tres=[x for v in sai+para for x in v]
def passo_(seq,nome):
    q=np.array([[s.W[n][:3,3] for n in nn] for s in seq]); d=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(d.argmax(),d.shape); return d.max()*100,nn[i[1]],int(i[0]),nome
pr=lambda x:'%.1f cm em %s, quadro %d (%s)'%x
own=[Corpo() for _ in range(CYC+1)]
for i,s in enumerate(own): s.W=monta(anda(i))
print('Q o proprio andar',pr(passo_(own,'andar'))); print('Q com ele',pr(passo_(dois[:6*CYC+1]+dois[:1],'ciclo inteiro')))
blocos=lambda v,k:[v[i:i+k] for i in range(0,len(v),k)]
print('Q levantar',pr(max(passo_(b,str(i)) for i,b in enumerate(blocos(um[:272],34))))); print('Q abaixar',pr(max(passo_(b,str(i)) for i,b in enumerate(blocos(um[272:],32)))))
print('Q sair',pr(max(passo_(b,str(i)) for i,b in enumerate(sai)))); print('Q parar',pr(max(passo_(b,str(i)) for i,b in enumerate(para))))
for nome,seq,n_ in (('gwalk1.pma',um,3296),('gwalk2.pma',dois,448),('gwalk3.pma',tres,5198)):
    b,n,k,at,ix,F=le(GW+'/'+nome); assert n==n_,(nome,n); grava(nome,b,n,k,at,ix,F,[s.W for s in seq])
# the cigarette's places (`stroll_smoke/<prefix>.bin`): the mouth, then each frame raised, walked with, set off and stopped with
def boca(s): return ((s.W['head']@np.linalg.inv(W0['head']))@np.r_[BOCA,1])[:3]
jogo=lambda v:[round(float(-v[0]*1000)),round(float(v[2]*1000)),round(float(v[1]*1000))]
o_=np.mean([boca(s) for s in dois[:6*CYC]],0); T=[jogo(o_)+[0,0,0]]
for s in um[:272]+dois+tres: p,d=cigarro(s); T.append(jogo(p)+jogo(d))
np.array(T,'<i2').tofile(TAB); d=[np.linalg.norm(entre(s)-boca(s)) for s in dois[:6*CYC]]; print('Q tabela',len(T),'cigarro-boca',round(min(d),3),'no quadro',int(np.argmin(d)))
if FOTO!='-':
    from mathutils import Matrix,Vector
    for a in list(o.modifiers): o.modifiers.remove(a)
    sc=bpy.context.scene
    for a in list(sc.objects):
        if a is not o: a.hide_render=True
    for a in [a for a in sc.objects if a.type=='LIGHT']: bpy.data.objects.remove(a)
    for i in range(len(m.materials)): m.materials[i]=cadeira.mat('liso%d'%i,((.55,.33,.22),(.16,.22,.34),(.42,.40,.36),(.12,.12,.13))[i%4],.75)
    o.parent=None; o.matrix_world=Matrix.Identity(4); m.use_auto_smooth=False
    if m.shape_keys: o.shape_key_clear()
    bpy.ops.mesh.primitive_cylinder_add(radius=.005,depth=.084); cg=bpy.context.object; cg.data.materials.append(cadeira.mat('cig',(.95,.95,.92),.8))
    sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.3,.31,.33); w.use_nodes=False; sc.world=w; sc.render.film_transparent=False
    for e,r in ((2.4,(.9,0,-.5)),(1.2,(1.1,0,2.4)),(1.0,(1.2,0,.6))): l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
    c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=420; sc.render.resolution_percentage=100
    for i,(s,g,e,z,t) in enumerate(((dois[8],-40,6,.95,2.),(dois[int(CYC*2.6)],-40,6,.95,2.),(dois[int(CYC*3.7)],-40,6,.95,2.),(dois[int(CYC*3.7)],-90,4,1.45,.8),(sai[12][12],-40,6,.95,2.),(para[16+30][16],-40,6,.95,2.),(um[14],-40,6,.95,2.),(para[3][16],-90,4,.95,2.))):
        m.vertices.foreach_set('co',pele(s.W).ravel()); m.update(); p,d=cigarro(s); cg.location=p+d*.017; cg.rotation_mode='QUATERNION'; cg.rotation_quaternion=Vector(d).to_track_quat('Z','Y')
        g,e=math.radians(g),math.radians(e); c.data.ortho_scale=t; c.location=(CX+math.sin(g)*4*math.cos(e),D0-.05-math.cos(g)*4*math.cos(e),z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath='%s_%02d.jpg'%(FOTO,i); bpy.ops.render.render(write_still=True)
