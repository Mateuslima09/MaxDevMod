# the pictures of each piece for the Launcher's Personalizar, one scene for all   -- <folder>
import bpy,sys,math,os
pasta=sys.argv[-1]; os.makedirs(pasta,exist_ok=True); sc=bpy.context.scene; o=bpy.data.objects['base']; m=o.data; arm=bpy.data.objects['esqueleto']; arm.data.pose_position='REST'; sc.frame_set(30)
nada=[i for i,x in enumerate(m.materials) if x.name=='nada']; nada=nada[0] if nada else None; BARBA=['','barba_rala','barba_curta','barba_cheia','cavanhaque','bigode']
if nada is None: m.materials.append(bpy.data.materials.new('nada')); nada=len(m.materials)-1
x=m.materials[nada]; x.use_nodes=True; x.node_tree.nodes.clear(); s=x.node_tree.nodes.new('ShaderNodeOutputMaterial'); t=x.node_tree.nodes.new('ShaderNodeBsdfTransparent'); x.node_tree.links.new(t.outputs[0],s.inputs[0]); x.blend_method='CLIP'; x.shadow_method='NONE'
nomes=[x.name for x in m.materials]; inteira=m
import bmesh
for x in m.materials:
    if x.name in('camisa','camisa_gola'):
        for n in x.node_tree.nodes:
            if n.type=='TEX_IMAGE': n.image=bpy.data.images.load(os.path.join(os.path.dirname(os.environ['BOTA2']),'wb_%s_0.tga'%('camisa' if x.name=='camisa' else 'gola')))
CAM=['nua','longa','brasil','florida','moletom','moletom']; OC=['',None,'oculos_aviador','oculos_quadrado']; COR=['','grossa','fina']
def ve(n,c):
    if n in('corpo','rosto'): return True
    if n=='pele_tronco': return not c['shirt']
    if n=='pele_braco': return c['shirt'] not in(1,4,5)
    if n in('moletom','moletom_detalhes'): return c['shirt']>=4
    if n=='moletom_capuz': return c['shirt']==4
    if n=='moletom_capuz_alto': return c['shirt']==5
    if n=='pele_pernas': return not c['trousers']
    if n=='pele_canela': return c['trousers']!=1
    if n=='pele_pes': return not c['shoes']
    if n in('pele_pes_chinelo','chinelo'): return c['shoes']==4
    if n in('camisa','camisa_gola'): return c['shirt']==1
    if n.startswith('camisa_'): return n.split('_')[1]==CAM[c['shirt']]
    if n.startswith('corrente_'): return c['chain']>0 and n=='corrente_'+COR[c['chain']]+'_'+CAM[c['shirt']]
    if n=='calca': return c['trousers']==1
    if n=='calcao': return c['trousers']==2
    if n=='tenis': return c['shoes']==1
    if n=='botina_marrom': return c['shoes'] in(2,3)
    if n in('oculos_aviador','oculos_quadrado'): return n==OC[c['glasses']]
    if n.startswith('oculos'): return c['glasses']==1
    if n in('pulseira','caixa','mostrador'): return c['watch']==1
    if n=='relogio_aco': return c['watch']==2
    if n=='cabelo_maquina1': return c['head']==1 or c['head']>2
    if n in('cabelo_base','cabelo_fio'): return c['head']==2
    if n in('chapeu','chapeu_palha','bone_caramelo','bone_bege','chapeu_aba'): return c['head']==3+('chapeu','chapeu_palha','bone_caramelo','bone_bege','chapeu_aba').index(n)
    return n.replace('_fio','')==BARBA[c['beard']]
sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.055,.06,.07); sc.world=w; w.use_nodes=False
for e,r in ((3.0,(.9,0,-.5)),(1.6,(1.1,0,2.4)),(1.2,(1.2,0,.6))):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; sc.render.image_settings.file_format='JPEG'; sc.render.image_settings.quality=88; sc.render.resolution_x=sc.render.resolution_y=192
P='mixamorig:'; mw=arm.matrix_world; bpy.context.view_layer.update(); cab=mw@arm.pose.bones[P+'Head'].head; pulso=mw@arm.pose.bones[P+'LeftHand'].head; print('M',cab,pulso)
base=dict(head=2,beard=1,glasses=0,shirt=1,trousers=1,shoes=1,watch=0,chain=0)
from mathutils import Vector as V
rosto=(cab+V((0,0,.09)),25,.36); rosto2=(cab+V((0,0,.045)),20,.26); chap=(cab+V((0,0,.11)),25,.5); F=[]
for i in range(3): F.append(('hair_%d'%i,dict(head=i),rosto))
for i,h in enumerate((2,3,4,5,6,7)): F.append(('hat_%d'%i,dict(head=h),chap))
for i in range(6): F.append(('beard_%d'%i,dict(beard=i),rosto2))
for i in range(4): F.append(('glasses_%d'%i,dict(glasses=i),(cab+V((0,0,.075)),20,.26)))
for i in range(6): F.append(('shirt_%d'%i,dict(shirt=i),(V((0,cab.y,1.27)),20,.8)))
for i in range(3): F.append(('trousers_%d'%i,dict(trousers=i),(V((0,cab.y,.62)),20,1.15)))
for i in range(5): F.append(('shoes_%d'%i,dict(shoes=i,trousers=2),(V((0,cab.y-.03,.13)),35,.56)))
for i in range(3): F.append(('watch_%d'%i,dict(watch=i,shirt=0),(pulso,70,.3)))
for i in range(3): F.append(('chain_%d'%i,dict(chain=i,shirt=0),(V((0,cab.y,cab.z-.17)),15,.46)))
for i in range(2): F.append(('tattoo_%d'%i,dict(shirt=0,tattoo=i),(V((0,cab.y,1.27)),15,.62)))
pl=[k for x in m.materials if x.name=='corpo' or x.name.startswith('pele') for k in x.node_tree.nodes if k.type=='TEX_IMAGE']; pim=[k.image for k in pl]; pt=bpy.data.images.load(os.path.join(os.path.dirname(os.environ['BOTA2']),'wb_player_3.tga'))
SO=os.environ.get('SO','').split(); F=[x for x in F if not SO or x[0] in SO]
bt=m.materials[nomes.index('botina_marrom')]; tn=next(n for n in bt.node_tree.nodes if n.type=='TEX_IMAGE'); im1=tn.image; im2=bpy.data.images.load(os.environ['BOTA2'])
for n,x,(q,g,t) in F:
    for k,q0 in zip(pl,pim): k.image=pt if x.get('tattoo') else q0
    tn.image=im2 if x.get('shoes')==3 else im1; cfg={**base,**x}; vis=[ve(k,cfg) if k!='nada' else True for k in nomes]
    bm=bmesh.new(); bm.from_mesh(inteira); bmesh.ops.delete(bm,geom=[f for f in bm.faces if not vis[f.material_index] or f.material_index==nada],context='FACES'); novo=inteira.copy(); bm.to_mesh(novo); bm.free(); velho=o.data; o.data=novo; g=math.radians(g)
    if velho is not inteira: bpy.data.meshes.remove(velho)
    c.location=(q.x+math.sin(g)*4,q.y-math.cos(g)*4,q.z); c.rotation_euler=(math.pi/2,0,g); c.data.ortho_scale=t; sc.render.filepath=pasta+'/'+n+'.jpg'; bpy.ops.render.render(write_still=True)
