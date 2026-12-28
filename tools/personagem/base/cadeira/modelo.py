# The chair as the mod keeps it: `crates/setup/assets/chair.bin` (places, normals, texture places, triangles; `+x` right, y up, -z
# ahead, the front edge at 0) and `chair.dds` (256x64 DXT1: the stripes above; tube, plastic and rivet below).
#   blender --factory-startup -b --python modelo.py -- <assets dir>
import bpy,sys,os,struct,math,numpy as np,bmesh
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import cadeira
A=sys.argv[-1]; bpy.ops.wm.read_factory_settings(use_empty=True); O=cadeira.faz(1.0); dg=bpy.context.evaluated_depsgraph_get(); C=np.array([[-1,0,0],[0,0,1],[0,1,0.]]); seen={}; V=[]; I=[]
CH={'cadeira_tubo':32,'cadeira_plastico':96,'cadeira_rebite':160}
for o in O:
    m=bpy.data.meshes.new_from_object(o.evaluated_get(dg)); b=bmesh.new(); b.from_mesh(m); bmesh.ops.recalc_face_normals(b,faces=b.faces); b.to_mesh(m); b.free(); m.use_auto_smooth=True; m.auto_smooth_angle=math.radians(50); m.calc_normals_split(); m.calc_loop_triangles(); k=o.data.materials[0].name; uv=m.uv_layers.active
    for t in m.loop_triangles:
        q=[]
        for l in t.loops:
            p=C@np.array(m.vertices[m.loops[l].vertex_index].co); n=C@np.array(m.loops[l].normal); u=(uv.data[l].uv[0]*240/256,.25) if k=='cadeira_tecido' else (CH[k]/256,.75)
            key=struct.pack('<8f',*(round(float(x),5) for x in (*p,*n,*u)))
            if key not in seen: seen[key]=len(V); V.append(key)
            q.append(seen[key])
        I+=[q[0],q[2],q[1]]
assert len(V)<65535; open(A+'/chair.bin','wb').write(struct.pack('<II',len(V),len(I))+b''.join(V)+struct.pack('<%dH'%len(I),*I)); X=np.array([struct.unpack('<8f',v)[:3] for v in V]); print('Q vertices',len(V),'triangulos',len(I)//3,X.min(0).round(3),X.max(0).round(3))
im=np.zeros((64,256,3)); cor=[[int(c[i:i+2],16) for i in(0,2,4)] for c in cadeira.CORES]; cor=cor+cor[::-1]
for x in range(256): im[:32,x]=cor[min(x//12,19)]
im[32:,:64]=(226,228,231); im[32:,64:128]=(232,232,229); im[32:,128:]=(120,124,130)
def dxt(a):
    h,w=a.shape[:2]; out=b''; a=np.pad(a,((0,-h%4),(0,-w%4),(0,0)),'edge'); c565=lambda c:(int(round(c[0]*31/255))<<11)|(int(round(c[1]*63/255))<<5)|int(round(c[2]*31/255)); de=lambda v:np.array([(v>>11)*255/31,((v>>5)&63)*255/63,(v&31)*255/31])
    for y in range(0,a.shape[0],4):
        for x in range(0,a.shape[1],4):
            b=a[y:y+4,x:x+4].reshape(16,3); g=b.sum(1); c0,c1=c565(b[g.argmax()]),c565(b[g.argmin()]); c0,c1=max(c0,c1),min(c0,c1); bits=0
            if c0!=c1:
                p=np.array([de(c0),de(c1),(2*de(c0)+de(c1))/3,(de(c0)+2*de(c1))/3])
                for i,q in enumerate(b): bits|=int(((p-q)**2).sum(1).argmin())<<(2*i)
            out+=struct.pack('<HHI',c0,c1,bits)
    return out
niv=[]; a=im
while True:
    niv.append(dxt(a)); h,w=a.shape[:2]
    if h==w==1: break
    a=a[:h//2*2 or 1,:w//2*2 or 1]; a=(a[::2]+a[1::2])/2 if h>1 else a; a=(a[:,::2]+a[:,1::2])/2 if w>1 else a
d=bytearray(open(A+'/nozzle.dds','rb').read(148)); struct.pack_into('<III',d,12,64,256,len(niv[0])); struct.pack_into('<I',d,28,len(niv)); print('Q cabecalho',d[84:88],len(niv)); open(A+'/chair.dds','wb').write(bytes(d)+b''.join(niv))
