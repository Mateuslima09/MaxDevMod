# The base body's shape: wx's head and arms, wt's bare torso fitted to it, a skull, legs and feet of our own.
import bpy,bmesh,math,sys,numpy as np
from mathutils import Vector
S,F=sys.argv[-2:]
sc=bpy.context.scene
def interp(x,xs,ys): return float(np.interp(x,xs,ys))
def world(o):
    m=o.data.copy(); m.transform(o.matrix_world); return m
def comps(m):
    p=list(range(len(m.vertices)))
    def f(x):
        while p[x]!=x: p[x]=p[p[x]]; x=p[x]
        return x
    for e in m.edges: p[f(e.vertices[0])]=f(e.vertices[1])
    g={}
    for i in range(len(p)): g.setdefault(f(i),[]).append(i)
    return sorted(g.values(),key=len,reverse=True)
def piece(m,keep,weld=3e-4):
    b=bmesh.new(); b.from_mesh(m); b.verts.ensure_lookup_table()
    bmesh.ops.delete(b,geom=[v for v in b.verts if not keep(v)],context='VERTS')
    bmesh.ops.remove_doubles(b,verts=b.verts,dist=weld)
    bmesh.ops.holes_fill(b,edges=[e for e in b.edges if e.is_boundary],sides=0)
    print('V abertas',sum(e.is_boundary for e in b.edges),'nao-manifold',sum(not e.is_manifold for e in b.edges))
    bmesh.ops.triangulate(b,faces=b.faces); bmesh.ops.recalc_face_normals(b,faces=b.faces)
    return b
out=[]
def add(b,name):
    m=bpy.data.meshes.new(name); b.to_mesh(m); b.free(); o=bpy.data.objects.new(name,m); sc.collection.objects.link(o); out.append(o); return o
wx=world(bpy.data.objects['maxdevmod']); g=comps(wx); s0=set(g[0])
def capline(y): return interp(y,[-.06,-.01,.1],[1.667,1.625,1.607])
def head(v):
    x,y,z=v.co
    if v.index not in s0 or abs(x)>.13: return False
    if z<1.462+.28*(y+.03): return False
    if y<.0 and z>1.612:
        d=math.sqrt((x/.0765)**2+((y-.014)/.0945)**2+((z-1.627)/.093)**2)
        if d>1.075: return False
    return z<capline(y)
add(piece(wx,head),'cabeca')
for k in (2,3):
    s=set(g[k]); add(piece(wx,lambda v:v.index in s and not .618<v.co.x<.688),'braco%d'%k)
# the wrist under the watch: the right one, mirrored
s=set(g[3]); w=piece(wx,lambda v:v.index in s and .60<-v.co.x<.71)
for v in w.verts: v.co=(-v.co.x,v.co.y+.0055,v.co.z)
bmesh.ops.reverse_faces(w,faces=w.faces); add(w,'braco_pulso')
# torso of wt
with bpy.data.libraries.load(F+'/tatuado.blend') as (a,b): b.objects=['tatuado']
wt=world(b.objects[0]); s=set(comps(wt)[0])
tb=piece(wt,lambda v:v.index in s and .999<v.co.z<1.50 and abs(v.co.x)<.43)
for v in tb.verts:
    x,y,z=v.co
    z2=interp(z,[1.0,1.30,1.439,1.6],[1.05,1.315,1.437,1.6]); y2=y-interp(z,[.98,1.439],[.03,.012])
    if abs(x)>.2: z2+= -.0; 
    v.co=(x*.985,y2,z2)
tb.normal_update()
bmesh.ops.subdivide_edges(tb,edges=tb.edges[:],cuts=1,use_grid_fill=True,smooth=.6)
add(tb,'tronco')
MU=('vasto_in','vasto_ex','reto','rotula','gem_in','gem_ex','mal_in','mal_ex','tendao')
def ell(name,c,r,rot=None,p=2):
    b=bmesh.new(); bmesh.ops.create_icosphere(b,subdivisions=4,radius=1)
    from mathutils import Euler
    R=Euler([math.radians(a) for a in (rot or (0,0,0))]).to_matrix()
    for v in b.verts: v.co=Vector(c)+R@Vector([v.co[i]*r[i] for i in range(3)])
    return add(b,name)
