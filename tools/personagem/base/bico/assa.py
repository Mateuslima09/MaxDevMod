# colours, wear and dirt, baked on one 1024 sheet -- <out.blend> <colour.png> <shine.png>
import bpy,math,sys,bmesh
saida,png,bri=sys.argv[-3:]; sc=bpy.context.scene; alto,baixo,resto=[bpy.data.objects[n] for n in('azul_alto','azul_baixo','resto')]
W=1024; im=bpy.data.images.new('cor',W,W); im2=bpy.data.images.new('bri',W,W); im2.colorspace_settings.name='Non-Color'
# one layout for both: joined in edit mode, the grip and the body with the most room
for o in(baixo,resto):
    while o.data.uv_layers: o.data.uv_layers.remove(o.data.uv_layers[0])
    o.data.uv_layers.new(name='UVMap')
for x in bpy.context.view_layer.objects: x.select_set(x in(baixo,resto))
bpy.context.view_layer.objects.active=baixo; bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.smart_project(angle_limit=math.radians(62),island_margin=.004); bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale(); bpy.ops.uv.pack_islands(rotate=True,margin=.005); bpy.ops.object.mode_set(mode='OBJECT')
class N:
    def __init__(s,m): m.use_nodes=True; s.t=m.node_tree; s.t.nodes.clear()
    def n(s,k,**p):
        x=s.t.nodes.new(k); e=p.pop('e',{})
        for a,b in p.items(): setattr(x,a,b)
        for a,b in e.items():
            if hasattr(b,'links') or isinstance(b,bpy.types.NodeSocket): s.t.links.new(b,x.inputs[a])
            else: x.inputs[a].default_value=b
        return x
    def rampa(s,f,a,b,ca=(0,0,0,1),cb=(1,1,1,1)):
        r=s.n('ShaderNodeValToRGB',e={0:f}); r.color_ramp.elements[0].position=a; r.color_ramp.elements[1].position=b; r.color_ramp.elements[0].color=ca; r.color_ramp.elements[1].color=cb; return r.outputs[0]
    def mix(s,f,a,b,modo='MIX'): return s.n('ShaderNodeMixRGB',blend_type=modo,e={0:f,1:a,2:b}).outputs[0]
    def mat(s,op,a,b): return s.n('ShaderNodeMath',operation=op,use_clamp=True,e={0:a,1:b}).outputs[0]
    def ruido(s,esc,det=6,estica=None):
        c=s.n('ShaderNodeTexCoord').outputs['Object']
        if estica: c=s.n('ShaderNodeMapping',e={0:c,'Scale':estica}).outputs[0]
        return s.n('ShaderNodeTexNoise',e={'Vector':c,'Scale':esc,'Detail':det}).outputs[0]
BR={}
def fim(k,m,cor,brilho):
    e=k.n('ShaderNodeEmission',e={0:cor}); e2=k.n('ShaderNodeEmission',e={0:brilho if not isinstance(brilho,float) else (brilho,)*3+(1,)}); o=k.n('ShaderNodeOutputMaterial',e={0:e.outputs[0]}); BR[m.name]=(e.outputs[0],e2.outputs[0],o)
def ceu(k):
    # light from above and a soft side reflection, painted in (the game adds its own on top)
    g=k.n('ShaderNodeNewGeometry'); return g,k.n('ShaderNodeSeparateXYZ',e={0:g.outputs['Normal']})
