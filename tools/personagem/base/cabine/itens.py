# What's eaten and drunk in the cab, small enough to draw each frame, from the shop's own models (`tools/conveniencia/loja.py`): their
# shape made lighter and their colours in one picture each, for `crates/plugin/src/cab_hands.rs`.
#   blender -t 4 -b --python itens.py -- <out .bin> <folder for the pictures>
import bpy,sys,os,math,struct,numpy as np
SAI,FOTOS=sys.argv[sys.argv.index('--')+1:][:2]; AQ=os.path.dirname(os.path.abspath(__file__)); LOJA=AQ+'/../../../conveniencia'
t=open(LOJA+'/loja.py',encoding='utf-8').read().split('def light(')[0].replace("out, what, width, samples = sys.argv[sys.argv.index('--') + 1:][:4]","out,what,width,samples='','',1,1").replace("os.path.dirname(os.path.abspath(__file__))",repr(LOJA))
L={'__name__':'loja'}; exec(t,L); from mathutils import Matrix,Vector
sc=bpy.context.scene; sc.render.engine='CYCLES'; sc.cycles.samples=6; sc.render.bake.use_selected_to_active=True; sc.render.bake.cage_extrusion=.004; sc.render.bake.margin=6; N=512
RZ=lambda g:Matrix.Rotation(math.radians(g),4,'Z'); T=lambda x,y,z:Matrix.Translation((x,y,z)); VE,CH=163.7,129.7
can=L['can']
def aceso():   # the cigarette between the fingers (0), along z
    m=[L['mat'](n,c,.8) for n,c in (('f',(.62,.30,.08)),('p',(.86,.84,.78)),('c',(.20,.19,.18)))]; return [L['lathe']('aceso',[(.0001,-.025,0),(.0039,-.025,0),(.0039,0,1),(.0039,.055,2),(.0036,.059,2),(.0001,.0592,2)],m,seg=14)]
# name: how it's made, its place in the hand (z up, the hand's middle at 0), the movement (1 drink, 2 eat, 3 eat something flat), its shine, its inside's colour (none: not bitten), triangles
IT=[('aceso',aceso,T(0,0,0),0,0.,None,400),('cafe',L['cafe'],RZ(VE)@T(0,0,-.056),1,.35,None,900),('agua',L['agua'],RZ(VE)@T(0,0,-.125),1,.9,None,1100),('refrigerante',lambda:[can('guarana',.033,.122)],RZ(VE)@T(0,0,-.062),1,.8,None,900),
 ('suco',L['suco'],RZ(VE)@T(0,0,-.100),1,.7,None,1100),('energetico',lambda:[can('energetico',.0265,.134)],RZ(VE)@T(0,0,-.072),1,.8,None,900),('cervejaLata',lambda:[can('cervejaLata',.033,.122)],RZ(VE)@T(0,0,-.062),1,.8,None,900),('cervejaGarrafa',L['cerveja'],RZ(VE)@T(0,0,-.127),1,.9,None,1300),('coxinha',L['coxinha'],T(0,0,-.034),2,.15,(.93,.84,.66),1100),
 ('paoDeQueijo',L['pao'],T(0,0,-.006),2,.12,(.97,.90,.66),800),('sanduiche',L['misto'],RZ(CH)@T(0,.014,.022)@Matrix.Rotation(math.radians(-90),4,'Y')@Matrix.Rotation(math.radians(90),4,'X')@T(0,-.02,0),3,.1,(.93,.82,.60),1400),
 ('batata',L['batata'],RZ(CH)@T(0,0,-.052)@Matrix.Scale(.72,4),3,.6,None,900),('chocolate',L['chocolate'],RZ(CH)@T(0,0,-.055),3,.6,(.20,.09,.04),500)]
