# Hat, glasses, watch: rigid pieces on the head and the left wrist, in the rest pose.
import bpy,sys,math,numpy as np
S=sys.argv[-1]; body=bpy.data.objects['corpo']; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]; sc=bpy.context.scene
n=len(body.data.vertices); R=np.empty(n*3,np.float32); body.data.vertices.foreach_get('co',R); R=R.reshape(-1,3).astype(float)
def img(nm,c):
    h,w=c.shape[:2]; i=bpy.data.images.new(nm,w,h); d=np.ones((h,w,4),np.float32); d[...,:3]=np.clip(c,0,1); i.pixels.foreach_set(d.ravel()); i.filepath_raw=S+'/pecas/'+nm+'.png'; i.file_format='PNG'; i.save(); i.pack(); return i
def mat(nm,im,ro,sp=.3,me=0):
    t=bpy.data.materials.new(nm); t.use_nodes=True; k=t.node_tree; p=k.nodes['Principled BSDF']; i=k.nodes.new('ShaderNodeTexImage'); i.image=im; k.links.new(i.outputs[0],p.inputs[0]); p.inputs['Roughness'].default_value=ro; p.inputs['Specular'].default_value=sp; p.inputs['Metallic'].default_value=me; return t
class M:
    def __init__(s): s.v=[];s.f=[];s.u=[];s.m=[]
    def grade(s,P,U,m=0,fecha=False,vira=False):   # grid of points P[i][j]
        P=np.asarray(P);U=np.asarray(U);a,b=P.shape[:2];o=len(s.v);s.v+=[tuple(p) for p in P.reshape(-1,3)]
        for i in range(a-1):
            for j in range(b if fecha else b-1):
                j1=(j+1)%b; q=[o+i*b+j,o+i*b+j1,o+(i+1)*b+j1,o+(i+1)*b+j]; uv=[U[i][j],(U[i][j1] if j1 else (1,U[i][j][1])),(U[i+1][j1] if j1 else (1,U[i+1][j][1])),U[i+1][j]]
                if vira: q=q[::-1]; uv=uv[::-1]
                s.f.append(q); s.u+=[tuple(x) for x in uv]; s.m.append(m)
    def tubo(s,L,r,uv,m=0,fecha=False,k=6,ch=1.0):
        L=[np.array(p,float) for p in L]; c=len(L); G=[];U=[]
        for i,p in enumerate(L):
            a=L[(i-1)%c] if fecha or i else p; b=L[(i+1)%c] if fecha or i<c-1 else p; t=b-a; t/=np.linalg.norm(t); up=np.array([0,0,1.]) if abs(t[2])<.9 else np.array([0,1.,0]); a1=np.cross(t,up); a1/=np.linalg.norm(a1); a2=np.cross(t,a1)
            G.append([p+a1*r*math.cos(2*math.pi*j/k)+a2*r*ch*math.sin(2*math.pi*j/k) for j in range(k)]); U.append([uv]*k)
        if fecha: G.append(G[0]);U.append(U[0])
        s.grade(G,U,m,True)
    def obj(s,nm,mats,pesos):
        e=bpy.data.meshes.new(nm); e.from_pydata(s.v,[],s.f); l=e.uv_layers.new(name='UVMap'); l.data.foreach_set('uv',np.array(s.u,np.float32).ravel())
        for x in mats: e.materials.append(x)
        e.polygons.foreach_set('material_index',s.m); e.polygons.foreach_set('use_smooth',[True]*len(s.f)); o=bpy.data.objects.new(nm,e); sc.collection.objects.link(o)
        for g,w in pesos.items(): o.vertex_groups.new(name=g).add(list(range(len(s.v))),w,'REPLACE')
        a=o.modifiers.new('a','ARMATURE'); a.object=arm; bpy.data.libraries.write(S+'/pecas/'+nm+'.blend',{o}); print('V',nm,sum(len(x)-2 for x in s.f)); return o
H={'mixamorig:Head':1.0}; rg=np.random.RandomState(2); ss=lambda v,a,b:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
# --- hat
sl=R[(R[:,2]>1.672)&(R[:,2]<1.692)&(np.abs(R[:,0])<.12)]; cy=(sl[:,1].min()+sl[:,1].max())/2; A=np.abs(sl[:,0]).max()+.007; Bb=(sl[:,1].max()-sl[:,1].min())/2+.007; tz=R[np.abs(R[:,0])<.12][:,2].max(); print('V cabeca',cy,A,Bb,tz)
K=48; th=np.linspace(0,2*np.pi,K,endpoint=False); z0=1.676; top=tz+.030-z0
def pt(ra,h,t,abao=0):   # ra: scale of the head's oval; brim width abao
    x=np.sin(t)*(A*ra+abao); y=cy-np.cos(t)*(Bb*ra+abao*(1.0+.12*abs(math.cos(t))))
    z=z0+h; b=abao/.082; z+=.040*b**1.8*math.sin(t)**2*1.0-.013*b**1.5*math.cos(t)**2
    return x,y,z
