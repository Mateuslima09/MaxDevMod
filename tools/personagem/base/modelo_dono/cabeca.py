# Hair and beards made for the first body, carried over to the owner's model.  blender -b --python cabeca.py -- <base> <roupas>
import sys; S,R=sys.argv[-2:]; sys.path.insert(0,S)
from pecas_np import *
from mathutils import Vector
from mathutils.bvhtree import BVHTree
import math; I=np.interp
def malha(o): o.data.calc_loop_triangles(); m=o.matrix_world; return np.array([(m@v.co)[:] for v in o.data.vertices]),np.array([t.vertices[:] for t in o.data.loop_triangles])
bpy.ops.wm.open_mainfile(filepath=S+'/humano3.blend'); VO,TO=malha(bpy.data.objects['corpo'])
PE={}
for n in ('cabelo','barba_rala','barba_curta','barba_cheia','cavanhaque','bigode'):
    bpy.ops.wm.open_mainfile(filepath=S+'/leve/pecas/%s.blend'%n); o=[x for x in bpy.data.objects if x.type=='MESH' and x.name==n][0]; me=o.data; m=o.matrix_world; me.calc_normals_split(); nr=np.zeros((len(me.vertices),3))
    for l in me.loops: nr[l.vertex_index]=l.normal[:]
    ul=me.uv_layers.active.data; PE[n]=dict(v=np.array([(m@v.co)[:] for v in me.vertices]),f=[tuple(p.vertices) for p in me.polygons],u=[[ul[l].uv[:] for l in p.loop_indices] for p in me.polygons],mi=[p.material_index for p in me.polygons],n=nr,mats=[x.name for x in me.materials])
bpy.ops.wm.open_mainfile(filepath=R+'/vestido.blend'); sc=bpy.context.scene; body=bpy.data.objects['corpo']; arm=bpy.data.objects['esqueleto']; VN,TN=malha(body); hd=[g.name for g in body.vertex_groups if g.name.split(':')[-1]=='Head'][0]
orelhaN=lambda c:(np.abs(c[...,0])>.0935)&(c[...,1]>-.030)&(c[...,1]<.050)&(c[...,2]>1.705)&(c[...,2]<1.776)
orelhaO=lambda c:(np.abs(c[...,0])>.0755)&(c[...,1]>-.010)&(c[...,1]<.046)&(c[...,2]<1.656)&(c[...,2]>1.585)
def recorte(V,T,zmin,ore): c=V[T].mean(1); return T[(c[:,2]>zmin)&(np.abs(c[:,0])<.125)&~ore(c)]
to=recorte(VO,TO,1.46,orelhaO); tn=recorte(VN,TN,1.60,orelhaN); bo=BVHTree.FromPolygons(VO.tolist(),to.tolist()); bn=BVHTree.FromPolygons(VN.tolist(),tn.tolist())
nv=np.zeros_like(VN); fn=np.cross(VN[tn[:,1]]-VN[tn[:,0]],VN[tn[:,2]]-VN[tn[:,0]])
for k in range(3): np.add.at(nv,tn[:,k],fn)
_,iw=np.unique(np.round(VN*2e4).astype(int),axis=0,return_inverse=True); iw=iw.ravel(); sw=np.zeros((iw.max()+1,3)); np.add.at(sw,iw,nv); nv=sw[iw]   # both sides of a texture seam lift together
nv/=np.linalg.norm(nv,axis=1,keepdims=True).clip(1e-12)
def leva(p):   # same place on the other head, by landmarks (eyes, mouth, nose, chin, ears, crown, nape)
    x,y,z=np.asarray(p,float).T; w=ss(y,-.050,-.012); za=I(z,[1.46,1.507,1.556,1.5775,1.628,1.698,1.736,1.76],[1.578,1.632,1.6907,1.7186,1.769,1.852,1.905,1.935]); zb=I(z,[1.46,1.553,1.595,1.654,1.736,1.76],[1.570,1.675,1.718,1.782,1.905,1.935]); zz=za*(1-w)+zb*w
    xx=x*I(z,[1.50,1.556,1.60,1.66,1.736],[1.30,1.36,1.32,1.27,1.25]); yy=I(y,[-.101,-.081,.018,.120],[-.160,-.119,.012,.099]); return np.c_[xx,yy,zz]
