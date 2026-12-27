"""O rádio PX leve, para o jogo: o mesmo desenho de `radio.py`, em peças separadas (cada botão se mexe sozinho).

    blender -b --factory-startup --python radio_jogo.py -- ../../../crates/plugin/assets/radio_px.bin

Formato (tudo little-endian): "RPX1", u32 peças; por peça: 12 letras do nome, u32 início, u32 vértices, 3 f32 do pivô;
16 f32 do microfone guardado em cima do rádio (linhas); u32 vértices; por vértice: 3 f32 lugar, 3 i8 normal, u8 material,
3 u8 cor, u8 0. Metros, no espaço do rádio: x direita, y para cima, z para quem olha (a frente).
"""
import bpy, math, struct, sys
from mathutils import Matrix, Vector
out=sys.argv[sys.argv.index('--')+1]
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
F='C:/Windows/Fonts/'
fb=bpy.data.fonts.load(F+'arialbd.ttf'); fi=bpy.data.fonts.load(F+'ariblk.ttf')
# material: (número para o shader, cor)
PLAST,CHAPA,BORR,CROMO,TINTA,LCD,LED,FURO=range(8)
plast=(PLAST,(30,30,32)); face=(PLAST,(24,24,26)); chapa=(CHAPA,(36,36,39)); borr=(BORR,(24,24,24)); tecla_m=(PLAST,(40,40,43))
cromo=(CROMO,(215,215,220)); branco=(TINTA,(232,232,232)); verm=(TINTA,(224,24,22)); lcd=(LCD,(255,255,255)); led=(LED,(255,255,255)); furo=(FURO,(5,5,5))
pecas={}; pivo={}; atual='corpo'
def peca(n,p=(0,0,0)):
    global atual; atual=n; pecas.setdefault(n,[]); pivo[n]=Vector(p)
def fin(o,m,bev=0,seg=2,sm=True):
    if bev:
        b=o.modifiers.new('b','BEVEL'); b.width=bev; b.segments=seg; b.limit_method='ANGLE'
    if o.type=='MESH':
        for p in o.data.polygons: p.use_smooth=sm
        o.data.use_auto_smooth=True; o.data.auto_smooth_angle=math.radians(40)
    pecas[atual].append((o,m)); return o
def box(c,s,m,bev=.1,seg=2):
    bpy.ops.mesh.primitive_cube_add(size=1,location=c); o=bpy.context.object; o.scale=s; bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    return fin(o,m,bev,seg)
def cyl(c,r,d,m,rot=(math.pi/2,0,0),bev=.05,v=32,r2=None):
    bpy.ops.mesh.primitive_cone_add(vertices=v,radius1=r,radius2=r if r2 is None else r2,depth=d,location=c,rotation=rot); return fin(bpy.context.object,m,bev,2)
def text(s,c,size,m,f=fb,align='CENTER',shear=0,res=2):
    cu=bpy.data.curves.new('t','FONT'); cu.body=s; cu.font=f; cu.size=size; cu.align_x=align; cu.align_y='CENTER'; cu.shear=shear; cu.resolution_u=res
    o=bpy.data.objects.new('t',cu); sc.collection.objects.link(o); o.location=c; o.rotation_euler=(math.pi/2,0,0); pecas[atual].append((o,m)); return o
peca('corpo')
box((0,8.8,0),(17.2,16,4.9),chapa,.18)
for i in range(13): box((-6.6+i*1.1,11.2,2.52),(.42,9,.35),chapa,.08)
for sx in (-1,1):
    for y in (4,13): cyl((sx*8.62,y,0),.33,.16,cromo,(0,math.pi/2,0),.03,16)
box((0,.35,0),(18.4,1.7,5.6),face,.42,5)
box((0,-.52,0),(17.4,.12,4.7),face,.05,1)
Y=-.6
box((-.3,Y-.02,-.12),(7.5,.22,3.0),furo,.06,1)
text('MAXDEV',(-.55,Y-.075,1.86),.56,branco,fi,'RIGHT',.12,3); text('MOD',(-.38,Y-.075,1.86),.56,verm,fi,'LEFT',.12,3); text('MX-40',(3.3,Y-.075,1.86),.34,branco,align='RIGHT')
for i,w in enumerate((.95,.72,.5)): box((-4.15-w/2+.35,Y-.075,2.02-i*.17),(w,.01,.075),verm,0)
text('TX',(-4.75,Y-.075,1.75),.2,branco,align='LEFT')
for s,x,z,r in (('CANAL',7.15,1.15,.72),('SQL',-7.25,1.2,.66)): text(s,(x,Y-.075,z+r*1.16+.17),.24,branco)
text('VOL',(5.75,Y-.075,-2.08),.27,branco)
for x,z,r in ((7.15,1.15,.72),(7.15,-1.3,.98),(-7.25,1.2,.66)): cyl((x,Y-.05,z),r*1.16,.18,furo)
mz=(-7.25,-1.35)
cyl((mz[0],Y-.1,mz[1]),.85,.25,cromo); cyl((mz[0],Y-.75,mz[1]),.7,1.2,cromo,bev=.06)
for k in range(22):
    a=k*2*math.pi/22; cyl((mz[0]+math.cos(a)*.7,Y-.62,mz[1]+math.sin(a)*.7),.05,.7,cromo,bev=0,v=5)