m=M(); G=[];U=[]
prof=[(1.00,-.004),(1.012,.006),(1.008,.022),(1.004,.026),(.985,.055),(.955,top*.80),(.90,top*.97),(.80,top*1.05),(.62,top*1.06),(.38,top*1.02),(.16,top*.98),(.02,top*.97)]
for i,(ra,h) in enumerate(prof):
    r=[]
    for t in th:
        x,y,z=pt(ra,h,t); u=h/top
        if h>.05: # front pinch and the long crease on top
            pin=ss(u,.35,.95)*math.exp(-((abs(math.sin(t))-.62)/.30)**2)*max(0,math.cos(t))**.7*.016; x-=np.sign(x)*pin
            cr=math.exp(-(x/.024)**2)*ss(u,.86,1.0)*.024; z-=cr; z+=.008*math.cos(t)*ss(u,.5,1)
        z+=-.030*(cy-y)*(1 if y<cy else .4); r.append((x,y,z))
    G.append(r); U.append([(t/(2*np.pi),.42+.50*i/(len(prof)-1)) for t in th])
m.grade(G,U,0,True)
for lado in (0,1):   # brim, above and under
    G=[];U=[]
    for i,w in enumerate((0,.014,.030,.048,.066,.080,.083)):
        r=[]
        for t in th: x,y,z=pt(1.0,-.004-(.0028 if lado else 0)*(1 if i<6 else .5),t,w); z+=-.030*(cy-y)*(1 if y<cy else .4); r.append((x,y,z))
        G.append(r); U.append([(t/(2*np.pi),(.40-.38*i/6)) for t in th])
    m.grade(G,U,0,True,vira=not lado)
