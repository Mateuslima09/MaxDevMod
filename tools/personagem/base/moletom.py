# hoodie, hood down and hood up -- <folder> <in: opened blend with 'mov'> ; <folder of the drawings> <out.blend>
import sys,os,json,bmesh,numpy as np
PASTA,OMB,saida=sys.argv[-3:]; exec(compile(open(PASTA+'/lib.py',encoding='utf-8').read(),'lib','exec'))
from mathutils.kdtree import KDTree
# --- the old open-arms pose, where the cloth is cut
sys.path.insert(0,OMB); import poe_pose; arm.data.pose_position='POSE'; poe_pose.pose(bpy.data.actions.new('vazia'),1)
nb=[b.name for b in arm.data.bones]; D={x:np.array(arm.pose.bones[x].matrix@arm.data.bones[x].matrix_local.inverted()) for x in nb}
mw=np.array(arm.matrix_world); mi_=np.linalg.inv(mw); D={k:mw@v@mi_ for k,v in D.items()}; bo=np.array(base.matrix_world)
assert np.allclose(bo,np.eye(4),atol=1e-5),bo
def mist(w): t=sum(w.values()); return sum(D[k]*(x/t) for k,x in w.items() if k in D)
GW=[pesos(i) if any(g.weight>0 for g in v.groups) else {'mixamorig:Hips':1.} for i,v in enumerate(bm_.vertices)]; P=[V((mist(GW[i])@np.array([*p,1.]))[:3]) for i,p in enumerate(P)]
cam=bvh('camisa'); cal_=bvh('calca'); pel=bvh('corpo','pele_tronco'); sm=lambda t:(lambda u:u*u*(3-2*u))(max(0,min(1,t)))
ik=sorted({i for f in faces('camisa','camisa_gola') for i in f}); kd=KDTree(len(ik)); [kd.insert(P[i],k) for k,i in enumerate(ik)]; kd.balance()
def pw(co,n=8):
    d={}
    for c,k,r in kd.find_n(co,n):
        for b,x in GW[ik[k]].items(): d[b]=d.get(b,0)+x/(r+.006)
    d=dict(sorted(d.items(),key=lambda q:-q[1])[:4]); t=sum(d.values()); return {b:x/t for b,x in d.items()}
def suave(M,n,c0,c1):
    for _ in range(n):
        a=np.roll(M,1,1)+np.roll(M,-1,1) if c1 else np.concatenate([M[:,1:],M[:,-1:]],1)+np.concatenate([M[:,:1],M[:,:-1]],1); b=np.concatenate([M[1:],M[-1:]])+np.concatenate([M[:1],M[:-1]]); M=(M*2+a+b)/6
    return M
# --- trunk and sleeves as radii round their middles
NT=72; TH=[2*math.pi*k/NT for k in range(NT)]; Z=np.arange(.84,1.531,.01); yc=lambda z:.012
def raio(z,t):
    d=V((math.sin(t),-math.cos(t),0)); r=0
    for zz in ([z] if z>1.0 else [z,.93,.96,.99]):
        c=V((0,yc(z),min(1.503,max(.868,zz)))); h=cam.ray_cast(c+d*.42,-d,.42); r=max(r,(h[0]-c).dot(d) if h[0] else (.075 if z>1.4 else .15))
    if z<1.03: c=V((0,yc(z),z)); h=cal_.ray_cast(c+d*.42,-d,.42); r=max(r,(h[0]-c).dot(d)+.003 if h[0] else 0)
    return min(r,(.188 if z>1.15 else .30)/max(1e-3,abs(d.x)))
R=np.array([[raio(z,t) for t in TH] for z in Z]); R=suave(R,5,0,1); ka,kb=9,43
for k in range(ka,kb): u=(k-ka)/(kb-ka); R[k]=np.maximum(R[k],R[ka]*(1-u)+R[kb]*u-.010)
R=suave(R,3,0,1)
def tronco(z,t,mais=0): 
    i=(z-Z[0])/.01; k=int(max(0,min(len(Z)-2,math.floor(i)))); f=max(0,min(1,i-k)); j=t/(2*math.pi)*NT%NT; a=int(j); g=j-a; q=lambda r:r[a%NT]*(1-g)+r[(a+1)%NT]*g; return q(R[k])*(1-f)+q(R[k+1])*f+mais
BAR=.905
def folga(z,t):
    # the cloth is thick; it bags over the ribbed band
    g=.012*(1-sm((z-1.40)/.08)*.35); g+=.013*math.exp(-((z-.945)/.030)**2); g-=.010*(1-sm((z-.895)/.03))
    lado=abs(math.sin(t)); g+=.0030*math.sin(z*95+3.1*math.cos(t))*sm((1.12-z)/.14)*lado; g+=.0022*math.sin(z*60+2*math.sin(3*t))*lado*sm((z-1.05)/.1)*(1-sm((z-1.28)/.05)); return g