ell('cranio',(0,.014,1.627),(.0765,.0945,.093)); ell('testa',(0,-.012,1.655),(.064,.064,.056))
def loft(name,rings,n=40):
    # ring: centre, rx, front, back
    b=bmesh.new(); L=[]
    for (cx,cy,cz,rx,rf,rb) in rings:
        L.append([b.verts.new((cx+rx*math.copysign(abs(math.cos(t))**.93,math.cos(t)),cy+(rb if math.sin(t)>0 else rf)*math.copysign(abs(math.sin(t))**.93,math.sin(t)),cz)) for t in [2*math.pi*i/n for i in range(n)]])
    for a,c in zip(L,L[1:]):
        for i in range(n): b.faces.new((a[i],a[(i+1)%n],c[(i+1)%n],c[i]))
    b.faces.new(L[0]); b.faces.new(L[-1]); bmesh.ops.recalc_face_normals(b,faces=b.faces)
    return add(b,name)
Z=[.93,.87,.80,.72,.64,.56,.50,.455,.40,.35,.30,.24,.18,.13,.10,.075]
RX=[.082,.088,.087,.081,.073,.062,.055,.0515,.054,.0555,.052,.044,.036,.0335,.035,.033]
RF=[.070,.080,.084,.083,.077,.066,.059,.050,.046,.045,.043,.039,.036,.035,.038,.045]
RB=[.090,.098,.090,.081,.071,.060,.050,.053,.064,.068,.063,.050,.040,.036,.038,.040]
def cs(z,T): # smooth (Catmull-Rom) reading of a table by height
    zs=Z[::-1]; t=T[::-1]; i=max(0,min(len(zs)-2,int(np.searchsorted(zs,z))-1)); u=(z-zs[i])/(zs[i+1]-zs[i]); u=min(max(u,0),1)
    p=[t[max(i-1,0)],t[i],t[i+1],t[min(i+2,len(t)-1)]]
    return .5*(2*p[1]+(p[2]-p[0])*u+(2*p[0]-5*p[1]+4*p[2]-p[3])*u*u+(3*p[1]-p[0]-3*p[2]+p[3])*u**3)
for sd in (1,-1):
    r=[]
    for z in np.linspace(.93,.075,70):
        cx=interp(z,[.111,.492,.896],[.170,.137,.094]); cy=interp(z,[.111,.30,.492,.70,.896],[.061,.036,.017,.006,.006])
        r.append((sd*cx,cy,z,cs(z,RX),cs(z,RF),cs(z,RB)))
    loft('perna',r)
    # muscles and bones of the leg
    q=lambda n,c,rr,rot=(0,0,0): ell(n,(sd*c[0],c[1],c[2]),rr,(rot[0],sd*rot[1],sd*rot[2]))
    q('vasto_in',(.104,-.018,.58),(.030,.034,.075),(8,6,0)); q('vasto_ex',(.160,-.016,.66),(.030,.036,.13),(6,4,0))
    q('reto',(.122,-.040,.70),(.038,.040,.15),(5,5,0)); q('rotula',(.138,-.027,.500),(.026,.017,.032))
    q('gem_in',(.124,.056,.375),(.034,.042,.095),(-6,4,0)); q('gem_ex',(.164,.055,.388),(.030,.039,.085),(-6,4,0))
    q('mal_in',(.147,.060,.112),(.014,.016,.020)); q('mal_ex',(.199,.066,.102),(.013,.016,.020)); q('tendao',(.172,.090,.13),(.012,.014,.08))
    # foot: from heel (y .115) to toes, turned out as the toe bone is
    ang=math.atan2(.037,.156); fx,fy=math.sin(ang),-math.cos(ang)
    def P(l,w,z): return (.173+fx*l+math.cos(ang)*w,.061+fy*l+math.sin(ang)*w,z)
    deg=math.degrees(ang)
    f=lambda n,l,w,z,rr,rx=0: q(n,P(l,w,z),rr,(rx,0,deg))
    f('calcanhar',-.030,0,.037,(.030,.034,.037)); f('peito1',.035,-.006,.060,(.031,.068,.040),22); f('peito2',.085,-.006,.038,(.037,.062,.029),12)
    f('lateral',.045,.018,.022,(.021,.085,.022)); f('almofada',.128,-.002,.021,(.046,.036,.021)); f('bola',.128,-.027,.021,(.020,.026,.021))
    for (w,l,rw,rl,zz) in ((-.030,.176,.0125,.027,.0125),(-.0085,.180,.0085,.024,.0100),(.0085,.173,.0080,.022,.0095),(.0235,.163,.0075,.020,.0090),(.0370,.150,.0075,.018,.0085)):
        f('dedo',l-.012,w,zz+.001,(rw*.92,rl,zz),6); f('ponta',l+rl*.35,w,zz,(rw,rw*1.2,zz))
