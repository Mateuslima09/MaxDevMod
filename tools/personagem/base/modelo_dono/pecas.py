# every other piece of the base man (hair, hats, beards, watch) and all of his skin in four parts, on the game's skeleton, as jogo1.py does
# for the first outfit; junta.py puts them into the game's model.   (made from jogo1.py by a script)
#   blender -b vestido_cabelo.blend --python jogo1.py -- <game scene> <out.blend> <texture folder> <piece+piece> <12_leve.py>
# His body keeps his own pose while every piece goes to our bones' places; then the T pose is worked out backwards, so with the
# arms down he is exactly himself (opening the arms straight to T broke the armpits).
import bpy,sys,os,numpy as np,math
from mathutils import Vector,Matrix
cena,saida,pasta,conj,leve=sys.argv[-5:]; pec=conj.split('+'); sc=bpy.context.scene; bpy.context.view_layer.update()
src=open(leve,encoding='utf-8').read(); exec(compile(src[:src.index("if 'so' not in sys.argv")],'leve','exec'))
aD=bpy.data.objects['esqueleto']; aD.data.pose_position='REST'; obs=[bpy.data.objects[n] for n in ['corpo']+pec]
for o in bpy.data.objects:
    if o.animation_data: o.animation_data_clear()
for o in obs:
    for m in list(o.modifiers):
        if m.type=='MASK': m.show_viewport=False
    o.hide_viewport=False; o.hide_render=False
    for c in o.users_collection: c.hide_viewport=False
    o.hide_set(False)
body=obs[0]
# skin under the clothes goes away for good; what is left but lies well inside the cloth goes too
import bmesh
from mathutils.bvhtree import BVHTree
gi={g.name:g.index for g in body.vertex_groups}; esc={v.index for v in body.data.vertices for g in v.groups if g.group in ([gi['coberto_baixo']]+[gi['coberto_camisa']]) and g.weight>.5}
PELE={}
if True:
    cm=bpy.data.objects['camisa']; bv=BVHTree.FromPolygons([v.co for v in cm.data.vertices],[p.vertices for p in cm.data.polygons]); viz={v.index:set() for v in body.data.vertices}
    for e in body.data.edges: viz[e.vertices[0]].add(e.vertices[1]); viz[e.vertices[1]].add(e.vertices[0])
    dentro=set()
    for v in body.data.vertices:
        if v.index in esc or not 1.40<v.co.z<1.60: continue
        h=bv.ray_cast(v.co+v.normal*.0005,v.normal,.05); u=bv.ray_cast(v.co,Vector((0,0,1)),.12)
        if h[0] is not None and u[0] is not None: dentro.add(v.index)
    d1={i for i in dentro if all(j in dentro or j in esc for j in viz[i])}; d1|={v.index for v in body.data.vertices if v.index not in esc and abs(v.co.x)>.10 and 1.25<v.co.z<1.62}; print('J pele a mais escondida',len(d1)); esc|=d1
dentro_=lambda n:{v.index for v in body.data.vertices for g in v.groups if g.group==gi[n] and g.weight>.5}
pc,pt=dentro_('coberto_calca'),dentro_('coberto_tenis'); tr=esc-pc-pt
for p in body.data.polygons: q=set(p.vertices); PELE[p.index]='pele_tronco' if q&tr else 'pele_pernas' if q&pc else 'pele_pes' if q&pt else ''
if 'camisa' in pec:
    import mathutils.kdtree
    exec(compile(open(os.path.join(os.path.dirname(leve),'pano.py'),encoding='utf-8').read(),'pano','exec')); cs=pano(bpy.data.objects['camisa'],{b.name:aD.matrix_world@b.head_local for b in aD.data.bones}); pinta_costura(cs); obs=[body]+[bpy.data.objects[n] for n in pec]
for n,alvo in (('camisa',5400),('calca',4300),('tenis',3000)):
    if n in pec: o=bpy.data.objects[n]; alta=copia(o); [o.modifiers.remove(m) for m in list(o.modifiers)]; reduz(o,None,alvo); acaba(o,alta); confere(n,o,alta); bpy.data.objects.remove(alta)
