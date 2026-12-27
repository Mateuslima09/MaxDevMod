# The human (MakeHuman, CC0) on wx's skeleton: weights by heat in its own pose, then its arms brought to the T.
import bpy,sys,math,ast,numpy as np
from mathutils import Vector,Matrix,Quaternion
S=sys.argv[-1]; sc=bpy.context.scene
arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]
for o in list(bpy.data.objects):
    if o!=arm: bpy.data.objects.remove(o)
with bpy.data.libraries.load(S+'/humano1.blend') as (a,b): b.objects=['corpo','olhos']
body,eyes=b.objects
for o in (body,eyes): sc.collection.objects.link(o)
J={}
for l in open(S+'/juntas.txt'):
    p=l.split(None,1)
    if p[1].startswith('['): J[p[0]]=Vector(ast.literal_eval(p[1]))
nb=Vector((0,-.018,1.45)); P='mixamorig:'
B=[('Hips',J['pelvis'],J['spine-4'],None),('Spine',J['spine-4'],J['spine-2'],'Hips'),('Spine1',J['spine-2'],J['spine-1'],'Spine'),('Spine2',J['spine-1'],nb,'Spine1'),('Neck',nb,Vector((0,-.035,1.55)),'Spine2'),('Head',Vector((0,-.035,1.55)),J['head-2'],'Neck')]
for sd,N in (('l','Left'),('r','Right')):
    j=lambda n:J[sd+'-'+n]
    B+=[(N+'Shoulder',j('clavicle'),j('shoulder'),'Spine2'),(N+'Arm',j('shoulder'),j('elbow'),N+'Shoulder'),(N+'ForeArm',j('elbow'),j('hand'),N+'Arm'),(N+'Hand',j('hand'),j('finger-3-1'),N+'ForeArm')]
    for k,n in ((1,'Thumb'),(2,'Index'),(3,'Middle'),(4,'Ring'),(5,'Pinky')):
        for q in (1,2,3): B.append((N+'Hand%s%d'%(n,q),j('finger-%d-%d'%(k,q)),j('finger-%d-%d'%(k,q+1)),N+'Hand' if q==1 else N+'Hand%s%d'%(n,q-1)))
    B+=[(N+'UpLeg',j('upper-leg'),j('knee'),'Hips'),(N+'Leg',j('knee'),j('ankle'),N+'UpLeg'),(N+'Foot',j('ankle'),j('foot-1'),N+'Leg'),(N+'ToeBase',j('foot-1'),j('foot-2'),N+'Foot')]
ad=bpy.data.armatures.new('tmp'); tmp=bpy.data.objects.new('tmp',ad); sc.collection.objects.link(tmp)
bpy.context.view_layer.objects.active=tmp; bpy.ops.object.mode_set(mode='EDIT')
for n,h,t,p in B:
    e=ad.edit_bones.new(P+n); e.head=h; e.tail=t
    if p: e.parent=ad.edit_bones[P+p]
bpy.ops.object.mode_set(mode='OBJECT')
for o in bpy.context.view_layer.objects: o.select_set(o in (body,tmp))
bpy.context.view_layer.objects.active=tmp; bpy.ops.object.parent_set(type='ARMATURE_AUTO')
names=[P+n for n,_,_,_ in B]; ix={n:i for i,n in enumerate(names)}
m=body.data; N=len(m.vertices); co=np.array([v.co for v in m.vertices]); W=np.zeros((N,len(names)))
gn={g.index:g.name for g in body.vertex_groups}
for v in m.vertices:
    for g in v.groups:
        if gn[g.group] in ix: W[v.index,ix[gn[g.group]]]=g.weight
none=np.where(W.sum(1)<1e-3)[0]; print('V sem peso',len(none))
has=np.where(W.sum(1)>=1e-3)[0]
for i in none: W[i]=W[has[np.argmin(((co[has]-co[i])**2).sum(1))]]
W/=W.sum(1)[:,None]
# where a point of the trunk, head and legs goes
def D(p):
    p=np.atleast_2d(p).astype(float).copy(); z=p[:,2]; leg=np.clip((.93-z)/.1,0,1)
    dy=np.interp(z,[0,.12,.3,.5,.7,.95,1.1,1.3,1.42,1.5,1.8],[.066,.066,.056,.034,.042,.046,.062,.068,.072,.075,.076])
    dx=np.interp(z,[0,.12,.5,.85],[-.022,-.024,-.012,0])*np.sign(p[:,0])*leg*np.clip(np.abs(p[:,0])/.05,0,1)
    p[:,0]+=dx; p[:,1]+=dy; p[:,2]=np.interp(z,[0,.1,.95,2],[0,.1,.938,1.988]); return p
