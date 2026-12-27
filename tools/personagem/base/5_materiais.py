import bpy,sys,numpy as np
S=sys.argv[-1]
def mat(n,f,ro):
    t=bpy.data.materials.new(n); t.use_nodes=True; k=t.node_tree; b=k.nodes['Principled BSDF']; i=k.nodes.new('ShaderNodeTexImage'); i.image=bpy.data.images.load(S+'/'+f); k.links.new(i.outputs[0],b.inputs[0]); b.inputs['Roughness'].default_value=ro; b.inputs['Specular'].default_value=.3; return t
b,e=bpy.data.objects['corpo'],bpy.data.objects['olhos']
for o,t in ((b,mat('pele','base_pele.png',.62)),(e,mat('olho','base_olho.png',.25))): o.data.materials.clear(); o.data.materials.append(t)
m=e.data; u=m.uv_layers[0].data; co=np.array([v.co for v in m.vertices])
for s in (1,-1):
    q=co[co[:,0]*s>0]; c=(q.min(0)+q.max(0))/2; r=.0130
    for l in m.loops:
        p=co[l.vertex_index]
        if p[0]*s>0: u[l.index].uv=(.5+(p[0]-c[0])/r/2,.5+(p[2]-c[2]+.0012)/r/2)
bpy.ops.wm.save_as_mainfile(filepath=S+'/humano3.blend')
