# Hair and beards grown on the owner's model itself (runs inside cabeca.py; uses its helpers)
XC=.004; N=2048; lerp=lambda a,b,t:a+(b-a)*t
def azim(p): return np.degrees(np.arctan2(np.abs(p[...,0]-XC*(p[...,1]<-.06)),-p[...,1]))
def d_cabelo(p):   # metres inside the hairline (negative = skin)
    z,y=p[...,2],p[...,1]; a=azim(p); fr=z-I(a,[0,14,26,38,48,55,61,66,70],[1.842,1.843,1.848,1.838,1.818,1.800,1.780,1.752,1.738])
    sob=z-(1.791-.010*np.clip(np.abs(y-.002)/.022,0,1)**2); tras=np.minimum(z-1.684,np.where(z<1.786,y-.027,1)); return np.where(y<-.020,fr,np.where(y<.025,sob,tras))
def d_labio(p):   # metres outside the lips
    ax=np.abs(p[...,0]-XC); z=p[...,2]; cima=I(ax,[0,.008,.020,.036,.043],[1.6985,1.6995,1.6978,1.6935,1.6905]); baixo=I(ax,[0,.015,.030,.043],[1.6795,1.6805,1.6850,1.6885]); return np.maximum(np.maximum(z-cima,baixo-z),(ax-.043))
QY=float(VN[(VN[:,2]>1.640)&(VN[:,2]<1.665)&(np.abs(VN[:,0]-XC)<.02),1].min()); print('X queixo',QY)
def d_barba(p,tipo):
    ax=np.abs(p[...,0]-XC); y,z=p[...,1],p[...,2]; a=azim(p); topo=I(a,[0,7,12,18,26,38,50,60,68,74,80],[1.7150,1.7145,1.7120,1.7065,1.7000,1.6965,1.7010,1.7130,1.7330,1.7560,1.7560]); base=I(a,[0,20,40,55,70,85],[1.612,1.616,1.630,1.643,1.660,1.676])
    d=np.minimum(topo-z,z-base); d=np.minimum(d,-.019-y); d=np.minimum(d,I(z,[1.650,1.692,1.737,1.765],[-.012,-.029,-.029,-.019])-y); r=np.hypot(p[...,0]-XC,y); d=np.minimum(d,np.where(z<1.650,(r-.088),1)); d=np.minimum(d,d_labio(p)-.0008)
    if tipo in ('cavanhaque','bigode'):   # moustache: full under the nose, thinning to a point past the corner of the mouth
        alto=I(ax,[0,.004,.012,.022,.032,.041,.049],[1.7125,1.7140,1.7128,1.7090,1.7035,1.6965,1.6890]); bx=I(ax,[0,.008,.020,.034,.041,.049],[1.6978,1.6985,1.6965,1.6915,1.6865,1.6840]); big=np.minimum(np.minimum(alto-z,z-bx)*1.25,.0455-ax); big=np.minimum(big,-.019-y)
        if tipo=='bigode': return big
        larg_=I(z,[1.612,1.622,1.636,1.652,1.668,1.680,1.692],[.016,.024,.0305,.0350,.0385,.0425,.0460]); quei=np.minimum(np.minimum(larg_-ax,z-1.622),1.697-z); quei=np.minimum(quei,QY+.034-y); quei=np.minimum(quei,d_labio(p)-.0012); quei=np.minimum(quei,-.019-y)
        falha=(np.hypot((ax-.0225)/.0118,(z-1.6770)/.0085)-1)*.0085; quei=np.minimum(quei,falha)   # bare skin on both sides of the tuft under the lip
        d=np.maximum(big,quei)
    return d
def carta(ce,polo,cima,amp):   # a round picture seen from inside the head; pixel -> skin point
    ce=np.array(ce); polo=np.array(polo,float); cima=np.array(cima,float); lado=np.cross(cima,polo); g=384
    def uv(p): d=np.asarray(p,float)-ce; r=np.linalg.norm(d,axis=-1); t=np.arccos(np.clip(d@polo/r,-1,1)); a=np.arctan2(d@lado,d@cima); return .5+t/amp*.5*np.sin(a),.5+t/amp*.5*np.cos(a)
    G=np.zeros((g,g,3)); G[:]=(0,0,9)
    for i in range(g):
        for j in range(g):
            a,b=(j+.5)/g*2-1,(i+.5)/g*2-1; t=math.hypot(a,b)*amp
            if t>amp: continue
            q=math.atan2(a,b); d=polo*math.cos(t)+(lado*math.sin(q)+cima*math.cos(q))*math.sin(t); h=bn.ray_cast(Vector(ce),Vector(d),.4)
            if h[0] is not None: G[i,j]=h[0]
    u=np.clip((np.arange(N)+.5)/N*g-.5,0,g-1.001); i0=u.astype(int); f=(u-i0)[:,None,None]; T=G[i0]*(1-f)+G[np.minimum(i0+1,g-1)]*f; f=(u-i0)[None,:,None]; T=T[:,i0]*(1-f)+T[:,np.minimum(i0+1,g-1)]*f
    return uv,T
