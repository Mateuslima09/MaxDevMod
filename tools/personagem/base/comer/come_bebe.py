# Eating and drinking on foot, for each person (owner 2026-12-29): the twelfth and thirteenth gestures, standing and walking, at a
# cigarette's pace (`../fumar`: a round of 180 frames, the hand up from the 70th to the 152nd), so that they're begun, walked
# with and stopped as smoking is. Put last in `gesture1/2` and `gwalk1/2/3`, straight in the game's .pma files.
#   blender -t 2 -b <player.blend> --python come_bebe.py -- <pis> <old anim dir> <new anim dir> <picture prefix or -> <who>
#   env ANIM: the game's own anim dir (walk, go, settle); TAB: where the tables of the thing in the hand go (<TAB>_eat.bin …)
import os
AQ_=os.path.dirname(os.path.abspath(__file__)).replace('\\','/'); FU=AQ_+'/../fumar'
__file__=FU+'/fuma_todos.py'; t_=open(__file__,encoding='utf-8').read().split('sobe,desce,volta=XIXI; X_n=')[0].replace('(2434,834)','(2496,1982)').replace('ft=u(mist(F0,f1,m)); pt=mist(P0_,pal1,m)','mo=m**.6; ft=u(mist(F0,f1,mo)); pt=mist(P0_,pal1,mo)'); assert 'mo=m**.6' in t_; exec(t_)   # (the hand turns a little before the arm: it never hangs)
# the grip of the cab's hand: where what's held is, the fingers closed on it
t_=open(AQ_+'/../cabine/mao.py',encoding='utf-8').read(); t_='def garra'+t_.split('def garra')[1].split('def pose(')[0]
# (some have few points of the palm's own: the hand's nearest to it, and the thing never deep in it nor far off it)
a_='    for i,d_ in enumerate(DEDOS):\n        if d_ not in VE_'; assert a_ in t_; exec(t_.replace(a_,'    raio=min(max(raio,r+.010),r+.022)\n'+a_))
exec(open(AQ_+'/pega.py',encoding='utf-8').read())
if len(VE_['mao'])<25: VE_['mao']=np.argsort(-pes_['mao']*PELE)[:25]
SOBE,DESCE,VOLTA=34,26,360; F_BAIXO,P_BAIXO=u(V(.62,-.72,.12)),V(.72,.6,-.05)
TIPOS=dict(eat=dict(r=.027,vira=30,alto=.040,cabeca=5.),drink=dict(r=.033,vira=42,alto=.066,cabeca=-14.))
def de_pe(t,b,cab_,raio,q,falta=0.):
    """`t` raised, `b` of the way to the mouth: the body, how the thing's turned there, where it is."""
    K=TIPOS[TIPO]; s=Corpo(); tl=K['vira']*sm((b-.4)/.6); s.gira('neck',rx(K['cabeca']*.5*b)); s.gira('head',rx(K['cabeca']*b))
    H=s.W['head']@np.linalg.inv(W0['head']); boca=(H@np.r_[BOCA,1])[:3]; m=sm(t); o_=s.p('r_arm'); R3=rx(-tl)[:3,:3]
    if R3[1,2]<0: R3=R3.T   # its top toward the face
    baixo=V(o_[0]+.07,min(o_[1]-.29,FR-.12),o_[2]-ABAIXO); alto=boca+V(-.003,-.010,.004)-R3@V(0,0,K['alto']); w=sm(b)
    A_=JEITO; alvo=mist(baixo,alto,w)+V(-.015,-.05,0)*math.sin(math.pi*w); giro=rot(V(0,0,1),math.radians(A_[0][0]*(1-w)+A_[1][0]*w))[:3,:3]
    braco(s,'r_',-1,alvo+falta,u(mist(A_[0][1],A_[1][1],w)),u(R3@giro@rot(P_BAIXO,math.radians(INCL))[:3,:3]@F_BAIXO),u(R3@giro@P_BAIXO),m,lambda s:garra(s,raio))
    if REF:
        axilas(s)
        if type(falta) is float and m>0: return de_pe(t,b,cab_,raio,q,(alvo-garra(s,raio))*m)
    f=sm(t/.35); dedos(s,[k*f for k in q]); return s,R3,garra(s,raio)
