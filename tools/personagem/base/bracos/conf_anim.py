import sys,os,numpy as np
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"; a=sys.argv; k=a.index('--'); sys.argv=a[:a.index('--python')+1]+[S+'ombro/anim_bracos.py']+a[k:]
exec(open(S+'ombro/anim_bracos.py').read().replace("if __name__=='__main__':","if 0:"))
b,n,_,at,l,F=le(DE+'/csettle.pma'); ix={vn[x]:i for i,x in enumerate(l)}; W,al=pronto(F[10].astype(float),ix); L=np.linalg.inv(W['l_arm'])@W['l_cotovelo']; r,s=quat(L[:3,:3].T); v=np.r_[0,0,0,0,r,L[:3,3],s]; print('Q csettle erro',np.abs(mat(v)-L).max(),'escalas',np.linalg.svd(L[:3,:3])[1],'braco',np.linalg.svd(W['l_arm'][:3,:3])[1],'escala pma',F[:, :,11:14].min(),F[:,:,11:14].max(), 'q norm',np.linalg.norm(F[10,ix['l_arm'],4:8])-1)
# jumps: the helpers' against the old bones' own, frame by frame (from the new files)
def wn(f):
    b,n,k,at,l,H=le(f); c={}; W=[None]*k; H=H.astype(float); w,x,y,z=np.moveaxis(H[:,:,4:8],2,0); R_=np.stack([1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y),2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x),2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)],-1).reshape(n,k,3,3)*H[:,:,None,11:14]
    for i,x in enumerate(nn):
        M=np.zeros((n,4,4)); M[:,3,3]=1; M[:,:3,:3]=R_[:,i]; M[:,:3,3]=H[:,i,8:11]; W[i]=M if not pai[x] else W[nn.index(pai[x])]@M
    return np.array(W)
for f in sorted(os.listdir(PARA)):
    W=wn(PARA+'/'+f); d=np.abs(np.diff(W[:,:,:3,3],axis=1)).max(2); r=np.linalg.norm(np.diff(W[:,:,:3,:3],axis=1),axis=(2,3)); iv=[nn.index(x) for x in vn]; ih=[nn.index(x) for x in novos]; ibr=[nn.index(l+x) for l in('l_','r_') for x in('arm','forearm','hand','shoulder')]; a=d[ih].max(0); c=d[ibr].max(0); ra=r[ih].max(0); rc=r[ibr].max(0); m=(a>.015)&(a>2.0*c); m2=(ra>.25)&(ra>2*rc); print('Q',f,'saltos so dos ossos novos:',int(m.sum()),'giros:',int(m2.sum()),'quadros',np.nonzero(m|m2)[0][:6].tolist(),'pior',round(float((a-c).max()*100),2),'cm')