# --- skeletons
with bpy.data.libraries.load(cena) as (a,b): b.objects=['esqueleto']; b.actions=a.actions
arm=b.objects[0]; aD.name='esq_dele'; arm.name='esqueleto'; sc.collection.objects.link(arm); arm.data.pose_position='REST'; bpy.context.view_layer.update(); cu=lambda s:s.split(':')[-1]
C={b.name:aD.matrix_world@b.head_local for b in aD.data.bones}; A={cu(b.name):arm.matrix_world@b.head_local for b in arm.data.bones}
prox={'Hips':'Spine','Spine':'Spine1','Spine1':'Spine2','Spine2':'Neck','Neck':'Head'}; ded={}
for s in ('Left','Right'):
    prox.update({s+'Shoulder':s+'Arm',s+'Arm':s+'ForeArm',s+'ForeArm':s+'Hand',s+'UpLeg':s+'Leg',s+'Leg':s+'Foot',s+'Foot':s+'ToeBase'})
    for d in ('Thumb','Index','Ring'):
        for i in (1,2): ded[s+'Hand'+d+str(i)]=s+'Hand'+d+str(i+1)
memb=lambda k:any(x in k for x in ('Arm','Leg','Foot')); G={}
def quadro(P,s): h=P[s+'Hand']; e=(P[s+'HandRing1']-h).normalized(); l=P[s+'HandIndex1']-P[s+'HandRing1']; l=(l-e*(l@e)).normalized(); return Matrix((e,l,e.cross(l))).transposed()
for b in arm.data.bones:
    k=cu(b.name); p=G[cu(b.parent.name)] if b.parent else Matrix.Identity(4); h=p@A[k]; R=p.to_3x3()
    if k in prox and memb(k): R=((R@(A[prox[k]]-A[k])).rotation_difference(C[prox[k]]-C[k])).to_matrix()@R
    elif k in ('LeftHand','RightHand'): R=quadro(C,k[:-4])@quadro(A,k[:-4]).inverted()
    elif k in ded: R=((R@(A[ded[k]]-A[k])).rotation_difference(C[ded[k]]-C[k])).to_matrix()@R
    G[k]=Matrix.Translation(h)@R.to_4x4()@Matrix.Translation(-A[k])
Ap={k:G[k]@A[k] for k in A}; g=.925
def tr(k):
    if k in prox:
        u=C[prox[k]]-C[k]; e=(Ap[prox[k]]-Ap[k]).length/u.length; d=u.normalized(); L=Matrix.Identity(3)*g+Matrix([[d[i]*d[j]*(e-g) for j in range(3)] for i in range(3)]); r=k; print('J osso',k,'comprimento x%.3f'%e)
    else: r='Head' if k=='Head' else (k if k.endswith('ToeBase') else ('Left' if k.startswith('Left') else 'Right')+'Hand'); L=Matrix.Identity(3)*g
    return np.array(L),np.array(Ap[r])-np.array(L)@np.array(C[r])
F={k:tr(k) for k in C}
for s in ('Left','Right'):
    for d in ('Thumb1','Index1','Ring1','Ring2'): k=s+'Hand'+d; print('J junta',k,'distancia cm',round(float(np.linalg.norm(F[k][0]@np.array(C[k])+F[k][1]-np.array(Ap[k])))*100,1))
def nossos(k):
    for s in ('Left','Right'):
        for d in ('Index','Middle','Ring','Pinky'):
            if k.startswith(s+'Hand'+d): i=k[-1]; return [(s+'HandRing'+i,1.0)] if s=='Left' or d in('Ring','Pinky') else ([(s+'HandIndex'+i,1.0)] if d=='Index' else [(s+'HandIndex'+i,.5),(s+'HandRing'+i,.5)])
    return [(k,1.0)]