def acha(q):   # on the new head: point and smooth normal
    c=Vector((0,-.015,min(max(q[2],1.60),1.79))); d=Vector(q)-c; h=None
    if d.length>1e-6: d.normalize(); h=bn.ray_cast(c+d*.35,-d)
    a,n,i,ds=bn.find_nearest(Vector(q))
    if h and h[0] is not None and (h[0]-Vector(q)).length<max(ds*2.2,.012): a,i=h[0],h[2]
    t=tn[i]; A,B_,C=VN[t]; M=np.c_[A-C,B_-C]; s_,_,_,_=np.linalg.lstsq(M,np.array(a)-C,rcond=None); b=np.clip([s_[0],s_[1],1-s_.sum()],0,1); m=(nv[t]*b[:,None]).sum(0); return np.array(a),m/np.linalg.norm(m)
def velho(p): a,n,i,ds=bo.find_nearest(Vector(p)); return np.array(a),np.array(n)
# where each old skin point lands -> the way back, for thin layers built on the new skin itself
uo=np.unique(to); LV=leva(VO[uo]); PR=np.array([acha(q)[0] for q in LV]); ivo=-np.ones(len(VO),int); ivo[uo]=np.arange(len(uo)); tm=ivo[to]; bm=BVHTree.FromPolygons(PR.tolist(),tm.tolist())
def volta(p):
    a,n,i,ds=bm.find_nearest(Vector(p)); t=tm[i]; A,B_,C=PR[t]; s_,_,_,_=np.linalg.lstsq(np.c_[A-C,B_-C],np.array(a)-C,rcond=None); b=np.clip([s_[0],s_[1],1-s_.sum()],0,1); b/=b.sum(); return (VO[uo[t]]*b[:,None]).sum(0),ds
print('X correspondencia ok',len(uo))
def fina(cond,uvf,alt,sub=1,off=.0009):   # thin layer: the new skin's own faces, lifted a hair
    c=VN[tn].mean(1); T=tn[(c[:,2]>1.62)]; V=[VN[k] for k in range(len(VN))]; NN=[nv[k] for k in range(len(VN))]; T=[tuple(t) for t in T]
    for _ in range(sub):
        md={}; T2=[]
        def mid(a,b):
            k=(min(a,b),max(a,b))
            if k not in md: md[k]=len(V); V.append((V[a]+V[b])/2); q=NN[a]+NN[b]; NN.append(q/np.linalg.norm(q))
            return md[k]
        for a,b,c_ in T: x,y,z=mid(a,b),mid(b,c_),mid(c_,a); T2+=[(a,x,z),(x,b,y),(z,y,c_),(x,y,z)]
        T=T2
    us=sorted({k for t in T for k in t}); bk={k:volta(V[k]) for k in us}; ok={k:cond(bk[k][0],V[k]) and bk[k][1]<.02 for k in us}; T=[t for t in T if any(ok[k] for k in t)] if alt else [t for t in T if all(ok[k] for k in t)]
    us=sorted({k for t in T for k in t}); ix={k:i for i,k in enumerate(us)}; return [V[k]+NN[k]*off for k in us],[tuple(ix[k] for k in t) for t in T],[[uvf(bk[k][0],V[k]) for k in t] for t in T],[NN[k] for k in us]
def material(n,png,modo):
    m=bpy.data.materials.new(n); m.use_nodes=True; k=m.node_tree; p=k.nodes['Principled BSDF']; t=k.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(png); t.extension='EXTEND' if modo=='BLEND' else 'REPEAT'; k.links.new(t.outputs[0],p.inputs[0]); k.links.new(t.outputs[1],p.inputs['Alpha']); p.inputs['Roughness'].default_value=.85; p.inputs['Specular'].default_value=.06; m.blend_method=modo; m.shadow_method='NONE' if modo=='BLEND' else 'CLIP'; m.alpha_threshold=.5; m.use_backface_culling=modo=='BLEND'; return m
