# The new arms into the game's animations (.pma) of the base only.
#   blender -b <scene with the 'mov' skeleton> --python anim_bracos.py -- <old .pis> <new .pis> <new .pmg> <old anim dir> <new anim dir> <part> <parts>
# The rest changed (arms down now): a bone an animation doesn't name would go to the new rest, so every old bone is written out, at the old rest.
import sys,os,re,struct,json,numpy as np,bpy
sys.path.insert(0,os.path.dirname(os.path.abspath(sys.argv[sys.argv.index('--python')+1]))); import osso_axila as X_
VP,NP,PMG,DE,PARA,PT,NPT=sys.argv[sys.argv.index('--')+1:][:7]; PT,NPT=int(PT),int(NPT)
def pis(f):
    r=[]
    for n,p,m in re.findall(r'Name:\s+"([^"]+)"\s+Parent:\s+"([^"]*)"\s+Matrix: \(([^)]*)\)',open(f,encoding='utf-8').read()): r.append((n,p,np.array([struct.unpack('>f',bytes.fromhex(x))[0] for x in re.findall(r'&([0-9a-f]{8})',m)]).reshape(4,4).T))
    return r
V,N=pis(VP),pis(NP); vn=[x[0] for x in V]; nn=[x[0] for x in N]; novos=[x for x in nn if x not in vn]; pai={n:p for n,p,_ in N}; RN={n:m for n,_,m in N}; R={n:m for n,_,m in V}; Ri={n:np.linalg.inv(m) for n,m in R.items()}
assert len(novos)==14 and not[x for x in vn if x not in nn],novos; assert all(pai[n]==p for n,p,_ in V); assert all(pai[x]==x[:2]+('arm' if 'cotovelo' in x else 'shoulder') for x in novos),[(x,pai[x]) for x in novos]
marca=open(PMG,'rb').read()[24:32]; arm=bpy.data.objects['mov']; G=np.diag([-1.,1,-1,1]); assert abs(np.linalg.norm(np.array(arm.matrix_world)[:3,0])-1)<1e-4,'scale'
REF={{'Left':'l','Right':'r'}[l]:{k:np.array(v) for k,v in q.items()} for l,q in json.loads(arm['axila']).items()}
for q in REF.values():
    for k,v in q.items(): q[k]=v if v.ndim==0 else G@v@G if v.shape[-2:]==(4,4) else G[:3,:3]@v
M0={l:{x:np.linalg.inv(M) for x,M in X_.move(q,list(q['D0'])).items()} for l,q in REF.items()}   # the helpers with the arms down
tipo={l+'_'+x.lower():(l,x) for l in 'lr' for x in X_.TIPOS+list(X_.EXTRA)}; assert set(tipo)==set(novos)
LV={n:np.linalg.inv(R[p] if p else np.eye(4))@R[n] for n,p,_ in V}
def quat(m):
    s=np.linalg.norm(m,axis=1); a=m/s[:,None]; (xx,xy,xz),(yx,yy,yz),(zx,zy,zz)=a; t=xx+yy+zz
    if t>0: k=np.sqrt(t+1)*2; q=[k/4,(yz-zy)/k,(zx-xz)/k,(xy-yx)/k]
    elif xx>yy and xx>zz: k=np.sqrt(1+xx-yy-zz)*2; q=[(yz-zy)/k,k/4,(xy+yx)/k,(xz+zx)/k]
    elif yy>zz: k=np.sqrt(1+yy-xx-zz)*2; q=[(zx-xz)/k,(xy+yx)/k,k/4,(yz+zy)/k]
    else: k=np.sqrt(1+zz-xx-yy)*2; q=[(xy-yx)/k,(xz+zx)/k,(yz+zy)/k,k/4]
    q=np.array(q); return q/np.linalg.norm(q),s
def mat(v):
    w,x,y,z=v[4:8]; L=np.eye(4); L[:3,:3]=np.array([[1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y)],[2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x)],[2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)]])*v[11:14]; L[:3,3]=v[8:11]; return L
def mundo(n,F,ix,W):
    if n not in W: W[n]=(mundo(pai[n],F,ix,W) if pai[n] else np.eye(4))@(mat(F[ix[n]]) if n in ix else LV[n])
    return W[n]
