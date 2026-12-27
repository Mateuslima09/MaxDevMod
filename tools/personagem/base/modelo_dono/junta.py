# the game's model with every piece in it: blender -b <one outfit> --python junta.py -- <pecas.py's scene> <out>
import bpy,sys,bmesh
de,saida=sys.argv[-2:]; base=bpy.data.objects['base']; arm=bpy.data.objects['esqueleto']; sc=bpy.context.scene; arm.data.pose_position='REST'
tem={m.name:m for m in base.data.materials}; pele=[i for i,m in enumerate(base.data.materials) if m.name in ('corpo','rosto')]
z=lambda o:sorted((round(v.co.x,4),round(v.co.y,4),round(v.co.z,4)) for v in o.data.vertices)
velho={(round(base.data.vertices[i].co.x,4),round(base.data.vertices[i].co.y,4),round(base.data.vertices[i].co.z,4)) for p in base.data.polygons if p.material_index in pele for i in p.vertices}
with bpy.data.libraries.load(de) as (a,b): b.objects=[n for n in a.objects if n!='esqueleto']
nov=[o for o in b.objects if o and o.type=='MESH']
corpo=[o for o in nov if o.name.split('.')[0]=='corpo'][0]; novo={c for c in z(corpo)}; print('T pele antiga',len(velho),'fora do lugar',len(velho-novo))
bm=bmesh.new(); bm.from_mesh(base.data); bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index in pele],context='FACES'); bm.to_mesh(base.data); bm.free()
for x in bpy.context.view_layer.objects: x.select_set(False)
for o in nov:
    sc.collection.objects.link(o); o.parent=None; o.modifiers.clear(); o.select_set(True); o.data.use_auto_smooth=True
    for i,m in enumerate(o.data.materials):
        n=m.name.split('.')[0]
        if n in ('corpo','rosto'): o.data.materials[i]=tem[n]
        else: m.name=n
base.select_set(True); bpy.context.view_layer.objects.active=base; bpy.ops.object.join(); arm.data.pose_position='POSE'; base.data.calc_loop_triangles()
print('T junto',len(base.data.loop_triangles),'pontos',len(base.data.vertices),'sem osso',sum(1 for v in base.data.vertices if not v.groups),'mats',[m.name for m in base.data.materials])
bpy.ops.file.pack_all(); bpy.ops.wm.save_as_mainfile(filepath=saida)
