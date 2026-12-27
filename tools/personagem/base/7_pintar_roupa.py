import bpy,sys,numpy as np
S,n=sys.argv[-2:]; sys.path.insert(0,S); from campos import campo,dobras,ruido,st,vinco
P=np.load(S+'/pos3.npy')[:,:,:3].astype(np.float64); N=2048; AO=np.load(S+'/pecas/%s_ao.npy'%n)[:,:,0].astype(float); NR=np.load(S+'/pecas/%s_nor.npy'%n).astype(float)
x,y,z=P[...,0],P[...,1],P[...,2]; ax=np.abs(x); f=campo(n,P.reshape(-1,3)).reshape(N,N); sh=n in ('camiseta','comprida','cavada'); back=y>.012
V,U=np.mgrid[0:N,0:N]; rg=np.random.RandomState(5); fino=rg.rand(N,N)
g=lambda v,c,w:np.exp(-((v-c)/w)**2)
tk=lambda per,w:(np.sin(2*np.pi*(w)/per)>-.25)   # stitches along a coordinate
# light from above on the folds
e=.0016; h0=dobras(n,P); lz=(dobras(n,P+np.array([0,0,e]))-h0)/e if True else 0; lx=(dobras(n,P+np.array([e,0,0]))-h0)/e*np.sign(x)
if n=='calca':   # the legs fall smooth: only a hint of the folds, and none of the creases of the cloth as it fell
    k_=.16+.30*st(z,.76,.86); h0=h0*k_; lz=lz*k_; lx=lx*k_
    def largo(a_,m_,r_):
        for e_ in (0,1):
            for q_ in range(2): a_,m_=[(np.cumsum(np.pad(v_,[(r_+1,r_) if i_==e_ else (0,0) for i_ in (0,1)],'edge'),e_)) for v_ in (a_,m_)]; a_,m_=[(np.take(v_,np.arange(2*r_+1,v_.shape[e_]),e_)-np.take(v_,np.arange(0,v_.shape[e_]-2*r_-1),e_))/(2*r_+1) for v_ in (a_,m_)]
        return a_/np.maximum(m_,1e-4)
    m_=(f>0).astype(float); AO=AO*.12+largo(AO*m_,m_,38)*.88
if n=='calca':   # the loose cut's own folds, lit from above and the front, darker in the hollows
    zc_=np.linspace(.09,.96,60); ok_=(f>0)&(ax<.30); cc_=np.array([[(np.percentile(v_[ok_&(np.abs(z-l_)<.012)],1)+np.percentile(v_[ok_&(np.abs(z-l_)<.012)],99))/2 for v_ in (y,ax)] for l_ in zc_]); ang=np.arctan2(y-np.interp(z,zc_,cc_[:,0]),ax-np.interp(z,zc_,cc_[:,1])); sg=np.sign(x)
    vk=vinco(ang,z,ax,sg); vz=(vinco(ang,z+.0025,ax,sg)-vinco(ang,z-.0025,ax,sg))/.005; va=(vinco(ang+.03,z,ax,sg)-vinco(ang-.03,z,ax,sg))/.0045
    luz=np.clip(vz*.0034+va*np.sin(ang)*.0018,-.24,.20)+.10*(vk-.35)
else: luz=0
arm=st(ax,.21,.27); up=lz*(1-arm)+lx*arm*.8; sombra=np.clip(-up*.0032,-.16,.20)+.10*(h0-.2)*0
C=np.empty((N,N,3)); 
def cor(c): C[:]=c
def mix(c,k): C[:]=C*(1-np.clip(k,0,1)[...,None])+np.array(c)*np.clip(k,0,1)[...,None]
big=ruido(P,(6,6,6),51); mid=ruido(P,(45,45,45),52)
malha=1+.035*(np.sin(U*np.pi*.95)*.5+np.sin(V*np.pi*.62+U*.4)*.5)+.05*(fino-.5)
DD=np.load(S+'/pecas/%s_dist.npy'%n).astype(float); d0,d1,d2=DD[...,0],DD[...,1],DD[...,2]
# the skin's small bumps don't bend the pattern of the cloth
ys=y.copy()
for sx,zc,ra in ((.100,1.250,.030),(-.100,1.250,.030),(0,1.07,.026)):
    r_=np.hypot(x-sx,z-zc); q_=(r_>ra)&(r_<ra*1.5)&(y<0)
    if q_.sum()>50:
        M_=np.stack([x[q_],z[q_],np.ones(q_.sum())],1); c_=np.linalg.lstsq(M_,y[q_],rcond=None)[0]; k_=(1-st(r_,ra*.8,ra*1.2))*(y<0); ys=ys+(c_[0]*x+c_[1]*z+c_[2]-ys)*k_