for m in bpy.data.materials:
    if m.name not in('azul','preto','aco','trava','latao','borracha','furo'): continue
    k=N(m); ao=k.n('ShaderNodeAmbientOcclusion',samples=16,e={'Distance':.018}).outputs['AO']; ao2=k.rampa(ao,.25,.95,(.32,.32,.33,1)); g,xyz=ceu(k)
    if m.name=='azul':
        # paint: uneven, rubbed pale on the edges, dirt in the corners, long scuffs
        c=k.mix(k.rampa(k.ruido(28),.35,.7),(.018,.115,.255,1),(.032,.165,.335,1)); c=k.mix(k.mat('MULTIPLY',k.rampa(k.ruido(85,10),.60,.68),.32),c,(.10,.105,.085,1)); 
        p=k.rampa(g.outputs['Pointiness'],.515,.56); c=k.mix(k.mat('MULTIPLY',p,k.mat('ADD',k.rampa(k.ruido(90,5),.42,.62),.25)),c,(.11,.30,.48,1)); f=k.rampa(g.outputs['Pointiness'],.44,.495); c=k.mix(1,c,k.mix(f,(.35,.33,.3,1),(1,1,1,1)),'MULTIPLY')
        c=k.mix(k.mat('MULTIPLY',k.rampa(k.ruido(45,3,(1,1,.12)),.62,.72),.28),c,(.05,.055,.05,1)); fim(k,m,k.mix(1,c,ao2,'MULTIPLY'),.42)
    elif m.name=='preto':
        c=k.mix(k.rampa(k.ruido(70,8),.4,.7),(.014,.014,.015,1),(.034,.034,.035,1)); b=k.n('ShaderNodeBevel',samples=8,e={'Radius':.0012}); d=k.n('ShaderNodeVectorMath',operation='DOT_PRODUCT',e={0:b.outputs[0],1:g.outputs['Normal']}).outputs['Value']; c=k.mix(k.mat('MULTIPLY',k.rampa(d,.90,.99,(1,1,1,1),(0,0,0,1)),k.rampa(k.ruido(120),.4,.6)),c,(.11,.105,.10,1)); fim(k,m,k.mix(1,c,ao2,'MULTIPLY'),.25)
    elif m.name in('aco','trava','latao'):
        a,b,suj={'aco':((.085,.083,.08,1),(.44,.43,.415,1),(.10,.09,.075,1)),'trava':((.16,.14,.11,1),(.46,.41,.33,1),(.10,.08,.06,1)),'latao':((.12,.062,.018,1),(.46,.275,.095,1),(.075,.045,.02,1))}[m.name]
        # brushed: a bright band where the side faces the light, fine lines along
        l=k.n('ShaderNodeVectorMath',operation='DOT_PRODUCT',e={0:g.outputs['Normal'],1:(-.45,-.0,.89)}).outputs['Value']; r=k.n('ShaderNodeValToRGB',e={0:k.n('ShaderNodeMapRange',e={0:l,1:-1.,2:1.}).outputs[0]}); el=r.color_ramp.elements; el[0].position=0; el[0].color=(.25,)*3+(1,); el[1].position=1; el[1].color=(.55,)*3+(1,)
        for q,w in((.38,.42),(.52,.95),(.66,.5),(.84,1)): x=el.new(q); x.color=(w,)*3+(1,)
        c=k.mix(r.outputs[0],a,b); c=k.mix(k.mat('MULTIPLY',k.rampa(k.ruido(400,2,(1,1,.06)),.4,.65),.25),c,a); c=k.mix(k.mat('MULTIPLY',k.rampa(k.ruido(80,8),.52,.72),.55),c,suj); fim(k,m,k.mix(1,c,ao2,'MULTIPLY'),.95)
    elif m.name=='borracha': fim(k,m,k.mix(1,k.mix(k.rampa(k.ruido(90,6),.4,.7),(.011,.011,.012,1),(.028,.027,.026,1)),ao2,'MULTIPLY'),.18)
    else: fim(k,m,(.004,.004,.004,1),.05)
sc.render.engine='CYCLES'; sc.cycles.device='CPU'; sc.cycles.samples=12; sc.cycles.use_denoising=False; sc.view_settings.view_transform='Standard'; b=sc.render.bake; b.margin=4
alto.hide_render=False
def assa(im,q):
    for m in bpy.data.materials:
        if m.name in BR:
            t=m.node_tree; e=BR[m.name]; t.links.new(e[q],e[2].inputs[0]); n=t.nodes.get('alvo') or t.nodes.new('ShaderNodeTexImage'); n.name='alvo'; n.image=im; t.nodes.active=n
    for o in(resto,baixo):
        for x in bpy.context.view_layer.objects: x.select_set(x is o or (o is baixo and x is alto))
        baixo.hide_render=o is resto; bpy.context.view_layer.objects.active=o; b.use_selected_to_active=o is baixo; b.cage_extrusion=.0025; b.max_ray_distance=.006; b.use_clear=o is resto
        bpy.ops.object.bake(type='EMIT')
assa(im,0); sc.cycles.samples=1; assa(im2,1)
for i,p in((im,png),(im2,bri)): i.filepath_raw=p; i.file_format='PNG'; i.save()
baixo.hide_render=False
# one object, one material
t=bpy.data.materials.new('bico'); t.use_nodes=True; nt=t.node_tree; bs=nt.nodes['Principled BSDF']; ti=nt.nodes.new('ShaderNodeTexImage'); ti.image=im; nt.links.new(ti.outputs[0],bs.inputs['Base Color']); bs.inputs['Roughness'].default_value=.38; bs.inputs['Specular'].default_value=.6
x2=nt.nodes.new('ShaderNodeTexImage'); x2.image=im2; nt.links.new(x2.outputs[0],bs.inputs['Specular']); t['westplay_tex']='nozzle_tex'; t['westplay_effect']='eut2.dif.spec'; t['westplay_spec']=.6; t['westplay_shine']=60.
for x in bpy.context.view_layer.objects: x.select_set(x in(baixo,resto))
bpy.context.view_layer.objects.active=baixo; bpy.ops.object.join(); me=baixo.data; me.materials.clear(); me.materials.append(t)
for p in me.polygons: p.material_index=0
baixo.name='bico'; me.name='bico'; bpy.data.objects.remove(alto); print('Q pronto tri',sum(len(p.vertices)-2 for p in me.polygons),'uv',[u.name for u in me.uv_layers]); bpy.ops.file.pack_all(); bpy.ops.wm.save_as_mainfile(filepath=saida)
