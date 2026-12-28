# senta.py -- <prefix> <mats> t:angle:elev:size:dz ...   (t 0 standing before the chair .. 1 seated)
import sys,os,math; S0="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/"; sys.path[:0]=[S0+'cadeira']
src=open(S0+'base/ombro/ve4.py').read(); a_=sys.argv[sys.argv.index('--')+1:]; sys.argv=sys.argv[:sys.argv.index('--')+1]+[a_[0],a_[1],'0']+a_[2:]
exec(src.split('for i,s in enumerate(a[3:]):')[0])
import cadeira; from mathutils import Vector,Quaternion
O=cadeira.faz(1.0); mw=arm.matrix_world.copy(); mi=mw.inverted(); up=bpy.context.view_layer.update
do_arquivo.pose('idle',30); BASE={b.name:b.matrix.copy() for b in arm.pose.bones}; ORD=[b.name for b in arm.data.bones]  # parents first
hd=lambda n:(mw@arm.pose.bones[P+n].matrix).translation.copy()
def gira(n,q,em=None):
    b=arm.pose.bones[P+n]; M=mw@b.matrix; h=em or M.translation; b.matrix=mi@(Matrix.Translation(h)@q.to_matrix().to_4x4()@Matrix.Translation(-h)@M); up()
def aponta(n,filho,alvo): gira(n,(hd(filho)-hd(n)).rotation_difference(alvo-hd(n)))
def ik(a,b,c,alvo,polo):
    A=hd(a); l1=(hd(b)-A).length; l2=(hd(c)-hd(b)).length; d=alvo-A; D=min(d.length,(l1+l2)*.998); d.normalize(); x=(l1*l1-l2*l2+D*D)/(2*D); p=(polo-d*polo.dot(d)).normalized()
    k=A+d*x+p*math.sqrt(max(l1*l1-x*x,0)); aponta(a,b,k); aponta(b,c,A+d*D)
X_ax=Vector((1,0,0)); rx=lambda g:Quaternion(X_ax,math.radians(g))
sm=lambda t:(lambda t:t*t*(3-2*t))(max(0,min(1,t)))
def por(m):
    for n in ORD: arm.pose.bones[n].matrix=BASE[n]; up()
