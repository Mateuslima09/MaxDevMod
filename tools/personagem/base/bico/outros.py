# The other people hold the pump's nozzle where the dressed one does (owner 2026-12-27: their arm hung, the nozzle afloat):
# their `fuel` and a new `nzwalk`, the right hand carried to the nozzle of `hose_end.rs`, frame by frame.
#   blender --factory-startup -b --python outros.py -- <pis> <old anim dir> <new anim dir> <hose_end.rs>   env: COTOVELO, SOBE, FORA
import sys,os,re,struct,math,numpy as np
PIS,DE,PARA,RS=sys.argv[sys.argv.index('--')+1:][:4]; os.makedirs(PARA,exist_ok=True)
N=[(n,p,np.array([struct.unpack('>f',bytes.fromhex(x))[0] for x in re.findall(r'&([0-9a-f]{8})',m)]).reshape(4,4).T) for n,p,m in re.findall(r'Name:\s+"([^"]+)"\s+Parent:\s+"([^"]*)"\s+Matrix: \(([^)]*)\)',open(PIS,encoding='utf-8').read())]
nn=[x[0] for x in N]; pai={n:p for n,p,_ in N}; R={n:m for n,_,m in N}; LV={n:np.linalg.inv(R[p] if p else np.eye(4))@R[n] for n,p,_ in N}
def quat(m):
    s=np.linalg.norm(m,axis=1); a=m/s[:,None]; (xx,xy,xz),(yx,yy,yz),(zx,zy,zz)=a; t=xx+yy+zz
    if t>0: k=np.sqrt(t+1)*2; q=[k/4,(yz-zy)/k,(zx-xz)/k,(xy-yx)/k]
    elif xx>yy and xx>zz: k=np.sqrt(1+xx-yy-zz)*2; q=[(yz-zy)/k,k/4,(xy+yx)/k,(xz+zx)/k]
    elif yy>zz: k=np.sqrt(1+yy-xx-zz)*2; q=[(zx-xz)/k,(xy+yx)/k,k/4,(yz+zy)/k]
    else: k=np.sqrt(1+zz-xx-yy)*2; q=[(xy-yx)/k,(xz+zx)/k,(yz+zy)/k,k/4]
    q=np.array(q); return q/np.linalg.norm(q),s
def mat(v):
    w,x,y,z=v[4:8]; L=np.eye(4); L[:3,:3]=np.array([[1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y)],[2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x)],[2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)]])*v[11:14]; L[:3,3]=v[8:11]; return L
def corpo(F,ix):
    W={}
    for n in nn: W[n]=(W[pai[n]] if pai[n] else np.eye(4))@(mat(F[ix[n]]) if n in ix else LV[n])
    return W
def le(f):
    b=open(f,'rb').read(); n,k=struct.unpack_from('<II',b,4); at=struct.unpack_from('<iiiii',b,64); l=list(b[at[1]:at[1]+k]); return b,n,k,at,{nn[x]:i for i,x in enumerate(l)},np.frombuffer(b,'<f4',n*k*14,at[2]).reshape(n,k,14).copy()
def rot(x,w): x=x/np.linalg.norm(x); K=np.array([[0,-x[2],x[1]],[x[2],0,-x[0]],[-x[1],x[0],0]]); return np.eye(3)+math.sin(w)*K+(1-math.cos(w))*K@K
def leva(u,v): u=u/np.linalg.norm(u); v=v/np.linalg.norm(v); c=np.cross(u,v); s=np.linalg.norm(c); return np.eye(3) if s<1e-9 else rot(c,math.atan2(s,u@v))
def gira(W,ns,R_,p):
    T=np.eye(4); T[:3,:3]=R_; T[:3,3]=p-R_@p
    for n in ns: W[n]=T@W[n]
mao=[x for x in nn if x.startswith('r_') and any(t in x for t in('hand','thumb','index','ring'))]; ante=['r_forearm']+mao; todo=['r_arm']+ante
# the nozzle in the old grip (`abastecer.py`: ahead and a little down)
fb,fn,fk,fat,fix,FF=le(DE+'/fuel.pma'); W0=corpo(FF[0].astype(float),fix); h=W0['r_hand'][:3,3]; ahead=np.array([0,-.3,-1.])/math.hypot(.3,1); up=np.array([0,1.,-.3])/math.hypot(.3,1)
nos=np.linalg.norm(W0['r_index1'][:3,3]-h); P=np.eye(4); P[:3,0]=ahead; P[:3,1]=[-1,0,0]; P[:3,2]=up; P[:3,3]=h+ahead*nos*.62+np.array([-1.,0,0])*float(os.environ.get('FORA','.03'))-up*float(os.environ.get('SOBE','.035')); naMao=np.linalg.inv(W0['r_hand'])@P
# the fingers on it, as the old grip has them
dedos={x:np.linalg.inv(W0[pai[x]])@W0[x] for x in mao if x!='r_hand'}
t=open(RS).read(); num=lambda s:[float(x) for x in re.findall(r'-?\d+\.\d+',s)]
PAR=num(re.search(r'STANDING: \[f32; 6\] = \[(.*?)\];',t).group(1)); AN=[num(l) for l in re.search(r'const WALKING.*?= \[\n(.*?)\n\];',t,re.S).group(1).split('\n')]
def bico(l):
    """the nozzle on its own as the plugin puts it: its joint here, turned the way the hose leaves it"""
    g=math.atan2(l[3],l[5]); s,c=math.sin(g),math.cos(g); out=np.array([.8221*s,-.5694,.8221*c]); out/=np.linalg.norm(out)
    M=np.eye(4); M[:3,2]=-out; M[:3,1]=[-c,0,s]; M[:3,0]=np.cross(M[:3,1],M[:3,2]); M[:3,3]=np.array(l[:3])-M[:3,:3]@np.array([.0015,0,(225-324)*.0015]); return M