WB=[{body.vertex_groups[g.group].name:g.weight for g in v.groups if g.weight>.004} for v in body.data.vertices]
def cria(nome,co,fc,uv,nr,mi,mats,cabeca=False):
    m=bpy.data.meshes.new(nome); m.from_pydata([tuple(map(float,c)) for c in co],[],fc); u=m.uv_layers.new(name='UVMap'); u.data.foreach_set('uv',np.array([x for q in uv for x in q],np.float32).ravel()); [m.materials.append(x) for x in mats]; m.polygons.foreach_set('material_index',mi); m.polygons.foreach_set('use_smooth',[True]*len(fc)); m.use_auto_smooth=True; m.normals_split_custom_set_from_vertices([tuple(map(float,n)) for n in nr]); o=bpy.data.objects.new(nome,m); sc.collection.objects.link(o)
    if cabeca: o.vertex_groups.new(name=hd).add(list(range(len(co))),1,'REPLACE')
    else:
        for i,c in enumerate(co):
            for g,w in WB[int(((VN-np.array(c))**2).sum(1).argmin())].items(): (o.vertex_groups.get(g) or o.vertex_groups.new(name=g)).add([i],w,'REPLACE')
    a=o.modifiers.new('esqueleto','ARMATURE'); a.object=arm; print('X',nome,'tri',sum(len(f)-2 for f in fc)); return o
def fios(P,fs,esc=1.2,barba=False):   # strands: every point keeps its height over the skin
    us=sorted({k for i in fs for k in P['f'][i]}); fora=set()
    ix={k:i for i,k in enumerate(us)}; co=[];nr=[]; G=leva(P['v'][us])
    A=np.array([velho(P['v'][k])[0] for k in us]); An=np.array([velho(P['v'][k])[1] for k in us]); GA=leva(A)
    for j,k in enumerate(us):
        a,m=acha(GA[j]); s=float((P['v'][k]-A[j])@An[j]); q=a+m*(s*esc if s<0 else max(s*esc,.0016)); co.append(q); r=Vector(An[j]).rotation_difference(Vector(m)); nr.append(np.array(r@Vector(P['n'][k])))
    if barba:   # a strand that tore (its ends landed on different parts of the face) or left the beard is dropped
        pai={k:k for k in us}
        def r_(k):
            while pai[k]!=k: k=pai[k]
            return k
        for i in fs:
            for k in P['f'][i][1:]: pai[r_(k)]=r_(P['f'][i][0])
        for i in fs:
            q=P['f'][i]
            for a,b in zip(q,q[1:]+q[:1]):
                d0=np.linalg.norm(P['v'][a]-P['v'][b]); d1=np.linalg.norm(co[ix[a]]-co[ix[b]])
                if d1>d0*2.1+.0008: fora.add(r_(a))
        fs=[i for i in fs if r_(P['f'][i][0]) not in fora]; print('X fios soltos tirados',len(fora))
    return co,[tuple(ix[k] for k in P['f'][i]) for i in fs],[P['u'][i] for i in fs],nr
def junta(*ps):
    co=[];fc=[];uv=[];nr=[];mi=[]
    for (c,f,u,n),k in ps: o=len(co); co+=list(c); fc+=[tuple(x+o for x in t) for t in f]; uv+=list(u); nr+=list(n); mi+=[k]*len(f)
    return co,fc,uv,nr,mi
exec(open(S+'/pelos.py',encoding='utf8').read())
# --- hat and watch
def traz(n):
    with bpy.data.libraries.load(S+'/leve/pecas/%s.blend'%n,link=False) as (a,b): b.objects=[x for x in a.objects if x==n]
    o=b.objects[0]; sc.collection.objects.link(o); M=np.array(o.matrix_world); V=np.array([v.co[:] for v in o.data.vertices])@M[:3,:3].T+M[:3,3]; o.parent=None; o.matrix_world.identity()
    for k in list(o.modifiers):
        if k.type=='ARMATURE': o.modifiers.remove(k)
    a=o.modifiers.new('esqueleto','ARMATURE'); a.object=arm; grupos=[g.name for g in o.vertex_groups]; return o,V,grupos
