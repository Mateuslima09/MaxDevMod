import bpy, math, sys
from mathutils import Vector
noite=sys.argv[-1]=='noite'
out=sys.argv[sys.argv.index('--')+1]; samples=int(sys.argv[sys.argv.index('--')+2])
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
F='C:/Windows/Fonts/'
def font(n): return bpy.data.fonts.load(F+n)
fb=font('arialbd.ttf'); fi=font('ariblk.ttf'); fd=font('consolab.ttf')
def mat(n,c,rough=.5,metal=0,emit=0,bump=0,scale=60,coat=0):
    m=bpy.data.materials.new(n); m.use_nodes=True; nt=m.node_tree; b=nt.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value=(*c,1); b.inputs['Roughness'].default_value=rough; b.inputs['Metallic'].default_value=metal
    b.inputs['Clearcoat'].default_value=coat
    if emit: b.inputs['Emission'].default_value=(*c,1); b.inputs['Emission Strength'].default_value=emit
    if bump:
        t=nt.nodes.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=scale; t.inputs['Detail'].default_value=4
        co=nt.nodes.new('ShaderNodeTexCoord'); nt.links.new(co.outputs['Object'],t.inputs['Vector'])
        bp=nt.nodes.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=bump; bp.inputs['Distance'].default_value=.03
        nt.links.new(t.outputs['Fac'],bp.inputs['Height']); nt.links.new(bp.outputs['Normal'],b.inputs['Normal'])
    return m
plast=mat('plast',(.012,.012,.013),.42,bump=.35,scale=14)
face=mat('face',(.008,.008,.009),.33,bump=.12,scale=20)
metalb=mat('chapa',(.018,.018,.02),.45,.6,bump=.2,scale=18)
rub=mat('borracha',(.010,.010,.010),.62,bump=.2,scale=16)
key=mat('tecla',(.02,.02,.022),.5)
chrome=mat('cromo',(.75,.75,.77),.18,1)
white=mat('branco',(.8,.8,.8),.5); red=mat('vermelho',(.75,.012,.012),.4)
lcd=mat('lcd',(1.0,.045,.008),.3,emit=1.5 if not noite else 1.1); ink=mat('tinta',(.03,.004,.002),.6)
hole=mat('furo',(.001,.001,.001),.9); led=mat('led',(.05,1,.12),.3,emit=5)
glass=bpy.data.materials.new('vidro'); glass.use_nodes=True
n=glass.node_tree; n.nodes.clear(); o=n.nodes.new('ShaderNodeOutputMaterial'); mx=n.nodes.new('ShaderNodeMixShader'); tr=n.nodes.new('ShaderNodeBsdfTransparent'); gl=n.nodes.new('ShaderNodeBsdfGlossy'); gl.inputs['Roughness'].default_value=.05; mx.inputs[0].default_value=.05
n.links.new(tr.outputs[0],mx.inputs[1]); n.links.new(gl.outputs[0],mx.inputs[2]); n.links.new(mx.outputs[0],o.inputs[0])
def fin(ob,m,bev=0,seg=4,parent=None):
    ob.data.materials.append(m)
    if bev:
        b=ob.modifiers.new('b','BEVEL'); b.width=bev; b.segments=seg; b.limit_method='ANGLE'
    if ob.type=='MESH':
        for p in ob.data.polygons: p.use_smooth=True
        ob.data.use_auto_smooth=True; ob.data.auto_smooth_angle=math.radians(40)
    if parent: ob.parent=parent
    return ob
def box(c,s,m,bev=.1,seg=4,parent=None):
    bpy.ops.mesh.primitive_cube_add(size=1,location=c); o=bpy.context.object; o.scale=s; bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    return fin(o,m,bev,seg,parent)
def cyl(c,r,d,m,rot=(math.pi/2,0,0),bev=.05,v=64,parent=None,r2=None):
    bpy.ops.mesh.primitive_cone_add(vertices=v,radius1=r,radius2=r if r2 is None else r2,depth=d,location=c,rotation=rot); return fin(bpy.context.object,m,bev,3,parent)
