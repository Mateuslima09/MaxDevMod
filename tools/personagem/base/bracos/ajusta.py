# makes the bones reach the wanted shapes: ajusta.py -- <out> <estica>   (needs t900.npz and t1120.npz from alvo.py)
import bpy,sys,json,numpy as np; S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"; sys.path.insert(0,S+'ombro'); import osso_axila as X_; from mathutils import Matrix,Vector
a=sys.argv[sys.argv.index('--')+1:]; saida,EST=a[0],float(a[1]); P='mixamorig:'; o=bpy.data.objects['base']; m=o.data; arm=bpy.data.objects['esqueleto']; sc=bpy.context.scene; pp,ac=arm.data.pose_position,arm.animation_data.action if arm.animation_data else None; arm.data.pose_position='POSE'; arm.animation_data_create()
with bpy.data.libraries.load(S+'jogo2/previa18.blend') as (s,d): d.actions=['gandar_previa']
G=d.actions[0]; REF={l:{k:np.array(v) for k,v in q.items()} for l,q in json.loads(arm['axila']).items()}; mw,mo=np.array(arm.matrix_world),np.array(o.matrix_world); mi=np.linalg.inv(mw); esc=np.linalg.norm(mw[:3,0]); am=lambda n:np.array(arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted())
nb=[b.name for b in arm.data.bones]; velhos=len(nb)
for l in REF: nb+=[P+l+x for x in X_.EXTRA]
def ossos(ac_,f,est):
    """world D of every bone (helpers too), the turned trunk frames and how far up each arm is"""
    for b in arm.pose.bones: b.matrix_basis.identity()
    arm.animation_data.action=ac_; sc.frame_set(f); inf={}
    for l,q in REF.items():
        if est: e_=X_.estica(dict(q,estica=EST/esc),[am(n) for n in X_.nomes(l)]); b=arm.pose.bones[P+l+'Arm']; M=np.array(b.matrix); M[:3,3]+=e_; b.matrix=Matrix(M.tolist()); bpy.context.view_layer.update()
        D=[am(n) for n in X_.nomes(l)]; r=X_.move(q,D); inf[l]=(mw[:3,:3]/esc@X_.puro(D[0]@np.linalg.inv(q['D0'][0]))@mw[:3,:3].T/esc,float(X_.alto(q,D)))
        for x in X_.TIPOS: arm.pose.bones[P+l+x].matrix=Matrix((r[x]@np.array(arm.data.bones[P+l+x].matrix_local)).tolist())
    bpy.context.view_layer.update(); L=[mw@am(n)@mi for n in nb[:velhos]]
    for l in REF: L+=[L[nb.index(P+l+'Meio')]]*3
    return np.array(L),inf
# (a joined bone cannot move away from its parent)
def solta():
    for x in bpy.context.view_layer.objects: x.select_set(False)
    arm.hide_set(False); arm.select_set(True); bpy.context.view_layer.objects.active=arm; bpy.ops.object.mode_set(mode='EDIT')
    for l in REF: arm.data.edit_bones[P+l+'Arm'].use_connect=False
    bpy.ops.object.mode_set(mode='OBJECT')
solta()
poe=lambda M,R:np.einsum('vij,vj->vi',M[:,:3,:3],R)+M[:,:3,3]; mist=lambda W,D:np.einsum('vb,bij->vij',W,D)
co=np.empty(len(m.vertices)*3); m.vertices.foreach_get('co',co); R=co.reshape(-1,3)@mo[:3,:3].T+mo[:3,3]; W=np.zeros((len(R),len(nb))); gn={g.index:nb.index(g.name) for g in o.vertex_groups if g.name in nb}
for v in m.vertices:
    for g in v.groups:
        if g.group in gn: W[v.index,gn[g.group]]+=g.weight