por(0); H0=hd('Hips'); CX=(hd('LeftUpLeg').x+hd('RightUpLeg').x)/2; PE={s:hd(s+'Foot') for s in ('Left','Right')}; QUADRIL=(hd('LeftUpLeg')+hd('RightUpLeg'))/2
MAO0={s:hd(s+'Hand') for s in PE}
ALT=float(os.environ.get('ALT','.446')); FUNDO=float(os.environ.get('FUNDO','.268')); REC=float(os.environ.get('REC','18'))
# the chair where its front edge is just behind the calves
D0=PE['Left'].y/2+PE['Right'].y/2+.045
for o_ in O: o_.location=(CX,D0,0)
def senta(t):
    por(0); desce=sm(t/.78); 
    alvo=QUADRIL.lerp(Vector((CX,D0+FUNDO,ALT)),desce); alvo.y+=.05*math.sin(math.pi*desce); mv=alvo-QUADRIL
    b=arm.pose.bones[P+'Hips']; b.matrix=mi@(Matrix.Translation(mv)@mw@b.matrix); up()
    frente=34*math.sin(math.pi*min(1,t/.86))**1.0*(1 if t<.86 else 0); enc=sm((t-.62)/.38)
    meio=(hd('LeftUpLeg')+hd('RightUpLeg'))/2; gira('Hips',rx(frente*.55-REC*.95*enc),meio)
    for n,k in (('Spine',.2),('Spine1',.15),('Spine2',.1)): gira(n,rx(frente*k-REC*.12*enc*(1 if n=='Spine' else -.6)))
    gira('Neck',rx(-frente*.25+REC*.35*enc)); gira('Head',rx(-frente*.3+REC*.45*enc))
    for s,l in (('Left',1),('Right',-1)):
        p=PE[s].copy(); p.x=CX+l*(abs(PE[s].x-CX)+.012*desce); p.y-=.02*desce; F=arm.pose.bones[P+s+'Foot']; q=(mw@BASE[P+s+'Foot'] if False else mw@Matrix(BASE[P+s+'Foot']))
        ik(s+'UpLeg',s+'Leg',s+'Foot',p,Vector((l*.10,-1,.25))); M=q.copy(); M.translation=p; F.matrix=mi@M; up()
        # the hands: hanging, to the arm rests, there
        m=sm((t-.22)/.5); apoio=Vector((CX+l*.276,D0+.185,.541)); livre=hd(s+'Hand'); al=livre.lerp(apoio,m)
        if m>0:
            ik(s+'Arm',s+'ForeArm',s+'Hand',al,Vector((l*.75,.75,-.35))); H=hd(s+'Hand'); f=(hd(s+'HandRing1')-H).normalized(); alvo_=Vector((l*-.10,-1,-.13)).normalized(); gira(s+'Hand',Quaternion().slerp(f.rotation_difference(alvo_),m))
            H=hd(s+'Hand'); f=(hd(s+'HandRing1')-H).normalized(); lado=(hd(s+'HandIndex1')-hd(s+'HandRing1')); lado=(lado-f*lado.dot(f)).normalized(); quer=Vector((-l,0,0)); quer=(quer-f*quer.dot(f)).normalized(); g=math.atan2(f.dot(lado.cross(quer)),lado.dot(quer))*m
            gira(s+'ForeArm',Quaternion((hd(s+'Hand')-hd(s+'ForeArm')).normalized(),g*.5)); 
            H=hd(s+'Hand'); f=(hd(s+'HandRing1')-H).normalized(); lado=(hd(s+'HandIndex1')-hd(s+'HandRing1')); lado=(lado-f*lado.dot(f)).normalized(); quer=Vector((-l,0,0)); quer=(quer-f*quer.dot(f)).normalized(); g=math.atan2(f.dot(lado.cross(quer)),lado.dot(quer))*m; gira(s+'Hand',Quaternion(f,g))
    axilas()
for i,s in enumerate(a[3:]):
    q=[float(x) for x in s.split(':')]; g,e=math.radians(q[1]),math.radians(q[2]); senta(q[0]); jogo()
    if q[0]==1 and 'FEITO' not in globals():
        FEITO=1; Y=np.empty(nv*3); m.vertices.foreach_get('co',Y); Y=Y.reshape(-1,3)@mo[:3,:3].T+mo[:3,3]; us=np.unique(lv); Y=Y[us]
        for nome,(d0,d1) in (('assento',(.05,.36)),):
            k=(abs(Y[:,0]-CX)<.17)&(Y[:,1]>D0+d0)&(Y[:,1]<D0+d1)&(Y[:,2]<.5)
            f=np.array([z-cadeira.assento(y-D0,x-CX) for x,y,z in Y[k]]); print('Q corpo no assento: menor',round(f.min(),3),'em d',round(Y[k][f.argmin()][1]-D0,3))
        k=(abs(Y[:,0]-CX)<.17)&(Y[:,2]>.42)&(Y[:,2]<.71); d=cadeira.TRAS[0]+(Y[k][:,2]-cadeira.TRAS[1])*(.125/.388)+.02-(Y[k][:,1]-D0); print('Q costas no encosto: menor',round(d.min(),3),'altura',round(Y[k][d.argmin()][2],3))
        print('Q mao',[tuple(round(v,3) for v in hd(s_+'Hand')-Vector((CX,D0,0))) for s_ in PE],'joelho',[tuple(round(v,3) for v in hd(s_+'Leg')-Vector((CX,D0,0))) for s_ in PE],'cabeca',round(hd('HeadTop_End').z,3))
    h=Vector((CX,D0+.12,.62+(q[4] if len(q)>4 else 0))); c.location=(h.x+math.sin(g)*4*math.cos(e),h.y-math.cos(g)*4*math.cos(e),h.z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); c.data.ortho_scale=q[3]; sc.render.filepath='%s_%02d.jpg'%(pre,i); bpy.ops.render.render(write_still=True)