GA={k:np.array(v) for k,v in G.items()}; tudo={}
for o in obs:
    m=o.data; n=len(m.vertices); P=np.array([o.matrix_world@v.co for v in m.vertices]); nm={x.index:x.name for x in o.vertex_groups}; Lw=np.zeros((n,3,3)); tw=np.zeros((n,3)); Mg=np.zeros((n,4,4)); pes=[]; W=[{nm[q.group]:q.weight for q in v.groups if q.weight>0 and nm[q.group] in F} for v in m.vertices]; W0=W
    for v in m.vertices:
        w=list(W0[v.index].items()); t=sum(q for _,q in w); assert t>0,(o.name,v.index); nw={}
        for k,q in w:
            Lw[v.index]+=F[k][0]*q/t; tw[v.index]+=F[k][1]*q/t
        w=list(W[v.index].items()); t=sum(q for _,q in w)
        for k,q in w:
            for kk,qq in nossos(k): nw[kk]=nw.get(kk,0)+qq*q/t
        nw=sorted(nw.items(),key=lambda x:-x[1])[:4]; t=sum(q for _,q in nw); nw=[(k,q/t) for k,q in nw]; pes.append(nw)
        for k,q in nw: Mg[v.index]+=GA[k]*q
    H=np.einsum('nij,nj->ni',Lw,P)+tw; T=np.einsum('nij,nj->ni',np.linalg.inv(Mg),np.c_[H,np.ones(n)])[:,:3]
    m.use_auto_smooth=True; m.calc_normals_split(); no=np.empty(len(m.loops)*3,np.float32); m.loops.foreach_get('normal',no); no=no.reshape(-1,3).astype(float); vi=np.empty(len(m.loops),np.int32); m.loops.foreach_get('vertex_index',vi)
    no=np.einsum('nji,nj->ni',np.linalg.inv(Lw)[vi],no); no=np.einsum('nji,nj->ni',Mg[vi][:,:3,:3],no); no/=np.linalg.norm(no,axis=1,keepdims=True).clip(1e-9); tudo[o.name]=(T,no,pes)
# the soles on the ground
ref=tudo['tenis'][0] if 'tenis' in tudo else tudo['corpo'][0]
for s,l in ((1,'Left'),(-1,'Right')):
    dz=-.002-ref[ref[:,0]*s>0][:,2].min(); print('J sola',l,'subiu cm',round(dz*100,2))
    for nme,(T,no,pes) in tudo.items():
        for i,w in enumerate(pes): T[i,2]+=dz*sum(q for k,q in w if k in (l+'Foot',l+'ToeBase'))
for o in obs:
    T,no,pes=tudo[o.name]; m=o.data; o.parent=None; o.matrix_world=Matrix.Identity(4); o.modifiers.clear(); o.vertex_groups.clear(); m.vertices.foreach_set('co',T.astype(np.float32).ravel()); m.update(); gs={}
    for i,w in enumerate(pes):
        for k,q in w:
            if k not in gs: gs[k]=o.vertex_groups.new(name='mixamorig:'+k)
            gs[k].add([i],q,'REPLACE')
    m.polygons.foreach_set('use_smooth',[True]*len(m.polygons)); m.normals_split_custom_set([tuple(x) for x in no])
# --- pictures and materials
def tga(p,nome,alfa):
    h,w=p.shape[:2]; p=(p*255+.5).clip(0,255).astype(np.uint8); q=p[:,:,[2,1,0,3] if alfa else [2,1,0]]; open('%s/wb_%s.tga'%(pasta,nome),'wb').write(bytes([0,0,2,0,0,0,0,0,0,0,0,0,w&255,w>>8,h&255,h>>8,32 if alfa else 24,8 if alfa else 0])+q.tobytes())