W/=W.sum(1,keepdims=True).clip(1e-9)
D0,_=ossos(bpy.data.actions['parado'],60,0); X0=poe(mist(W,D0),R); I0=np.linalg.inv(D0)
pele={i for i,x in enumerate(m.materials) if x.name in('corpo','rosto','pele_tronco','pele_braco')}; ids=sorted({v for p in m.polygons if p.material_index in pele for v in p.vertices}); ch={}; no={i:ch.setdefault(tuple(np.round(X0[i],4)),len(ch)) for i in ids}; n=len(ch); rep=np.zeros(n,int)
for i in ids: rep[no[i]]=i
A=X0[rep]; w=W[rep]; RR=R[rep]; z9,z11=(np.load(S+'ombro/%s.npz'%x) for x in('t900','t1120')); assert len(z9['d'])==n and np.abs(z9['d']-A).max()<2e-4,'other points'
E=np.array(sorted({(min(no[x],no[y]),max(no[x],no[y])) for p in m.polygons if p.material_index in pele for x,y in p.edge_keys if no[x]!=no[y]}))
poses=[(G,900,1,2.5,z9['novo']),(G,1120,1,1.5,z11['novo'])]
for ac_,f,al in((bpy.data.actions['andar'],8,.8),(bpy.data.actions['correr'],6,.8),(bpy.data.actions['celular'],200,.8),(bpy.data.actions['andar'],22,.8)):
    Dv,_=ossos(ac_,f,0); poses.append((ac_,f,1,al,poe(mist(w,Dv),RR)))     # as it already was: approved
Q=[]; era=[]
for ac_,f,e,al,t in poses: Dn,inf=ossos(ac_,f,e); era.append(poe(mist(w,Dn),RR)); Q.append((Dn@I0,inf,al,t)); print('Q pose',ac_.name,f,'alto',{k:round(v[1],2) for k,v in inf.items()})
def simplex(V,mk):
    V=np.where(mk,V,-1e6); s=-np.sort(-V,axis=1); c=np.cumsum(s,1)-1; k=np.arange(1,V.shape[1]+1); r=(s-c/k>0).sum(1); th=c[np.arange(len(V)),r-1]/r; return np.maximum(V-th[:,None],0)
