# Sitting on the beach chair, for each person (owner 2026-12-27): the ninth gesture, put after the others in `gesture1` (the way
# back up) and `gesture2` (sitting down, then breathing), written straight in the game's .pma files.
#   blender -t 2 -b <player.blend> --python senta_todos.py -- <pis> <old anim dir> <new anim dir> <picture prefix or -> <who>
# Everything is worked out with z up and the person facing -y (C turns it to the game's: y up, facing -z).
import bpy,sys,os,re,struct,math,json,numpy as np
AQUI=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[AQUI,AQUI+'/../bracos',AQUI+'/../bico']; import cadeira
PIS,DE,PARA,FOTO,QUEM=sys.argv[sys.argv.index('--')+1:][:5]; os.makedirs(PARA,exist_ok=True)
src=open(AQUI+'/../bico/outros.py',encoding='utf-8').read(); av=sys.argv; sys.argv=['x','--',PIS,DE,PARA,'']; exec(src.split("mao=[x for x in nn")[0]); sys.argv=av   # nn, pai, R, LV, quat, mat, corpo, le, rot, leva
SOBE,DESCE,VOLTA=52,44,64
C=np.eye(4); C[:3,:3]=[[-1,0,0],[0,0,1],[0,1,0]]
desc={n:[n] for n in nn}
for n in nn:
    p=pai[n]
    while p: desc[p].append(n); p=pai[p]
b1,n1,k1,at1,ix1,F1=le(DE+'/gesture1.pma'); b2,n2,k2,at2,ix2,F2=le(DE+'/gesture2.pma'); assert (n1,n2)==(2384,716) and list(ix1)==list(ix2),(n1,n2)
W0={n:C@m for n,m in corpo(F1[19].astype(float),ix1).items()}
for n in nn: W0[n]=W0[n].copy()
u=lambda v:v/np.linalg.norm(v); V=lambda *a:np.array(a,float); sm=lambda t:(lambda t:t*t*(3-2*t))(max(0,min(1,t)))
rx=lambda g:rot(V(1,0,0),math.radians(g))
class Corpo:
    def __init__(s): s.W={n:m.copy() for n,m in W0.items()}
    def p(s,n): return s.W[n][:3,3].copy()
    def gira(s,n,R_,em=None):
        em=s.p(n) if em is None else em; T=np.eye(4); T[:3,:3]=R_; T[:3,3]=em-R_@em
        for x in desc[n]: s.W[x]=T@s.W[x]
    def aponta(s,n,f,alvo): s.gira(n,leva(s.p(f)-s.p(n),alvo-s.p(n)))
    def ik(s,a,b,c,alvo,polo):
        A=s.p(a); l1=np.linalg.norm(s.p(b)-A); l2=np.linalg.norm(s.p(c)-s.p(b)); d=alvo-A; D=min(np.linalg.norm(d),(l1+l2)*.9995); d=u(d); x=(l1*l1-l2*l2+D*D)/(2*D); p=u(polo-d*(polo@d))
        s.aponta(a,b,A+d*x+p*math.sqrt(max(l1*l1-x*x,0))); s.aponta(b,c,A+d*D)
def polo0(a,b,c): d=u(W0[c][:3,3]-W0[a][:3,3]); k=W0[b][:3,3]-W0[a][:3,3]; k=k-d*(k@d); return u(k)
LADO=(('l_',1),('r_',-1)); hip=(W0['l_upleg'][:3,3]+W0['r_upleg'][:3,3])/2; CX=hip[0]; assert W0['l_upleg'][0,3]>W0['r_upleg'][0,3] and W0['l_toe'][1,3]<W0['l_foot'][1,3]
D0=(W0['l_foot'][1,3]+W0['r_foot'][1,3])/2+.045
REF={}
if QUEM=='base':
    # its helper bones (`bracos/anim_bracos.py`): their reference is of the first rest, D0 what the arms down were in it, the rest now
    import osso_axila as X_
    REF={{'Left':'l','Right':'r'}[l]:{k:np.array(v) for k,v in q.items()} for l,q in json.loads(open(os.environ.get('AXILA',AQUI+'/axila.json')).read()).items()}; G=np.diag([-1.,1,-1,1])
    for q in REF.values():
        for k,v in q.items(): q[k]=v if v.ndim==0 else G@v@G if v.shape[-2:]==(4,4) else G[:3,:3]@v
    M0={l:{x:np.linalg.inv(M) for x,M in X_.move(q,list(q['D0'])).items()} for l,q in REF.items()}
