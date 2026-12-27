# Dress the light base with the pieces asked for and save one joined mesh, ready for ../exportar_scs.py.
#   PEC=<light pieces> blender -b <light base.blend> --python 13_vestir_para_o_jogo.py -- <S> <out.blend> <piece+piece> <texture folder> <prefix>
# <S>: the folder with campos.py, regras.json and vestir_previa.py (as vest.py). Every material keeps what the game
# needs in custom properties: westplay_tex (its picture), westplay_effect (opaque, cut out or blended), westplay_spec.
import bpy,sys,os,numpy as np
S,saida,conj,pasta,prefixo=sys.argv[-5:]
src=open(S+'/vest.py',encoding='utf-8').read(); src=src[:src.index("if arm.animation_data is None")]
sys.argv=['x','--',S,'x',conj,'x']; exec(compile(src,'vest','exec'))
os.makedirs(pasta,exist_ok=True); feitas={}
def tga(im,nome,alfa):   # the picture's own bytes, no view transform
    w,h=im.size; p=np.empty(w*h*4,np.float32); im.pixels.foreach_get(p); p=(p.reshape(h,w,4)*255+.5).clip(0,255).astype(np.uint8); q=p[:,:,[2,1,0,3] if alfa else [2,1,0]]
    open('%s/%s_%s.tga'%(pasta,prefixo,nome),'wb').write(bytes([0,0,2,0,0,0,0,0,0,0,0,0,w&255,w>>8,h&255,h>>8,32 if alfa else 24,8 if alfa else 0])+q.tobytes())
obs=[body,bpy.data.objects['olhos']]+[o for o in bpy.data.objects if o.type=='MESH' and o.name.split('.')[0] in ped]; total=0
for o in obs:
    for x in bpy.context.view_layer.objects: x.select_set(False)
    o.select_set(True); bpy.context.view_layer.objects.active=o
    if o.data.users>1: o.data=o.data.copy()
    for m in list(o.modifiers):
        if m.type=='ARMATURE': o.modifiers.remove(m)
        else: bpy.ops.object.modifier_apply(modifier=m.name)
    for n in ('vis','x','_r'):
        if n in o.vertex_groups: o.vertex_groups.remove(o.vertex_groups[n])
    for uv in o.data.uv_layers: uv.name='UVMap'
    for m in o.data.materials:
        k=m.node_tree; b=k.nodes.get('Principled BSDF') or [n for n in k.nodes if n.type=='BSDF_PRINCIPLED'][0]; im=[n.image for n in k.nodes if n.type=='TEX_IMAGE' and n.image][0]; ef={'CLIP':'eut2.dif.spec.a','HASHED':'eut2.dif.spec.a','BLEND':'eut2.dif.spec.over'}.get(m.blend_method,'eut2.dif.spec'); alfa=ef!='eut2.dif.spec'
        if (im.name,alfa) not in feitas:
            feitas[(im.name,alfa)]=('player' if o is body else (o.name.split('.')[0]+'_fio' if m.name.split('.')[0].endswith('_fio') else o.name.split('.')[0])); tga(im,feitas[(im.name,alfa)],alfa)
        r=b.inputs['Roughness'].default_value; m['westplay_tex']=feitas[(im.name,alfa)]; m['westplay_effect']=ef; m['westplay_spec']=float(max(.03,(1-r)*.5)); m['westplay_shine']=float(8+(1-r)*70)
        print('V  material',o.name,m.name,'->',m['westplay_tex'],ef,im.size[:],'cor',[round(x,2) for x in b.inputs[0].default_value][:3],'ligada',bool(b.inputs[0].links))
    n=sum(len(p.vertices)-2 for p in o.data.polygons); total+=n; print('V  ',o.name,n)
# a thing in the hand (MAO=<scene of the MaxDevMod man holding it>|<texture name>): the same skeleton, so its faces come as they are
if os.environ.get('MAO'):
    cena,tex=os.environ['MAO'].split('|')
    with bpy.data.libraries.load(cena) as (a,b): b.objects=[x for x in a.objects if x in ('maxdevmod','esqueleto')]
    h=[x for x in b.objects if x.type=='MESH'][0]; ea=[x for x in b.objects if x.type=='ARMATURE'][0]
    for x in b.objects: sc.collection.objects.link(x)
    bpy.context.view_layer.update(); ea.data.pose_position='REST'; h.data=h.data.copy(); import bmesh
    bm=bmesh.new(); bm.from_mesh(h.data); bmesh.ops.delete(bm,geom=[q for q in bm.faces if q.material_index==0],context='FACES'); bm.to_mesh(h.data); bm.free()
    M=arm.matrix_world@ea.matrix_world.inverted()@h.matrix_world; h.parent=None; h.data.transform(M); h.matrix_world.identity(); h.modifiers.clear()
    import re
    def jogo(n):
        n=n.split(':')[-1]
        for x,y in (('HandThumb','thumb'),('HandIndex','index'),('HandMiddle','middle'),('HandRing','ring'),('HandPinky','pinky'),('Left','l_'),('Right','r_'),('Fore','fore'),('UpLeg','upleg'),('ToeBase','toe'),('Toe_End','toe_e'),('HeadTop_End','head_e')): n=n.replace(x,y)
        return re.sub(r'[^a-z0-9_]','',n.lower())[:12]
    nomes={jogo(q.name):q.name for q in arm.data.bones}
    for g in h.vertex_groups: g.name=nomes.get(g.name,g.name)
    m=h.data.materials[1]; h.data.materials.clear(); m=m.copy(); h.data.materials.append(m); m['westplay_tex']=tex; m['westplay_effect']='eut2.dif.spec'; m['westplay_spec']=.5; m['westplay_shine']=60.0
    for q in h.data.polygons: q.material_index=0
    for uv in h.data.uv_layers: uv.name='UVMap'
    bpy.data.objects.remove(ea); n=sum(len(q.vertices)-2 for q in h.data.polygons); total+=n; obs.append(h); print('V   na mao',n,'grupos',{h.vertex_groups[g.group].name for v in h.data.vertices for g in v.groups})
for x in bpy.context.view_layer.objects: x.select_set(False)
for o in obs: o.select_set(True); o.data.use_auto_smooth=True
bpy.context.view_layer.objects.active=body; bpy.ops.object.join(); body.name='base'; m=body.modifiers.new('esqueleto','ARMATURE'); m.object=arm; body.parent=arm; body.matrix_parent_inverse=arm.matrix_world.inverted()
sem=sum(1 for v in body.data.vertices if not v.groups); print('V junto',sum(len(p.vertices)-2 for p in body.data.polygons),'soma',total,'pontos sem osso',sem,'mais de 4 ossos',sum(1 for v in body.data.vertices if len(v.groups)>4),'materiais',[x.name for x in body.data.materials])
bpy.ops.wm.save_as_mainfile(filepath=saida)