def desenha(uvf,T,D,n,comp,dire,cor,borda,fundo,corf,semente,larg=1.0):   # short hairs drawn one by one over a faint shade
    rg=np.random.RandomState(semente); M=ss(D,-borda*.35,borda); M=np.where(T[...,2]<5,M,0); A=(M**1.3*fundo).astype(np.float32); C=np.ones((N,N,3),np.float32)*np.array(corf,np.float32)
    pr=np.nonzero((M>.03).ravel())[0]; k=pr[rg.randint(0,len(pr),n)]; k=k[rg.rand(n)<M.ravel()[k]**1.25]; p0=T.reshape(-1,3)[k]; m=len(k); d=dire(p0)+rg.normal(0,.27,(m,3)); d/=np.linalg.norm(d,axis=1,keepdims=True); L=comp(p0)*(.55+.7*rg.rand(m)); tom=(.55+.85*rg.rand(m)**1.3)[:,None]*np.array(cor); st=int(max(8,np.max(L)/.00012)); u0,v0=uvf(p0); u1,v1=uvf(p0+d*L[:,None]); cv=rg.normal(0,.12,m)
    px=np.hypot(u1-u0,v1-v0)*N; bom=px<90; ordem=np.argsort(rg.rand(m)); st=int(min(90,px[bom].max()+1))
    for s in range(st):
        t=s/np.maximum(px,1); v=bom&(t<=1); bx=(u0+(u1-u0)*t-(v1-v0)*cv*np.sin(t*3.1))*N; by=(v0+(v1-v0)*t+(u1-u0)*cv*np.sin(t*3.1))*N; al=.95*(1-t**2.2)
        x0=np.floor(bx-.5).astype(int); fx=bx-.5-x0; y0=np.clip(by.astype(int),0,N-1)
        for o,w in ((0,1-fx),(1,fx)):
            xi=np.clip(x0+o,0,N-1)[v]; a_=(al*np.clip(w*1.25*larg,0,1))[v]; yi=y0[v]; q=a_>A[yi,xi]; A[yi[q],xi[q]]=a_[q]; C[yi[q],xi[q]]=tom[v][q]
    return C,A
def folha(nome,fios_,larg,cor,semente,cheia):   # sheet of 8 locks, fine tapering hairs
    rg=np.random.RandomState(semente); W=2048;H=1024; A=np.zeros((H,W),np.float32); C=np.ones((H,W,3),np.float32)*np.array(cor,np.float32)*.8; cw=W//8; r=np.arange(H)
    for q in range(8):
        feixe=[(cw*(.16+.68*rg.rand()),rg.normal(0,cw*.10),.70+.30*rg.rand()) for _ in range(6)]
        for i in range(fios_):
            fe=feixe[rg.randint(6)]; x0=q*cw+cw*(.07+.86*rg.rand()); xf=lerp(x0+rg.normal(0,cw*.05),q*cw+fe[0]+fe[1]+rg.normal(0,cw*.06),.62); en=np.clip(fe[2]*(.62+.40*rg.rand()**.6),.3,.995); ini=.22*rg.rand() if cheia else .20*rg.rand(); am=rg.normal(0,cw*.018); ph=rg.rand()*6; t=r/H; x=np.clip(lerp(x0,xf,t**1.4)+am*np.sin(ph+t*5),q*cw+5,(q+1)*cw-6); w=larg*(.7+.6*rg.rand())*np.clip((en-t)/.40,.18,1); tom=np.array(cor)*(.62+.80*rg.rand()**1.2); v=(t>=ini)&(t<=en); so=.90+.14*np.clip(t*2.0,0,1)
            for o in range(-3,4):
                xi=np.round(x+o).astype(int); k=v&(np.abs(xi-x)<=w); A[r[k],xi[k]]=1; C[r[k],xi[k]]=tom*so[k][:,None]
    # colour spreads under the clear parts, so edges do not go dark when far
    m=A.copy(); C2=nb(C,m+1e-5,5); C=C*m[...,None]+C2*(1-m[...,None]); im=bpy.data.images.new(nome,W,H,alpha=True); d=np.ones((H,W,4),np.float32); d[...,:3]=C.clip(0,1); d[...,3]=A; im.pixels.foreach_set(d.ravel()); im.filepath_raw=R+'/pecas/'+nome+'.png'; im.file_format='PNG'; im.save(); return R+'/pecas/'+nome+'.png'
