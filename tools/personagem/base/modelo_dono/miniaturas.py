# the pictures of each piece for the Launcher's Personalizar, one scene for all   -- <folder>
import bpy,sys,math,os
pasta=sys.argv[-1]; os.makedirs(pasta,exist_ok=True); sc=bpy.context.scene; o=bpy.data.objects['base']; m=o.data; arm=bpy.data.objects['esqueleto']; arm.data.pose_position='POSE'
nada=[i for i,x in enumerate(m.materials) if x.name=='nada']; nada=nada[0] if nada else None; BARBA=['','barba_rala','barba_curta','barba_cheia','cavanhaque','bigode']
if nada is None: m.materials.append(bpy.data.materials.new('nada')); nada=len(m.materials)-1
x=m.materials[nada]; x.use_nodes=True; x.node_tree.nodes.clear(); s=x.node_tree.nodes.new('ShaderNodeOutputMaterial'); t=x.node_tree.nodes.new('ShaderNodeBsdfTransparent'); x.node_tree.links.new(t.outputs[0],s.inputs[0]); x.blend_method='CLIP'; x.shadow_method='NONE'
nomes=[x.name for x in m.materials]; orig=[p.material_index for p in m.polygons]
def ve(n,c):
    if n in('corpo','rosto'): return True
    if n.startswith('pele_tronco'): return not c['shirt']
    if n.startswith('pele_pernas'): return not c['trousers']
    if n.startswith('pele_pes'): return not c['shoes']
    if n in('camisa','camisa_gola'): return c['shirt']
    if n=='calca': return c['trousers']
    if n=='tenis': return c['shoes']
    if n.startswith('oculos'): return c['glasses']
    if n in('pulseira','caixa','mostrador'): return c['watch']
    if n=='cabelo_maquina1': return c['head'] in(1,3,4)
    if n in('cabelo_base','cabelo_fio'): return c['head']==2
    if n=='chapeu': return c['head']==3
    if n=='chapeu_palha': return c['head']==4
    return n.replace('_fio','')==BARBA[c['beard']]
sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.055,.06,.07); sc.world=w; w.use_nodes=False
for e,r in ((3.0,(.9,0,-.5)),(1.6,(1.1,0,2.4)),(1.2,(1.2,0,.6))):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; sc.render.image_settings.file_format='JPEG'; sc.render.image_settings.quality=88; sc.render.resolution_x=sc.render.resolution_y=192
P='mixamorig:'; mw=arm.matrix_world; bpy.context.view_layer.update(); cab=mw@arm.pose.bones[P+'Head'].head; pulso=mw@arm.pose.bones[P+'LeftHand'].head; print('M',cab,pulso)
base=dict(head=2,beard=1,glasses=0,shirt=1,trousers=1,shoes=1,watch=0)
from mathutils import Vector as V
rosto=(cab+V((0,0,.09)),25,.36); rosto2=(cab+V((0,0,.045)),20,.26); chap=(cab+V((0,0,.11)),25,.5); F=[]
for i in range(3): F.append(('hair_%d'%i,dict(head=i),rosto))
for i,h in enumerate((2,3,4)): F.append(('hat_%d'%i,dict(head=h),chap))
for i in range(6): F.append(('beard_%d'%i,dict(beard=i),rosto2))
for i in range(2): F.append(('glasses_%d'%i,dict(glasses=i),(cab+V((0,0,.075)),20,.26)))
for i in range(2): F.append(('shirt_%d'%i,dict(shirt=i),(V((0,cab.y,1.27)),20,.8)))
for i in range(2): F.append(('trousers_%d'%i,dict(trousers=i),(V((0,cab.y,.62)),20,1.15)))
for i in range(2): F.append(('shoes_%d'%i,dict(shoes=i),(V((0,cab.y-.03,.1)),35,.5)))
for i in range(2): F.append(('watch_%d'%i,dict(watch=i,shirt=0),(pulso,30,.3)))
for n,x,(q,g,t) in F:
    cfg={**base,**x}; vis=[ve(k,cfg) if k!='nada' else True for k in nomes]
    m.polygons.foreach_set('material_index',[i if vis[i] else nada for i in orig]); m.update(); g=math.radians(g)
    c.location=(q.x+math.sin(g)*4,q.y-math.cos(g)*4,q.z); c.rotation_euler=(math.pi/2,0,g); c.data.ortho_scale=t; sc.render.filepath=pasta+'/'+n+'.jpg'; bpy.ops.render.render(write_still=True)
