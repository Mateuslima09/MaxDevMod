# The bare body with its arms up. The model was made with the arms down and fused to the trunk under the armpit: there is hardly any
# skin there, and raised it hung like a wing. The fold gets more points; its shape with the arms up is worked out (the rest as rigid as
# possible, the fold free to stretch), and each point's bones are chosen to go there. With the arms down nothing moves.
#   blender -b tudo.blend --python braco_nu.py -- <teste2: parado> <previa: gandar_previa> <out>
import bpy,sys,bmesh
import numpy as np
T,G,saida=sys.argv[-3:]; P="mixamorig:"
for f,a in ((T,'parado'),(G,'gandar_previa')):
    if a in bpy.data.actions: bpy.data.actions[a].name=a+'_velha'
    with bpy.data.libraries.load(f) as (s,d): d.actions=[a]
sc=bpy.context.scene; arm=bpy.data.objects['esqueleto']; o=bpy.data.objects['base']; m=o.data; ac=arm.animation_data.action if arm.animation_data else None
arm.animation_data_create(); arm.data.pose_position='POSE'; mw=np.array(arm.matrix_world); mi=np.linalg.inv(mw); mo=np.array(o.matrix_world); nb=[b.name for b in arm.data.bones]
def pose(a,q):
    arm.animation_data.action=bpy.data.actions[a]; sc.frame_set(q); bpy.context.view_layer.update()
    return np.array([mw@np.array(arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted())@mi for n in nb]),{n:mw[:3,:3]@np.array(arm.pose.bones[n].head)+mw[:3,3] for n in nb}
DA,HA=pose('parado',60); alvos=[('gandar_previa',900,1.),('gandar_previa',1120,1.),('gandar_previa',830,.5)]; DB=[pose(a,q) for a,q,_ in alvos]
pele=[i for i,x in enumerate(m.materials) if x.name in ('corpo','rosto') or x.name.startswith('pele_')]
def dados():
    co=np.empty(len(m.vertices)*3); m.vertices.foreach_get('co',co); co=co.reshape(-1,3); R=co@mo[:3,:3].T+mo[:3,3]; W=np.zeros((len(co),len(nb))); gn={g.index:nb.index(g.name) for g in o.vertex_groups if g.name in nb}
    for v in m.vertices:
        for g in v.groups:
            if g.group in gn: W[v.index,gn[g.group]]+=g.weight
    W/=W.sum(1,keepdims=True).clip(1e-9); return co,R,W
def poe(M,R): return np.einsum('vij,vj->vi',M[:,:3,:3],R)+M[:,:3,3]
def misto(W,D): return np.einsum('vb,bij->vij',W,D)
# 1. more points in the fold (the shape stays: the edges cut in the middle), the other normals kept
m.use_auto_smooth=True; m.calc_normals_split(); guarda={}; soma={}
for p in m.polygons:
    for l in p.loop_indices:
        L=m.loops[l]; n=np.array(L.normal)
        if p.material_index in pele: soma[L.vertex_index]=soma.get(L.vertex_index,0)+n
        else: guarda[(tuple(sorted(p.vertices)),L.vertex_index)]=n
soma={k:v/np.linalg.norm(v).clip(1e-9) for k,v in soma.items()}; nv0=len(m.vertices); pai={}
for volta in range(3):
    co,R,W=dados(); X=poe(misto(W,DA),R); b=bmesh.new(); b.from_mesh(m); b.verts.ensure_lookup_table(); es=[]
    for e in b.edges:
        if not e.link_faces or any(f.material_index not in pele for f in e.link_faces): continue
        a,c=e.verts[0].index,e.verts[1].index; q=(X[a]+X[c])/2
        if any(np.linalg.norm(q-HA[P+l+'Arm']-np.array([0,0,-.08]))<.12 for l in('Left','Right')) and np.linalg.norm(X[a]-X[c])>.013: es.append(e)
    antes=len(b.verts); par={}
    bmesh.ops.subdivide_edges(b,edges=es,cuts=1); b.verts.ensure_lookup_table(); b.verts.index_update()
    for v in b.verts[antes:]:
        viz=[e.other_vert(v).index for e in v.link_edges]; velhos=[x for x in viz if x<antes]; c=np.array(v.co); best=None
        for i in range(len(velhos)):
            for j in range(i):
                k=np.linalg.norm((np.array(b.verts[velhos[i]].co)+np.array(b.verts[velhos[j]].co))/2-c)
                if best is None or k<best[0]: best=(k,velhos[i],velhos[j])
        if best is None: continue
        n=soma.get(best[1],0)+soma.get(best[2],0); soma[v.index]=n/np.linalg.norm(n).clip(1e-9)
    bmesh.ops.triangulate(b,faces=[f for f in b.faces if len(f.verts)>3]); b.to_mesh(m); b.free(); m.update(); print('N volta',volta,'cortes',len(es),'pontos',len(m.vertices))
