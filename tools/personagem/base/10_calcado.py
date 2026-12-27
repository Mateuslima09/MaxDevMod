# Flip-flops and leather shoes, both feet, shaped on the body's own feet (rest pose).
import bpy,sys,math,numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
S=sys.argv[-1]; exec(open(S+'/acess.py',encoding='utf8').read().split('# --- hat')[0])
V=[Vector(c) for c in R]; body.data.calc_loop_triangles(); T=BVHTree.FromPolygons(V,[t.vertices[:] for t in body.data.loop_triangles]); GN={g.index:g.name for g in body.vertex_groups}
bw=[{GN[g.group]:g.weight for g in v.groups} for v in body.data.vertices]
def hull(p):
    p=sorted(map(tuple,p)); h=[]
    for seq in (p,p[::-1]):
        l=[]
        for q in seq:
            while len(l)>1 and (l[-1][0]-l[-2][0])*(q[1]-l[-2][1])-(l[-1][1]-l[-2][1])*(q[0]-l[-2][0])<=0: l.pop()
            l.append(q)
        h+=l[:-1]
    return np.array(h)
def anel(p,off,N,liso):   # closed ring round points (s,t), moved out, evened, starting at the toe side
    h=hull(p); c=np.concatenate([h,h[:1]]); L=np.r_[0,np.cumsum(np.hypot(*np.diff(c,axis=0).T))]; u=np.linspace(0,L[-1],N*4,endpoint=False); q=np.stack([np.interp(u,L,c[:,i]) for i in (0,1)],1)
    for i in range(liso): q=(np.roll(q,1,0)+np.roll(q,-1,0)+2*q)/4
    d=np.roll(q,-1,0)-np.roll(q,1,0); d/=np.hypot(d[:,0],d[:,1])[:,None]; q=q+np.stack([d[:,1],-d[:,0]],1)*off
    q=np.roll(q,-int(np.argmax(q[:,0]-.0*np.abs(q[:,1]))),0); c=np.concatenate([q,q[:1]]); L=np.r_[0,np.cumsum(np.hypot(*np.diff(c,axis=0).T))]; u=np.linspace(0,L[-1],N,endpoint=False); return np.stack([np.interp(u,L,c[:,i]) for i in (0,1)],1)
class Pe:
    def __init__(p,s):
        p.s=s; p.lado='Left' if s>0 else 'Right'; q=(R[:,0]*s>0)&(R[:,2]<.030); P=R[q][:,:2]; c=P.mean(0); w,v=np.linalg.eigh(np.cov((P-c).T)); a=v[:,1]; a=a if a[1]<0 else -a; p.a=a; p.b=np.array([-a[1],a[0]]); s0=((P-c)@a).min(); p.o=c+a*s0; p.L=((P-c)@a).max()-s0
        p.q=(R[:,0]*s>0)&(R[:,2]<.13); p.st=np.stack([(R[:,:2]-p.o)@a,(R[:,:2]-p.o)@p.b],1); p.z0=R[q][:,2].min(); p.pe=P=p.st[(R[:,0]*s>0)&(R[:,2]<.035)]
        g='mixamorig:'+p.lado+'ToeBase'; i=np.where((R[:,0]*s>0)&(R[:,2]<.05))[0]; tw=np.array([bw[j].get(g,0)+sum(w for k,w in bw[j].items() if 'Toe' in k and k!=g) for j in i]); ss_=p.st[i,0]; p.gs=np.linspace(0,p.L,30); tb=[tw[np.abs(ss_-x)<.012].mean() if (np.abs(ss_-x)<.012).any() else 0 for x in p.gs]; p.tw=np.convolve(np.pad(tb,2,'edge'),np.ones(5)/5,'valid')
        print('V pe',p.lado,'compr',round(p.L,3),'z0',round(p.z0,4),'dedo',np.round(p.tw[::5],2))
    def w(p,s,t,z): x=p.o+p.a*s+p.b*t; return (x[0],x[1],z)
    def peso(p,c,k):   # k=0: sole (foot and toes by length), k=1: like the skin beside it
        s=float((np.array(c[:2])-p.o)@p.a); t=float(np.interp(s,p.gs,p.tw)); W={'mixamorig:'+p.lado+'Foot':1-t,'mixamorig:'+p.lado+'ToeBase':t}
        if k>0:
            d=np.linalg.norm(R-np.array(c),axis=1); N={}
            for j in np.argsort(d)[:10]:
                for g,w in bw[j].items(): N[g]=N.get(g,0)+w/(d[j]+.004)
            q=sum(N.values()); W={g:W.get(g,0)*(1-k)+N.get(g,0)/q*k for g in set(W)|set(N)}
        return W