rest=D(co); zr=rest[:,2]; mid=np.abs(rest[:,0])<.30; st=lambda v,a,b:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
ed=np.array([x.vertices[:] for x in m.edges]); dg=np.bincount(ed.ravel(),minlength=N)[:,None].clip(1)
def ease(W,mask,n):
    for k in range(n):
        s=np.zeros_like(W); np.add.at(s,ed[:,0],W[ed[:,1]]); np.add.at(s,ed[:,1],W[ed[:,0]]); W=W+(s/dg-W)*mask[:,None]*.6
    return W
# trunk: the pull of arms and legs spread out, no creases on the chest
W=ease(W,st(zr,.74,.82)*(1-st(zr,1.42,1.48))*(np.abs(rest[:,0])<.26),14)
# elbows and knees bend over a stretch, not in one crease
de=np.minimum(*[np.linalg.norm(co-np.array(J[q+'-elbow']),axis=1) for q in 'lr']); W=ease(W,1-st(de,.055,.095),16)
de=np.minimum(*[np.linalg.norm(co-np.array(J[q+'-knee']),axis=1) for q in 'lr']); W=ease(W,1-st(de,.070,.120),10)
# the waistband belongs to the hips alone: only the cloth under it follows the thighs
legs=[ix[P+q+'UpLeg'] for q in ('Left','Right')]; hp=ix[P+'Hips']
k=st(zr,.80,.940)*mid; W[:,hp]+=(W[:,legs]*k[:,None]).sum(1); W[:,legs]*=(1-k)[:,None]
k=(1-st(zr,.992,1.075))*st(zr,.935,.945)*mid; W*=(1-k)[:,None]; W[:,hp]+=k
# the bones wx has: middle shared by index and ring, little with the ring
for sd in ('Left','Right'):
    for g in '123':
        a,b,c,d=[ix[P+sd+'Hand'+n+g] for n in ('Index','Middle','Ring','Pinky')]
        W[:,a]+=W[:,b]*.5; W[:,c]+=W[:,b]*.5+W[:,d]; W[:,b]=W[:,d]=0
# four bones a vertex, let go gradually
W=np.maximum(W-np.sort(W,1)[:,-5][:,None],0); W[W<.004]=0; W/=W.sum(1)[:,None]
bd=(zr>.951)&(zr<.9865)&mid; print('V elastico',bd.sum(),'so no quadril',(W[bd][:,hp]>.999).mean())
PEC=float(__import__('os').environ.get('PEC','.028'))
# chest: ribcage as one smooth surface, then the muscle as a plate laid on it, after photographs
nr=np.array([v.normal for v in m.vertices]); rx=np.abs(rest[:,0]); front=rest[:,1]<np.interp(zr,[1.1,1.4],[.02,.02])
reg=(-nr[:,1]>-.2)&front&(zr>1.10)&(zr<1.47)&(rx<.19); far=reg&((zr<1.205)|(zr>1.405)|(rx>.165)); xs,zs=rx/.15,(zr-1.3)/.15
Q=np.stack([np.ones(N),xs**2,zs,zs**2,zs**3,xs**2*zs,xs**4,xs**2*zs**2],1); cf=np.linalg.lstsq(Q[far],co[far,1],rcond=None)[0]; rib=Q@cf
k=reg*st(zr,1.17,1.22)*(1-st(zr,1.36,1.42))*(1-st(rx,.135,.172)); print('V costela',np.round((co[far,1]-rib[far]).std(),4)); y=co[:,1]*(1-k)+rib*k
bo=np.interp(rx,[0,.02,.05,.08,.11,.130,.148,.162,.175],[1.246,1.236,1.229,1.227,1.230,1.238,1.254,1.280,1.320])
q=np.clip((zr-bo+.008)/.060,0,1); low=np.sqrt(np.clip(1-(1-q)**2,0,1)); hi=1-st(zr,1.300,1.432)
inn=.22+.78*np.sqrt(np.clip(1-(1-np.clip(rx/.050,0,1))**2,0,1)); out=1-st(rx,.118,.180)
y=y-PEC*low*hi*inn*out*(-nr[:,1]>-.2)*front
for i in range(5):
    s=(np.bincount(ed[:,0],y[ed[:,1]],N)+np.bincount(ed[:,1],y[ed[:,0]],N))/dg[:,0]; y+=(s-y)*reg*st(zr,1.14,1.19)*(1-st(zr,1.40,1.45))*.5