JEITO=None; INCL=0.; ABAIXO=.26
def pulso(s):   # how far the hand is bent from the forearm (degrees)
    a,h=s.p('r_hand')-s.p('r_forearm'),s.p('r_middle1' if 'r_middle1' in s.W else 'r_index1')-s.p('r_hand'); return math.degrees(math.acos(max(-1,min(1,u(a)@u(h)))))
def ajeita():
    # the hand in line with the arm (owner 2026-12-29: "too bent at the wrist, from the side"): the way round what's held it
    # takes it from, and where the elbow is, below and at the body's own side, with the least bend, down and at the mouth
    # (and how the hand's inclined on it, the same all along)
    global JEITO,INCL,ABAIXO
    r=TIPOS[TIPO]['r']+.018; q=ABERTA; achado=None
    for INCL,ABAIXO in [(i,h) for i in (-30,-22,-14,-6) for h in (.26,.20,.14)]:
        JEITO=[(0,u(V(-.45,.45,-.8))),(0,u(V(-.70,-.02,-.65)))]; soma=.12*abs(INCL)-60*(ABAIXO-.26); notas=[]; diz=[]
        for b in (0,1):
            melhor=None
            for g in range(-60,61,20):
                for a,z_ in [(a,z_) for a in (-50,-20,10,40) for z_ in (-1.1,-.6,-.2,.2)]:
                    c=u(V(-math.cos(math.radians(a)),math.sin(math.radians(a)),z_)); JEITO[b]=(g,c); s=de_pe(1,b,0,r,q)[0]; o_,e=s.p('r_arm'),s.p('r_forearm')
                    nota=pulso(s)+80*max(0,e[2]-(o_[2]-.13))+900*max(0,e[2]-o_[2])+400*max(0,e[0]-(o_[0]-.02))+.03*abs(a)
                    if melhor is None or nota<melhor[0]: melhor=(nota,g,c,pulso(s),round(o_[2]-e[2],2))
            JEITO[b]=melhor[1:3]; notas.append(melhor[0]); diz.append((round(melhor[3]),melhor[1],melhor[2].round(2).tolist(),melhor[4]))
        soma+=max(notas)+.35*sum(notas)
        if achado is None or soma<achado[0]: achado=(soma,INCL,ABAIXO,JEITO,diz)
    _,INCL,ABAIXO,JEITO,diz=achado; print('Q',QUEM,TIPO,'inclina',INCL,'abaixo',ABAIXO,'(pulso, giro, cotovelo, abaixo do ombro) baixo',diz[0],'boca',diz[1])
def prepara(tipo):
    global TIPO,PEGA,G_,fuma,ciclo,cigarro
    TIPO=tipo; ajeita(); r=TIPOS[tipo]['r']; PEGA=encaixa(lambda raio,q:de_pe(1,0,0,raio,list(q)),r,0); s,R3,_=de_pe(1,0,0,*PEGA)
    s,R3,_=de_pe(1,0,0,*PEGA); G_=np.linalg.inv(s.W['r_hand'][:3,:3])@R3
    fuma=lambda t,b=0.,sopro=0.,cabeca=0.,falta=0.:(lambda s:(s.W,s))(de_pe(t,b,0,*PEGA)[0])
    cigarro=lambda s:(lambda p,M:(p,M[:,2]))(*na_mao(s))
    if tipo=='eat': b_=lambda f:sm((f-70)/18) if f<96 else 1-.62*sm((f-96)/15) if f<113 else .38+.62*sm((f-113)/14) if f<135 else 1-sm((f-135)/17)
    else: b_=lambda f:sm((f-70)/26) if f<128 else 1-sm((f-128)/24)
    ciclo=lambda f:dict(b=b_(f),sopro=.18*math.sin(math.tau*f/90),cabeca=0.)
def na_mao(s):
    M=s.W['r_hand'][:3,:3]@G_; x=u(M[:,0]); z=u(M[:,2]-x*(M[:,2]@x)); return garra(s,PEGA[0]),np.c_[x,np.cross(z,x),z]