# 2. one node for each place of the skin
co,R,W=dados(); XA=poe(misto(W,DA),R); ids=sorted({v for p in m.polygons if p.material_index in pele for v in p.vertices}); ch={}; no={i:ch.setdefault(tuple(np.round(XA[i],4)),len(ch)) for i in ids}; n=len(ch)
rep=np.zeros(n,int); 
for i in ids: rep[no[i]]=i
A=XA[rep]; w=W[rep]; E=set(); nr=np.zeros((n,3))
for p in m.polygons:
    if p.material_index not in pele: continue
    q=[no[v] for v in p.vertices]; f=np.cross(A[q[1]]-A[q[0]],A[q[2]]-A[q[0]]); nr[q]+=f
    for i in range(len(q)):
        if q[i]!=q[i-1]: E.add((q[i-1],q[i])); E.add((q[i],q[i-1]))
nr/=np.linalg.norm(nr,axis=1,keepdims=True).clip(1e-12); E=np.array(sorted(E)); g=np.bincount(E[:,0],minlength=n).clip(1)
def media(x): return np.stack([np.bincount(E[:,0],weights=x[E[:,1],j],minlength=n) for j in range(x.shape[1])],1)/g[:,None]
MA=misto(w,DA); inv=np.linalg.inv(MA); r0=poe(inv,A); novo=w.copy(); relat=[]; AL=[poe(misto(w,D),r0) for D,_ in DB]
for l,s in (('Left',1),('Right',-1)):
    bb=[nb.index(k) for k in nb if k.startswith(P+l+'Arm') or k.startswith(P+l+'ForeArm') or k.startswith(P+l+'Hand')]; ish=nb.index(P+l+'Shoulder'); J=HA[P+l+'Arm']; C=HA[P+l+'ForeArm']; e=(C-J)/np.linalg.norm(C-J); t=(A-J)@e; d=np.linalg.norm(A-J-t[:,None]*e,axis=1); wa=w[:,bb].sum(1); lado=A[:,0]*s>0; dist=np.linalg.norm(A-J,axis=1)
    # the fold: what faces down between the arm and the trunk, and a little round it
    d0=((nr[:,2]<-.35)&lado&(t>.02)&(t<.15)&(dist<.17)&(A[:,2]>C[2]-.01)).astype(float)[:,None]
    for _ in range(3): d0=np.maximum(d0,media(d0)*1.05).clip(0,1)
    d0=d0[:,0]; livre=lado&(dist<.21)&((wa>.002)|(dist<.13))&~((t>.125)&(wa>.9)&(d0<.3)); F=np.nonzero(livre)[0]; ix=-np.ones(n,int); ix[F]=np.arange(len(F)); print('N',l,'livres',len(F),'dobra',int((d0[F]>.5).sum()))
    Es=E[livre[E[:,0]]]; mole=np.maximum(d0[Es[:,0]],d0[Es[:,1]]); comp=np.linalg.norm(A[Es[:,0]]-A[Es[:,1]],axis=1); pe=(1-.96*mole)
    # normal equations: rigid edges, and the fold smooth (its Laplacian small)
    K=np.zeros((len(F),len(F))); perto=np.unique(np.r_[F,Es[:,1]]); il=-np.ones(n,int); il[perto]=np.arange(len(perto)); fl=il[F]; bo=np.zeros((len(F),len(perto))); print('N equacoes',len(F),len(perto),flush=True)
    for (a,c),q in zip(Es,pe):
        K[ix[a],ix[a]]+=q
        if ix[c]>=0: K[ix[a],ix[c]]-=q
        else: bo[ix[a],il[c]]+=q
    Lu=np.zeros((len(F),len(perto))); Lu[np.arange(len(F)),fl]=1
    for a,c in Es: Lu[ix[a],il[c]]-=1/g[a]
    dl=(d0[F]*1.5+.02)[:,None]; Q=Lu.T@(Lu*dl); K2=K+Q[np.ix_(fl,fl)]; Ki=np.linalg.inv(K2); L0=Lu@A[perto]; EV=E[lado[E[:,0]]&(dist[E[:,0]]<.21)&livre[E[:,0]]]; eq=1-.96*np.maximum(d0[EV[:,0]],d0[EV[:,1]])
    alvo=[]
    for D,H in DB:
        q0=poe(misto(w,D),r0); p=q0.copy()
        pt=poe(misto(w,D),r0)
        for it in range(40):
            # each point's rotation from its edges
            S_=np.zeros((len(F),3,3)); np.add.at(S_,ix[EV[:,0]],np.einsum('ei,ej,e->eij',A[EV[:,0]]-A[EV[:,1]],p[EV[:,0]]-p[EV[:,1]],eq)); U,_,Vt=np.linalg.svd(S_); Ro=np.einsum('vji,vkj->vik',Vt,U); det=np.linalg.det(Ro); Vt[det<0,2]*=-1; Ro=np.einsum('vji,vkj->vik',Vt,U)
            Rt=np.tile(np.eye(3),(n,1,1)); Rt[F]=Ro
            Rm=np.where((ix[Es[:,1]]>=0)[:,None,None],(Rt[Es[:,0]]+Rt[Es[:,1]])/2,Rt[Es[:,0]]); rh=np.zeros((len(F),3)); np.add.at(rh,ix[Es[:,0]],np.einsum('eij,ej,e->ei',Rm,A[Es[:,0]]-A[Es[:,1]],pe))
            fixo=p[perto].copy(); fixo[fl]=0; rh+=bo@fixo-(Q[fl]@fixo); lp=np.einsum('vij,vj->vi',Ro,L0)*(1-d0[F])[:,None]; rh+=(Lu[:,fl].T@(lp*dl)); p[F]=Ki@rh
        AL[len(alvo)][F]=p[F]; alvo.append(p); relat.append((l,round(float(np.linalg.norm(p-q0,axis=1).max()),3)))
    # 3. the bones that take each point there: its trunk's, the shoulder's and its arm's, in shares, smooth from point to point
    Nn=w.copy(); Nn[:,bb]=0; Nn[:,ish]=0; z=Nn.sum(1); fal=z<.02; Nn[fal]=0; Nn[fal,nb.index(P+'Spine2')]=1; Nn/=Nn.sum(1,keepdims=True); Ar=np.zeros_like(w); Ar[:,nb.index(P+l+'Arm')]=1
    gr=np.array([(a/30,b/30) for a in range(31) for b in range(31-a)]); x=np.c_[wa,w[:,ish]].copy(); erro=np.zeros((len(F),len(gr)))
    tr=[poe_ for poe_ in range(0)]
    MT=misto(Nn[F],DA); MS=np.broadcast_to(DA[ish],MT.shape); MR=np.broadcast_to(DA[nb.index(P+l+'Arm')],MT.shape); ra=[]
    chato=np.zeros((len(F),len(gr)))
    for a_,b_ in gr: ra.append(poe(np.linalg.inv(MT*(1-a_-b_)+MS*b_+MR*a_),A[F]))
    for (D,H),p,(_,_,pp) in zip(DB,alvo,alvos):
        BT=misto(Nn[F],D); BS=np.broadcast_to(D[ish],BT.shape); BR=np.broadcast_to(D[nb.index(P+l+'Arm')],BT.shape)
        for k,(a_,b_) in enumerate(gr): erro[:,k]+=pp*((poe(BT*(1-a_-b_)+BS*b_+BR*a_,ra[k])-p[F])**2).sum(1)
    for (D,H) in [(DA,HA)]+DB:
        BT=misto(Nn[F],D); BS=np.broadcast_to(D[ish],BT.shape); BR=np.broadcast_to(D[nb.index(P+l+'Arm')],BT.shape)
        for k,(a_,b_) in enumerate(gr): chato[:,k]+=(.45-np.linalg.det((BT*(1-a_-b_)+BS*b_+BR*a_)[:,:3,:3])).clip(0)
    e0=np.sqrt(erro.min(1)/2.5)*1000; print('N',l,'livre: medio %.1f p90 %.1f pior %.1f'%(e0.mean(),np.percentile(e0,90),e0.max()))
    np.savez(saida+'_'+l+'.npz',F=F,A=A,w=w,alvos=np.array(alvo),DA=DA,DB=np.array([D for D,_ in DB]),E=E,d0=d0,nb=np.array(nb),J=J,erro=erro,gr=gr,wa=wa)
    erro+=chato*.05
    e1=np.sqrt(erro.min(1)/2.5)*1000; print('N',l,'sem achatar: medio %.1f p90 %.1f pior %.1f'%(e1.mean(),np.percentile(e1,90),e1.max()))
    x[F]=gr[erro.argmin(1)]
    for it in range(60):
        me=media(x)[F]; tot=erro+.004*(1+0*d0[F,None])*((gr[None]-me[:,None])**2).sum(2); x[F]=.5*x[F]+.5*gr[tot.argmin(1)]
    for _ in range(2): x[F]=.5*x[F]+.5*media(x)[F]
    k=erro[np.arange(len(F)),((gr[None]-x[F][:,None])**2).sum(2).argmin(1)]; print('N',l,'erro medio %.1f mm, pior %.1f'%(1000*np.sqrt(k/2.5).mean(),1000*np.sqrt(k/2.5).max()))
    novo[F]=Nn[F]*(1-x[F].sum(1,keepdims=True))+Ar[F]*x[F,:1]; novo[F,ish]+=x[F,1]