def axilas(s):
    for l,q in REF.items():
        D=lambda:[C@s.W[n]@np.linalg.inv(R[n])@d for n,d in zip(('spine1',l+'_shoulder',l+'_arm',l+'_forearm'),q['D0'])]
        e=X_.estica(q,D())
        if e.any():
            for x in desc[l+'_arm']: s.W[x][:3,3]+=C[:3,:3]@e
        r=X_.move(q,D())
        for x in r: s.W[l+'_'+x.lower()]=C@r[x]@M0[l][x]@R[l+'_'+x.lower()]
P0=dict(alt=.446,fundo=.268,rec=18.,mao=.541,abre=.012)
def senta(t,sopro=0.,**k):
    k={**P0,**AJ,**k}; s=Corpo(); d=sm(t/.78); alvo=hip+(V(CX,D0+k['fundo'],k['alt'])-hip)*d; alvo[1]+=.05*math.sin(math.pi*d)
    for n in desc["hips"]: s.W[n][:3,3]+=alvo-hip
    fr=34*math.sin(math.pi*min(1,t/.86)) if t<.86 else 0; enc=sm((t-.62)/.38); rec=k['rec']
    s.gira('hips',rx(fr*.55-rec*.95*enc),alvo)
    for n,q in (('spine',.2),('spine1',.15),('spine2',.1)): s.gira(n,rx(fr*q-rec*.12*enc*(1 if n=='spine' else -.6)-.45*sopro))
    s.gira('neck',rx(-fr*.25+rec*.35*enc+.5*sopro)); s.gira('head',rx(-fr*.3+rec*.45*enc+.6*sopro))
    for l,x in LADO:
        pe=W0[l+'foot'][:3,3]; p=pe+V(x*k['abre'],-.02,0)*d; po=polo0(l+'upleg',l+'leg',l+'foot'); s.ik(l+'upleg',l+'leg',l+'foot',p,po+(u(V(x*.10,-1,.25))-po)*sm(t/.35))
        T=W0[l+'foot'].copy(); T[:3,3]=s.p(l+'foot'); M=T@np.linalg.inv(s.W[l+'foot'])
        for n in desc[l+'foot']: s.W[n]=M@s.W[n]
        m=sm((t-.22)/.5)
        if m>0:
            livre=s.p(l+'hand'); cot=s.p(l+'forearm')-s.p(l+'arm'); e=u(livre-s.p(l+'arm')); cot=cot-e*(cot@e); cot=u(cot) if np.linalg.norm(cot)>1e-4 else V(0,1,0)
            s.ik(l+'arm',l+'forearm',l+'hand',livre+(V(CX+x*.276,D0+.185,k['mao'])-livre)*m,cot+(u(V(x*.75,.75,-.35))-cot)*m)
            f=u(s.p(l+'index1')-s.p(l+'hand')); g=leva(f,u(f+(u(V(x*-.10,-1,-.13))-f)*m)); s.gira(l+'hand',g)
            def torce():
                f=u(s.p(l+'index1')-s.p(l+'hand')); a=s.p(l+'thumb1')-s.p(l+'hand'); a=u(a-f*(a@f)); q=V(-x,-.25,0); q=u(q-f*(q@f)); return f,math.atan2(f@np.cross(a,q),a@q)*m
            f,g=torce(); s.gira(l+'forearm',rot(s.p(l+'hand')-s.p(l+'forearm'),g*.5)); f,g=torce(); s.gira(l+'hand',rot(f,g))
    if REF: axilas(s)
    return s.W
