import bpy,numpy as np
o=bpy.data.objects['base']; arm=bpy.data.objects['esqueleto']; m=o.data
i=[k for k,x in enumerate(m.materials) if x.get('westplay_tex')=='nozzle_tex']; print('Q mat',i,[m.materials[k].name for k in i])
f=[p for p in m.polygons if p.material_index in i]; vs=sorted({v for p in f for v in p.vertices}); c=np.array([m.vertices[v].co for v in vs]); print('Q pontos',len(vs),'tri',sum(len(p.vertices)-2 for p in f)); print('Q min',c.min(0),'max',c.max(0),'centro',c.mean(0))
print('Q grupos',{(o.vertex_groups[g.group].name,round(g.weight,2)) for v in vs for g in m.vertices[v].groups})
u,s,w=np.linalg.svd(c-c.mean(0),full_matrices=False); print('Q eixos',w.round(3).tolist(),'extensao',np.ptp((c-c.mean(0))@w.T,axis=0))
for b in arm.data.bones:
    if 'RightHand' in b.name or b.name.startswith('r_') : print('Q osso',b.name,(arm.matrix_world@b.head_local).to_tuple(4),(arm.matrix_world@b.tail_local).to_tuple(4))
print('Q acoes',[a.name for a in bpy.data.actions][:60])
