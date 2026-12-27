# the pump's nozzle after the owner's sheet -- <out.blend>.  Units: metres; x ahead (the trigger's side), z up along the grip, y its thickness.
import bpy,bmesh,math,sys
from mathutils import Vector as V,Matrix
bpy.ops.wm.read_factory_settings(use_empty=True); sc=bpy.context.scene; U=.0015
p2=lambda x,y,t=0:V(((x-47)*U,t*U,(225-y)*U))
def mat(n):
    return bpy.data.materials.get(n) or bpy.data.materials.new(n)
def poe(me,n,m,liso=True):
    o=bpy.data.objects.new(n,me); sc.collection.objects.link(o); me.materials.clear(); me.materials.append(mat(m))
    for p in me.polygons: p.use_smooth=liso
    return o
def placa(n,m,pts,h,b,buracos=(),t0=0,res=2):
    # an outline filled and given thickness 2h, its edges rounded by b
    c=bpy.data.curves.new(n,'CURVE'); c.dimensions='2D'; c.fill_mode='BOTH'; c.extrude=(h-b)*U; c.bevel_depth=b*U; c.bevel_resolution=res; c.offset=-b*U
    for k in (pts,*buracos):
        s=c.splines.new('POLY'); s.points.add(len(k)-1); s.use_cyclic_u=True
        for q,(x,y) in zip(s.points,k): q.co=((x-47)*U,(225-y)*U,0,1)
    o=bpy.data.objects.new(n,c); sc.collection.objects.link(o); bpy.context.view_layer.update(); me=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o)
    me.transform(Matrix.Translation((0,t0*U,0))@Matrix.Rotation(math.pi/2,4,'X')); bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-6); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(me); bm.free(); return poe(me,n,m)
def cr(pts,k):
    q=[pts[0]*2-pts[1]]+list(pts)+[pts[-1]*2-pts[-2]]; o=[]
    for i in range(1,len(q)-2):
        for j in range(k):
            t=j/k; a,b,c,d=q[i-1:i+3]; o.append(.5*((2*b)+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3))
    return o+[pts[-1]]
def tubo(n,m,C,sec,tampas=(1,1),fecha=False):
    # C centres; sec(i) list of (in the drawing's plane, across it)
    bm=bmesh.new(); L=[]
    for i,c in enumerate(C):
        t=(C[min(i+1,len(C)-1)]-C[max(i-1,0)]).normalized(); y=V((0,1,0)); 
        if abs(t.y)>.9: y=V((1,0,0))
        a=y.cross(t).normalized(); y=t.cross(a).normalized(); L.append([bm.verts.new(c+a*u*U+y*v*U) for u,v in sec(i)])
    k=len(L[0])
    for a,b in zip(L,L[1:]):
        for j in range(k): bm.faces.new((a[j],a[(j+1)%k],b[(j+1)%k],b[j]))
    if tampas[0]: bm.faces.new(L[0][::-1])
    if tampas[1]: bm.faces.new(L[-1])
    bmesh.ops.recalc_face_normals(bm,faces=bm.faces); me=bpy.data.meshes.new(n); bm.to_mesh(me); bm.free(); return poe(me,n,m)
circ=lambda r,k,f=0:[(r*math.cos(2*math.pi*(j+f)/k),r*math.sin(2*math.pi*(j+f)/k)) for j in range(k)]
sup=lambda a,b,k,e=.62:[(a*math.copysign(abs(math.cos(w))**e,math.cos(w)),b*math.copysign(abs(math.sin(w))**e,math.sin(w))) for w in (2*math.pi*j/k for j in range(k))]
def torno(n,m,x,perfil,k,f=0):
    # turned round the vertical axis at x: (y of the drawing, radius)
    return tubo(n,m,[p2(x,y) for y,_ in perfil],lambda i:circ(perfil[i][1],k,f))
# ---- the blue body: shapes run together, softened, then cut down
az=[placa('a1','azul',[(46,113),(66,114),(80,103),(99,113),(101,127),(108,140),(108,177),(80,182),(66,185),(60,192),(38,192),(33,187),(28,180),(27,160),(33,146),(43,116)],19,9,res=4),
    placa('a2','azul',[(80,112),(99,113),(102,127),(116,151),(116,175),(80,181)],13.5,4,res=4),
    placa('a3','azul',[(45,150),(62,150),(62,200),(37,200)],16.5,8,res=4)]