def text(s,c,size,m,f=fb,align='CENTER',rot=(math.pi/2,0,0),parent=None,ex=.004,shear=0):
    cu=bpy.data.curves.new('t','FONT'); cu.body=s; cu.font=f; cu.size=size; cu.align_x=align; cu.align_y='CENTER'; cu.extrude=ex; cu.shear=shear
    o=bpy.data.objects.new('t',cu); sc.collection.objects.link(o); o.location=c; o.rotation_euler=rot; o.data.materials.append(m)
    if parent: o.parent=parent
    return o
# corpo
box((0,8.8,0),(17.2,16,4.9),metalb,.18)
for i in range(13): box((-6.6+i*1.1,11.2,2.52),(.42,9,.35),metalb,.08)
for sx in (-1,1):
    for y in (4,13): cyl((sx*8.62,y,0),.33,.16,chrome,(0,math.pi/2,0),.03)
# frente
box((0,.35,0),(18.4,1.7,5.6),face,.42,8)
box((0,-.52,0),(17.4,.12,4.7),face,.25,6)
Y=-.6
# visor
box((-.3,Y-.02,-.12),(7.5,.22,3.0),hole,.16)
box((-.3,Y-.10,-.12),(6.9,.1,2.45),lcd,.05)
yl=Y-.165
text('CANAL',(-3.45,yl,.84),.36,ink,align='LEFT'); text('19',(2.72,yl,.05),2.05,ink,fd,'RIGHT',ex=.001)
text('27.185',(-3.45,yl,.1),.98,ink,fd,'LEFT',ex=.001); text('MHz',(-.02,yl,-.08),.3,ink)
text('AM',(-1.6,yl,.84),.34,ink); text('BIP 3',(-.35,yl,.84),.34,ink)
for i in range(11): box((-3.35+i*.3,yl,-.86),(.2,.012,.18+.035*i),ink,0)
text('S/RF',(.55,yl,-.93),.3,ink); text('TX',(2.6,yl,-1.03),.34,ink)
box((-.3,Y-.2,-.12),(7.3,.03,2.8),glass,0)
# marca: MAXDEV branco, MOD vermelho, como no Launcher
text('MAXDEV',(-.55,Y-.075,1.86),.56,white,fi,'RIGHT',shear=.12); text('MOD',(-.38,Y-.075,1.86),.56,red,fi,'LEFT',shear=.12); text('MX-40',(3.3,Y-.075,1.86),.34,white,align='RIGHT')
for i,w in enumerate((.95,.72,.5)): box((-4.15-w/2+.35,Y-.075,2.02-i*.17),(w,.01,.075),red,0)
def tecla(x,z,s):
    box((x,Y-.1,z),(1.55,.36,.56),key,.12,5); text(s,(x,Y-.29,z),.31,white)
for i,s in enumerate(('BIP','MODO','MUDO','F')): tecla(-5.05,1.1-.8*i,s)
for i,s in enumerate(('CH ▲','CH ▼','BRILHO','9/19')): tecla(4.5,1.1-.8*i,s.replace(' ▲',' +').replace(' ▼',' −'))
def knob(x,z,r,d,lab=None):
    cyl((x,Y-.05,z),r*1.16,.18,hole); cyl((x,Y-d/2,z),r,d,rub,bev=.12)
    for k in range(30):
        a=k*2*math.pi/30; o=cyl((x+math.cos(a)*r,Y-d*.45,z+math.sin(a)*r),.055*r/.6,d*.74,rub,bev=0,v=8)
    cyl((x,Y-d-.01,z),r*.78,.05,plast,bev=.02); o=box((x+math.sin(.6)*r*.55,Y-d-.04,z+math.cos(.6)*r*.55),(.09,.04,r*.42),white,0); o.rotation_euler[1]=.6
    if lab: text(lab,(x,Y-.075,z+r*1.16+.17),.24,white)
