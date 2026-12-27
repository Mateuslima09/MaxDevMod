# the lump under the armpit with the arms up: the armpit rises with the shoulder bone instead of staying with the trunk; with the
# arms down every point stays exactly where it was.   -- <teste2> <raised scene> <out> <percent that follows the shoulder>
import bpy,sys
import numpy as np
a=sys.argv[sys.argv.index('--')+1:]; T,G,saida,al=a[0],a[1],a[2],int(a[3]); P='mixamorig:'
with bpy.data.libraries.load(T) as (s,d): d.actions=['parado']
A0=d.actions[0]
with bpy.data.libraries.load(G) as (s,d): d.actions=['gandar_previa']
A1=d.actions[0]; sc=bpy.context.scene; arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; g0=(arm.animation_data.action if arm.animation_data else None,arm.data.pose_position,sc.frame_current)
arm.data.pose_position='POSE'; arm.animation_data_create(); mw=np.array(arm.matrix_world)
def pose(A,f): arm.animation_data.action=A; sc.frame_set(f); bpy.context.view_layer.update(); return {b.name:mw@np.array(b.matrix@b.bone.matrix_local.inverted())@np.linalg.inv(mw) for b in arm.pose.bones},{l:mw[:3,:3]@np.array(arm.pose.bones[P+l+'Arm'].head)+mw[:3,3] for l in ('Left','Right')}
o=[o for o in bpy.data.objects if o.type=='MESH'][0]; m=o.data; ma=np.array(o.matrix_world); cam={i for i,t in enumerate(m.materials) if t.name=='camisa'}
vs=np.array(sorted({v for p in m.polygons if p.material_index in cam for v in p.vertices})); C=np.array([(o.matrix_world@m.vertices[int(v)].co)[:]+(1,) for v in vs]); nb=[g.name for g in o.vertex_groups]; W=np.zeros((len(vs),len(nb))); loc={int(v):k for k,v in enumerate(vs)}
for k,v in enumerate(vs):
    for g in m.vertices[int(v)].groups: W[k,g.group]=g.weight
W/=W.sum(1,keepdims=True); D0,h0=pose(A0,60); PO=[pose(A1,f)[0] for f in (900,1120)]
M=lambda D,W:np.einsum('ij,jkl->ikl',W,np.array([D.get(n,np.eye(4)) for n in nb])); p0=np.einsum('nij,nj->ni',M(D0,W),C)
_,un=np.unique(np.round(p0[:,:3]/2e-5).astype(np.int64),axis=0,return_inverse=True); un=un.ravel(); n=un.max()+1; pr=np.zeros(n,int); pr[un]=np.arange(len(vs)); U=W[pr]; q0=p0[pr]
E=np.array([[un[loc[e.vertices[0]]],un[loc[e.vertices[1]]]] for e in m.edges if e.vertices[0] in loc and e.vertices[1] in loc]); E=np.unique(np.sort(E[E[:,0]!=E[:,1]],1),axis=0); gr=np.bincount(E.ravel(),minlength=n).clip(1)
def media(X): s=np.zeros_like(X); np.add.at(s,E[:,0],X[E[:,1]]); np.add.at(s,E[:,1],X[E[:,0]]); return s/gr.reshape(-1,*[1]*(X.ndim-1))
sd=np.where(q0[:,0]>h0['Left'][0]/2+h0['Right'][0]/2,0,1); J=np.array([h0['Left'],h0['Right']])[sd]; d=np.linalg.norm(q0[:,:3]-(J-[0,0,.07]),axis=1); sv=lambda x,a_,b:(lambda t:t*t*(3-2*t))(np.clip((x-a_)/(b-a_),0,1))
k=(1-sv(d,.10,.19)); reg=k>.001; print('X pontos',int(reg.sum()))
br=np.array([[('Left','Right')[e] in x and any(t in x for t in ('Arm','Hand')) for x in nb] for e in (0,1)])[sd]
N=U*~br; fr=N.sum(1)<.05
for e,l in enumerate(('Left','Right')): N[fr&(sd==e)]=0; N[fr&(sd==e),nb.index(P+'Spine2')]=1
N/=N.sum(1,keepdims=True); B=U*br; f2=B.sum(1)<.02
for e,l in enumerate(('Left','Right')): B[f2&(sd==e)]=0; B[f2&(sd==e),nb.index(P+l+'Arm')]=1
B/=B.sum(1,keepdims=True); w=(U*br).sum(1); w0=w.copy(); gd=np.linspace(0,1,21)
def ergue(w,i=slice(None)):
    V=N[i]*(1-w[:,None])+B[i]*w[:,None]; r=np.einsum('nij,nj->ni',np.linalg.inv(M(D0,V)),q0[i]); return [np.einsum('nij,nj->ni',M(D,V),r)[:,:3] for D in PO]
ii=np.where(reg)[0]
X=ergue(w); med=lambda X:[round(float(np.linalg.norm((x-media(x))[ii],axis=1).mean()*1000),2) for x in X]; print('X aspereza antes',med(X))
fa=np.array([np.array(pose(A0,60)[0][P+l+'Arm'][:3,:3])@(np.array(arm.data.bones[P+l+'ForeArm'].head_local)-np.array(arm.data.bones[P+l+'Arm'].head_local)) for l in ('Left','Right')]); fa=(mw[:3,:3]@fa.T).T; fa/=np.linalg.norm(fa,axis=1)[:,None]
J0=np.array([h0['Left'],h0['Right']])[sd]; v_=q0[:,:3]-J0; t_=(v_*fa[sd]).sum(1); perp=v_-t_[:,None]*fa[sd]; lado=np.where(sd==0,1,-1); dentro=sv(-perp[:,0]*lado,-.02,.025)
# the bottom of the armpit goes up with the shoulder, not with the trunk: it stayed behind and hung as a lump
k=(1-sv(d,.10,.20))*(1-sv(q0[:,2],J0[:,2]-.02,J0[:,2]+.04))*sv(q0[:,2],J0[:,2]-.17,J0[:,2]-.06); reg=k>.001; f_=(k*al/100)[:,None]; Om=np.zeros_like(N); Om[np.arange(n),np.array([nb.index(P+l+'Shoulder') for l in ('Left','Right')])[sd]]=1; N=N*(1-f_)+Om*f_
X=ergue(w); print('X pontos',int(reg.sum()))
print('X aspereza depois',med(X),'peso mudou max',round(float(abs(w-w0).max()),2))
V=N*(1-w[:,None])+B*w[:,None]; V[~reg]=U[~reg]; t=np.argsort(-V,1)[:,4:]; np.put_along_axis(V,t,0,1); V/=V.sum(1,keepdims=True); V=V[un]; mex=np.where(reg[un])[0]; r=np.einsum('nij,nj->ni',np.linalg.inv(M(D0,V)),p0); co=(np.linalg.inv(ma)@r.T).T
for g in o.vertex_groups: g.remove([int(vs[i]) for i in mex])
for i in mex:
    for b_ in np.where(V[i]>1e-4)[0]: o.vertex_groups[int(b_)].add([int(vs[i])],float(V[i,b_]),'REPLACE')
    m.vertices[int(vs[i])].co=co[i,:3]
arm.animation_data.action=g0[0]; arm.data.pose_position=g0[1]; sc.frame_set(g0[2]); [bpy.data.actions.remove(x) for x in (A0,A1) if x.users==0]
bpy.ops.wm.save_as_mainfile(filepath=saida,compress=True); print('X salvo')