G=[(180,13.3,17),(196,12.2,16),(214,12.2,15.4),(235,12.8,15.6),(252,13.3,16),(261,13.3,16),(262.5,12.3,15)]
az.append(tubo('a4','azul',[p2(48.3-(y-180)*.012,y) for y,_,_ in G],lambda i:sup(G[i][1],G[i][2],32)))
az.append(tubo('a5','azul',[p2(74,140),p2(88.6,109.5),p2(90,106.5)],lambda i:circ((15.5,14.3,13)[i],32)))
az.append(tubo('a6','azul',[p2(40,170),p2(26.5,170),p2(24.5,170)],lambda i:circ((13.5,13.5,12)[i],32)))
for l in (1,-1):
    az.append(placa('r1','azul',[(53,157),(58,157),(60,161),(56,172),(53,186),(53,199),(50,202),(47,199),(47,184),(50,168)],3,.8,t0=l*(17.4),res=2))
    az.append(placa('r2','azul',[(44,215),(47,211),(50,211),(53,215),(53,244),(50,248),(47,248),(44,244)],3,.8,t0=l*(13.4),res=2))
    az.append(placa('r3','azul',[(72,131),(86,104),(91,107),(79,134),(75,135)],4,1,t0=l*(15.8),res=2))
    t=bpy.data.curves.new('t','FONT'); t.body='MAX\nDEV'; t.size=11*U; t.extrude=1.7*U; t.align_x='CENTER'; t.space_line=.85; o=bpy.data.objects.new('t',t); sc.collection.objects.link(o); bpy.context.view_layer.update(); me=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o)
    me.transform(Matrix.Translation(p2(78,150,-l*18.6))@Matrix.Rotation(math.pi if l<0 else 0,4,'Z')@Matrix.Rotation(math.pi/2,4,'X')@Matrix.Rotation(math.radians(22*l),4,'Z')); az.append(poe(me,'t','azul'))
def junta(l,n):
    for x in bpy.context.view_layer.objects: x.select_set(False)
    for x in l: x.select_set(True)
    bpy.context.view_layer.objects.active=l[0]; bpy.ops.object.join(); l[0].name=n; return l[0]
def mods(o):
    me=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); o.modifiers.clear(); o.data=me
    for p in me.polygons: p.use_smooth=True
alto=junta(az,'azul_alto'); r=alto.modifiers.new('r','REMESH'); r.mode='VOXEL'; r.voxel_size=.0008; r.use_smooth_shade=True; s=alto.modifiers.new('s','SMOOTH'); s.factor=.5; s.iterations=3; mods(alto)
alto.data.materials.clear(); alto.data.materials.append(mat('azul')); baixo=alto.copy(); baixo.data=alto.data.copy(); baixo.name='azul_baixo'; sc.collection.objects.link(baixo)
s=baixo.modifiers.new('s','SMOOTH'); s.factor=.5; s.iterations=4; d=baixo.modifiers.new('d','DECIMATE'); d.ratio=2600/(2*len(baixo.data.polygons)); bpy.context.view_layer.update(); mods(baixo)
# ---- the guard: two cheeks with the lever's room between them, closed above and below
ou=[(60,189),(66,183.5),(82,180.5),(110,176),(117,175),(119,180),(119,254),(116,258),(68,262),(61,260),(60,256)]
bu=[(63.5,241),(63.5,195),(67,188),(80,185),(103,181.5),(108,187),(109,196),(109,238),(105,246),(99,249.5),(93,249)]
ps=[]
for l in (1,-1): ps.append(placa('g1','preto',ou,2.2,.9,[bu],t0=l*8.8))
ps.append(placa('g2','preto',[(84,181),(117,176),(118,197),(110,197),(108.6,187),(103,182.5)],7,.6)); ps.append(placa('g3','preto',[(63,243.5),(93,250.5),(100,250.5),(110,244),(110,236),(117.6,236),(117.6,254),(114,257),(66,260.5)],7,.6))
ps.append(placa('g4','preto',[(110,196),(113.4,196),(113.4,238),(110,238)],7,.4))
# the lever: a bent bar, and the flow's catch
AL=cr([p2(98,191),p2(91,190.5),p2(83.5,197),(p2(80.5,207)),p2(84,220),p2(91,235),p2(98,251)],5); ps.append(tubo('l1','preto',AL,lambda i:sup(3.6,6.2,12,.7)))
ps.append(placa('l2','trava',[(91,187),(97,187),(101,193),(104,203),(107,212),(105,213),(99,206),(96,197),(91,194)],3.2,.7))
ps.append(tubo('l3','aco',[p2(95,191,-4.6),p2(95,191,4.6)],lambda i:circ(2,10)))
for l in (1,-1): ps.append(tubo('p1','aco',[p2(67,253,l*8),p2(67,253,l*11.4),p2(67,253,l*12)],lambda i:circ((3.2,3.2,2.2)[i],14)))
ps.append(tubo('p2','aco',[p2(97,121),p2(102.9,121),p2(103.5,121)],lambda i:circ((3,3,2)[i],12)))
# ---- the spout: its foot, the pipe with a wall at the mouth, the spring
E=cr([p2(89.5,107.5),p2(97,93),p2(104.5,79.5),p2(114.5,67),p2(130,56.5),p2(151,45),p2(170.5,34.2)],7); n=len(E)
RO=8.2; dentro=[E[-1],E[-1],E[-3],E[-8]]
ps.append(tubo('b1','aco',E,lambda i:circ(RO,24),(0,0))); fim=(E[-1]-E[-2]).normalized()
ps.append(tubo('b2','aco',[E[-1],E[-1]+fim*.0007,E[-1]+fim*.0008,E[-1]+fim*.0009],lambda i:circ((RO,RO-.5,RO-1.3,RO-1.6)[i],24),(0,0))); ps.append(tubo('b3','furo',[E[-1]+fim*.0009,E[-4]],lambda i:circ(RO-1.6,24),(0,1)))
d0=(E[1]-E[0]).normalized(); ps.append(tubo('b4','aco',[E[0]-d0*.004,E[0]+d0*.008,E[0]+d0*.0093,E[0]+d0*.0094],lambda i:circ((11.6,11.2,10.2,8)[i],24)))
alvo=p2(157.5,41); 
for l in (1,-1): ps.append(tubo('b5','furo',[alvo+V((0,l*(RO-1.2)*U,0)),alvo+V((0,l*(RO+.12)*U,0))],lambda i:circ(1.9,12)))
def em(t):
    f=max(0,min(n-1.001,t)); i=int(f); return E[i].lerp(E[i+1],f-i),(E[i+1]-E[i]).normalized()