pt=lambda z,t,m=0:V((math.sin(t),-math.cos(t),0))*tronco(z,t,m)+V((0,yc(z),z))
X=np.arange(.10,.7001,.01); cen={}
for s in(1,-1):
    for x in X:
        q=[P[i] for i in ik if abs(P[i].x-s*min(x,.638))<.02 and 1.22<P[i].z<1.52] if x>.24 else []
        cen[s,round(x,2)]=np.array([(min(p.y for p in q)+max(p.y for p in q))/2,(min(p.z for p in q)+max(p.z for p in q))/2]) if q else None
    for x in X:
        if cen[s,round(x,2)] is None: cen[s,round(x,2)]=cen[s,.25]
    for _ in range(6):
        c=[cen[s,round(x,2)] for x in X]
        for k in range(1,len(X)-1): cen[s,round(X[k],2)]=(c[k-1]+c[k]*2+c[k+1])/4
NS=40; TS=[2*math.pi*k/NS for k in range(NS)]; RS={}
for s in(1,-1):
    M=[]
    for x in X:
        c=cen[s,round(x,2)]; r=[]
        for t in TS:
            d=V((0,math.cos(t),math.sin(t))); c_=V((s*x,*c)); h=cam.ray_cast(c_+d*.13,-d,.13); r.append(min((h[0]-c_).dot(d) if h[0] else .06,.088))
        M.append(r)
    M=np.array(M); k0=int(round((.25-.10)/.01)); kf=int(round((.638-.10)/.01)); M[kf:]=M[kf]
    for k in range(k0):
        for j,t in enumerate(TS): u=sm((math.sin(t)+.1)/.5); M[k,j]=M[k,j]*u+M[k0,j]*(1-u)
    RS[s]=suave(M,9,0,1)
PUN=.590
def manga(s,x,t,mais=0):
    i=max(0,min(len(X)-1.001,(x-X[0])/.01)); k=int(i); f=i-k; j=t/(2*math.pi)*NS%NS; a=int(j); g=j-a; q=lambda r:r[a%NS]*(1-g)+r[(a+1)%NS]*g; r=q(RS[s][k])*(1-f)+q(RS[s][k+1])*f+mais; c=cen[s,round(X[k],2)]*(1-f)+cen[s,round(X[k+1],2)]*f
    return V((s*x,c[0]+math.cos(t)*r,c[1]+math.sin(t)*r))
def fs(x,t):
    g=.009+.010*math.exp(-((x-.580)/.026)**2)-.006*sm((x-.600)/.02); return g+.0018*math.sin(x*150+2.2*math.cos(t+.6))*(sm((x-.46)/.06))+.0016*math.sin(x*120+1.7*math.sin(t))*math.exp(-((x-.42)/.05)**2)
def solido(L):
    n=len(L[0]); v=[p for r in L for p in r]; f=[(i*n+j,i*n+(j+1)%n,(i+1)*n+(j+1)%n,(i+1)*n+j) for i in range(len(L)-1) for j in range(n)]
    for r in(0,len(L)-1):
        v.append(sum((p for p in L[r]),V())/n); c=len(v)-1; f+=[(c,r*n+(j+1)%n,r*n+j) if r==0 else (c,r*n+j,r*n+(j+1)%n) for j in range(n)]
    return v,f
vv=[];ff=[]
def soma(L):
    v,f=solido(L); n=len(vv); vv.extend(v); ff.extend(tuple(i+n for i in q) for q in f)
soma([[pt(z,t,folga(z,t)) for t in TH] for z in Z])
for s in(1,-1): soma([[manga(s,x,t,fs(x,t)) for t in TS] for x in X if .13<=x<=.65])
m=bpy.data.meshes.new('moletom'); m.from_pydata(vv,[],ff); o=bpy.data.objects.new('moletom',m); sc.collection.objects.link(o)
b=bmesh.new(); b.from_mesh(m)
bmesh.ops.recalc_face_normals(b,faces=b.faces[:]); b.to_mesh(m); b.free()
for x in bpy.data.objects: x.select_set(False)
o.select_set(True); bpy.context.view_layer.objects.active=o; m.remesh_voxel_size=.0065; bpy.ops.object.voxel_remesh(); k=o.modifiers.new('s','SMOOTH'); k.factor=.5; k.iterations=12; bpy.ops.object.modifier_apply(modifier='s'); print('P volume',len(o.data.polygons))
k=o.modifiers.new('d','DECIMATE'); k.ratio=min(1,8600/(2*len(o.data.polygons))); bpy.ops.object.modifier_apply(modifier='d'); m=o.data
# neck, hem and wrists opened
zg=lambda t:1.4365+.0800*sm((1-math.cos(t))/2)**.85
bm=bmesh.new(); bm.from_mesh(m); G=lambda:bm.verts[:]+bm.edges[:]+bm.faces[:]
def corta(co,no): bmesh.ops.bisect_plane(bm,geom=G(),plane_co=co,plane_no=no,clear_outer=True)
corta((0,-.06,1.446),V((0,-.066,.145)).normalized()); corta((0,0,.893),(0,0,-1)); [corta((s*.627,0,0),(s,0,0)) for s in(1,-1)]
CAVA=.185
for s in(1,-1): bmesh.ops.bisect_plane(bm,geom=G(),plane_co=(s*CAVA,0,0),plane_no=(s,0,0))
bmesh.ops.bisect_plane(bm,geom=[g for g in G() if all(abs(v.co.x)<=CAVA+1e-5 for v in (g.verts if not isinstance(g,bmesh.types.BMVert) else [g]))],plane_co=(0,.012,0),plane_no=(0,1,0))
for s in(1,-1):
    a,b_=cen[s,.20],cen[s,.60]; nn=V((-(b_[0]-a[0]),s*.40,0)).normalized(); nn=nn if nn.y>0 else -nn; p0=V((s*.20,a[0],0))
    bmesh.ops.bisect_plane(bm,geom=[g for g in G() if all(v.co.x*s>=CAVA-1e-5 for v in (g.verts if not isinstance(g,bmesh.types.BMVert) else [g]))],plane_co=p0,plane_no=nn)
    for f in bm.faces:
        c=f.calc_center_median()
        if c.x*s>CAVA: f.material_index=2 if s>0 else 3; f.tag=(c-p0).dot(nn)>0