def png(n,C,A): im=bpy.data.images.new(n,N,N,alpha=True); d=np.ones((N,N,4),np.float32); d[...,:3]=C.clip(0,1); d[...,3]=A; im.pixels.foreach_set(d.ravel()); im.filepath_raw=R+'/pecas/'+n+'.png'; im.file_format='PNG'; im.save(); return R+'/pecas/'+n+'.png'
Q=VN[tn]; ar=np.linalg.norm(np.cross(Q[:,1]-Q[:,0],Q[:,2]-Q[:,0]),axis=1)
def semeia(n,dist,cond,rg):   # spread evenly, never on top of each other
    f=np.array([cond(Q[:,k]) for k in range(3)]+[cond(Q.mean(1))]).any(0); pr=ar*f; c=rg.choice(len(ar),n*30,p=pr/pr.sum()); u=rg.rand(n*30,2); u=np.where(u.sum(1,keepdims=True)>1,1-u,u); P_=Q[c,0]+(Q[c,1]-Q[c,0])*u[:,:1]+(Q[c,2]-Q[c,0])*u[:,1:]; P_=P_[cond(P_)]; s=np.zeros((0,3))
    for p in P_:
        if len(s)>=n: break
        if len(s)==0 or ((s-p)**2).sum(1).min()>dist*dist: s=np.vstack([s,p])
    return s
class Tufo:
    def __init__(s): s.co=[];s.fc=[];s.uv=[];s.nr=[]
    def poe(s,p,d,L,w,k,alto,rg,cola=True,tw=.12,ponta=.55):
        a,n=acha(p); d=np.array(d,float); d-=n*(d@n)*(1 if cola else .0); d/=np.linalg.norm(d); q=a.copy(); X=[a-n*.0010]; Nn=[n]
        for i in range(1,k+1):
            t=i/k; q=q+d*(L/k); b,m=acha(q); h=alto(t); sd_=(q-b)@m
            if cola: q=b+m*max(h,.0011); d=d-m*(d@m); d/=np.linalg.norm(d); X.append(q.copy()); q=b
            else:
                if sd_<h: q=b+m*h
                X.append(q.copy()); d=d+np.array([0,0,-.22/k]); d/=np.linalg.norm(d)
            Nn.append(m)
        o=len(s.co); tl=rg.randint(8); fl=rg.rand()<.5; g=rg.normal(0,tw)
        for i,x in enumerate(X):
            t=i/k; e=X[min(i+1,k)]-X[max(i-1,0)]; e/=np.linalg.norm(e); m=Nn[i]; c=np.cross(e,m); c/=np.linalg.norm(c)+1e-9; c=c+m*g; c/=np.linalg.norm(c); ww=w*lerp(1,ponta,t**1.5)
            for l in (-1,1): s.co.append(x+c*ww*l*.5-m*.0006*(i>0)); nn=m*.86+c*l*.30+np.array([0,0,.10])+e*.12; s.nr.append(nn/np.linalg.norm(nn))
        for i in range(k):
            z=o+i*2; s.fc.append((z,z+1,z+3,z+2)); l,r=tl/8+.003,(tl+1)/8-.003; l,r=(r,l) if fl else (l,r); s.uv.append([(l,i/k),(r,i/k),(r,(i+1)/k),(l,(i+1)/k)])
    def tudo(s): return s.co,s.fc,s.uv,s.nr
