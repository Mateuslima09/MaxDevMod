# The shop's clerk passing one thing over the scanner (owner 2026-12-30: "her scanning the objects at the till"): `scan.pma`,
# from standing to the first thing, one pass and back to standing (`LEAD`, `PASS`; the plugin goes round the pass), the woman's right hand where `shop_room.rs`'s `SCAN` has it (from her feet: to her right, up, ahead), the
# left one on the counter. The body's tools are smoking's (`../fumar/fuma_todos.py`).
#   blender -t 2 -b wm_player.blend --python passa.py -- <pis> <dir with her gesture1/2.pma> <out dir> <picture prefix or -> woman
#   env ANIM: her anim dir
import os,re
AQ_=os.path.dirname(os.path.abspath(__file__)).replace('\\','/'); __file__=AQ_+'/../fumar/fuma_todos.py'
t_=open(__file__,encoding='utf-8').read().split('sobe,desce,volta=XIXI; X_n=')[0].replace('(2434,834)','(b1n,b2n)')
import struct as st_,sys as sy_
D_=sy_.argv[sy_.argv.index('--')+2]; b1n,b2n=(st_.unpack_from('<I',open(D_+'/gesture%d.pma'%i,'rb').read(12),4)[0] for i in (1,2)); exec(t_)
SCAN=[[float(x) for x in l.split(',')] for l in re.findall(r'\[([-\d., ]+)\]',open(AQ_+'/../../../../crates/shared/src/shop_room.rs',encoding='utf-8').read().split('pub const SCAN')[1].split('= [',1)[1].split('];')[0])]; assert len(SCAN)==10
LEAD,PASS=(float(re.search(r'pub const %s: f32 = ([\d.]+);'%k,open(AQ_+'/../../../../crates/shared/src/shop_room.rs',encoding='utf-8').read())[1]) for k in ('LEAD','PASS'))
def mao(t):
    # (as `shop_room.rs`'s `scanning`: smooth through each key, still at both ends)
    k=max(i for i in range(9) if SCAN[i][0]<=t); l=SCAN[k+1][0]-SCAN[k][0]; q=(t-SCAN[k][0])/l; inc=lambda j,i:0. if j in (0,9) else (SCAN[j+1][i]-SCAN[j-1][i])/(SCAN[j+1][0]-SCAN[j-1][0])
    return [SCAN[k][i]*(2*q**3-3*q*q+1)+inc(k,i)*l*(q**3-2*q*q+q)+SCAN[k+1][i]*(3*q*q-2*q**3)+inc(k+1,i)*l*(q**3-q*q) for i in (1,2,3)]
pega=lambda l:lambda s:s.p(l+'hand')*.35+s.p(l+'middle1' if l+'middle1' in s.W else l+'index1')*.65+palma(s,l)*.038
FECHA=[k for k in nn if k.startswith('r_') and any(d in k for d in ('index','middle','ring','pinky'))]
ACIMA=.055   # (what it holds stands from under its palm)
g_=lambda r:math.hypot(r-.10,.03)   # (turned to her left either way: it brings that shoulder forward)
def passa(t,falta=0.):
    r,h,a=mao(t); s=Corpo(); [s.gira(n,rx(q)) for n,q in (('spine',6),('spine1',6),('spine2',5))]
    [s.gira(n,rot(V(0,0,1),math.radians(g_(r)*q))) for n,q in (('spine',14),('spine1',24),('spine2',24))]; [s.gira(n,rot(V(0,0,1),math.radians(-(r-.12)*q))) for n,q in (('neck',20),('head',20))]
    s.gira('neck',rx(8)); s.gira('head',rx(14)); alvo=V(-r,-a,h+ACIMA)
    if REF: axilas(s)
    braco(s,'r_',-1,alvo+falta,V(-.42,.30,-.90),u(V(.42,-.80,-.34)),u(V(.72,.30,-.42)),1,pega('r_')); braco(s,'l_',1,V(.33,-.20,1.09),V(.50,.35,-.90),u(V(-.35,-.92,-.10)),V(.0,.05,-1),1,pega('l_'))
    for k in FECHA: # half closed round the thing, about each joint's own across
        j=s.p(k); f=u(s.p('r_index1')-s.p('r_hand')); p=palma(s,'r_'); s.gira(k,rot(np.cross(f,p),math.radians(24)),j) if not k.endswith('4') else None
    return s
_,_,_,_,ixp,Fp=le(DE+'/idle.pma'); PARADA={n:C@m for n,m in corpo(Fp[0].astype(float),ixp).items()}
loc=lambda W:{n:(np.linalg.inv(W[pai[n]]) if pai[n] else np.eye(4))@W[n] for n in nn}
def entre(A,B,k):   # from one pose to the other, each joint about its own parent
    A,B=loc(A),loc(B); W={}
    def faz(n):
        if n in W: return W[n]
        a,sa=quat(A[n][:3,:3].T); b,sb=quat(B[n][:3,:3].T); b=-b if a@b<0 else b; g=math.acos(min(1,a@b)); q=a+(b-a)*k if g<1e-4 else (a*math.sin((1-k)*g)+b*math.sin(k*g))/math.sin(g); q=q/np.linalg.norm(q)
        M=np.eye(4); M[:3,:3]=CERTA(q)@np.diag(sa+(sb-sa)*k); M[:3,3]=A[n][:3,3]+(B[n][:3,3]-A[n][:3,3])*k; W[n]=(faz(pai[n]) if pai[n] else np.eye(4))@M; return W[n]
    [faz(n) for n in nn]; return W