def salva(m,nm,mats,W):
    e=bpy.data.meshes.new(nm); e.from_pydata(m.v,[],m.f); l=e.uv_layers.new(name='UVMap'); l.data.foreach_set('uv',np.array(m.u,np.float32).ravel())
    for x in mats: e.materials.append(x)
    e.polygons.foreach_set('material_index',m.m); e.polygons.foreach_set('use_smooth',[True]*len(m.f)); e.use_auto_smooth=True; e.auto_smooth_angle=math.radians(50)
    o=bpy.data.objects.new(nm,e); sc.collection.objects.link(o)
    for i,w in enumerate(W):
        w=dict(sorted(w.items(),key=lambda x:-x[1])[:4]); q=sum(w.values())
        for g,x in w.items():
            if x/q>.004: (o.vertex_groups.get(g) or o.vertex_groups.new(name=g)).add([i],x/q,'REPLACE')
    bpy.context.view_layer.objects.active=o; o.select_set(True); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.normals_make_consistent(inside=False); bpy.ops.object.mode_set(mode='OBJECT')
    a=o.modifiers.new('a','ARMATURE'); a.object=arm; bpy.data.libraries.write(S+'/pecas/'+nm+'.blend',{o}); print('V',nm,sum(len(x)-2 for x in m.f))
