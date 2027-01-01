# The hand closed round what it holds (owner 2026-12-29: "the hand isn't holding it right"): each finger's joint closes until its
# own piece touches, so that the fingers go round it (they closed as one, and stopped as their first piece touched, nearly
# straight), and the thumb comes round the other side. Read by `come_bebe.py` after `cabine/mao.py`'s own way.
# A hand's closing is 16 numbers, degrees: three joints of each finger, then the thumb's (round the fingers' way, round the
# thing, its two last joints).
def garra(s,raio,longe=.052):
    return s.p('r_index1')*.5+s.p('r_hand')*.5+palma(s,'r_')*raio+u(s.p('r_index1')-s.p('r_hand'))*longe
ABERTA=[8,30,20]*4+[0,0,10,10]
if palma_dos_ossos('r_') is not None: PAL['r_']=np.linalg.inv(W0['r_hand'][:3,:3])@palma_dos_ossos('r_')   # (a hand with one finger's bones alone: its palm as at rest)
def fecha(s,q):
    f=u(s.p('r_index1')-s.p('r_hand')); eixo=np.cross(f,palma(s,'r_'))
    for i,d_ in enumerate(DEDOS):
        for j in range(3):
            n='r_%s%d'%(d_,j+1)
            if n in s.W and q[i*3+j]: s.gira(n,rot(eixo,math.radians(q[i*3+j])))
    polegar(s,f,eixo,q[12:])
def polegar(s,f,eixo,q):
    lado=u(np.cross(eixo,f)); a,b,c1,c2=q   # `lado`: along the palm's normal
    s.gira('r_thumb1',rot(f,math.radians(a))); s.gira('r_thumb1',rot(eixo,math.radians(b)))
    for n,c in (('r_thumb2',c1),('r_thumb3',c2)):
        if n not in s.W or not c: continue
        p=[k for k in nn if k.startswith('r_thumb')]; d=u(s.W[n][:3,3]-s.p('r_thumb1')) if n!='r_thumb1' else f
        e=np.cross(d,u(palma(s,'r_')*.5+f*.9)); 
        if np.linalg.norm(e)>1e-3: s.gira(n,rot(u(e),math.radians(c)))
dedos=fecha
V_O={n:np.nonzero((PW[:,nn.index(n)]>.45)&PELE)[0] for n in nn if n.startswith('r_') and any(d in n for d in DEDOS+('thumb',))}
def pele_de(s,v):
    b=np.nonzero(PW[v].max(0)>0)[0]; D=np.array([s.W[nn[i]]@Ri[i] for i in b]); return np.einsum('vb,bij,vj->vi',PW[v][:,b],D,X[v])[:,:3]
def copia(s):
    c=Corpo(); c.W={k:v.copy() for k,v in s.W.items()}; return c
def encaixa(faz,r,chato=0):
    s,R3,c=faz(r+.02,[0]*16); z=R3[:,2]
    def fora(P,c): d=P-c; d=d-np.outer(d@z,z); return np.linalg.norm(d,axis=1)-r
    # as near the palm as it goes: the palm and the fingers' first pieces, straight
    raio=r+.012; pm=pele_de(s,VE_['mao'])
    while raio<r+.045 and np.percentile(fora(pm,garra(s,raio)),6)<-.001: raio+=.001
    c=garra(s,raio); f=u(s.p('r_index1')-s.p('r_hand')); eixo=np.cross(f,palma(s,'r_')); q=[0.]*16
    for i,d_ in enumerate(DEDOS):
        for j,(lo,hi) in enumerate(((-12,55),(0,85),(0,60))):
            n='r_%s%d'%(d_,j+1)
            if n not in s.W or not len(V_O.get(n,())): continue
            base=copia(s); g_=lo
            for g in range(lo,hi+1,3):
                t=copia(base); t.gira(n,rot(eixo,math.radians(g)))
                if np.percentile(fora(pele_de(t,V_O[n]),c),6)<-.0015: break
                g_=g
            q[i*3+j]=float(g_); s.gira(n,rot(eixo,math.radians(g_)))
    # the thumb: its end on the thing, across from the fingers, by the first of them
    ind=(s.p('r_index2' if 'r_index2' in s.W else 'r_index1')-c)@z; pal=palma(s,'r_'); base=copia(s); melhor=None; pontas=[n for n in ('r_thumb3','r_thumb2','r_thumb1') if len(V_O.get(n,()))]
    for a in range(-75,76,15):
        for b in range(-45,46,15):
            for c1 in (0,20,40,60):
                t=copia(base); polegar(t,f,eixo,(a,b,c1,c1*.8)); P=pele_de(t,V_O[pontas[0]]); e=np.percentile(fora(P,c),6); m_=P.mean(0)-c; h=m_@z; m_=u(m_-z*h)
                resto=min([np.percentile(fora(pele_de(t,V_O[n]),c),6) for n in pontas[1:]]+[0]); nota=abs(e)*(1 if e>-.001 else 4)+4*max(0,-resto-.002)+.12*abs(h-ind)+.05*max(0,.55-m_@pal)+.00012*(abs(a)+abs(b))+.0001*c1
                if melhor is None or nota<melhor[0]: melhor=(nota,[a,b,c1,c1*.8],round(e*1000),round(h*1000))
    q[12:]=melhor[1]; print('Q',QUEM,'pega raio',round(raio,3),'dedos',[round(x) for x in q[:12]],'polegar',melhor[1:]); return raio,q
