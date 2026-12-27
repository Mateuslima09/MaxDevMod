# the arm holding the new nozzle, tilted down to the tank, as the game's animation; and the nozzle on the hand for it.
#  blender -b teste_mov.blend --python pose_bico.py -- <7 args of anim_bracos> <nozzle.blend> <out.blend>   env: INCL (tilt), PULSO "right,up,ahead" from the shoulder
import sys,os,struct,math,json,numpy as np,bpy
a=sys.argv[sys.argv.index('--')+1:]; sys.path.insert(0,os.path.dirname(a[7]).replace('bico','ombro')); sys.path.insert(0,'C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/ombro')
sys.argv=sys.argv[:sys.argv.index('--')+1]+a[:7]; import anim_bracos as B
from mathutils import Matrix
INCL=math.radians(float(os.environ.get('INCL','58'))); PU=np.array([float(x) for x in os.environ.get('PULSO','.07,-.32,.23').split(',')])*[1,1,-1]; COT=np.array([float(x) for x in os.environ.get('COTOVELO','.45,-1,-.55').split(',')])*[1,1,-1]
def rot(x,w): x=x/np.linalg.norm(x); K=np.array([[0,-x[2],x[1]],[x[2],0,-x[0]],[-x[1],x[0],0]]); return np.eye(3)+math.sin(w)*K+(1-math.cos(w))*K@K
def leva(u,v): u=u/np.linalg.norm(u); v=v/np.linalg.norm(v); c=np.cross(u,v); s=np.linalg.norm(c); return np.eye(3) if s<1e-9 else rot(c,math.atan2(s,u@v))
def gira(W,ns,R,p):
    T=np.eye(4); T[:3,:3]=R; T[:3,3]=p-R@p
    for n in ns: W[n]=T@W[n]
f=B.DE+'/fuel.pma'; b,n,k,at,l,F=B.le(f); ix={B.vn[x]:i for i,x in enumerate(l)}; K=len(B.nn)
mao=[x for x in B.vn if x.startswith('r_') and any(t in x for t in('hand','thumb','index','ring'))]; ante=['r_forearm']+mao; todo=['r_arm']+ante
A=np.zeros((n,K,14),'<f4'); A[:,:,0]=1; lo,hi=np.array(struct.unpack_from('<3f',b,36)),np.array(struct.unpack_from('<3f',b,48)); lug=None
for q in range(n):
    W={}; [B.mundo(x,F[q].astype(float),ix,W) for x in B.vn]; W={x:m.copy() for x,m in W.items()}; h=W['r_hand'][:3,3]; ahead=np.array([0,-.3,-1.])/math.hypot(.3,1); up=np.array([0,1.,-.3])/math.hypot(.3,1)
    nos=np.linalg.norm(W['r_index1' if 'r_index1' in W else [x for x in W if x.startswith('r_') and 'index' in x][0]][:3,3]-h); pega=h+ahead*nos*.62+np.cross(up,ahead)*-.0+np.array([-1.,0,0])*.03-up*.035
    # the nozzle in that fist: x ahead, y to the left, z up along the grip
    P=np.eye(4); P[:3,0]=ahead; P[:3,1]=[-1,0,0]; P[:3,2]=up; P[:3,3]=pega
    if q==0: print('Q ombro',W['r_arm'][:3,3].round(3),'cotovelo',W['r_forearm'][:3,3].round(3),'mao',h.round(3),'nos',round(nos,3)); naMao=np.linalg.inv(W['r_hand'])@P
    s=W['r_arm'][:3,3]; e=W['r_forearm'][:3,3]; a1=np.linalg.norm(e-s); a2=np.linalg.norm(h-e); t=s+PU; d=np.linalg.norm(t-s); assert d<a1+a2,(d,a1+a2); u=(t-s)/d; x=(a1*a1-a2*a2+d*d)/(2*d); p=COT-u*(COT@u); p/=np.linalg.norm(p); e2=s+u*x+p*math.sqrt(a1*a1-x*x)
    gira(W,todo,leva(e-s,e2-s),s); gira(W,ante,leva(W['r_hand'][:3,3]-e2,t-e2),e2)
    # the hand itself: the old one, tilted on
    Rm=rot(np.array([1.,0,0]),-(INCL-math.atan(.3))); alvo=Rm@P[:3,:3]; tem=(W['r_hand']@naMao)[:3,:3]; antes=W['r_forearm'].copy(); gira(W,mao,alvo@tem.T,t)
    if q==0:
        dirF=(t-e2)/np.linalg.norm(t-e2); fr=(W['r_hand']@np.linalg.inv(B.R['r_hand'])); print('Q antebraco desce',round(math.degrees(math.asin(-dirF[1]))),'dedos descem',round(math.degrees(INCL)),'pulso gira',round(math.degrees(math.acos(max(-1,min(1,((alvo@tem.T).trace()-1)/2))))))
    # half of the wrist's twist goes to the forearm
    D=alvo@tem.T; w=dirF if q==0 else (t-e2)/np.linalg.norm(t-e2); tw=math.atan2(np.array([D[2,1]-D[1,2],D[0,2]-D[2,0],D[1,0]-D[0,1]])@w,1+D.trace()); gira(W,['r_forearm'],rot(w,tw),e2)
    F2=F[q].astype(float).copy()
    for x in todo:
        L=np.linalg.inv(W[B.pai[x]])@W[x]; r,sc=B.quat(L[:3,:3].T); F2[ix[x],4:8]=r; F2[ix[x],8:11]=L[:3,3]; F2[ix[x],11:14]=sc
    Z,alt=B.pronto(F2,ix)
    for j,x in enumerate(B.nn):
        L=np.linalg.inv(Z[B.pai[x]] if B.pai[x] else np.eye(4))@Z[x]; r,sc=B.quat(L[:3,:3].T); A[q,j,4:8]=r; A[q,j,8:11]=L[:3,3]; A[q,j,11:14]=sc
    if q==0: Q=Z['r_hand']@naMao
    pp=np.array([Z[x][:3,3] for x in B.nn]); lo=np.minimum(lo,pp.min(0)); hi=np.maximum(hi,pp.max(0))