def nivel(m,W,p,rings,vs,k=0,mt=0,cap=False):   # rings of (s,t,z) lists
    n0=len(m.v); K=len(rings[0]); m.grade([[p.w(*c) for c in r] for r in rings],[[(j/K,v) for j in range(K)] for v in vs],mt,True); W+=[p.peso(c,k) for c in m.v[n0:]]
    if cap:
        # closed across, one side to the other, so nothing sticks out at the heel
        r=rings[-1]; i0=len(m.v); m.v+=[p.w(*x) for x in r]; W+=[p.peso(x,0) for x in m.v[i0:]]
        for j in range(K//2):
            q=[j,j+1,K-j-1,(K-j)%K]; q=[x for i,x in enumerate(q) if x not in q[:i]]
            if len(q)>2: m.f.append([i0+x for x in q]); m.u+=[(.1+r[x][0]*3,vs[-1]) for x in q]; m.m.append(mt)
rg=np.random.RandomState(4); pes=[Pe(1),Pe(-1)]
# --- flip-flops: the sole lies under the foot, a Y strap over it
m=M(); W=[]
for p in pes:
    K=44; b=anel(p.pe,.007,K,10); top=p.z0+.0035; g=.013
    rr=lambda o,z:[(c[0]+(p.L/2-c[0])*o*.10,c[1]*(1-o*.22),z) for c in b]
    nivel(m,W,p,[rr(.0,top-.0015),rr(-.03,top-.004),rr(-.03,top-g+.003),rr(.02,top-g)],[.30,.25,.10,.04],cap=True); nivel(m,W,p,[rr(0,top-.0015),rr(.05,top)],[.36,.40],cap=True)
    # the gap beside the big toe: the lowest skin across the toes, in the inner half
    larg=p.pe[(p.pe[:,0]>p.L*.72)&(p.pe[:,0]<p.L*.84)][:,1]; med=(larg.min()+larg.max())/2; big=1 if abs(p.w(p.L*.8,larg.max(),0)[0])<abs(p.w(p.L*.8,larg.min(),0)[0]) else -1; hwd=(larg.max()-larg.min())/2; ach=None
    for sg in np.arange(p.L*.78,p.L*.95,.002):
        ts=[med+big*hwd*u for u in np.linspace(-.1,.95,43)]; al=[]
        for t in ts:
            h=T.ray_cast(Vector(p.w(sg,t,.12)),Vector((0,0,-1))); al.append(h[0].z if h[0] else -.01)
        al=np.array(al); fu=[min(al[:i].max(),al[i+1:].max())-al[i] for i in range(3,40)]; i=int(np.argmax(fu))+3
        if fu[i-3]>.005 and ts[i]*0+ (i>8): ach=(sg,ts[i],al[i],fu[i-3]); break
    print('V vao',p.lado,ach); sg,tg,zt,_=ach if ach else (p.L*.85,med+big*hwd*.35,.02,0); sg+=.003
    no=Vector(p.w(sg-.010,tg,0)); h=T.ray_cast(Vector((no.x,no.y,.12)),Vector((0,0,-1))); topo=h[0]+Vector((0,0,.004)); pin=[Vector(p.w(sg-.004,tg,top-.002)),topo.lerp(Vector(p.w(sg-.004,tg,top)),.5),topo]
    n0=len(m.v); m.tubo([tuple(x) for x in pin],.0032,(.5,.62),1,k=8); W+=[p.peso(c,0) for c in m.v[n0:]]
    for ld in (1,-1):
        sf=p.L*.40; lat=p.pe[np.abs(p.pe[:,0]-sf)<.03][:,1]; tf=(lat.max()+.003) if ld>0 else (lat.min()-.003); fim=Vector(p.w(sf,tf,top)); N=16; C=[]
        for i in range(N+1):
            t=i/N; c=topo.lerp(fim,t)+Vector((0,0,.045*math.sin(math.pi*t))); a,nn,_,_=T.find_nearest(c); C.append(a+nn*.003 if t<.93 else a.lerp(fim,(t-.93)/.07)+nn*.003)
        for r in range(12):
            C=[C[0]]+[(C[i-1]+C[i+1])/2 for i in range(1,N)]+[C[-1]]; D=[]
            for i,c in enumerate(C):
                a,nn,_,_=T.find_nearest(c); D.append(a+nn*.003 if (c-a).dot(nn)<.003 else c)
            C=D
        C[-1]=fim-Vector((0,0,.004)); G=[];U=[]
        for i,c in enumerate(C):
            e=(C[min(i+1,N)]-C[max(i-1,0)]).normalized(); a,nn,_,_=T.find_nearest(c); sd=e.cross(nn).normalized(); wd=.0042+.0048*ss(i/N,.02,.45); G.append([c+sd*wd*x+nn*y for x,y in ((-1,0),(-.8,.0022),(0,.0030),(.8,.0022),(1,0),(0,-.0008))]); U.append([(j/6,.50+.40*i/N) for j in range(6)])
        n0=len(m.v); m.grade([[tuple(x) for x in r] for r in G],U,1,True); W+=[p.peso(c,.75) for c in m.v[n0:]]
N_=256; Y,X=np.mgrid[0:N_,0:N_]/N_; c=np.ones((N_,N_,3))*np.array([.045,.050,.060]); c[(Y<.32)]=np.array([.055,.115,.20]); c[(Y>.15)&(Y<.19)]=np.array([.78,.78,.76]); c[(Y>=.32)&(Y<.45)]=np.array([.070,.075,.085]); c*=(1+.10*(rg.rand(N_,N_)-.5))[...,None]; c[Y>.48]=np.array([.055,.115,.20])
i=img('chinelo',c); salva(m,'chinelo',[mat('sola',i,.75,.2),mat('tira',i,.45,.35)],W)
# --- shoes: a taut upper from the sole to the ankle, sole, laces
m=M(); W=[]
for p in pes:
    K=44; b=anel(p.pe,.0065,K,14); zs=p.z0+.020; an=p.st[(R[:,0]*p.s>0)&(R[:,2]>.068)&(R[:,2]<.088)]; an=an[an[:,0]<p.L*.56]; k_=anel(an,.0065,K,8); smin,smax=k_[:,0].min(),k_[:,0].max(); zk=.068+.014*ss((k_[:,0]-smin)/(smax-smin),.3,1)-.0*k_[:,0]
    J=15; G=np.zeros((J,K,3))
    for j in range(J):
        t=j/(J-1)
        for i_ in range(K): q=b[i_]*(1-t)+k_[i_]*t; fr=ss(q[0]/p.L,.35,.7); G[j,i_]=p.w(q[0],q[1],zs+(zk[i_]-zs)*t**(1.0)+.055*math.sin(math.pi*min(1,t*1.15)**.6 if t<.87 else math.pi)*fr)
    for r in range(260):
        L_=np.zeros_like(G); L_[1:-1]=(G[:-2]+G[2:]+np.roll(G,1,1)[1:-1]+np.roll(G,-1,1)[1:-1])/4-G[1:-1]; G=G+L_*.8
        if r%6==5 or r>250:
            for j in range(1,J-1):
                for i_ in range(K):
                    v=Vector(G[j,i_]); a,nn,_,_=T.find_nearest(v)
                    if (v-a).dot(nn)<.0048: G[j,i_]=a+nn*.0048
    for r in range(3): G[1:-1]+=((G[:-2]+G[2:]+np.roll(G,1,1)[1:-1]+np.roll(G,-1,1)[1:-1])/4-G[1:-1])*.5
    c_=G[-1].mean(0); dentro=G[-1]+(c_-G[-1])*np.array([.09,.09,0]); D1=dentro+np.array([0,0,.0015]); D2=dentro-np.array([0,0,.016]); fora_=G[-1]+np.array([0,0,.0015])
    A_=np.concatenate([G,fora_[None],D1[None],D2[None]]); vv=[.36+.52*j/(J-1) for j in range(J)]+[.90,.94,.99]; n0=len(m.v); m.grade(A_,[[(i_/K,v) for i_ in range(K)] for v in vv],0,True); W+=[p.peso(tuple(A_[j,i_]),float(ss(min(j,J-1)/(J-1),.45,.95))) for j in range(len(A_)) for i_ in range(K)]
    rr=lambda o,z:[(c[0]+(o if c[0]>p.L/2 else -o)*min(1,abs(c[0]-p.L/2)/(p.L/2)),c[1]*(1+o*22),z) for c in b]
    nivel(m,W,p,[rr(-.0015,zs+.001),rr(.0022,zs),rr(.0030,zs-.004),rr(.0026,p.z0+.002),rr(-.001,p.z0-.003)],[.29,.26,.22,.08,.03],mt=1,cap=True)
    UP=BVHTree.FromPolygons([Vector(x) for x in A_[:J].reshape(-1,3)],[(j*K+i_,j*K+(i_+1)%K,(j+1)*K+(i_+1)%K,(j+1)*K+i_) for j in range(J-1) for i_ in range(K)])
    def sob(s,t): h=UP.ray_cast(Vector(p.w(s,t,.20)),Vector((0,0,-1))); return h[0]+Vector((0,0,.0016)) if h[0] else None
    tm=lambda s:float(np.mean([(p.pe[np.abs(p.pe[:,0]-s)<.02][:,1]).min(),(p.pe[np.abs(p.pe[:,0]-s)<.02][:,1]).max()]))
    sf=smax+.012; se=p.L*.745; st_=[se+(sf-se)*i/4 for i in range(5)]
    for i_,s in enumerate(st_):
        for sinal in (1,-1):
            hw=.0145+.0015*i_; s2=st_[min(4,i_+1)] if i_<4 else s; cam=[sob(s+(s2-s)*u,tm(s)*(.8)+sinal*hw*(1-2*u)) for u in np.linspace(0,1,7)]; cam=[x+Vector((0,0,.0014*math.sin(math.pi*u)*(sinal>0))) for x,u in zip(cam,np.linspace(0,1,7)) if x]
            if len(cam)>3: n0=len(m.v); m.tubo([tuple(x) for x in cam],.0021,(.5,.32),2,k=6,ch=.75); W+=[p.peso(x,.25) for x in m.v[n0:]]
    no=sob(st_[-1],tm(st_[-1])*.8)
    if no:
        for sg_ in (1,-1):   # bow
            f=[no+Vector((p.b[0]*sg_*x+p.a[0]*y,p.b[1]*sg_*x+p.a[1]*y,z)) for x,y,z in ((0,0,.002),(.009,.005,.003),(.017,.013,.001),(.017,.019,-.003),(.009,.013,-.001),(0,.001,.002))]; n0=len(m.v); m.tubo([tuple(x) for x in f],.0018,(.5,.32),2,k=6); W+=[p.peso(x,.25) for x in m.v[n0:]]
N_=1024; Y,X=np.mgrid[0:N_,0:N_]/N_; nz=sum(np.kron(rg.rand(N_//f,N_//f),np.ones((f,f)))-.5 for f in (2,4,16)); c=np.ones((N_,N_,3))*np.array([.200,.115,.062])*(1+.13*nz)[...,None]
d=np.minimum(X,1-X)   # 0 at the toe, .5 at the heel
def costura(v,l=.62):
    global c
    c*=(1-.45*np.exp(-(v/.0022)**2))[...,None]
    pt=np.exp(-((np.abs(v)-.006)/.0014)**2)*(np.sin((X+Y)*2*np.pi*150)>-.2)*l; c=c*(1-pt[...,None])+np.array([.52,.38,.22])*pt[...,None]
up=(Y>.355); v1=Y-(.565-.55*np.clip(d-.02,0,1)**1.0*0-.9*d); costura(np.where(up&(d<.21),v1,1)); costura(np.where(up,Y-.375,1),.5); costura(np.where(up,Y-.862,1)); costura(np.where(up&(Y<.87),(d-.40)-.10*(Y-.4),1))
c*=(1-.25*np.exp(-((Y-.36)/.03)**2)*up)[...,None]; c*=(1+.16*np.exp(-((d)/.05)**2)*np.exp(-((Y-.50)/.06)**2))[...,None]; c[Y>.895]=np.array([.10,.065,.040]); so=(Y<.30); c[so]=np.array([.62,.55,.43])*(1+.06*nz[so])[:,None]; c[(Y<.115)]=np.array([.085,.065,.05]); c[(Y>.215)&(Y<.25)&(np.sin(X*2*np.pi*110)>0)]*=.72; c[(Y>.30)&(Y<.345)]=np.array([.40,.31,.20])
i=img('sapato',c); salva(m,'sapato',[mat('couro',i,.68,.22),mat('solado',i,.75,.2),mat('cadarco',i,.85,.1)],W)
