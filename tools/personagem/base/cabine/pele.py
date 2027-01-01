# The cab's hand (`mao.py`) as each person's: their skin's colour, what's on their forearm (tattoos) and their sleeves.
#   blender -t 2 -b <player.blend> --python pele.py -- <pis> <old anim dir> <any dir> - <who> <prefix> <mao.npz> <textures' folder> <wx's folder> <out folder>
import sys,os
AQ_=os.path.dirname(os.path.abspath(__file__)); PX,MAO,TEX,TEXX,FORA_=sys.argv[-5:]; sys.argv=sys.argv[:-5]
__file__=AQ_+'/../fumar/fuma_todos.py'
exec(open(__file__,encoding='utf-8').read().split("sobe,desce,volta=XIXI; X_n")[0])
from mathutils.bvhtree import BVHTree; from mathutils import Vector
H=dict(np.load(MAO)); BR=[str(x) for x in H['BR']]; N=1024
def dds(p,ate=2048):
    b=open(p,'rb').read(); h,w=struct.unpack_from('<II',b,12); o=148
    while max(w,h)>ate: o+=((w+3)//4)*((h+3)//4)*8; w//=2; h//=2
    d=np.frombuffer(b,dtype=[('a','<u2'),('b','<u2'),('i','<u4')],count=w*h//16,offset=o); c=lambda v:np.stack([(v>>11)/31,((v>>5)&63)/63,(v&31)/31],1).astype(np.float32)
    A,B=c(d['a']),c(d['b']); q=(d['a']>d['b'])[:,None]; pal=np.stack([A,B,np.where(q,(2*A+B)/3,(A+B)/2),np.where(q,(A+2*B)/3,0)],1)
    k=(d['i'][:,None]>>(2*np.arange(16,dtype=np.uint32)))&3; x=pal[np.arange(len(d))[:,None],k]; return x.reshape(h//4,w//4,4,4,3).transpose(0,2,1,3,4).reshape(h,w,3)
lin=lambda c:np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4); srgb=lambda c:np.where(c<=.0031308,c*12.92,1.055*np.clip(c,1e-9,None)**(1/2.4)-.055)
def pega(im,uv):
    h,w=im.shape[:2]; x=(uv[:,0]%1)*w-.5; y=((1-uv[:,1])%1)*h-.5; x0,y0=np.floor(x).astype(int),np.floor(y).astype(int); fx,fy=(x-x0)[:,None],(y-y0)[:,None]; g=lambda a,b:im[a%h,b%w]
    return lin((g(y0,x0)*(1-fx)+g(y0,x0+1)*fx)*(1-fy)+(g(y0+1,x0)*(1-fx)+g(y0+1,x0+1)*fx)*fy)
def eixos(a,b,p): x=u(b-a); y=u(p-x*(p@x)); return a,np.linalg.norm(b-a),np.c_[x,y,np.cross(x,y)]
MIN={'f':eixos(H['j_r_forearm'],H['j_r_hand'],H['palma']),'a':eixos(H['j_r_arm'],H['j_r_forearm'],H['palma'])}
RJ=lambda n:(C@R[n])[:3,3]   # (their shape's own rest: arms out)
pp=(C@R['r_hand'])[:3,:3]@PAL['r_']; SEU={'f':eixos(RJ('r_forearm'),RJ('r_hand'),pp),'a':eixos(RJ('r_arm'),RJ('r_forearm'),pp)}
# their arm
ibr=[nn.index(n) for n in desc['r_arm']]; peso=PW[:,ibr].sum(1); X3=X[:,:3]; m.calc_loop_triangles(); uvs=np.array([a.uv[:] for a in m.uv_layers.active.data])
nome=lambda k:(m.materials[k].name if m.materials and m.materials[k] else '').split('.')[0]; NM=[nome(k) for k in range(max(1,len(m.materials)))]
TT=np.array([t_.vertices[:] for t_ in m.loop_triangles]); LL=np.array([t_.loops[:] for t_ in m.loop_triangles]); MT=np.array([t_.material_index for t_ in m.loop_triangles]); noB=peso[TT].min(1)>=.35
serve=np.array([not any(x in n.lower() for x in ('bico','nozzle','phone','celular')) for n in NM])[MT]; pele_=noB&serve&(np.isin(np.array(NM)[MT],['corpo','pele_braco']) if QUEM=='base' else True)
P0=TEX+'/'+PX+'_player.dds'; im0=dds(P0)
frente=PW[:,[nn.index(n) for n in ('r_forearm','r_arm')]].sum(1); cor0=pega(im0,uvs[LL].mean(1)); noAnte=noB&serve&(frente[TT].min(1)>.5)
MANGA=QUEM=='chapeu'   # his jacket is one with him
arv=np.nonzero(pele_)[0]; bvh=BVHTree.FromPolygons([Vector(v) for v in X3],[tuple(map(int,TT[k])) for k in arv])
# the new picture's points: where each is on the hand
UN,UVV,T_,L_,VP=H['UN'],H['UV'],H['T'],H['L'],H['P']; alvo=-np.ones((N,N),int); BA=np.zeros((N,N,3))
for k in range(len(T_)):
    q=np.c_[UN[L_[k],0]*N-.5,(1-UN[L_[k],1])*N-.5]; lo=np.maximum(np.floor(q.min(0)-1.5),0).astype(int); hi=np.minimum(np.ceil(q.max(0)+1.5),N-1).astype(int)
    if (hi<lo).any(): continue
    yy,xx=np.mgrid[lo[1]:hi[1]+1,lo[0]:hi[0]+1]; a,b,c=q; dt=(b[1]-c[1])*(a[0]-c[0])+(c[0]-b[0])*(a[1]-c[1])
    if abs(dt)<1e-9: continue
    w0=((b[1]-c[1])*(xx-c[0])+(c[0]-b[0])*(yy-c[1]))/dt; w1=((c[1]-a[1])*(xx-c[0])+(a[0]-c[0])*(yy-c[1]))/dt; w2=1-w0-w1; mn=np.minimum(np.minimum(w0,w1),w2)
    folga=1.3*np.linalg.norm(q-np.roll(q,1,0),axis=1).max()/abs(dt); velho=alvo[yy,xx]; ok=(mn>=0)|((mn>-folga)&(velho<0)); alvo[yy[ok],xx[ok]]=k; BA[yy[ok],xx[ok]]=np.stack([w0,w1,w2],-1)[ok]
Y_,X_=np.nonzero(alvo>=0); k=alvo[Y_,X_]; b=BA[Y_,X_]; b=b.clip(0,1); b/=b.sum(1,keepdims=True); Pt=np.einsum('nk,nkj->nj',b,VP[T_[k]]); Ut=np.einsum('nk,nkj->nj',b,UVV[L_[k]])
imx=dds(TEXX+'/wx_player.dds'); det=pega(imx,Ut); hw=H['W'][:,[BR.index(n) for n in BR if n not in('r_arm','r_forearm')]].sum(1); naMao=np.einsum('nk,nk->n',b,hw[T_[k]])
tomx=np.median(det[naMao>.9],0); det=det/tomx
ax,Lx,Rx_=MIN['f']; loc=(Pt-ax)@Rx_; tf=loc[:,0]/Lx; ang=np.arctan2(loc[:,2],loc[:,1]); aa,La,Ra=MIN['a']; la=(Pt-aa)@Ra; ta=la[:,0]/La; anga=np.arctan2(la[:,2],la[:,1])
sm_=lambda x:(lambda x:x*x*(3-2*x))(np.clip(x,0,1)); mist_=sm_((.99-tf)/.16)
ond=np.full((len(Pt),2),np.nan)
if not MANGA:
    for i in np.nonzero(mist_>0)[0]:
        seg,t,g=('f',tf[i],ang[i]) if tf[i]>=0 else ('a',max(.3,ta[i]),anga[i]); o_,L_s,R_=SEU[seg]; d=R_@np.array([0,math.cos(g),math.sin(g)]); c=o_+R_[:,0]*L_s*min(t,.985)
        h_=bvh.ray_cast(Vector(c+d*.16),Vector(-d),.17)
        if h_[0] is None: h_=bvh.find_nearest(Vector(c+d*.045))
        if h_[0] is None: continue
        q=arv[h_[2]]; A,B_,C_=X3[TT[q]]; v0,v1,v2=B_-A,C_-A,np.array(h_[0])-A; d00,d01,d11,d20,d21=v0@v0,v0@v1,v1@v1,v2@v0,v2@v1; dn=d00*d11-d01*d01
        if abs(dn)<1e-16: continue
        y=(d11*d20-d01*d21)/dn; z=(d00*d21-d01*d20)/dn; ond[i]=np.clip([1-y-z,y,z],0,1)@uvs[LL[q]]
maoF=arv[(PW[:,[nn.index(n) for n in desc['r_hand']]].sum(1)[TT[arv]].min(1)>.9)]; tem=~np.isnan(ond[:,0])
def bc1(px):
    h,w=px.shape[:2]; b=px.reshape(h//4,4,w//4,4,3).transpose(0,2,1,3,4).reshape(-1,16,3).astype(float); me=b.mean(1,keepdims=True); d=b-me; ax=np.ones((len(b),3)); cv=np.einsum('nki,nkj->nij',d,d)
    for _ in range(6): ax=np.einsum('nij,nj->ni',cv,ax)+1e-6; ax/=np.linalg.norm(ax,axis=1,keepdims=True)
    p=np.einsum('nki,ni->nk',d,ax); a=me[:,0]+ax*p.max(1)[:,None]*.94; c=me[:,0]+ax*p.min(1)[:,None]*.94; q=lambda v:(np.clip(np.round(v[:,0]/255*31),0,31).astype(int)<<11)|(np.clip(np.round(v[:,1]/255*63),0,63).astype(int)<<5)|np.clip(np.round(v[:,2]/255*31),0,31).astype(int)
    x,y=q(a),q(c); x,y=np.maximum(x,y),np.minimum(x,y); un=lambda v:np.stack([(v>>11)*255/31,((v>>5)&63)*255/63,(v&31)*255/31],1); A,Cc=un(x),un(y); pal=np.stack([A,Cc,(2*A+Cc)/3,(A+2*Cc)/3],1)
    k=((b[:,:,None]-pal[:,None])**2).sum(3).argmin(2); k[x==y]=0; bits=(k.astype(np.uint64)<<(2*np.arange(16,dtype=np.uint64))).sum(1).astype('<u4'); o=np.zeros(len(b),dtype=[('a','<u2'),('b','<u2'),('i','<u4')]); o['a'],o['b'],o['i']=x,y,bits; return o.tobytes()
for n in range(6 if QUEM=='base' else 1):
    suf='_%d'%n if n else ''; im=dds(TEX+'/'+PX+'_player'+suf+'.dds') if n else im0
    c=pega(im,uvs[LL[maoF]].mean(1)); lum=c.mean(1); c=c[(lum>np.percentile(lum,25))&(lum<np.percentile(lum,90))]; tom=np.median(c,0); cor=det*tom; seu=cor.copy(); seu[tem]=pega(im,ond[tem]); cor=cor+(seu-cor)*mist_[:,None]
    px=np.zeros((N,N,3))+srgb(tom); px[Y_,X_]=srgb(cor.clip(0,1)); px*=255; tex=b''; q=px; niv=0
    while q.shape[0]>=4: tex+=bc1(q); niv+=1; q=q.reshape(q.shape[0]//2,2,q.shape[0]//2,2,3).mean((1,3))
    cab=bytearray(148); cab[:4]=b'DDS '; struct.pack_into('<7I',cab,4,124,0x21007,N,N,N*N//2,0,niv); struct.pack_into('<I',cab,76,32); struct.pack_into('<I4s',cab,80,4,b'DX10'); struct.pack_into('<I',cab,108,0x401008); struct.pack_into('<5I',cab,128,72,3,0,1,0)
    open(FORA_+'/'+PX+'_pele'+suf+'.dds','wb').write(bytes(cab)+tex); print('Q',QUEM,'pele',n,'tom',[int(x*255) for x in srgb(tom)],'achados',round(float(tem.sum()/max(1,(mist_>0).sum())),3))
# the pieces: the hand and its wrist; long sleeves; the hoodie's; the rest of the bare arm
usa=[j for j in range(len(BR)) if H['W'][:,j].max()>.004]; ONDE={BR[j]:n for n,j in enumerate(usa)}
def grava(vs): # (pos, normal, uv, [(peso, osso)])
    out=b''; 
    for p,n,w,g in vs:
        g=sorted(g,reverse=True)[:4]; t4=sum(x for x,_ in g) or 1; p8=[int(round(x/t4*255)) for x,_ in g]+[0]*(4-len(g)); b8=[o for _,o in g]+[0]*(4-len(g)); p8[0]+=255-sum(p8); out+=struct.pack('<3f3b1x2f4B4B',*p,*[int(round(float(x)*127)) for x in n],w[0],1-w[1],*b8,*p8)
    return out
def nua(escolhe):
    idx={}; vs=[]; ix=[]
    for k in np.nonzero(escolhe)[0]:
        for i,l in zip(T_[k],L_[k]):
            c=(i,round(UN[l,0],5),round(UN[l,1],5))
            if c not in idx: idx[c]=len(vs); vs.append((VP[i],H['N'][i],UN[l],[(H['W'][i,j],ONDE[BR[j]]) for j in usa if H['W'][i,j]>.004]))
            ix.append(idx[c])
    return len(vs),grava(vs),ix
raio=lambda P,E:np.linalg.norm(((P-E[0])@E[2])[:,1:],axis=1)
def manga(escolhe):
    ks=np.nonzero(escolhe)[0]
    if not len(ks): return 0,b'',[]
    # as big round as the new arm needs, segment by segment
    vsk=np.unique(TT[ks]); new={}; cresce={}
    for seg in 'fa':
        o_,Ls,R_=SEU[seg]; l=(X3[vsk]-o_)@R_; tt=l[:,0]/Ls; dentro=(tt>.35)&(tt<.95); lm=(VP-MIN[seg][0])@MIN[seg][2]; tm=lm[:,0]/MIN[seg][1]; dm=(tm>.35)&(tm<.95)
        a=np.percentile(np.linalg.norm(l[dentro,1:],axis=1),50) if dentro.any() else .05; cresce[seg]=max(1.,(np.percentile(np.linalg.norm(lm[dm,1:],axis=1),90)+.006)/a) if dm.any() else cresce.get('f',1.)
    print('Q',QUEM,'manga cresce',{k:round(float(v),2) for k,v in cresce.items()}); fo=nn.index('r_forearm'); 
    for i in vsk:
        r={}
        for seg in 'fa':
            o_,Ls,R_=SEU[seg]; l=(X3[i]-o_)@R_; om,Lm,Rm=MIN[seg]; r[seg]=om+Rm@np.array([l[0]/Ls*Lm,l[1]*cresce[seg],l[2]*cresce[seg]])
        o_,Ls,R_=SEU['f']; t=((X3[i]-o_)@R_)[0]/Ls; w=float(sm_(np.array((t+.12)/.24))); new[i]=(r['a']*(1-w)+r['f']*w,w)
    nor={i:np.zeros(3) for i in vsk}; mesmo={}
    for i in vsk: mesmo.setdefault(tuple(np.round(X3[i]*20000).astype(int)),i)
    ch=lambda i:mesmo[tuple(np.round(X3[i]*20000).astype(int))]
    for k in ks:
        A,B_,C_=[new[i][0] for i in TT[k]]
        for i in TT[k]: nor[ch(i)]+=np.cross(B_-A,C_-A)
    idx={}; vs=[]; ix=[]
    for k in ks:
        for i,l in zip(TT[k],LL[k]):
            c=(i,round(uvs[l,0],5),round(uvs[l,1],5))
            if c not in idx: idx[c]=len(vs); p,w=new[i]; vs.append((p,u(nor[ch(i)]+1e-12),uvs[l],[(w,ONDE['r_forearm']),(1-w,ONDE['r_arm'])]))
            ix.append(idx[c])
    return len(vs),grava(vs),ix
tv=((VP-ax)@Rx_)[:,0]/Lx; punho=(tv[T_].max(1)>.80)|(hw[T_].max(1)>.6); NMT=np.array(NM)[MT]
if QUEM=='base': partes=[nua(punho),manga(noB&(NMT=='camisa')),manga(noB&np.isin(NMT,['moletom','moletom_detalhes'])),nua(~punho)]
elif MANGA: partes=[nua(punho),manga(noAnte&(cor0.max(1)<.12)),(0,b'',[]),(0,b'',[])]
else: partes=[nua(punho),(0,b'',[]),(0,b'',[]),nua(~punho)]
with open(FORA_+'/'+PX+'.bin','wb') as f:
    f.write(struct.pack('<4sII',b'BRA1',len(usa),4))
    for n_,vb,ixs in partes: assert n_<65536; f.write(struct.pack('<II',n_,len(ixs))+vb+struct.pack('<%dH'%len(ixs),*ixs)+(b'\0\0' if len(ixs)%2 else b''))
    f.write(struct.pack('<I',4))
    for q in range(4):
        M=H['mov%d'%q][:,usa+[len(BR)]]; g=np.concatenate([np.clip(np.round(M[:,:,:3,:3].reshape(len(M),-1,9)*16384),-32600,32600),np.clip(np.round(M[:,:,:3,3]*10000),-32600,32600)],2).astype('<i2'); f.write(struct.pack('<I',len(M))+g.tobytes())
print('Q feito',QUEM,[p[0] for p in partes],[len(p[2])//3 for p in partes])