def CERTA(q,_c=[None]):   # whichever way round `quat` has it
    f=lambda q,o,s:(lambda w,x,y,z:np.array([[1-2*(y*y+z*z),2*(x*y-s*w*z),2*(x*z+s*w*y)],[2*(x*y+s*w*z),1-2*(x*x+z*z),2*(y*z-s*w*x)],[2*(x*z-s*w*y),2*(y*z+s*w*x),1-2*(x*x+y*y)]]))(*(q if o==0 else (q[3],q[0],q[1],q[2])))
    if _c[0] is None: R_=rot(u(V(.3,.5,.8)),.7); t_=quat(R_.T)[0]; _c[0]=min(((o,s) for o in (0,1) for s in (1,-1)),key=lambda k:np.abs(f(t_,*k)-R_).max()); assert np.abs(f(t_,*_c[0])-R_).max()<1e-5
    return f(q,*_c[0])
N=int(round((LEAD+PASS+LEAD)*30))+1; meio=[i for i in range(N) if LEAD-1e-6<=i/30<=LEAD+PASS+1e-6]; ondes=lambda i:min(1,max(0,(i/30-LEAD)/PASS)); seq=[passa(ondes(i)) for i in range(N)]
class So:
    def __init__(s,W): s.W=W
    def p(s,n): return s.W[n][:3,3].copy()
sai=[So(s.W if i in meio else entre(PARADA,s.W,sm(i/30/LEAD if i/30<LEAD else (N-1-i)/30/LEAD))) for i,s in enumerate(seq)]; er=[np.linalg.norm(pega('r_')(s)-V(-mao(ondes(i))[0],-mao(ondes(i))[2],mao(ondes(i))[1]+ACIMA)) for i,s in enumerate(seq)]; el=[np.linalg.norm(pega('l_')(s)-V(.33,-.20,1.09)) for s in seq]; print('Q mao fora',[round(e*100,1) for e in er[::3]],round(max(er)*100,1),'cm, esquerda',round(max(el)*100,1))
seq=sai; q=np.array([[s.W[n][:3,3] for n in nn] for s in seq]); d=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(d.argmax(),d.shape); print('Q passos',[round(x*100,1) for x in d[:,nn.index('r_forearm')][30:112:2]],[round(x*100,1) for x in d[:,nn.index('r_hand')][30:112:2]]); print('Q maior passo',round(d.max()*100,1),'cm em',nn[i[1]],'quadro',i[0])
grava('scan.pma',b2,n2,k2,at2,ix2,F2,[s.W for s in seq])
# (only what's new of it)
b=open(PARA+'/scan.pma','rb').read(); k=k2; n=st_.unpack_from('<I',b,4)[0]; of=st_.unpack_from('<5i',b,64); d=bytearray(b[:84])+b[84:84+N*4]+b[of[1]:of[1]+k]+b[of[3]-N*k*56:of[3]]
st_.pack_into('<I',d,4,N); o1=84+N*4; fim=o1+k+N*k*56; st_.pack_into('<iiiii',d,64,84,o1,o1+k,fim,fim+N*12); st_.pack_into('<f',d,60,(N-1)/30); assert len(d)==fim; open(PARA+'/scan.pma','wb').write(d); print('Q scan',len(d))
if FOTO!='-':
    F_=open(AQ_+'/../fumar/fuma_todos.py',encoding='utf-8').read(); F_="if 1:\n"+F_.split("if FOTO!='-':\n")[1].split("    if os.environ.get('ROSTO')")[0]; exec(F_); cg.scale=(8,8,1.4)
    for i,(q,g,e,t) in enumerate(((0,-40,12,1.9),(12,-40,12,1.9),(36,-40,12,1.9),(47,-40,12,1.9),(64,-40,12,1.9),(78,-40,12,1.9),(108,-40,12,1.9),(36,0,8,1.1),(64,0,8,1.1),(64,60,10,1.4),(64,-90,4,1.1),(78,0,8,1.1))):
        m.vertices.foreach_set('co',pele(seq[q].W).ravel()); m.update(); x=mao(ondes(q)); cg.location=V(-x[0],-x[2],x[1]+.055); z=1.0 if t>1.5 else 1.3; g,e=math.radians(g),math.radians(e); c.data.ortho_scale=t; c.location=(CX+math.sin(g)*4*math.cos(e),D0-.05-math.cos(g)*4*math.cos(e),z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath='%s_%02d.jpg'%(FOTO,i); bpy.ops.render.render(write_still=True)