COR=(.285,.195,.135); ESC=(.190,.130,.092)
# ---------- hair
uvC,TC=carta((0,-.010,1.785),(0,0,1),(0,-1,0),2.80); DC=d_cabelo(TC); _r=np.random.RandomState(8).rand(160,160)-.5; _u=np.linspace(0,159,N); _r=np.stack([I(_u,np.arange(160),r) for r in _r]); _r=np.stack([I(_u,np.arange(160),c) for c in _r.T],1); DC=DC+.006*_r
def dir_rente(p): y,z=p[:,1],p[:,2]; t=ss(z,1.835,1.870)[:,None]; q=np.c_[np.sign(p[:,0])*.0+0*y,np.where(y<.05,.35,.05),-np.ones(len(p))]; c=np.c_[p[:,0]*2,np.where(y>.02,.8,-.8),-.2*np.ones(len(p))]; return q*(1-t)+c*t
grau=ss(TC[...,2],1.700,1.800)*.65+.35
C,A=desenha(uvC,TC,DC,330000,lambda p:np.full(len(p),.0024),dir_rente,ESC,.012,(.40*grau).astype(np.float32),(.215,.155,.118),4)
fz=fina(lambda c,q:d_cabelo(np.array(q))>-.012,lambda c,q:tuple(map(float,uvC(np.array(q)))),True,1,.0007); cria('cabelo_maquina1',*junta((fz,0)),[material('cabelo_maquina1',png('cabelo_maquina1',C,A),'BLEND')],True)
C,A=desenha(uvC,TC,DC,420000,lambda p:.0030+.0035*ss(p[:,2],1.74,1.82),dir_rente,(.235,.162,.114),.011,(np.clip(.35+.62*ss(TC[...,2],1.730,1.815),0,.97)).astype(np.float32),(.215,.148,.104),5,1.2)
rg=np.random.RandomState(21); H_=Tufo(); LAT=lambda p:1-ss(p[...,2],1.838,1.872)
topo=lambda P_:(d_cabelo(P_)>.0060)&(P_[...,2]>1.838); lado=lambda P_:(d_cabelo(P_)>.006)&(P_[...,2]<=1.852)&(P_[...,2]>1.783+.010*np.sin(P_[...,0]*70)*np.sin(P_[...,1]*90))
for p in sorted(semeia(780,.0042,lado,rg),key=lambda p:p[2]):   # sides and nape: short, close, growing longer upwards
    g_=float(ss(p[2],1.760,1.845)); bd=float(ss(d_cabelo(p),.004,.020)); H_.poe(p,(0+rg.normal(0,.13),(.50 if p[1]<.055 else .06)+rg.normal(0,.13),-1),(.0085+.0125*g_)*(.6+.4*bd)*(.85+.3*rg.rand()),.0105+.003*rg.rand(),2,lambda t,g_=g_,bd=bd:(.0010+.0032*g_*bd)*math.sin(min(1,.35+t)*2.0),rg,tw=.08)
for cam in (0,1):   # top: combed back and to one side, lifted at the front
    for p in sorted(semeia(330,.0060,topo,rg),key=lambda p:-p[1]):
        f=float(ss(-p[1],-.01,.10)); tr=float(ss(p[1],.035,.085)); bd=float(ss(p[2],1.838,1.868)); s_=.42+.35*f; d=np.array([s_*(1-tr)+p[0]*3*(1-f),.95-.25*f+0*tr,-.1-.7*tr])+rg.normal(0,.13,3); L=(.034+.018*f)*(.80+.35*rg.rand())*(1-.42*tr)*(.60+.40*bd); al=(.0050+.0095*f*bd+.0030*rg.rand())*(1-.45*tr)*(1 if cam else .62)*(.35+.65*bd)
        H_.poe(p,d,L,.0150+.005*rg.rand(),4,lambda t,al=al:al*(math.sin(min(1,t*1.5)*1.75)*(1-.45*t*t))+.0012,rg,tw=.16)
fz=fina(lambda c,q:d_cabelo(np.array(q))>-.012,lambda c,q:tuple(map(float,uvC(np.array(q)))),True,1,.0008); cria('cabelo',*junta((fz,0),(H_.tudo(),1)),[material('cabelo_base',png('cabelo_base',C,A),'BLEND'),material('cabelo_fio',folha('cabelo_fio',95,1.5,COR,7,True),'CLIP')],True)
# ---------- beards
uvB,TB=carta((XC,-.035,1.712),(0,-1,0),(0,0,1),2.35)
def dir_barba(p):
    ax=p[:,0]-XC; big=((p[:,2]>1.6965)&(np.abs(ax)<.043))[:,None]; b=np.c_[np.sign(ax)*(.35+.75*np.clip(np.abs(ax)/.02,0,1)),0*ax,-.75*np.ones(len(p))]; g=np.c_[-.10*np.sign(ax),.18*np.ones(len(p)),-np.ones(len(p))]; return np.where(big,b,g)