def pix(im): w,h=im.size; p=np.empty(w*h*4,np.float32); im.pixels.foreach_get(p); return p.reshape(h,w,4)
os.makedirs(pasta,exist_ok=True); nomes={'corpo':'player','rosto':'rosto','calca':'calca','camisa':'camisa','camisa_gola':'gola','tenis':'tenis','cabelo_base':'cabelo','cabelo_fio':'cabelo_fio','cabelo_maquina1':'cabelo_curto','chapeu':'chapeu','pulseira':'relogio','caixa':'relogio','mostrador':'relogio'}; total=0
if 'oculos' in pec:   # one small picture for the whole of the glasses
    o=bpy.data.objects['oculos']; ms=o.data.materials; fr=[n.image for n in ms[0].node_tree.nodes if n.type=='TEX_IMAGE'][0]; q=pix(fr); at=np.zeros((512,512,4),np.float32); at[...,3]=1; at[:366,:444]=q[:366,:444]; lin=lambda c:[(x*12.92 if x<.0031 else 1.055*x**(1/2.4)-.055) for x in c]; cores=[next(n.inputs[0].default_value[:3] for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED') for m in ms]; at[400:,:256,:3]=lin(cores[2]); at[400:,256:,:3]=lin(cores[3]); im=bpy.data.images.new('oculos_jogo',512,512); im.pixels.foreach_set(at.ravel()); im.pack(); uv=o.data.uv_layers.active.data
    for p in o.data.polygons:
        for l in p.loop_indices: u=uv[l].uv; uv[l].uv=(u[0]*444/512,u[1]*366/512) if p.material_index<2 else ((.25 if p.material_index==2 else .75),.9)
    for m in ms:
        k=m.node_tree; b=[n for n in k.nodes if n.type=='BSDF_PRINCIPLED'][0]; t=[n for n in k.nodes if n.type=='TEX_IMAGE']; t=t[0] if t else k.nodes.new('ShaderNodeTexImage'); t.image=im
        for l in list(b.inputs[0].links): k.links.remove(l)
        k.links.new(t.outputs[0],b.inputs[0])
feitas=set()
for o in obs:
    if o.data.users>1: o.data=o.data.copy()
    for uv in o.data.uv_layers: uv.name='UVMap'
    for m in o.data.materials:
        k=m.node_tree; r=[n for n in k.nodes if n.type=='BSDF_PRINCIPLED'][0].inputs['Roughness'].default_value; im=[n.image for n in k.nodes if n.type=='TEX_IMAGE' and n.image][0]; ef={'CLIP':'eut2.dif.spec.a','BLEND':'eut2.dif.spec.over'}.get(m.blend_method,'eut2.dif.spec'); n=m.name.split('.')[0]; nome='oculos' if n.startswith('oculos') else nomes.get(n,n)
        if nome not in feitas: tga(pix(im),nome,ef!='eut2.dif.spec'); feitas.add(nome)
        m['westplay_tex']=nome; m['westplay_effect']=ef; m['westplay_spec']=float(max(.03,(1-r)*.5)) if n!='oculos_lente' else .6; m['westplay_shine']=float(8+(1-r)*70); print('J material',o.name,n,nome,ef,im.size[:])
    x=sum(len(p.vertices)-2 for p in o.data.polygons); total+=x; print('J tri',o.name,x)
bpy.data.objects.remove(aD)
for x in list(bpy.data.objects):
    if x not in obs and x is not arm: bpy.data.objects.remove(x)
for c in bpy.data.collections: c.hide_viewport=False
m=body.data; base=[x for x in m.materials]; slot={}
for p in m.polygons:
    k=PELE[p.index]
    if not k: continue
    b=base[p.material_index]; n=k+('_rosto' if b.name.split('.')[0]=='rosto' else '')
    if n not in slot:
        c=b.copy(); c.name=n
        if not n.endswith('_rosto'): c['westplay_spec']=.1; c['westplay_shine']=10.0
        m.materials.append(c); slot[n]=len(m.materials)-1
    p.material_index=slot[n]
import collections; print('J pele',{(x.name if i<len(base) else x.name):sum(1 for p in m.polygons if p.material_index==i) for i,x in enumerate(m.materials)})
bpy.data.objects.remove(bpy.data.objects['tenis'])
sc.frame_set(1); bpy.ops.file.pack_all(); bpy.ops.wm.save_as_mainfile(filepath=saida)
