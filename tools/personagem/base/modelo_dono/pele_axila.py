# bare chest, arms up: the side of the trunk followed the arm and stretched like a wing. Below the armpit each point of skin is the
# trunk's or the arm's, by the way it faces; with the arms down nothing moves.   -- <teste2> <out> <smoothing rounds> <metres up> <how much the fold stays with the trunk>
import bpy,sys
import numpy as np
T,saida,nr,sobe,pot=sys.argv[-5],sys.argv[-4],int(sys.argv[-3]),float(sys.argv[-2]),float(sys.argv[-1]); P="mixamorig:"
with bpy.data.libraries.load(T) as (s,d): d.actions=['parado']
sc=bpy.context.scene; arm=bpy.data.objects['esqueleto']; o=bpy.data.objects['base']; m=o.data; ac=arm.animation_data.action
arm.data.pose_position='POSE'; arm.animation_data.action=d.actions[0]; sc.frame_set(60); bpy.context.view_layer.update(); mw=np.array(arm.matrix_world); mi=np.linalg.inv(mw)
nb=[b.name for b in arm.data.bones]; D=np.array([mw@np.array(arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted())@mi for n in nb]); H={n:mw[:3,:3]@np.array(arm.pose.bones[n].head)+mw[:3,3] for n in nb}
pele=[i for i,x in enumerate(m.materials) if x.name in ('corpo','rosto') or x.name.startswith('pele_')]; ids=sorted({v for p in m.polygons if p.material_index in pele for v in p.vertices}); co=np.array([m.vertices[i].co[:] for i in ids]); mo=np.array(o.matrix_world); R=co@mo[:3,:3].T+mo[:3,3]
gn={g.index:g.name for g in o.vertex_groups}; W=np.zeros((len(ids),len(nb)))
for k,i in enumerate(ids):
    for g in m.vertices[i].groups:
        if gn[g.group] in nb: W[k,nb.index(gn[g.group])]+=g.weight
W/=W.sum(1,keepdims=True); M0=np.einsum('vb,bij->vij',W,D); X=np.einsum('vij,vj->vi',M0[:,:3,:3],R)+M0[:,:3,3]
# the parts share their edges point by point: one node for each place
ch={}; no=np.array([ch.setdefault(tuple(np.round(c,4)),len(ch)) for c in co]); n=len(ch); pos=np.zeros((n,3)); pos[no]=X; w=np.zeros((n,len(nb))); w[no]=W; loc={i:k for k,i in enumerate(ids)}
nr_=np.zeros((n,3)); E=set()
for p in m.polygons:
    if p.material_index not in pele: continue
    q=[no[loc[v]] for v in p.vertices]; a=pos[q]; f=sum((np.cross(a[i]-a[0],a[i+1]-a[0]) for i in range(1,len(q)-1)),np.zeros(3)); nr_[q]+=f
    for i in range(len(q)): E.add((q[i-1],q[i])); E.add((q[i],q[i-1]))
