# The base's helper bones, worked out from the others: with the arms down nothing changes; with them up the skin goes where a person's goes.
#   Braco: the upper arm's flesh, turned as the arm but about the body's own shoulder (the skeleton's joint is about 3 cm further in)
#   Meio: about that same place, half of the arm's swing; Axila: the armpit, midway between where the trunk and the arm would take it
#   Cotovelo: half of the elbow's bend. Everything in the armature's space; D = a bone's matrix now times its rest's inverse.
import numpy as np
P='mixamorig:'; inv=np.linalg.inv
PAI={'Axila':'Shoulder','Meio':'Shoulder','Braco':'Shoulder','Cotovelo':'Arm'}; TIPOS=list(PAI)
# Om1..3: as Meio, each drawn to its own side while the arm goes up (q['off'+n]); they give the raised shoulder its shape
EXTRA=('Om1','Om2','Om3'); PAI.update({x:'Shoulder' for x in EXTRA})
def tipos(q): return TIPOS+[x for x in EXTRA if 'off'+x in q]
def alto(q,D):
    # 0 with the arm down, 1 with it up
    u=puro(D[0]@inv(q['D0'][0]))@q['dirb']; v=puro(D[2]@inv(q['D0'][2]))@q['dirb']; c=np.clip(((1-(u@v)/np.linalg.norm(u)/np.linalg.norm(v))/2-.12)/.6,0,1); return c*c*(3-2*c)
def estica(q,D):
    # how far the arm's bone goes out along itself (the skeleton's upper arm is short: 22 cm)
    if 'estica' not in q: return np.zeros(3)
    v=puro(D[2]@inv(q['D0'][2]))@q['dirb']; return v/np.linalg.norm(v)*float(q['estica'])*alto(q,D)
def rot(u,v,parte):
    # part of the shortest turn from u to v
    u=u/np.linalg.norm(u); v=v/np.linalg.norm(v); e=np.cross(u,v); s=np.linalg.norm(e); g=np.arctan2(s,u@v)*parte
    if s<1e-9: return np.eye(3)
    e=e/s; K=np.array([[0,-e[2],e[1]],[e[2],0,-e[0]],[-e[1],e[0],0]]); return np.eye(3)+np.sin(g)*K+(1-np.cos(g))*K@K
def h(R,t): M=np.eye(4); M[:3,:3]=R; M[:3,3]=t; return M
def puro(M): u,_,v=np.linalg.svd(M[:3,:3]); return u@v
def ap(M,p): return M[:3,:3]@p+M[:3,3]
def referencia(D,j,ombro,axila,cot,dirb,dirf):
    """D: Spine1, Shoulder, Arm and ForeArm with the arms down; the shoulder joint, the body's own, the armpit, the elbow, two directions"""
    q=dict(D0=np.array(D),ombro=ombro,axila=axila,cot=cot,dirb=dirb,dirf=dirf); R0={}
    def base(Dt,Da,d,p):
        ur=inv(Da)[:3,:3]@d; ut=inv(Dt)[:3,:3]@d; R=puro(Dt)@rot(ur,ut,.5); r=(ap(inv(Dt),p)+ap(inv(Da),p))/2; return h(R,p-R@r),r
    t,s,a,f=D
    q['Axila'],q['rAxila']=base(t,a,dirb,axila); q['Meio'],q['rMeio']=base(t,a,dirb,ombro); q['Cotovelo'],q['rCotovelo']=base(a,f,dirf,cot); q['Braco']=np.array(a); q['rBraco']=ap(inv(a),ombro); return q
def move(q,D):
    """the four bones' D now"""
    Mt,Ms,Ma,Mf=[D[i]@inv(q['D0'][i]) for i in range(4)]; Rt,Ra,Rf=puro(Mt),puro(Ma),puro(Mf); o=ap(Ms,q['ombro']); r={}
    # a person's shoulder rises, and comes in a little, as the arm goes up
    u,v=Rt@q['dirb'],Ra@q['dirb']; c=np.clip(((1-(u@v)/np.linalg.norm(u)/np.linalg.norm(v))/2-.12)/.6,0,1); ob=o+Rt@q['sobe']*c*c*(3-2*c)*q['braco']; o=o+Rt@q['sobe']*c*c*(3-2*c)
    Mb=h(Ra,ob-Ra@q['ombro']); r['Braco']=Mb@q['Braco']; Rm=rot(Rt@q['dirb'],Ra@q['dirb'],.5)@Rt; r['Meio']=h(Rm,o-Rm@q['ombro'])@q['Meio']
    p=(ap(Mt,q['axila'])+ap(Mb,q['axila']))/2; r['Axila']=h(Rm,p-Rm@q['axila'])@q['Axila']
    Rc=rot(Ra@q['dirf'],Rf@q['dirf'],.5)@Ra; r['Cotovelo']=h(Rc,ap(Ma,q['cot'])-Rc@q['cot'])@q['Cotovelo']
    for x in EXTRA:
        if 'off'+x in q: r[x]=h(np.eye(3),Rt@q['off'+x]*alto(q,D))@r['Meio']
    return r
BASE=('Spine1','Shoulder','Arm','ForeArm')
def nomes(l): return [P+(x if x.startswith('Spine') else l+x) for x in BASE]