for f in bm.faces:
    c=f.calc_center_median()
    if abs(c.x)<=CAVA: f.material_index=0 if c.y<.012 else 1; f.tag=False
for e in bm.edges:
    l=e.link_faces
    if len(l)==2:
        a,b_=l; zc=cen[1 if e.verts[0].co.x>0 else -1,round(min(.65,max(.10,abs(e.verts[0].co.x))),2)][1]; e.seam=a.material_index!=b_.material_index or (a.material_index>1 and a.tag!=b_.tag and (e.verts[0].co.z+e.verts[1].co.z)/2<zc)
bmesh.ops.triangulate(bm,faces=[f for f in bm.faces if len(f.verts)>4]); bm.to_mesh(m); bm.free()
while len(m.uv_layers): m.uv_layers.remove(m.uv_layers[0])
m.uv_layers.new(name=bm_.uv_layers[0].name); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.unwrap(method='ANGLE_BASED',margin=.01); bpy.ops.object.mode_set(mode='OBJECT')
uv=m.uv_layers[0].data; LADO=1.6; alvo={0:lambda p:(p.x,p.z),1:lambda p:(-p.x,p.z),2:lambda p:(p.z,-p.x),3:lambda p:(-p.z,p.x)}
pai=list(range(len(m.polygons)))
def ac_(a):
    while pai[a]!=a: pai[a]=pai[pai[a]]; a=pai[a]
    return a
em={}
for p in m.polygons:
    for k in p.edge_keys: em.setdefault(k,[]).append(p.index)
seam={tuple(sorted(e.vertices)) for e in m.edges if e.use_seam}
for k,l in em.items():
    if len(l)==2 and tuple(sorted(k)) not in seam: pai[ac_(l[0])]=ac_(l[1])
ilh={}; lay={}
for p in m.polygons: ilh.setdefault(ac_(p.index),[]).append(p.index)
print('P paineis',sorted(((m.polygons[l[0]].material_index,len(l)) for l in ilh.values()),key=lambda q:-q[1])[:8])
for l in sorted(ilh.values(),key=lambda l:-len(l)):
    r=m.polygons[l[0]].material_index; A3=A2=0; U=[];T=[]
    for i in l:
        p=m.polygons[i]; A3+=p.area; q=[uv[j].uv.copy() for j in p.loop_indices]; A2+=abs(sum(q[k].x*q[(k+1)%len(q)].y-q[(k+1)%len(q)].x*q[k].y for k in range(len(q)))/2)
        for j in p.loop_indices: U.append(tuple(uv[j].uv)); T.append(alvo[r](m.vertices[m.loops[j].vertex_index].co))
    k=math.sqrt(A3/max(A2,1e-12)); U=np.array(U)*k; T=np.array(T); cu,ct=U.mean(0),T.mean(0); a=((U-cu)*(T-ct)).sum(); b_=((U-cu)[:,0]*(T-ct)[:,1]-(U-cu)[:,1]*(T-ct)[:,0]).sum(); t=math.atan2(b_,a); W=(U-cu)@np.array([[math.cos(t),-math.sin(t)],[math.sin(t),math.cos(t)]]).T
    if r not in lay: off=np.array([(.36,1.08,.36,1.08)[r]-(W[:,0].min()+W[:,0].max())/2,(.57,.57,.04,.04)[r]-W[:,1].min()]); lay[r]=dict(off=off,caixa=[float(x) for x in(*(W+off).min(0),*(W+off).max(0))])
    W=W+lay[r]['off']; i=0
    for f in l:
        for j in m.polygons[f].loop_indices: uv[j].uv=(W[i][0]/LADO,W[i][1]/LADO); i+=1