n1,n2=1024,512; Y,X=np.mgrid[0:n2,0:n1]/np.array([n2,n1])[:,None,None]; fel=np.zeros((n2,n1))
for f in (2,4,8,1):
    q=rg.rand(n2//f,n1//f); fel+=np.kron(q,np.ones((f,f)))-.5
c=np.ones((n2,n1,3))*np.array([.235,.150,.090]); c*=(1+.10*fel)[...,None]; bd=(Y>.468)&(Y<.553); c[bd]=np.array([.055,.040,.032]); c*=(1-.35*np.exp(-((Y-.462)/.012)**2)-.25*np.exp(-((Y-.560)/.010)**2))[...,None]
c*=(1-.40*np.exp(-((Y-.405)/.02)**2))[...,None]; bo=(Y<.050); c[bo]*=.72; c*=(1-.30*np.exp(-((Y-.055)/.006)**2)*(np.sin(X*2*np.pi*220)>-.3))[...,None]; fv=(np.abs(X-.26)<.012)&bd&(np.abs(Y-.51)<.026); c[fv]=np.array([.62,.55,.40]); c*=(1-.18*ss(Y,.60,.92))[...,None]
m.obj('chapeu',[mat('chapeu',img('chapeu',c),.92,.12)],H)
# --- glasses
f=R[(np.abs(R[:,0])<.007)&(R[:,2]>1.622)&(R[:,2]<1.640)]; yb=f[:,1].min(); br=R[(np.abs(np.abs(R[:,0])-.034)<.014)&(R[:,2]>1.60)&(R[:,2]<1.655)][:,1].min(); y0=min(yb-.004,br-.010); te=np.abs(R[(R[:,2]>1.625)&(R[:,2]<1.648)&(R[:,1]>-.05)&(R[:,1]<-.012)][:,0]).max()+.004; print('V rosto',yb,br,y0,te)
def face(x): return y0+ (abs(x)/.070)**2.2*.016
m=M(); NN=28; P0=(.62,.62,.62)
for s in (1,-1):
    def lente(k,t):
        c_,s_=math.cos(t),math.sin(t); e=2.6; r=(abs(c_)**e+abs(s_)**e)**(-1/e); w=.0275*(1-.13*(s_<0)*abs(s_)); X_=.0350+k*r*c_*w; Z_=1.6215+k*r*s_*.0215+.0012*c_
        return (s*X_,face(X_)-.0022*(1-k*k),Z_)
    T=[2*np.pi*i/NN for i in range(NN)]; m.tubo([lente(1,t) for t in T],.0017,(.25,.25),0,True)
    G=[[lente(k,t) for t in T] for k in (.99,.6,.02)]; m.grade(G,[[(.75,.30+.40*(.5+.5*k*math.sin(t))) for t in T] for k in (.99,.6,.02)],1,True,vira=s>0)
    h=(s*.0628,face(.0628)-.0005,1.6315); m.tubo([h,(s*.0685,face(.0685)+.004,1.6325),(s*te,-.052,1.6335),(s*(te+.001),-.018,1.6345),(s*(te-.001),.012,1.6335),(s*(te-.004),.024,1.624),(s*(te-.006),.031,1.609)],.0016,(.25,.75),0,k=6,ch=1.5)
m.tubo([(-.0085,face(.0085),1.6280),(-.004,y0-.0012,1.6305),(.004,y0-.0012,1.6305),(.0085,face(.0085),1.6280)],.0015,(.25,.25)); m.tubo([(-.016,face(.016),1.6418),(0,y0-.001,1.6424),(.016,face(.016),1.6418)],.0012,(.25,.25))
c=np.ones((256,256,3))*np.array([.10,.09,.085]); c[:,128:]=(np.array([.050,.045,.040])+np.linspace(.09,0,256)[:,None]*np.array([1,.85,.6]))[:,None]; g=mat('oculos',img('oculos',c),.28,.6); l=mat('lente',bpy.data.images['oculos'],.06,.8); m.obj('oculos',[g,l],H)
# --- watch, left wrist
xw=.619; q=(R[:,0]>xw-.016)&(R[:,0]<xw+.016); W=R[q]; cy_,cz_=(W[:,1].min()+W[:,1].max())/2,(W[:,2].min()+W[:,2].max())/2; an=np.arctan2(W[:,2]-cz_,W[:,1]-cy_); ra=np.hypot(W[:,2]-cz_,W[:,1]-cy_)
def raio(a): d=np.abs((an-a+np.pi)%(2*np.pi)-np.pi); w=np.exp(-(d/.28)**2); return (w*ra).sum()/w.sum()
pes={}; vg={g.index:g.name for g in body.vertex_groups}
for i in np.where(q)[0]:
    for g_ in body.data.vertices[int(i)].groups: pes[vg[g_.group]]=pes.get(vg[g_.group],0)+g_.weight
tt=sum(pes.values()); pes={k:v/tt for k,v in pes.items() if v/tt>.02}; tt=sum(pes.values()); pes={k:v/tt for k,v in pes.items()}; print('V pulso',pes)
m=M(); K=36; T=[2*np.pi*i/K for i in range(K)]; perfil=[(-.0100,.0022),(-.0098,.0045),(-.004,.0055),(.004,.0055),(.0098,.0045),(.0100,.0022)]
mr=[raio(a) for a in T]; m.grade([[ (xw+dx,cy_+math.cos(a)*(r+h),cz_+math.sin(a)*(r+h)) for a,r in zip(T,mr)] for dx,h in perfil],[[(i/K,.02+.40*j/5) for i in range(K)] for j in range(6)],0,True)
dorso=np.pi/2; r0=raio(dorso); C0=np.array([xw,cy_,cz_+r0+.0035]); e1,e2=np.array([1.,0,0]),np.array([0,1.,0]); K2=32
an_=lambda r,h,k:(C0+e1*math.cos(k)*r+e2*math.sin(k)*r+np.array([0,0,h])); T2=[2*np.pi*i/K2 for i in range(K2)]
m.grade([[an_(r,h,t) for t in T2] for r,h in ((.0165,-.003),(.0185,.000),(.0188,.0045),(.0172,.0068),(.0158,.0070),(.0154,.0060))],[[(i/K2*.48+.51,.52+.4*j/5) for i in range(K2)] for j in range(6)],1,False)
m.grade([[an_(r,.0060,t) for t in T2+[T2[0]]] for r in (.0154,.0001)],[[(.25+.235*r/.0154*math.sin(t),.74+.235*r/.0154*math.cos(t)) for t in T2+[T2[0]]] for r in (.0154,.0001)],2)
m.tubo([an_(.0186,.0025,np.pi*1.5),an_(.0215,.0025,np.pi*1.5)],.0021,(.75,.75),1)
N=512; Y,X=np.mgrid[0:N,0:N]/N; c=np.ones((N,N,3))*.05; c[Y<.44]=np.array([.085,.055,.040]); c[(Y<.44)]*=(1+.25*(rg.rand(N,N)-.5))[Y<.44][:,None]; c[((np.abs(Y-.05)<.004)|(np.abs(Y-.39)<.004))&(np.sin(X*2*np.pi*60)>-.2)]=np.array([.45,.36,.26])
c[(X>.5)&(Y>.5)]=np.array([.62,.62,.64]); dx,dy=(X-.25)/.235,(Y-.74)/.235; r=np.hypot(dx,dy); a=np.arctan2(dx,dy); d=(r<1.02)&(X<.5)&(Y>.49); c[d]=np.array([.035,.045,.075])
for i in range(60):
    q=i*np.pi/30; w=.030 if i%5==0 else .010; L=np.abs(dx*np.cos(q)-dy*np.sin(q))<w*.8; al=(dx*np.sin(q)+dy*np.cos(q)); c[d&L&(al>(.72 if i%5==0 else .86))&(al<.94)]=np.array([.85,.85,.82])
for q,l1,w in ((np.radians(305),.50,.045),(np.radians(60),.76,.030)): al=dx*np.sin(q)+dy*np.cos(q); c[d&(np.abs(dx*np.cos(q)-dy*np.sin(q))<w)&(al>-.08)&(al<l1)]=.88
c[d&(r<.07)]=.88
i=img('relogio',c); m.obj('relogio',[mat('pulseira',i,.7,.2),mat('caixa',i,.28,.5,.85),mat('mostrador',i,.15,.5)],pes)