novo=w.copy(); OFF={}
for l,s in(('Left',1),('Right',-1)):
    jt=lambda x:nb.index(P+l+x); dif=np.maximum.reduce((np.abs(z9['novo']-poe(mist(w,Q[0][0]),A)).max(1),np.abs(z11['novo']-poe(mist(w,Q[1][0]),A)).max(1),np.abs(Q[3][3]-poe(mist(w,Q[3][0]),A)).max(1))); F=np.nonzero((A[:,0]*s>.03)&((dif>.0008)|z9['livres']|z11['livres'])&(w[:,[k for k,x in enumerate(nb) if any(y in x for y in('ForeArm','Cotovelo','Hand','Leg','Foot','Toe'))]].sum(1)<.02))[0]
    usa=sorted({k for k in np.nonzero(w[F].sum(0)>1.)[0] if any(y in nb[k] for y in('Spine','Neck',l))}|{jt(x) for x in('Meio','Axila','Braco','Arm','Shoulder')}|{jt(x) for x in X_.EXTRA}); ex=[usa.index(jt(x)) for x in X_.EXTRA]; nB=len(usa); print('Q',l,'pontos',len(F),[nb[k].replace(P,'') for k in usa])
    ix=-np.ones(n,int); ix[F]=np.arange(len(F)); e1=np.r_[E,E[:,::-1]]; e1=e1[ix[e1[:,0]]>=0]; gr=np.bincount(ix[e1[:,0]],minlength=len(F)); full=w[:,usa].copy(); x=w[F][:,usa].copy(); x/=x.sum(1,keepdims=True)
    PB=[np.einsum('bij,vj->vbi',Dn[usa][:,:3,:3],A[F])+Dn[usa][None,:,:3,3] for Dn,_,_,_ in Q]; off=np.array([[0,-.03,.03],[0,.03,.03],[.02*s,0,.03]]); up=A[F]-poe(D0[None,jt('Arm')]@np.eye(4)[None],np.array([[0,0,0.]])) if 0 else None
    # seeds: each helper starts where the current shape misses most, near its own side
    r0=np.linalg.norm(Q[0][3][F]-np.einsum('vb,vbi->vi',x,PB[0]),axis=1); c0=A[F][r0>np.quantile(r0,.6)].mean(0)
    for k,q in enumerate(([0,-.05,0],[0,.05,0],[.03*s,0,.03])): x[:,ex[k]]=.5*np.exp(-((A[F]-c0-q)**2).sum(1)/.05**2)
    x/=x.sum(1,keepdims=True); mk=np.ones_like(x,bool); import os; lam=float(os.environ.get('LISO','.6'))
    def voltas(x,mk,k):
        Pk=[p.copy() for p in PB]
        for p,(Dn,inf,al,t) in zip(Pk,Q): p[:,ex]+=(off@inf[l][0].T*inf[l][1])[None]
        H=sum(al*1e4*np.einsum('vbi,vci->vbc',p,p) for p,(_,_,al,_) in zip(Pk,Q)) if 0 else None
        # work relative to each target: the sum of shares is 1
        K=np.concatenate([np.sqrt(al)*100*(p-t[F][:,None]) for p,(_,_,al,t) in zip(Pk,Q)],2); H=np.einsum('vbi,vci->vbc',K,K); mu=float(os.environ.get('IGUAL','4')); st=1/(np.trace(H,axis1=1,axis2=2)*(1+2*mu*gr.max())*.35+2*lam*gr*2); y=x.copy(); tk=1
        for _ in range(k):
            full[F]=y; nbh=np.zeros_like(x); np.add.at(nbh,ix[e1[:,0]],full[e1[:,1]]); g=np.einsum('vbc,vc->vb',H,y)+lam*(gr[:,None]*y-nbh); er_=np.einsum('vbi,vb->vi',K,y); ne=np.zeros_like(er_); dentro=ix[e1[:,1]]>=0; np.add.at(ne,ix[e1[dentro,0]],er_[ix[e1[dentro,1]]]); g+=mu*np.einsum('vbi,vi->vb',K,gr[:,None]*er_-ne); x2=simplex(y-g*st[:,None],mk); t2=(1+(1+4*tk*tk)**.5)/2; y=x2+(tk-1)/t2*(x2-x); x,tk=x2,t2
        full[F]=x; return x
    def desloca(x):
        # the helpers' own places, least squares
        C=[];r=[]
        for p,(Dn,inf,al,t) in zip(PB,Q):
            Rt,c=inf[l]
            if c<.05: continue
            res=t[F]-np.einsum('vb,vbi->vi',x,p); C.append(np.sqrt(al)*np.concatenate([x[:,k,None,None]*c*Rt[None] for k in ex],2).reshape(-1,9)); r.append(np.sqrt(al)*res.ravel())
        C=np.concatenate(C); return np.linalg.solve(C.T@C+.5*np.eye(9),C.T@np.concatenate(r)).reshape(3,3)
    for i in range(14): x=voltas(x,mk,120); off=desloca(x)
    for q_ in(7,6,5,4):
        top=np.argsort(-x,axis=1)[:,:q_]; mk[:]=0; np.put_along_axis(mk,top,True,1); x=x*mk; x/=x.sum(1,keepdims=True); x=voltas(x,mk,150); off=desloca(x)
    x=voltas(x,mk,400)
    novo[F]=0; novo[np.ix_(F,usa)]=x; OFF[l]=off
    for (Dn,inf,al,t),(ac_,f,*_) in zip(Q,poses): p=np.einsum('bij,vj->vbi',Dn[usa][:,:3,:3],A[F])+Dn[usa][None,:,:3,3]; p[:,ex]+=(off@inf[l][0].T*inf[l][1])[None]; er=np.linalg.norm(np.einsum('vb,vbi->vi',x,p)-t[F],axis=1)*1000; print('Q  ',ac_.name,f,'erro mm: medio',er.mean().round(1),'95%',np.quantile(er,.95).round(1),'max',er.max().round(1))
    print('Q  desloca (cm)',(off*100).round(1).tolist())
Dn=Q[0][0].copy()
for l in REF:
    Rt,c=Q[0][1][l]
    for k,x in enumerate(X_.EXTRA): Dn[nb.index(P+l+x)][:3,3]+=Rt@OFF[l][k]*c