# sleeves: rolled out straight from the seam under the arm
for p in m.polygons:
    r=p.material_index
    if r<2: continue
    s=1 if r==2 else -1; q=[]
    for j in p.loop_indices:
        c=m.vertices[m.loops[j].vertex_index].co; x=min(.66,max(.185,abs(c.x))); k=cen[s,round(x,2)]; q.append([math.atan2(c.y-k[0],c.z-k[1]),float(RS[s][int(round((x-.10)/.01))].mean())+.010,abs(c.x)])
    if max(a for a,_,_ in q)-min(a for a,_,_ in q)>math.pi: pos=sum(1 for a,_,_ in q if a>0)*2>=len(q); q=[[a+(2*math.pi if pos and a<-1 else -2*math.pi if not pos and a>1 else 0),R_,x] for a,R_,x in q]
    for j,(a,R_,x) in zip(p.loop_indices,q): uv[j].uv=(((.36 if s>0 else 1.08)+a*R_)/LADO,(.545-(x-.185)*1.08)/LADO)
def onde(x,z,r=0):
    me=min((p for p in m.polygons if p.material_index==r),key=lambda p:(p.center.x-x)**2+(p.center.z-z)**2); q=[uv[j].uv for j in me.loop_indices]; return [round(sum(a.x for a in q)/len(q)*2048),round((1-sum(a.y for a in q)/len(q))*2048)]
lay={'caixas':{str(r):[round(v/LADO*2048) for v in l['caixa']] for r,l in lay.items()},'peitoE':onde(.112,1.30),'peitoD':onde(-.095,1.30),'costas':onde(0,1.30,1),'ombroE':onde(.12,1.40),'px_por_m':2048/LADO}; json.dump(lay,open(PASTA+'/ac_moletom.json','w')); print('P',json.dumps(lay))
for p in m.polygons: p.material_index=0
ec={}
for e in m.edges: ec[tuple(sorted(e.vertices))]=0
for p in m.polygons:
    for k in p.edge_keys: ec[tuple(sorted(k))]+=1
borda=sorted((math.atan2(q.x,-(q.y-.012))%(2*math.pi),q) for q in [m.vertices[i].co.copy() for i in {i for k,n in ec.items() if n==1 for i in k}] if q.z>1.38 and abs(q.x)<.2); print('P borda',len(borda),max(abs(q.x) for _,q in borda))
bt=[a for a,_ in borda]; BO=np.array([[np.interp(2*math.pi*k/72,bt,[q[c] for _,q in borda],period=2*math.pi) for c in range(3)] for k in range(72)])
for _ in range(3): BO=(np.roll(BO,1,0)+2*BO+np.roll(BO,-1,0))/4
def eg(t): j=t/(2*math.pi)*72%72; a=int(j); g=j-a; return V(BO[a%72]*(1-g)+BO[(a+1)%72]*g)
corpo_=BVHTree.FromPolygons([v.co.copy() for v in m.vertices],[tuple(p.vertices) for p in m.polygons])
cel=lambda x0,y0,x1,y1:(x0/LADO,y0/LADO,x1/LADO,y1/LADO)
FORA,DENTRO,RIB,ZIP,COR,PON,FLAG,BOL,TEC=cel(.02,1.38,.56,1.57),cel(.58,1.38,.94,1.57),cel(.96,1.38,1.19,1.57),cel(1.205,1.38,1.245,1.57),cel(1.26,1.38,1.285,1.57),cel(1.295,1.38,1.315,1.57),cel(1.35,1.38,1.45,1.45),cel(1.43,.60,1.57,.80),cel(1.47,1.38,1.57,1.57)
em=lambda c,u,v:(c[0]+(c[2]-c[0])*u,c[1]+(c[3]-c[1])*v)
pc=Peca('moletom_detalhes','ac_moletom',.05,6)
# ribbed band and cuffs, each turned in
def faixa(L,w):
    n=len(L[0]); pc.grade(L,lambda i,j:em(RIB,.02+.96*(j/n*3%1.0000001 if j<n else 1),.04+.92*i/(len(L)-1)),w,True)
def banda(f,q0,q1,sinal):
    pass
nR=72
def tira(anel,perfil,rep):
    # rows of a closed band; each third of the round repeats the ribs' cell
    I=[]
    for q,e in perfil: I.append([anel(q,2*math.pi*k/nR,e) for k in range(nR)])
    ids=[[pc.p(c,pw(c)) for c in r] for r in I]; seg=nR//rep
    for i in range(len(I)-1):
        for j in range(nR):
            k=(j+1)%nR; a=(j%seg)/seg; b_=a+1/seg; v0,v1=[.04+.92*x/(len(I)-1) for x in(i,i+1)]; pc.q([ids[i][j],ids[i][k],ids[i+1][k],ids[i+1][j]],[em(RIB,a,v0),em(RIB,b_,v0),em(RIB,b_,v1),em(RIB,a,v1)])
tira(lambda z,t,e:pt(z,t,e),[(.915,.004),(.9125,.0125),(.905,.0150),(.885,.0135),(.865,.0120),(.848,.0110),(.8445,.0075),(.848,.0035),(.862,.0020)],6)
for s in(1,-1): tira(lambda x,t,e,s=s:manga(s,x,-t*s,e),[(.613,.003),(.615,.0095),(.621,.0110),(.637,.0085),(.657,.0075),(.678,.0070),(.683,.0040),(.678,.0010),(.660,.0000)],3)
def frente(x,z,alt):
    # on the front of the hoodie, `alt` over its cloth or over the band
    h=corpo_.ray_cast(V((x,-.5,z)),V((0,1,0)),.6); y=h[0].y if h[0] else 9
    if z<.915:
        t=math.atan2(x,.17); 
        for _ in range(6): q=pt(z,t,.0145); t+=(x-q.x)/.17
        y=min(y,pt(z,t,.0145).y)
    if y>8: y=frente(x,z-.01,0).y
    return V((x,y-alt,z))