knob(7.15,1.15,.72,1.15,'CANAL'); knob(7.15,-1.3,.98,1.5)
text('VOL',(5.75,Y-.075,-2.08),.27,white)
knob(-7.25,1.2,.66,1.05,'SQL')
cyl((-5.05,Y-.09,1.75),.09,.08,led,bev=0); text('TX',(-4.75,Y-.075,1.75),.2,white,align='LEFT')
# conector do microfone
mx0=(-7.25,-1.35)
cyl((mx0[0],Y-.1,mx0[1]),.85,.25,chrome); cyl((mx0[0],Y-.75,mx0[1]),.7,1.2,chrome,bev=.06)
for k in range(28):
    a=k*2*math.pi/28; cyl((mx0[0]+math.cos(a)*.7,Y-.62,mx0[1]+math.sin(a)*.7),.045,.7,chrome,bev=0,v=6)
cyl((mx0[0],Y-1.65,mx0[1]),.42,.7,rub,r2=.52,bev=.05)
# microfone de mão: deitado em cima do rádio
P=bpy.data.objects.new('mic',None); sc.collection.objects.link(P)
import bmesh
prof=[(-4.0,1.25,.95),(-3.2,1.75,1.15),(-1.6,2.25,1.4),(0,2.65,1.55),(1.6,2.95,1.65),(3.0,2.95,1.6),(3.8,2.6,1.35)]
bm=bmesh.new(); rings=[]; N=40
for z,w,d in prof:
    r=[]
    for k in range(N):
        a=2*math.pi*k/N; c,s=math.cos(a),math.sin(a); e=.45
        r.append(bm.verts.new((w*math.copysign(abs(c)**e,c),d*math.copysign(abs(s)**e,s),z)))
    rings.append(r)
for a,b in zip(rings,rings[1:]):
    for k in range(N): bm.faces.new((a[k],a[(k+1)%N],b[(k+1)%N],b[k]))
bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1])
me=bpy.data.meshes.new('mic'); bm.to_mesh(me); o=bpy.data.objects.new('micb',me); sc.collection.objects.link(o)
fin(o,plast,.35,5,P); s=o.modifiers.new('s','SUBSURF'); s.levels=s.render_levels=2
for i in range(6): 
    x=-1.5+i*.6; box((x,-1.52,1.75),(.3,.3,2.7),hole,.13,5,P)
box((0,-1.42,-.75),(3.3,.3,.95),face,.12,5,P)
text('MAXDEV',(.28,-1.585,-.75),.46,white,fi,'RIGHT',parent=P,shear=.12); text('MOD',(.36,-1.585,-.75),.46,red,fi,'LEFT',parent=P,shear=.12)
for ob in P.children:
    if ob.type=='FONT': ob.scale=(.84,.84,.84)
box((2.85,-.1,.9),(.55,1.5,3.1),rub,.22,6,P)
for z in (.2,1.7): box((3.14,-.1,z),(.1,.8,.08),key,.02,2,P)
cyl((0,0,-4.35),.62,1.2,rub,(0,0,0),.05,parent=P,r2=.95)
for i in range(4): cyl((0,0,-4.1-i*.28),.88-.07*i,.13,rub,(0,0,0),.05,parent=P)
P.location=(1.9,6.6,4.35); P.rotation_euler=(math.radians(-68),0,math.radians(-28))
bpy.context.view_layer.update()
end=P.matrix_world@Vector((0,0,-4.95)); dirn=(P.matrix_world.to_3x3()@Vector((0,0,-1))).normalized()
# fio: liso, enrolado, liso
def bez(p,t):
    p=[Vector(q) for q in p]
    while len(p)>1: p=[a.lerp(b,t) for a,b in zip(p,p[1:])]
    return p[0]
