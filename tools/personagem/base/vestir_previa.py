# Dress him: the pieces asked for, the body hidden well inside them, pictures of poses.
import bpy,sys,math,os,numpy as np
S,pre,conj,poses=sys.argv[-4:]; sys.path.insert(0,S); from campos import campo,st as st_
sc=bpy.context.scene; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]; body=bpy.data.objects['corpo']
R=np.empty(len(body.data.vertices)*3,np.float32); body.data.vertices.foreach_get('co',R); R=R.reshape(-1,3)
PE=os.environ.get('PEC',S+'/pecas'); base=int(os.environ.get('BASE','0')); hid=np.zeros(len(R),bool); L=[]
# one piece per place (the last asked wins), and what a piece hides stays off
import json
rg_=json.load(open(S+'/regras.json')); ped=[x for x in conj.split('+') if x]
for l in rg_['lugares'].values(): ped=[x for i,x in enumerate(ped) if x not in l or not any(y in l for y in ped[i+1:])]
for a,h in rg_['esconde'].items():
    if a in ped: ped=[x for x in ped if x not in h]
print('V veste',ped)
for n in ped:
    with bpy.data.libraries.load(PE+'/'+n+'.blend') as (a,b): b.objects=[x for x in a.objects if x==n or x.startswith(n)][:1]
    o=b.objects[0]; sc.collection.objects.link(o)
    for m in o.modifiers:
        if m.type=='ARMATURE': m.object=arm
    if n in ('camiseta','comprida','cavada','calca','bermuda'): hid|=campo(n,R)>np.where((R[:,2]>1.36)&(np.abs(R[:,0])<.21),.030,np.where((np.abs(R[:,0])>.24)&(n=='camiseta'),.110,.062)) if n in ('camiseta','comprida') else campo(n,R)>{'cavada':.040,'bermuda':float(os.environ.get('MB','.075'))}.get(n,.030)
    if n=='sapato': hid|=R[:,2]<.056
    if n=='sapato' and 'calca' in ped: hid|=R[:,2]<.40   # the heel came through the hem
    f=PE+'/'+n+'.png'
    if n in ('camiseta','comprida','cavada','calca','bermuda'):
        t=bpy.data.materials.new(n); t.use_nodes=True; k=t.node_tree; p=k.nodes['Principled BSDF']; p.inputs['Roughness'].default_value=.85; p.inputs['Specular'].default_value=.15; p.inputs[0].default_value=(.5,.5,.5,1)
        if os.path.exists(f): i=k.nodes.new('ShaderNodeTexImage'); i.image=bpy.data.images.load(f); k.links.new(i.outputs[0],p.inputs[0])
        o.data.materials.clear(); o.data.materials.append(t)
if 'calca' in conj and any(c in conj for c in ('camiseta','comprida','cavada')) or 'bermuda' in conj and any(c in conj for c in ('camiseta','comprida','cavada')):
    # trousers under a shirt: they go well up inside it, a little thinner there, so no gap opens at the hem
    q=[bpy.data.objects[x] for x in ('calca','bermuda') if x in bpy.data.objects][0]; g=q.vertex_groups.new(name='x'); [g.add([v.index],1,'REPLACE') for v in q.data.vertices if v.co.z<.965]; m=q.modifiers.new('m','MASK'); m.vertex_group='x'
    q.data=q.data.copy(); no_=[v.normal.copy() for v in q.data.vertices]
    for v,k in zip(q.data.vertices,no_): k.z=0; v.co=v.co-k*float(.016*np.clip((v.co.z-.900)/.045,0,1))
if 'calca' in bpy.data.objects and 'sapato' in bpy.data.objects:   # the shoe's top hides inside the trousers
    q=bpy.data.objects['sapato']; g=q.vertex_groups.new(name='x'); [g.add([v.index],1,'REPLACE') for v in q.data.vertices if v.co.z<.073]; m=q.modifiers.new('m','MASK'); m.vertex_group='x'