# zip: tape and teeth, and its pull
zt=1.437; ZZ=[zt+(.846-zt)*k/40 for k in range(41)]; fy=[frente(0,z,0).y for z in ZZ]
for _ in range(3): fy=[fy[0]]+[(fy[k-1]+2*fy[k]+fy[k+1])/4 for k in range(1,40)]+[fy[-1]]
L=[]
for z,y in zip(ZZ,fy): L.append([V((x,min(y,frente(x,z,0).y)-a,z)) for x,a in((-.0125,-.002),(-.0115,.0016),(-.0045,.0022),(-.0035,.0036),(.0035,.0036),(.0045,.0022),(.0115,.0016),(.0125,-.002))])
pc.grade(L,lambda i,j:em(ZIP,j/7,(i/40*6)%1.0 if i%1==0 else 0) ,pw,vira=True)
# (its cell repeats along: rewritten with whole repeats)
n=40*7
for k in range(n):
    f,u=pc.f[len(pc.f)-n+k]; i=k//7; a=(i%8)/8; j=k%7; q=[em(ZIP,j/7,a),em(ZIP,(j+1)/7,a),em(ZIP,(j+1)/7,a+.125),em(ZIP,j/7,a+.125)]; q.reverse(); pc.f[len(pc.f)-n+k]=(f,q)
def bloco(c,a,b_,d,cel_,w):
    I=[pc.p(c+V((x*a/2,y*b_/2,z*d/2)),w) for x in(-1,1) for y in(-1,1) for z in(-1,1)]
    for q in((0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3)): pc.q([I[i] for i in q],[em(cel_,.2,.2),em(cel_,.8,.2),em(cel_,.8,.8),em(cel_,.2,.8)])
c=frente(0,1.418,.0058); w=pw(c); bloco(c,.0095,.005,.013,PON,w); bloco(c+V((0,-.0035,-.017)),.0055,.0018,.024,PON,w)
# pouch pocket, a half on each side of the zip
for s in(1,-1):
    L=[]
    for i in range(13):
        z=.902+(1.098-.902)*i/12; xo=.142-.050*sm((z-.955)/.143)**.9
        L.append([frente(s*(.0135+(xo-.0135)*j/9),z,0) for j in range(10)])
    for _ in range(3):
        Y=[[q.y for q in r] for r in L]
        for i in range(1,12):
            for j in range(1,9): L[i][j].y=(Y[i][j]*2+Y[i-1][j]+Y[i+1][j]+Y[i][j-1]+Y[i][j+1])/6
    for i in range(13):
        for j in range(10): bd=min(j,9-j,12-i); L[i][j].y-=.0012 if bd==0 else .0062 if bd==1 else .0075+.0025*math.sin(math.pi*j/9)*math.sin(math.pi*min(1,i/9))
    pc.grade(L,lambda i,j:em(BOL,j/9,i/12),pw,vira=s<0)
# flag on the left sleeve, outside of the arm
BAN=len(pc.v); L=[]
for i in range(11):
    x=.322+.050*i/10; L.append([])
    for j in range(15):
        t=math.pi/2+(.5-j/14)*1.05; q=manga(1,x,t,.05); c=manga(1,x,t,-.03); h=corpo_.ray_cast(q,(c-q).normalized(),.1); L[-1].append((h[0] if h[0] else manga(1,x,t,.012))+(q-c).normalized()*.0024)
pc.grade(L,lambda i,j:em(FLAG,1-j/14,1-i/10),pw)
BAN=(BAN,len(pc.v))
# --- the hood
YH=.012
def gola(t):
    d=V((math.sin(t),-math.cos(t),0)); z=zg(t); h=pel.ray_cast(V((0,YH,z))+d*.3,-d,.3); return ((h[0] if h[0] else V((0,YH,z))+d*.07),d)
