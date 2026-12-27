# the character with the new nozzle in his hand, without the sample hose: blender -b mao.blend --python tira_mangueira.py -- <out>
import bpy,bmesh,sys
o=bpy.data.objects['base']; m=o.data; i=[k for k,x in enumerate(m.materials) if x.name.startswith('mangueira')]; assert len(i)==1,[x.name for x in m.materials]
# (the materials' count stays right: the empty slot goes too)
bm=bmesh.new(); bm.from_mesh(m); bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index==i[0]],context='FACES'); bmesh.ops.delete(bm,geom=[v for v in bm.verts if not v.link_faces],context='VERTS'); bm.to_mesh(m); bm.free()
o.active_material_index=i[0]; bpy.context.view_layer.objects.active=o; bpy.ops.object.material_slot_remove()
arm=bpy.data.objects['esqueleto']; arm.animation_data_create(); arm.animation_data.action=bpy.data.actions['parado']
print('V materiais',len(m.materials),[x.name for x in m.materials][-2:],'faces do bico',sum(1 for p in m.polygons if m.materials[p.material_index].name.startswith('bico')),'usos',{k:sum(1 for p in m.polygons if p.material_index==k) for k in range(len(m.materials)-2,len(m.materials))},'sem osso',sum(1 for v in m.vertices if not v.groups),[ob.name for ob in bpy.data.objects]); bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