mancha=np.random.RandomState(3).rand(40,40); u=np.linspace(0,39,N); mancha=np.stack([I(u,np.arange(40),r) for r in mancha]); mancha=np.stack([I(u,np.arange(40),c) for c in mancha.T],1)
def pele_barba(nome,tipo,n,comp,fundo,corf,cor,bd,sem,larg):
    D=d_barba(TB,tipo)-(mancha-.5)*(.009 if tipo=='barba' else .0055); C,A=desenha(uvB,TB,D,n,lambda p:np.full(len(p),comp),dir_barba,cor,bd,(fundo*(.75+.5*mancha)).astype(np.float32),corf,sem,larg); fz=fina(lambda c,q:d_barba(np.array(q),tipo)>-.007,lambda c,q:tuple(map(float,uvB(np.array(q)))),True,1,.0007); return fz,material(nome,png(nome,C,A),'BLEND')
folB=folha('barba_fio',46,1.6,COR,9,False)
def barba(nome,tipo,pele,nf,comp,semente,dist=.0034):
    fz,m0=pele_barba(nome,tipo,*pele); ps=[(fz,0)]; ms=[m0]
    if nf:
        rg=np.random.RandomState(semente); T_=Tufo()
        for p in sorted(semeia(nf,dist,lambda P_:d_barba(P_,tipo)>.0022,rg),key=lambda p:p[2]):
            ax=p[0]-XC; bd=float(ss(d_barba(p,tipo),.001,.013)); a=float(azim(p)); big=p[2]>1.6965 and abs(ax)<.043
            ax_=abs(ax)
            if big:
                s_=np.sign(ax) if abs(ax)>.002 else rg.choice([-1,1]); d=np.array([s_*(.45+.85*min(1,abs(ax)/.02)),-.05,-.62])+rg.normal(0,.08,3); L=min(.0105*(.8+.4*rg.rand()),(p[2]-1.6915)/.52)
                if tipo!='barba': L=max(L,.0060)*(.75+.35*min(1,ax_/.03)); d=np.array([s_*(.35+1.05*min(1,ax_/.024)),-.05,-.80+.25*min(1,ax_/.03)])+rg.normal(0,.10,3)
                if L<(.0062 if tipo=='barba' else .0035): continue
                T_.poe(p,d,L,.0062,2,lambda t:.0010+.0016*math.sin(t*2.2),rg,tw=.10,ponta=.6)
            else:
                q=(1-ss(a,18,48))*(1-ss(p[2],1.655,1.676)); L=comp*(.50+.62*q)*(.40+.60*bd)*(.8+.4*rg.rand()); n_=acha(p)[1]; d=np.array([-.12*np.sign(ax)+rg.normal(0,.10),.12-.20*q+rg.normal(0,.10),-1]); d=d-n_*(d@n_)*(1-.55*q); d/=np.linalg.norm(d); d=d+n_*(.10+.16*q)*bd; T_.poe(p,d,L,.0085+.0025*rg.rand(),3 if q>.4 else 2,lambda t,bd=bd,q=q:.0010+.0022*bd*t,rg,cola=False,tw=.10,ponta=.45)
        ps.append((T_.tudo(),1)); ms.append(material(nome+'_fio',folB,'CLIP'))
    cria(nome,*junta(*ps),ms)
barba('barba_rala','barba',(130000,.0020,.09,(.245,.178,.136),ESC,.016,1,.8),0,0,1)
barba('barba_curta','barba',(300000,.0040,.30,(.215,.152,.112),(.225,.154,.108),.017,2,1.0),900,.0085,2)
barba('barba_cheia','barba',(380000,.0058,.60,(.195,.136,.098),(.225,.154,.108),.014,3,1.15),1150,.0175,3)
barba('cavanhaque','cavanhaque',(105000,.0048,.34,(.215,.152,.112),(.225,.154,.108),.0105,4,1.0),470,.0125,4,.0031)
barba('bigode','bigode',(36000,.0052,.30,(.215,.152,.112),(.225,.154,.108),.0095,5,1.0),170,.0100,5,.0030)