NB=72; bas=[gola(2*math.pi*k/NB) for k in range(NB)]; bp=[q[0] for q in bas]
for _ in range(5): bp=[(bp[k-1]+bp[k]*2+bp[(k+1)%NB])/4 for k in range(NB)]
def bg(t): j=t/(2*math.pi)*NB%NB; a=int(j); return bp[a%NB].lerp(bp[(a+1)%NB],j-a)
def pescw(t): return pw(bg(t)+V((math.sin(t),-math.cos(t),0))*.012-V((0,0,.02)),16)
# down: a thick roll round the neck and a pouch on the back
cp=Peca('moletom_capuz','ac_moletom',.05,6); A0=.13; NC=60; L=[];LW=[]
for k in range(NC+1):
    u=k/NC; t=A0+(2*math.pi-2*A0)*u; w=((1-math.cos(t))/2)**1.7; e=sm(min(u,1-u)/.10); d=V((math.sin(t),-math.cos(t),0)); b0=bg(t); a=.55+.45*e
    c0=w*w*.004*math.sin(9*t)
    S_=[(.004,-.022),(.022+.030*w,-.016-.105*w),(.036+.040*w+c0,-.004-.112*w),(.041+.056*w,.014-.066*w),(.036+.052*w,.032-.022*w),(.026+.036*w,.041-.004*w),(.016+.018*w,.037+.002*w),(.009+.004*w,.020-.010*w),(.005,-.006)]
    s_=bez([V((x*a,0,y*a)) for x,y in S_],3); r=[]
    for i,q in enumerate(s_):
        p=b0+d*q.x+V((0,0,q.z)); fora=i<=15
        if fora:
            n_=corpo_.find_nearest(p); f=(p-n_[0]).dot(n_[1]) if n_[0] else 1
            if n_[0] and w>.15 and i<=8 and (p-n_[0]).length<.12: alv=n_[0]+n_[1]*(.004+.0042*i); p=p.lerp(alv,min(1,(w-.15)/.3)*(1-max(0,i-4)/5)); n_=corpo_.find_nearest(p); f=(p-n_[0]).dot(n_[1])
            if n_[0] and f<.004 and (p-n_[0]).length<.09: p=n_[0]+n_[1]*(.004+.0012*min(i,8))
        else:
            n_=pel.find_nearest(p); f=(p-n_[0]).dot(n_[1])
            if f<.003 and (p-n_[0]).length<.03: p=n_[0]+n_[1]*.003
        r.append(p)
    L.append(r); LW.append(pescw(t))
for _ in range(3): L=[L[0]]+[[(L[k-1][i]+L[k][i]*2+L[k+1][i])/4 for i in range(len(L[0]))] for k in range(1,NC)]+[L[-1]]
for _ in range(3): L=[[r[0]]+[(r[i-1]+r[i]*2+r[i+1])/4 for i in range(1,len(r)-1)]+[r[-1]] for r in L]
ns=len(L[0]); ids=[[cp.p(p,LW[k]) for p in r] for k,r in enumerate(L)]; COR_=15
for k in range(NC):
    for i in range(ns-1):
        c=FORA if i<COR_ else DENTRO; v=(lambda i:(i/COR_ if c is FORA else (i-COR_)/(ns-1-COR_))); cp.q([ids[k][i],ids[k][i+1],ids[k+1][i+1],ids[k+1][i]],[em(c,.02+.96*k/NC,.03+.94*v(i)),em(c,.02+.96*k/NC,.03+.94*v(i+1)),em(c,.02+.96*(k+1)/NC,.03+.94*v(i+1)),em(c,.02+.96*(k+1)/NC,.03+.94*v(i))])
for r in(0,-1): 
    q=ids[r][:]; cp.q(q if r else q[::-1],[em(FORA,.5,.5)]*len(q))
# up: over the head
ca=Peca("moletom_capuz_alto","ac_moletom",.05,6,cabeca=True); cb=pts('rosto','cabelo_base','cabelo_fio'); cb=[p for p in cb if p.z>1.56]; lo=[min(p[i] for p in cb) for i in range(3)]; hi=[max(p[i] for p in cb) for i in range(3)]; print('P cabeca',[round(x,3) for x in lo+hi])
cz=(1.60+hi[2])/2-.01; cy=(lo[1]+hi[1])/2+.006; ax=hi[0]+.024; af=cy-lo[1]+.026; at=hi[1]-cy+.034; azt=hi[2]-cz+.030
def cab(t,el):
    ce,se=math.cos(el),math.sin(el); st,ct=math.sin(t),-math.cos(t); e=.90; q=lambda v:math.copysign(abs(v)**e,v); y=(af if ct<0 else at)*q(ct)*max(0,ce)**(.92 if se>0 else .25 if ct>0 else .7); x=ax*q(st)*max(0,ce)**(.92 if se>0 else .35); z=azt*(se if se>0 else se*1.02); 
    if se>0: z+=.012*max(0,1-abs(t-math.pi)/1.3 if abs(t-math.pi)<1.3 else 0)*se*ce
    return V((x,cy+y,cz+z))
E0,E1,FECHA=-.72,math.pi/2,.80; NR=40; NA=56; La=[]; Wa=[]
def elev(s):
    u=(s-.30)/.70
    return E0+(FECHA-E0)*(1-(1-u/.7)**1.7) if u<.7 else FECHA+(E1*.994-FECHA)*(u-.7)/.3
def abre(v,el):
    if v<.0: return .10
    if el>=FECHA-1e-6: return 0.
    k=(el-(-.05))/(FECHA+.05); g=1.06*math.sqrt(max(0,1-max(0,k)**2.3)); return g
