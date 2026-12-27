# the shirt's bone shares eased from point to point round the shoulder and the armhole, so that a raised arm bends the cloth in a
# curve instead of a step; at most four bones a point, as the game takes. `trava.py` then puts the arms-down shape back.
import bpy,sys
import numpy as np
a=sys.argv[sys.argv.index('--')+1:]; vezes=int(a[0]); saida=a[1]; raio=float(a[2]); BAIXO=float(a[3])
arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; o=[o for o in bpy.data.objects if o.type=='MESH'][0]; m=o.data; nv=len(m.vertices)
cam={i for i,t in enumerate(m.materials) if t and any(k in t.name.lower() for k in ('camisa','gola'))}; print('S materiais',[t.name for t in m.materials])
C=np.array([(o.matrix_world@v.co)[:] for v in m.vertices]); da=np.zeros(nv,bool)
for p in m.polygons:
    if p.material_index in cam: da[list(p.vertices)]=True
_,un=np.unique(np.round(C/2e-5).astype(np.int64),axis=0,return_inverse=True); un=un.ravel(); n=un.max()+1
ossos=[g.name for g in o.vertex_groups]; W=np.zeros((nv,len(ossos)))
for i,v in enumerate(m.vertices):
    for g in v.groups: W[i,g.group]=g.weight
W/=W.sum(1,keepdims=True).clip(1e-9); U=np.zeros((n,len(ossos))); ct=np.bincount(un[da],minlength=n).astype(float); np.add.at(U,un[da],W[da]); ok=ct>0; U[ok]/=ct[ok][:,None]
E=np.array([[un[x] for x in e.vertices] for e in m.edges if da[e.vertices[0]] and da[e.vertices[1]]]); E=np.unique(np.sort(E[E[:,0]!=E[:,1]],1),axis=0)
P=np.zeros((n,3)); P[un]=C; J=[np.array(arm.matrix_world@arm.data.bones['mixamorig:'+l+'Arm'].head_local) if 'mixamorig:'+l+'Arm' in arm.data.bones else np.array(arm.matrix_world@arm.data.bones[l+'Arm'].head_local) for l in ('Left','Right')]
d=np.minimum(*[np.linalg.norm(P-j,axis=1) for j in J]); k=np.clip((raio-d)/(raio*.45),0,1); k=k*k*(3-2*k)*ok; h=np.clip((P[:,2]-J[0][2]+BAIXO)/.09,0,1); k*=h*h*(3-2*h); h=np.clip((abs(P[:,0])-.095)/.07,0,1); k*=h*h*(3-2*h);   # the top and the front; the armpit stays as approved
print('S pontos',int((k>0).sum()),'arestas',len(E))
le=1/np.linalg.norm(P[E[:,0]]-P[E[:,1]],axis=1).clip(.002); gr=np.zeros(n); np.add.at(gr,E[:,0],le); np.add.at(gr,E[:,1],le)
for _ in range(vezes):
    s=np.zeros_like(U); np.add.at(s,E[:,0],U[E[:,1]]*le[:,None]); np.add.at(s,E[:,1],U[E[:,0]]*le[:,None]); s/=gr.clip(1e-9)[:,None]; f=(k*.6*(gr>0))[:,None]; U=U*(1-f)+s*f
# the loose pieces lying on the shirt (yoke, seams) move exactly as the cloth under them; the collar by the neck keeps its own
pai=list(range(n))
def raiz(i):
    while pai[i]!=i: pai[i]=pai[pai[i]]; i=pai[i]
    return i
for x,y in E: pai[raiz(x)]=raiz(y)
R=np.array([raiz(i) for i in range(n)]); R[~ok]=-1; ids,q=np.unique(R[R>=0],return_counts=True); pr=ids[q.argmax()]; print('S pecas',sorted(q.tolist())[::-1][:12])
from mathutils.bvhtree import BVHTree
m.calc_loop_triangles(); tr=[tuple(int(un[c]) for c in t.vertices) for t in m.loop_triangles if da[t.vertices[0]] and R[un[t.vertices[0]]]==pr]; tr=[t for t in tr if len(set(t))==3]; bv=BVHTree.FromPolygons([tuple(float(c) for c in p) for p in P],tr,all_triangles=True); solto=0
for i in np.where((R>=0)&(R!=pr)&(d<raio+.06))[0]:
    co,_,f_,dist=bv.find_nearest(tuple(float(c) for c in P[i]))
    if f_ is None or dist>.03: continue
    x,y,z=[P[c] for c in tr[f_]]; e0,e1,e2=y-x,z-x,np.array(co)-x; a00,a01,a11,b0,b1=e0@e0,e0@e1,e1@e1,e2@e0,e2@e1; q_=max(a00*a11-a01*a01,1e-14); v_=(a11*b0-a01*b1)/q_; w_=(a00*b1-a01*b0)/q_
    alvo=U[tr[f_][0]]*(1-v_-w_)+U[tr[f_][1]]*v_+U[tr[f_][2]]*w_; g_=np.clip((abs(P[i,0])-.055)/.045,0,1) if P[i,2]>1.52 else 1; U[i]=U[i]*(1-g_)+alvo.clip(0)*g_; k[i]=max(k[i],1e-3); solto+=1
print('S pontos presos',solto)
t=np.argsort(-U,1)[:,4:]; np.put_along_axis(U,t,0,1); U/=U.sum(1,keepdims=True).clip(1e-9); mex=np.where(da&(k[un]>0))[0]
for g in o.vertex_groups: g.remove([int(i) for i in mex])
for i in mex:
    for b in np.where(U[un[i]]>.002)[0]: o.vertex_groups[int(b)].add([int(i)],float(U[un[i],b]),'REPLACE')
bpy.ops.wm.save_as_mainfile(filepath=saida,compress=True); print('S salvo',vezes)