print('N alvo longe do antigo',relat); np.savez(saida+'.npz',alvo=AL[0],no=np.array([no.get(i,-1) for i in range(len(m.vertices))]))
ordem=np.argsort(-novo,axis=1)[:,:4]; f4=np.zeros_like(novo); np.put_along_axis(f4,ordem,np.take_along_axis(novo,ordem,1),1); f4/=f4.sum(1,keepdims=True); mud=np.abs(f4-w).max(1)>1e-3; M1=misto(f4,DA); rn=poe(np.linalg.inv(M1),A); rl=(rn-mo[:3,3])@np.linalg.inv(mo[:3,:3]).T
print('N parado saiu do lugar (mm)',round(1000*float(np.abs(poe(M1,rn)-A).max()),4))
gi={x.name:x for x in o.vertex_groups}; aj={}
for b_ in nb:
    if b_ not in gi: gi[b_]=o.vertex_groups.new(name=b_)
for i in ids:
    q=no[i]
    if not mud[q]: continue
    for x in list(m.vertices[i].groups): o.vertex_groups[x.group].remove([i])
    for j in np.nonzero(f4[q]>0)[0]: gi[nb[j]].add([i],float(f4[q,j]),'REPLACE')
    m.vertices[i].co=rl[q]; aj[i]=np.linalg.inv(M1[q][:3,:3])@MA[q][:3,:3]
NN=[(0,0,0)]*len(m.loops)
for p in m.polygons:
    p.use_smooth=True; ch_=tuple(sorted(p.vertices))
    for l in p.loop_indices:
        v=m.loops[l].vertex_index
        if p.material_index in pele:
            x=soma.get(v)
            if v in aj or x is None: x=np.linalg.inv(M1[no[v]][:3,:3])@nr[no[v]]; x=x/np.linalg.norm(x)
        else: x=guarda.get((ch_,v),(0,0,0))
        NN[l]=tuple(x)
m.update(); m.normals_split_custom_set(NN)
if ac: arm.animation_data.action=ac
sc.frame_set(1); bpy.ops.wm.save_as_mainfile(filepath=saida); print('N ok')