for i in range(NR+1):
    s=i/NR; r=[]; rw=[]
    if s<.30: q=s/.30; el=E0; 
    else: q=1; el=elev(s)
    ab=(.13+(abre(1,E0)-.13)*sm(q)**1.2) if q<1 else abre(1,el)
    for j in range(NA+1):
        t=ab+(2*math.pi-2*ab)*j/NA; d=V((math.sin(t),-math.cos(t),0)); t0=.13+(2*math.pi-.26)*j/NA; d0=V((math.sin(t0),-math.cos(t0),0)); b0=eg(t0)+d0*.010+V((0,0,-.014))
        if q<1: a_=b0; c_=cab(t,E0); m1=b0.lerp(c_,.30)+V((0,0,-.006)); p=a_*(1-q)**2+m1*2*q*(1-q)+c_*q*q; p+=d*.004*math.sin(q*9+2*math.sin(2*t))*math.sin(math.pi*q)
        else: p=cab(t,el); p+=d*.0025*math.sin(7*el+3*math.cos(2*t))*max(0,math.cos(el))
        r.append(p); w0=pescw(t0); kk=sm((q-.25)/.75) if q<1 else 1.; w={b_:x*(1-kk) for b_,x in w0.items() if x*(1-kk)>.002}; w['mixamorig:Head']=w.get('mixamorig:Head',0)+kk; w=dict(sorted(w.items(),key=lambda z:-z[1])[:4]); tt=sum(w.values()); rw.append({b_:x/tt for b_,x in w.items()})
    La.append(r); Wa.append(rw)
for _ in range(3):
    La=[La[0]]+[[La[i][j] if j in(0,NA) and False else (La[i][j]*4+La[i-1][j]+La[i+1][j]+La[i][max(0,j-1)]+La[i][min(NA,j+1)])/8 for j in range(NA+1)] for i in range(1,NR)]+[La[-1]]
for i in range(1,NR+1):     # where it's closed in front both ends are one
    if i/NR>.3 and abre(1,elev(i/NR))<1e-6: c=(La[i][0]+La[i][NA])/2; La[i][0]=c.copy(); La[i][NA]=c.copy()
def nor(i,j):
    a=La[min(NR,i+1)][j]-La[max(0,i-1)][j]; b_=La[i][min(NA,j+1)]-La[i][max(0,j-1)]; n=b_.cross(a); c=V((0,cy,min(cz,La[i][j].z))); n=n.normalized() if n.length>1e-9 else (La[i][j]-c).normalized(); return n if n.dot(La[i][j]-c)>=0 else -n
Lb=[[La[i][j]-nor(i,j)*.0085 for j in range(NA+1)] for i in range(NR+1)]; I1=[[ca.p(La[i][j],Wa[i][j]) for j in range(NA+1)] for i in range(NR+1)]; I2=[[ca.p(Lb[i][j],Wa[i][j]) for j in range(NA+1)] for i in range(NR+1)]
def lado(q,ref):
    a,b_,c=[ca.v[i] for i in q[:3]]; return (b_-a).cross(c-a).dot(ref)>0
for i in range(NR):
    for j in range(NA):
        u=[(j,i),(j+1,i),(j+1,i+1),(j,i+1)]; q=[I1[y][x] for x,y in u]; t_=[em(FORA,.02+.96*x/NA,.03+.94*y/NR) for x,y in u]
        if not lado(q,nor(i,j)): q=q[::-1]; t_=t_[::-1]
        ca.q(q,t_); q=[I2[y][x] for x,y in u]; t_=[em(DENTRO,.02+.96*x/NA,.03+.94*y/NR) for x,y in u]
        if lado(q,nor(i,j)): q=q[::-1]; t_=t_[::-1]
        ca.q(q,t_)
    for j in(0,NA):
        if (La[i][0]-La[i][NA]).length+(La[i+1][0]-La[i+1][NA]).length<1e-4: continue
        q=[I1[i][j],I1[i+1][j],I2[i+1][j],I2[i][j]]; t_=[em(FORA,.02,.3+.4*i/NR),em(FORA,.02,.3+.4*(i+1)/NR),em(FORA,.05,.3+.4*(i+1)/NR),em(FORA,.05,.3+.4*i/NR)]; q=q if j==0 else q[::-1]; t_=t_ if j==0 else t_[::-1]
        if not lado(q,V((0,-1,0))): q=q[::-1]; t_=t_[::-1]
        ca.q(q,t_)
# drawstrings out of the hood's edge, lying on the chest
for s in(1,-1):
    C=[bg(s*.42)+V((s*.012,-.030,.006))]; 
    for k in range(15): z=1.425-(1.425-1.205)*k/14; x=s*(.050+.004*math.sin(k*.55+s)); C.append(frente(x,z,.0062))
    C[1]=(C[0]+C[2])/2+V((0,-.004,0)); C=bez(C,2); N=[V((0,-1,0))]*len(C); ww=lambda c:pw(c); n0=len(pc.v); pc.tubo(C[:-3],N[:-3],redondo(.0034,7),COR,ww,rep=0); pc.tubo(C[-4:],N[-4:],redondo(.0040,7),PON,ww,rep=0)
