# The beach chair (owner's photos: 54.5 wide, 53 deep, 72.5 high, cm). d = depth from the front edge, x = across, z = up, metres.
import bpy,math
from mathutils import Vector
CORES=['1F5FBF','2A7FD6','3C8FE0','6A5BC0','B0459F','E0559A','E8505A','F0702E','E23A34','D8252B']  # from the edge to the middle
def mat(n,cor,r,metal=0):
    m=bpy.data.materials.new(n); m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value=(*cor,1); b.inputs['Roughness'].default_value=r; b.inputs['Metallic'].default_value=metal; return m
def lin(h): return tuple(((int(h[i:i+2],16)/255+.055)/1.055)**2.4 for i in (0,2,4))
def tecido():
    w,h=512,64; im=bpy.data.images.new('cadeira_listras',w,h); px=[]
    c=[tuple(int(k[i:i+2],16)/255 for i in (0,2,4)) for k in CORES]
    for y in range(h):
        for x in range(w):
            u=min(x,w-1-x)/(w/2); k=min(int(u*len(c)),len(c)-1); t=.94+.06*((x//2+y//2)%2)
            px+=[v*t for v in c[k]]+[1]
    im.pixels=px; im.pack(); m=mat('cadeira_tecido',(1,1,1),.8); n=m.node_tree; t=n.nodes.new('ShaderNodeTexImage'); t.image=im; n.links.new(t.outputs[0],n.nodes['Principled BSDF'].inputs['Base Color']); return m
def redondo(pts,r=.045,n=6):
    """The path with its inner corners rounded."""
    o=[Vector(pts[0])]
    for a,b,c in zip(pts,pts[1:],pts[2:]):
        a,b,c=map(Vector,(a,b,c)); p=b+(a-b).normalized()*min(r,(a-b).length*.45); q=b+(c-b).normalized()*min(r,(c-b).length*.45)
        o+=[(1-t)**2*p+2*t*(1-t)*b+t*t*q for t in [i/n for i in range(n+1)]]
    return o+[Vector(pts[-1])]
def tubo(nome,pts,r,m,col,lados=10):
    pts=[Vector(p) for p in pts]; vs,fs=[],[]; up=None
    for i,p in enumerate(pts):
        d=(pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized()
        if up is None: up=d.orthogonal().normalized()
        up=(up-d*up.dot(d)).normalized(); s=d.cross(up)
        vs+=[p+(up*math.cos(a)+s*math.sin(a))*r for a in [k*math.tau/lados for k in range(lados)]]
    for i in range(len(pts)-1):
        for k in range(lados): a=i*lados+k; b=i*lados+(k+1)%lados; fs.append((a,b,b+lados,a+lados))
    fs+=[tuple(range(lados))[::-1],tuple(range((len(pts)-1)*lados,len(pts)*lados))]
    return malha(nome,vs,fs,m,col)
def malha(nome,vs,fs,m,col,liso=True):
    me=bpy.data.meshes.new(nome); me.from_pydata([tuple(v) for v in vs],[],fs); me.materials.append(m); me.update()
    for p in me.polygons: p.use_smooth=liso and len(p.vertices)<5
    o=bpy.data.objects.new(nome,me); col.objects.link(o); return o
FRENTE,TRAS=(.022,.362),(.385,.325)          # the seat's front bar and where it meets the back (d,z)
TOPO=(.510,.713)
def assento(d,x=0,peso=1.0):
    """Height of the seat's cloth at depth d, sagging under who sits."""
    t=(d-FRENTE[0])/(TRAS[0]-FRENTE[0]); return FRENTE[1]+.011+(TRAS[1]-FRENTE[1]-.004)*t-.030*peso*math.sin(math.pi*max(0,min(1,t)))*(1-(x/.21)**2*.5)
def faz(peso=1.0):
    col=bpy.data.collections.new('cadeira'); bpy.context.scene.collection.children.link(col)
    br=mat('cadeira_tubo',(.86,.87,.88),.28); pl=mat('cadeira_plastico',(.90,.90,.89),.45); te=tecido(); cz=mat('cadeira_rebite',(.45,.46,.48),.35,.8); R=.0105; o=[]
    L=.262; S=.212; B=.205                    # half widths: legs, seat, back
    # the back: an upside-down U, its feet under the seat's rear
    o.append(tubo('encosto',redondo([(-B,.372,.285),(-B,*TOPO),(B,*TOPO),(B,.372,.285)],.05),R,br,col))
    # the seat's frame: a U open at the back
    o.append(tubo('assento_tubo',redondo([(-S,.41,.318),(-S,*FRENTE),(S,*FRENTE),(S,.41,.318)],.04),R,br,col))
    # the two pairs of legs, each a U on the floor
    o.append(tubo('pe_frente',redondo([(-L,.200,.470),(-L,.118,.0115),(L,.118,.0115),(L,.200,.470)],.07),R,br,col))
    T=L-.026
    o.append(tubo('pe_tras',redondo([(-T,.290,.470),(-T,.490,.0115),(T,.490,.0115),(T,.290,.470)],.07),R,br,col))
    for s in (-1,1):
        # the arm rest, rounded slab, and its hinge on the back
        n=12; v=[];f=[]; w,h=.021,.0125
        prof=[(.105,.6),(.115,.9),(.135,1),(.37,1),(.405,.85),(.418,.55)]
        for d,k in prof:
            z=.482+(d-.13)*-.03
            v+=[(s*L+w*k*math.copysign(abs(math.cos(a))**.6,math.cos(a)),d,z+h*k**.5*math.copysign(abs(math.sin(a))**.6,math.sin(a))) for a in [j*math.tau/n for j in range(n)]]
        for i in range(len(prof)-1):
            for j in range(n): a=i*n+j;b=i*n+(j+1)%n; f.append((a,b,b+n,a+n))
        f+=[tuple(range(n))[::-1],tuple(range((len(prof)-1)*n,len(prof)*n))]
        o.append(malha('braco',v,f,pl,col))
        o.append(tubo('eixo',[(s*(B-.012),.436,.475),(s*(L+.012),.408,.474)],.006,cz,col,8))
        # legs' crossing pins on the seat's frame
        o.append(tubo('pino',[(s*(S-.004),.176,.345),(s*(L+.014),.176,.345)],.0055,cz,col,8))
        o.append(tubo('pino',[(s*(S-.004),.346,.329),(s*(T+.014),.346,.329)],.0055,cz,col,8))
    # the cloth, both turned round their bars
    W=.172; NX=12
    def pano(nome,linha,larg):
        v=[];f=[];uv=[]
        for i,p in enumerate(linha(0) and range(len(linha(0)))):
            for j in range(NX+1):
                x=-larg+2*larg*j/NX; d,z=linha(x)[i]; v.append((x,d,z))
        n=len(linha(0))
        for i in range(n-1):
            for j in range(NX): a=i*(NX+1)+j; f.append((a,a+1,a+NX+2,a+NX+1))
        m=malha(nome,v,f,te,col); u=m.data.uv_layers.new(name='UV')
        for l in m.data.loops: u.data[l.index].uv=((v[l.vertex_index][0]/larg+1)/2,(l.vertex_index//(NX+1))*.35)
        s=m.modifiers.new('s','SOLIDIFY'); s.thickness=.002; s.offset=0; return m
    def volta(c,a0,a1,n=6,r=.0125): return [(c[0]+r*math.cos(math.radians(a0+(a1-a0)*i/n)),c[1]+r*math.sin(math.radians(a0+(a1-a0)*i/n))) for i in range(n+1)]
    o.append(pano('pano_assento',lambda x:[(.075,.338)]+volta(FRENTE,-90,-270)+[(d,assento(d,x,peso)) for d in [.05+.33*i/12 for i in range(13)]],W+.014))
    dx,dz=TOPO[0]-TRAS[0],TOPO[1]-TRAS[1]; q=math.hypot(dx,dz); nx,nz=-dz/q,dx/q
    def costas(x):
        a=[]
        for i in range(13):
            t=.03+.93*i/12; s=.028*peso*math.sin(math.pi*t)*(1-(x/.2)**2*.5)-.0125; a.append((TRAS[0]+dx*t-nx*s,TRAS[1]+dz*t-nz*s))
        an=math.degrees(math.atan2(nz,nx)); return a+volta(TOPO,an,an-180)+[(TOPO[0]-dx*.10-nx*.012,TOPO[1]-dz*.10-nz*.012)]
    o.append(pano('pano_costas',costas,W)); return o
if __name__=='__main__' or 'SO_CADEIRA' in __import__('os').environ:
    bpy.ops.wm.read_factory_settings(use_empty=True); O=faz(0); sc=bpy.context.scene; S=__import__('os').path.dirname(__import__('os').path.abspath(__file__))
    v=[o.matrix_world@x.co for o in O for x in o.data.vertices]; print('Q medidas',*(round(max(p[i] for p in v)-min(p[i] for p in v),3) for i in range(3)),'triangulos',sum(len(p.vertices)-2 for o in O for p in o.data.polygons))
    sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.use_nodes=False; w.color=(.42,.43,.45); sc.world=w; sc.eevee.use_gtao=True; sc.eevee.gtao_distance=.08
    for e,r in ((2.2,(.8,.1,.6)),(1.0,(.9,0,-1.2))):
        l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
    c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.ortho_scale=.95; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=560
    for i,(g,e) in enumerate(((0,3),(-35,22),(-90,2),(180,3))):
        g,e=math.radians(g),math.radians(e); c.location=(math.sin(g)*4*math.cos(e),.265-math.cos(g)*4*math.cos(e),.36+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath=S+'/../base/cad_%02d.jpg'%i; bpy.ops.render.render(write_still=True)