er=np.linalg.norm(poe(mist(novo,Dn),A)-z9['novo'],axis=1)*1000; tr=np.argsort(-er)[::25][:14]; print('Q todos: medio',er.mean().round(1),'95%',np.quantile(er,.95).round(1),'max',er.max().round(1),'n',n,'mais de 15 mm',int((er>15).sum()))
for i in tr: print('Q  p',er[i].round(0),A[i].round(3),'antes',np.linalg.norm(poe(mist(w,Q[0][0]),A)[i]-z9['novo'][i]).round(3),{nb[k].replace(P,''):round(novo[i,k],2) for k in np.nonzero(novo[i]>.01)[0]})
np.savez(S+'ombro/dbg.npz',D=Dn@D0,D0=D0,nb=nb,novo=novo,A=A,W=0)
# clothes take the shares of the skin under them, near the shoulders; elsewhere they keep their own
from mathutils.kdtree import KDTree
WN=W.copy()
for i in ids: WN[i]=novo[no[i]]
mudou=np.abs(novo-w).max(1)>1e-3; ro=np.ones(len(R),bool); ro[ids]=0; ro&=W.sum(1)>.5
def lado_(M): # how much of the arm
    return M[:,[k for k,x in enumerate(nb) if any(y in x for y in('Arm','Hand','Braco','Cotovelo'))]].sum(1)
bs,bp=lado_(w),lado_(W); perto=np.zeros(len(R)); HJ=[np.array(D0[nb.index(P+l+'Arm')]@np.r_[mw[:3,:3]@np.array(arm.data.bones[P+l+'Arm'].head_local)+mw[:3,3],1])[:3] for l in REF]
kd=KDTree(n); [kd.insert(p,i) for i,p in enumerate(A)]; kd.balance(); q=0
for i in np.nonzero(ro)[0]:
    d=min(np.linalg.norm(X0[i]-j) for j in HJ); f=np.clip((.30-d)/.08,0,1)
    if f<=0: continue
    c=[(k,dd) for _,k,dd in kd.find_n(X0[i],24)]
    if c[0][1]>.07: continue
    p=np.array([np.exp(-(dd/(c[0][1]+.012))**2-(3*(bs[k]-bp[i]))**2) for k,dd in c]); p/=p.sum(); f=f*f*(3-2*f); WN[i]=WN[i]*(1-f)+f*(p[:,None]*novo[[k for k,_ in c]]).sum(0); q+=1
print('Q roupa',q)
# cloth has no folds of its own: its shares pass smoothly from point to point (each piece by itself)
pr=np.zeros(len(R)); 
for i in np.nonzero(ro)[0]: d=min(np.linalg.norm(X0[i]-j) for j in HJ); pr[i]=np.clip((.28-d)/.08,0,1)
VZ=int(os.environ.get('PANO','25')); mp=np.zeros(len(R),int)
for p in m.polygons: mp[list(p.vertices)]=p.material_index
for k_ in set(mp[ro&(pr>0)]):
    if not m.materials[k_].name.startswith(('camisa_brasil','camisa_florida')): continue     # the long shirt is cut in pieces: smoothing would part them
    I_=np.nonzero(ro&(mp==k_)&(X0[:,2]>.9))[0]; c_={}; g_=np.array([c_.setdefault(tuple(np.round(X0[i],4)),len(c_)) for i in I_]); lo=-np.ones(len(R),int); lo[I_]=g_; e_=np.array(sorted({(min(lo[x],lo[y]),max(lo[x],lo[y])) for p in m.polygons if p.material_index==k_ for x,y in p.edge_keys if lo[x]>=0 and lo[y]>=0 and lo[x]!=lo[y]}))
    if len(e_)<30: continue
    n_=len(c_); w_=np.zeros((n_,WN.shape[1])); w_[g_]=WN[I_]; f_=np.zeros(n_); f_[g_]=pr[I_]; gr_=np.bincount(e_.ravel(),minlength=n_).clip(1)[:,None]
    for _ in range(VZ): z_=np.zeros_like(w_); np.add.at(z_,e_[:,0],w_[e_[:,1]]); np.add.at(z_,e_[:,1],w_[e_[:,0]]); w_+=f_[:,None]*.6*(z_/gr_-w_)
    # four bones a point, let go of little by little: the fifth's share is taken off all of them
    c5=-np.sort(-w_,axis=1)[:,4:5]; q4=np.maximum(w_-c5,0); q4/=q4.sum(1,keepdims=True).clip(1e-9); w_=np.where(f_[:,None]>0,w_*(1-np.minimum(f_*4,1)[:,None])+q4*np.minimum(f_*4,1)[:,None],w_)
    WN[I_]=w_[g_]
