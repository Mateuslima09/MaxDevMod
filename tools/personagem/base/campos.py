# Where each garment covers the body, on the rest pose (T): positive inside, in metres from the hem.
import numpy as np
st=lambda v,a,b:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
def pescoco(R,zf,zb,w):   # ring of the neck: front and back height, half width on the shoulder
    x,y,z=R[:,0],R[:,1],R[:,2]; t=np.clip((y+.05)/.13,0,1); zc=zf+(zb-zf)*t
    return np.where(np.abs(x)<.24,np.minimum(1,.022*np.logaddexp((zc-z)/.022,((np.abs(x)-w)*.8+(zc-z)*.6)/.022)-.010),1)
def campo(n,R):
    ax,y,z=np.abs(R[:,0]),R[:,1],R[:,2]
    if n in ('camiseta','comprida','cavada'):
        f=np.minimum(z-.900,{'camiseta':.375,'comprida':.596,'cavada':9}[n]-ax); f=np.where(ax>.24,np.where(n=='cavada',-1,f if 0 else np.minimum({'camiseta':.375,'comprida':.596,'cavada':0}[n]-ax,1)),f)
        nk=pescoco(R,*{'camiseta':(1.425,1.475,.075),'comprida':(1.430,1.478,.072),'cavada':(1.365,1.455,.088)}[n]); f=np.minimum(f,nk)
        if n=='cavada': f=np.minimum(f,(np.hypot(np.maximum(.205-ax,0)/.055,np.minimum(z-1.335,0)/.138)-1)*.065)
        return f
    top=.990-z; hem={'calca':.098,'bermuda':.515}[n]; return np.where(ax>.30,-1,np.minimum(top,z-hem))
def ruido(p,f,seed):
    q=[p[...,i]*f[i]+seed*7.13+50 for i in range(3)]; i0=[np.floor(c).astype(np.int64) for c in q]; u=[c-k for c,k in zip(q,i0)]; u=[t*t*(3-2*t) for t in u]
    def h(a,b,c):
        v=(a*73856093)^(b*19349663)^(c*83492791)^(seed*2654435761); v=(v^(v>>13))*1274126177; v&=0xffffffff; v=(v^(v>>16))&0xffff; return v/65535.
    r=0
    for a in (0,1):
        for b in (0,1):
            for c in (0,1): r=r+h(i0[0]+a,i0[1]+b,i0[2]+c)*(u[0] if a else 1-u[0])*(u[1] if b else 1-u[1])*(u[2] if c else 1-u[2])
    return r*2-1
def dobras(n,p):   # height of the folds (about 0..1) at rest-pose points: where cloth really bunches
    x,y,z=p[...,0],p[...,1],p[...,2]; ax=np.abs(x); sh=n in ('camiseta','comprida','cavada')
    w=np.stack([ruido(p,(9,9,9),21),ruido(p,(9,9,9),22),ruido(p,(9,9,9),23)],-1)*.022; q=p+w
    cr=lambda f,s:np.clip(1-np.abs(ruido(q,f,s))*2.1,0,1)**1.6
    h=0
    if sh:
        t=ax<.235
        dx,dz=ax-.212,z-1.300; r=np.hypot(dx,dz); a=np.arctan2(dz,-dx)+ruido(q,(14,14,14),31)*.25
        h=h+(np.clip(1-np.abs(np.sin(a*4.2+(y>0)*1.1))*1.35,0,1)**1.3)*np.exp(-(r/.080)**2)*st(r,.030,.065)*(.60 if n!='cavada' else .25)
        q=q+np.stack([0*x,0*x,.38*ax+.10*x],-1); h=h+t*cr((6,6,21),32)*st(z,.98,1.04)*(1-st(z,1.10,1.20))*(.12+.88*st(ax,.04,.13)); q=p+w
        h=h+t*cr((17,14,4),33)*(1-st(z,1.02,1.18))*.35
        s=ax
        if n=='camiseta': h=h+cr((26,10,10),34)*st(s,.24,.29)*(1-st(s,.34,.37))*.55
        if n=='comprida':
            h=h+cr((34,9,9),35)*np.exp(-((s-.425)/.060)**2)*1.0+cr((38,9,9),36)*st(s,.50,.58)*(1-st(s,.605,.618))*.85+cr((20,10,10),37)*st(s,.24,.30)*(1-st(s,.36,.40))*.45
    else:
        k=np.exp(-((z-.50)/.055)**2); h=h+cr((7,7,34),41)*k*(.5+.5*st(y,-.02,.05))*(n=='calca')
        dz=z-.845; r=np.hypot(ax,dz); a=np.arctan2(dz,ax)+ruido(q,(14,14,14),42)*.2; h=h+(np.clip(1-np.abs(np.sin(a*4.5))*1.3,0,1)**1.3)*np.exp(-(r/.10)**2)*st(r,.015,.05)*.9
        h=h+cr((8,8,26),43)*np.exp(-((z-.80)/.05)**2)*.45
        if n=='calca': h=h+cr((9,9,42),44)*(1-st(z,.20,.31))*st(z,.112,.135)*1.0+cr((9,9,20),45)*np.exp(-((z-.62)/.07)**2)*.35
        else: h=h+cr((9,9,20),46)*np.exp(-((z-.62)/.06)**2)*.5
    return h
def vinco(a,z,ax,s):   # the loose jeans' folds, 0..1: a = angle round the leg (0 the outer side, + the back), s = which leg
    q=np.stack([np.cos(a)*.075+s*.4,np.sin(a)*.075,z],-1); n1=ruido(q,(11,11,9),61); n2=ruido(q,(16,16,13),62); n3=ruido(q,(7,7,6),63)
    rolo=lambda t,f:np.exp(-((t-np.round(t))/f)**2)
    barra=rolo((z+.013*np.sin(a*1.0+s*.9)+.011*n1)/.040,.20)*st(z,.062,.085)*(1-st(z,.17,.27))*np.clip(.62+.75*n2,0,1)   # cloth piling up over the shoe
    joelho=rolo((z-.020*np.cos(a-.6*s)+.016*n1)/.052,.19)*st(z,.37,.43)*(1-st(z,.53,.60))*np.clip(.30+.45*np.sin(a)+.9*n2,0,1)*.80   # behind and beside the knee
    coxa=rolo((z-.42*ax+.012*n1)/.055,.20)*st(z,.66,.72)*(1-st(z,.84,.89))*np.clip(.42-.25*np.sin(a)+.8*n2,0,1)*st(ax,.02,.05)*.60   # from the crotch outwards
    longo=np.clip(1-np.abs(np.sin(a*1.5+1.3*n3+s*.5+z*2.2))*1.9,0,1)**1.5*st(z,.16,.30)*(1-st(z,.62,.74))*.40   # long, hanging down the leg
    return np.maximum(np.maximum(barra,joelho),np.maximum(coxa,longo))