det=pc.faz(ang=60); cap=cp.faz(ang=80); cal=ca.faz(ang=80)
# --- the cloth's weights, then every piece back to the model's own rest, its light halfway between the two poses
for i,v in enumerate(m.vertices): pass
W=[pw(v.co,10) for v in m.vertices]; viz=[set() for _ in m.vertices]
for e in m.edges: a,b_=e.vertices; viz[a].add(b_); viz[b_].add(a)
for _ in range(14):
    N_=[]
    for i,w in enumerate(W):
        d={k:x*.5 for k,x in w.items()}; n=len(viz[i]) or 1
        for j in viz[i]:
            for k,x in W[j].items(): d[k]=d.get(k,0)+.5*x/n
        N_.append(d)
    W=N_
for i,w in enumerate(W):
    w=dict(sorted(w.items(),key=lambda q:-q[1])[:4]); t=sum(w.values())
    for b_,x in w.items(): (o.vertex_groups.get(b_) or o.vertex_groups.new(name=b_)).add([i],x/t,'REPLACE')
m.materials.clear(); m.materials.append(det.data.materials[0].copy()); m.materials[0].name='moletom'
for p in m.polygons: p.use_smooth=True
m.use_auto_smooth=True; m.auto_smooth_angle=math.pi
for q in(o,det,cap,cal):
    a=q.data; a.calc_normals_split(); n0=np.array([l.normal[:] for l in a.loops]); gn={g.index:g.name for g in q.vertex_groups}; M=[]
    for v in a.vertices:
        A_=np.linalg.inv(mist({gn[g.group]:g.weight for g in v.groups if g.weight>0})); M.append(A_); v.co=(A_@np.array([*v.co,1.]))[:3]
    if q is o:
        # the shoulder's cloth, evened with the arm down
        bb=bmesh.new(); bb.from_mesh(a); bb.verts.ensure_lookup_table(); al=[(v,sm((v.co.z-1.30)/.05)*sm((abs(v.co.x)-.09)/.04)) for v in bb.verts if not v.is_boundary]; al=[x for x in al if x[1]>0]
        for _ in range(16):
            nv=[(v,v.co.lerp(sum((e.other_vert(v).co for e in v.link_edges),V())/len(v.link_edges),.5*w_)) for v,w_ in al]
            for v,c in nv: v.co=c
        bb.to_mesh(a); bb.free()
    a.update(); a.calc_normals_split(); n1=np.array([l.normal[:] for l in a.loops]); nn=np.array([M[l.vertex_index][:3,:3]@n0[i] for i,l in enumerate(a.loops)]); nn/=np.linalg.norm(nn,axis=1,keepdims=True); f=(nn+n1); L_=np.linalg.norm(f,axis=1,keepdims=True); f=np.where(L_>.3,f/np.maximum(L_,1e-9),n1); a.normals_split_custom_set(f.tolist())
    print('P',q.name,'pontos',len(a.vertices),'tri',sum(len(p.vertices)-2 for p in a.polygons),'z',round(min(v.co.z for v in a.vertices),3),round(max(v.co.z for v in a.vertices),3),'max ossos',max(len(v.groups) for v in a.vertices))
# the flag lies on the sleeve as it ended up
km=KDTree(len(m.vertices)); [km.insert(v.co,v.index) for v in m.vertices]; km.balance(); sf=BVHTree.FromPolygons([v.co.copy() for v in m.vertices],[tuple(p.vertices) for p in m.polygons]); gm={g.index:g.name for g in o.vertex_groups}
for i in range(*BAN):
    v=det.data.vertices[i]; h=sf.find_nearest(v.co); v.co=h[0]+h[1]*.0024; w={}
    for c,k,r in km.find_n(h[0],4):
        for g in m.vertices[k].groups: w[gm[g.group]]=w.get(gm[g.group],0)+g.weight/(r+.002)
    w=dict(sorted(w.items(),key=lambda q:-q[1])[:4]); t=sum(w.values()); [g_.remove([i]) for g_ in det.vertex_groups]
    for b_,x in w.items(): (det.vertex_groups.get(b_) or det.vertex_groups.new(name=b_)).add([i],x/t,'REPLACE')
# the pouch's tip rests on the back
for k,r in enumerate(ids):
    w_=((1-math.cos(A0+(2*math.pi-2*A0)*k/NC))/2)**1.7
    for i in range(9):
        v=cap.data.vertices[r[i]]; h=sf.find_nearest(v.co); f=(v.co-h[0]).dot(h[1]); lim=.004+.0050*i
        if w_>.25 and f>lim: v.co-=h[1]*(f-lim)*min(1,(w_-.25)/.3)
for q in(cap,):
    a=q.data; a.free_normals_split() if hasattr(a,'free_normals_split') else None; a.update(); a.calc_normals_split(); a.normals_split_custom_set([l.normal[:] for l in a.loops])
# into the one model
for x in bpy.context.view_layer.objects: x.select_set(False)
for q in(o,det,cap,cal): q.select_set(True); q.data.materials[0].name=q.name
base.select_set(True); bpy.context.view_layer.objects.active=base; bpy.ops.object.join(); print('P junto',len(base.data.polygons),[x.name for x in base.data.materials][-4:])
bpy.ops.wm.save_as_mainfile(filepath=saida)
