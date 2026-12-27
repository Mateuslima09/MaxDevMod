import bpy,sys,numpy as np
S=sys.argv[-1]; D=S+'/mh/'
V=[];T=[];F=[];g='';
for l in open(D+'base.obj'):
    p=l.split()
    if not p: continue
    if p[0]=='v': V.append([float(a) for a in p[1:4]])
    elif p[0]=='vt': T.append([float(a) for a in p[1:3]])
    elif p[0]=='g': g=p[1]
    elif p[0]=='f': F.append((g,[tuple(int(a or 0)-1 for a in q.split('/')[:2]) for q in p[1:]]))
V=np.array(V)
def tg(n,w):
    for l in open(D+n+'.target'):
        p=l.split()
        if len(p)==4 and p[0][0]!='#': V[int(p[0])]+=w*np.array([float(a) for a in p[1:]])
MU=.82
tg('caucasian-male-young',1)
tg('universal-male-young-averagemuscle-averageweight',1-MU); tg('universal-male-young-maxmuscle-averageweight',MU)
tg('male-young-averagemuscle-averageweight-idealproportions',1-MU); tg('male-young-maxmuscle-averageweight-idealproportions',MU)
J={}
for n in {f[0] for f in F if f[0].startswith('joint-')}:
    J[n[6:]]=np.mean([V[a] for a in {q[0] for f in F if f[0]==n for q in f[1]}],0)
def mk(name,gs):
    fs=[f[1] for f in F if f[0] in gs]; ids=sorted({q[0] for f in fs for q in f}); ix={a:i for i,a in enumerate(ids)}
    m=bpy.data.meshes.new(name); m.from_pydata([(V[a][0],-V[a][2],V[a][1]) for a in ids],[],[[ix[q[0]] for q in f] for f in fs])
    u=m.uv_layers.new(name='UVMap'); i=0
    for f in fs:
        for q in f: u.data[i].uv=T[q[1]]; i+=1
    o=bpy.data.objects.new(name,m); bpy.context.scene.collection.objects.link(o)
    for p in m.polygons: p.use_smooth=True
    return o
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
b=mk('corpo',{'body'}); e=mk('olhos',{'helper-l-eye','helper-r-eye'})
z=[v.co.z for v in b.data.vertices]; s=.1; print('V altura',(max(z)-min(z))*s,'verts',len(z),'faces',len(b.data.polygons),'olhos',len(e.data.vertices))
import mathutils
for o in (b,e): o.data.transform(mathutils.Matrix.Translation((0,0,-min(z)*s))@mathutils.Matrix.Scale(s,4))
for k,j in sorted(J.items()): print('V',k,[round(float(a),3) for a in (j[0]*s,-j[2]*s,(j[1]-min(z))*s)])
bpy.ops.wm.save_as_mainfile(filepath=S+'/humano1.blend')
