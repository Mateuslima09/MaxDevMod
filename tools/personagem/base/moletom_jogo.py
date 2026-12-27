# the scene with the hoodie, as the converter takes it: with 'mov' and without -- <mov.blend> <blend>
import bpy,sys; a,b=sys.argv[-2:]; o=bpy.data.objects['base']; arm=bpy.data.objects['esqueleto']
x=bpy.data.actions.get('vazia'); x and bpy.data.actions.remove(x)
for m in o.data.materials: 
    if m.name in('moletom','moletom_detalhes','moletom_capuz'): m['westplay_inteira']=1
    if m.name.startswith('moletom'): print('Q',m.name,m.get('westplay_tex'),m.get('westplay_cabeca'),m.get('westplay_effect'))
for q in arm.pose.bones: q.matrix_basis.identity()
print('Q uv',[u.name for u in o.data.uv_layers],'grupos',len(o.vertex_groups),'sem osso',sum(1 for v in o.data.vertices if not v.groups),'mais de 4',sum(1 for v in o.data.vertices if len([g for g in v.groups if g.weight>0])>4),[x.name for x in bpy.data.objects])
bpy.ops.wm.save_as_mainfile(filepath=a); bpy.data.objects.remove(bpy.data.objects['mov']); arm.animation_data_create(); arm.animation_data.action=bpy.data.actions['parado']; bpy.ops.wm.save_as_mainfile(filepath=b)