st=Vector((mx0[0],Y-2.0,mx0[1]))
path=[st,(-7.6,-5.4,-1.6),(-14.5,-5.5,-2.6),(-15.5,2,-2.1),(-14.5,9,-1.5),(-12.5,9,9.5),end+dirn*5+Vector((-2.5,0,3.2)),end]
S=2600; pts=[bez(path,i/S) for i in range(S+1)]
L=[0]
for a,b in zip(pts,pts[1:]): L.append(L[-1]+(b-a).length)
tot=L[-1]; coil=[]; up=Vector((0,0,1)); u=None
for i,p in enumerate(pts):
    f=L[i]/tot; t=(pts[min(i+1,S)]-pts[max(i-1,0)]).normalized()
    if u is None: u=t.cross(up).normalized()
    u=(u-t*u.dot(t)).normalized(); v=t.cross(u)
    k=max(0,min(1,(f-.13)/.04))*max(0,min(1,(.80-f)/.04)); k=k*k*(3-2*k)
    a=L[i]/.46*2*math.pi if k>0 else 0
    coil.append(p+(u*math.cos(a)+v*math.sin(a))*.62*k+Vector((0,0,.0)))
cu=bpy.data.curves.new('fio','CURVE'); cu.dimensions='3D'; cu.bevel_depth=.19; cu.bevel_resolution=5
sp=cu.splines.new('POLY'); sp.points.add(len(coil)-1)
for q,c in zip(sp.points,coil): q.co=(*c,1)
sp.use_smooth=True; ob=bpy.data.objects.new('fio',cu); sc.collection.objects.link(ob); cu.materials.append(rub)
# bancada e luz
g=mat('chao',(.30,.31,.33) if not noite else (.02,.02,.022),.38,bump=.05,scale=3); bpy.ops.mesh.primitive_plane_add(size=400,location=(0,0,-3.0)); bpy.context.object.data.materials.append(g)
for x in (-6,6):
    for y in (3,14): cyl((x,y,-2.7),.6,.6,rub,(0,0,0))
def area(loc,size,e,tgt=(0,3,1),col=(1,1,1)):
    l=bpy.data.lights.new('a','AREA'); l.size=size; l.energy=e; l.color=col; o=bpy.data.objects.new('a',l); sc.collection.objects.link(o); o.location=loc; o.rotation_euler=(Vector(tgt)-Vector(loc)).to_track_quat('-Z','Y').to_euler()
if noite:
    area((26,20,22),6,2600,col=(.45,.6,1)); area((-24,8,20),6,900,col=(.5,.65,1)); area((0,-30,20),20,260,col=(1,.8,.6))
else:
    area((-22,-24,30),16,26000); area((30,-12,18),12,11000); area((4,34,26),20,24000); area((0,-38,8),14,5000)
w=bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.55,.6,.68,1); w.node_tree.nodes['Background'].inputs[1].default_value=.35 if not noite else .012
cam=bpy.data.cameras.new('c'); cam.lens=62; co=bpy.data.objects.new('c',cam); sc.collection.objects.link(co); co.location=(-15,-44,21); co.rotation_euler=(Vector((-1.6,3.2,1.2))-co.location).to_track_quat('-Z','Y').to_euler(); sc.camera=co
cam.dof.use_dof=True; cam.dof.focus_distance=(co.location-Vector((0,-1,0))).length; cam.dof.aperture_fstop=.9
sc.render.engine='CYCLES'; sc.cycles.samples=samples; sc.cycles.use_denoising=True
try:
    pr=bpy.context.preferences.addons['cycles'].preferences; raise Exception('a placa trava ao carregar o OptiX')
    for d in pr.devices: d.use=True
    sc.cycles.device='GPU'
except Exception as e: print('CPU',e)
sc.view_settings.view_transform='Filmic'; sc.view_settings.look='Medium High Contrast'
sc.render.resolution_x=1600; sc.render.resolution_y=1000; sc.render.filepath=out
bpy.ops.wm.save_as_mainfile(filepath=out.replace('.png','.blend'))
bpy.ops.render.render(write_still=True)
