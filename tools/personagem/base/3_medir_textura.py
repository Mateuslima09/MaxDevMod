# Where each point of the texture is on the body (position, normal, occlusion), for painting it.
import bpy,sys,numpy as np
S=sys.argv[-1]; sc=bpy.context.scene; N=2048
arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]; arm.data.pose_position='REST'
b=bpy.data.objects['corpo']; s=b.modifiers.new('s','SUBSURF'); s.levels=s.render_levels=1
sc.render.engine='CYCLES'; sc.cycles.samples=1
try:
    pr=bpy.context.preferences.addons['cycles'].preferences; pr.compute_device_type='OPTIX'; pr.get_devices(); [setattr(d,'use',True) for d in pr.devices]; sc.cycles.device='GPU'
except Exception as e: print('V gpu',e)
t=bpy.data.materials.new('k'); t.use_nodes=True; n=t.node_tree; n.nodes.clear(); out=n.nodes.new('ShaderNodeOutputMaterial'); em=n.nodes.new('ShaderNodeEmission'); g=n.nodes.new('ShaderNodeNewGeometry'); ao=n.nodes.new('ShaderNodeAmbientOcclusion'); ao.samples=1; ao.inputs['Distance'].default_value=.045
im=n.nodes.new('ShaderNodeTexImage'); n.links.new(em.outputs[0],out.inputs[0]); b.data.materials.clear(); b.data.materials.append(t)
for o in bpy.context.view_layer.objects: o.select_set(o==b)
bpy.context.view_layer.objects.active=b; bpy.data.objects['olhos'].hide_render=False
for name,sock,sm in (('pos',g.outputs['Position'],1),('nor',g.outputs['Normal'],1),('ao',ao.outputs['Color'],160)):
    i=bpy.data.images.new(name,N,N,float_buffer=True,alpha=True); i.colorspace_settings.name='Non-Color'; im.image=i; n.nodes.active=im
    n.links.new(sock,em.inputs[0]); sc.cycles.samples=sm; bpy.ops.object.bake(type='EMIT',margin=10,use_clear=True)
    a=np.empty(N*N*4,np.float32); i.pixels.foreach_get(a); np.save(S+'/'+name+'.npy',a.reshape(N,N,4)); print('V',name,a.reshape(-1,4)[:,:3].min(0),a.reshape(-1,4)[:,:3].max(0),'alfa',a[3::4].mean())