# middle of the leg at each height, for the side seams
if not sh:
    ok_=(f>0)&(ax<.30); zz_=np.linspace(.09,.96,60); cyx=[]
    for l_ in zz_:
        q_=ok_&(np.abs(z-l_)<.012); cyx.append(((np.percentile(y[q_],1)+np.percentile(y[q_],99))/2,(np.percentile(ax[q_],1)+np.percentile(ax[q_],99))/2) if q_.sum()>50 else (.03,.10))
    cyx=np.array(cyx); cyx=np.stack([np.convolve(np.pad(cyx[:,i],4,'edge'),np.ones(9)/9,'valid') for i in (0,1)],1); ly=np.interp(z,zz_,cyx[:,0]); lx=np.interp(z,zz_,cyx[:,1])
L=[]   # seams: (distance, width)
if n=='camiseta':
    cor((.115,.215,.285)); C*=(1+.05*big+.03*mid)[...,None]
    rib=np.minimum(d0,1)<.018; C[rib]*=(1-.10*(np.sin((x*np.cos(0)+0)*2*np.pi/.0032)>0))[rib][:,None]*np.where((ax<.2)&(z>1.2),.92,1)[rib][:,None]
    L=[(d0-.0185,.0009),(d1-.0190,.0006),(d1-.0215,.0006),(d2-.0190,.0006),(d2-.0215,.0006),(np.where(z>1.18,ax-.196-.10*np.clip(1.40-z,0,.2),1),.0009)]
elif n=='comprida':
    cor((.235,.250,.170)); C*=(1+.06*big+.04*mid)[...,None]
    cuff=d1<.045; w=np.arctan2(z-1.35,y-.09); C[cuff]*=(1-.16*(np.sin(w*70)>0))[cuff][:,None]
    rib=d0<.018; C[rib]*=.88
    L=[(d0-.0185,.0009),(d1-.0455,.0009),(d2-.0190,.0006),(d2-.0215,.0006),(np.where(z>1.18,ax-.196-.10*np.clip(1.40-z,0,.2),1),.0009)]
    pl=(ax<.016)&(z>1.285)&~back; C[pl]*=.93; L+=[(np.where((z>1.285)&~back,ax-.016,1),.0010),(np.where((ax<.016)&~back,z-1.285,1),.0010),(np.where((z>1.285)&~back,x-.0,1),.0006)]
    for zz in (1.300,1.340,1.380):
        r=np.hypot(x+.006,(z-zz)); mix((.09,.095,.07),st(-r,-.0068,-.0050)*(~back)); mix((.30,.31,.24),g(r,.0045,.0006)*(~back)*.7)
        for dx in (-.0011,.0011): mix((.03,.03,.03),st(-np.hypot(x+.006-dx,z-zz),-.0009,-.0004)*(~back))
elif n=='cavada':
    cor((.80,.80,.785)); C*=(1+.02*big)[...,None]; t_=st(ax,.10,.15); ys=np.where(y<.03,-np.sqrt(np.clip(1-(x/.18)**2,0,1))*.105*(1-t_)+ys*t_,ys); C*=(1-.075*(np.sin(np.where(ax<.2,np.arctan2(x,-(ys-.03))*.125,x)*2*np.pi/.0042)>.2))[...,None]
    L=[(d0-.0085,.0007),(d1-.0085,.0007),(d2-.0190,.0006),(d2-.0215,.0006)]; k=np.minimum(d0,d1)<.0085; C[k]*=.975
