# puts the phone or the fuel nozzle in his hand: blender -b teste.blend --python mao.py -- <wx scene> <texture> <out>
import bpy,sys,bmesh,re,numpy as np
cena,tex,saida=sys.argv[-3:]; sc=bpy.context.scene; body=bpy.data.objects['base']; arm=bpy.data.objects['esqueleto']; arm.data.pose_position='REST'
with bpy.data.libraries.load(cena) as (a,b): b.objects=[x for x in a.objects if x in ('maxdevmod','esqueleto')]
h=[x for x in b.objects if x.type=='MESH'][0]; ea=[x for x in b.objects if x.type=='ARMATURE'][0]
for x in b.objects: sc.collection.objects.link(x)
bpy.context.view_layer.update(); ea.data.pose_position='REST'; h.data=h.data.copy()
bm=bmesh.new(); bm.from_mesh(h.data); bmesh.ops.delete(bm,geom=[q for q in bm.faces if q.material_index==0],context='FACES'); bm.to_mesh(h.data); bm.free()
M=arm.matrix_world@ea.matrix_world.inverted()@h.matrix_world; h.parent=None; h.data.transform(M); h.matrix_world.identity(); h.modifiers.clear()
def jogo(n):
    n=n.split(':')[-1]
    for x,y in (('HandThumb','thumb'),('HandIndex','index'),('HandMiddle','middle'),('HandRing','ring'),('HandPinky','pinky'),('Left','l_'),('Right','r_'),('Fore','fore'),('UpLeg','upleg'),('ToeBase','toe'),('Toe_End','toe_e'),('HeadTop_End','head_e')): n=n.replace(x,y)
    return re.sub(r'[^a-z0-9_]','',n.lower())[:12]
nomes={jogo(q.name):q.name for q in arm.data.bones}
for g in h.vertex_groups: g.name=nomes.get(g.name,g.name)
# the object comes in on the old rest (arms open): taken by the hand's bones to the new one (arms down)
mov=bpy.data.objects['mov']; MW=np.array(arm.matrix_world); MI=np.linalg.inv(MW); DD={g.index:MW@np.array(arm.data.bones[g.name].matrix_local)@np.linalg.inv(np.array(mov.data.bones[g.name].matrix_local))@MI for g in h.vertex_groups if g.name in arm.data.bones}
for v in h.data.vertices:
    gs=[g for g in v.groups if g.group in DD and g.weight>0]; t=sum(g.weight for g in gs); assert t>.5; v.co=((sum(g.weight*DD[g.group] for g in gs)/t)@np.r_[np.array(v.co),1])[:3]
bpy.data.objects.remove(mov); arm.animation_data_create(); arm.animation_data.action=bpy.data.actions['parado']
m=h.data.materials[1]; h.data.materials.clear(); m=m.copy(); h.data.materials.append(m); m['westplay_tex']=tex; m['westplay_effect']='eut2.dif.spec'; m['westplay_spec']=.5; m['westplay_shine']=60.0
for q in h.data.polygons: q.material_index=0
for uv in h.data.uv_layers: uv.name='UVMap'
bpy.data.objects.remove(ea); print('V na mao',sum(len(q.vertices)-2 for q in h.data.polygons),{h.vertex_groups[g.group].name for v in h.data.vertices for g in v.groups})
for x in bpy.context.view_layer.objects: x.select_set(False)
h.data.use_auto_smooth=True; h.select_set(True); body.select_set(True); bpy.context.view_layer.objects.active=body; bpy.ops.object.join(); arm.data.pose_position='POSE'
print('V junto',len(body.data.vertices),'sem osso',sum(1 for v in body.data.vertices if not v.groups),'materiais',[x.name for x in body.data.materials]); bpy.ops.wm.save_as_mainfile(filepath=saida)