# the game draws a face from its front only: a shirt gets its inside too, all of it (raised arms, gestures), the trousers their last stretch
import bmesh
for n,ate in (('camiseta',9),('comprida',9),('cavada',9),('calca',.05),('bermuda',.12)):
    if n not in ped or os.environ.get('SEM_AVESSO'): continue
    q=bpy.data.objects[n]; C_=np.array([v.co[:] for v in q.data.vertices]); f_=campo(n,C_); perto=(f_<ate)&((C_[:,2]<.94) if n in ('calca','bermuda') else True)
    bm=bmesh.new(); bm.from_mesh(q.data); bm.verts.ensure_lookup_table(); fs=[f for f in bm.faces if any(perto[v.index] for v in f.verts)]
    r=bmesh.ops.duplicate(bm,geom=fs); novas=[x for x in r['geom'] if isinstance(x,bmesh.types.BMFace)]; bmesh.ops.reverse_faces(bm,faces=novas); bm.to_mesh(q.data); bm.free(); q.data.update(); print('V avesso',n,len(novas))
if 'camiseta' in ped:   # the arm a little thinner just inside a short sleeve: bent, it came through the cloth in teeth
    f_=campo('camiseta',R)
    for l_ in ('Left','Right'):   # and bending past the hem, not under it
        a_,b_=(body.vertex_groups['mixamorig:'+l_+x] for x in ('Arm','ForeArm'))
        for v in body.data.vertices:
            w_={q.group:q.weight for q in v.groups}; t_=float(st_(f_[v.index],-.040,-.004)) if b_.index in w_ and a_.index in w_ else 0
            if t_>0: a_.add([v.index],w_[a_.index]+w_[b_.index]*t_,'REPLACE'); b_.add([v.index],w_[b_.index]*(1-t_),'REPLACE')
    for l_ in (-1,1):
        i_=np.where((R[:,0]*l_>.27)&(R[:,0]*l_<.42))[0]; e_=R[i_][:,1:].mean(0)
        for i,q in zip(i_,.30*np.clip((f_[i_]+.006)/.022,0,1)): v=body.data.vertices[int(i)]; v.co.y+=(e_[0]-v.co.y)*float(q); v.co.z+=(e_[1]-v.co.z)*float(q)
g=body.vertex_groups.new(name='vis'); g.add([int(i) for i in np.where(~hid)[0]],1,'REPLACE'); m=body.modifiers.new('mask','MASK'); m.vertex_group='vis'
if arm.animation_data is None: arm.animation_data_create()
sc.render.engine='BLENDER_EEVEE'; sc.eevee.use_gtao=True; sc.eevee.gtao_distance=.06; sc.view_settings.view_transform='Standard'; sc.eevee.use_soft_shadows=True; sc.eevee.shadow_cascade_size='2048'
w=bpy.data.worlds.new('w'); sc.world=w; w.color=(.34,.34,.37)
for r,e in (((50,0,-50),2.8),((60,0,150),1.6),((70,0,60),.7)):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=[math.radians(a) for a in r]; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'
sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=560; sc.render.resolution_y=900
Z={'t':('Hips',None,.90,1.9),'c':('Head',.06,0,.50),'b':('Spine2',-.02,0,1.05),'p':('Hips',-.42,0,1.15),'r':('LeftHand',0,0,.34),'f':('LeftFoot',-.01,0,.42),'a':('Head',.055,0,.27)}
for k,p in enumerate(poses.split(',')):
    act,f,ang,zz=p.split(':'); f=float(f); a=bpy.data.actions[act]; arm.animation_data.action=a; r=a.frame_range; sc.frame_set(int(r[0]+(r[1]-r[0])*f) if f<1 else int(f)); bpy.context.view_layer.update()
    bn,dz,ab,sc_=Z[zz]; h=arm.matrix_world@arm.pose.bones['mixamorig:'+bn].head; g=math.radians(float(ang)); z=ab if dz is None else h.z+dz
    c.location=(h.x+math.sin(g)*4,h.y-math.cos(g)*4,z); c.rotation_euler=(math.pi/2,0,g); c.data.ortho_scale=sc_
    sc.render.filepath='%s/%s_%02d.jpg'%(S,pre,k+base); bpy.ops.render.render(write_still=True)