else:
    side=np.arctan2(y-.03,np.maximum(ax-.0,1e-6)); 
    if n=='calca':
        # denim: threads down the leg, a soft fade on the front of the thigh and on the knee
        r1,r2=[rg.rand(N,N) for _ in (0,1)]; fio=sum(np.roll(r1,k_,0) for k_ in range(-7,8))/15; tr_=sum(np.roll(r2,k_,1) for k_ in range(-4,5))/9
        cor((.112,.172,.262)); C*=(1+.05*big+.85*(fio-.5)+.40*(tr_-.5)+.12*(fino-.5))[...,None]
        fr_=np.clip(-NR[...,1],0,1)**1.5; meio=g(ax,lx,.050); alto=st(z,.50,.60)*(1-st(z,.74,.86))
        fade=(alto*.62+g(z,.47,.085)*.62+st(z,.10,.40)*(1-st(z,.40,.50))*.22)*fr_*meio*(1+.12*big)+np.clip(NR[...,1],0,1)*(g(z,.78,.09)*.38+g(z,.40,.16)*.14); mix((.34,.43,.53),fade*(.80+1.2*(fio-.5)))
        for k in range(4): mix((.36,.45,.56),g(z,.835-.020*k-.30*ax*(1 if k%2 else .8)+.004*big,.0035)*st(ax,.04,.07)*(1-st(ax,.12,.16))*(~back)*.16)
        C*=(1+.16*g(d2,.0015,.0022)-.10*g(d2,.0165,.0030))[...,None]
        linha=(.62,.40,.16)
    else:
        cor((.42,.355,.255)); C*=(1+.05*big+.05*mid+.09*(fino-.5))[...,None]; C*=(1-.05*((U+V)%4<2))[...,None]; linha=(.52,.45,.34)
    cos=z>.951; C[cos]*=.94
    L=[(z-.951,.0011),(d2-(.024 if n=='bermuda' else .0135),.0007)]
    # outer and inner seams, fly, pockets
    ls=np.abs(y-ly)+np.where(ax>lx+.012,0,1); L.append((np.where(z<.951,ls,1),.0012)); fly=np.where((~back)&(z>.862)&(z<.951),x,1); L.append((fly,.0012))
    pt=[]; pt+= [z-.951, ls-.0045]
    bolso=np.where((~back)&(z<.951)&(z>.875)&(ax>.055),np.hypot((ax-.165)/1.0,(z-.965)/1.0)-.088,1); L.append((bolso,.0016)); costura=[np.where(z<.951,z-.955+.006,1)+0*z, np.where(np.abs(bolso)<.2,bolso+.0050,1),np.where(z<.95,ls-.0050,1),np.where((~back)&(z>.868)&(z<.951)&(x>0),np.where(z>.885,x-.030,np.hypot(x-0,(z-.885)*1.6)-.030),1),np.where(z>.951,z-.985,1)]
    if n=='calca':
        dx=np.abs(ax-.082); top=.905; bt=.770+dx*.35*(-1)+.0*z; dq=np.maximum(np.maximum(dx-.050,z-top),(.785+(.050-dx)*-.30)-z); dq=np.where(back&(ax>.01),dq,1); L.append((dq,.0014)); costura+=[np.where(np.abs(dq)<.1,dq+.0045,1),np.where(back&(np.abs(dq)<.1)&(dq<0),z-top+.017,1),np.where(back&(z<.951),z-.925+.12*ax,1),np.where(back&(z>.85)&(z<.951),ax-.0,1)]
        costura.append(d2-.0125)
        r=np.hypot(x+.0,z-.9695); mix((.50,.40,.24),st(-r,-.0085,-.0068)*(~back)); mix((.75,.64,.42),g(r,.005,.0011)*(~back)*.8)
    else:
        # cargo pocket: measured round the leg, along its own axis, centred on the side seam
        m_=(zz_>.56)&(zz_<.80); py=np.polyval(np.polyfit(zz_[m_],cyx[m_,0],1),z); px=np.polyval(np.polyfit(zz_[m_],cyx[m_,1],1),z); ang_=np.arctan2(y-py,ax-px); q=np.abs(ang_)*.085; print('V eixo',np.polyfit(zz_[m_],cyx[m_,0],1),np.polyfit(zz_[m_],cyx[m_,1],1))
        dq=np.maximum(np.maximum(q-.062,z-.735),.600-z); dq=np.where(ax>.10,dq,1); L.append((dq,.0014)); ab=np.maximum(np.maximum(q-.064,z-.742),.700-z); ab=np.where(ax>.10,ab,1); C[ab<0]*=1.03; L.append((ab,.0018)); costura+=[np.where(np.abs(dq)<.1,dq+.0045,1),np.where(np.abs(ab)<.1,ab+.0045,1),d2-.0225]
        mix((.20,.17,.12),st(-np.hypot(q,z-.712),-.0062,-.0048)*(ax>.10))
        for s_ in (-1,1): mix((.75,.72,.65),g(x-.012*s_-.10*s_*(.93-z),0,.0022)*(z>.905)*(z<.951)*(~back))
    # belt loops
    for a0 in (.055,.125): lp=(z>.950)&(z<.989)&(np.abs(ax-a0)<.0055); C[lp]*=1.10; L+= [(np.where((z>.950),np.abs(ax-a0)-.0055,1),.0009)]
    for c in costura: mix(linha,g(c,0,.00085)*(np.sin((x+y*1.3+z*1.1)*2*np.pi/.0042)>-.35)*.85)
for d,w in L: C*=(1-(.13 if n=='cavada' else .20 if sh else .30)*g(d,0,w)-(.03 if sh else .07)*g(d,0,w*3.5))[...,None]
if sh:   # double stitch on the hems
    for d,w in []: mix(np.clip(np.array(C.reshape(-1,3).mean(0))*1.25,0,1),g(d,.0011,.0006)*(np.sin((x+y+z)*2*np.pi/.003)>0)*.35)
if sh: k_=1-st(np.minimum(d1,d2),.018,.036); AO=AO*(1-k_)+np.maximum(AO,.88)*k_   # no dark blotches of what is under the hem
s=np.clip(AO,0,1)**.9; C*=(.52+.48*s)[...,None]*(1-sombra+luz)[...,None]*malha[...,None]
C=np.clip(C,0,1); i=bpy.data.images.new(n,N,N); d=np.ones((N,N,4),np.float32); d[...,:3]=C; i.pixels.foreach_set(d.ravel()); i.filepath_raw=S+'/pecas/'+n+'.png'; i.file_format='PNG'; i.save(); print('V pintou',n)
