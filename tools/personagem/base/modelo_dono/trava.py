# with the arms down the shirt stays exactly where the owner approved it: each point's rest place is moved so that, with the new
# bone shares, it stands where the old ones put it. Only what happens with the arms up changes.
import bpy,sys
import numpy as np
from mathutils import Matrix,Vector
a=sys.argv[sys.argv.index('--')+1:]; antes,cena,saida=a[:3]
with bpy.data.libraries.load(cena) as (s,d): d.actions=['parado']
act=d.actions[0]; arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]
novos={o.name:o for o in bpy.data.objects if o.type=='MESH'}
with bpy.data.libraries.load(antes) as (s,d): d.objects=[n for n in s.objects if n in novos]
velhos=dict(zip(novos,[None]*len(novos)))
for o in d.objects: velhos[o.name.rsplit('.',1)[0] if o.name.rsplit('.',1)[0] in novos and o.name not in novos else o.name]=o
guarda=(arm.animation_data.action if arm.animation_data else None,arm.data.pose_position,bpy.context.scene.frame_current)
arm.data.pose_position='POSE'; arm.animation_data_create(); arm.animation_data.action=act; bpy.context.scene.frame_set(60); bpy.context.view_layer.update()
D={b.name:np.array(b.matrix@b.bone.matrix_local.inverted()) for b in arm.pose.bones}
def mats(o):
    nb={g.index:g.name for g in o.vertex_groups}; M=np.zeros((len(o.data.vertices),4,4))
    for i,v in enumerate(o.data.vertices):
        t=0
        for g in v.groups:
            n=nb.get(g.group)
            if n in D and g.weight>0: M[i]+=D[n]*g.weight; t+=g.weight
        M[i]=M[i]/t if t else np.eye(4)
    return M
c0T=lambda c:c.T
def co(o): return np.array([v.co[:]+(1,) for v in o.data.vertices])
for n,o in novos.items():
    v=velhos.get(n)
    if v is None or len(v.data.vertices)!=len(o.data.vertices): print('T',n,'sem par',v and len(v.data.vertices),len(o.data.vertices)); continue
    Mo=np.array(o.matrix_world); inv=np.linalg.inv(np.array(arm.matrix_world))@Mo; c1,c0=co(o),co(v); print('T',n,len(c1),'descanso difere max %.4f'%np.abs(c1-c0).max())
    fa=[tuple(p.vertices) for p in o.data.polygons]; fb=[tuple(p.vertices) for p in v.data.polygons]; dd=np.linalg.norm(c1[:,:3]-c0[:,:3],axis=1); w=np.where(dd>1e-4)[0]; print('T faces iguais',fa==fb,'pontos diferentes',len(w),'x',c1[w,0].min().round(2),c1[w,0].max().round(2),'z',c1[w,2].min().round(2),c1[w,2].max().round(2),'mediana mm',round(np.median(dd[w])*1000,1))
    if fa!=fb: continue
    A,B=mats(o),mats(v); r=(inv@c0.T).T; p1=np.einsum('nij,nj->ni',A,r); p0=np.einsum('nij,nj->ni',B,(inv@c0T(c0)).T); dif=p1[:,:3]-p0[:,:3]; l=np.linalg.norm(dif,axis=1); k=l>1e-5
    print('T mudou',int(k.sum()),'max mm',round(l.max()*1000,1),'altura max mm',round(dif[:,2].max()*1000,1),round(dif[:,2].min()*1000,1))
    q=r.copy()
    for i in np.where(k)[0]: q[i]=np.linalg.solve(A[i],p0[i])
    s=np.linalg.norm(q[:,:3]-r[:,:3],axis=1); q2=(np.linalg.inv(inv)@q.T).T; print('T descanso andou max mm',round(s.max()*1000,1)); 
    for i in np.where(k)[0]: o.data.vertices[i].co=q2[i,:3]
    e=np.einsum('nij,nj->ni',A,q)[:,:3]-p0[:,:3]; print('T sobra mm',round(np.abs(e).max()*1000,4)); o.data.update()
for v in d.objects:
    if v: bpy.data.objects.remove(v)
arm.animation_data.action=guarda[0]; arm.data.pose_position=guarda[1]; bpy.context.scene.frame_set(guarda[2]); bpy.data.actions.remove(act) if act.users==0 else None
bpy.ops.wm.save_as_mainfile(filepath=saida,compress=True); print('T salvo')