co[:,1]=y
T={}   # bone -> function of points
for n in ('Hips','Spine','Spine1','Spine2','Neck','Head','LeftUpLeg','LeftLeg','LeftFoot','LeftToeBase','RightUpLeg','RightLeg','RightFoot','RightToeBase'): T[P+n]=D
def seg(h,t,H,TT,Q=None):
    h,t,H,TT=map(Vector,(h,t,H,TT)); d=(t-h); e=(TT-H); R=(Q or d.rotation_difference(e)).to_matrix(); s=e.length/d.length; u=d.normalized()
    A=np.array(R)@(np.eye(3)+(s-1)*np.outer(u,u)); return lambda p:(np.atleast_2d(p)-np.array(h))@A.T+np.array(H)
for sd,N2,q in (('l','Left',1),('r','Right',-1)):
    j=lambda n:J[sd+'-'+n]
    sh,el,wr=Vector((q*.207,.056,1.378)),Vector((q*.425,.095,1.353)),Vector((q*.649,.092,1.349))
    cl=Vector(D(j('clavicle'))[0]); T[P+N2+'Shoulder']=seg(j('clavicle'),j('shoulder'),cl,sh)
    T[P+N2+'Arm']=seg(j('shoulder'),j('elbow'),sh,el)
    # the hand: fingers along x, thumb forward (-y), palm down
    a=(j('finger-3-1')-j('hand')).normalized(); th=(j('finger-2-1')-j('finger-5-1')); th=(th-a*th.dot(a)).normalized()
    A0=Matrix((a,th,a.cross(th))).transposed(); a1=Vector((q,0,-.05)).normalized(); t1=Vector((0,-1,0)); A1=Matrix((a1,t1,a1.cross(t1))).transposed()
    HR=(A1@A0.transposed()).to_quaternion(); hand=lambda p,HR=HR,h=j('hand'),wr=wr:(np.atleast_2d(p)-np.array(h))@np.array(HR.to_matrix()).T+np.array(wr)
    T[P+N2+'Hand']=hand
    # forearm: the turn of the hand comes in along it
    d=(j('hand')-j('elbow')).normalized(); e=(wr-el).normalized(); Q0=d.rotation_difference(e); tw=HR@Q0.inverted(); 
    ang=2*math.atan2(Vector((tw.x,tw.y,tw.z)).dot(e),tw.w); ang=(ang+math.pi)%(2*math.pi)-math.pi; print('V giro',N2,round(math.degrees(ang)))
    base=seg(j('elbow'),j('hand'),el,wr)
    def fore(p,base=base,e=np.array(e),el=np.array(el),L=(wr-el).length,ang=ang):
        r=base(p)-el; t=np.clip(r@e/L,0,1); th=ang*t; c,s=np.cos(th)[:,None],np.sin(th)[:,None]
        return r*c+np.cross(e,r)*s+(r@e)[:,None]*e*(1-c)+el
    T[P+N2+'ForeArm']=fore
    # the shoulder's share of that turn stays zero. Fingers straightened, each about its joints
    for k,n in ((1,'Thumb'),(2,'Index'),(3,'Middle'),(4,'Ring'),(5,'Pinky')):
        H=Vector(hand(j('finger-%d-1'%k))[0])
        for g in (1,2,3):
            h,t=j('finger-%d-%d'%(k,g)),j('finger-%d-%d'%(k,g+1)); d0=HR@(t-h); L=d0.length
            if k==1: want=(d0.normalized()*.55+Vector((q*.80,-.55,-.10)).normalized()*.45).normalized()
            else: want=Vector((q,{2:-.05,3:0,4:.04,5:.09}[k],-.06-.03*g)).normalized()
            R=d0.rotation_difference(want)@HR; E=H+want*L
            T[P+N2+'Hand%s%d'%(n,g)]=seg(h,t,H,E,R); H=E
# The shape is made for the arms down (standing), the pose seen most: the shoulder comes from the model's own 45 degrees
# down to the side, not up to the T and down again, which flattened it. Then taken back to the T through the skinning.
if arm.animation_data is None: arm.animation_data_create()
arm.animation_data.action=bpy.data.actions['parado']; sc.frame_set(30); bpy.context.view_layer.update(); mw=arm.matrix_world
MB={n:np.array(mw@arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted()@mw.inverted()) for n in names if n in arm.data.bones}
for sd in ('Left','Right'):
    for g in '123': MB[P+sd+'HandMiddle'+g]=MB[P+sd+'HandRing'+g]; MB[P+sd+'HandPinky'+g]=MB[P+sd+'HandRing'+g]
