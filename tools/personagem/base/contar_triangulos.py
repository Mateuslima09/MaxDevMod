import bpy
d=bpy.context.evaluated_depsgraph_get(); t=0
for o in bpy.context.scene.objects:
    if o.type=='MESH' and not o.name.startswith('bpy'):
        e=o.evaluated_get(d).to_mesh(); n=sum(len(p.vertices)-2 for p in e.polygons); t+=n; print('V  conta',o.name,n)
print('V  conta TOTAL',t)