COT=np.array([float(x) for x in os.environ.get('COTOVELO','.45,-1,-.55').split(',')])*[1,1,-1]
def segura(W,l,ref):
    B=bico(l); H=B@np.linalg.inv(naMao); H[:3,:3]/=np.linalg.norm(H[:3,:3],axis=0); alvo=H[:3,3]
    if ref:   # the same turn of the arm in every frame: from the standing one, not from the swinging one
        for x in('r_arm','r_forearm'): p=W[pai[x]][:3,:3]@LV[x][:3,3]+W[pai[x]][:3,3]; W[x]=ref[x].copy(); W[x][:3,3]=p
    s=W['r_arm'][:3,3]; e=(W['r_arm']@np.r_[LV['r_forearm'][:3,3],1])[:3]; W['r_forearm'][:3,3]=e; W['r_hand']=W['r_forearm']@np.r_[np.c_[np.eye(3),LV['r_hand'][:3,3]],[[0,0,0,1]]]; m=W['r_hand'][:3,3]
    a1=np.linalg.norm(e-s); a2=np.linalg.norm(m-e); d=np.linalg.norm(alvo-s); assert d<a1+a2,('longe',d,a1+a2); u=(alvo-s)/d; x=(a1*a1-a2*a2+d*d)/(2*d); p=COT-u*(COT@u); p/=np.linalg.norm(p); e2=s+u*x+p*math.sqrt(a1*a1-x*x)
    gira(W,todo,leva(e-s,e2-s),s); gira(W,ante,leva(W['r_hand'][:3,3]-e2,alvo-e2),e2)
    W['r_hand']=H
    if ref is None:   # half the wrist's turn to the forearm
        q=np.linalg.inv(W['r_forearm'])@H; w=(alvo-e2)/np.linalg.norm(alvo-e2); D=H[:3,:3]@(W['r_forearm'][:3,:3]@MAO0).T; tw=math.atan2(np.array([D[2,1]-D[1,2],D[0,2]-D[2,0],D[1,0]-D[0,1]])@w,1+D.trace()); gira(W,['r_forearm'],rot(w,tw),e2); W['r_hand']=H
    for x in nn:
        if x in dedos: W[x]=W[pai[x]]@dedos[x]
    return d/(a1+a2),B
MAO0=(np.linalg.inv(W0['r_forearm'])@W0['r_hand'])[:3,:3]
W=corpo(FF[0].astype(float),fix); est,_=segura(W,PAR,None); ref={x:W[x].copy() for x in('r_arm','r_forearm')}
def grava(origem,saida,linhas):
    b,n,k,at,ix,F=le(DE+'/'+origem); lo,hi=np.array(struct.unpack_from('<3f',b,36)),np.array(struct.unpack_from('<3f',b,48)); mx=0; er=0; ant=None; salto=0
    # the hand and fingers a walk doesn't name (they're at rest in it) get their own channels
    lista=sorted({nn.index(x) for x in ix}|{nn.index(x) for x in todo}); K=len(lista); V=np.zeros((n,K,14),'<f4'); V[:,:,0]=1; ordem=list(b[at[1]:at[1]+k]); assert ordem==sorted(ordem) and at[0]==84 and len(b)==at[2]+n*k*56 and at[3]==len(b),(ordem,at,len(b)); novo={nn[x]:i for i,x in enumerate(lista)}
    for x,i in novo.items():
        if x in ix: V[:,i]=F[:,ix[x]]
        else: L=LV[x]; r,s=quat(L[:3,:3].T); V[:,i,4:8]=r; V[:,i,8:11]=L[:3,3]; V[:,i,11:14]=s
    F,ix,k=V,novo,K
    for q in range(n):
        W=corpo(F[q].astype(float),ix); f=q/(n-1)*len(linhas); i=int(f)%len(linhas); l=(np.array(linhas[i])+(np.array(linhas[(i+1)%len(linhas)])-linhas[i])*(f%1)).tolist()
        e_,B=segura(W,l,ref); mx=max(mx,e_)
        for x in todo:
            L=np.linalg.inv(W[pai[x]])@W[x]; r,s=quat(L[:3,:3].T); F[q,ix[x],4:8]=r; F[q,ix[x],8:11]=L[:3,3]; F[q,ix[x],11:14]=s
        Z=corpo(F[q].astype(float),ix); er=max(er,np.abs((Z['r_hand']@naMao)[:3,3]-B[:3,3]).max()); pp=np.array([Z[x][:3,3] for x in nn]); lo=np.minimum(lo,pp.min(0)); hi=np.maximum(hi,pp.max(0)); c=Z['r_forearm'][:3,3]; salto=max(salto,0 if ant is None else np.abs(c-ant).max()); ant=c
    o1=84+n*4; o2=o1+k; fim=o2+n*k*56; d=bytearray(b[:o1])+bytes(lista)+F.astype('<f4').tobytes(); struct.pack_into('<I',d,8,k); struct.pack_into('<iiiii',d,64,84,o1,o2,fim,fim+n*12); assert len(d)==fim; struct.pack_into('<10f',d,20,*((lo+hi)/2),np.linalg.norm(hi-lo)/2,*lo,*hi); open(PARA+'/'+saida,'wb').write(d)
    print('Q',saida,'quadros',n,'braco esticado',round(mx*100),'% erro da mao',round(er*1000,2),'mm; cotovelo passo',round(salto*100,1),'cm; ossos',at[1]*0+k)
grava('fuel.pma','fuel.pma',[PAR]); grava('walk.pma','nzwalk.pma',AN)