o1=84+n*4; o2=o1+K; fim=o2+n*K*56; d=bytearray(b[:o1])+bytes(range(K))+A.tobytes(); struct.pack_into('<I',d,8,K); d[12:20]=B.marca; struct.pack_into('<iiiii',d,64,84,o1,o2,fim,fim+n*12); struct.pack_into('<10f',d,20,*((lo+hi)/2),np.linalg.norm(hi-lo)/2,*lo,*hi); os.makedirs(B.PARA,exist_ok=True); open(B.PARA+'/fuel.pma','wb').write(d); print('Q gravado',n,'quadros')
# the nozzle on the hand's bone, at the new rest
arm=bpy.data.objects['esqueleto']; o=bpy.data.objects['base']; arm.data.pose_position='REST'
with bpy.data.libraries.load(a[7]) as (s_,d_): d_.objects=['bico']
z=d_.objects[0]; bpy.context.scene.collection.objects.link(z); M=np.array(arm.matrix_world)@B.G@B.RN['r_hand']@naMao; assert np.linalg.det(M[:3,:3])>0; z.data.transform(Matrix(M.tolist())); z.matrix_world=Matrix.Identity(4)
json.dump({'p':[float(x) for x in (M@np.array([.0015,0,(225-324)*.0015,1]))[:3]],'d':[float(-x) for x in M[:3,2]]},open(os.path.dirname(a[8])+'/ponta.json','w'))
# a sample of the hose, hanging to the ground and lying there (in the game it'll move)
n0=np.array([.0015,0,(225-324)*.0015]); p0=(Q@np.r_[n0,1])[:3]; dr=-Q[:3,2]; q_=[p0-dr*.02,p0,p0+dr*.05]; c=q_[-1]; r_=.015
q_+=[c+np.array([.015,-.06,.075]),c+np.array([.03,-.19,.12]),c+np.array([.05,-.40,.14]),np.array([c[0]+.08,.33,c[2]+.17]),np.array([c[0]+.11,.12,c[2]+.23]),np.array([c[0]+.16,r_+.012,c[2]+.36]),np.array([c[0]+.26,r_,c[2]+.52]),np.array([c[0]+.46,r_,c[2]+.60]),np.array([c[0]+.66,r_,c[2]+.48]),np.array([c[0]+.86,r_,c[2]+.36]),np.array([c[0]+1.15,r_,c[2]+.42]),np.array([c[0]+1.5,r_,c[2]+.62])]
cu=bpy.data.curves.new('mg','CURVE'); cu.dimensions='3D'; cu.bevel_depth=.0145; cu.bevel_resolution=3; cu.resolution_u=8; sp=cu.splines.new('NURBS'); sp.points.add(len(q_)-1); sp.use_endpoint_u=True; sp.order_u=4
for a_,b_ in zip(sp.points,q_): a_.co=(*b_,1)
mo_=bpy.data.objects.new('mg',cu); bpy.context.scene.collection.objects.link(mo_); bpy.context.view_layer.update(); hm=bpy.data.meshes.new_from_object(mo_.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(mo_)
hm.transform(Matrix((M@np.linalg.inv(Q)).tolist())); mb=bpy.data.materials.new('mangueira'); mb.use_nodes=True; mb.node_tree.nodes['Principled BSDF'].inputs[0].default_value=(.013,.013,.014,1); mb.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value=.45; hm.materials.clear(); hm.materials.append(mb)
for p_ in hm.polygons: p_.use_smooth=True
hu=hm.uv_layers[0] if hm.uv_layers else hm.uv_layers.new(); hu.name='UVMap'; ho=bpy.data.objects.new('mangueira',hm); bpy.context.scene.collection.objects.link(ho); ho.vertex_groups.new(name='mixamorig:RightHand').add(list(range(len(hm.vertices))),1,'REPLACE')
g=z.vertex_groups.new(name='mixamorig:RightHand'); g.add(list(range(len(z.data.vertices))),1,'REPLACE'); bpy.data.objects.remove(bpy.data.objects['mov'])
for x in bpy.context.view_layer.objects: x.select_set(x in(z,o,ho))
bpy.context.view_layer.objects.active=o; bpy.ops.object.join(); arm.data.pose_position='POSE'; bpy.ops.wm.save_as_mainfile(filepath=a[8]); print('Q junto',[m.name for m in o.data.materials][-3:])