jogo=lambda v:[-v[0],v[2],v[1]]
def linha(s): p,M=na_mao(s); return struct.pack('<3h6b',*[round(float(x)*1000) for x in jogo(p)],*[round(float(x)*127) for x in jogo(M[:,2])+jogo(M[:,0])])
def parado(t,f):
    # standing, breathing as smoking's
    c=ciclo(f%CICLO); s=Corpo()
    for n,q in (('spine',.3),('spine1',.4),('spine2',.4)): s.gira(n,rx(-1.3*q*c['sopro']*(t>=1)))
    A=fuma(t,c['b'])[0]; I=np.linalg.inv(A['spine2']); S2=s.W['spine2'].copy()
    for n in set(desc['r_shoulder'])|set(desc['neck'])|{n for n in nn if n.startswith('r_') and not any(k in n for k in ('leg','foot','toe'))}: s.W[n]=S2@I@A[n]
    return s
ANDA=open(FU+'/fuma_andando.py',encoding='utf-8').read(); ANDA='from functools'+ANDA.split('from functools',1)[1]; a_,b_=ANDA.split("# the cigarette's places"); ANDA=a_+'if FOTO'+b_.split('if FOTO')[1]
ANDA=ANDA.replace("radius=.005,depth=.084","radius=TIPOS[TIPO]['r'],depth=.12 if TIPO=='drink' else .07").replace('cg.location=p+d*.017','cg.location=p').replace("'%s_%02d.jpg'%(FOTO,i)","'%s_%s_%02d.jpg'%(FOTO,TIPO,i)")
i_=ANDA.index('enumerate((('); f_=ANDA.index(')):',i_)+2; ANDA=ANDA[:i_]+'enumerate(FOTOS())'+ANDA[f_:]
def FOTOS():
    x=125 if TIPO=='drink' else 90
    return ((N_[SOBE+20],-40,8,1.25,1.2),(N_[SOBE+x],-40,6,1.45,.8),(N_[SOBE+x],-90,4,1.45,.8),(N_[SOBE+x],0,4,1.45,.8),(N_[12],-40,6,1.,1.6),(dois[8],-40,6,.95,2.),(dois[int(CYC*x/30)],-90,6,.95,2.),(para[16+30][16],-40,6,.95,2.))
ANDA0,GW_=os.environ['ANIM'],DE; TAB0=os.environ['TAB']; CONTA=dict(eat=(2496,1982,3824,640,8302),drink=(2528,2378,4352,832,11406))
for tipo in ('eat','drink'):
    prepara(tipo); c_=CONTA[tipo]
    b1,n1,k1,at1,ix1,F1=le(GW_+'/gesture1.pma'); b2,n2,k2,at2,ix2,F2=le(GW_+'/gesture2.pma'); assert (n1,n2)==c_[:2],(n1,n2)
    N_=[parado(f/SOBE,0) for f in range(SOBE)]+[parado(1,f) for f in range(VOLTA+2)]; V_=[parado(1-f/DESCE,0) for f in range(DESCE+1)]
    for q in (N_[0],): e=max((np.abs(q.W[n]-W0[n]).max(),n) for n in nn); assert e[0]<2e-3,e
    for nome,seq in (('de pe',N_),('volta',V_)):
        q=np.array([[s.W[n][:3,3] for n in nn] for s in seq]); d=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(d.argmax(),d.shape); print('Q',tipo,nome,'maior passo',round(d.max()*100,1),'cm em',nn[i[1]],'quadro',i[0])
    grava('gesture1.pma',b1,n1,k1,at1,ix1,F1,[V_[0].W]*2+[s.W for s in V_[1:]]+[V_[-1].W]*4); grava('gesture2.pma',b2,n2,k2,at2,ix2,F2,[s.W for s in N_])
    os.environ['ANIM'],os.environ['GW'],os.environ['TAB']=ANDA0,GW_,TAB0
    exec(ANDA.replace("('gwalk1.pma',um,3296),('gwalk2.pma',dois,448),('gwalk3.pma',tres,5198)","('gwalk1.pma',um,%d),('gwalk2.pma',dois,%d),('gwalk3.pma',tres,%d)"%c_[2:]))
    T_=[linha(s) for s in N_[:SOBE+CICLO+1]+um[:272]+dois+tres+um[272:]]; open('%s_%s.bin'%(TAB0,tipo),'wb').write(b''.join(T_)); print('Q',QUEM,tipo,'tabela',len(T_)); GW_=PARA