def bases(W): return {l:[W[n]@Ri[n] for n in('spine1',l+'_shoulder',l+'_arm',l+'_forearm')] for l in 'lr'}
def pronto(F,ix):
    """all the bones' places in one frame, the arms carried out and the helpers put"""
    W={}; [mundo(n,F,ix,W) for n in vn]; alt=0
    for l,D in bases(W).items():
        e=X_.estica(REF[l],D); alt=max(alt,float(X_.alto(REF[l],D)))
        if e.any():
            f=[n for n in vn if n==l+'_arm' or n.startswith(l+'_') and any(t in n for t in('forearm','hand','thumb','index','ring'))]
            for n in f: W[n]=W[n].copy(); W[n][:3,3]+=e
    for l,D in bases(W).items():
        r=X_.move(REF[l],D)
        for x,(l2,t) in tipo.items():
            if l2==l: W[x]=r[t]@M0[l][t]@RN[x]
    return W,alt
def le(f):
    b=open(f,'rb').read(); n,k=struct.unpack_from('<II',b,4); at=struct.unpack_from('<iiiii',b,64); return b,n,k,at,list(b[at[1]:at[1]+k]),np.frombuffer(b,'<f4',n*k*14,at[2]).reshape(n,k,14)
if __name__=='__main__':
    os.makedirs(PARA,exist_ok=True); fs=sorted([f for f in os.listdir(DE) if f.endswith('.pma')],key=lambda f:-os.path.getsize(DE+'/'+f))
    if PT==0:
        _,_,_,_,l,F=le(DE+'/idle.pma'); W,_=pronto(F[59].astype(float),{vn[b]:i for i,b in enumerate(l)}); e={x:float(np.abs(W[x]-RN[x]).max()) for x in nn}; print('Q parado = repouso novo: maior erro',round(max(e.values())*1000,3),'mm em',max(e,key=e.get))
    for f in fs[PT::NPT]:
        b,n,k,at,l,F=le(DE+'/'+f); ix={vn[x]:i for i,x in enumerate(l)}; K=len(nn); A=np.zeros((n,K,14),'<f4'); A[:,:,0]=1; alt=0; salto=0; ant=None; lo,hi=np.array(struct.unpack_from('<3f',b,36)),np.array(struct.unpack_from('<3f',b,48)); lo0,hi0=lo.copy(),hi.copy(); igual=0
        for q in range(n):
            W,a=pronto(F[q].astype(float),ix); alt=max(alt,a); P=np.array([W[x][:3,3] for x in nn]); lo=np.minimum(lo,P.min(0)); hi=np.maximum(hi,P.max(0))
            for j,x in enumerate(nn):
                if x in ix and not(x[2:]=='arm' and a>0): A[q,j]=F[q,ix[x]]; continue
                L=np.linalg.inv(W[pai[x]] if pai[x] else np.eye(4))@W[x]; r,s=quat(L[:3,:3].T); A[q,j,4:8]=r; A[q,j,8:11]=L[:3,3]; A[q,j,11:14]=s; assert np.abs(mat(A[q,j].astype(float))-L).max()<1e-4,(f,q,x)
            h=np.array([W[x][:3,3] for x in novos]); salto=max(salto,0 if ant is None else np.abs(h-ant).max()); ant=h
        o1=84+n*4; o2=o1+K; fim=o2+n*K*56; d=bytearray(b[:o1])+bytes(range(K))+A.astype('<f4').tobytes(); struct.pack_into('<I',d,8,K); d[12:20]=marca; struct.pack_into('<iiiii',d,64,84,o1,o2,fim,fim+n*12)
        if (lo<lo0-1e-6).any() or (hi>hi0+1e-6).any(): struct.pack_into('<10f',d,20,*((lo+hi)/2),np.linalg.norm(hi-lo)/2,*lo,*hi)
        assert len(d)==fim and at[0]==84 and len(b)==at[2]+n*k*56,(f,len(b),at)
        open(PARA+'/'+f,'wb').write(d); print('Q',f,'quadros',n,'ossos',k,'->',K,'braco no alto ate',round(alt,2),'maior passo (cm)',round(100*float(salto),2))