loft('quadril',[(0,.004,z,interp(z,[.84,.90,.95,1.0,1.06,1.12],[.150,.170,.169,.160,.148,.140]),interp(z,[.84,.95,1.06,1.12],[.080,.102,.104,.096]),interp(z,[.84,.92,1.0,1.08],[.095,.122,.104,.098])) for z in np.linspace(1.12,.84,30)])
for o in bpy.context.view_layer.objects: o.select_set(False)
for o in list(bpy.data.objects):
    if o not in out: 
        if o.type!='ARMATURE': bpy.data.objects.remove(o)
def remesh(o,vox):
    o.data.remesh_voxel_size=vox; bpy.context.view_layer.objects.active=o
    bpy.ops.object.voxel_remesh()

def join(l,name):
    for o in bpy.context.view_layer.objects: o.select_set(False)
    for o in l: o.select_set(True)
    bpy.context.view_layer.objects.active=l[0]; bpy.ops.object.join(); l[0].name=name; return l[0]
def arr(o):
    m=o.data; n=len(m.vertices); co=np.empty(n*3,np.float64); m.vertices.foreach_get('co',co); e=np.empty(len(m.edges)*2,np.int64); m.edges.foreach_get('vertices',e); return co.reshape(-1,3),e.reshape(-1,2)
def put(o,co): o.data.vertices.foreach_set('co',co.astype(np.float32).ravel()); o.data.update()
def smooth(co,e,w,n):
    # Taubin: no shrinking; w: how much each vertex moves (0..1)
    N=len(co); deg=np.bincount(e.ravel(),minlength=N).clip(1)[:,None]
    for k in range(n):
        for f in (.6,-.61 if n<60 else -.55):
            s=np.stack([np.bincount(e[:,0],co[e[:,1],a],N)+np.bincount(e[:,1],co[e[:,0],a],N) for a in range(3)],1)/deg
            co=co+(s-co)*w[:,None]*f
    return co
fino=[o for o in out if o.name.startswith(('cabeca','braco'))]; grosso=[o for o in out if o not in fino]
for o in grosso: remesh(o,.003)
c=join(grosso,'grosso'); remesh(c,.003)
co,e=arr(c); print('V grosso',len(co))
z=co[:,2]; ft=np.clip((z-.06)/.05,0,1)   # toes keep their shape
w=.12+.88*ft
co=smooth(co,e,w,220)
# plain (shrinking) smoothing where pieces met: groin, hips, knees
hip=np.exp(-((z-.90)/.07)**2)+np.exp(-((z-1.06)/.035)**2); hip=np.clip(hip,0,1)
N=len(co); deg=np.bincount(e.ravel(),minlength=N).clip(1)[:,None]
tr=(z>1.0)
g0=np.clip(hip+.35*ft*(z<.85)+.30*tr+.05,0,1)
for k in range(90):
    s=np.stack([np.bincount(e[:,0],co[e[:,1],a],N)+np.bincount(e[:,1],co[e[:,0],a],N) for a in range(3)],1)/deg
    co+=(s-co)*g0[:,None]*.6
put(c,co)
for o in fino: remesh(o,.0015)
o=join([c]+fino,'alto'); remesh(o,.0016)
# only the biggest piece
co,e=arr(o); print('V alto',len(co))
x,y,z=co.T
neck=np.exp(-((z-(1.470+.28*(y+.03)))/.016)**2)*(np.abs(x)<.1)
arm=np.clip(1-np.abs(np.abs(x)-.37)/.09,0,1)*(z>1.2); pul=np.exp(-((x-.612)/.012)**2)+np.exp(-((x-.695)/.012)**2)
sk=np.clip((z-(np.interp(y,[-.08,-.01,.1],[1.655,1.622,1.604])))/.008,0,1)*(np.abs(x)<.072)
w=np.clip(neck+arm+pul*(z>1.2)+sk+.10,0,1)
N=len(co); deg=np.bincount(e.ravel(),minlength=N).clip(1)[:,None]
for k in range(70):
    s=np.stack([np.bincount(e[:,0],co[e[:,1],a],N)+np.bincount(e[:,1],co[e[:,0],a],N) for a in range(3)],1)/deg
    ww=w if k>5 else np.maximum(w,.4)
    co+=(s-co)*(np.where(w>.15,ww,0) if k>8 else ww)[:,None]*.6
put(o,co); o.data.materials.clear()
bpy.ops.wm.save_as_mainfile(filepath=S+'/alto1.blend')