def mola(t0,t1,voltas,r):
    C=[]; k=int(voltas*14)
    for j in range(k+1):
        c,t=em(t0+(t1-t0)*j/k); y=V((0,1,0)); a=y.cross(t).normalized(); w=2*math.pi*voltas*j/k; C.append(c+(a*math.cos(w)+y*math.sin(w))*r*U)
    bm=bmesh.new(); L=[]
    for j,c in enumerate(C):
        t=(C[min(j+1,k)]-C[max(j-1,0)]).normalized(); q,_=em(t0+(t1-t0)*j/k); a=(c-q); a=(a-t*a.dot(t)).normalized(); b=t.cross(a); L.append([bm.verts.new(c+(a*x+b*y)*U) for x,y in circ(1.15,6)])
    for a,b in zip(L,L[1:]):
        for j in range(6): bm.faces.new((a[j],a[(j+1)%6],b[(j+1)%6],b[j]))
    bm.faces.new(L[0][::-1]); bm.faces.new(L[-1]); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); me=bpy.data.meshes.new('m'); bm.to_mesh(me); bm.free(); return poe(me,'mola','aco')
ps.append(mola(4.2,24,5,9.4)); ps.append(mola(23.6,25.2,2,9.5))
# ---- the brass swivel, the sleeve, the hose's start
ps.append(torno('c1','latao',48,[(261,11),(263.5,11),(264.5,13),(270.5,13),(271.5,11.4),(273,11.4)],24)); ps.append(torno('c2','latao',48,[(272.4,12),(273.6,14.4),(280.6,14.4),(281.8,12)],6,.5)); ps.append(torno('c3','latao',48,[(281,10.8),(283,10.8),(284,13),(288.8,13),(290,11.4)],8,.5))
ps.append(torno('f1','aco',48,[(289.5,10.6),(291,11.6),(296,11.6),(297,11),(299,11),(300,11.6),(307,11.6),(309,10.8)],20))
hz=[p2(48,306),p2(48,316),p2(48,326)]; ps.append(tubo('m1','borracha',hz,lambda i:circ(9.6,16),(0,1)))
resto=junta(ps,'resto')
for o in (resto,baixo): 
    o.data.use_auto_smooth=True; o.data.auto_smooth_angle=math.radians(40 if o is resto else 65)
print('Q azul alto',len(alto.data.polygons),'baixo',len(baixo.data.polygons),'resto',sum(len(p.vertices)-2 for p in resto.data.polygons)); bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