# the mesh, to fit each body to the cloth
AJ={}; malhas=[o for o in bpy.data.objects if o.type=='MESH' and len(o.vertex_groups)>5]; o=max(malhas,key=lambda o:len(o.data.vertices)); m=o.data; mo=np.array(o.matrix_world); nv=len(m.vertices); co=np.empty(nv*3); m.vertices.foreach_get('co',co); X=np.c_[co.reshape(-1,3),np.ones(nv)]@mo.T
arm_=next(a for a in bpy.data.objects if a.type=='ARMATURE')
def curto(n):
    n=n.split(':')[-1]
    for x,y in (('HandThumb','thumb'),('HandIndex','index'),('HandMiddle','middle'),('HandRing','ring'),('HandPinky','pinky'),('Left','l_'),('Right','r_'),('Fore','fore'),('UpLeg','upleg'),('ToeBase','toe'),('Toe_End','toe_e'),('HeadTop_End','head_e')): n=n.replace(x,y)
    return re.sub(r'[^a-z0-9_]','',n.lower())[:12]
ossos={b.name:(b.name if b.name in nn else curto(b.name)) for b in arm_.data.bones}
gn={g.index:nn.index(ossos[g.name]) for g in o.vertex_groups if ossos.get(g.name) in nn}; PW=np.zeros((nv,len(nn)))
for v in m.vertices:
    for g in v.groups:
        if g.group in gn: PW[v.index,gn[g.group]]+=g.weight
PW/=PW.sum(1,keepdims=True).clip(1e-9)
Ri=[np.linalg.inv(C@R[n]) for n in nn]
B0=np.array(arm_.matrix_world)@np.array(next(b for b in arm_.data.bones if ossos[b.name]=='l_arm').matrix_local); vira=np.eye(4)
if abs(B0[0,3]-(C@R['l_arm'])[0,3])>.05: vira=np.diag([-1.,-1,1,1])
X=X@vira.T
def pele(W): D=np.array([W[n]@i for n,i in zip(nn,Ri)]); return np.einsum('vb,bij,vj->vi',PW,D,X)[:,:3]
print('Q',QUEM,'pose do repouso: erro',round(np.abs(B0[:3,3]*[vira[0,0],vira[1,1],1]-(C@R['l_arm'])[:3,3]).max(),4),'coxa',round(np.linalg.norm(W0['l_upleg'][:3,3]-W0['l_leg'][:3,3]),3))
def folga(W):
    Y=pele(W); x,y,z=Y[:,0]-CX,Y[:,1]-D0,Y[:,2]; k=(abs(x)<.17)&(y>.05)&(y<.36)&(z<.55); a=min(zz-cadeira.assento(yy,xx) for xx,yy,zz in zip(x[k],y[k],z[k]))
    k=(abs(x)<.17)&(z>.42)&(z<.74); T,Z=cadeira.TRAS,cadeira.TOPO; e=(T[0]+(z[k]-T[1])*((Z[0]-T[0])/(Z[1]-T[1]))-y[k]); return a,e.min()
if QUEM!='base':
    for _ in range(4):
        a,e=folga(senta(1)); AJ['alt']=AJ.get('alt',P0['alt'])-(a-.004); AJ['fundo']=AJ.get('fundo',P0['fundo'])+(e+.002)
    a,e=folga(senta(1)); print('Q folga assento',round(a,3),'encosto',round(e,3),{k:round(float(v),3) for k,v in AJ.items()})
nova=[senta(f/SOBE) for f in range(SOBE)]+[senta(1,math.sin(math.tau*f/VOLTA)) for f in range(VOLTA+2)]
volta=[senta(1)]*2+[senta(1-f/DESCE) for f in range(1,DESCE+1)]+[senta(0)]*4
assert max(np.abs(senta(0)[n]-W0[n]).max() for n in nn)<2e-3,max((np.abs(senta(0)[n]-W0[n]).max(),n) for n in nn)
for nome,seq in(('desce',nova[:SOBE+1]),('levanta',volta)):
    q=np.array([[w[n][:3,3] for n in nn] for w in seq]); s=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(s.argmax(),s.shape); print('Q',nome,'maior passo num quadro',round(s.max()*100,1),'cm em',nn[i[1]],'quadro',i[0])