od=np.argsort(-WN,axis=1)[:,:4]; W4=np.zeros_like(WN); np.put_along_axis(W4,od,np.take_along_axis(WN,od,1),1); W4/=W4.sum(1,keepdims=True).clip(1e-9); muda=(np.abs(W4-W).max(1)>1e-4)&(W.sum(1)>.5)
# the new bones, in the skeleton that moves
for x in bpy.context.view_layer.objects: x.select_set(False)
arm.hide_set(False); arm.select_set(True); bpy.context.view_layer.objects.active=arm; bpy.ops.object.mode_set(mode='EDIT')
for l in REF:
    for x in X_.EXTRA: a_=arm.data.edit_bones[P+l+'Meio']; b=arm.data.edit_bones.new(P+l+x); b.head=a_.head; b.tail=a_.tail; b.roll=a_.roll; b.parent=a_.parent; b.use_deform=True
bpy.ops.object.mode_set(mode='OBJECT')
for l,q in REF.items():
    q['estica']=np.array(EST/esc)
    for k,x in enumerate(X_.EXTRA): q['off'+x]=np.linalg.inv(mw[:3,:3])@OFF[l][k]; q[x]=q['Meio']; o.vertex_groups.new(name=P+l+x)
arm['axila']=json.dumps({l:{k:v.tolist() for k,v in q.items()} for l,q in REF.items()}); gi={x.name:x for x in o.vertex_groups}
# the mesh as it stands with the arms down
M0=mist(W,D0); sem=W.sum(1)<=.5; M0[sem]=np.eye(4); XP=np.where(sem[:,None],R,X0); rl=(XP-mo[:3,3])@np.linalg.inv(mo[:3,:3]).T; m.use_auto_smooth=True; m.calc_normals_split(); N=np.empty(len(m.loops)*3); m.loops.foreach_get('normal',N); N=N.reshape(-1,3); lv=np.empty(len(m.loops),int); m.loops.foreach_get('vertex_index',lv)
B=np.linalg.inv(mo[:3,:3]); T=B@M0[:,:3,:3]@mo[:3,:3]; N=np.einsum('lij,lj->li',T[lv],N); N/=np.linalg.norm(N,axis=1,keepdims=True).clip(1e-9)
for i in np.nonzero(muda)[0]:
    i=int(i)
    for g in [x.group for x in m.vertices[i].groups]:
        if g in gn: o.vertex_groups[g].remove([i])
    for j in np.nonzero(W4[i]>1e-4)[0]: gi[nb[j]].add([i],float(W4[i,j]),'REPLACE')
if m.shape_keys: print('Q ATENCAO shape keys')
m.vertices.foreach_set('co',rl.ravel()); m.update(); m.normals_split_custom_set(N.tolist())
# two skeletons: 'mov' keeps the old rest and the actions; 'esqueleto' rests with the arms down and is the one that goes to the game
nome=arm.name; mov=arm.copy(); mov.data=arm.data.copy(); mov.name='mov'; sc.collection.objects.link(mov); mov.hide_render=True
for b in arm.pose.bones: b.matrix_basis.identity()
arm.animation_data.action=bpy.data.actions['parado']; sc.frame_set(60); arm.animation_data.action=None
for l,q in REF.items():
    r=X_.move(q,[am(n) for n in X_.nomes(l)])
    for x in X_.tipos(q): arm.pose.bones[P+l+x].matrix=Matrix((r[x]@np.array(arm.data.bones[P+l+x].matrix_local)).tolist())
bpy.context.view_layer.update(); arm.select_set(True); bpy.context.view_layer.objects.active=arm; bpy.ops.object.mode_set(mode='POSE'); bpy.ops.pose.armature_apply(selected=False); bpy.ops.object.mode_set(mode='OBJECT'); del arm['axila']
bpy.context.view_layer.update(); e=o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); Y=np.empty(len(e.vertices)*3); e.vertices.foreach_get('co',Y); Y=Y.reshape(-1,3)@mo[:3,:3].T+mo[:3,3]; print('Q parado mm',round(float(np.abs(Y-XP).max())*1000,3))
for x in(arm,mov): x.data.pose_position='POSE'
bpy.ops.wm.save_as_mainfile(filepath=saida); print('Q ossos',len(arm.data.bones),'mudou',int(muda.sum()),'ok')