ap=lambda A,p:np.atleast_2d(p)@A[:3,:3].T+A[:3,3]
G={n:(lambda p,n=n:ap(MB[n],T[n](p))) for n in names}
UP=.016; OUT=.010
for sd,N2,q in (('l','Left',1),('r','Right',-1)):
    h,t=J[sd+'-shoulder'],J[sd+'-elbow']; H=Vector(G[P+N2+'Arm'](h)[0])+Vector((q*OUT,0,UP)); E=Vector(G[P+N2+'Arm'](t)[0]); print('V ombro',N2,[round(a,3) for a in H],[round(a,3) for a in E])
    d=(t-h).normalized(); e=(E-H).normalized(); Q0=d.rotation_difference(e); full=np.array(MB[P+N2+'Arm'])[:3,:3]@np.array(d.rotation_difference((Vector(T[P+N2+'Arm'](t)[0])-Vector(T[P+N2+'Arm'](h)[0])).normalized()).to_matrix())
    tw=Matrix(full).to_quaternion()@Q0.inverted(); ang=2*math.atan2(Vector((tw.x,tw.y,tw.z)).dot(e),tw.w); ang=(ang+math.pi)%(2*math.pi)-math.pi; print('V giro do braco',round(math.degrees(ang)))
    b0=seg(h,t,H,E)
    def armf(p,b0=b0,e=np.array(e),H=np.array(H),L=(E-H).length,ang=ang):
        r=b0(p)-H; u=np.clip((r@e/L-.15)/.85,0,1); th=ang*u; c,s_=np.cos(th)[:,None],np.sin(th)[:,None]
        return r*c+np.cross(e,r)*s_+(r@e)[:,None]*e*(1-c)+H
    G[P+N2+'Arm']=armf
    c0=J[sd+'-clavicle']; T0=G[P+N2+'Shoulder']; C=Vector(T0(c0)[0]); G[P+N2+'Shoulder']=seg(c0,h,C,H)
new=np.zeros_like(co)
for n in names:
    w=W[:,ix[n]]; k=np.where(w>0)[0]
    if len(k): new[k]+=G[n](co[k])*w[k][:,None]
ey=np.array([v.co for v in eyes.data.vertices]); eyes.data.vertices.foreach_set('co',D(ey).astype(np.float32).ravel())
# the raised shoulder and armpit: eased
e=np.array([x.vertices[:] for x in m.edges]); deg=np.bincount(e.ravel(),minlength=N)[:,None].clip(1)
sj=[np.array(G[P+n+'Arm'](J[q+'-shoulder'])[0]) for n,q in (('Left','l'),('Right','r'))]; dj=np.minimum(*[np.linalg.norm(new-j-np.array([0,0,-.03]),axis=1) for j in sj]); ms=np.exp(-(dj/.085)**4)*.8
for k in range(14):
    s=np.stack([np.bincount(e[:,0],new[e[:,1],a],N)+np.bincount(e[:,1],new[e[:,0],a],N) for a in range(3)],1)/deg; new+=(s-new)*ms[:,None]*(.5 if k%2==0 else -.42)
BM=np.einsum('vb,bij->vij',W,np.stack([MB[n] for n in names])); new=np.einsum('vij,vj->vi',np.linalg.inv(BM),np.concatenate([new,np.ones((N,1))],1))[:,:3]
m.vertices.foreach_set('co',new.astype(np.float32).ravel()); m.update()
body.vertex_groups.clear()
for n in names:
    k=np.where(W[:,ix[n]]>0)[0]
    if len(k):
        assert n in arm.data.bones,n
        g=body.vertex_groups.new(name=n)
        for i in k: g.add([int(i)],float(W[i,ix[n]]),'REPLACE')
g=eyes.vertex_groups.new(name=P+'Head'); g.add(list(range(len(eyes.data.vertices))),1,'REPLACE')
bpy.data.objects.remove(tmp)
for o in (body,eyes):
    o.modifiers.clear(); o.parent=None; o.matrix_world=Matrix(); x=o.modifiers.new('a','ARMATURE'); x.object=arm
bpy.ops.wm.save_as_mainfile(filepath=S+'/humano2.blend')