def grava(nome,b,n,k,at,ix,F,seq):
    Z=np.repeat(F[-1:],len(seq),0); lo,hi=np.array(struct.unpack_from('<3f',b,36)),np.array(struct.unpack_from('<3f',b,48)); er=0
    for q,W in enumerate(seq):
        P={x:C@W[x] for x in nn}; w=[Z[q-1] if q else F[-1]][0]
        for x,i in ix.items():
            L=np.linalg.inv(P[pai[x]] if pai[x] else np.eye(4))@P[x]; r,s=quat(L[:3,:3].T); r=-r if r@w[i,4:8]<0 else r; Z[q,i,4:8]=r; Z[q,i,8:11]=L[:3,3]; Z[q,i,11:14]=s
        Y=corpo(Z[q].astype(float),ix); er=max(er,max(np.abs(Y[x][:3,3]-P[x][:3,3]).max() for x in nn)); pp=np.array([Y[x][:3,3] for x in nn]); lo=np.minimum(lo,pp.min(0)); hi=np.maximum(hi,pp.max(0))
    N_=n+len(seq); tempos=np.frombuffer(b,'<f4',n,84); T=np.r_[tempos,np.full(len(seq),tempos[-1],'<f4')].astype('<f4'); o1=84+N_*4; o2=o1+k; fim=o2+N_*k*56
    d=bytearray(b[:84])+T.tobytes()+b[at[1]:at[1]+k]+F.astype('<f4').tobytes()+Z.astype('<f4').tobytes(); struct.pack_into('<I',d,4,N_); struct.pack_into('<iiiii',d,64,84,o1,o2,fim,fim+N_*12); assert len(d)==fim
    struct.pack_into('<10f',d,20,*((lo+hi)/2),np.linalg.norm(hi-lo)/2,*lo,*hi); open(PARA+'/'+nome,'wb').write(d); print('Q',nome,'quadros',n,'->',N_,'erro',round(er*1000,2),'mm','tempos',tempos[0],tempos[-1])
grava('gesture1.pma',b1,n1,k1,at1,ix1,F1,volta); grava('gesture2.pma',b2,n2,k2,at2,ix2,F2,nova)
h=lambda W:W['head'][:3,3]-V(CX,0,0); a,b=h(senta(0)),h(senta(1)); print('Q cabeca desce',round(a[2]-b[2],3),'vai para tras',round(b[1]-a[1],3))
print('Q CADEIRA',QUEM,'direita',round(-CX,4),'atras',round(D0,4))
if FOTO!='-':
    from mathutils import Matrix
    for a in list(o.modifiers): o.modifiers.remove(a)
    sc=bpy.context.scene
    for a in list(sc.objects):
        if a is not o: a.hide_render=True
    for a in [a for a in sc.objects if a.type=='LIGHT']: bpy.data.objects.remove(a)
    for i in range(len(m.materials)): m.materials[i]=cadeira.mat('liso%d'%i,((.55,.33,.22),(.16,.22,.34),(.42,.40,.36),(.12,.12,.13))[i%4],.75)
    o.parent=None; o.matrix_world=Matrix.Identity(4); m.use_auto_smooth=False
    if m.shape_keys: o.shape_key_clear()
    for q in cadeira.faz(1.0): q.location=(CX,D0,0)
    sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.3,.31,.33); w.use_nodes=False; sc.world=w; sc.eevee.use_gtao=True; sc.render.film_transparent=False
    for e,r in ((2.4,(.9,0,-.5)),(1.2,(1.1,0,2.4)),(1.0,(1.2,0,.6))): l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
    c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; c.data.ortho_scale=1.5; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=480; sc.render.resolution_percentage=100
    for i,(W,g,e,z,t) in enumerate(((nova[26],-55,10,.85,1.9),(nova[-1],-35,14,.72,1.75),(nova[-1],-90,4,.62,1.45),(nova[-1],150,14,.62,1.45))):
        m.vertices.foreach_set('co',pele(W).ravel()); m.update(); g,e=math.radians(g),math.radians(e); c.data.ortho_scale=t; c.location=(CX+math.sin(g)*4*math.cos(e),D0+.12-math.cos(g)*4*math.cos(e),z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath='%s_%02d.jpg'%(FOTO,i); bpy.ops.render.render(write_still=True)