nr_/=np.linalg.norm(nr_,axis=1,keepdims=True).clip(1e-12); E=np.array(sorted(E)); g=np.bincount(E[:,0],minlength=n).clip(1)
def media(x): return np.stack([np.bincount(E[:,0],weights=x[E[:,1],j],minlength=n) for j in range(x.shape[1])],1)/g[:,None]
sv=lambda x,a,b:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1)); novo=w.copy()
for l,s in (('Left',1),('Right',-1)):
    B=[nb.index(k) for k in nb if k.startswith(P+l+'Arm') or k.startswith(P+l+'ForeArm') or k.startswith(P+l+'Hand')]; J=H[P+l+'Arm']; C=H[P+l+'ForeArm']; Mao=H[P+l+'Hand']
    def eixo(a,b): t=np.clip(((pos-a)@(b-a))/((b-a)@(b-a)),0,1); q=a+t[:,None]*(b-a); return np.linalg.norm(pos-q,axis=1),((pos-q)*nr_).sum(1)
    d1,f1=eixo(J,C); d2,f2=eixo(C,Mao); d=np.minimum(d1,d2); f=np.where(d1<=d2,f1,f2); wa=w[:,B].sum(1); lado=(pos[:,0]*s>0)
    ehbraco=((d<.085)&(f>0)).astype(float); ehbraco[wa<.02]=0; ehbraco[pos[:,2]<C[2]-.02]=(wa[pos[:,2]<C[2]-.02]>.5)
    lb=ehbraco[:,None]
    for _ in range(4): lb=lb*.4+media(lb)*.6
    lb=(lb>.5).astype(float)
    k=(1-sv(pos[:,2],J[2]-.10+sobe,J[2]-.03+sobe))*lado*(wa>.001); alvo=(wa*(1-k)+lb[:,0]*k)[:,None]; perto=(sv(-np.abs(pos[:,2]-(J[2]-.09+sobe/2)),-.10-sobe/2,-.05-sobe/2)*lado)[:,None]
    for _ in range(nr): alvo=alvo*(1-.6*perto)+media(alvo)*.6*perto
    dobra=(1-sv(pos[:,2],J[2]-.06,J[2]-.01))*sv(pos[:,2],J[2]-.19,J[2]-.14)*lado; a0=alvo[:,0].clip(0,1); t=a0*(1-dobra)+a0**pot*dobra; Nn=novo.copy(); Nn[:,B]=0; z0=Nn.sum(1); fal=z0<1e-4; z=pos[:,2]; Nn[fal]=0; Nn[fal,nb.index(P+'Spine2')]=1; Nn/=Nn.sum(1,keepdims=True); A=np.zeros_like(novo); A[:,B]=novo[:,B]; za=A.sum(1); fa=za<1e-4; A[fa]=0; A[fa,nb.index(P+l+'Arm')]=1; A/=A.sum(1,keepdims=True)
    mud=lado&(np.abs(t-wa)>1e-4); novo[mud]=Nn[mud]*(1-t[mud,None])+A[mud]*t[mud,None]; print('P',l,'junta z',J[2].round(3),'mudaram',int(mud.sum()),'tronco',int(((lb[:,0]<.5)&(k>.5)).sum()),'braco',int(((lb[:,0]>.5)&(k>.5)).sum()))
ordem=np.argsort(-novo,axis=1)[:,:4]; f4=np.zeros_like(novo); np.put_along_axis(f4,ordem,np.take_along_axis(novo,ordem,1),1); f4/=f4.sum(1,keepdims=True); mud=np.abs(f4-w).max(1)>1e-3
M1=np.einsum('vb,bij->vij',f4,D); r=np.einsum('vij,vj->vi',np.linalg.inv(M1),np.c_[pos,np.ones(n)])[:,:3]; r=(r-mo[:3,3])@np.linalg.inv(mo[:3,:3]).T
m.use_auto_smooth=True; m.calc_normals_split(); N0=np.empty(len(m.loops)*3,np.float32); m.loops.foreach_get('normal',N0); N0=N0.reshape(-1,3).astype(float); vi=np.empty(len(m.loops),np.int32); m.loops.foreach_get('vertex_index',vi)
gi={g.name:g for g in o.vertex_groups}
for b in nb:
    if b not in gi: gi[b]=o.vertex_groups.new(name=b)
aj={}
for k,i in enumerate(ids):
    q=no[k]
    if not mud[q]: continue
    for g_ in list(m.vertices[i].groups): o.vertex_groups[g_.group].remove([i])
    for j in np.nonzero(f4[q]>0)[0]: gi[nb[j]].add([i],float(f4[q,j]),'REPLACE')
    m.vertices[i].co=r[q]; aj[i]=np.linalg.inv(M1[q][:3,:3])@M0[k][:3,:3]
for l_ in range(len(vi)):
    if vi[l_] in aj: v=aj[vi[l_]]@N0[l_]; N0[l_]=v/np.linalg.norm(v)
m.update(); m.normals_split_custom_set([tuple(x) for x in N0]); arm.animation_data.action=ac; sc.frame_set(1); print('P mudou',len(aj)); bpy.ops.wm.save_as_mainfile(filepath=saida)