cyl((mz[0],Y-1.65,mz[1]),.42,.7,borr,r2=.52,bev=.05,v=20)
peca('lcd'); box((-.3,Y-.10,-.12),(6.9,.1,2.45),lcd,0)
peca('led'); cyl((-5.05,Y-.09,1.75),.09,.08,led,bev=0,v=16)
def tecla(n,x,z,s):
    peca(n,(x,Y,z)); box((x,Y-.1,z),(1.55,.36,.56),tecla_m,.12,3); text(s,(x,Y-.29,z),.31,branco)
for i,s in enumerate(('BIP','MODO','MUDO','F')): tecla(s.lower(),-5.05,1.1-.8*i,s)
for i,(n,s) in enumerate((('chmais','CH +'),('chmenos','CH −'),('brilho','BRILHO'),('nove','9/19'))): tecla(n,4.5,1.1-.8*i,s)
def knob(n,x,z,r,d):
    peca(n,(x,Y,z)); cyl((x,Y-d/2,z),r,d,borr,bev=.12)
    for k in range(24):
        a=k*2*math.pi/24; cyl((x+math.cos(a)*r,Y-d*.45,z+math.sin(a)*r),.06*r/.6,d*.74,borr,bev=0,v=5)
    # A marca aponta para cima com o botão no zero: o jogo gira a peça.
    cyl((x,Y-d-.01,z),r*.78,.05,plast,bev=.02); box((x,Y-d-.045,z+r*.55),(.09,.04,r*.42),branco,0)
knob('canal',7.15,1.15,.72,1.15); knob('volume',7.15,-1.3,.98,1.5); knob('sql',-7.25,1.2,.66,1.05)
# microfone, no espaço dele: a origem no meio, z para cima, a grade para -y
import bmesh
peca('mic')
prof=[(-4.0,1.25,.95),(-3.2,1.75,1.15),(-1.6,2.25,1.4),(0,2.65,1.55),(1.6,2.95,1.65),(3.0,2.95,1.6),(3.8,2.6,1.35)]
bm=bmesh.new(); rings=[]; N=24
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
fin(o,plast,.35,3); s=o.modifiers.new('s','SUBSURF'); s.levels=s.render_levels=1
for i in range(6): box((-1.5+i*.6,-1.52,1.75),(.3,.3,2.7),furo,.13,3)
box((0,-1.42,-.75),(3.3,.3,.95),face,.12,3)
text('MAXDEV',(.28,-1.585,-.75),.386,branco,fi,'RIGHT',.12,3); text('MOD',(.36,-1.585,-.75),.386,verm,fi,'LEFT',.12,3)
cyl((0,0,-4.35),.62,1.2,borr,(0,0,0),.05,24,.95)
for i in range(4): cyl((0,0,-4.1-i*.28),.88-.07*i,.13,borr,(0,0,0),.05,24)
peca('ptt',(2.85,-.1,.9)); box((2.85,-.1,.9),(.55,1.5,3.1),borr,.22,3)
for z in (.2,1.7): box((3.14,-.1,z),(.1,.8,.08),tecla_m,.02,1)
# Blender (x, para trás, z para cima) -> jogo (x, z, -y), metros
C=Matrix(((1,0,0,0),(0,0,1,0),(0,-1,0,0),(0,0,0,1)))
def ponto(v): return Vector((v.x,v.z,-v.y))*.01
dg=bpy.context.evaluated_depsgraph_get(); dg.update(); data=bytearray(); total=0; cab=[]
for n,l in pecas.items():
    ini=total
    for o,(mat,cor) in l:
        e=o.evaluated_get(dg); m=e.to_mesh()
        if hasattr(m,'calc_normals_split'): m.calc_normals_split()
        m.calc_loop_triangles(); M=e.matrix_world; R=M.to_3x3().inverted().transposed()
        plano=o.type=='FONT'
        for t in m.loop_triangles:
            for k in range(3):
                p=ponto(M@m.vertices[t.vertices[k]].co)
                nn=Vector((0,-1,0)) if plano else (R@Vector(t.split_normals[k])).normalized()
                q=ponto(nn)*100
                data+=struct.pack('<3f3bB4B',*p,*[max(-127,min(127,round(v*127))) for v in q],mat,*cor,0); total+=1
        e.to_mesh_clear()
    cab.append((n,ini,total-ini,ponto(pivo[n])))
P=Matrix.LocRotScale(Vector((1.9,6.6,4.35)),__import__('mathutils').Euler((math.radians(-68),0,math.radians(-28))),None)
G=C@P@C.inverted(); G.translation*=.01
with open(out,'wb') as f:
    f.write(b'RPX1'+struct.pack('<I',len(cab)))
    for n,i,c,p in cab: f.write(n.encode().ljust(12,b'\0')+struct.pack('<2I3f',i,c,*p)); print('PECA',n,c)
    for r in G: f.write(struct.pack('<4f',*r))
    f.write(struct.pack('<I',total)+data)
print('TOTAL',total,len(data))
