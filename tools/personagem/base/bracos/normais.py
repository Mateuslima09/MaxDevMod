# light on the skin round the shoulders: one smooth normal per place, between the arms-down and the arms-up shape -- <out> <share of arms-up>
import bpy,sys,numpy as np; S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"; sys.path.insert(0,S+'ombro'); import poe_pose
a=sys.argv[sys.argv.index('--')+1:]; saida,q=a[0],float(a[1]); o=bpy.data.objects['base']; m=o.data; arm=bpy.data.objects['esqueleto']; P='mixamorig:'
with bpy.data.libraries.load(S+'jogo2/previa18.blend') as (s,d): d.actions=['gandar_previa']
mo=np.array(o.matrix_world); mw=np.array(arm.matrix_world); mi=np.linalg.inv(mw); nv=len(m.vertices)
co=np.empty(nv*3); m.vertices.foreach_get('co',co); X=co.reshape(-1,3)@mo[:3,:3].T+mo[:3,3]
nb=[b.name for b in arm.data.bones]; gn={g.index:nb.index(g.name) for g in o.vertex_groups if g.name in nb}; W=np.zeros((nv,len(nb)))
for v in m.vertices:
    for g in v.groups:
        if g.group in gn: W[v.index,gn[g.group]]+=g.weight
W/=W.sum(1,keepdims=True).clip(1e-9)
pele={i for i,x in enumerate(m.materials) if x.name in('corpo','rosto','pele_tronco','pele_braco')}
ps=[p for p in m.polygons if p.material_index in pele]; ids=sorted({v for p in ps for v in p.vertices}); ch={}; no=-np.ones(nv,int)
for i in ids: no[i]=ch.setdefault(tuple(np.round(X[i],4)),len(ch))
n=len(ch); T=np.array([[p.vertices[0],p.vertices[k],p.vertices[k+1]] for p in ps for k in range(1,len(p.vertices)-1)])
# faces present twice (skin split in layers) count once
_,u=np.unique(np.sort(no[T],1),axis=0,return_index=True); T=T[u]
def suave(Y):
    f=np.cross(Y[T[:,1]]-Y[T[:,0]],Y[T[:,2]]-Y[T[:,0]]); N=np.zeros((n,3)); f/=np.linalg.norm(f,axis=1,keepdims=True).clip(1e-12)
    for k in range(3):
        e1=Y[T[:,(k+1)%3]]-Y[T[:,k]]; e2=Y[T[:,(k+2)%3]]-Y[T[:,k]]; an=np.arccos(np.clip((e1*e2).sum(1)/(np.linalg.norm(e1,axis=1)*np.linalg.norm(e2,axis=1)).clip(1e-12),-1,1)); np.add.at(N,no[T[:,k]],f*an[:,None])
    return N/np.linalg.norm(N,axis=1,keepdims=True).clip(1e-12)
poe_pose.pose(bpy.data.actions['gandar_previa'],900)
D=np.array([mw@np.array(arm.pose.bones[x].matrix@arm.data.bones[x].matrix_local.inverted())@mi for x in nb]); M=np.einsum('vb,bij->vij',W,D); Y=np.einsum('vij,vj->vi',M[:,:3,:3],X)+M[:,:3,3]
rep=np.zeros(n,int); rep[no[ids]]=ids; A=suave(X); B=suave(Y); B=np.einsum('vij,vj->vi',np.linalg.inv(M[rep][:,:3,:3]+1e-6*np.eye(3)),B); B/=np.linalg.norm(B,axis=1,keepdims=True)
mal=~np.isfinite(B).all(1); B[mal]=A[mal]; C=A*(1-q)+B*q; C/=np.linalg.norm(C,axis=1,keepdims=True).clip(1e-9)
hs=[mw[:3,:3]@np.array(arm.data.bones[P+l+'Arm'].head_local)+mw[:3,3] for l in('Left','Right')]; d=np.min([np.linalg.norm(X-h,axis=1) for h in hs],0); f=np.clip((.30-d)/.08,0,1); f=f*f*(3-2*f)
m.use_auto_smooth=True; m.calc_normals_split(); N=np.empty(len(m.loops)*3); m.loops.foreach_get('normal',N); N=N.reshape(-1,3); lv=np.empty(len(m.loops),int); m.loops.foreach_get('vertex_index',lv)
lp=np.zeros(len(m.loops),bool)
for p in ps: lp[p.loop_start:p.loop_start+p.loop_total]=True
R3=mo[:3,:3]/np.linalg.norm(mo[:3,0]); k=np.nonzero(lp&(f[lv]>0))[0]; g=f[lv[k]][:,None]; novo=C[no[lv[k]]]@R3; dif=np.degrees(np.arccos(np.clip((novo*N[k]).sum(1),-1,1))); N[k]=N[k]*(1-g)+novo*g; N[k]/=np.linalg.norm(N[k],axis=1,keepdims=True).clip(1e-9)
print('Q cantos',len(k),'mudanca graus: medio',dif.mean().round(1),'95%',np.quantile(dif,.95).round(1),'max',dif.max().round(1))
m.normals_split_custom_set(N.tolist())
for b in arm.pose.bones: b.matrix_basis.identity()
bpy.ops.wm.save_as_mainfile(filepath=saida); print('Q ok')