cha,V,gr=traz('chapeu'); print('X chapeu',V.min(0).round(3),V.max(0).round(3),gr); W_=np.c_[V[:,0]*1.27,-.010+(V[:,1]-.0195)*1.17,1.769+(V[:,2]-1.628)*1.24]; W_[:,2]+=.020*ss(W_[:,2],1.825,1.875); cha.data.vertices.foreach_set('co',W_.ravel()); cha.data.update(); cha.vertex_groups.clear(); cha.vertex_groups.new(name=hd).add(list(range(len(V))),1,'REPLACE')
exec(compile(open(S+'/palha.py',encoding='utf-8').read(),'palha','exec'))
rel,V,gr=traz('relogio'); print('X relogio',V.min(0).round(3),V.max(0).round(3),gr)
arO=None
with bpy.data.libraries.load(S+'/humano3.blend',link=False) as (a,b): b.objects=[x for x in a.objects if x=='esqueleto']
arO=b.objects[0]; sc.collection.objects.link(arO); bpy.context.view_layer.update(); L='Left' if V[:,0].mean()>0 else 'Right'
def quadro(ar):
    B_={x.name.split(':')[-1]:x for x in ar.data.bones}; p=lambda n:np.array((ar.matrix_world@B_[n].head_local)[:]); h=p(L+'Hand'); e=h-p(L+'ForeArm'); e/=np.linalg.norm(e); t=p(L+'HandThumb1')-h; t-=e*(t@e); t/=np.linalg.norm(t); return h,np.stack([e,t,np.cross(e,t)])
hO,FO=quadro(arO); hN,FN=quadro(arm); bpy.data.objects.remove(arO)
def raio(VV,h,F,c): q=(VV-h)@F.T; m=(np.abs(q[:,0]-c)<.014)&(np.linalg.norm(q[:,1:],axis=1)<.07); q=q[m][:,1:]; ce=(q.max(0)+q.min(0))/2; return ce,(q.max(0)-q.min(0))/2
c0=((V-hO)@FO.T)[:,0].mean(); ce0,r0=raio(VO,hO,FO,c0); c1=c0*1.05; ce1,r1=raio(VN,hN,FN,c1); q=(V-hO)@FO.T; k=r1/r0; print('X pulso',L,'velho',r0.round(4),'novo',r1.round(4),'posicao',round(c0,3)); q=np.c_[c1+(q[:,0]-c0)*float(k.mean()),(q[:,1:]-ce0)*k*1.03+ce1]; rel.data.vertices.foreach_set('co',(q@FN+hN).ravel()); rel.data.update(); rel.vertex_groups.clear(); fa=[g.name for g in body.vertex_groups if g.name.split(':')[-1]==L+'ForeArm'][0]; rel.vertex_groups.new(name=fa).add(list(range(len(V))),1,'REPLACE')
# --- one collection per place, and the switches: one number per place, so two pieces never share it
col=lambda n:bpy.data.collections.get(n) or (lambda c:(sc.collection.children.link(c),c)[1])(bpy.data.collections.new(n))
lug={'cabeca':['cabelo_maquina1','cabelo','chapeu','chapeu_palha'],'barba':['barba_rala','barba_curta','barba_cheia','cavanhaque','bigode'],'roupa e acessorios':['camisa','calca','tenis','oculos','relogio']}
for c,ns in lug.items():
    for n in ns: o=bpy.data.objects[n]; [k.objects.unlink(o) for k in list(o.users_collection)]; col(c).objects.link(o)
