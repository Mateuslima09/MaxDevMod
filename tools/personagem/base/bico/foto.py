# <blend> -- <prefix> <angle:elev:size:cx:cz ...>   workbench-like look at the shapes, or the finished texture
import bpy,sys,math
a=sys.argv[sys.argv.index('--')+1:]; sc=bpy.context.scene
C={'azul':(.03,.16,.36,1),'preto':(.02,.02,.022,1),'aco':(.45,.44,.42,1),'trava':(.5,.44,.33,1),'latao':(.45,.27,.08,1),'borracha':(.012,.012,.013,1),'furo':(.004,.004,.004,1)}
for m in bpy.data.materials:
    if m.name in C and not m.use_nodes:
        m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value=C[m.name]; b.inputs['Metallic'].default_value=.6 if m.name in('aco','latao','trava') else 0; b.inputs['Roughness'].default_value=.4
for o in bpy.data.objects:
    if o.name=='azul_alto': o.hide_render=True
sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.42,.43,.45); w.use_nodes=False; sc.world=w; sc.eevee.use_gtao=True; sc.eevee.gtao_distance=.03
for e,r in ((2.0,(.9,0,-.5)),(.7,(1.1,0,2.4)),(.6,(1.2,0,.7))):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=560; sc.render.resolution_y=900
for i,s in enumerate(a[1:]):
    g,e,t,x,z=[float(k) for k in s.split(':')]; g=math.radians(g); e=math.radians(e); c.location=(x+math.sin(g)*3*math.cos(e),-math.cos(g)*3*math.cos(e),z+3*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); c.data.ortho_scale=t; sc.render.filepath='%s_%02d.jpg'%(a[0],i); bpy.ops.render.render(write_still=True)
