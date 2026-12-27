# ve.py -- <prefix> <mats> <wire 0/1> action@frame:angle:elev:size:dx:dz ...  (centre: between the arms, height of the left armpit)
import bpy,sys,math
a=sys.argv[sys.argv.index('--')+1:]; pre,mats,wire=a[0],set(a[1].split('+')),int(a[2]); S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"
o=bpy.data.objects['base']; m=o.data; arm=bpy.data.objects['esqueleto']; sc=bpy.context.scene; arm.data.pose_position='POSE'; 0
for n,f in (('gandar_previa','previa18'),('gandar_1','g_andar'),('gesto_1','g_parado')):
    if any(x.startswith(n+'@') for x in a[3:]) and n not in bpy.data.actions:
        with bpy.data.libraries.load(S+'jogo2/%s.blend'%f) as (s,d): d.actions=[n]
import bmesh,numpy as np
m.use_auto_smooth=True; m.calc_normals_split(); n0=np.empty(len(m.loops)*3); m.loops.foreach_get('normal',n0); at=m.attributes.new('luz','FLOAT_VECTOR','CORNER'); at.data.foreach_set('vector',n0)
for x in bpy.data.objects:
    if x.type=='MESH' and x is not o: x.hide_render=True
bm=bmesh.new(); bm.from_mesh(m); tira={i for i,x in enumerate(m.materials) if x.name not in mats}
bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index in tira],context='FACES'); bm.to_mesh(m); bm.free()
if wire:
    k=bpy.data.materials.new('fio'); k.use_nodes=True; k.node_tree.nodes['Principled BSDF'].inputs[0].default_value=(0,0,0,1); m.materials.append(k)
    w=o.modifiers.new('w','WIREFRAME'); w.use_replace=False; w.thickness=.0012; w.material_offset=len(m.materials)
sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.3,.31,.33); sc.world=w; w.use_nodes=False; sc.eevee.use_gtao=True; sc.eevee.gtao_distance=.05
for l in [x for x in sc.objects if x.type=='LIGHT']: bpy.data.objects.remove(l)
for e,r in ((2.4,(.9,0,-.5)),(1.2,(1.1,0,2.4)),(1.0,(1.2,0,.6))):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=560
import os,json,numpy as np; sys.path.insert(0,S+'ombro'); import osso_axila as X_,poe_pose; from mathutils import Matrix
REF={l:{k:np.array(v) for k,v in q.items()} for l,q in json.loads(arm.get('axila','{}')).items()}; am=lambda n:np.array(arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted()); DENTRO=float(os.environ.get('DENTRO','0'))
def axilas():
    for l,q in REF.items():
        e_=X_.estica(q,[am(n) for n in X_.nomes(l)])
        if e_.any(): b_=arm.pose.bones['mixamorig:'+l+'Arm']; M_=np.array(b_.matrix); M_[:3,3]+=e_; b_.matrix=Matrix(M_.tolist()); bpy.context.view_layer.update()
        r=X_.move(q,[am(n) for n in X_.nomes(l)])
        for x in X_.tipos(q): arm.pose.bones['mixamorig:'+l+x].matrix=Matrix((r[x]@np.array(arm.data.bones['mixamorig:'+l+x].matrix_local)).tolist())
    bpy.context.view_layer.update()
P='mixamorig:'
nv=len(m.vertices); mo=np.array(o.matrix_world); mw_=np.array(arm.matrix_world); mi_=np.linalg.inv(mw_); co=np.empty(nv*3); m.vertices.foreach_get('co',co); X=co.reshape(-1,3)@mo[:3,:3].T+mo[:3,3]
nb=[b.name for b in arm.data.bones]; gn={g.index:nb.index(g.name) for g in o.vertex_groups if g.name in nb}; W=np.zeros((nv,len(nb)))
for v in m.vertices:
    for g in v.groups:
        if g.group in gn: W[v.index,gn[g.group]]+=g.weight
sem=W.sum(1)<=.01; W/=W.sum(1,keepdims=True).clip(1e-9); lv=np.empty(len(m.loops),int); m.loops.foreach_get('vertex_index',lv); N0=np.empty(len(m.loops)*3); m.attributes['luz'].data.foreach_get('vector',N0); N0=N0.reshape(-1,3)@mo[:3,:3].T
for x in [x for x in o.modifiers if x.type=='ARMATURE']: o.modifiers.remove(x)
m.edges.foreach_set('use_edge_sharp',np.zeros(len(m.edges),bool)); m.auto_smooth_angle=math.pi
def jogo():
    D=np.array([mw_@np.array(arm.pose.bones[x].matrix@arm.data.bones[x].matrix_local.inverted())@mi_ for x in nb]); M=np.einsum('vb,bij->vij',W,D); M[sem]=np.eye(4)
    Y=np.einsum('vij,vj->vi',M[:,:3,:3],X)+M[:,:3,3]; N=np.einsum('lij,lj->li',M[lv][:,:3,:3],N0)@np.linalg.inv(mo[:3,:3]).T; N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-9); inv=np.linalg.inv(mo)
    m.vertices.foreach_set('co',(Y@inv[:3,:3].T+inv[:3,3]).ravel()); m.edges.foreach_set('use_edge_sharp',np.zeros(len(m.edges),bool)); m.update(); m.normals_split_custom_set(N.tolist())
for i,s in enumerate(a[3:]):
    q=s.split(':'); n,f=q[0].split('@'); g,e=math.radians(float(q[1])),math.radians(float(q[2]))
    poe_pose.pose(bpy.data.actions[n],int(f)); jogo(); mw=arm.matrix_world; h=(mw@arm.pose.bones[P+'LeftArm'].head+mw@arm.pose.bones[P+'RightArm'].head)/2
    dx=float(q[4]) if len(q)>4 else 0; dz=float(q[5]) if len(q)>5 else 0
    h.x+=dx; h.z+=dz; c.location=(h.x+math.sin(g)*4*math.cos(e),h.y-math.cos(g)*4*math.cos(e),h.z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); c.data.ortho_scale=float(q[3]); sc.render.filepath='%s_%02d.jpg'%(pre,i); bpy.ops.render.render(write_still=True)