op=bpy.data.objects.new('OPCOES',None); op.empty_display_size=.15; op.location=(.7,0,1.7); sc.collection.objects.link(op); op.show_name=True
for n,v,mx_,d in (('cabeca',2,4,'0 careca, 1 maquina 1, 2 cabelo, 3 chapeu, 4 chapeu de palha'),('barba',0,5,'0 sem, 1 rala, 2 curta, 3 cheia, 4 cavanhaque, 5 bigode'),('oculos',1,1,'0 sem, 1 Juliet'),('camisa',1,1,'0 sem, 1 manga comprida'),('relogio',1,1,'0 sem, 1 com (some com manga comprida)'),('calca',1,1,'0 sem (de cueca), 1 jeans'),('tenis',1,1,'0 descalco, 1 tenis')): op[n]=v; op.id_properties_ui(n).update(min=0,max=mx_,description=d)
def liga(alvo,prop,expr,vs):
    d=alvo.driver_add(prop).driver; d.type='SCRIPTED'
    for v in vs: x=d.variables.new(); x.name=v; x.targets[0].id=op; x.targets[0].data_path='["%s"]'%v
    d.expression=expr
def mostra(n,expr,vs):
    for pr in ('hide_viewport','hide_render'): liga(bpy.data.objects[n],pr,'0 if (%s) else 1'%expr,vs)