def bc1(px):
    # a plain BC1: each 4x4's darkest and lightest along its widest way
    h,w=px.shape[:2]; b=px.reshape(h//4,4,w//4,4,3).transpose(0,2,1,3,4).reshape(-1,16,3).astype(float); me=b.mean(1,keepdims=True); d=b-me; ax=np.ones((len(b),3))
    cv=np.einsum('nki,nkj->nij',d,d)
    for _ in range(6): ax=np.einsum('nij,nj->ni',cv,ax)+1e-6; ax/=np.linalg.norm(ax,axis=1,keepdims=True)
    p=np.einsum('nki,ni->nk',d,ax); a=me[:,0]+ax*p.max(1)[:,None]*.94; c=me[:,0]+ax*p.min(1)[:,None]*.94
    q=lambda v:(np.clip(np.round(v[:,0]/255*31),0,31).astype(int)<<11)|(np.clip(np.round(v[:,1]/255*63),0,63).astype(int)<<5)|np.clip(np.round(v[:,2]/255*31),0,31).astype(int)
    x,y=q(a),q(c); x,y=np.maximum(x,y),np.minimum(x,y); un=lambda v:np.stack([(v>>11)*255/31,((v>>5)&63)*255/63,(v&31)*255/31],1); A,Cc=un(x),un(y); pal=np.stack([A,Cc,(2*A+Cc)/3,(A+2*Cc)/3],1)
    k=((b[:,:,None]-pal[:,None])**2).sum(3).argmin(2); k[x==y]=0; bits=(k.astype(np.uint64)<<(2*np.arange(16,dtype=np.uint64))).sum(1).astype('<u4')
    o=np.zeros(len(b),dtype=[('a','<u2'),('b','<u2'),('i','<u4')]); o['a'],o['b'],o['i']=x,y,bits; return o.tobytes()
blocos=[]
for nome,faz,lugar,mov,brilho,dentro,ntri in IT:
    for o in list(sc.objects): bpy.data.objects.remove(o)
    alto=[]
    for q in faz():
        o=bpy.data.objects.new(q.name,q); sc.collection.objects.link(o); alto.append(o)
        for mt in q.materials:   # its colour alone, as light
            n,l=mt.node_tree.nodes,mt.node_tree.links; b=next((x for x in n if x.type=='BSDF_PRINCIPLED'),None)
            if not b: continue
            e=n.new('ShaderNodeEmission'); c=b.inputs['Base Color']
            if c.is_linked: l.new(c.links[0].from_socket,e.inputs[0])
            else: e.inputs[0].default_value=(.62,.80,.90,1) if mt.name.startswith('pet') else c.default_value
            l.new(e.outputs[0],next(x for x in n if x.type=='OUTPUT_MATERIAL').inputs[0]); n.remove(b)
    bpy.ops.object.select_all(action='DESELECT'); cop=[]
    for o in alto: c=o.copy(); c.data=o.data.copy(); sc.collection.objects.link(c); c.select_set(True); cop.append(c)
    bpy.context.view_layer.objects.active=cop[0]
    if len(cop)>1: bpy.ops.object.join()
    b=bpy.context.view_layer.objects.active; b.data.materials.clear(); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=.0002); bpy.ops.object.mode_set(mode='OBJECT')
    b.data.calc_loop_triangles(); d=b.modifiers.new('d','DECIMATE'); d.ratio=min(1,ntri/len(b.data.loop_triangles)); bpy.ops.object.modifier_apply(modifier='d')
    for p in b.data.polygons: p.use_smooth=True
    while b.data.uv_layers: b.data.uv_layers.remove(b.data.uv_layers[0])
    b.data.uv_layers.new(name='u'); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.smart_project(angle_limit=math.radians(60),island_margin=.012); bpy.ops.object.mode_set(mode='OBJECT')
    im=bpy.data.images.new(nome+'_b',N,N); mt=bpy.data.materials.new('b'); mt.use_nodes=True; tx=mt.node_tree.nodes.new('ShaderNodeTexImage'); tx.image=im; mt.node_tree.nodes.active=tx; b.data.materials.append(mt)
    bpy.ops.object.select_all(action='DESELECT')
    for o in alto: o.select_set(True)
    b.select_set(True); bpy.context.view_layer.objects.active=b; bpy.ops.object.bake(type='EMIT')
    px=(np.array(im.pixels[:]).reshape(N,N,4)[::-1,:,:3]*255).clip(0,255); im.filepath_raw=FOTOS+'/'+nome+'.png'; im.file_format='PNG'; im.save()
    tex=b''; q=px
    while q.shape[0]>=4: tex+=bc1(q); q=q.reshape(q.shape[0]//2,2,q.shape[0]//2,2,3).mean((1,3))
    m=b.data; m.calc_loop_triangles(); uv=m.uv_layers.active.data; vs={}; vb=b''; ix=[]; R3=lugar.to_3x3().normalized(); lo,hi=9,-9
    dura=nome in('sanduiche','chocolate')   # flat faces keep their own way
    for t_ in m.loop_triangles:
        for i,l in zip(t_.vertices,t_.loops):
            w=uv[l].uv; nr=R3@(t_.normal if nome=='sanduiche' else m.vertices[i].normal); c=(i,round(w[0],5),round(w[1],5),tuple(round(x,2) for x in nr))
            if c not in vs: p=lugar@m.vertices[i].co; lo,hi=min(lo,p.z),max(hi,p.z); vs[c]=len(vs); vb+=struct.pack('<3f3b1x2f',*p,*[int(max(-1,min(1,x))*127) for x in nr],w[0],1-w[1])
            ix.append(vs[c])
    print('Q',nome,'vertices',len(vs),'tri',len(ix)//3,'alto',round(lo,3),round(hi,3),'textura',len(tex))
    blocos.append(struct.pack('<16sIfff4f',nome.encode(),mov,brilho,lo,hi,*(dentro or (0,0,0)),1. if dentro else 0.)+struct.pack('<III',len(vs),len(ix),len(tex))+vb+struct.pack('<%dH'%len(ix),*ix)+(b'\0\0' if len(ix)%2 else b'')+tex)
open(SAI,'wb').write(struct.pack('<4sI',b'ITE1',len(blocos))+b''.join(blocos)); print('Q feito',os.path.getsize(SAI))
