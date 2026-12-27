# <player.blend> -- pis animdir prefix  : fuel (2 angles), nzwalk (2 frames), close-up
import os,bpy,sys,math,runpy,numpy as np
a=sys.argv[sys.argv.index('--')+1:]; S=os.environ["PASTA"]+"/base/"; T=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),"../../../.."))+"/"
src=open(T+'tools/personagem/base/bico/outros.py').read().split("grava('fuel.pma'")[0]; sys.argv=['x','--',a[0],a[3],S+'bico/lixo',T+'crates/plugin/src/character/hose_end.rs']; g={}; exec(src,g); nn,corpo,le,R,PAR,AN,bico=[g[k] for k in('nn','corpo','le','R','PAR','AN','bico')]
C=np.eye(4); C[:3,:3]=[[-1,0,0],[0,0,1],[0,1,0]]; arm=bpy.data.objects['esqueleto']; B0=np.array(arm.matrix_world)@np.array(arm.data.bones['l_arm'].matrix_local); virado=abs((C@B0)[0,3]-R['l_arm'][0,3])>.05
if virado: C[:3,:3]=[[1,0,0],[0,0,1],[0,-1,0]]
print('Q virado',virado,'erro',max(np.abs(C@np.array(arm.matrix_world)@np.array(arm.data.bones[x].matrix_local)-R[x]).max().round(4) for x in nn)); Ci=np.linalg.inv(C)
o=[x for x in bpy.data.objects if x.type=='MESH'][0]; m=o.data; mo=np.array(o.matrix_world); n=len(m.vertices); co=np.empty(n*3); m.vertices.foreach_get('co',co); X=np.c_[co.reshape(-1,3),np.ones(n)]@mo.T
for x in list(o.modifiers): o.modifiers.remove(x)
gn={x.index:nn.index(x.name) for x in o.vertex_groups if x.name in nn}; W=np.zeros((n,len(nn)))
for v in m.vertices:
    for q in v.groups:
        if q.group in gn: W[v.index,gn[q.group]]+=q.weight
W/=W.sum(1,keepdims=True).clip(1e-9); m.use_auto_smooth=False; pele=bpy.data.materials.new('pele'); pele.use_nodes=True; pele.node_tree.nodes['Principled BSDF'].inputs[0].default_value=(.55,.33,.22,1); pele.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value=.7
for i in range(len(m.materials)): m.materials[i]=pele
with bpy.data.libraries.load(S+'bico/b2.blend') as (s,d): d.objects=['bico']
b=d.objects[0]; sc=bpy.context.scene; sc.collection.objects.link(b); from mathutils import Matrix
sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.35,.36,.38); w.use_nodes=False; sc.world=w
for x in [x for x in sc.objects if x.type in('LIGHT','EMPTY')]: bpy.data.objects.remove(x)
for e,r in ((2.2,(.9,0,-.5)),(1.1,(1.1,0,2.4)),(.9,(1.2,0,.6))):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=420
for i,(f,q,ang,el,t,z,cx) in enumerate((('fuel',0,-40,8,2.1,.95,0),('fuel',0,-90,8,.5,.93,.2),('fuel',0,90,8,.5,.93,.2),('fuel',0,-20,25,.6,1.0,.2),('nzwalk',8,-40,8,2.1,.95,0),('nzwalk',24,-60,10,2.1,.95,0))):
    _,k,_,_,ix,F=le(a[1]+'/'+f+'.pma'); Z=corpo(F[q].astype(float),ix); D=np.array([Ci@Z[x]@np.linalg.inv(R[x])@C for x in nn]); Y=np.einsum('vb,bij,vj->vi',W,D,X); Y=np.c_[Y[:,:3],np.ones(n)]@np.linalg.inv(mo).T; m.vertices.foreach_set('co',Y[:,:3].ravel()); m.update()
    u=q/(k-1)*len(AN); l=PAR if f=='fuel' else AN[int(u)%len(AN)]; b.matrix_world=Matrix((Ci@bico(l)).tolist())
    p=(Ci@np.array([cx,z,-.2 if cx else 0,1]))[:3]; ang,el=math.radians(ang+180*virado),math.radians(el); c.location=(p[0]+math.sin(ang)*4*math.cos(el),p[1]-math.cos(ang)*4*math.cos(el),p[2]+4*math.sin(el)); c.rotation_euler=(math.pi/2-el,0,ang); c.data.ortho_scale=t; sc.render.filepath='%s_%02d.jpg'%(a[2],i); bpy.ops.render.render(write_still=True)
print('Q ok',o.name)