mostra('cabelo_maquina1','cabeca == 1 or cabeca >= 3',['cabeca']); mostra('cabelo','cabeca == 2',['cabeca']); mostra('chapeu','cabeca == 3',['cabeca']); mostra('chapeu_palha','cabeca == 4',['cabeca'])   # a hat takes the hair off
for i,n in enumerate(lug['barba']): mostra(n,'barba == %d'%(i+1),['barba'])
mostra('oculos','oculos == 1',['oculos']); mostra('camisa','camisa == 1',['camisa']); mostra('relogio','relogio == 1 and camisa == 0',['relogio','camisa'])   # no watch under a long sleeve
mostra('calca','calca == 1',['calca']); mostra('tenis','tenis == 1',['tenis'])
# the skin under the trousers and the skin inside the sneakers are hidden apart, so each piece can come off alone
mb=body.modifiers['esconde pele: calca e tenis']; gb=body.vertex_groups[mb.vertex_group].index; alt=lambda n:[(o_.matrix_world@v.co).z for o_ in [bpy.data.objects[n]] for v in o_.data.vertices]
barra,boca=min(alt('calca')),max(alt('tenis')); cob=[v.index for v in body.data.vertices if any(g.group==gb and g.weight>.5 for g in v.groups)]; zb={i:(body.matrix_world@body.data.vertices[i].co).z for i in cob}
gc_,gt_=body.vertex_groups.new(name='coberto_calca'),body.vertex_groups.new(name='coberto_tenis'); vc=[i for i in cob if zb[i]>barra+.095]; vt=[i for i in cob if zb[i]<boca-.012]; amb=[i for i in cob if i not in set(vc) and i not in set(vt)]; ga_=body.vertex_groups.new(name='coberto_tornozelo'); ga_.add(amb,1,'REPLACE'); gc_.add(vc,1,'REPLACE'); gt_.add(vt,1,'REPLACE'); print('X calca barra',round(barra,3),'boca do tenis',round(boca,3),'cobertos',len(cob),'calca',len(vc),'tenis',len(vt),'so com os dois',len(amb))
mb.name='esconde pele: calca'; mb.vertex_group='coberto_calca'; mt_=body.modifiers.new('esconde pele: tenis','MASK'); mt_.vertex_group='coberto_tenis'; mt_.invert_vertex_group=True
ma_=body.modifiers.new('esconde pele: tornozelo','MASK'); ma_.vertex_group='coberto_tornozelo'; ma_.invert_vertex_group=True
for pr in ('show_viewport','show_render'): liga(ma_,pr,'calca and tenis',['calca','tenis'])
# the soles and heels had dark smudges from the old floor shade: brought to the colour of the foot
def limpa_sola():
    m=body.data; Z=[(body.matrix_world@v.co).z for v in m.vertices]; uv=m.uv_layers.active.data; m.calc_loop_triangles(); por={}
    for t in m.loop_triangles:
        if max(Z[i] for i in t.vertices)<.085: por.setdefault(m.polygons[t.polygon_index].material_index,[]).append(t)
    for mi,ts_ in por.items():
        im=[n.image for n in m.materials[mi].node_tree.nodes if n.type=='TEX_IMAGE' and n.image][0]; w,h=im.size; p=np.empty(w*h*4,np.float32); im.pixels.foreach_get(p); p=p.reshape(h,w,4); A=np.zeros((h,w),np.float32)
        for t in ts_:
            q=[max(0,min(1,(.085-Z[i])/.03)) for i in t.vertices]; a=np.array([uv[l].uv[:] for l in t.loops])*[w,h]; x0,y0=np.floor(a.min(0)).astype(int)-2; x1,y1=np.ceil(a.max(0)).astype(int)+3; X,Y=np.meshgrid(np.arange(x0,x1)+.5,np.arange(y0,y1)+.5); d=(a[1,0]-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(a[1,1]-a[0,1])
            if abs(d)<1e-9 or X.size>400000: continue
            u=((X-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(Y-a[0,1]))/d; v=((a[1,0]-a[0,0])*(Y-a[0,1])-(X-a[0,0])*(a[1,1]-a[0,1]))/d; e=2.5/max(abs(a.max(0)-a.min(0)).max(),1); k=(u>-e)&(v>-e)&(u+v<1+e); yy=np.clip(Y[k].astype(int),0,h-1); xx=np.clip(X[k].astype(int),0,w-1); A[yy,xx]=np.maximum(A[yy,xx],(q[0]*(1-u-v)+q[1]*u+q[2]*v)[k].clip(0,1))
        c=p[...,:3]; lu=c.mean(-1); k=A>.02; ref=np.percentile(lu[k],70); alvo=np.median(c[k&(lu>ref*.92)],0); esc=np.clip((ref*.86-lu)/(ref*.22),0,1)*A; g=esc.copy()
        for _ in range(6): g=np.maximum(g,(np.roll(g,1,0)+np.roll(g,-1,0)+np.roll(g,1,1)+np.roll(g,-1,1))/4)
        a=(np.minimum(g,A>0)*.88)[...,None]; c[:]=c*(1-a)+alvo*a; im.pixels.foreach_set(p.ravel()); im.update(); im.pack(); print('X sola',im.name,'escuros',int((esc>.1).sum()),'cor',alvo.round(2))
limpa_sola()
exec(compile(open(S+'/tom.py',encoding='utf-8').read(),'tom','exec')); tom_camisa(bpy.data.objects['camisa'])
for p_ in ('camisa','calca','tenis'):
    for pr in ('show_viewport','show_render'): liga(body.modifiers['esconde pele: '+p_],pr,p_,[p_])
for o in bpy.data.objects: o.select_set(False)
bpy.context.view_layer.objects.active=op; op.select_set(True)
bpy.ops.file.pack_all(); bpy.ops.wm.save_as_mainfile(filepath=R+'/vestido_cabelo.blend')
def so(f,**k):
    for a,b in k.items(): op[a]=b
    op.update_tag(); sc.frame_set(1); bpy.context.view_layer.update(); print('X',f,k,'aparece:',[n for ns in lug.values() for n in ns if not bpy.data.objects[n].evaluated_get(bpy.context.evaluated_depsgraph_get()).hide_render]); bpy.ops.wm.save_as_mainfile(filepath=R+'/cb_%s.blend'%f,copy=True)
so('h',cabeca=2,barba=1,oculos=1,camisa=1,relogio=1,calca=0,tenis=0); so('i',calca=0,tenis=1); so('j',calca=1,tenis=0); so('k',camisa=0,calca=0,tenis=0); so('a',calca=1,tenis=1,cabeca=2,barba=0,oculos=1,camisa=1,relogio=1); so('b',cabeca=1,barba=1,oculos=0,camisa=1,relogio=1); so('c',cabeca=3,barba=2,oculos=1,camisa=1,relogio=1); so('d',cabeca=2,barba=3,oculos=0,camisa=1,relogio=0); so('e',cabeca=1,barba=4,oculos=0,camisa=0,relogio=1); so('f',cabeca=2,barba=5,oculos=0,camisa=1,relogio=0); so('g',cabeca=4,barba=1,oculos=1,camisa=1,relogio=1)
